# Making an ability

An ability is two files in `src/abilities/` (next to this guide), named alike (lower case, digits,
underscores):

    sunburst.rs     what it does
    sunburst.wgsl   what it looks like, and its menu icon

Nothing else needs editing: it appears in the B menu on the next build. Start
by copying `_template.rs` and `_template.wgsl`.

## The Rust side

`pub struct Def;` implements `Ability`:

| Method | What it's for |
|---|---|
| `info` | Name, subtitle and `order` in the menu (required) |
| `aim` | `Aim::Now` (default) or `Aim::Ground { least, reach, ghost, height }` for a placement marker |
| `cast` | Start it; returns your `Running` value (required) |

Your `Running` type holds the state of one cast:

| Method | What it's for |
|---|---|
| `frame` | Every drawn frame. Return `Show(visual)`, `Idle` or `Done` (required) |
| `click` | Mouse buttons while it runs; return `true` to stop the game using them |
| `key` | Keys other than B |
| `stop` | B was pressed; return `true` if you handled it, `false` to open the menu |

Defaults for the last three do nothing. Only one cast of each ability runs at a
time. The newest one with something to show is the one drawn.

`ctx` gives: `feet`, `eye`, `look`, `flat`, `looked_at(reach)`,
`aimed_ground(least)`, `say(message)`, `singleplayer()`.

## Changing the world

`world::run(task)` hands a task to the built-in server (singleplayer only; on a
server it does nothing). Ready made:

- `world::Blasts(centre, vec![(offset, power)])`: explosions.
- `world::Crater::new(centre, radius, depth, height, lava)`: a crater that
  spreads outward. `lava` is the share of the depth above which it stays dry;
  1.0 for no lava.

Or implement `world::Task`. Its `tick` runs 20 times a second and returns
`false` when done. The `World` it gets has `griefing`, `explode`, `pull_mobs`,
`is_air`, `is`, `unbreakable`, `set` (one block) and `fill` (many at once; use
it for anything over a few thousand). Check `griefing()` before breaking blocks.

To tell a task something later (as the Singularity does when it collapses),
share an `Arc<AtomicBool>` with it.

## The shader side

Write two functions, prefixed with the file's name:

    fn sunburst_scene(s: Scene) -> vec4<f32>      // rgb added, a darkens
    fn sunburst_icon(q: vec2<f32>, t: f32) -> vec3<f32>

`Visual::new(values, points)` on the Rust side becomes `value(0..12)` and
`point(i)` (already relative to the eye; at most 48 points).

`Scene` has `pos`, `dir`, `surface` (distance to the world, 10000 for sky) and
`sky`. Helpers, in `src/api/prelude.wgsl`:

- Effects: `glow_at`, `beam`, `ground_ring`, `ground_cracks`, `shockwave`,
  `fireball`, `sparks`, `starfield`, `surface_point`
- Maths: `hash`, `noise`, `fbm`, `cracks`, `nebula`, `hit_capsule`,
  `hit_triangle`, `pass_distance`, `unproject`
- Icons: `icon_disc`, `icon_ring`, `icon_glow`, `icon_line`, `icon_star`,
  `icon_swirl`

## Rules that will save you a build

- All abilities' shaders become one. Give your own functions and constants
  names no other ability uses (prefix them).
- WGSL reserves ordinary words such as `from`, `target`, `filter` and `self`.
- A shader error isn't caught by the build: it shows only in the browser
  console (F12), and then no ability draws.
- Keep per-pixel loops small. Test whether the ray passes near before doing
  expensive work.
- `.rs` files are pasted into a module, so start them with `//`, not `//!`.

## Building by hand

`python3 assemble.py mods/starwyrm` (from the repo root) writes the
`runtime.rs` the build compiles. Don't edit or commit that file.
