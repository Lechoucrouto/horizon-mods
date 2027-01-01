// The shared start of every ability's shader. See ABILITIES.md.
struct Effect {
    inverse: mat4x4<f32>,
    screen: vec4<f32>,
    data: array<vec4<f32>, 4>,
    points: array<vec4<f32>, 48>,
}
@group(0) @binding(0) var<uniform> fx: Effect;
@group(0) @binding(1) var depth: texture_depth_2d;

// What a scene function is given about its pixel.
struct Scene {
    pos: vec4<f32>,  // the pixel
    dir: vec3<f32>,  // the ray from the eye, length 1
    surface: f32,    // how far the world is along it; 10000 for sky
    sky: bool,
}
// Number `i` (0 to 11) of those the Rust side sent.
fn value(i: u32) -> f32 {
    let j = select(i, i + 4u, i >= 8u);
    return fx.data[j / 4u][j % 4u];
}
// World position `i`, relative to the eye.
fn point(i: i32) -> vec3<f32> { return fx.points[i].xyz; }
// The place in the world this pixel shows.
fn surface_point(s: Scene) -> vec3<f32> { return s.dir * min(s.surface, 9000.0); }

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
fn nebula(t: f32) -> vec3<f32> {
    return 0.55 + 0.45 * cos(6.28318 * (vec3<f32>(0.0, 0.33, 0.62) + t));
}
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
fn pass_distance(d: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 {
    let ab = b - a;
    let along = dot(ab, d);
    let k = clamp((dot(a, d) * along - dot(a, ab)) / max(dot(ab, ab) - along * along, 0.0001), 0.0, 1.0);
    let c = a + ab * k;
    return length(c - d * max(dot(c, d), 0.0));
}
fn fbm(p: vec3<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.7) * 0.3 + noise(p * 6.9) * 0.15;
}
fn cracks(p: vec3<f32>) -> vec2<f32> {
    let cell = floor(p);
    var first = 8.0;
    var second = 8.0;
    var id = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            for (var z = -1; z <= 1; z++) {
                let c = cell + vec3<f32>(f32(x), f32(y), f32(z));
                let d = distance(p, c + vec3<f32>(hash(c), hash(c + 19.0), hash(c + 47.0)));
                if (d < first) { second = first; first = d; id = hash(c + 3.0); }
                else if (d < second) { second = d; }
            }
        }
    }
    return vec2<f32>(second - first, id);
}

// ---- ready-made scene effects: add their results to your light ----

// 1 at `at`'s nearest pass to the ray, falling off over `size` blocks.
fn glow_at(s: Scene, at: vec3<f32>, size: f32) -> f32 {
    let t = dot(at, s.dir);
    if (t <= 0.0 || t > s.surface + size) { return 0.0; }
    let miss = length(s.dir * t - at) / size;
    return exp(-miss * miss);
}
// A beam of light between two places.
fn beam(s: Scene, a: vec3<f32>, b: vec3<f32>, width: f32) -> f32 {
    return exp(-pass_distance(s.dir, a, b) / width);
}
// A ring lying on the land.
fn ground_ring(s: Scene, centre: vec3<f32>, radius: f32, width: f32) -> f32 {
    if (s.sky) { return 0.0; }
    let p = surface_point(s);
    return exp(-abs(distance(p.xz, centre.xz) - radius) / width);
}
// Glowing cracks on the land, out to `radius`.
fn ground_cracks(s: Scene, centre: vec3<f32>, radius: f32) -> f32 {
    if (s.sky) { return 0.0; }
    let p = surface_point(s);
    let vein = 1.0 - abs(noise((p - centre) * 0.6) * 2.0 - 1.0);
    return pow(vein, 7.0) * (1.0 - smoothstep(radius * 0.4, radius, distance(p, centre)));
}
// The bright skin of a growing sphere.
fn shockwave(s: Scene, centre: vec3<f32>, radius: f32) -> f32 {
    let along = dot(centre, s.dir);
    let h = along * along - dot(centre, centre) + radius * radius;
    if (h <= 0.0) { return 0.0; }
    var total = 0.0;
    for (var side = -1.0; side < 2.0; side += 2.0) {
        let t = along + sqrt(h) * side;
        if (t > 0.0 && t < s.surface) {
            total += pow(1.0 - abs(dot(normalize(s.dir * t - centre), s.dir)), 3.0);
        }
    }
    return total;
}
// A ball of turbulent fire; returns colour.
fn fireball(s: Scene, centre: vec3<f32>, radius: f32, time: f32) -> vec3<f32> {
    let along = dot(centre, s.dir);
    let h = along * along - dot(centre, centre) + radius * radius;
    if (h <= 0.0 || radius < 0.1) { return vec3<f32>(0.0); }
    let enter = max(along - sqrt(h), 0.0);
    let leave = min(along + sqrt(h), s.surface);
    let stride = max(leave - enter, 0.0) / 20.0;
    var heat = 0.0;
    for (var i = 0; i < 20; i++) {
        let p = s.dir * (enter + (f32(i) + 0.5) * stride) - centre;
        let churn = fbm(p * (5.0 / radius) - vec3<f32>(0.0, time * 2.0, 0.0));
        heat += max(1.0 - length(p) / radius, 0.0) * churn * churn * stride;
    }
    let glow = 1.0 - exp(-heat * 6.0 / radius);
    return mix(vec3<f32>(0.9, 0.2, 0.02), vec3<f32>(1.0, 0.9, 0.6), glow * glow) * glow * 1.6;
}
// Sparks thrown from a place, falling; `time` counts from the throw.
fn sparks(s: Scene, origin: vec3<f32>, time: f32, speed: f32, count: i32) -> f32 {
    var total = 0.0;
    for (var i = 0; i < count; i++) {
        let n = f32(i);
        let v = normalize(vec3<f32>(hash(vec3<f32>(n, 1.0, 0.0)) - 0.5, hash(vec3<f32>(n, 2.0, 0.0)) - 0.2, hash(vec3<f32>(n, 3.0, 0.0)) - 0.5))
            * speed * (0.4 + 0.6 * hash(vec3<f32>(n, 4.0, 0.0)));
        let u = max(time - 0.1, 0.0);
        let a = origin + v * time - vec3<f32>(0.0, 7.0 * time * time, 0.0);
        let b = origin + v * u - vec3<f32>(0.0, 7.0 * u * u, 0.0);
        if (length(a) < s.surface) { total += exp(-pass_distance(s.dir, a, b) * 8.0); }
    }
    return total;
}
fn starfield(dir: vec3<f32>) -> f32 {
    return step(0.994, hash(floor(dir * 140.0)));
}

