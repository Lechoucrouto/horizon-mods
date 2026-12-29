// Gravitic Singularity: B deploys/retracts a gravity well; U collapses it.
use super::{Game, Screen};
use horizon_client::gfx::effect::SceneEffect;
use horizon_client::text::Text;
use horizon_os::time::Instant;
use std::sync::Mutex;
use winit::keyboard::KeyCode;

const CHARGE: f32 = 1.6;
const EFFECT_END: f32 = 7.5;
const WELL_RADIUS: f64 = 9.0;
const CRATER_RADIUS: f64 = 14.0;
const CRATER_DEPTH: f64 = 8.0;
const BLOCKS_PER_TICK: usize = 1800;

struct Collapse { when: Instant, target: glam::DVec3, detonated: bool }
struct Singularity { centre: glam::DVec3, born: Instant, collapse: Option<Collapse> }
static WELL: Mutex<Option<Singularity>> = Mutex::new(None);
static BLASTS: Mutex<Vec<[f64; 3]>> = Mutex::new(Vec::new());
static CRATERING: Mutex<Vec<Cell>> = Mutex::new(Vec::new());

struct Cell { at: [i32; 3], distance: f64 }

pub(super) fn key(game: &mut Game<'_>, key: KeyCode) {
    if game.screen != Screen::Playing || !matches!(key, KeyCode::KeyB | KeyCode::KeyU) { return; }
    let Some(player) = game.player.as_ref().map(|p| p.position) else { return; };
    let Some(camera) = game.player_camera_entity() else { return; };
    let yaw = f64::from(camera.y_rot).to_radians();
    let pitch = f64::from(camera.x_rot).to_radians();
    let flat = glam::DVec3::new(-yaw.sin(), 0.0, yaw.cos());
    let look = flat * pitch.cos() - glam::DVec3::Y * pitch.sin();
    let feet = glam::DVec3::new(player.x, player.y, player.z);
    let mut well = WELL.lock().unwrap_or_else(|e| e.into_inner());

    match key {
        KeyCode::KeyB => {
            if well.is_some() {
                *well = None;
                game.send_overlay_message(Text::literal("Gravity well disengaged."));
            } else {
                *well = Some(Singularity {
                    centre: feet + flat * 7.0 + glam::DVec3::Y * 2.8,
                    born: Instant::now(),
                    collapse: None,
                });
                game.send_overlay_message(Text::literal("SINGULARITY ONLINE — U to collapse."));
            }
        }
        KeyCode::KeyU => {
            let Some(w) = well.as_mut() else { return; };
            if w.collapse.is_some() { return; }
            let eye = feet + glam::DVec3::Y * 1.62;
            let far = eye + look * 96.0;
            let v = |a: glam::DVec3| horizon_core::geometry::Vec3::new(a.x, a.y, a.z);
            let hit = game.mob_world_base(&[]).clip_block(v(eye), v(far));
            let mut target = hit.map_or(far, |h| glam::DVec3::new(h.x, h.y, h.z));
            if target.distance(feet) < CRATER_RADIUS + 5.0 {
                target = feet + flat * (CRATER_RADIUS + 5.0);
            }
            w.collapse = Some(Collapse { when: Instant::now(), target, detonated: false });
            game.send_overlay_message(Text::literal(if game.integrated.is_some() {
                "EVENT HORIZON — collapse initiated."
            } else {
                "EVENT HORIZON — visual collapse (world damage requires single-player host)."
            }));
        }
        _ => {}
    }
}

fn crater(centre: [f64; 3]) -> Vec<Cell> {
    let [cx, cy, cz] = centre.map(|v| v.floor() as i32);
    let r = CRATER_RADIUS;
    let depth = CRATER_DEPTH;
    let reach = r.ceil() as i32 + 1;
    let mut cells = Vec::new();
    for x in -reach..=reach {
        for y in -(depth.ceil() as i32)..=5 {
            for z in -reach..=reach {
                let (dx, dy, dz) = (f64::from(x), f64::from(y), f64::from(z));
                let vertical = if dy < 0.0 { depth } else { 5.0 };
                let q = (dx / r).powi(2) + (dy / vertical).powi(2) + (dz / r).powi(2);
                if q <= 1.0 {
                    cells.push(Cell { at: [cx + x, cy + y, cz + z], distance: dx * dx + dy * dy + dz * dz });
                }
            }
        }
    }
    cells.sort_by(|a, b| b.distance.total_cmp(&a.distance));
    cells
}

