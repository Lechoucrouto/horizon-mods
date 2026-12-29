// Starwyrm: the dragon's flight is worked out here; `SHADER` draws it.
use super::{Game, Screen};
use horizon_client::gfx::effect::SceneEffect;
use horizon_os::time::Instant;
use std::sync::Mutex;
use winit::keyboard::KeyCode;

/// Spine segments; the shader has the same.
const SPINE: usize = 40;
const LEAVE: f32 = 3.0;

struct Wyrm {
    born: Instant,
    centre: [f64; 3],
    nova: Option<(Instant, [f64; 3])>,
    leaving: Option<Instant>,
}
static WYRM: Mutex<Option<Wyrm>> = Mutex::new(None);

pub(super) fn key(game: &mut Game<'_>, key: KeyCode) {
    log::info!(
        "Starwyrm got {key:?}: playing={} player={}",
        game.screen == Screen::Playing,
        game.player.is_some()
    );
    if game.screen != Screen::Playing {
        return;
    }
    let Some(p) = game.player.as_ref().map(|p| p.position) else {
        return;
    };
    let mut wyrm = WYRM.lock().unwrap_or_else(|e| e.into_inner());
    // Says the key arrived, whatever the graphics card then does.
    if key == KeyCode::KeyY {
        let state = if wyrm.is_some() { "leaving" } else { "summoned" };
        game.send_overlay_message(horizon_client::text::Text::literal(format!(
            "Starwyrm {state} (build 3)"
        )));
    }
    match (key, wyrm.as_mut()) {
        (KeyCode::KeyY, None) => {
            *wyrm = Some(Wyrm {
                born: Instant::now(),
                centre: [p.x, p.y, p.z],
                nova: None,
                leaving: None,
            });
        }
        (KeyCode::KeyY, Some(w)) => w.leaving = w.leaving.or(Some(Instant::now())),
        (KeyCode::KeyU, Some(w)) => w.nova = Some((Instant::now(), [p.x, p.y, p.z])),
        _ => {}
    }
}

/// Where the head is `t` seconds into its flight, from the centre: it bursts
/// up out of the rift, then weaves wide circles.
fn path(t: f64) -> [f64; 3] {
    let rise = (t / 4.0).clamp(0.0, 1.0);
    let ease = rise * rise * (3.0 - 2.0 * rise);
    let a = t * 0.55;
    let radius = 4.0 + 12.0 * ease + 3.0 * (t * 0.31).sin();
    [
        a.cos() * radius,
        -4.0 + 15.0 * ease + 4.0 * (t * 0.73).sin(),
        a.sin() * radius + 5.0 * (t * 0.47).sin(),
    ]
}

