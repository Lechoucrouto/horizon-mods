use super::starwyrm_api::{Ability, AbilityInfo, IconStyle};
use super::Game;
use winit::keyboard::KeyCode;

pub struct Starwyrm;

impl Ability for Starwyrm {
    const INFO: AbilityInfo = AbilityInfo::new(
        "starwyrm",
        "Starwyrm",
        "A dragon of night sky. U: supernova",
        IconStyle::dragon(),
    );

    fn on_activate(game: &mut Game<'_>) {
        super::starwyrm::activate_wyrm(game);
    }

    fn on_key(game: &mut Game<'_>, key: KeyCode) -> bool {
        if key != KeyCode::KeyU || !super::starwyrm::wyrm_is_active() {
            return false;
        }
        super::starwyrm::use_wyrm_key(game, key);
        true
    }
}
