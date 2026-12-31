// The Pale Engine: a world-scale event horizon with an enormous, staged
// destructive impact. All authoritative block edits run on the built-in
// server; the scene effect is deliberately self-contained.

use super::native_world_edit::{NativeBlockEdit, NativeBlockRun};
use super::starwyrm_api::{Ability, AbilityInfo, EffectBuilder, IconStyle, Rgb};
use super::Game;
use glam::DVec3;
use horizon_client::text::Text;
use horizon_os::time::Instant;
use std::sync::Mutex;
use winit::keyboard::KeyCode;

/// The horizontal radius is over three times the Unmaking's radius. With the
/// vertical semi-axis this affects roughly eighteen times the Unmaking's
/// nominal spherical volume.
const RADIUS: f64 = 224.0;
const VERTICAL_RADIUS: f64 = 136.0;
const SHELL: f64 = 16.0;
const MIN_DISTANCE: f64 = RADIUS + 30.0;
const CHARGE: f64 = 6.2;
const FLASH: f64 = 2.4;
const LIFETIME: f64 = 34.0;
const CHUNKS_PER_TICK: usize = 10;

struct Event {
    born: Instant,
    centre: DVec3,
    detonated: bool,
    /// Sorted farthest-first so popping expands the destruction wave outward.
    chunks: Vec<[i32; 2]>,
}

