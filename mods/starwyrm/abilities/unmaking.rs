use super::starwyrm_api::{Ability, AbilityInfo, IconStyle};
use super::Game;

pub struct Unmaking;

impl Ability for Unmaking {
    const INFO: AbilityInfo = AbilityInfo::new(
        "unmaking",
        "The Unmaking",
        "Erase a piece of the world. Run",
        IconStyle::unmaking(),
    );

    fn on_activate(game: &mut Game<'_>) {
        super::starwyrm::select_unmaking(game);
    }
}
