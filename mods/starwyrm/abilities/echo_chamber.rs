use super::starwyrm_api::{Ability, AbilityInfo, IconStyle};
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

    fn on_key(_game: &mut Game<'_>, _key: KeyCode) -> bool {
        // No key is bound to Echo Chamber yet; let the runtime handle it.
        false
    }

    fn on_server_tick(_game: &mut Game<'_>) {
        // On the server, this ability might enforce a persistent, low-grade area effect
        // at the player's origin point until a cool-down expires.
    }
}