enum State {
    Aiming { opened: Instant },
    Fired(Event),
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

/// Returns the crosshair target and the player's feet position. The target is
/// kept outside the event horizon so the caster gets to witness the impact.
fn aim_point(game: &mut Game<'_>) -> Option<(DVec3, DVec3)> {
    let player = game.player.as_ref()?;
    let feet = DVec3::new(player.position.x, player.position.y, player.position.z);
    let camera = game.player_camera_entity()?;
    let (yaw, pitch) = (
        f64::from(camera.y_rot).to_radians(),
        f64::from(camera.x_rot).to_radians(),
    );
    let flat = DVec3::new(-yaw.sin(), 0.0, yaw.cos());
    let look = flat * pitch.cos() - DVec3::Y * pitch.sin();
    let eye = feet + DVec3::Y * 1.62;
    let far = eye + look * (RADIUS * 1.65);
    let vector = |point: DVec3| {
        horizon_core::geometry::Vec3::new(point.x, point.y, point.z)
    };
    let hit = game.mob_world_base(&[]).clip_block(vector(eye), vector(far));
    let mut centre = hit.map_or(far, |point| DVec3::new(point.x, point.y, point.z));

    let horizontal = DVec3::new(centre.x - feet.x, 0.0, centre.z - feet.z);
    if horizontal.length() < MIN_DISTANCE {
        let safe = flat * MIN_DISTANCE;
        centre.x = feet.x + safe.x;
        centre.z = feet.z + safe.z;
        if hit.is_none() {
            centre.y = feet.y - 12.0;
        }
    }
    Some((centre, feet))
}

fn queue_chunks(centre: DVec3) -> Vec<[i32; 2]> {
    let cx = centre.x.floor() as i32;
    let cz = centre.z.floor() as i32;
    let reach = RADIUS.ceil() as i32;
    let min_x = (cx - reach).div_euclid(16);
    let max_x = (cx + reach).div_euclid(16);
    let min_z = (cz - reach).div_euclid(16);
    let max_z = (cz + reach).div_euclid(16);
    let mut chunks = Vec::new();
    for x in min_x..=max_x {
        for z in min_z..=max_z {
            let px = f64::from(x * 16 + 8 - cx);
            let pz = f64::from(z * 16 + 8 - cz);
            if px * px + pz * pz <= (RADIUS + 12.0).powi(2) {
                chunks.push([x, z]);
            }
        }
    }
    chunks.sort_unstable_by_key(|[x, z]| {
        let dx = i64::from(*x * 16 + 8 - cx);
        let dz = i64::from(*z * 16 + 8 - cz);
        dx * dx + dz * dz
    });
    chunks.reverse();
    chunks
}

fn chunk_edit(game: &Game<'_>, centre: DVec3, [chunk_x, chunk_z]: [i32; 2]) -> NativeBlockEdit {
    let cx = centre.x.floor() as i32;
    let cy = centre.y.floor() as i32;
    let cz = centre.z.floor() as i32;
    let mut runs = Vec::with_capacity(256);

    for x in chunk_x * 16..chunk_x * 16 + 16 {
        for z in chunk_z * 16..chunk_z * 16 + 16 {
            let dx = f64::from(x - cx);
            let dz = f64::from(z - cz);
            let radial_sq = dx * dx + dz * dz;
            let shape = 1.0 - radial_sq / (RADIUS * RADIUS);
            if shape <= 0.0 {
                continue;
            }

            let half_height = VERTICAL_RADIUS * shape.sqrt();
            let mut low = (f64::from(cy) - half_height).floor() as i32;
            let high = (f64::from(cy) + half_height).ceil() as i32;
            if high < low {
                continue;
            }

            // Preserve a contiguous bedrock floor at the lower edge, matching
            // the existing Unmaking edit path.
            while low < high
                && game
                    .pack
                    .assets
                    .registry
                    .state(game.world.block(x, low, z))
                    .is_some_and(|state| state.name.contains("bedrock"))
            {
                low += 1;
            }
            if low > high {
                continue;
            }

            let radial = radial_sq.sqrt();
            let block = if radial > RADIUS - SHELL {
                let pattern = (x * 31 + z * 17).rem_euclid(13);
                if pattern == 0 {
                    3 // magma block
                } else if pattern < 5 {
                    1 // crying obsidian
                } else {
                    2 // blackstone
                }
            } else {
                0 // air: the interior is gone
            };
            runs.push(NativeBlockRun {
                x,
                z,
                y: low,
                height: (high - low + 1) as u32,
                surface: None,
                block,
                only: None,
            });
        }
    }

    NativeBlockEdit {
        palette: [
            "minecraft:air",
            "minecraft:crying_obsidian",
            "minecraft:blackstone",
            "minecraft:magma_block",
        ]
        .iter()
        .map(|name| (*name).to_owned())
        .collect(),
        runs,
        ..Default::default()
    }
}

fn detonate(game: &mut Game<'_>, event: &mut Event) {
    event.detonated = true;
    if game.integrated.is_none() {
        return;
    }

    event.chunks = if game.ui.rules.bool("mob_griefing") {
        queue_chunks(event.centre)
    } else {
        Vec::new()
    };

    let source = super::explosion::ExplosionSource::default();
    let c = event.centre;
    if let Err(error) = game.explode([c.x, c.y + 2.0, c.z], 48.0, source) {
        log::warn!("Starwyrm: the Pale Engine's core blast failed: {error}");
    }

    // Eight secondary ruptures turn the perimeter into a cascading ring.
    for i in 0..8 {
        let angle = i as f64 * std::f64::consts::TAU / 8.0;
        let at = c
            + DVec3::new(
                angle.cos() * RADIUS * 0.54,
                (angle * 2.7).sin() * VERTICAL_RADIUS * 0.28,
                angle.sin() * RADIUS * 0.54,
            );
        let source = super::explosion::ExplosionSource::default();
        if let Err(error) = game.explode([at.x, at.y, at.z], 18.0, source) {
            log::debug!("Starwyrm: a Pale Engine perimeter rupture failed: {error}");
        }
    }
}

fn tick_event(game: &mut Game<'_>, event: &mut Event) {
    let age = event.born.elapsed().as_secs_f64();
    let c = event.centre;

    // The attraction intensifies as the final six seconds approach.
    if game.integrated.is_some() && age < CHARGE + 1.0 {
        let strength = 0.035 + 0.20 * (age / CHARGE).clamp(0.0, 1.0);
        for mob in &mut game.mobs {
            let mob_position = DVec3::new(mob.position.x, mob.position.y, mob.position.z);
            let delta = c - mob_position;
            let distance = delta.length();
            if distance > 2.0 && distance < RADIUS * 1.55 {
                let falloff = 1.0 - distance / (RADIUS * 1.55);
                let pull = strength * (0.3 + falloff * falloff * 2.5) / distance.sqrt();
                mob.velocity.x += delta.x * pull;
                mob.velocity.y += delta.y * pull + falloff * 0.025;
                mob.velocity.z += delta.z * pull;
            }
        }
    }

    if age >= CHARGE && !event.detonated {
        detonate(game, event);
    }

    if event.detonated && game.integrated.is_some() {
        if !game.ui.rules.bool("mob_griefing") {
            event.chunks.clear();
        } else {
            let dimension = game.dim.id().to_owned();
            for _ in 0..CHUNKS_PER_TICK {
                let Some(chunk) = event.chunks.pop() else {
                    break;
                };
                let edit = chunk_edit(game, c, chunk);
                if edit.runs.is_empty() {
                    continue;
                }
                if let Err(error) = game.native_edit_blocks(&dimension, &edit) {
                    log::warn!("Starwyrm: a Pale Engine chunk could not be erased: {error}");
                }
            }
        }
    }
}

pub struct PaleEngine;

impl Ability for PaleEngine {
    const INFO: AbilityInfo = AbilityInfo::new(
        "pale-engine",
        "The Pale Engine",
        "A 448-block event horizon. The world is only fuel.",
        IconStyle::custom(
            Rgb::new(0.10, 0.95, 1.0),
            Rgb::new(1.0, 0.08, 0.52),
        ),
    );