// ---- icon helpers: `q` runs from -1 to 1 across the orb, y up ----

fn icon_disc(q: vec2<f32>, at: vec2<f32>, radius: f32) -> f32 {
    return 1.0 - smoothstep(radius - 0.03, radius, length(q - at));
}
fn icon_ring(q: vec2<f32>, radius: f32, width: f32) -> f32 {
    return exp(-abs(length(q) - radius) / width);
}
fn icon_glow(q: vec2<f32>, at: vec2<f32>, size: f32) -> f32 {
    return exp(-length(q - at) / size);
}
fn icon_line(q: vec2<f32>, a: vec2<f32>, b: vec2<f32>, width: f32) -> f32 {
    let ab = b - a;
    let h = clamp(dot(q - a, ab) / max(dot(ab, ab), 0.0001), 0.0, 1.0);
    return exp(-length(q - a - ab * h) / width);
}
// A four-pointed twinkle.
fn icon_star(q: vec2<f32>, at: vec2<f32>, size: f32) -> f32 {
    let p = (q - at) / size;
    return exp(-length(p) * 4.0) + 0.6 * exp(-abs(p.x * p.y) * 30.0 - length(p) * 2.0);
}
// Spiral arms turning; 0 to 1.
fn icon_swirl(q: vec2<f32>, arms: f32, time: f32) -> f32 {
    return 0.5 + 0.5 * sin(atan2(q.y, q.x) * arms + length(q) * 10.0 - time * 4.0);
}

// ---- the aiming marker ----
fn aim_marker(dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let t = value(0u);
    let ground = fx.points[0].xyz;
    let reach = value(1u);
    let ghost = value(2u);
    let c = ground + vec3<f32>(0.0, value(3u), 0.0);
    let violet = vec3<f32>(0.65, 0.35, 1.0);
    var light = vec3<f32>(0.0);
    if (surface < 9000.0) {
        let p = dir * surface;
        let r = distance(p.xz, ground.xz);
        let angle = atan2(p.z - ground.z, p.x - ground.x);
        // The reach of its pull, turning.
        let outer = exp(-abs(r - reach) * 1.5) * step(0.35, fract(angle * reach * 0.24 - t * 0.6));
        let inner = exp(-abs(r - 4.0 - sin(t * 3.0)) * 3.0);
        light += violet * (outer + inner) * 1.4 * step(abs(p.y - ground.y), max(reach * 0.75, 12.0));
    }
    // Where it will hang, seen through everything.
    let along = dot(c, dir);
    if (along > 0.0) {
        let miss = length(dir * along - c);
        light += violet * (exp(-abs(miss - ghost) * 3.0) + 0.3 * exp(-miss * miss * 0.3 / (ghost * 0.4)));
    }
    light += violet * exp(-pass_distance(dir, ground, c) * 7.0) * (0.35 + 0.3 * sin(t * 8.0));
    return vec4<f32>(light, 0.0);
}
