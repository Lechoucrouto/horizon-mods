// Starwyrm: the dragon's flight and its supernova are worked out here;
// `SHADER` draws them.
use super::{Game, Screen};
use horizon_client::gfx::effect::SceneEffect;
use horizon_client::hud::{HudBatch, rgba};
use horizon_client::text::Text;
use horizon_os::time::Instant;
use std::sync::Mutex;
use winit::keyboard::KeyCode;

/// Spine segments; the shader has the same.
const SPINE: usize = 40;
/// Seconds it flies straight from the portal, seconds until it is circling, and
/// from the call to leaving.
const STRAIGHT: f64 = 4.5;
const ARRIVE: f64 = 7.0;
/// The crater: how far out, how deep, how high it clears, and blocks a tick.
const CRATER: (f64, f64, f64) = (24.0, 15.0, 14.0);
const PER_TICK: usize = 1500;
const DEPART: f64 = 7.5;
/// The supernova gathers for this long, then lasts until `NOVA_END`.
const BLAST: f32 = 1.8;
const NOVA_END: f32 = 9.0;

struct Portal {
    centre: glam::DVec3,
    /// Towards the side the dragon can be seen on.
    normal: glam::DVec3,
}

struct Leave {
    at: f64,
    from: glam::DVec3,
    speed: glam::DVec3,
    portal: Portal,
}

struct Nova {
    when: Instant,
    target: glam::DVec3,
    exploded: bool,
}

struct Wyrm {
    born: Instant,
    centre: glam::DVec3,
    arrival: Portal,
    leave: Option<Leave>,
    nova: Option<Nova>,
}
static WYRM: Mutex<Option<Wyrm>> = Mutex::new(None);
/// Blasts for the built-in server to carry out, and the crater it is digging.
static BLASTS: Mutex<Vec<[f64; 3]>> = Mutex::new(Vec::new());
static CRATERING: Mutex<Vec<Cell>> = Mutex::new(Vec::new());

/// A block the blast reaches: removed, or charred on the crater's skin.
struct Cell {
    at: [i32; 3],
    charred: bool,
    distance: f64,
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bezier(p: [glam::DVec3; 4], t: f64) -> glam::DVec3 {
    let u = 1.0 - t;
    p[0] * (u * u * u) + p[1] * (3.0 * u * u * t) + p[2] * (3.0 * u * t * t) + p[3] * (t * t * t)
}

impl Wyrm {
    /// The wide weaving circle, `s` seconds after joining it, from the centre.
    /// It starts behind the player, as they stood at the call.
    fn orbit(&self, s: f64) -> glam::DVec3 {
        let n = self.arrival.normal;
        let a = n.z.atan2(n.x) + std::f64::consts::FRAC_PI_4 + s * 0.55;
        let radius = 16.0 + 3.0 * (s * 0.31).sin();
        glam::DVec3::new(
            a.cos() * radius,
            13.0 + 4.0 * (s * 0.73).sin(),
            a.sin() * radius + 5.0 * (s * 0.47).sin() * smooth(0.0, 4.0, s),
        )
    }