    fn on_activate(game: &mut Game<'_>) {
        let mut state = lock(&STATE);
        if state.is_some() {
            game.send_overlay_message(Text::literal("The Pale Engine is already unfolding"));
            return;
        }
        *state = Some(State::Aiming { opened: Instant::now() });
        game.send_overlay_message(Text::literal(
            "THE PALE ENGINE: left-click to condemn a point. Right-click or B to withdraw",
        ));
    }

    fn on_key(_game: &mut Game<'_>, key: KeyCode) -> bool {
        if key != KeyCode::KeyB {
            return false;
        }
        let mut state = lock(&STATE);
        if matches!(state.as_ref(), Some(State::Aiming { .. })) {
            *state = None;
            true
        } else {
            matches!(state.as_ref(), Some(State::Fired(_)))
        }
    }

    fn on_click(game: &mut Game<'_>, left: bool, pressed: bool) -> bool {
        let mut state = lock(&STATE);
        if !matches!(state.as_ref(), Some(State::Aiming { .. })) {
            return false;
        }
        if !pressed {
            return true;
        }
        if !left {
            *state = None;
            game.send_overlay_message(Text::literal("The Pale Engine has been withdrawn"));
            return true;
        }
        let Some((centre, _)) = aim_point(game) else {
            return true;
        };
        *state = Some(State::Fired(Event {
            born: Instant::now(),
            centre,
            detonated: false,
            chunks: Vec::new(),
        }));
        game.send_overlay_message(Text::literal(if game.integrated.is_some() {
            "A singularity is forming. You have 6.2 seconds. RUN."
        } else {
            "A singularity is forming. Visual-only on a remote server. RUN."
        }));
        true
    }

