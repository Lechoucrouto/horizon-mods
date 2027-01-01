fn unmaking(pos: vec4<f32>, dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let age = value(0u);
    let radius = value(1u);
    let c = fx.points[0].xyz;
    var light = vec3<f32>(0.0);
    let sky = surface > 9000.0;
    let after = age - 29.0;
    let mood = smoothstep(0.0, 3.0, age) * (1.0 - smoothstep(0.5, 6.0, after));
    var dim = 0.6 * mood;
    if (sky) { dim = 0.88 * mood; }
    let to_c = normalize(c + vec3<f32>(0.0, 8.0, 0.0));
    let away = acos(clamp(dot(dir, to_c), -1.0, 1.0));
    // The sky splits, outwards from where it began.
    if (sky && after < 0.0) {
        let spread = smoothstep(0.0, 6.0, age) * 3.3;
        let shard = cracks(dir * 5.0);
        let fine = cracks(dir * 14.0 + 7.0);
        let reached = smoothstep(0.0, 0.3, spread - away - shard.y * 0.4);
        let line = (1.0 - smoothstep(0.0, 0.035, shard.x)) + (1.0 - smoothstep(0.0, 0.05, fine.x)) * 0.35 * exp(-away * 1.6);
        let throb = 0.75 + 0.25 * sin(age * 9.0 - away * 8.0);
        // Bright where it began, faint at the far side of the sky.
        light += vec3<f32>(0.75, 0.85, 1.0) * line * reached * throb * (0.25 + 1.5 * exp(-away * 1.3));
        // Each pane takes its own shade of wrong.
        light += mix(vec3<f32>(0.2, 0.0, 0.3), vec3<f32>(0.0, 0.14, 0.24), shard.y) * reached * step(0.55, shard.y) * (0.2 + exp(-away * 1.2));
    }
    let p = dir * min(surface, 9000.0);
    let d = distance(p, c);
    // The land ahead of the void: splitting, then coming apart block by block.
    if (!sky && after < 0.0) {
        let spread = smoothstep(1.0, 6.0, age) * 20.0 + radius;
        if (d < spread + 14.0) {
            let split = cracks(p * 0.14);
            let near = smoothstep(spread + 14.0, spread - 6.0, d);
            light += vec3<f32>(0.65, 0.4, 1.0) * (1.0 - smoothstep(0.0, 0.07, split.x)) * near * 1.6;
            let block = floor(p - dir * -0.02);
            let going = smoothstep(radius + 9.0, radius + 1.0, d) * step(0.6, fract(hash(block) + age * 1.5));
            let f = abs(fract(p) - 0.5);
            let edge = step(0.42, max(max(min(f.x, f.y), min(f.y, f.z)), min(f.x, f.z)));
            light += vec3<f32>(0.8, 0.9, 1.0) * going * (edge * 1.3 + 0.12) * step(4.0, age);
        }
    }
    // The void itself.
    let along = dot(c, dir);
    let miss = length(dir * max(along, 0.0) - c);
    var covered = false;
    if (radius > 0.3) {
        let h = along * along - dot(c, c) + radius * radius;
        let t = along - sqrt(max(h, 0.0));
        let inside_it = dot(c, c) < radius * radius;
        if (h > 0.0 && along + sqrt(h) > 0.0 && (t < surface || inside_it)) {
            covered = true;
            let n = normalize(dir * max(t, 0.0) - c);
            let facing = abs(dot(n, dir));
            let shard = cracks(n * 4.5 + vec3<f32>(0.0, age * 0.25, 0.0));
            let fine = cracks(n * 13.0 - vec3<f32>(age * 0.4));
            var inner = vec3<f32>(step(0.99, hash(floor((dir - n * 0.25) * 120.0))));
            inner += vec3<f32>(0.2, 0.02, 0.35) * pow(noise((dir + n) * 2.5 + vec3<f32>(age * 0.2)), 3.0);
            let veins = (1.0 - smoothstep(0.0, 0.03, shard.x)) + (1.0 - smoothstep(0.0, 0.05, fine.x)) * 0.3;
            inner += vec3<f32>(0.55, 0.35, 1.0) * veins * (0.35 + pow(1.0 - facing, 1.5));
            // The rim splits into its colours.
            let edge = 1.0 - facing;
            inner += vec3<f32>(pow(edge, 3.0), pow(edge, 4.5), pow(edge, 2.2)) * 2.4;
            light = inner;
            dim = 1.0;
        }
        // The glow spilling off it.
        if (along > 0.0 && !covered) {
            let halo = miss - radius;
            if (halo >= 0.0) {
                light += (vec3<f32>(0.6, 0.35, 1.0) * exp(-halo * 0.22) + vec3<f32>(1.0, 0.9, 1.0) * exp(-halo * 1.3)) * 0.9;
            }
        }
        // Lightning from its skin to the ground.
        for (var i = 0; i < 9; i++) {
            let n = f32(i);
            let beat = floor(age * 7.0 + n * 0.37);
            if (hash(vec3<f32>(n, beat, 1.0)) < 0.45) { continue; }
            let a0 = hash(vec3<f32>(n, beat, 2.0)) * 6.283;
            var joint = c + vec3<f32>(cos(a0), 0.35, sin(a0)) * radius;
            let to = c + vec3<f32>(cos(a0 + 0.3), 0.0, sin(a0 + 0.3)) * (radius + 9.0 + 14.0 * hash(vec3<f32>(n, beat, 3.0)));
            let root = joint;
            for (var k = 1; k <= 5; k++) {
                let f = f32(k) / 5.0;
                var next = mix(root, to, f);
                if (k < 5) { next += (vec3<f32>(hash(vec3<f32>(n, beat, f)), hash(vec3<f32>(beat, n, f)), hash(vec3<f32>(f, beat, n))) - 0.5) * 9.0; }
                if (length(joint) < surface + 3.0) {
                    let off = pass_distance(dir, joint, next);
                    light += vec3<f32>(0.8, 0.75, 1.0) * (exp(-off * 5.0) + exp(-off * 0.9) * 0.18);
                }
                joint = next;
            }
        }
    }
    // Pieces of the world falling upwards into it.
    if (age > 2.0 && age < 28.0) {
        for (var i = 0; i < 90; i++) {
            let n = f32(i);
            let life = fract(age * (0.18 + 0.15 * hash(vec3<f32>(n, 1.0, 7.0))) + hash(vec3<f32>(n, 2.0, 7.0)));
            let angle = hash(vec3<f32>(n, 3.0, 7.0)) * 6.283 + life * 2.5;
            let wide = (radius + 6.0 + 30.0 * hash(vec3<f32>(n, 4.0, 7.0))) * (1.0 - life * life * 0.75);
            let at = c + vec3<f32>(cos(angle) * wide, life * life * (10.0 + radius * 0.6), sin(angle) * wide);
            let t = dot(at, dir);
            if (t > 0.0 && t < surface && distance(at, c) > radius) {
                let size = (0.5 + hash(vec3<f32>(n, 5.0, 7.0))) * (1.0 - life * 0.5);
                let off = length(dir * t - at);
                if (off < size) {
                    light = vec3<f32>(0.07, 0.05, 0.1) + vec3<f32>(0.6, 0.4, 1.0) * pow(off / size, 3.0);
                    dim = 1.0;
                } else {
                    light += vec3<f32>(0.6, 0.4, 1.0) * exp(-(off - size) * 4.0) * 0.3 * life;
                }
            }
        }
    }
    // It draws breath, folds shut, and breaks.
    if (age >= 27.0 && after < 0.0 && along > 0.0) {
        let k = (age - 27.0) / 2.0;
        light += vec3<f32>(0.9, 0.85, 1.0) * k * k * 3.0 / (miss * miss * 0.02 + 0.6);
        light += vec3<f32>(0.7, 0.6, 1.0) * exp(-abs(miss - (1.0 - k) * 110.0) * 0.25) * k;
    }
    if (after >= 0.0) {
        let fade = 1.0 - smoothstep(3.0, 7.0, after);
        let front = after * 110.0;
        if (along > 0.0) {
            light += vec3<f32>(0.75, 0.8, 1.0) * exp(-abs(miss - front) * 0.12) * exp(-after * 0.9) * 2.2;
            light += vec3<f32>(0.75, 0.8, 1.0) * exp(-abs(miss - front * 0.6) * 0.3) * exp(-after * 1.1) * 1.4;
        }
        // The glass of the sky comes down.
        let fall = dir + vec3<f32>(0.0, after * after * 0.035, 0.0);
        let shard = cracks(fall * 9.0);
        if (dir.y > -0.05) {
            let piece = step(0.72, shard.y) * (1.0 - smoothstep(0.02, 0.12, shard.x));
            let glint = step(0.9, shard.y) * (0.4 + 0.6 * sin(after * 9.0 + shard.y * 90.0));
            light += vec3<f32>(0.8, 0.9, 1.0) * (piece * 1.1 + max(glint, 0.0) * 0.4) * fade * step(dot(vec3<f32>(1.0), vec3<f32>(f32(sky))), 1.5) * f32(sky);
        }
        light += vec3<f32>(1.0) * exp(-after * 1.3) * 2.2;
    }
    return vec4<f32>(light, clamp(dim, 0.0, 1.0));
}
fn unmaking_scene(s: Scene) -> vec4<f32> {
    return unmaking(s.pos, s.dir, s.surface);
}
fn unmaking_icon(q: vec2<f32>, t: f32) -> vec3<f32> {
    let r = length(q);
    var orb = vec3<f32>(0.0);
            let shard = cracks(vec3<f32>(q * 2.6, t * 0.15));
            orb = vec3<f32>(0.02, 0.0, 0.04) + vec3<f32>(0.8, 0.9, 1.0) * (1.0 - smoothstep(0.0, 0.09, shard.x)) * smoothstep(0.3, 0.7, r);
            orb += vec3<f32>(0.6, 0.3, 1.0) * exp(-abs(r - 0.42 - 0.03 * sin(t * 5.0)) * 14.0);
            orb *= smoothstep(0.3, 0.42, r);
        
    return orb;
}
