fn twinkle(pos: vec4<f32>, at: vec3<f32>, size: f32) -> f32 {
    let along = dot(at, normalize(at));
    let dir = normalize(unproject(pos.xy / fx.screen.xy, 0.5));
    let t = dot(at, dir);
    if (t <= 0.0 || along <= 0.0) { return 0.0; }
    let miss = length(dir * t - at) / max(size, 0.01);
    let core = exp(-miss * miss * 4.0);
    // Four points, in screen space.
    let side = normalize(cross(at, vec3<f32>(0.0, 1.0, 0.0)));
    let up = normalize(cross(side, at));
    let rel = dir * t - at;
    let q = vec2<f32>(dot(rel, side), dot(rel, up)) / max(size, 0.01);
    let spikes = exp(-abs(q.x) * 14.0 - abs(q.y) * 0.9) + exp(-abs(q.y) * 14.0 - abs(q.x) * 0.9);
    return core * 2.0 + spikes;
}
fn constellation(pos: vec4<f32>, dir: vec3<f32>, surface: f32) -> vec4<f32> {
    let t = value(0u);
    let lit = value(1u);
    let count = i32(value(2u));
    let pinned = i32(value(3u));
    let burning = lit >= 0.0;
    var light = vec3<f32>(0.0);
    var dim = 0.45;
    if (burning) { dim = 0.6 * smoothstep(0.0, 0.8, lit); }
    if (surface > 9000.0) {
        light += vec3<f32>(step(0.995, hash(floor(dir * 130.0)))) * 0.8;
    }
    let lift = vec3<f32>(0.0, 6.0, 0.0);
    let heat = clamp(lit / 1.2, 0.0, 1.0);
    let front = (lit - 1.2) * 30.0;
    var run = 0.0;
    let p = dir * min(surface, 9000.0);
    for (var i = 0; i < count; i++) {
        let ground = fx.points[i].xyz;
        let star = ground + lift;
        if (i < pinned) {
            let pop = 1.0 + 0.25 * sin(t * 5.0 + f32(i) * 2.0) + heat * 0.8;
            light += vec3<f32>(1.0, 0.93, 0.75) * twinkle(pos, star, 0.55 * pop);
            let stem = pass_distance(dir, ground, star);
            if (length(ground) < surface + 8.0) { light += vec3<f32>(0.35, 0.6, 1.0) * exp(-stem * 22.0) * 0.6; }
        }
        if (i + 1 >= count) { continue; }
        let next = fx.points[i + 1].xyz;
        let length_ = distance(ground, next);
        let pending = i + 1 >= pinned;
        // The thread between the stars, with light running along it.
        let ab = next - ground;
        let along = dot(ab, dir);
        let k = clamp((dot(star, dir) * along - dot(star, ab)) / max(dot(ab, ab) - along * along, 0.0001), 0.0, 1.0);
        let near = star + ab * k;
        let off = length(near - dir * max(dot(near, dir), 0.0));
        var thread = exp(-off * 14.0) + 0.25 * exp(-off * 2.5) * heat;
        thread *= 0.7 + 0.5 * pow(0.5 + 0.5 * sin(k * length_ * 1.5 - t * 9.0), 4.0);
        if (pending) { thread *= 0.35 * step(0.5, fract(k * length_ * 0.8 - t * 2.0)); }
        light += mix(vec3<f32>(0.35, 0.75, 1.0), vec3<f32>(1.0, 0.85, 0.5), heat) * thread;
        // Its shadow on the land.
        let flat = next.xz - ground.xz;
        let gk = clamp(dot(p.xz - ground.xz, flat) / max(dot(flat, flat), 0.0001), 0.0, 1.0);
        let gd = length(p.xz - ground.xz - flat * gk);
        let level = mix(ground.y, next.y, gk);
        let touching = surface < 9000.0 && abs(p.y - level) < 9.0;
        let passed = front - (run + length_ * gk);
        if (touching) {
            light += vec3<f32>(0.3, 0.55, 1.0) * exp(-gd * 4.0) * 0.5 * f32(!pending);
            if (burning && passed > 0.0) {
                let since = passed / 30.0;
                let flow = noise(vec3<f32>(p.xz * 1.3, t * 2.0));
                light += vec3<f32>(1.0, 0.42, 0.06) * exp(-gd * 0.7) * (0.3 + pow(flow, 3.0) * 2.5) * exp(-since * 0.5);
            }
        }
        // The curtain of fire: a standing sheet over the line.
        if (burning && !pending) {
            let n = vec3<f32>(-flat.y, 0.0, flat.x) / max(length(flat), 0.001);
            let facing = dot(dir, n);
            if (abs(facing) > 0.02) {
                let hit = dot(ground, n) / facing;
                if (hit > 0.0 && hit < surface) {
                    let q = dir * hit;
                    let u = dot(q.xz - ground.xz, flat) / dot(flat, flat);
                    if (u >= 0.0 && u <= 1.0) {
                        let since = (front - (run + length_ * u)) / 30.0;
                        let v = q.y - mix(ground.y, next.y, u);
                        if (since > 0.0 && v > -1.0) {
                            let ripple = noise(vec3<f32>(u * length_ * 1.6, v * 0.25 - t * 5.0, f32(i)));
                            let height = 34.0 * exp(-since * 0.9) * (0.5 + ripple);
                            let body = exp(-v / max(height * 0.35, 0.3)) * exp(-since * 0.8);
                            var tint = mix(vec3<f32>(1.0, 0.95, 0.75), vec3<f32>(0.35, 0.5, 1.0), clamp(v / 14.0, 0.0, 1.0));
                            tint = mix(tint, vec3<f32>(0.7, 0.2, 0.9), clamp(since * 0.6, 0.0, 1.0));
                            light += tint * body * (0.35 + ripple * ripple * 2.0);
                        }
                        // The head of the fire.
                        let head = abs(since * 30.0);
                        light += vec3<f32>(1.0, 0.95, 0.85) * exp(-head * 0.5) * exp(-max(v, 0.0) * 0.08) * step(0.0, v + 1.0);
                    }
                }
            }
        }
        run += length_;
    }
    return vec4<f32>(light, dim);
}
fn constellation_scene(s: Scene) -> vec4<f32> {
    return constellation(s.pos, s.dir, s.surface);
}
fn constellation_icon(q: vec2<f32>, t: f32) -> vec3<f32> {
    let r = length(q);
    var orb = vec3<f32>(0.0);
            orb = vec3<f32>(0.01, 0.02, 0.09) + nebula(0.6) * noise(vec3<f32>(q * 3.0, t * 0.3)) * 0.12;
            var stars = array<vec2<f32>, 5>(vec2<f32>(-0.65, -0.2), vec2<f32>(-0.25, 0.4), vec2<f32>(0.1, -0.1), vec2<f32>(0.42, 0.3), vec2<f32>(0.66, -0.3));
            for (var k = 0; k < 5; k++) {
                if (k < 4) {
                    let ab = stars[k + 1] - stars[k];
                    let h = clamp(dot(q - stars[k], ab) / dot(ab, ab), 0.0, 1.0);
                    orb += vec3<f32>(0.4, 0.8, 1.0) * exp(-length(q - stars[k] - ab * h) * 45.0);
                }
                let at = q - stars[k];
                orb += vec3<f32>(1.0, 0.95, 0.8) * (exp(-length(at) * 20.0) + 0.5 * exp(-abs(at.x * at.y) * 900.0 - length(at) * 8.0))
                    * (0.8 + 0.3 * sin(t * 4.0 + f32(k)));
            }
        
    return orb;
}