    fn on_frame(game: &mut Game<'_>, _batch: &mut horizon_client::hud::HudBatch)
        -> Option<horizon_client::gfx::effect::SceneEffect>
    {
        let mut state = lock(&STATE);
        let finished = match state.as_ref() {
            Some(State::Fired(event)) => {
                event.born.elapsed().as_secs_f64() > LIFETIME && event.chunks.is_empty()
            }
            _ => false,
        };
        if finished {
            *state = None;
            return None;
        }
        let (centre, feet, age, stage, intensity) = match state.as_mut()? {
            State::Aiming { opened } => {
                let (centre, feet) = aim_point(game)?;
                (centre, feet, opened.elapsed().as_secs_f32(), 0.0, 0.35)
            }
            State::Fired(event) => {
                let age = event.born.elapsed().as_secs_f32();
                let stage = if age < CHARGE as f32 {
                    1.0
                } else if age < (CHARGE + FLASH) as f32 {
                    2.0
                } else {
                    3.0
                };
                let intensity = if stage == 1.0 {
                    (age / CHARGE as f32).clamp(0.0, 1.0)
                } else if stage == 2.0 {
                    1.0
                } else {
                    (1.0 - (age - (CHARGE + FLASH) as f32) / 22.0).clamp(0.0, 1.0)
                };
                let feet = game.player.as_ref().map_or(event.centre + DVec3::Y, |p| {
                    DVec3::new(p.position.x, p.position.y, p.position.z)
                });
                (event.centre, feet, age, stage, intensity)
            }
        };

        Some(
            EffectBuilder::new(SHADER)
                .data(0, age)
                .data(1, intensity)
                .data(2, stage)
                .data(3, CHARGE as f32)
                .data(4, RADIUS as f32)
                .data(5, VERTICAL_RADIUS as f32)
                .data(6, FLASH as f32)
                .points(vec![(centre, 0.0), (feet, 0.0)])
                .build(),
        )
    }

    fn on_server_tick(game: &mut Game<'_>) {
        let mut state = lock(&STATE);
        let finished = if let Some(State::Fired(event)) = state.as_mut() {
            tick_event(game, event);
            event.born.elapsed().as_secs_f64() > LIFETIME && event.chunks.is_empty()
        } else {
            false
        };
        if finished {
            *state = None;
        }
    }
}

const SHADER: &str = r#"
struct Effect {
    inverse: mat4x4<f32>,
    screen: vec4<f32>,
    data: array<vec4<f32>, 4>,
    points: array<vec4<f32>, 48>,
}
@group(0) @binding(0) var<uniform> fx: Effect;
@group(0) @binding(1) var depth: texture_depth_2d;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn unproject(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let h = fx.inverse * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    return h.xyz / h.w;
}

fn hash3(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    let a = mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), f.x);
    let b = mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), f.x);
    let c = mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), f.x);
    let d = mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), f.x);
    return mix(mix(a, b, f.y), mix(c, d, f.y), f.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    var q = p;
    var value = 0.0;
    var weight = 0.5;
    for (var i = 0; i < 5; i++) {
        value += noise3(q) * weight;
        q = q * 2.03 + vec3<f32>(13.1, 7.7, 19.3);
        weight *= 0.5;
    }
    return value;
}

// A deliberately alien palette: cyan plasma -> ultraviolet -> hot magenta.
fn spectrum(t: f32) -> vec3<f32> {
    return 0.52 + 0.48 * cos(6.28318 * (vec3<f32>(0.0, 0.31, 0.68) + t));
}