pub(super) fn frame(game: &mut Game<'_>) {
    static RUNNING: std::sync::Once = std::sync::Once::new();
    RUNNING.call_once(|| log::info!("Starwyrm frame hook is running"));
    let mut guard = WYRM.lock().unwrap_or_else(|e| e.into_inner());
    let gone = guard
        .as_ref()
        .is_some_and(|w| w.leaving.is_some_and(|l| l.elapsed().as_secs_f32() > LEAVE));
    if gone || game.player.is_none() {
        *guard = None;
    }
    let player = game.player.as_ref().map(|p| p.position);
    let effect = guard.as_mut().zip(player).map(|(w, p)| {
        // The flight drifts after the player.
        for (c, to) in w.centre.iter_mut().zip([p.x, p.y, p.z]) {
            *c += (to - *c) * 0.01;
        }
        let age = w.born.elapsed().as_secs_f64();
        let at = |t: f64| {
            let o = path(t.max(0.0));
            glam::DVec3::new(w.centre[0] + o[0], w.centre[1] + o[1], w.centre[2] + o[2])
        };
        let mut points: Vec<(glam::DVec3, f32)> = (0..SPINE)
            .map(|i| {
                let u = i as f32 / (SPINE - 1) as f32;
                // Neck, a heavy chest, then a long thinning tail.
                let chest = (-((u - 0.22) * 7.0).powi(2)).exp();
                let radius = 0.85 * (1.0 - u) + 0.14 + 1.35 * chest;
                (at(age - i as f64 * 0.075), radius)
            })
            .collect();
        points.push((at(age + 0.12), 0.0));
        points.push((glam::DVec3::from(w.centre) + glam::DVec3::Y * -1.0, 0.0));
        let nova = w.nova.map_or(-1.0, |(when, _)| when.elapsed().as_secs_f32());
        points.push((w.nova.map_or(glam::DVec3::ZERO, |n| n.1.into()), 0.0));
        let fade = w
            .leaving
            .map_or(1.0, |l| 1.0 - l.elapsed().as_secs_f32() / LEAVE);
        let mut data = [0.0; 16];
        data[0] = age as f32;
        data[1] = fade.clamp(0.0, 1.0);
        data[2] = if nova < 4.0 { nova } else { -1.0 };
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
    if (t > 0.0 && t < (*hit).t) {
        let p = d * t;
        let ab = b - a;
        let k = clamp(dot(p - a, ab) / max(dot(ab, ab), 0.0001), 0.0, 1.0);
        *hit = Hit(t, normalize(p - a - ab * k), 0.0);
    }
}
fn membrane(hit: ptr<function, Hit>, d: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) {
    let t = hit_triangle(d, a, b, c);
    if (t > 0.0 && t < (*hit).t) {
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
            *glow += exp(-off * 2.4) * 0.07;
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

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / fx.screen.xy;
    let size = fx.screen.zw;
    let raw = textureLoad(depth, vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0)), 0);
    let dir = normalize(unproject(uv, 0.5));
    let surface = select(10000.0, length(unproject(uv, max(raw, 0.000001))), raw > 0.0);
    let age = fx.data[0].x;
    let fade = fx.data[0].y;
    let nova = fx.data[0].z;
    var light = vec3<f32>(0.0);
    // Night falls while it is here.
    var dim = 0.45 * smoothstep(0.0, 2.0, age) * fade;

    // The sky: stars and slow curtains of aurora.
    if (raw <= 0.0) {
        dim = 0.8 * smoothstep(0.0, 2.0, age) * fade;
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
        light *= smoothstep(0.0, 2.0, age) * fade;
    }

    // The rift it comes out of.
    let rift_age = age;
    if (rift_age < 6.0) {
        let c = fx.points[SPINE + 1].xyz;
        if (abs(dir.y) > 0.001) {
            let t = c.y / dir.y;
            if (t > 0.0 && t < surface + 0.3) {
                let q = (dir * t - c).xz;
                let r = length(q);
                let open = smoothstep(0.0, 1.2, rift_age) * (1.0 - smoothstep(4.0, 6.0, rift_age));
                let swirl = noise(vec3<f32>(atan2(q.y, q.x) * 3.0 + r * 1.5 - age * 4.0, r * 2.0 - age * 3.0, 0.0));
                let ring = exp(-abs(r - 7.0 * open) * 2.2);
                let inside = (1.0 - smoothstep(5.0 * open, 7.0 * open + 0.01, r)) * swirl;
                light += nebula(swirl * 0.4 + r * 0.05) * (ring * 1.6 + inside * 0.9) * open * fade;
                dim = max(dim, inside * open);
            }
        }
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
            let cover = select(1.0, 0.85, hit.wing > 0.5) * fade;
            light = mix(light, colour, cover);
            dim = mix(dim, 1.0, cover);
        }
        light += nebula(0.5 + 0.1 * sin(age)) * min(glow, 1.0) * 0.8 * fade;
    }

    // Stardust shed along the tail.
    for (var i = 8; i < SPINE; i += 2) {
        let k = f32(i);
        let drift = vec3<f32>(sin(age * 1.7 + k), sin(age * 1.1 + k * 2.0) - 0.8, cos(age * 1.4 + k * 3.0));
        let c = fx.points[i].xyz + drift * (0.3 + k * 0.05);
        let t = dot(c, dir);
        if (t > 0.0 && t < surface) {
            let d = length(dir * t - c);
            light += nebula(k * 0.05) * (0.012 / (d * d + 0.012)) * fade;
        }
    }

    // Supernova: a pillar, then a shockwave over the land.
    if (nova >= 0.0) {
        let c = fx.points[SPINE + 2].xyz;
        let flat = dir.xz;
        let t = max(dot(c.xz, flat) / max(dot(flat, flat), 0.001), 0.0);
        let beside = length((dir * t).xz - c.xz);
        if (t < surface) {
            let beam = exp(-beside * (1.2 + nova * 1.5)) * exp(-nova * 1.4);
            light += mix(nebula(0.55), vec3<f32>(1.0), beam) * beam * 3.0;
        }
        if (raw > 0.0) {
            let p = dir * surface;
            let r = distance(p.xz, c.xz);
            let front = nova * 22.0;
            let ring = exp(-abs(r - front) * 0.8) * exp(-nova * 0.7);
            let cracks = pow(noise((p - c) * 1.3), 4.0) * step(r, front) * exp(-(front - r) * 0.12) * exp(-nova * 0.5);
            light += nebula(r * 0.02) * ring * 1.8 + nebula(0.1) * cracks * 3.0;
        }
        light += vec3<f32>(1.0, 0.95, 1.0) * exp(-nova * 9.0) * 0.8;
    }
    return vec4<f32>(light, clamp(dim, 0.0, 1.0));
}
"#;
