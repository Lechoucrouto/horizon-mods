// The white void. `icon` (made from every ability's) paints the orbs.
fn menu(s: Scene) -> vec4<f32> {
    let age = value(0u);
    let count = i32(value(1u));
    let over = i32(fx.data[2].y);
    // The white sweeps outwards from the player, then covers everything.
    var cover = smoothstep(0.0, 4.0, age * 70.0 - s.surface);
    if (s.sky) { cover = smoothstep(0.1, 0.45, age); }
    cover = max(cover, smoothstep(0.45, 0.7, age));
    var colour = vec3<f32>(0.93, 0.94, 0.97) - vec3<f32>(0.05, 0.04, 0.0) * max(s.dir.y, 0.0);
    if (s.dir.y < -0.02) {
        let at = s.dir * (-1.62 / s.dir.y);
        let f = abs(fract(at.xz) - 0.5);
        let line = smoothstep(0.47, 0.5, max(f.x, f.y));
        colour -= vec3<f32>(0.16, 0.14, 0.08) * line * exp(-length(at.xz) * 0.09);
    }
    for (var i = 0; i < count; i++) {
        let c = normalize(point(i));
        let side = normalize(cross(c, vec3<f32>(0.0, 1.0, 0.0)));
        let up = cross(side, c);
        let front = dot(s.dir, c);
        if (front < 0.8) { continue; }
        let size = select(0.12, 0.145, over == i);
        let pop = smoothstep(0.2, 0.6, age);
        let q = vec2<f32>(dot(s.dir, side), dot(s.dir, up)) / front / (size * max(pop, 0.001));
        let r = length(q);
        colour -= vec3<f32>(0.18) * exp(-abs(r - 1.05) * 5.0) * pop;
        let inside = 1.0 - smoothstep(0.98, 1.01, r);
        if (inside > 0.0) { colour = mix(colour, icon(i, q, age), inside * pop); }
        let rim = exp(-abs(r - 1.0) * 28.0) + select(0.0, exp(-abs(r - 1.2 - 0.03 * sin(age * 6.0)) * 30.0), over == i);
        colour = mix(colour, vec3<f32>(0.45, 0.15, 0.8), clamp(rim, 0.0, 1.0) * pop);
    }
    // The cursor.
    let centre = (s.pos.xy - fx.screen.xy * 0.5) / fx.screen.y;
    let ring = 1.0 - smoothstep(0.0, 0.002, abs(length(centre) - 0.012) - 0.0015);
    colour = mix(colour, vec3<f32>(0.1, 0.05, 0.2), ring);
    return vec4<f32>(colour * cover, cover);
}
