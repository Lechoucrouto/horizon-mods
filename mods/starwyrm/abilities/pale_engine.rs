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

/// A 360-block horizontal radius and 216-block vertical semi-axis: roughly
/// seventy-five times the nominal volume of Unmaking's 72-block sphere.
const RADIUS: f64 = 360.0;
const VERTICAL_RADIUS: f64 = 216.0;
const SHELL: f64 = 22.0;
const MIN_DISTANCE: f64 = RADIUS + 36.0;
const CHARGE: f64 = 7.5;
const FLASH: f64 = 2.8;
const LIFETIME: f64 = 52.0;
const CHUNKS_PER_TICK: usize = 8;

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
    // This hook runs only on the built-in server (see server.rs). The client
    // integration handle is not meaningful here; checking it used to skip the
    // entire edit queue. This ability deliberately overrides mob_griefing.
    event.chunks = queue_chunks(event.centre);
    log::info!(
        "Starwyrm: The Pale Engine is deleting a 720-block-wide region across {} chunks",
        event.chunks.len()
    );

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

    // The attraction intensifies through the final 7.5-second wind-up.
    if age < CHARGE + 1.0 {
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

    if event.detonated {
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

pub struct PaleEngine;

impl Ability for PaleEngine {
    const INFO: AbilityInfo = AbilityInfo::new(
        "pale-engine",
        "The Pale Engine",
        "A 720-block reality shear. The world is only fuel.",
        IconStyle::custom(
            Rgb::new(0.98, 0.86, 0.72),
            Rgb::new(0.96, 0.035, 0.012),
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
            "THE PALE ENGINE IS CHARGING. 7.5 SECONDS. TERRAIN DELETION ENABLED. RUN."
        } else {
            "THE PALE ENGINE IS CHARGING. REMOTE CLIENT: VISUAL ONLY; SERVER-SIDE WORLD EDITS ARE REQUIRED. RUN."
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

fn signal(t: f32) -> vec3<f32> {
    // Bone-white, furnace amber and surgical red. Deliberately not a rainbow.
    let pulse = 0.5 + 0.5 * cos(t * 6.28318);
    return mix(vec3<f32>(1.15, 0.92, 0.72), vec3<f32>(1.35, 0.055, 0.028), pulse);
}

fn line(distance: f32, width: f32) -> f32 {
    return exp(-abs(distance) * width);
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
    let pixel = vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0));
    let raw = textureLoad(depth, pixel, 0);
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

    let along = max(dot(centre, ray), 0.0);
    let closest = ray * along;
    let miss = length(closest - centre);
    let centre_distance = max(length(centre), 0.001);
    let angular = acos(clamp(dot(ray, centre / centre_distance), -1.0, 1.0));
    let aspect = fx.screen.x / max(fx.screen.y, 1.0);
    let screen = (uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let vignette = smoothstep(0.22, 1.02, length(screen));
    let clock = age;
    let beat = 0.5 + 0.5 * sin(clock * 5.2);
    let charge = smoothstep(0.0, charge_time, clock);
    let after = max(clock - charge_time, 0.0);
    let event_horizon = 10.0 + charge * 9.0;

    var light = vec3<f32>(0.0);
    var dim = 0.0;

    // ------------------------------------------------------------------
    // PRE: the Engine is a reality-shear machine, not a coloured black hole.
    // A black spindle, a precision cage, a white-hot cutting ring, and a
    // vertical fault line build around the doomed coordinate.
    // ------------------------------------------------------------------
    if (stage > 0.0) {
        let core_hit = ray_sphere(ray, centre, event_horizon);
        if (core_hit > 0.0 && core_hit < surface) {
            dim = 1.0;
            light = vec3<f32>(0.0);
        }

        let axis = normalize(vec3<f32>(0.035, 1.0, -0.025));
        let denom = dot(ray, axis);
        if (abs(denom) > 0.0005) {
            let plane_t = dot(centre, axis) / denom;
            if (plane_t > 0.0 && plane_t < surface) {
                let rel = ray * plane_t - centre;
                let radial = length(rel - axis * dot(rel, axis));
                let theta = atan2(rel.z, rel.x);
                let cage_outer = 72.0 + charge * 220.0;
                let cage_inner = event_horizon * 1.55;
                let cage = smoothstep(cage_inner, cage_inner + 4.0, radial)
                    * (1.0 - smoothstep(cage_outer, cage_outer + 12.0, radial));

                // Three independent, mechanically precise orbit tracks.
                let ring_a = line(radial - (cage_inner + 14.0), 0.28);
                let ring_b = line(radial - (cage_inner + 34.0 + beat * 3.0), 0.52);
                let ring_c = line(radial - (cage_outer - 8.0), 0.13);
                let gear = pow(max(0.0, 0.5 + 0.5 * sin(theta * 36.0 + clock * 4.0)), 12.0);
                let spokes = pow(max(0.0, 0.5 + 0.5 * sin(theta * 12.0 - clock * 1.4)), 18.0);
                let grid = 1.0 - smoothstep(0.025, 0.11, abs(fract(radial * 0.075 - clock * 0.035) - 0.5));
                let cutting = ring_a * 0.8 + ring_b * 1.6 + ring_c * 0.65 + gear * 0.45 + spokes * 0.35;
                let red = signal(0.83 + radial * 0.001 + clock * 0.015);
                light += mix(vec3<f32>(0.72, 0.82, 0.9), red, 0.72) * cutting * cage * (0.55 + charge * 1.9);
                light += vec3<f32>(1.3, 1.18, 0.94) * ring_b * (0.8 + charge * 2.0);
                light += vec3<f32>(0.88, 0.025, 0.012) * grid * cage * 0.42;
                dim = max(dim, cage * 0.12);
            }
        }

        // The vertical incision: an impossibly straight, pulsing white seam.
        let blade_axis = normalize(vec3<f32>(0.008, 1.0, 0.012));
        let blade_t = dot(centre, ray);
        let blade_near = ray * max(blade_t, 0.0) - centre;
        let blade_side = length(cross(blade_near, blade_axis));
        let blade_height = abs(dot(blade_near, blade_axis));
        let blade = line(blade_side - (1.2 + charge * 2.8), 3.0)
            * (1.0 - smoothstep(170.0, 260.0, blade_height));
        light += vec3<f32>(1.25, 1.03, 0.82) * blade * (0.35 + charge * 2.2);

        // Black event horizon with a thin, surgical red-white edge.
        let horizon_rim = line(miss - event_horizon, 0.34);
        let inner_rim = line(miss - event_horizon * 1.19, 0.72);
        light += vec3<f32>(1.5, 0.88, 0.62) * horizon_rim * (0.6 + charge * 2.0);
        light += vec3<f32>(1.5, 0.035, 0.012) * inner_rim * (0.5 + charge);

        // Fracture geometry projected onto actual visible terrain. Radial
        // cracks are angular and blocky rather than soft procedural fog.
        if (raw > 0.0) {
            let rel = world - centre;
            let flat = length(rel.xz);
            let angle = atan2(rel.z, rel.x);
            let wave_radius = 18.0 + after * 52.0;
            let shock = line(flat - wave_radius, 0.22) * exp(-after * 0.07);
            let crack_noise = noise3(rel * 0.055 + vec3<f32>(clock * 0.08, 0.0, -clock * 0.06));
            let radial_teeth = abs(sin(angle * 17.0 + crack_noise * 3.0));
            let crack = (1.0 - smoothstep(0.02, 0.09, radial_teeth))
                * smoothstep(10.0, 50.0, flat)
                * (1.0 - smoothstep(event_radius * 0.92, event_radius * 1.05, flat));
            let checker = abs(fract(rel.x * 0.045) - 0.5) + abs(fract(rel.z * 0.045) - 0.5);
            let grid_shear = (1.0 - smoothstep(0.035, 0.13, checker)) * charge;
            light += vec3<f32>(1.5, 0.94, 0.73) * shock * (0.6 + charge * 0.9);
            light += vec3<f32>(1.1, 0.025, 0.008) * crack * (0.18 + charge * 0.9);
            light += vec3<f32>(0.72, 0.84, 0.95) * grid_shear * 0.12;
            dim = max(dim, shock * 0.25 + crack * 0.12);
        }

        // A low-cost ash veil: eight samples, one value-noise lookup each.
        // The previous version did 32 samples with multi-octave FBM per sample.
        let cloud_radius = 105.0 + charge * 110.0;
        let cloud_along = dot(centre, ray);
        let cloud_h = cloud_along * cloud_along - dot(centre, centre) + cloud_radius * cloud_radius;
        if (cloud_h > 0.0 && cloud_along > 0.0) {
            let enter = max(cloud_along - sqrt(cloud_h), 0.0);
            let leave = min(cloud_along + sqrt(cloud_h), surface);
            if (leave > enter) {
                let stride = (leave - enter) / 8.0;
                var opacity = 0.0;
                for (var i = 0; i < 8; i++) {
                    let p = ray * (enter + (f32(i) + 0.5) * stride) - centre;
                    let n = noise3(p * 0.021 + vec3<f32>(clock * 0.04, -clock * 0.025, clock * 0.018));
                    let shell = line(length(p) - (62.0 + n * 82.0), 0.025);
                    let density = clamp(shell * (0.025 + n * 0.045) * stride * 0.012, 0.0, 0.18);
                    light += mix(vec3<f32>(0.12, 0.12, 0.14), vec3<f32>(0.8, 0.07, 0.025), n)
                        * density * (1.0 - opacity);
                    opacity += density * (1.0 - opacity);
                }
                dim = max(dim, opacity * 0.34);
            }
        }

        // Sixteen sharp fragments. Kept analytic and cheap so the effect
        // scales far better than the old 96-particle loop on every pixel.
        for (var i = 0; i < 16; i++) {
            let n = f32(i);
            let seed = hash3(vec3<f32>(n, 6.0, 2.0));
            let orbit = clock * (0.45 + seed * 0.75) + seed * 6.28318;
            let life = fract(clock * (0.12 + seed * 0.08) + seed * 0.37);
            let radius = event_horizon * 2.0 + (36.0 + seed * 108.0) * (1.0 - life);
            let at = centre + vec3<f32>(cos(orbit) * radius, sin(orbit * 1.6) * (8.0 + seed * 28.0), sin(orbit) * radius);
            let t = dot(at, ray);
            if (t > 0.0 && t < surface) {
                let d = length(ray * t - at);
                let shard = exp(-d * (4.0 + seed * 3.0));
                light += mix(vec3<f32>(1.15, 0.98, 0.82), vec3<f32>(1.2, 0.025, 0.01), seed)
                    * shard * (0.7 + charge * 1.8);
            }
        }

        // The shock front runs outward in shells, not a one-frame bloom pop.
        if (stage >= 2.0) {
            let wave_radius = 20.0 + after * (event_radius / max(flash_time, 0.1));
            let wave = line(miss - wave_radius, 0.095) * exp(-after * 0.055);
            let second_wave = line(miss - wave_radius * 0.72, 0.15) * exp(-after * 0.09);
            light += vec3<f32>(1.4, 0.98, 0.78) * wave * 2.3;
            light += vec3<f32>(1.2, 0.025, 0.008) * second_wave * 1.1;
            dim = max(dim, wave * 0.58);
        }

        // Keep the horizon truly black after drawing all rings and fragments.
        if (core_hit > 0.0 && core_hit < surface) {
            light = vec3<f32>(0.0);
            dim = 1.0;
        }
    }

    // ------------------------------------------------------------------
    // POST COMPOSITE: analytic lens halos, restrained red/cyan fringe,
    // stepped signal levels, scanline cadence, film grain and tearing.
    // SceneEffect receives depth, not the scene-colour texture, so this is
    // deliberately a composited treatment rather than a framebuffer blur.
    // ------------------------------------------------------------------
    let target_halo = exp(-angular * (34.0 + intensity * 22.0));
    let broad_halo = exp(-angular * 7.0) * (0.08 + intensity * 0.22);
    let chroma_r = line(angular - 0.021 - beat * 0.002, 135.0);
    let chroma_c = line(angular - 0.027 + beat * 0.001, 150.0);
    light += vec3<f32>(1.1, 0.018, 0.005) * chroma_r * (0.08 + intensity * 0.34);
    light += vec3<f32>(0.02, 0.42, 0.62) * chroma_c * (0.05 + intensity * 0.18);
    light += vec3<f32>(1.15, 0.66, 0.42) * (target_halo * 0.34 + broad_halo);

    let grain = hash3(vec3<f32>(floor(pos.xy), floor(clock * 16.0)));
    let scan = 0.965 + 0.035 * sin(pos.y * 1.35 + clock * 14.0);
    let tear_row = floor(pos.y / 6.0);
    let tear = step(0.994, hash3(vec3<f32>(tear_row, floor(clock * 7.0), 3.0)));
    let tear_flash = tear * step(0.72, fract(pos.y * 0.011 + clock * 0.43));

    if (stage == 0.0) {
        let reticle = line(angular - 0.022, 240.0);
        let inner = line(angular - 0.0045, 620.0);
        let ticks = pow(max(0.0, 0.5 + 0.5 * sin(angular * 1200.0)), 18.0);
        light += vec3<f32>(0.94, 0.045, 0.018) * (reticle + ticks * 0.22);
        light += vec3<f32>(1.1, 0.98, 0.84) * inner * 0.55;
        dim = max(dim, vignette * 0.08);
    } else if (stage == 1.0) {
        let pressure = smoothstep(0.0, charge_time, clock);
        let lock_ring = line(angular - 0.013, 185.0) * pressure;
        let pulse_ring = line(angular - (0.018 + beat * 0.002), 95.0) * pressure;
        light += vec3<f32>(1.2, 0.86, 0.68) * lock_ring * (0.25 + pressure);
        light += vec3<f32>(1.2, 0.018, 0.005) * pulse_ring * 0.8;
        dim = max(dim, 0.09 + pressure * 0.22 + vignette * 0.1);
    } else if (stage == 2.0) {
        let whiteout = exp(-after * 1.25);
        let invert = smoothstep(0.08, 0.2, after) * (1.0 - smoothstep(0.45, 1.25, after));
        light = mix(light, vec3<f32>(1.8, 1.66, 1.42), whiteout * 0.91);
        light += vec3<f32>(1.2, 0.025, 0.006) * (1.0 - smoothstep(0.0, flash_time, after)) * 1.3;
        dim = max(dim, clamp(whiteout * 0.94 + invert * 0.32, 0.0, 1.0));
    } else {
        let decay = clamp(intensity, 0.0, 1.0);
        let levels = mix(20.0, 5.0, decay * 0.78);
        let quantized = floor(clamp(light, vec3<f32>(0.0), vec3<f32>(3.0)) * levels) / levels;
        light = mix(light, quantized, 0.22 + decay * 0.36);
        light += vec3<f32>(0.85, 0.035, 0.012) * tear_flash * 0.78;
        light += (grain - 0.5) * vec3<f32>(0.055, 0.026, 0.018) * decay;
        light *= scan;
        dim = max(dim, 0.12 + vignette * 0.18 + decay * 0.08);
    }

    // A final iris and a tight cyan counter-fringe make the cut feel optical.
    let iris = line(angular - (0.034 + beat * 0.002), 90.0);
    light += vec3<f32>(0.74, 0.93, 1.1) * iris * (0.05 + intensity * 0.18);
    dim = clamp(dim, 0.0, 1.0);
    return vec4<f32>(max(light, vec3<f32>(0.0)), dim);
}
"#;