fn ray_sphere(dir: vec3<f32>, centre: vec3<f32>, radius: f32) -> f32 {
    let along = dot(centre, dir);
    let h = along * along - dot(centre, centre) + radius * radius;
    if (h <= 0.0 || along <= 0.0) { return -1.0; }
    return max(along - sqrt(h), 0.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / fx.screen.xy;
    let size = fx.screen.zw;
    let raw = textureLoad(depth, vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0)), 0);
    let ray = normalize(unproject(uv, 0.5));
    let surface = select(10000.0, length(unproject(uv, max(raw, 0.000001))), raw > 0.0);
    let world = ray * surface;
    let age = fx.data[0].x;
    let intensity = fx.data[0].y;
    let stage = fx.data[0].z;
    let charge_time = fx.data[0].w;
    let event_radius = fx.data[1].x;
    let vertical_radius = fx.data[1].y;
    let flash_time = fx.data[1].z;
    let centre = fx.points[0].xyz;
    let caster = fx.points[1].xyz;
    let along = dot(centre, ray);
    let closest = ray * max(along, 0.0);
    let miss = length(closest - centre);
    let centre_distance = max(length(centre), 0.001);
    let centre_dir = centre / centre_distance;
    let angular = acos(clamp(dot(ray, centre_dir), -1.0, 1.0));
    let aspect = fx.screen.x / max(fx.screen.y, 1.0);
    let screen = (uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let screen_radius = length(screen);

    var light = vec3<f32>(0.0);
    var dim = 0.0;
    let time = age;
    let charge = select(0.0, smoothstep(0.0, charge_time, time), stage == 1.0);
    let impact = select(0.0, 1.0, stage == 2.0);
    let aftermath = select(0.0, intensity, stage == 3.0);
    let horizon = 7.0 + 8.0 * charge + 2.0 * impact;
    let halo = exp(-abs(miss - horizon * 1.58) * 0.22);
    let corona = exp(-abs(miss - horizon * 2.45) * 0.075);

    // ---------------------------------------------------------------------
    // PRE: depth-aware world-space singularity, accretion disk and debris.
    // ---------------------------------------------------------------------
    if (stage > 0.0) {
        let horizon_hit = ray_sphere(ray, centre, horizon);
        if (horizon_hit > 0.0 && horizon_hit < surface) {
            light = vec3<f32>(0.0);
            dim = 1.0;
        }

        // The disk is intersected as a tilted plane, then shaded with several
        // independently animated turbulence scales and relativistic bands.
        let axis = normalize(vec3<f32>(0.21, 1.0, 0.16));
        let denominator = dot(ray, axis);
        if (abs(denominator) > 0.001) {
            let disk_t = dot(centre, axis) / denominator;
            if (disk_t > 0.0 && disk_t < surface) {
                let q = ray * disk_t - centre;
                let radial = length(q - axis * dot(q, axis));
                let a = atan2(q.z, q.x);
                let inner = horizon * 1.42;
                let outer = 78.0 + charge * 26.0 + impact * 20.0;
                let in_disk = smoothstep(inner, inner + 5.0, radial)
                    * (1.0 - smoothstep(outer - 9.0, outer + 2.0, radial));
                let turbulence = fbm(q * 0.105 + vec3<f32>(0.0, time * 0.42, -time * 0.27));
                let filaments = pow(max(0.0, 0.5 + 0.5 * sin(a * 31.0 - time * 7.5 + turbulence * 9.0)), 7.0);
                let orbit = a - time * (8.5 / max(radial * 0.045, 0.45));
                let bands = pow(max(0.0, 0.5 + 0.5 * sin(orbit * 13.0 + turbulence * 12.0)), 5.0);
                let density = in_disk * (0.14 + turbulence * 0.75 + filaments * 0.8 + bands * 0.65);
                let heat = clamp((radial - inner) / max(outer - inner, 1.0), 0.0, 1.0);
                let hue = spectrum(0.14 + heat * 0.62 + turbulence * 0.16 + time * 0.018);
                light += hue * density * (1.4 + impact * 2.0);
                dim = max(dim, in_disk * 0.34);

                // A razor-thin white inner ring and a broken outer magnetic arc.
                let inner_ring = exp(-abs(radial - inner * 1.12) * 0.42);
                let arc = exp(-abs(radial - outer * 0.92) * 0.18)
                    * step(0.42, fract(a * 2.7 + turbulence * 0.2));
                light += vec3<f32>(0.75, 1.2, 1.7) * inner_ring * (0.5 + charge);
                light += spectrum(0.78 + time * 0.025) * arc * (0.7 + impact * 1.5);
            }
        }

        // Multi-frequency photon ring. The split bands create a chromatic
        // fringe without requiring a scene-colour texture binding.
        light += spectrum(0.52 + time * 0.022) * halo * (1.1 + charge * 2.0 + impact * 2.0);
        light.r += exp(-abs(miss - horizon * 1.73 - 1.8) * 0.17) * 1.4;
        light.g += exp(-abs(miss - horizon * 1.73) * 0.19) * 0.55;
        light.b += exp(-abs(miss - horizon * 1.73 + 1.8) * 0.17) * 1.65;
        light += vec3<f32>(0.2, 0.75, 1.4) * corona * 0.65;

        // Volumetric matter is marched only through the event's visible sphere.
        let cloud_radius = 86.0 + charge * 48.0;
        let cloud_along = dot(centre, ray);
        let cloud_h = cloud_along * cloud_along - dot(centre, centre) + cloud_radius * cloud_radius;
        if (cloud_h > 0.0 && cloud_along > 0.0) {
            let enter = max(cloud_along - sqrt(cloud_h), 0.0);
            let leave = min(cloud_along + sqrt(cloud_h), surface);
            if (leave > enter) {
                let stride = (leave - enter) / 32.0;
                var opacity = 0.0;
                for (var i = 0; i < 32; i++) {
                    if (opacity > 0.94) { break; }
                    let p = ray * (enter + (f32(i) + 0.5) * stride) - centre;
                    let ellipsoid = vec3<f32>(p.x, p.y * event_radius / max(vertical_radius, 1.0), p.z);
                    let r = length(ellipsoid);
                    let n = fbm(p * 0.038 + vec3<f32>(time * 0.13, -time * 0.21, time * 0.08));
                    let shell = exp(-abs(r - (35.0 + n * 34.0)) * 0.045);
                    let tendril = pow(max(0.0, noise3(p * 0.09 + vec3<f32>(time * 0.4))), 3.0);
                    let density = clamp((shell * (0.2 + n * 1.2) + tendril * 0.16) * stride * 0.024, 0.0, 0.24);
                    let colour = spectrum(0.18 + n * 0.45 + time * 0.02) * (0.45 + n * 1.5);
                    light += colour * density * (1.0 - opacity);
                    opacity += density * (1.0 - opacity);
                }
                dim = max(dim, opacity * 0.55);
            }
        }

        // Ninety-six hot fragments spiral into the horizon, each with a short
        // luminous tail. They remain depth-tested against the actual scene.
        for (var i = 0; i < 96; i++) {
            let n = f32(i);
            let seed = hash3(vec3<f32>(n, 2.0, 7.0));
            let life = fract(time * (0.11 + seed * 0.13) + hash3(vec3<f32>(n, 3.0, 9.0)));
            let angle = seed * 6.28318 + life * 8.8 + time * (0.45 + seed);
            let radial = horizon * 2.0 + (18.0 + 62.0 * seed) * (1.0 - life * life);
            let at = centre + vec3<f32>(cos(angle) * radial, sin(angle * 1.7) * (4.0 + seed * 16.0), sin(angle) * radial);
            let t = dot(at, ray);
            if (t > 0.0 && t < surface) {
                let d = length(ray * t - at);
                let size = 0.22 + (1.0 - life) * 0.55;
                let glow = exp(-d * (3.0 / size));
                let tail = exp(-length(ray * t - (at + vec3<f32>(-sin(angle), 0.0, cos(angle)) * 3.5)) * 0.8);
                light += spectrum(seed + time * 0.04) * (glow * 2.1 + tail * 0.24) * (1.0 - life * 0.4);
            }
        }

        // A fracturing ground ring and a climbing wall of ash at impact.
        if (raw > 0.0) {
            let flat = length((world - centre).xz);
            let ground_ring = exp(-abs(flat - (24.0 + time * 36.0)) * 0.24);
            let cracks = pow(max(0.0, noise3(world * 0.17 + vec3<f32>(time * 0.4))), 8.0);
            light += spectrum(0.88 + time * 0.015) * ground_ring * (0.55 + cracks * 2.0);
            light += vec3<f32>(0.6, 0.08, 0.24) * cracks * charge * 0.45;
        }

        // During the collapse a spherical shock-front races through the world.
        if (stage >= 2.0) {
            let after_impact = max(time - charge_time, 0.0);
            let wave_radius = 12.0 + after_impact * (event_radius / max(flash_time, 0.1));
            let wave = exp(-abs(miss - wave_radius) * 0.075) * exp(-after_impact * 0.075);
            light += spectrum(0.05 + after_impact * 0.035) * wave * (3.0 + impact * 2.5);
            dim = max(dim, wave * 0.72);
        }

        // Event-horizon shadow: the core is genuinely black, not merely tinted.
        if (horizon_hit > 0.0 && horizon_hit < surface) {
            light = vec3<f32>(0.0);
            dim = 1.0;
        }
    }

    // ---------------------------------------------------------------------
    // POST: full-screen grade, bloom-like halos, glitch, scanlines and grain.
    // The engine exposes depth (not the scene-colour buffer) to SceneEffect,
    // so the separated RGB fringes and analytic bloom are shader-built rather
    // than a multi-texture blur of the already-rendered framebuffer.
    // ---------------------------------------------------------------------
    let target_glow = exp(-angular * (34.0 + intensity * 26.0));
    let wide_bloom = exp(-angular * 7.0) * (0.18 + intensity * 0.35);
    let radial_vignette = smoothstep(0.25, 1.04, screen_radius);
    let pulse = 0.5 + 0.5 * sin(time * 7.0 + angular * 48.0);
    let chroma_r = exp(-abs(angular - 0.018 - pulse * 0.003) * 170.0);
    let chroma_b = exp(-abs(angular - 0.026 + pulse * 0.002) * 150.0);
    light += vec3<f32>(1.4, 0.04, 0.02) * chroma_r * (0.12 + intensity * 0.5);
    light += vec3<f32>(0.02, 0.22, 1.6) * chroma_b * (0.12 + intensity * 0.6);
    light += spectrum(0.28 + time * 0.06) * (wide_bloom + target_glow * 0.28);

    let scanline = 0.92 + 0.08 * sin(pos.y * 1.55 + time * 19.0);
    let grain = hash3(vec3<f32>(floor(pos.xy), floor(time * 17.0)));
    let tear_row = floor(pos.y / 5.0);
    let tear = step(0.992, hash3(vec3<f32>(tear_row, floor(time * 8.0), 4.0)));
    let tear_flash = tear * step(0.82, fract(pos.y * 0.013 + time * 0.7));

    if (stage == 0.0) {
        // Aiming view: a reticle, a thin horizon ring and a warning pulse.
        let reticle = exp(-abs(angular - 0.023) * 250.0);
        let crosshair = exp(-abs(angular - 0.004) * 680.0);
        light += vec3<f32>(0.08, 1.0, 1.4) * (reticle * (0.5 + pulse) + crosshair * 0.45);
        dim = max(dim, 0.08 + radial_vignette * 0.09);
    } else if (stage == 1.0) {
        let pressure = smoothstep(0.0, charge_time, time);
        let radial_distortion = exp(-angular * 18.0) * pressure;
        light += spectrum(0.42 + time * 0.04) * target_glow * (0.4 + pressure * 1.2);
        light += vec3<f32>(0.12, 0.55, 0.9) * radial_distortion * 0.35;
        dim = max(dim, 0.12 + pressure * 0.33 + radial_vignette * 0.18);
    } else if (stage == 2.0) {
        let after = max(time - charge_time, 0.0);
        let whiteout = exp(-after * 1.65);
        let negative = smoothstep(0.0, 0.18, after) * (1.0 - smoothstep(0.4, 1.1, after));
        light = mix(light, vec3<f32>(1.65, 1.8, 2.1), whiteout * 0.92);
        light += spectrum(0.9 + after * 0.1) * (1.0 - smoothstep(0.0, flash_time, after)) * 2.0;
        dim = max(dim, clamp(whiteout * 0.96 + negative * 0.45, 0.0, 1.0));
    } else {
        let decay = clamp(aftermath, 0.0, 1.0);
        let chromatic_grade = spectrum(0.63 + time * 0.012);
        let lum = clamp(dot(max(light, vec3<f32>(0.0)), vec3<f32>(0.2126, 0.7152, 0.0722)) * 0.22, 0.0, 1.0);
        let levels = mix(18.0, 4.0, 0.72 * decay);
        let poster = floor(lum * levels) / levels;
        let poster_colour = chromatic_grade * (0.08 + poster * 2.0);
        light = mix(light, poster_colour, 0.16 + decay * 0.36);
        light += chromatic_grade * tear_flash * 0.95;
        light += (grain - 0.5) * vec3<f32>(0.07, 0.04, 0.1) * decay;
        light *= scanline;
        dim = max(dim, 0.16 + radial_vignette * 0.2 + decay * 0.11);
    }

    // A final chromatic iris closes around the implosion's vanishing point.
    let iris = exp(-abs(angular - (0.035 + 0.003 * pulse)) * 95.0);
    let caster_angle = acos(clamp(dot(ray, normalize(caster + vec3<f32>(0.0, 0.001, 0.0))), -1.0, 1.0));
    let ward = exp(-abs(caster_angle - 0.017) * 125.0);
    light += vec3<f32>(0.18, 0.65, 1.0) * iris * (0.08 + intensity * 0.5);
    light += vec3<f32>(0.04, 0.48, 0.92) * ward * (0.06 + intensity * 0.16);
    dim = clamp(dim, 0.0, 1.0);
    return vec4<f32>(max(light, vec3<f32>(0.0)), dim);
}
"#;
