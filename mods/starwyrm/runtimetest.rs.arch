// Starwyrm: the dragon's flight and its supernova are worked out here;
// `SHADER` draws them.
use super::{Game, Screen};
use horizon_client::gfx::effect::SceneEffect;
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

pub(super) fn key(game: &mut Game<'_>, key: KeyCode) {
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

const CRATER_SCALE: f64 = 3.0;

/// Every block the blast reaches, the farthest first.
fn crater(centre: [f64; 3]) -> Vec<Cell> {
    let (base_radius, base_depth, base_height) = CRATER;
    let radius = base_radius * CRATER_SCALE;
    let depth = base_depth * CRATER_SCALE;
    let height = base_height * CRATER_SCALE;

    let [cx, cy, cz] = centre.map(|v| v.floor() as i32);
    let reach = radius.ceil() as i32 + 2;
    let mut cells = Vec::new();

    for x in -reach..=reach {
        for y in -(depth.ceil() as i32) - 2..=height.ceil() as i32 {
            for z in -reach..=reach {
                let (dx, dy, dz) = (f64::from(x), f64::from(y), f64::from(z));
                let tall = if dy < 0.0 { depth } else { height };
                let q = (dx / radius).powi(2) + (dy / tall).powi(2) + (dz / radius).powi(2);
                // Keep the ragged edge roughly the same block scale as the crater grows.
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

pub(super) fn frame(game: &mut Game<'_>) {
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
// A molten eclipse palette: ember, brass, and glacial cyan.
fn nebula(t: f32) -> vec3<f32> {
    let phase = 6.28318 * (vec3<f32>(0.02, 0.31, 0.57) + t);
    let wave = 0.5 + 0.5 * cos(phase);
    return mix(vec3<f32>(0.95, 0.12, 0.035), vec3<f32>(0.12, 0.78, 0.92), wave.y) * (0.72 + 0.28 * wave.z)
        + vec3<f32>(0.18, 0.055, 0.025) * wave.x;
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
            let elbow = f.root + out * 7.2 + lift * 2.5 - back * 1.8;
            let tip = f.root + out * 17.5 + lift * 5.2 + back * 3.8;
            let mid = f.root + out * 10.2 + lift * 1.8 + back * 8.5;
            let rear = f.root + out * 4.0 + lift * 0.8 + back * 7.2;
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

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / fx.screen.xy;
    let size = fx.screen.zw;
    let raw = textureLoad(depth, vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0)), 0);
    let dir = normalize(unproject(uv, 0.5));
    let surface = select(10000.0, length(unproject(uv, max(raw, 0.000001))), raw > 0.0);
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

    // The sky: a dark eclipse vault, with copper and cyan aurora ribbons.
    if (raw <= 0.0) {
        dim = 0.8 * night;
        let cell = floor(dir * 185.0);
        let hstar = hash(cell);
        let star = step(0.991, hstar) * (0.55 + 0.45 * sin(age * 2.2 + hstar * 55.0));
        let star_tint = mix(vec3<f32>(0.35, 0.75, 1.0), vec3<f32>(1.0, 0.48, 0.18), step(0.72, hstar));
        light += star_tint * star;
        if (dir.y > 0.02) {
            let q = dir.xz / (dir.y + 0.15);
            var curtain = noise(vec3<f32>(q * 1.6 + vec2<f32>(age * 0.08, 0.0), age * 0.05));
            curtain += 0.5 * noise(vec3<f32>(q * 4.0, age * 0.2));
            let ribbon = pow(max(1.0 - abs(curtain - 0.75) * 3.0, 0.0), 3.0);
            let hue = mix(vec3<f32>(1.0, 0.19, 0.045), vec3<f32>(0.08, 0.72, 1.0), smoothstep(0.48, 0.9, curtain + dir.y * 0.3));
            light += hue * ribbon * 0.58 * smoothstep(0.02, 0.3, dir.y);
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
            let rim = pow(1.0 - abs(dot(hit.normal, dir)), 2.8);
            // Scale-like facets and scattered sparks across the hide.
            let local = p - f.root;
            let grain = noise(local * 1.15 + vec3<f32>(age * 0.08));
            let scales = pow(1.0 - abs(fract(local.x * 1.7 + grain * 0.8) - 0.5) * 2.0, 7.0);
            let speck = step(0.982, hash(floor(local * 9.0)));
            let tone = nebula(grain * 0.72 + age * 0.018);
            var colour = tone * (0.12 + 0.34 * grain * grain)
                + vec3<f32>(0.95, 0.22, 0.055) * scales * 0.22
                + tone * rim * 1.75 + vec3<f32>(speck);
            // A hot filament travels beneath the scales.
            let pulse = pow(0.5 + 0.5 * sin(length(p - f.head) * 1.65 - age * 5.5), 10.0);
            colour += vec3<f32>(1.0, 0.48, 0.12) * pulse * 0.8;
            if (hit.wing > 0.5) {
                colour = colour * 0.48 + tone * (0.18 + pulse * 0.28)
                    + vec3<f32>(0.04, 0.55, 0.8) * scales * 0.25;
            }
            for (var s = -1.0; s < 2.0; s += 2.0) {
                let eye = f.head + f.forward * 1.1 + f.side * s * 0.95 + f.up * 0.45;
                colour += vec3<f32>(0.1, 0.85, 1.0) * exp(-length(p - eye) * 3.5) * 5.0;
            }
            let cover = select(1.0, 0.85, hit.wing > 0.5);
            light = mix(light, colour, cover);
            dim = mix(dim, 1.0, cover);
        }
        light += mix(vec3<f32>(1.0, 0.16, 0.035), vec3<f32>(0.08, 0.72, 1.0), 0.5 + 0.5 * sin(age * 0.7))
            * min(glow, 1.0) * 0.95;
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
                let ragged = noise(vec3<f32>(around * 5.0, age * 2.0)) * 2.0
                    + noise(vec3<f32>(around * 13.0, age * 4.0)) * 0.85;
                let edge = (8.0 + ragged - 1.4) * open;
                let turn = angle - r * 0.72 + age * 1.8;
                let arms = noise(vec3<f32>(vec2<f32>(cos(turn), sin(turn)) * 3.0, r * 0.45 - age * 1.5));
                let inside = 1.0 - smoothstep(edge - 0.5, edge, r);
                // Only in front of the body where the body is still behind it.
                let covered = dim > 0.999;
                if (!covered) {
                    let deep = step(0.985, hash(floor(vec3<f32>(q * 3.0 + vec2<f32>(age * 2.0, 0.0), 1.0))));
                    let swirl = mix(vec3<f32>(0.95, 0.12, 0.025), vec3<f32>(0.03, 0.7, 1.0), arms)
                        * pow(max(arms, 0.0), 2.0) * 2.1 * smoothstep(0.0, 4.0, r);
                    light = mix(light, swirl + vec3<f32>(deep) * 0.65, inside);
                    dim = mix(dim, 1.0, inside);
                }
                let rim = exp(-abs(r - edge) * 1.9) + exp(-abs(r - edge) * 0.45) * 0.35;
                light += mix(vec3<f32>(1.0, 0.18, 0.035), vec3<f32>(0.12, 0.9, 1.0), arms) * rim * 1.9 * open;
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
                        var tint = mix(vec3<f32>(1.0, 0.98, 0.78), vec3<f32>(1.0, 0.38, 0.035), smoothstep(0.03, 0.34, heat));
                        tint = mix(tint, vec3<f32>(0.9, 0.045, 0.025), smoothstep(0.34, 0.65, heat));
                        tint = mix(tint, vec3<f32>(0.025, 0.42, 0.95), smoothstep(0.65, 1.0, heat));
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
                light += vec3<f32>(1.0, 0.28, 0.08) * exp(-abs(miss - front) * 0.9) * exp(-b * 1.5) * 1.55;
            }
            // Rays from the flash.
            if (along > 0.0) {
                let to_star = normalize(star);
                let side = normalize(cross(to_star, vec3<f32>(0.0, 1.0, 0.0)));
                let q = vec2<f32>(dot(dir, side), dot(dir, cross(side, to_star)));
                let around = q / max(length(q), 0.0001);
                let rays = pow(noise(vec3<f32>(around * 9.0, b * 1.5)), 5.0);
                light += mix(vec3<f32>(1.0, 0.32, 0.06), vec3<f32>(0.12, 0.78, 1.0), rays)
                    * rays * exp(-length(q) * 3.0) * exp(-b * 1.4) * 4.5;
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
                    light += mix(vec3<f32>(1.0, 0.28, 0.045), vec3<f32>(0.12, 0.72, 1.0), hash(vec3<f32>(n, 9.0, 0.0)))
                        * exp(-d * 11.0) * exp(-b * 0.5) * fading;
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
                light += vec3<f32>(1.0, 0.28, 0.035) * ring * 2.2
                    + vec3<f32>(1.0, 0.72, 0.18) * cracks * 2.8 * fading;
            }
            light += vec3<f32>(1.0, 0.95, 0.9) * exp(-b * 6.0) * 1.1;
        }
    }
    return vec4<f32>(light, clamp(dim, 0.0, 1.0));
}
"#;