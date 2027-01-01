// Rename `sunburst_` to your file's name: the two functions must be
// `<file>_scene` and `<file>_icon`.

// Light to add (rgb) and how much to darken what's behind (a, 0 to 1).
fn sunburst_scene(s: Scene) -> vec4<f32> {
    let age = value(0u);
    let centre = point(0);
    let fade = 1.0 - smoothstep(2.0, 3.0, age);
    var light = fireball(s, centre, 7.0 * (1.0 - exp(-age * 3.0)), age) * fade;
    light += vec3<f32>(1.0, 0.8, 0.5) * shockwave(s, centre, age * 25.0) * exp(-age * 2.0);
    light += vec3<f32>(1.0, 0.6, 0.2) * sparks(s, centre, age, 14.0, 30) * fade;
    light += vec3<f32>(1.0, 0.4, 0.1) * ground_cracks(s, centre, 12.0) * fade * 2.0;
    return vec4<f32>(light, 0.2 * fade);
}

// The orb in the menu: `q` runs -1 to 1, `t` is seconds.
fn sunburst_icon(q: vec2<f32>, t: f32) -> vec3<f32> {
    var colour = vec3<f32>(0.12, 0.02, 0.0);
    colour += vec3<f32>(1.0, 0.45, 0.05) * icon_swirl(q, 9.0, t) * icon_glow(q, vec2<f32>(0.0), 0.5);
    colour += vec3<f32>(1.0, 0.9, 0.6) * icon_disc(q, vec2<f32>(0.0), 0.3);
    return colour;
}
