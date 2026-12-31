# Adding Starwyrm abilities

Starwyrm's ability system is deliberately small: every ability is a Rust type
that implements `starwyrm_api::Ability`, and the central registry handles
selection, input, rendering, and server ticks. Existing abilities are useful
examples in `abilities/`.

## 1. Create an ability file

Create `mods/starwyrm/abilities/your_ability.rs`:

```rust
use super::starwyrm_api::{Ability, AbilityInfo, EffectBuilder, IconStyle};
use super::Game;
use winit::keyboard::KeyCode;

pub struct YourAbility;

impl Ability for YourAbility {
    const INFO: AbilityInfo = AbilityInfo::new(
        "your-ability",                 // Stable, unique id
        "Your Ability",                 // Selection title
        "A short description of it",   // Subtitle shown when hovered
        IconStyle::custom(
            super::starwyrm_api::Rgb::new(0.25, 0.7, 1.0),
            super::starwyrm_api::Rgb::new(0.9, 0.35, 1.0),
        ),
    );

    fn on_activate(game: &mut Game<'_>) {
        game.send_overlay_message(horizon_client::text::Text::literal(
            "Your ability is ready",
        ));
    }

    fn on_key(_game: &mut Game<'_>, key: KeyCode) -> bool {
        // Return true only when this ability consumed the key.
        key == KeyCode::KeyV
    }

    fn on_frame(game: &mut Game<'_>, _batch: &mut horizon_client::hud::HudBatch)
        -> Option<horizon_client::gfx::effect::SceneEffect>
    {
        let position = game.player.as_ref()?.position;
        let centre = glam::DVec3::new(position.x, position.y + 2.0, position.z);
        let age = super::starwyrm_api::visual::pulse(1.0, 3.0);
        Some(
            EffectBuilder::new(YOUR_SHADER)
                .data(0, age)
                .point(centre, 0.0)
                .build(),
        )
    }
}
```

You only need `on_activate`. Override `on_key`, `on_click`, `on_frame`, or
`on_server_tick` when the ability needs those lifecycle events. Return `true`
from `on_key`/`on_click` when the event is consumed. A frame hook may return a
`SceneEffect`; return `None` when it has nothing to draw.

## 2. Register the source as a support module

The mixin build treats each `[[module]]` source as a sibling Rust module in
`horizon_client::game`. Add a unique module entry to
`mods/starwyrm/horizon-mixin.toml`:

```toml
[[module]]
id = "ability-your-ability"
file = "crates/horizon-client/src/game.rs"
name = "starwyrm_ability_your_ability"
source = "abilities/your_ability.rs"
```

Use the generated module name consistently; the file itself is not declared
with `mod your_ability`.

## 3. Add it to the registry

Open `mods/starwyrm/abilities/registry.rs` and append your registration in the
order you want it to appear in the selection menu:

```rust
AbilityRegistration::of::<super::starwyrm_ability_your_ability::YourAbility>(),
```

The menu supports up to `MAX_ABILITIES` (currently eight) entries. The registry
checks this limit at compile time. Keep ability IDs unique. Registry order
controls the menu order; built-in targeting uses named ability entry points.

## 4. Selection icons

The five stock silhouettes stay tied to the original five menu slots, so keep
the built-in registrations in their current order. New abilities can use
`IconStyle::custom(primary, secondary)` in any slot; it uses a generic,
animated star-and-ring sigil. Both palette colours are linear RGB values in the
0–1 range.

The menu shader in `runtime.rs` exposes reusable WGSL functions:

- `icon_ring(radius, at, width)` draws a soft ring.
- `icon_glow(distance, falloff)` creates an exponential glow.
- `icon_star(q, points, inner, outer)` creates a radial star silhouette.

To add a new silhouette, add an `IconShape` variant in `api.rs`, then add a
matching `shape == N` branch in the `menu()` WGSL function. The shader receives
the shape ID in `fx.points[i].w`, the primary colour in
`fx.points[MAX_ABILITIES + i].xyz`, and the secondary colour in
`fx.points[MAX_ABILITIES * 2 + i].xyz`.

## 5. Effects and gameplay helpers

`EffectBuilder` fills the standard sixteen-float scene-effect data block and
its point list:

```rust
let effect = EffectBuilder::new(YOUR_SHADER)
    .data(0, elapsed_seconds)
    .data(1, intensity)
    .point(world_position, 0.0)
    .build();
```

A shader is a normal WGSL `&'static str`; abilities can define their own
shader rather than use Starwyrm's shared menu shader. For CPU-side animation,
`starwyrm_api::visual` includes `smoothstep`, `pulse`, `glow`, and `mix_rgb`.
The existing `gaze`, aiming, world-edit, and explosion mechanics remain in the
main runtime for now; use the built-in abilities as examples before exposing
more game-specific helpers in the API.

For world changes, do authoritative edits in `on_server_tick` or enqueue work
for the built-in server. Do not mutate the client world from a visual-only
frame hook. Check `game.integrated` when a feature only has a built-in-server
implementation, just as the current abilities do.

## 6. Weapon-style abilities

A weapon is just an ability with state plus input hooks. Put its state in the
ability's own module, start/reset it in `on_activate`, handle attack or reload
keys in `on_key`, and return `true` for keys the weapon consumes. Use
`on_click` for mouse actions, `on_frame` for its visuals, and `on_server_tick`
for authoritative hits or block edits. This keeps weapon behavior isolated
without requiring a separate inheritance system; Rust trait defaults act as
the optional/overridable methods.
