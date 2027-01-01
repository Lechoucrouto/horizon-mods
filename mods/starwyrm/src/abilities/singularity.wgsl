fn sky_behind(v: vec3<f32>) -> vec3<f32> {
    let cell = floor(v * 90.0);
    let star = step(0.985, hash(cell));
    let cloud = noise(v * 3.0) * 0.65 + noise(v * 9.0) * 0.35;
    return vec3<f32>(star) + mix(vec3<f32>(0.25, 0.05, 0.5), vec3<f32>(0.0, 0.35, 0.5), noise(v * 1.7))
        * pow(cloud, 3.0) * 1.6;
}
fn hole(pos: vec4<f32>, dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let age = value(0u);
    let grow = value(1u);
    let collapse = value(2u);
    let night = value(3u);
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
fn singularity_scene(s: Scene) -> vec4<f32> {
    return hole(s.pos, s.dir, s.surface);
}
fn singularity_icon(q: vec2<f32>, t: f32) -> vec3<f32> {
    let r = length(q);
    var orb = vec3<f32>(0.0);orb = vec3<f32>(0.03, 0.0, 0.05);
            let tilted = vec2<f32>(q.x, q.y * 4.0 + q.x * 0.9);
            let band = length(tilted);
            let swirl = noise(vec3<f32>(atan2(tilted.y, tilted.x) * 4.0 - t * 5.0, band * 9.0, 0.0));
            let disk = smoothstep(0.42, 0.55, band) * (1.0 - smoothstep(0.75, 1.0, band)) * (0.5 + swirl);
            let halo = exp(-abs(r - 0.4) * 16.0);
            let shadow = 1.0 - smoothstep(0.34, 0.38, r);
            orb = mix(orb, vec3<f32>(0.0), shadow);
            orb += vec3<f32>(1.0, 0.6, 0.2) * halo * 1.3;
            if (q.y * 4.0 + q.x * 0.9 < 0.0 || shadow < 0.5) { orb += vec3<f32>(1.0, 0.72, 0.35) * disk * 1.3; }
    return orb;
}
