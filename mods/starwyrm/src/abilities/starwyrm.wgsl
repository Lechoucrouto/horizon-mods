const SPINE: i32 = 40;
const BLAST: f32 = 1.8;
var<private> clip_on: bool = false;
var<private> clip_at: vec3<f32>;
var<private> clip_n: vec3<f32>;
fn hidden(p: vec3<f32>) -> bool {
    return clip_on && dot(p - clip_at, clip_n) < 0.0;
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
    f.flap = sin(value(0u) * 3.1);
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
            solid(&hit, d, a.xyz, b.xyz, (thick(i) + thick(i + 1)) * 0.5);
            let off = max(pass_distance(d, a.xyz, b.xyz) - thick(i), 0.0);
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
// Neck, a heavy chest, then a long thinning tail.
fn thick(i: i32) -> f32 {
    let u = f32(i) / f32(SPINE - 1);
    return 0.85 * (1.0 - u) + 0.14 + 1.35 * exp(-pow((u - 0.22) * 7.0, 2.0));
}
fn starwyrm_body(pos: vec4<f32>, dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let uv = pos.xy / fx.screen.xy;
    let size = fx.screen.zw;
    let raw = select(0.0, 1.0, surface < 9000.0);
    let age = value(0u);
    let night = value(1u);
    let nova = value(2u);
    let open = value(3u);
    clip_on = value(4u) > 0.5;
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
fn starwyrm_scene(s: Scene) -> vec4<f32> {
    return starwyrm_body(s.pos, s.dir, s.surface);
}
fn starwyrm_icon(q: vec2<f32>, t: f32) -> vec3<f32> {
    let r = length(q);
    var orb = vec3<f32>(0.0);
            let cloud = noise(vec3<f32>(q * 2.5, t * 0.4));
            orb = nebula(0.55 + cloud * 0.3) * cloud * cloud * 0.5 + vec3<f32>(0.02, 0.02, 0.08);
            orb += vec3<f32>(step(0.985, hash(floor(vec3<f32>(q * 24.0, 1.0)))));
            let d = serpent(q, t);
            orb = mix(orb, nebula(0.45 + q.x * 0.4 + t * 0.05) * 1.2, 1.0 - smoothstep(0.0, 0.025, d));
            orb += nebula(0.5) * exp(-max(d, 0.0) * 14.0) * 0.35;
        
    return orb;
}
