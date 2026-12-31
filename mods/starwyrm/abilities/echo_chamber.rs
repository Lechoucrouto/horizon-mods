use super::starwyrm_api::{Ability, AbilityInfo, EffectBuilder, IconStyle};
use super::Game;
use winit::keyboard::KeyCode;

/// Chrono-Echo Replication: Leaves persistent, semi-solid echoes of the player's path.
pub struct EchoChamber;

impl Ability for EchoChamber {
    const INFO: AbilityInfo = AbilityInfo::new(
        "echo-chamber",              // Stable, unique id
        "Chrono-Echo Replication",   // Selection title
        "Record and project ethereal echoes of past location.", // Subtitle
        IconStyle::custom(
            super::starwyrm_api::Rgb::new(0.2, 0.6, 1.0), // Blue-Green Primary
            super::starwyrm_api::Rgb::new(0.9, 0.5, 0.2), // Orange Secondary
        ),
    );

    fn on_activate(game: &mut Game<'_>) {
        // Initialize the echo recording state (e.g., set a flag on the player/client state)
        game.send_overlay_message(horizon_client::text::Text::literal(
            "Temporal distortion initiated. Echoes are forming...",
        ));
    }

    fn on_key(_game: &mut Game<'_>, key: KeyCode) -> bool {
        // Consume the key press when the ability is used
        true
    }

    fn on_frame(game: &mut Game<'_>, batch: &mut horizon_client::hud::HudBatch)
        -> Option<horizon_client::gfx::effect::SceneEffect>
    {
        // 1. Capture current player position
        let current_pos = game.player.as_ref()?.position;

        // 2. Calculate the effect parameters based on distance from the origin
        // We use a pulsing, distorting shader to represent the temporal residue.
        let time_factor = super::starwyrm_api::visual::pulse(0.5, 1.5);
        
        // The core visual effect will be a trail/field of echoes.
        // In a real implementation, we would track a list of past points and iterate them.
        // Here, we simulate a strong, continuous field radiating from the player's core.
        
        // The advanced shader effect: Gravitational temporal warp field.
        // This simulates distortion and residual energy from the path.
        
        Some(
            EffectBuilder::new(YOUR_SHADER_CHRONO_ECHO) // New Shader Constant
                .data(0, time_factor) // Time/Pulse
                .data(1, current_pos.y) // Y position influence
                .point(current_pos, 0.0)
                .build(),
        )
    }

    fn on_server_tick(game: &mut Game<'_>) {
        // On the server, this ability might enforce a persistent, low-grade area effect
        // at the player's origin point until a cool-down expires.
    }
}