    /// Where the head is `t` seconds after the call.
    fn head(&self, t: f64) -> glam::DVec3 {
        if let Some(leave) = &self.leave
            && t > leave.at
        {
            let since = t - leave.at;
            let out = -leave.portal.normal;
            let end = leave.portal.centre;
            let way = [
                leave.from,
                leave.from + leave.speed * 1.2,
                end - out * 9.0,
                end,
            ];
            return if since < 3.5 {
                bezier(way, since / 3.5)
            } else {
                end + out * (since - 3.5) * 14.0
            };
        }
        if t >= ARRIVE {
            return self.centre + self.orbit(t - ARRIVE);
        }
        // Straight out of the middle of the portal and over the player.
        let (c, n) = (self.arrival.centre, self.arrival.normal);
        let (start, turn_at) = (c - n * 34.0, c + n * 32.0);
        let speed = 66.0 / STRAIGHT;
        if t < STRAIGHT {
            return start + n * speed * t;
        }
        // Then bank into the circle.
        let end = self.centre + self.orbit(0.0);
        let into = (self.orbit(0.1) - self.orbit(0.0)) * 10.0;
        let third = (ARRIVE - STRAIGHT) / 3.0;
        bezier(
            [turn_at, turn_at + n * speed * third, end - into * third, end],
            (t - STRAIGHT) / (ARRIVE - STRAIGHT),
        )
    }
}

fn wyrm_key(game: &mut Game<'_>, key: KeyCode) {
    if game.screen != Screen::Playing || !matches!(key, KeyCode::KeyB | KeyCode::KeyU) {
        return;
    }
    let Some(p) = game.player.as_ref().map(|p| p.position) else {
        return;
    };
    let Some(aim) = game.player_camera_entity() else {
        return;
    };
    let (yaw, pitch) = (
        f64::from(aim.y_rot).to_radians(),
        f64::from(aim.x_rot).to_radians(),
    );
    let flat = glam::DVec3::new(-yaw.sin(), 0.0, yaw.cos());
    let look = flat * pitch.cos() - glam::DVec3::Y * pitch.sin();
    let feet = glam::DVec3::new(p.x, p.y, p.z);
    let mut wyrm = WYRM.lock().unwrap_or_else(|e| e.into_inner());
    let message = match (key, wyrm.as_mut()) {
        (KeyCode::KeyB, None) => {
            // A portal ahead and above, facing the player.
            *wyrm = Some(Wyrm {
                born: Instant::now(),
                centre: feet,
                arrival: Portal {
                    centre: feet + flat * 24.0 + glam::DVec3::Y * 13.0,
                    normal: -flat,
                },
                leave: None,
                nova: None,
            });
            "A rift opens..."
        }
        (KeyCode::KeyB, Some(w)) => {
            let at = w.born.elapsed().as_secs_f64();
            if w.leave.is_some() || at < DEPART {
                return;
            }
            let from = w.head(at);
            let speed = (from - w.head(at - 0.1)) * 10.0;
            let out = glam::DVec3::new(speed.x, 0.0, speed.z).normalize_or(flat);
            let mut end = from + out * 28.0;
            end.y = end.y.max(p.y + 9.0);
            w.leave = Some(Leave {
                at,
                from,
                speed,
                portal: Portal {
                    centre: end,
                    normal: -out,
                },
            });
            "Starwyrm returns to the void"
        }
        (KeyCode::KeyU, Some(w)) => {
            if w.nova.is_some() || w.leave.is_some() {
                return;
            }
            // The block looked at, or a point far along the gaze.
            let eye = feet + glam::DVec3::Y * 1.62;
            let far = eye + look * 96.0;
            let v = |a: glam::DVec3| horizon_core::geometry::Vec3::new(a.x, a.y, a.z);
            let hit = game.mob_world_base(&[]).clip_block(v(eye), v(far));
            let mut target = hit.map_or(far, |h| glam::DVec3::new(h.x, h.y, h.z));
            // Never on top of the caster.
            if target.distance(feet) < CRATER.0 + 6.0 {
                target = feet + flat * (CRATER.0 + 6.0);
                target.y = hit.map_or(feet.y, |h| h.y);
            }
            w.nova = Some(Nova {
                when: Instant::now(),
                target,
                exploded: false,
            });
            if game.integrated.is_some() {
                "Supernova!"
            } else {
                "Supernova! (only visual on a server)"
            }
        }
        _ => return,
    };
    game.send_overlay_message(Text::literal(message));
}

/// Every block the blast reaches, the farthest first.
fn crater(centre: [f64; 3]) -> Vec<Cell> {
    let (radius, depth, height) = CRATER;
    let [cx, cy, cz] = centre.map(|v| v.floor() as i32);
    let reach = radius as i32 + 2;
    let mut cells = Vec::new();
    for x in -reach..=reach {
        for y in -(depth as i32) - 2..=height as i32 {
            for z in -reach..=reach {
                let (dx, dy, dz) = (f64::from(x), f64::from(y), f64::from(z));
                let tall = if dy < 0.0 { depth } else { height };
                let q = (dx / radius).powi(2) + (dy / tall).powi(2) + (dz / radius).powi(2);
                // A ragged edge.
                let rough = 0.09 * ((dx * 0.7).sin() + (dz * 0.9).sin() + (dy * 1.3).sin());
                let q = q + rough;
                let charred = q > 1.0;
                if q <= 1.0 || (q <= 1.2 && dy <= 0.0) {
                    cells.push(Cell {
                        at: [cx + x, cy + y, cz + z],
                        charred,
                        distance: dx * dx + dy * dy + dz * dz,
                    });
                }
            }
        }
    }
    cells.sort_by(|a, b| b.distance.total_cmp(&a.distance));
    cells
}

/// The built-in server's side: a real explosion where the supernova went off,
/// then a crater spreading out from it over a second or so.
pub(super) fn server_tick(game: &mut Game<'_>) {
    hole_tick(game);
    burn_tick(game);
    let blasts = std::mem::take(&mut *BLASTS.lock().unwrap_or_else(|e| e.into_inner()));
    for [x, y, z] in blasts {
        let source = super::explosion::ExplosionSource::default();
        if let Err(error) = game.explode([x, y + 1.0, z], 10.0, source) {
            log::warn!("Starwyrm: the blast failed: {error}");
        }
        if game.ui.rules.bool("mob_griefing") {
            *CRATERING.lock().unwrap_or_else(|e| e.into_inner()) = crater([x, y, z]);
        }
    }
    let mut left = CRATERING.lock().unwrap_or_else(|e| e.into_inner());
    if left.is_empty() {
        return;
    }
    let registry = &game.pack.assets.registry;
    let states = ["minecraft:air", "minecraft:blackstone", "minecraft:magma_block"]
        .map(|name| registry.default_state(name));
    let [Some(air), Some(stone), Some(magma)] = states else {
        left.clear();
        return;
    };
    let mut changed = 0;
    while changed < PER_TICK {
        let Some(cell) = left.pop() else {
            break;
        };
        let [x, y, z] = cell.at;
        let old = game.world.block(x, y, z);
        if game.world.is_air(old) {
            continue;
        }
        let lasting = game.pack.assets.registry.state(old).is_some_and(|s| {
            ["bedrock", "barrier", "obsidian", "portal", "command_block", "reinforced"]
                .iter()
                .any(|n| s.name.contains(n))
        });
        if lasting {
            continue;
        }
        let new = if !cell.charred {
            air
        } else if (x * 31 + y * 17 + z * 13).rem_euclid(7) == 0 {
            magma
        } else {
            stone
        };
        // The skin tells its neighbours, so water and sand move; inside doesn't.
        if game.place_state(cell.at, new, !cell.charred, true).is_ok() {
            changed += 1;
        }
    }
}

fn wyrm_effect(game: &mut Game<'_>) -> Option<SceneEffect> {
    let singleplayer = game.integrated.is_some();
    let mut guard = WYRM.lock().unwrap_or_else(|e| e.into_inner());
    let gone = guard.as_ref().is_some_and(|w| {
        w.leave
            .as_ref()
            .is_some_and(|l| w.born.elapsed().as_secs_f64() - l.at > DEPART)
    });
    if gone || game.player.is_none() {
        *guard = None;
    }
    let player = game.player.as_ref().map(|p| p.position);
    let effect = guard.as_mut().zip(player).map(|(w, p)| {
        let age = w.born.elapsed().as_secs_f64();
        // Once it has arrived, the circle drifts after the player.
        if age > ARRIVE && w.leave.is_none() {
            let feet = glam::DVec3::new(p.x, p.y, p.z);
            w.centre += (feet - w.centre) * 0.01;
        }
        let mut points: Vec<(glam::DVec3, f32)> = (0..SPINE)
            .map(|i| {
                let u = i as f32 / (SPINE - 1) as f32;
                // Neck, a heavy chest, then a long thinning tail.
                let chest = (-((u - 0.22) * 7.0).powi(2)).exp();
                let radius = 0.85 * (1.0 - u) + 0.14 + 1.35 * chest;
                (w.head(age - i as f64 * 0.075), radius)
            })
            .collect();
        let (portal, open, clip, night) = match &w.leave {
            Some(l) => {
                let since = age - l.at;
                (
                    &l.portal,
                    smooth(0.0, 1.0, since) * (1.0 - smooth(6.4, 7.4, since)),
                    true,
                    1.0 - smooth(5.5, DEPART, since),
                )
            }
            None => (
                &w.arrival,
                smooth(0.0, 1.2, age) * (1.0 - smooth(6.3, DEPART, age)),
                age < DEPART,
                smooth(0.0, 2.0, age),
            ),
        };
        let nova = w.nova.as_ref().map_or(-1.0, |n| n.when.elapsed().as_secs_f32());
        let target = w.nova.as_ref().map_or(glam::DVec3::ZERO, |n| n.target);
        if let Some(n) = &mut w.nova
            && !n.exploded
            && nova >= BLAST
        {
            n.exploded = true;
            if singleplayer {
                BLASTS
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(n.target.to_array());
            }
        }
        if nova > NOVA_END {
            w.nova = None;
        }
        points.push((w.head(age + 0.12), 0.0));
        points.push((portal.centre, 0.0));
        points.push((target, 0.0));
        points.push((portal.centre + portal.normal, 0.0));
        let mut data = [0.0; 16];
        data[0] = age as f32;
        data[1] = night as f32;
        data[2] = if nova <= NOVA_END { nova } else { -1.0 };
        data[3] = open as f32;
        data[4] = if clip { 1.0 } else { 0.0 };
        SceneEffect {
            shader: SHADER,
            data,
            points,
        }
    });
    effect
}

/// The ability menu: where each orb hangs, from the eye.
struct Menu {
    opened: Instant,
    orbs: [glam::DVec3; ABILITIES.len()],
}
const ABILITIES: [(&str, &str); 3] = [
    ("Starwyrm", "A dragon of night sky. U: supernova"),
    ("Singularity", "A black hole that eats the land"),
    ("Constellation", "Draw with stars, then set them alight"),
];

/// Seconds a black hole feeds before it collapses, and the collapse.
const FEED: f64 = 14.0;
const COLLAPSE: f64 = 3.0;

struct Hole {
    born: Instant,
    centre: glam::DVec3,
    collapse: Option<Instant>,
    burst: bool,
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);
static HOLE: Mutex<Option<Hole>> = Mutex::new(None);
/// The hole the built-in server feeds, the ticks it has, and its last blast.
static FEEDING: Mutex<Option<([f64; 3], u64)>> = Mutex::new(None);
static IMPLOSIONS: Mutex<Vec<[f64; 3]>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `(eye, look, level look)`.
fn gaze(game: &mut Game<'_>) -> Option<(glam::DVec3, glam::DVec3, glam::DVec3)> {
    let p = game.player.as_ref().map(|p| p.position)?;
    let aim = game.player_camera_entity()?;
    let (yaw, pitch) = (
        f64::from(aim.y_rot).to_radians(),
        f64::from(aim.x_rot).to_radians(),
    );
    let flat = glam::DVec3::new(-yaw.sin(), 0.0, yaw.cos());
    let look = flat * pitch.cos() - glam::DVec3::Y * pitch.sin();
    Some((glam::DVec3::new(p.x, p.y + 1.62, p.z), look, flat))
}

/// The orb under the crosshair.
fn hovered(menu: &Menu, look: glam::DVec3) -> Option<usize> {
    menu.orbs.iter().position(|o| o.dot(look) > 0.985)
}

pub(super) fn key(game: &mut Game<'_>, key: KeyCode) {
    if game.screen != Screen::Playing {
        return;
    }
    if key == KeyCode::KeyU {
        wyrm_key(game, key);
    }
    if key != KeyCode::KeyB {
        return;
    }
    // B ends what is running; with nothing running it opens or shuts the menu.
    if lock(&WYRM).is_some() {
        wyrm_key(game, key);
        return;
    }
    if let Some(hole) = lock(&HOLE).as_mut() {
        hole.collapse = hole.collapse.or(Some(Instant::now()));
        return;
    }
    // B also backs out of aiming and drawing.
    if std::mem::take(&mut *lock(&AIM)) {
        return;
    }
    if let Some(sky) = lock(&SKY).take() {
        // Already burning: let it finish.
        if sky.lit.is_some() {
            *lock(&SKY) = Some(sky);
        }
        return;
    }
    let mut menu = lock(&MENU);
    if menu.take().is_some() {
        return;
    }
    let Some((_, _, flat)) = gaze(game) else {
        return;
    };
    let side = glam::DVec3::new(-flat.z, 0.0, flat.x);
    let orbs = std::array::from_fn(|i| {
        let across = (i as f64 - (ABILITIES.len() - 1) as f64 / 2.0) * 0.5;
        (flat + side * across + glam::DVec3::Y * 0.08).normalize()
    });
    *menu = Some(Menu {
        opened: Instant::now(),
        orbs,
    });
}

/// A click while playing. True when the menu takes it.
pub(super) fn click(game: &mut Game<'_>, left: bool, pressed: bool) -> bool {
    let mut menu = lock(&MENU);
    let Some(open) = menu.as_ref() else {
        drop(menu);
        return placing_click(game, left, pressed);
    };
    if !pressed {
        return true;
    }
    if !left {
        *menu = None;
        return true;
    }
    let Some((_, look, _)) = gaze(game) else {
        return true;
    };
    let Some(picked) = hovered(open, look) else {
        return true;
    };
    *menu = None;
    drop(menu);
    match picked {
        0 => wyrm_key(game, KeyCode::KeyB),
        1 => {
            *lock(&AIM) = true;
            game.send_overlay_message(Text::literal("Left-click: place it. Right-click: cancel"));
        }
        _ => {
            *lock(&SKY) = Some(Sky {
                stars: Vec::new(),
                lit: None,
            });
            game.send_overlay_message(Text::literal(
                "Left-click: pin a star. Right-click: ignite",
            ));
        }
    }
    true
}

/// The block under the crosshair, or a point far along it.
fn looked_at(game: &mut Game<'_>) -> Option<(glam::DVec3, bool)> {
    let (eye, look, _) = gaze(game)?;
    let v = |a: glam::DVec3| horizon_core::geometry::Vec3::new(a.x, a.y, a.z);
    let far = eye + look * 96.0;
    let hit = game.mob_world_base(&[]).clip_block(v(eye), v(far));
    Some(hit.map_or((far, false), |h| (glam::DVec3::new(h.x, h.y, h.z), true)))
}

/// Where a black hole would feed: under the crosshair, but never so near that
/// it takes the caster's own ground.
fn hole_ground(game: &mut Game<'_>) -> Option<glam::DVec3> {
    let (eye, _, flat) = gaze(game)?;
    let (mut ground, hit) = looked_at(game)?;
    if !hit {
        ground.y = eye.y - 1.62;
    }
    let away = glam::DVec3::new(ground.x - eye.x, 0.0, ground.z - eye.z);
    if away.length() < 26.0 {
        let out = away.normalize_or(flat) * 26.0;
        ground = glam::DVec3::new(eye.x + out.x, ground.y, eye.z + out.z);
    }
    Some(ground)
}

fn open_hole(game: &mut Game<'_>, ground: glam::DVec3) {
    let centre = ground + glam::DVec3::Y * 11.0;
    *lock(&HOLE) = Some(Hole {
        born: Instant::now(),
        centre,
        collapse: None,
        burst: false,
    });
    if game.integrated.is_some() {
        *lock(&FEEDING) = Some((centre.to_array(), 0));
    }
    game.send_overlay_message(Text::literal("Singularity. B collapses it"));
}

/// The stars pinned so far, and when they were set alight.
struct Sky {
    stars: Vec<glam::DVec3>,
    lit: Option<Instant>,
}
const MOST_STARS: usize = 8;
/// Seconds the stars gather before burning, how fast the fire runs along the
/// lines, and how long it lingers.
const GATHER: f64 = 1.2;
const RUN: f64 = 30.0;
const LINGER: f64 = 4.0;

/// For the pulsing of things that have no beginning of their own.
static EPOCH: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
static AIM: Mutex<bool> = Mutex::new(false);
static SKY: Mutex<Option<Sky>> = Mutex::new(None);
/// Constellations for the built-in server to burn in, and the one burning.
static BURNS: Mutex<Vec<Vec<[f64; 3]>>> = Mutex::new(Vec::new());
static BURNING: Mutex<Option<Burn>> = Mutex::new(None);

struct Burn {
    /// `(distance along the lines, block, charred)`, the farthest first.
    cells: Vec<(f64, [i32; 3], bool)>,
    /// `(distance along the lines, star)` still to explode.
    stars: Vec<(f64, [f64; 3])>,
    ticks: u64,
}

fn path_length(stars: &[glam::DVec3]) -> f64 {
    stars.windows(2).map(|w| w[0].distance(w[1])).sum()
}

fn ignite(game: &mut Game<'_>, sky: &mut Sky) {
    sky.lit = Some(Instant::now());
    if game.integrated.is_some() {
        lock(&BURNS).push(sky.stars.iter().map(|s| s.to_array()).collect());
        game.send_overlay_message(Text::literal("The sky falls"));
    } else {
        game.send_overlay_message(Text::literal("The sky falls (only visual on a server)"));
    }
}

/// A click while the hole is aimed or stars are being pinned.
fn placing_click(game: &mut Game<'_>, left: bool, pressed: bool) -> bool {
    let mut aim = lock(&AIM);
    if *aim {
        if pressed {
            *aim = false;
            if left && let Some(ground) = hole_ground(game) {
                open_hole(game, ground);
            }
        }
        return true;
    }
    let mut guard = lock(&SKY);
    let Some(sky) = guard.as_mut().filter(|s| s.lit.is_none()) else {
        return false;
    };
    if !pressed {
        return true;
    }
    if left {
        if let Some((at, true)) = looked_at(game) {
            sky.stars.push(at);
            if sky.stars.len() == MOST_STARS {
                ignite(game, sky);
            }
        }
    } else if sky.stars.len() >= 2 {
        ignite(game, sky);
    } else {
        *guard = None;
    }
    true
}

fn aim_effect(game: &mut Game<'_>) -> Option<SceneEffect> {
    if !*lock(&AIM) {
        return None;
    }
    let ground = hole_ground(game)?;
    let mut data = [0.0; 16];
    data[0] = EPOCH.elapsed().as_secs_f32();
    data[8] = 4.0;
    Some(SceneEffect {
        shader: SHADER,
        data,
        points: vec![(ground, 0.0)],
    })
}

fn sky_effect(game: &mut Game<'_>) -> Option<SceneEffect> {
    let aimed = looked_at(game);
    let mut guard = lock(&SKY);
    let over = guard.as_ref().is_some_and(|s| {
        s.lit.is_some_and(|l| {
            l.elapsed().as_secs_f64() > GATHER + path_length(&s.stars) / RUN + LINGER
        })
    });
    if over || game.player.is_none() {
        *guard = None;
    }
    let sky = guard.as_ref()?;
    let mut points: Vec<(glam::DVec3, f32)> = sky.stars.iter().map(|s| (*s, 0.0)).collect();
    // While drawing, a thread follows the crosshair.
    let drawing = sky.lit.is_none();
    if drawing && let Some((at, true)) = aimed {
        points.push((at, 0.0));
    }
    let mut data = [0.0; 16];
    data[0] = EPOCH.elapsed().as_secs_f32();
    data[1] = sky.lit.map_or(-1.0, |l| l.elapsed().as_secs_f32());
    data[2] = points.len() as f32;
    data[3] = sky.stars.len() as f32;
    data[8] = 3.0;
    Some(SceneEffect {
        shader: SHADER,
        data,
        points,
    })
}

/// The trench under the lines: every block within reach, by how far the fire
/// has to run to get there.
fn burn(stars: &[[f64; 3]]) -> Burn {
    let stars: Vec<glam::DVec3> = stars.iter().map(|&s| s.into()).collect();
    let mut cells = std::collections::HashMap::new();
    let mut marks = vec![(0.0, stars[0].to_array())];
    let mut run = 0.0;
    for pair in stars.windows(2) {
        let length = pair[0].distance(pair[1]);
        let steps = (length / 0.8).ceil().max(1.0) as u32;
        for step in 0..=steps {
            let t = f64::from(step) / f64::from(steps);
            let at = pair[0].lerp(pair[1], t);
            let [x, y, z] = at.to_array().map(|v| v.floor() as i32);
            for dx in -4i32..=4 {
                for dy in -8i32..=4 {
                    for dz in -4i32..=4 {
                        let wide = f64::from(dx * dx + dz * dz).sqrt();
                        // Narrowing as it goes down.
                        let reach = 3.2 + f64::from(dy.min(0)) * 0.3;
                        let inside = wide <= reach && dy >= -7;
                        let skin = !inside && wide <= reach + 1.2 && dy <= 0;
                        if inside || skin {
                            let cell = cells
                                .entry([x + dx, y + dy, z + dz])
                                .or_insert((run + length * t, skin));
                            cell.1 &= skin;
                        }
                    }
                }
            }
        }
        run += length;
        marks.push((run, pair[1].to_array()));
    }
    let mut cells: Vec<_> = cells.into_iter().map(|(at, (d, c))| (d, at, c)).collect();
    cells.sort_by(|a, b| b.0.total_cmp(&a.0));
    marks.reverse();
    Burn {
        cells,
        stars: marks,
        ticks: 0,
    }
}

fn burn_tick(game: &mut Game<'_>) {
    let fresh = std::mem::take(&mut *lock(&BURNS));
    let mut burning = lock(&BURNING);
    if let Some(stars) = fresh.last() {
        *burning = Some(burn(stars));
    }
    let Some(job) = burning.as_mut() else {
        return;
    };
    job.ticks += 1;
    // How far the fire has run.
    let front = (job.ticks as f64 / 20.0 - GATHER) * RUN;
    while job.stars.last().is_some_and(|s| s.0 <= front) {
        let Some((_, [x, y, z])) = job.stars.pop() else {
            break;
        };
        let source = super::explosion::ExplosionSource::default();
        if let Err(error) = game.explode([x, y + 1.0, z], 5.0, source) {
            log::warn!("Starwyrm: a star failed: {error}");
        }
    }
    let registry = &game.pack.assets.registry;
    let states = ["minecraft:air", "minecraft:magma_block", "minecraft:blackstone"]
        .map(|name| registry.default_state(name));
    let [Some(air), Some(magma), Some(stone)] = states else {
        return;
    };
    let grief = game.ui.rules.bool("mob_griefing");
    let mut changed = 0;
    while changed < PER_TICK && job.cells.last().is_some_and(|c| c.0 <= front) {
        let Some((_, at, charred)) = job.cells.pop() else {
            break;
        };
        let [x, y, z] = at;
        let old = game.world.block(x, y, z);
        if !grief || game.world.is_air(old) {
            continue;
        }
        let lasting = game.pack.assets.registry.state(old).is_some_and(|s| {
            ["bedrock", "barrier", "obsidian", "portal", "command_block", "reinforced"]
                .iter()
                .any(|n| s.name.contains(n))
        });
        if lasting {
            continue;
        }
        let new = if !charred {
            air
        } else if (x * 31 + y * 17 + z * 13).rem_euclid(3) == 0 {
            magma
        } else {
            stone
        };
        if game.place_state(at, new, !charred, true).is_ok() {
            changed += 1;
        }
    }
    if job.cells.is_empty() && job.stars.is_empty() {
        *burning = None;
    }
}

fn menu_effect(game: &mut Game<'_>, batch: &mut HudBatch) -> Option<SceneEffect> {
    if game.screen != Screen::Playing {
        return None;
    }
    let (eye, look, _) = gaze(game)?;
    let guard = lock(&MENU);
    let menu = guard.as_ref()?;
    let over = hovered(menu, look);
    for (i, (name, about)) in ABILITIES.iter().enumerate() {
        let at = eye + menu.orbs[i] * 10.0 - glam::DVec3::Y * 2.0;
        let Some([x, y]) = game.native_project(at.to_array()) else {
            continue;
        };
        let color = if over == Some(i) {
            rgba(120, 40, 200, 255)
        } else {
            rgba(40, 40, 60, 255)
        };
        let lines: &[&str] = if over == Some(i) {
            &[name, about]
        } else {
            &[name]
        };
        for (row, line) in lines.iter().enumerate() {
            let text = Text::literal(*line);
            let width = game.gui.atlas.font.width_text(&text);
            let (x, y) = (x - width / 2.0, y + 11.0 * row as f32);
            batch.text_styled(&game.gui.atlas, &text, x, y, color, false);
        }
    }
    let mut data = [0.0; 16];
    data[0] = menu.opened.elapsed().as_secs_f32();
    data[8] = 1.0;
    data[9] = over.map_or(-1.0, |i| i as f32);
    Some(SceneEffect {
        shader: SHADER,
        data,
        points: menu.orbs.iter().map(|o| (eye + *o * 10.0, 0.0)).collect(),
    })
}

fn hole_effect(game: &mut Game<'_>) -> Option<SceneEffect> {
    let singleplayer = game.integrated.is_some();
    let mut guard = lock(&HOLE);
    let over = guard.as_ref().is_some_and(|h| {
        h.collapse
            .is_some_and(|c| c.elapsed().as_secs_f64() > COLLAPSE)
    });
    if over || game.player.is_none() {
        *guard = None;
    }
    let hole = guard.as_mut()?;
    let age = hole.born.elapsed().as_secs_f64();
    if hole.collapse.is_none() && age > FEED {
        hole.collapse = Some(Instant::now());
    }
    let collapse = hole.collapse.map_or(-1.0, |c| c.elapsed().as_secs_f64());
    // It has drawn itself in; now it lets go.
    if collapse > 0.8 && !hole.burst {
        hole.burst = true;
        *lock(&FEEDING) = None;
        if singleplayer {
            lock(&IMPLOSIONS).push(hole.centre.to_array());
        }
    }
    let grow = smooth(0.0, 2.0, age) * (1.0 - smooth(0.0, 0.8, collapse));
    let night = smooth(0.0, 1.5, age) * (1.0 - smooth(1.5, COLLAPSE, collapse));
    let mut data = [0.0; 16];
    data[0] = age as f32;
    data[1] = grow as f32;
    data[2] = collapse as f32;
    data[3] = night as f32;
    data[8] = 2.0;
    Some(SceneEffect {
        shader: SHADER,
        data,
        points: vec![(hole.centre, 0.0)],
    })
}

/// The built-in server's side of the black hole: mobs are dragged towards it
/// and the land under it is torn away a few blocks a tick.
fn hole_tick(game: &mut Game<'_>) {
    for [x, y, z] in std::mem::take(&mut *lock(&IMPLOSIONS)) {
        let source = super::explosion::ExplosionSource::default();
        if let Err(error) = game.explode([x, y - 6.0, z], 12.0, source) {
            log::warn!("Starwyrm: the collapse failed: {error}");
        }
    }
    let mut feeding = lock(&FEEDING);
    let Some((centre, ticks)) = feeding.as_mut() else {
        return;
    };
    *ticks += 1;
    let [cx, cy, cz] = *centre;
    // In case the player's side went away without collapsing it.
    if *ticks > 20 * 20 {
        *feeding = None;
        return;
    }
    for mob in &mut game.mobs {
        let (dx, dy, dz) = (cx - mob.position.x, cy - mob.position.y, cz - mob.position.z);
        let far = (dx * dx + dy * dy + dz * dz).sqrt();
        if far > 40.0 || far < 1.0 {
            continue;
        }
        let pull = 0.16 / far;
        mob.velocity.x += dx * pull;
        mob.velocity.y += dy * pull + 0.06;
        mob.velocity.z += dz * pull;
    }
    if !game.ui.rules.bool("mob_griefing") {
        return;
    }
    let Some(air) = game.pack.assets.registry.default_state("minecraft:air") else {
        return;
    };
    // The reach widens as it feeds.
    let reach = 4.0 + (*ticks as f64 / 20.0).min(12.0);
    for i in 0..14u64 {
        let n = (*ticks * 14 + i) as f64;
        let angle = n * 2.399963;
        let radius = reach * (n * 0.754877).fract().sqrt();
        let x = (cx + angle.cos() * radius).floor() as i32;
        let z = (cz + angle.sin() * radius).floor() as i32;
        // The top block of this column.
        for y in (cy as i32 - 26..=cy as i32 - 4).rev() {
            let old = game.world.block(x, y, z);
            if game.world.is_air(old) {
                continue;
            }
            let lasting = game.pack.assets.registry.state(old).is_some_and(|s| {
                ["bedrock", "barrier", "obsidian", "portal", "command_block", "reinforced"]
                    .iter()
                    .any(|n| s.name.contains(n))
            });
            if !lasting && let Err(error) = game.place_state([x, y, z], air, false, true) {
                log::debug!("Starwyrm: could not take a block: {error:?}");
            }
            break;
        }
    }
}

pub(super) fn frame(game: &mut Game<'_>, batch: &mut HudBatch) {
    if game.player.is_none() {
        *lock(&MENU) = None;
        *lock(&AIM) = false;
    }
    let wyrm = wyrm_effect(game);
    let hole = hole_effect(game);
    let aim = aim_effect(game);
    let sky = sky_effect(game);
    let effect = menu_effect(game, batch).or(aim).or(sky).or(wyrm).or(hole);
    if let Some(renderer) = &mut game.renderer {
        renderer.set_scene_effect(effect);
    }
}

const SHADER: &str = r#"
struct Effect {
    inverse: mat4x4<f32>,
    screen: vec4<f32>,
    data: array<vec4<f32>, 4>,   // [0]: age, fade, nova seconds
    points: array<vec4<f32>, 48>, // 40 spine, ahead of head, rift, nova
}
@group(0) @binding(0) var<uniform> fx: Effect;
@group(0) @binding(1) var depth: texture_depth_2d;
const SPINE: i32 = 40;
const BLAST: f32 = 1.8;
// The portal's plane: what is behind it is still on the other side.
var<private> clip_on: bool = false;
var<private> clip_at: vec3<f32>;
var<private> clip_n: vec3<f32>;
fn hidden(p: vec3<f32>) -> bool {
    return clip_on && dot(p - clip_at, clip_n) < 0.0;
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}
fn unproject(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let h = fx.inverse * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    return h.xyz / h.w;
}
fn hash(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}
fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec3<f32>(1.0, 0.0, 0.0)), f.x);
    let b = mix(hash(i + vec3<f32>(0.0, 1.0, 0.0)), hash(i + vec3<f32>(1.0, 1.0, 0.0)), f.x);
    let c = mix(hash(i + vec3<f32>(0.0, 0.0, 1.0)), hash(i + vec3<f32>(1.0, 0.0, 1.0)), f.x);
    let d = mix(hash(i + vec3<f32>(0.0, 1.0, 1.0)), hash(i + vec3<f32>(1.0, 1.0, 1.0)), f.x);
    return mix(mix(a, b, f.y), mix(c, d, f.y), f.z);
}
// Violet to teal to gold, round and round.
fn nebula(t: f32) -> vec3<f32> {
    return 0.55 + 0.45 * cos(6.28318 * (vec3<f32>(0.0, 0.33, 0.62) + t));
}
// Ray against a capsule, from the eye along `d`: the distance, or -1.
fn hit_capsule(d: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let ba = b - a;
    let oa = -a;
    let baba = max(dot(ba, ba), 0.0001);
    let bard = dot(ba, d);
    let baoa = dot(ba, oa);
    let rdoa = dot(d, oa);
    let qa = baba - bard * bard;
    let qb = baba * rdoa - baoa * bard;
    let qc = baba * dot(oa, oa) - baoa * baoa - r * r * baba;
    var h = qb * qb - qa * qc;
    if (h < 0.0) { return -1.0; }
    let t = (-qb - sqrt(h)) / max(qa, 0.0001);
    let y = baoa + t * bard;
    if (y > 0.0 && y < baba) { return t; }
    let oc = select(-b, oa, y <= 0.0);
    let hb = dot(d, oc);
    h = hb * hb - (dot(oc, oc) - r * r);
    if (h < 0.0) { return -1.0; }
    return -hb - sqrt(h);
}
// Ray against a triangle: the distance, or -1.
fn hit_triangle(d: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> f32 {
    let e1 = b - a;
    let e2 = c - a;
    let p = cross(d, e2);
    let det = dot(e1, p);
    if (abs(det) < 0.00001) { return -1.0; }
    let s = -a;
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    if (u < 0.0 || v < 0.0 || u + v > 1.0) { return -1.0; }
    return dot(e2, q) / det;
}
// How near the ray passes to a segment.
fn pass_distance(d: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 {
    let ab = b - a;
    let along = dot(ab, d);
    let k = clamp((dot(a, d) * along - dot(a, ab)) / max(dot(ab, ab) - along * along, 0.0001), 0.0, 1.0);
    let c = a + ab * k;
    return length(c - d * max(dot(c, d), 0.0));
}
struct Frame { head: vec3<f32>, forward: vec3<f32>, side: vec3<f32>, up: vec3<f32>,
    root: vec3<f32>, wing_side: vec3<f32>, flap: f32 }
fn frame() -> Frame {
    var f: Frame;
    f.head = fx.points[0].xyz;
    f.forward = normalize(fx.points[SPINE].xyz - f.head);
    f.side = normalize(cross(f.forward, vec3<f32>(0.0, 1.0, 0.0)));
    f.up = cross(f.side, f.forward);
    f.root = fx.points[9].xyz;
    f.wing_side = normalize(cross(fx.points[7].xyz - fx.points[11].xyz, vec3<f32>(0.0, 1.0, 0.0)));
    f.flap = sin(fx.data[0].x * 3.1);
    return f;
}
struct Hit { t: f32, normal: vec3<f32>, wing: f32 }
fn near_sphere(d: vec3<f32>, c: vec3<f32>, r: f32) -> bool {
    let b = dot(c, d);
    return b > -r && b * b - dot(c, c) + r * r > 0.0;
}
fn solid(hit: ptr<function, Hit>, d: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) {
    let t = hit_capsule(d, a, b, r);
    if (t > 0.0 && t < (*hit).t && !hidden(d * t)) {
        let p = d * t;
        let ab = b - a;
        let k = clamp(dot(p - a, ab) / max(dot(ab, ab), 0.0001), 0.0, 1.0);
        *hit = Hit(t, normalize(p - a - ab * k), 0.0);
    }
}
fn membrane(hit: ptr<function, Hit>, d: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) {
    let t = hit_triangle(d, a, b, c);
    if (t > 0.0 && t < (*hit).t && !hidden(d * t)) {
        let n = normalize(cross(b - a, c - a));
        *hit = Hit(t, n * -sign(dot(n, d)), 1.0);
    }
}
// The nearest part of the dragon on the ray, and the aura it passes through.
fn dragon(d: vec3<f32>, f: Frame, surface: f32, glow: ptr<function, f32>) -> Hit {
    var hit = Hit(surface, vec3<f32>(0.0), 0.0);
    // The body, six segments at a time, skipped where the ray is nowhere near.
    for (var g = 0; g < SPINE - 1; g += 6) {
        let last = min(g + 6, SPINE - 1);
        let mid = fx.points[(g + last) / 2].xyz;
        let reach = max(distance(mid, fx.points[g].xyz), distance(mid, fx.points[last].xyz)) + 3.0;
        if (!near_sphere(d, mid, reach)) { continue; }
        for (var i = g; i < last; i++) {
            let a = fx.points[i];
            let b = fx.points[i + 1];
            solid(&hit, d, a.xyz, b.xyz, (a.w + b.w) * 0.5);
            let off = max(pass_distance(d, a.xyz, b.xyz) - a.w, 0.0);
            if (!hidden(a.xyz)) { *glow += exp(-off * 2.4) * 0.07; }
        }
    }
    let h = f.head;
    if (near_sphere(d, h, 6.0)) {
        solid(&hit, d, h, h + f.forward * 1.0, 1.05);
        solid(&hit, d, h + f.forward * 1.0, h + f.forward * 2.6, 0.55);
        solid(&hit, d, h - f.up * 0.65, h + f.forward * 2.2 - f.up * 1.2, 0.28);
        for (var s = -1.0; s < 2.0; s += 2.0) {
            let base = h + f.side * s * 0.65 + f.up * 0.6;
            solid(&hit, d, base, base - f.forward * 3.0 + f.side * s * 1.1 + f.up * 1.7, 0.18);
        }
    }
    if (near_sphere(d, f.root, 22.0)) {
        let back = normalize(fx.points[14].xyz - f.root);
        let lift = vec3<f32>(0.0, f.flap, 0.0);
        let hip = fx.points[15].xyz;
        for (var s = -1.0; s < 2.0; s += 2.0) {
            let out = f.wing_side * s;
            let elbow = f.root + out * 6.5 + lift * 3.2 - back * 1.3;
            let tip = f.root + out * 16.0 + lift * 7.0 + back * 2.4;
            let mid = f.root + out * 9.5 + lift * 2.6 + back * 7.0;
            let rear = f.root + out * 4.8 + lift * 1.3 + back * 6.0;
            solid(&hit, d, f.root, elbow, 0.5);
            solid(&hit, d, elbow, tip, 0.2);
            solid(&hit, d, elbow, mid, 0.12);
            membrane(&hit, d, f.root, elbow, rear);
            membrane(&hit, d, f.root, rear, hip);
            membrane(&hit, d, elbow, mid, rear);
            membrane(&hit, d, elbow, tip, mid);
        }
    }
    return hit;
}

// --- the ability menu ---
fn serpent(q: vec2<f32>, t: f32) -> f32 {
    var d = 10.0;
    var last = vec2<f32>(0.62, 0.12 * sin(t * 2.0));
    for (var i = 1; i < 16; i++) {
        let k = f32(i) / 15.0;
        let p = vec2<f32>(0.62 - 1.3 * k, 0.12 * sin(t * 2.0 - k * 7.0) + 0.1 * k);
        let ab = p - last;
        let h = clamp(dot(q - last, ab) / dot(ab, ab), 0.0, 1.0);
        d = min(d, length(q - last - ab * h) - mix(0.085, 0.012, k));
        last = p;
    }
    // Two wings, beating.
    let beat = 0.12 * sin(t * 4.0);
    let w = q - vec2<f32>(0.25, 0.06);
    let up = max(max(-w.y, w.y - (0.55 + beat) * (1.0 - abs(w.x + 0.16) * 2.6)), abs(w.x + 0.16) - 0.36);
    return min(min(d, up), length(q - vec2<f32>(0.66, 0.12 * sin(t * 2.0) + 0.03)) - 0.1);
}
fn menu(pos: vec4<f32>, dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let age = fx.data[0].x;
    let over = i32(fx.data[2].y);
    // The white sweeps outwards from the player.
    let reached = age * 70.0;
    var cover = smoothstep(0.0, 4.0, reached - surface);
    if (surface > 9000.0) { cover = smoothstep(0.1, 0.45, age); }
    // And then everything, however far.
    cover = max(cover, smoothstep(0.45, 0.7, age));
    var colour = vec3<f32>(0.93, 0.94, 0.97) - vec3<f32>(0.05, 0.04, 0.0) * max(dir.y, 0.0);
    // A faint floor, so there is somewhere to stand.
    if (dir.y < -0.02) {
        let at = dir * (-1.62 / dir.y);
        let f = abs(fract(at.xz) - 0.5);
        let line = smoothstep(0.47, 0.5, max(f.x, f.y));
        colour -= vec3<f32>(0.16, 0.14, 0.08) * line * exp(-length(at.xz) * 0.09);
    }
    for (var i = 0; i < 3; i++) {
        let c = normalize(fx.points[i].xyz);
        let side = normalize(cross(c, vec3<f32>(0.0, 1.0, 0.0)));
        let up = cross(side, c);
        let front = dot(dir, c);
        if (front < 0.8) { continue; }
        let size = select(0.13, 0.155, over == i);
        let pop = smoothstep(0.2, 0.6, age);
        let q = vec2<f32>(dot(dir, side), dot(dir, up)) / front / (size * max(pop, 0.001));
        let r = length(q);
        // Its shadow on the white.
        colour -= vec3<f32>(0.18) * exp(-abs(r - 1.05) * 5.0) * pop;
        let inside = 1.0 - smoothstep(0.98, 1.01, r);
        var orb = vec3<f32>(0.0);
        if (i == 0) {
            let cloud = noise(vec3<f32>(q * 2.5, age * 0.4));
            orb = nebula(0.55 + cloud * 0.3) * cloud * cloud * 0.5 + vec3<f32>(0.02, 0.02, 0.08);
            orb += vec3<f32>(step(0.985, hash(floor(vec3<f32>(q * 24.0, 1.0)))));
            let d = serpent(q, age);
            orb = mix(orb, nebula(0.45 + q.x * 0.4 + age * 0.05) * 1.2, 1.0 - smoothstep(0.0, 0.025, d));
            orb += nebula(0.5) * exp(-max(d, 0.0) * 14.0) * 0.35;
        } else if (i == 2) {
            orb = vec3<f32>(0.01, 0.02, 0.09) + nebula(0.6) * noise(vec3<f32>(q * 3.0, age * 0.3)) * 0.12;
            var stars = array<vec2<f32>, 5>(vec2<f32>(-0.65, -0.2), vec2<f32>(-0.25, 0.4), vec2<f32>(0.1, -0.1), vec2<f32>(0.42, 0.3), vec2<f32>(0.66, -0.3));
            for (var k = 0; k < 5; k++) {
                if (k < 4) {
                    let ab = stars[k + 1] - stars[k];
                    let h = clamp(dot(q - stars[k], ab) / dot(ab, ab), 0.0, 1.0);
                    orb += vec3<f32>(0.4, 0.8, 1.0) * exp(-length(q - stars[k] - ab * h) * 45.0);
                }
                let at = q - stars[k];
                orb += vec3<f32>(1.0, 0.95, 0.8) * (exp(-length(at) * 20.0) + 0.5 * exp(-abs(at.x * at.y) * 900.0 - length(at) * 8.0))
                    * (0.8 + 0.3 * sin(age * 4.0 + f32(k)));
            }
        } else {
            orb = vec3<f32>(0.03, 0.0, 0.05);
            let tilted = vec2<f32>(q.x, q.y * 4.0 + q.x * 0.9);
            let band = length(tilted);
            let swirl = noise(vec3<f32>(atan2(tilted.y, tilted.x) * 4.0 - age * 5.0, band * 9.0, 0.0));
            let disk = smoothstep(0.42, 0.55, band) * (1.0 - smoothstep(0.75, 1.0, band)) * (0.5 + swirl);
            let halo = exp(-abs(r - 0.4) * 16.0);
            let shadow = 1.0 - smoothstep(0.34, 0.38, r);
            orb = mix(orb, vec3<f32>(0.0), shadow);
            orb += vec3<f32>(1.0, 0.6, 0.2) * halo * 1.3;
            if (q.y * 4.0 + q.x * 0.9 < 0.0 || shadow < 0.5) { orb += vec3<f32>(1.0, 0.72, 0.35) * disk * 1.3; }
        }
        colour = mix(colour, orb, inside * pop);
        let rim = exp(-abs(r - 1.0) * 28.0) + select(0.0, exp(-abs(r - 1.2 - 0.03 * sin(age * 6.0)) * 30.0), over == i);
        colour = mix(colour, vec3<f32>(0.45, 0.15, 0.8), clamp(rim, 0.0, 1.0) * pop);
    }
    // The cursor.
    let centre = (pos.xy - fx.screen.xy * 0.5) / fx.screen.y;
    let ring = 1.0 - smoothstep(0.0, 0.002, abs(length(centre) - 0.012) - 0.0015);
    colour = mix(colour, vec3<f32>(0.1, 0.05, 0.2), ring);
    return vec4<f32>(colour * cover, cover);
}

// --- aiming the singularity ---
fn aim_marker(dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let t = fx.data[0].x;
    let ground = fx.points[0].xyz;
    let c = ground + vec3<f32>(0.0, 11.0, 0.0);
    let violet = vec3<f32>(0.65, 0.35, 1.0);
    var light = vec3<f32>(0.0);
    if (surface < 9000.0) {
        let p = dir * surface;
        let r = distance(p.xz, ground.xz);
        let angle = atan2(p.z - ground.z, p.x - ground.x);
        // The reach of its pull, turning.
        let outer = exp(-abs(r - 16.0) * 2.5) * step(0.35, fract(angle * 3.82 - t * 0.6));
        let inner = exp(-abs(r - 4.0 - sin(t * 3.0)) * 3.0);
        light += violet * (outer + inner) * 1.4 * step(abs(p.y - ground.y), 12.0);
    }
    // Where it will hang, seen through everything.
    let along = dot(c, dir);
    if (along > 0.0) {
        let miss = length(dir * along - c);
        light += violet * (exp(-abs(miss - 2.3) * 5.0) + 0.3 * exp(-miss * miss * 0.3));
    }
    light += violet * exp(-pass_distance(dir, ground, c) * 7.0) * (0.35 + 0.3 * sin(t * 8.0));
    return vec4<f32>(light, 0.0);
}

// --- the constellation ---
fn twinkle(pos: vec4<f32>, at: vec3<f32>, size: f32) -> f32 {
    let along = dot(at, normalize(at));
    let dir = normalize(unproject(pos.xy / fx.screen.xy, 0.5));
    let t = dot(at, dir);
    if (t <= 0.0 || along <= 0.0) { return 0.0; }
    let miss = length(dir * t - at) / max(size, 0.01);
    let core = exp(-miss * miss * 4.0);
    // Four points, in screen space.
    let side = normalize(cross(at, vec3<f32>(0.0, 1.0, 0.0)));
    let up = normalize(cross(side, at));
    let rel = dir * t - at;
    let q = vec2<f32>(dot(rel, side), dot(rel, up)) / max(size, 0.01);
    let spikes = exp(-abs(q.x) * 14.0 - abs(q.y) * 0.9) + exp(-abs(q.y) * 14.0 - abs(q.x) * 0.9);
    return core * 2.0 + spikes;
}
fn constellation(pos: vec4<f32>, dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let t = fx.data[0].x;
    let lit = fx.data[0].y;
    let count = i32(fx.data[0].z);
    let pinned = i32(fx.data[0].w);
    let burning = lit >= 0.0;
    var light = vec3<f32>(0.0);
    var dim = 0.45;
    if (burning) { dim = 0.6 * smoothstep(0.0, 0.8, lit); }
    if (surface > 9000.0) {
        light += vec3<f32>(step(0.995, hash(floor(dir * 130.0)))) * 0.8;
    }
    let lift = vec3<f32>(0.0, 6.0, 0.0);
    let heat = clamp(lit / 1.2, 0.0, 1.0);
    let front = (lit - 1.2) * 30.0;
    var run = 0.0;
    let p = dir * min(surface, 9000.0);
    for (var i = 0; i < count; i++) {
        let ground = fx.points[i].xyz;
        let star = ground + lift;
        if (i < pinned) {
            let pop = 1.0 + 0.25 * sin(t * 5.0 + f32(i) * 2.0) + heat * 0.8;
            light += vec3<f32>(1.0, 0.93, 0.75) * twinkle(pos, star, 0.55 * pop);
            let stem = pass_distance(dir, ground, star);
            if (length(ground) < surface + 8.0) { light += vec3<f32>(0.35, 0.6, 1.0) * exp(-stem * 22.0) * 0.6; }
        }
        if (i + 1 >= count) { continue; }
        let next = fx.points[i + 1].xyz;
        let length_ = distance(ground, next);
        let pending = i + 1 >= pinned;
        // The thread between the stars, with light running along it.
        let ab = next - ground;
        let along = dot(ab, dir);
        let k = clamp((dot(star, dir) * along - dot(star, ab)) / max(dot(ab, ab) - along * along, 0.0001), 0.0, 1.0);
        let near = star + ab * k;
        let off = length(near - dir * max(dot(near, dir), 0.0));
        var thread = exp(-off * 14.0) + 0.25 * exp(-off * 2.5) * heat;
        thread *= 0.7 + 0.5 * pow(0.5 + 0.5 * sin(k * length_ * 1.5 - t * 9.0), 4.0);
        if (pending) { thread *= 0.35 * step(0.5, fract(k * length_ * 0.8 - t * 2.0)); }
        light += mix(vec3<f32>(0.35, 0.75, 1.0), vec3<f32>(1.0, 0.85, 0.5), heat) * thread;
        // Its shadow on the land.
        let flat = next.xz - ground.xz;
        let gk = clamp(dot(p.xz - ground.xz, flat) / max(dot(flat, flat), 0.0001), 0.0, 1.0);
        let gd = length(p.xz - ground.xz - flat * gk);
        let level = mix(ground.y, next.y, gk);
        let touching = surface < 9000.0 && abs(p.y - level) < 9.0;
        let passed = front - (run + length_ * gk);
        if (touching) {
            light += vec3<f32>(0.3, 0.55, 1.0) * exp(-gd * 4.0) * 0.5 * f32(!pending);
            if (burning && passed > 0.0) {
                let since = passed / 30.0;
                let flow = noise(vec3<f32>(p.xz * 1.3, t * 2.0));
                light += vec3<f32>(1.0, 0.42, 0.06) * exp(-gd * 0.7) * (0.3 + pow(flow, 3.0) * 2.5) * exp(-since * 0.5);
            }
        }
        // The curtain of fire: a standing sheet over the line.
        if (burning && !pending) {
            let n = vec3<f32>(-flat.y, 0.0, flat.x) / max(length(flat), 0.001);
            let facing = dot(dir, n);
            if (abs(facing) > 0.02) {
                let hit = dot(ground, n) / facing;
                if (hit > 0.0 && hit < surface) {
                    let q = dir * hit;
                    let u = dot(q.xz - ground.xz, flat) / dot(flat, flat);
                    if (u >= 0.0 && u <= 1.0) {
                        let since = (front - (run + length_ * u)) / 30.0;
                        let v = q.y - mix(ground.y, next.y, u);
                        if (since > 0.0 && v > -1.0) {
                            let ripple = noise(vec3<f32>(u * length_ * 1.6, v * 0.25 - t * 5.0, f32(i)));
                            let height = 34.0 * exp(-since * 0.9) * (0.5 + ripple);
                            let body = exp(-v / max(height * 0.35, 0.3)) * exp(-since * 0.8);
                            var tint = mix(vec3<f32>(1.0, 0.95, 0.75), vec3<f32>(0.35, 0.5, 1.0), clamp(v / 14.0, 0.0, 1.0));
                            tint = mix(tint, vec3<f32>(0.7, 0.2, 0.9), clamp(since * 0.6, 0.0, 1.0));
                            light += tint * body * (0.35 + ripple * ripple * 2.0);
                        }
                        // The head of the fire.
                        let head = abs(since * 30.0);
                        light += vec3<f32>(1.0, 0.95, 0.85) * exp(-head * 0.5) * exp(-max(v, 0.0) * 0.08) * step(0.0, v + 1.0);
                    }
                }
            }
        }
        run += length_;
    }
    return vec4<f32>(light, dim);
}

// --- the singularity ---
fn sky_behind(v: vec3<f32>) -> vec3<f32> {
    let cell = floor(v * 90.0);
    let star = step(0.985, hash(cell));
    let cloud = noise(v * 3.0) * 0.65 + noise(v * 9.0) * 0.35;
    return vec3<f32>(star) + mix(vec3<f32>(0.25, 0.05, 0.5), vec3<f32>(0.0, 0.35, 0.5), noise(v * 1.7))
        * pow(cloud, 3.0) * 1.6;
}
fn hole(pos: vec4<f32>, dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let age = fx.data[0].x;
    let grow = fx.data[0].y;
    let collapse = fx.data[0].z;
    let night = fx.data[0].w;
    let c = fx.points[0].xyz;
    var light = vec3<f32>(0.0);
    var dim = 0.55 * night;
    let sky = surface > 9000.0;
    if (sky) {
        dim = 0.9 * night;
        light = sky_behind(dir) * night;
    }
    let rs = 2.3 * grow;
    let reach = 24.0;
    let along = dot(c, dir);
    let h = along * along - dot(c, c) + reach * reach;
    if (rs > 0.05 && h > 0.0 && along + sqrt(h) > 0.0) {
        let enter = max(along - sqrt(h), 0.0);
        if (enter < surface) {
            // Follow the light as the hole bends it.
            var p = dir * enter - c;
            var v = dir;
            var travelled = enter;
            let turn = cross(p, v);
            let h2 = dot(turn, turn);
            let axis = normalize(vec3<f32>(0.18, 1.0, 0.1));
            var seen = 0.0;
            var glow = vec3<f32>(0.0);
            var swallowed = false;
            var blocked = false;
            for (var i = 0; i < 110; i++) {
                let r = length(p);
                if (r < rs) { swallowed = true; break; }
                if (r > reach + 0.5 && dot(p, v) > 0.0) { break; }
                let dt = clamp((r - rs) * 0.16, 0.12, 2.0);
                v += -1.5 * rs * h2 * p / pow(r, 5.0) * dt;
                let next = p + v * dt;
                let a = dot(p, axis);
                let b = dot(next, axis);
                travelled += dt;
                if (travelled > surface) { blocked = true; break; }
                if (a * b < 0.0) {
                    // Through the plane of the disk.
                    let q = mix(p, next, a / (a - b));
                    let qr = length(q) / rs;
                    if (qr > 1.6 && qr < 6.5) {
                        let e1 = normalize(cross(axis, vec3<f32>(0.0, 0.0, 1.0)));
                        let e2 = cross(axis, e1);
                        let ang = atan2(dot(q, e2), dot(q, e1)) - age * 9.0 / (qr * sqrt(qr));
                        let ring = vec2<f32>(cos(ang), sin(ang));
                        let gas = noise(vec3<f32>(ring * 3.0, qr * 3.5)) * 0.6 + noise(vec3<f32>(ring * 9.0, qr * 9.0)) * 0.4;
                        let body = smoothstep(1.6, 2.1, qr) * (1.0 - smoothstep(4.0, 6.5, qr));
                        // The side coming towards the eye is brighter.
                        let spin = normalize(cross(axis, q));
                        let beam = pow(1.0 - 0.45 * dot(spin, normalize(v)), 3.0);
                        var heat = mix(vec3<f32>(1.0, 0.95, 0.85), vec3<f32>(1.0, 0.5, 0.08), smoothstep(1.8, 3.4, qr));
                        heat = mix(heat, vec3<f32>(0.6, 0.08, 0.35), smoothstep(3.4, 6.0, qr));
                        let thick = clamp(body * (0.35 + gas * gas * 1.6), 0.0, 1.0);
                        glow += heat * thick * beam * (1.0 - seen) * 1.25;
                        seen += thick * (1.0 - seen) * 0.85;
                    }
                }
                p = next;
            }
            let near = exp(-max(length(cross(c, dir)) - rs * 2.6, 0.0) * 0.45);
            if (swallowed) {
                light = glow;
                dim = 1.0;
            } else if (!blocked && sky) {
                light = sky_behind(normalize(v)) * night * (1.0 - seen) + glow;
                dim = mix(dim, 1.0, seen);
            } else {
                light = light * (1.0 - seen) + glow;
                dim = mix(dim, 1.0, seen);
            }
            light += vec3<f32>(0.45, 0.2, 0.9) * near * 0.12 * grow * f32(along > 0.0 && !swallowed);
        }
    }
    // Rubble spiralling up into it.
    if (grow > 0.05) {
        for (var i = 0; i < 70; i++) {
            let n = f32(i);
            let life = fract(age * (0.16 + 0.12 * hash(vec3<f32>(n, 1.0, 2.0))) + hash(vec3<f32>(n, 3.0, 4.0)));
            let spiral = hash(vec3<f32>(n, 5.0, 6.0)) * 6.283 + life * life * 11.0;
            let wide = (4.0 + 13.0 * hash(vec3<f32>(n, 7.0, 8.0))) * (1.0 - life * life);
            let at = c + vec3<f32>(cos(spiral) * wide, -11.0 * (1.0 - life * life * life), sin(spiral) * wide);
            let t = dot(at, dir);
            if (t > 0.0 && t < surface) {
                let size = 0.34 * (1.0 - life * 0.6) * grow;
                let d = length(dir * t - at);
                if (d < size) {
                    let rock = vec3<f32>(0.09, 0.06, 0.07) + vec3<f32>(1.0, 0.45, 0.1) * pow(d / size, 4.0) * life;
                    light = rock;
                    dim = 1.0;
                } else {
                    light += vec3<f32>(1.0, 0.5, 0.15) * exp(-(d - size) * 7.0) * life * 0.25;
                }
            }
        }
    }
    // Collapse: all of it rushes back out.
    if (collapse > 0.8) {
        let b = collapse - 0.8;
        let miss = length(dir * max(along, 0.0) - c);
        if (along > 0.0) {
            light += vec3<f32>(0.75, 0.6, 1.0) * exp(-abs(miss - b * 34.0) * 0.6) * exp(-b * 1.6) * 2.0;
            if (along < surface + 8.0) {
                light += vec3<f32>(1.0, 0.9, 0.8) * exp(-b * 2.5) * 6.0 / (miss * miss * 0.3 + 1.0);
            }
        }
        light += vec3<f32>(1.0) * exp(-b * 7.0);
    } else if (collapse >= 0.0 && along > 0.0) {
        let miss = length(dir * along - c);
        light += vec3<f32>(0.8, 0.7, 1.0) * collapse * 1.4 / (miss * miss * 2.0 + 0.3);
    }
    return vec4<f32>(light, clamp(dim, 0.0, 1.0));
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / fx.screen.xy;
    let size = fx.screen.zw;
    let raw = textureLoad(depth, vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0)), 0);
    let dir = normalize(unproject(uv, 0.5));
    let surface = select(10000.0, length(unproject(uv, max(raw, 0.000001))), raw > 0.0);
    // The menu and the black hole draw on their own.
    if (fx.data[2].x > 3.5) { return aim_marker(dir, surface); }
    if (fx.data[2].x > 2.5) { return constellation(pos, dir, surface); }
    if (fx.data[2].x > 1.5) { return hole(pos, dir, surface); }
    if (fx.data[2].x > 0.5) { return menu(pos, dir, surface); }
    let age = fx.data[0].x;
    let night = fx.data[0].y;
    let nova = fx.data[0].z;
    let open = fx.data[0].w;
    clip_on = fx.data[1].x > 0.5;
    clip_at = fx.points[SPINE + 1].xyz;
    clip_n = normalize(fx.points[SPINE + 3].xyz - clip_at);
    var light = vec3<f32>(0.0);
    // Night falls while it is here.
    var dim = 0.45 * night;

    // The sky: stars and slow curtains of aurora.
    if (raw <= 0.0) {
        dim = 0.8 * night;
        let cell = floor(dir * 140.0);
        let star = step(0.994, hash(cell)) * (0.6 + 0.4 * sin(age * 3.0 + hash(cell) * 40.0));
        light += vec3<f32>(star);
        if (dir.y > 0.02) {
            let q = dir.xz / (dir.y + 0.15);
            var curtain = noise(vec3<f32>(q * 1.6 + vec2<f32>(age * 0.08, 0.0), age * 0.05));
            curtain += 0.5 * noise(vec3<f32>(q * 4.0, age * 0.2));
            let ribbon = pow(max(1.0 - abs(curtain - 0.75) * 3.0, 0.0), 3.0);
            let hue = mix(vec3<f32>(0.1, 1.0, 0.65), vec3<f32>(0.55, 0.2, 1.0), smoothstep(0.55, 0.95, curtain + dir.y * 0.3));
            light += hue * ribbon * 0.45 * smoothstep(0.02, 0.3, dir.y);
        }
        light *= night;
    }

    // The dragon.
    {
        let f = frame();
        var glow = 0.0;
        let hit = dragon(dir, f, surface, &glow);
        if (hit.t < surface) {
            let p = dir * hit.t;
            let rim = pow(1.0 - abs(dot(hit.normal, dir)), 2.0);
            // Stars fixed to the body, so it looks cut out of the night.
            let speck = step(0.975, hash(floor((p - f.root) * 7.0)));
            let cloud = noise((p - f.root) * 0.7 + vec3<f32>(age * 0.3));
            let tone = nebula(cloud * 0.7 + age * 0.03);
            var colour = tone * (0.08 + 0.3 * cloud * cloud) + tone * rim * 1.3 + vec3<f32>(speck);
            // Light running down the spine.
            let pulse = pow(0.5 + 0.5 * sin(length(p - f.head) * 2.2 - age * 7.0), 8.0);
            colour += nebula(0.55) * pulse * 0.5;
            if (hit.wing > 0.5) { colour = colour * 0.6 + tone * (0.15 + pulse * 0.35); }
            for (var s = -1.0; s < 2.0; s += 2.0) {
                let eye = f.head + f.forward * 1.1 + f.side * s * 0.95 + f.up * 0.45;
                colour += vec3<f32>(1.0, 0.85, 0.3) * exp(-length(p - eye) * 3.5) * 4.0;
            }
            let cover = select(1.0, 0.85, hit.wing > 0.5);
            light = mix(light, colour, cover);
            dim = mix(dim, 1.0, cover);
        }
        light += nebula(0.5 + 0.1 * sin(age)) * min(glow, 1.0) * 0.8;
    }

    // Stardust shed along the tail.
    for (var i = 8; i < SPINE; i += 2) {
        let k = f32(i);
        let drift = vec3<f32>(sin(age * 1.7 + k), sin(age * 1.1 + k * 2.0) - 0.8, cos(age * 1.4 + k * 3.0));
        let c = fx.points[i].xyz + drift * (0.3 + k * 0.05);
        let t = dot(c, dir);
        if (t > 0.0 && t < surface && !hidden(c)) {
            let d = length(dir * t - c);
            light += nebula(k * 0.05) * (0.012 / (d * d + 0.012));
        }
    }

    // The portal: a torn disc onto deep space.
    if (open > 0.001) {
        let facing = dot(dir, clip_n);
        if (abs(facing) > 0.001) {
            let t = dot(clip_at, clip_n) / facing;
            if (t > 0.0 && t < surface) {
                let rel = dir * t - clip_at;
                let side = normalize(cross(clip_n, vec3<f32>(0.0, 1.0, 0.0)));
                let q = vec2<f32>(dot(rel, side), dot(rel, cross(side, clip_n)));
                let r = length(q);
                let angle = atan2(q.y, q.x);
                // Cut from a circle of noise, so it joins up all the way round.
                let around = vec2<f32>(cos(angle), sin(angle));
                let ragged = noise(vec3<f32>(around * 4.0, age * 2.5)) * 1.6
                    + noise(vec3<f32>(around * 11.0, age * 5.0)) * 0.6;
                let edge = (9.0 + ragged - 1.0) * open;
                let turn = angle + r * 0.55 - age * 2.2;
                let arms = noise(vec3<f32>(vec2<f32>(cos(turn), sin(turn)) * 3.0, r * 0.45 - age * 1.5));
                let inside = 1.0 - smoothstep(edge - 0.5, edge, r);
                // Only in front of the body where the body is still behind it.
                let covered = dim > 0.999;
                if (!covered) {
                    let deep = step(0.985, hash(floor(vec3<f32>(q * 3.0 + vec2<f32>(age * 2.0, 0.0), 1.0))));
                    let swirl = nebula(arms * 0.5 + 0.55) * pow(arms, 3.0) * 1.7 * smoothstep(0.0, 4.0, r);
                    light = mix(light, swirl + vec3<f32>(deep) * 0.8, inside);
                    dim = mix(dim, 1.0, inside);
                }
                let rim = exp(-abs(r - edge) * 1.9) + exp(-abs(r - edge) * 0.45) * 0.35;
                light += mix(vec3<f32>(0.45, 0.25, 1.0), vec3<f32>(0.5, 1.0, 1.0), arms) * rim * 1.5 * open;
            }
        }
    }

    // Supernova.
    if (nova >= 0.0) {
        let ground = fx.points[SPINE + 2].xyz;
        let star = ground + vec3<f32>(0.0, 5.0, 0.0);
        let along = dot(star, dir);
        let miss = length(dir * max(along, 0.0) - star);
        let seen = along > 0.0 && along < surface + 6.0;
        if (nova < BLAST) {
            // Gathering: the dragon feeds a new star and light falls into it.
            let k = nova / BLAST;
            dim = max(dim, 0.55 * k);
            let feed = pass_distance(dir, fx.points[0].xyz, star);
            light += nebula(0.5) * exp(-feed * 4.0) * (0.6 + 0.4 * sin(nova * 40.0)) * k;
            if (seen) {
                light += vec3<f32>(1.0, 0.92, 0.8) * (0.05 + k * k * 0.5) / (miss * miss / (0.3 + k) + 0.08);
            }
            for (var i = 0; i < 48; i++) {
                let n = f32(i);
                let v = normalize(vec3<f32>(hash(vec3<f32>(n, 1.0, 0.0)), hash(vec3<f32>(n, 2.0, 0.0)), hash(vec3<f32>(n, 3.0, 0.0))) - 0.5);
                let far = (1.0 - fract(k * 1.6 + hash(vec3<f32>(n, 4.0, 0.0)))) * 13.0;
                let a = star + v * far;
                if (length(a) < surface) {
                    let d = pass_distance(dir, a, a + v * 1.6);
                    light += nebula(n * 0.021) * exp(-d * 9.0) * k;
                }
            }
            if (raw > 0.0) {
                let p = dir * surface;
                let r = distance(p.xz, ground.xz);
                let angle = atan2(p.z - ground.z, p.x - ground.x);
                let ring = exp(-abs(r - 13.0 * (1.0 - k) - 1.0) * 2.5) + exp(-abs(r - 7.0) * 3.0) * step(0.5, fract(angle * 3.82 + nova * 2.0));
                light += nebula(0.12) * ring * k * 1.4 * step(abs(p.y - ground.y), 4.0);
            }
        } else {
            let b = nova - BLAST;
            let fading = 1.0 - smoothstep(4.5, 7.0, b);
            // The fireball: turbulent gas, marched only inside its sphere.
            let radius = 17.0 * (1.0 - exp(-b * 1.7)) + b * 1.6;
            let h = along * along - dot(star, star) + radius * radius;
            if (h > 0.0) {
                let enter = max(along - sqrt(h), 0.0);
                let leave = min(along + sqrt(h), surface);
                if (leave > enter) {
                    let step_length = (leave - enter) / 24.0;
                    var gas = vec3<f32>(0.0);
                    for (var i = 0; i < 24; i++) {
                        let p = dir * (enter + (f32(i) + hash(vec3<f32>(pos.xy, b))) * step_length) - star;
                        let r = length(p) / radius;
                        let out = p / max(length(p), 0.001);
                        let churn = noise(out * 5.0 + vec3<f32>(r * 4.0 - b * 2.0)) * 0.6
                            + noise(p * 0.8 - out * b * 5.0) * 0.4;
                        // A bright core early, then a hollowing shell.
                        let hollow = smoothstep(0.0, 2.5, b);
                        let shell = max(1.0 - abs(r - 0.72 * hollow) * (2.0 + hollow * 1.5), 0.0);
                        // Hard-edged filaments with dark gaps between.
                        let density = shell * pow(smoothstep(0.32, 0.8, churn), 2.0) * 2.4;
                        let heat = clamp(r * 0.7 + b * 0.13 - (churn - 0.5) * 0.8, 0.0, 1.0);
                        var tint = mix(vec3<f32>(1.0, 0.97, 0.85), vec3<f32>(1.0, 0.55, 0.08), smoothstep(0.05, 0.4, heat));
                        tint = mix(tint, vec3<f32>(0.95, 0.1, 0.45), smoothstep(0.4, 0.68, heat));
                        tint = mix(tint, vec3<f32>(0.25, 0.15, 0.9), smoothstep(0.68, 1.0, heat));
                        gas += tint * density * step_length;
                    }
                    let glow_gas = 1.0 - exp(-gas * 0.22);
                    dim = max(dim, clamp(glow_gas.r * 0.7, 0.0, 0.7) * fading);
                    light += glow_gas * 1.35 * exp(-b * 0.12) * fading;
                }
            }
            // The core left behind.
            if (seen) {
                light += vec3<f32>(0.8, 0.9, 1.0) * exp(-b * 0.7) * fading * 0.7 / (miss * miss * 0.6 + 0.35);
            }
            // A shockwave racing out through the air.
            let front = b * 30.0;
            if (along > 0.0) {
                light += vec3<f32>(0.7, 0.85, 1.0) * exp(-abs(miss - front) * 0.9) * exp(-b * 1.5) * 1.3;
            }
            // Rays from the flash.
            if (along > 0.0) {
                let to_star = normalize(star);
                let side = normalize(cross(to_star, vec3<f32>(0.0, 1.0, 0.0)));
                let q = vec2<f32>(dot(dir, side), dot(dir, cross(side, to_star)));
                let around = q / max(length(q), 0.0001);
                let rays = pow(noise(vec3<f32>(around * 9.0, b * 1.5)), 5.0);
                light += vec3<f32>(1.0, 0.8, 0.55) * rays * exp(-length(q) * 3.0) * exp(-b * 1.4) * 4.0;
            }
            // Embers thrown out, falling.
            for (var i = 0; i < 56; i++) {
                let n = f32(i);
                let v = normalize(vec3<f32>(hash(vec3<f32>(n, 5.0, 0.0)) - 0.5, hash(vec3<f32>(n, 6.0, 0.0)) - 0.2, hash(vec3<f32>(n, 7.0, 0.0)) - 0.5));
                let speed = 8.0 + 16.0 * hash(vec3<f32>(n, 8.0, 0.0));
                // Drag slows them.
                let travelled = speed * (1.0 - exp(-b * 1.3)) / 1.3;
                let fall = vec3<f32>(0.0, 2.2 * b * b, 0.0);
                let a = star + v * travelled - fall;
                let before = star + v * max(travelled - speed * exp(-b * 1.3) * 0.12, 0.0) - fall;
                if (length(a) < surface && a.y > ground.y - 2.0) {
                    let d = pass_distance(dir, before, a);
                    light += mix(vec3<f32>(1.0, 0.75, 0.3), nebula(n * 0.018), 0.35) * exp(-d * 11.0) * exp(-b * 0.5) * fading;
                }
            }
            // The land: a ring of fire, then glowing cracks that cool.
            if (raw > 0.0) {
                let p = dir * surface;
                let r = distance(p, ground);
                let wave = b * 24.0;
                let ring = exp(-abs(r - wave) * 0.7) * exp(-b * 1.0);
                let vein = 1.0 - abs(noise((p - ground) * 0.9) * 2.0 - 1.0);
                let cracks = pow(vein, 7.0) * (1.0 - smoothstep(6.0, 15.0, r)) * step(r, wave) * exp(-b * 0.35);
                light += vec3<f32>(1.0, 0.6, 0.2) * ring * 2.0 + vec3<f32>(1.0, 0.33, 0.04) * cracks * 2.4 * fading;
            }
            light += vec3<f32>(1.0, 0.95, 0.9) * exp(-b * 6.0) * 1.1;
        }
    }
    return vec4<f32>(light, clamp(dim, 0.0, 1.0));
}
"#;