pub(super) fn server_tick(game: &mut Game<'_>) {
    let blasts = std::mem::take(&mut *BLASTS.lock().unwrap_or_else(|e| e.into_inner()));
    for [x, y, z] in blasts {
        if let Err(error) = game.explode([x, y + 1.0, z], 8.0, super::explosion::ExplosionSource::default()) {
            log::warn!("Singularity: explosion failed: {error}");
        }
        if game.ui.rules.bool("mob_griefing") {
            *CRATERING.lock().unwrap_or_else(|e| e.into_inner()) = crater([x, y, z]);
        }
    }
    let mut cells = CRATERING.lock().unwrap_or_else(|e| e.into_inner());
    if cells.is_empty() { return; }
    // Copy the block-state IDs out of the registry so no immutable borrow of
    // `game.pack` remains while `place_state` mutably borrows `game`.
    let (air, deepslate) = {
        let registry = &game.pack.assets.registry;
        let [Some(air), Some(deepslate)] = [
            registry.default_state("minecraft:air"),
            registry.default_state("minecraft:deepslate"),
        ] else {
            cells.clear();
            return;
        };
        (air, deepslate)
    };
    let mut changed = 0;
    while changed < BLOCKS_PER_TICK {
        let Some(cell) = cells.pop() else { break; };
        let old = game.world.block(cell.at[0], cell.at[1], cell.at[2]);
        if game.world.is_air(old) { continue; }
        // Keep this registry lookup in its own scope; its borrow must end
        // before the mutable `place_state` call below.
        let protected = {
            let registry = &game.pack.assets.registry;
            registry.state(old).is_some_and(|s| {
                ["bedrock", "barrier", "command_block", "reinforced"]
                    .iter()
                    .any(|n| s.name.contains(n))
            })
        };
        if protected { continue; }
        let remove = cell.distance >= 30.0;
        let state = if remove { air } else { deepslate };
        if game.place_state(cell.at, state, remove, true).is_ok() { changed += 1; }
    }
}

pub(super) fn frame(game: &mut Game<'_>) {
    let singleplayer = game.integrated.is_some();
    let mut guard = WELL.lock().unwrap_or_else(|e| e.into_inner());
    if game.player.is_none() { *guard = None; }
    let player = game.player.as_ref().map(|p| p.position);
    let effect = guard.as_mut().zip(player).map(|(well, p)| {
        let feet = glam::DVec3::new(p.x, p.y, p.z);
        let age = well.born.elapsed().as_secs_f32();
        let centre = feet + (well.centre - feet) * 0.72;
        well.centre = centre;
        let collapse_age = well.collapse.as_ref().map_or(-1.0, |c| c.when.elapsed().as_secs_f32());
        let target = well.collapse.as_ref().map_or(centre, |c| c.target);
        if let Some(c) = &mut well.collapse {
            if !c.detonated && collapse_age >= CHARGE {
                c.detonated = true;
                if singleplayer {
                    BLASTS.lock().unwrap_or_else(|e| e.into_inner()).push(c.target.to_array());
                }
            }
        }
        let mut points = vec![(centre, WELL_RADIUS as f32), (target, 0.0)];
        while points.len() < 42 { points.push((centre, 0.0)); }
        if collapse_age > EFFECT_END { well.collapse = None; }
        let mut data = [0.0; 16];
        data[0] = age;
        data[1] = collapse_age;
        SceneEffect { shader: SHADER, data, points }
    });
    if let Some(renderer) = &mut game.renderer { renderer.set_scene_effect(effect); }
}

const SHADER: &str = r#"
struct Effect { inverse: mat4x4<f32>, screen: vec4<f32>, data: array<vec4<f32>, 4>, points: array<vec4<f32>, 48> }
@group(0) @binding(0) var<uniform> fx: Effect;
@group(0) @binding(1) var depth: texture_depth_2d;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
 let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)); return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}
