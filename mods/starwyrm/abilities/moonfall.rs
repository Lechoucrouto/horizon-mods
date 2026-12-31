use super::starwyrm_api::{Ability, AbilityInfo, IconStyle};
use super::Game;

pub struct Moonfall;

impl Ability for Moonfall {
    const INFO: AbilityInfo = AbilityInfo::new(
        "moonfall",
        "Moonfall",
        "Bring down the moon. Stand well back",
        IconStyle::moonfall(),
    );

    fn on_activate(game: &mut Game<'_>) {
        super::starwyrm::select_moonfall(game);
    }
}
