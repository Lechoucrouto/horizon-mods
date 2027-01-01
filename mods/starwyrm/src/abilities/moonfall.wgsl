const RADIUS: f32 = 36.0;
fn pits(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    var h = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            for (var z = -1; z <= 1; z++) {
                let c = cell + vec3<f32>(f32(x), f32(y), f32(z));
                let at = c + vec3<f32>(hash(c), hash(c + 17.0), hash(c + 41.0));
                let size = 0.18 + 0.42 * hash(c + 5.0);
                let r = distance(p, at) / size;
                if (r < 1.4) { h += (smoothstep(0.0, 0.85, r) - 1.0) * 0.6 + exp(-abs(r - 1.0) * 6.0) * 0.5; }
            }
        }
    }
    return h;
}
fn moonfall(pos: vec4<f32>, dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let age = value(0u);
    let ground = fx.points[0].xyz;
    let c = fx.points[1].xyz;
    let fall = normalize(ground - fx.points[2].xyz);
    var light = vec3<f32>(0.0);
    let sky = surface > 9000.0;
    let ambience = smoothstep(0.0, 2.0, age) * (1.0 - smoothstep(14.0, 19.0, age));
    var dim = 0.3 * ambience;
    let p = dir * min(surface, 9000.0);
    let flat_r = distance(p.xz, ground.xz);
    let k = clamp(age / 7.0, 0.0, 1.0);
    // The sky burns.
    if (sky) {
        let high = max(dir.y, 0.0);
        let smoke = fbm(vec3<f32>(dir.xz / (high + 0.25) * 2.0, age * 0.15));
        let red = mix(vec3<f32>(0.75, 0.2, 0.03), vec3<f32>(0.16, 0.0, 0.05), smoothstep(0.0, 0.7, high));
        light = red * (0.5 + smoke * 1.1) * ambience;
        dim = 0.92 * ambience;
    } else {
        light = vec3<f32>(0.16, 0.04, 0.0) * ambience;
    }
    if (age < 7.0) {
        // Its shadow spreads, ringed with heat.
        if (!sky) {
            let reach = 8.0 + 40.0 * k;
            let under = (1.0 - smoothstep(reach * 0.6, reach, flat_r)) * k;
            dim = max(dim, under * 0.7);
            let cracks = pow(1.0 - abs(noise(p * 0.45) * 2.0 - 1.0), 8.0);
            light += vec3<f32>(1.0, 0.45, 0.1) * (cracks * under * k * 2.5 + exp(-abs(flat_r - 48.0) * 1.2) * (0.5 + 0.5 * sin(age * 12.0)));
        }
        let along = dot(c, dir);
        let miss = length(dir * max(along, 0.0) - c);
        // The wake of fire behind it.
        let back = c - fall * (60.0 + 150.0 * k);
        let ab = back - c;
        let e = dot(ab, dir);
        let h = clamp((dot(c, dir) * e - dot(c, ab)) / max(dot(ab, ab) - e * e, 0.0001), 0.0, 1.0);
        let q = c + ab * h;
        let t = max(dot(q, dir), 0.0);
        if (t < surface) {
            let off = dir * t - q;
            let lick = fbm((off + c) * 0.13 + fall * age * 9.0);
            let width = RADIUS * (1.4 - h * 0.8) * (0.55 + lick);
            let flame = exp(-pow(length(off) / width, 2.0) * 2.5) * (1.0 - h) * smoothstep(0.02, 0.35, k + 0.1);
            let tint = mix(vec3<f32>(1.0, 0.75, 0.3), vec3<f32>(0.75, 0.08, 0.02), clamp(h * 2.2, 0.0, 1.0));
            light += tint * flame * (0.9 + lick * lick * 4.0);
        }
        // Pieces breaking off.
        for (var i = 0; i < 36; i++) {
            let n = f32(i);
            let life = fract(age * (0.5 + hash(vec3<f32>(n, 1.0, 1.0)) * 0.5) + hash(vec3<f32>(n, 2.0, 1.0)));
            let spread = vec3<f32>(hash(vec3<f32>(n, 3.0, 1.0)), hash(vec3<f32>(n, 4.0, 1.0)), hash(vec3<f32>(n, 5.0, 1.0))) - 0.5;
            let a = c + spread * RADIUS * (1.8 + life * 1.5) - fall * life * 110.0;
            if (length(a) < surface) {
                let d = pass_distance(dir, a, a - fall * 7.0);
                light += vec3<f32>(1.0, 0.55, 0.15) * exp(-d * 2.2) * (1.0 - life) * k * 2.0;
            }
        }
        // The moon itself.
        let disc = along * along - dot(c, c) + RADIUS * RADIUS;
        var front = 100000.0;
        if (disc > 0.0 && along > 0.0) {
            let hit = along - sqrt(disc);
            if (hit > 0.0 && hit < surface) {
                front = hit;
                let n = normalize(dir * hit - c);
                let q2 = n * 3.2;
                let relief = pits(q2) * 0.7 + pits(q2 * 3.1) * 0.3;
                let grain = fbm(n * 7.0);
                // Slope of the relief, for shading the craters.
                let sun = normalize(vec3<f32>(-0.6, 0.5, 0.4));
                let lean = pits((n + sun * 0.035) * 3.2) * 0.7 + pits((n + sun * 0.035) * 9.92) * 0.3 - relief;
                let shade = clamp(dot(n, sun) * 0.8 + 0.3 - lean * 2.2, 0.04, 1.3);
                var rock = vec3<f32>(0.62, 0.58, 0.55) * (0.45 + grain * 0.8 + relief * 0.25) * shade;
                // The face it falls on glows and splits.
                let nose = max(dot(n, fall), 0.0);
                let seam = pow(1.0 - abs(noise(n * 6.0 + vec3<f32>(0.0, age * 0.2, 0.0)) * 2.0 - 1.0), 10.0);
                let hot = smoothstep(0.0, 1.0, nose * (0.4 + k * 1.4) - 0.15 + (grain - 0.5) * 0.6);
                rock = mix(rock, vec3<f32>(1.0, 0.33, 0.03) * (0.8 + grain * 1.5), hot);
                rock += vec3<f32>(1.0, 0.5, 0.1) * seam * (0.25 + k * 2.0);
                let rim = pow(1.0 - abs(dot(n, dir)), 2.5);
                rock += vec3<f32>(1.0, 0.45, 0.1) * rim * (0.4 + nose * 2.0);
                light = rock;
                dim = 1.0;
            }
        }
        // The air burning round it.
        if (along > 0.0 && along - RADIUS < surface) {
            let halo = max(miss - RADIUS, 0.0);
            let flick = 0.75 + 0.5 * fbm(vec3<f32>(dir * 40.0) + vec3<f32>(age * 6.0));
            if (front > 99999.0) {
                light += vec3<f32>(1.0, 0.5, 0.15) * (exp(-halo * 0.25) * 1.1 + exp(-halo * 0.05) * 0.3) * flick * (0.3 + k);
            }
        }
        light += vec3<f32>(1.0, 0.85, 0.6) * pow(k, 14.0) * 1.4;
        return vec4<f32>(light, dim);
    }
    // Impact.
    let b = age - 7.0;
    let fade = 1.0 - smoothstep(8.0, 12.0, b);
    let star = ground + vec3<f32>(0.0, 6.0, 0.0);
    // Glowing cracks run out over the land.
    if (!sky) {
        let angle = atan2(p.z - ground.z, p.x - ground.x);
        let ray = noise(vec3<f32>(vec2<f32>(cos(angle), sin(angle)) * 11.0, flat_r * 0.035));
        let split = pow(1.0 - abs(noise(p * 0.3) * 2.0 - 1.0), 6.0) + pow(ray, 6.0) * 2.0;
        let wave = b * 70.0;
        let cracks = split * step(flat_r, wave) * (1.0 - smoothstep(40.0, 120.0, flat_r)) * exp(-b * 0.18) * fade;
        light += vec3<f32>(1.0, 0.36, 0.04) * cracks * 2.0;
        light += vec3<f32>(1.0, 0.8, 0.5) * exp(-abs(flat_r - wave) * 0.22) * exp(-b * 0.8) * 2.4;
    }
    // The dome of the shockwave.
    let radius = 8.0 + b * 62.0;
    let along = dot(star, dir);
    let h = along * along - dot(star, star) + radius * radius;
    if (h > 0.0 && b < 4.0) {
        for (var s2 = -1.0; s2 < 2.0; s2 += 2.0) {
            let t = along + sqrt(h) * s2;
            if (t > 0.0 && t < surface) {
                let n = normalize(dir * t - star);
                if (n.y > -0.05) {
                    let rim = pow(1.0 - abs(dot(n, dir)), 3.5);
                    light += mix(vec3<f32>(1.0, 0.75, 0.45), vec3<f32>(0.6, 0.75, 1.0), smoothstep(0.0, 2.0, b)) * (rim * 1.8 + 0.04) * exp(-b * 0.8);
                }
            }
        }
    }
    // The mushroom cloud: a column, and a rolling cap that climbs.
    let rise = 1.0 - exp(-b * 0.42);
    let top = 8.0 + 86.0 * rise;
    let cap = 10.0 + 36.0 * rise;
    let bound_c = ground + vec3<f32>(0.0, top * 0.55, 0.0);
    let bound = length(vec2<f32>(cap * 1.55, top * 0.55 + cap * 0.75));
    let mid = dot(bound_c, dir);
    let inside = mid * mid - dot(bound_c, bound_c) + bound * bound;
    var smoke = vec3<f32>(0.0);
    var thick = 0.0;
    if (inside > 0.0 && b > 0.25) {
        let enter = max(mid - sqrt(inside), 0.0);
        let exit = min(mid + sqrt(inside), surface);
        if (exit > enter) {
            let stride = (exit - enter) / 40.0;
            let jitter = hash(vec3<f32>(pos.xy, 3.0));
            for (var i = 0; i < 40; i++) {
                if (thick > 0.97) { break; }
                let at = dir * (enter + (f32(i) + jitter) * stride) - ground;
                let out = length(at.xz);
                // A torus for the cap, turning over itself.
                let ring = vec2<f32>(out - cap * 0.62, (at.y - top) * 1.25);
                let head = 1.0 - length(ring) / (cap * 0.55);
                let neck = 1.0 - out / (5.0 + 9.0 * rise + 8.0 * exp(-at.y * 0.12));
                let column = min(neck, (top - at.y) * 0.1);
                let skirt = (1.0 - abs(out - b * 26.0) / (8.0 + b * 3.0)) * (1.0 - at.y / (6.0 + b * 2.0)) * exp(-b * 0.35);
                let shape = max(max(head, column), skirt);
                if (shape <= -0.3 || at.y < -2.0) { continue; }
                let roll = atan2(ring.y, ring.x);
                let puff = fbm(at * 0.11 + vec3<f32>(0.0, -b * 1.6, 0.0) + vec3<f32>(cos(roll - b * 1.5), sin(roll - b * 1.5), 0.0) * 1.3);
                let density = clamp((shape + (puff - 0.55) * 1.3) * 2.2, 0.0, 1.0);
                if (density <= 0.0) { continue; }
                let heat = clamp((0.62 - puff) * 2.8 + shape * 0.9 - b * 0.09, 0.0, 1.0);
                // Ash, paler where it billows out.
                var tint = mix(vec3<f32>(0.07, 0.045, 0.06), vec3<f32>(0.42, 0.3, 0.28), smoothstep(0.35, 0.75, puff));
                tint = mix(tint, vec3<f32>(0.9, 0.18, 0.02), smoothstep(0.1, 0.5, heat));
                tint = mix(tint, vec3<f32>(1.3, 0.8, 0.25), smoothstep(0.55, 1.0, heat));
                // Lit from the fire below.
                tint += vec3<f32>(0.55, 0.2, 0.04) * exp(-at.y * 0.02) * exp(-b * 0.08);
                // And along the top by the burning sky.
                tint += vec3<f32>(0.35, 0.1, 0.08) * clamp((at.y - top) / (cap * 0.4), 0.0, 1.0);
                let a = clamp(density * stride * 0.16, 0.0, 1.0) * fade;
                smoke += tint * a * (1.0 - thick);
                thick += a * (1.0 - thick);
            }
        }
    }
    light = light * (1.0 - thick) + smoke;
    dim = 1.0 - (1.0 - dim) * (1.0 - thick);
    // Molten rock thrown high, trailing fire.
    for (var i = 0; i < 70; i++) {
        let n = f32(i);
        let angle = hash(vec3<f32>(n, 9.0, 1.0)) * 6.283;
        let out = 9.0 + 26.0 * hash(vec3<f32>(n, 9.0, 2.0));
        let up = 22.0 + 34.0 * hash(vec3<f32>(n, 9.0, 3.0));
        let v = vec3<f32>(cos(angle) * out, up, sin(angle) * out);
        let t = b * 1.1;
        let a = star + v * t - vec3<f32>(0.0, 9.0 * t * t, 0.0);
        let u = max(t - 0.22, 0.0);
        let before = star + v * u - vec3<f32>(0.0, 9.0 * u * u, 0.0);
        if (a.y > ground.y - 1.0 && length(a) < surface) {
            let d = pass_distance(dir, before, a);
            light += vec3<f32>(1.0, 0.55, 0.12) * (exp(-d * 3.5) + exp(-d * 0.8) * 0.2) * fade;
        }
    }
    // The flash.
    let miss = length(dir * max(along, 0.0) - star);
    if (along > 0.0) {
        light += vec3<f32>(1.0, 0.9, 0.7) * exp(-b * 1.7) * 3.0 / (1.0 + miss * miss * 0.004);
    }
    light += vec3<f32>(1.0, 0.96, 0.9) * exp(-b * 5.0) * 1.5;
    return vec4<f32>(light, clamp(dim, 0.0, 1.0));
}
fn moonfall_scene(s: Scene) -> vec4<f32> {
    return moonfall(s.pos, s.dir, s.surface);
}
fn moonfall_icon(q: vec2<f32>, t: f32) -> vec3<f32> {
    let r = length(q);
    var orb = vec3<f32>(0.0);
            orb = vec3<f32>(0.1, 0.0, 0.02);
            let m = q - vec2<f32>(-0.18, -0.16);
            let rock = noise(vec3<f32>(m * 6.0, 2.0)) * 0.6 + noise(vec3<f32>(m * 15.0, 5.0)) * 0.4;
            let along = dot(m, vec2<f32>(0.707, 0.707));
            let across = abs(dot(m, vec2<f32>(-0.707, 0.707)));
            let flame = noise(vec3<f32>(m * 8.0 - vec2<f32>(t * 3.0), 1.0));
            orb += vec3<f32>(1.0, 0.42, 0.05) * exp(-across * (5.0 - along * 2.0)) * step(0.0, along) * (0.4 + flame);
            let body = 1.0 - smoothstep(0.42, 0.45, length(m));
            let lit = vec3<f32>(0.75, 0.72, 0.7) * (0.25 + rock) + vec3<f32>(1.0, 0.35, 0.05) * smoothstep(0.1, -0.45, along) * 1.2;
            orb = mix(orb, lit, body);
        
    return orb;
}