fn unproject(uv: vec2<f32>, d: f32) -> vec3<f32> {
 let h = fx.inverse * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0); return h.xyz / h.w;
}
fn hash(p: vec3<f32>) -> f32 { return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453); }
fn noise(p: vec3<f32>) -> f32 {
 let i = floor(p); var f = fract(p); f = f * f * (3.0 - 2.0 * f);
 let a = mix(hash(i), hash(i + vec3<f32>(1.0,0.0,0.0)), f.x);
 let b = mix(hash(i + vec3<f32>(0.0,1.0,0.0)), hash(i + vec3<f32>(1.0,1.0,0.0)), f.x);
 let c = mix(hash(i + vec3<f32>(0.0,0.0,1.0)), hash(i + vec3<f32>(1.0,0.0,1.0)), f.x);
 let d = mix(hash(i + vec3<f32>(0.0,1.0,1.0)), hash(i + vec3<f32>(1.0,1.0,1.0)), f.x);
 return mix(mix(a,b,f.y), mix(c,d,f.y), f.z);
}
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
 let uv = pos.xy / fx.screen.xy;
 let z = textureLoad(depth, vec2<i32>(pos.xy), 0);
 let eye = unproject(uv, 1.0); let surface = unproject(uv, z);
 let ray = normalize(surface - eye);
 let centre = fx.points[0].xyz; let rel = centre - eye;
 let along = dot(rel, ray); let miss = length(rel - ray * max(along, 0.0));
 let age = fx.data[0].x; let collapse = fx.data[0].y;
 var rgb = vec3<f32>(0.0); var dim = 0.0;
 // A dark spherical core, edged by a violently rotating accretion ring.
 let radius = 3.2;
 if (along > 0.0 && along < length(surface-eye) + 8.0) {
   let core = exp(-miss * miss * 2.0);
   let ring_r = abs(miss - 5.0);
   let swirl = noise(vec3<f32>(miss * 0.7, atan2(rel.z, rel.x) * 3.0 - age * 3.0, age * 0.4));
   let band = exp(-ring_r * (1.3 + swirl * 1.2));
   let hot = mix(vec3<f32>(0.06,0.12,0.32), vec3<f32>(0.12,0.9,1.0), swirl);
   rgb += hot * band * (1.4 + 0.35 * sin(age * 5.0 + miss));
   rgb += vec3<f32>(0.015,0.025,0.055) * core;
   dim = max(dim, core * 0.92);
   let halo = exp(-abs(miss - 7.2) * 0.65);
   rgb += vec3<f32>(0.08,0.35,0.95) * halo * 0.42;
 }
 // Lens-like radial streaks and orbiting sparks.
 let angle = atan2(rel.y, rel.x);
 let streak = pow(max(0.0, 0.5 + 0.5 * sin(angle * 11.0 - age * 4.0 + miss)), 14.0);
 rgb += vec3<f32>(0.12,0.55,1.0) * streak * exp(-abs(miss - 8.0) * 0.32) * 0.7;
 for (var i = 0; i < 20; i++) {
   let fi = f32(i); let a = age * (0.7 + hash(vec3<f32>(fi,1.0,0.0))) + fi * 0.314;
   let orbit = centre + vec3<f32>(cos(a) * 5.8, sin(a * 1.7) * 1.2, sin(a) * 5.8);
   let d = length(orbit - (eye + ray * along));
   rgb += vec3<f32>(0.12,0.65,1.0) * exp(-d * 2.5) * 0.65;
 }
 if (collapse >= 0.0) {
   let k = clamp(collapse / 1.6, 0.0, 1.0);
   let target = fx.points[1].xyz;
   let tr = target - eye; let ta = dot(tr, ray); let tm = length(tr - ray * max(ta,0.0));
   let charge = exp(-tm * (1.0 + k * 2.0));
   rgb += vec3<f32>(0.3,0.8,1.0) * charge * k * 2.0;
   let pulse = exp(-abs(tm - (1.0-k)*9.0) * 1.3) * k;
   rgb += vec3<f32>(0.2,0.75,1.0) * pulse * 1.8;
   if (collapse > 1.6) {
     let t = collapse - 1.6;
     let wave = exp(-abs(tm - t * 26.0) * 0.8) * exp(-t * 0.8);
     let flash = exp(-tm * 0.12) * exp(-t * 2.0);
     rgb += vec3<f32>(0.45,0.85,1.0) * wave * 2.4 + vec3<f32>(0.65,0.9,1.0) * flash;
     dim = max(dim, flash * 0.8);
   }
 }
 return vec4<f32>(rgb, clamp(dim,0.0,0.94));
}
"#;
