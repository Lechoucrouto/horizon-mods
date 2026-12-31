use super::starwyrm_api::{Ability, AbilityInfo, IconStyle};
use super::Game;

pub struct Constellation;

impl Ability for Constellation {
    const INFO: AbilityInfo = AbilityInfo::new(
        "constellation",
        "Constellation",
        "Draw with stars, then set them alight",
        IconStyle::constellation(),
    );

    fn on_activate(game: &mut Game<'_>) {
        super::starwyrm::select_constellation(game);
    }
}
