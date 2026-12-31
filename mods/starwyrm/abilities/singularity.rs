use super::starwyrm_api::{Ability, AbilityInfo, IconStyle};
use super::Game;

pub struct Singularity;

impl Ability for Singularity {
    const INFO: AbilityInfo = AbilityInfo::new(
        "singularity",
        "Singularity",
        "A black hole that eats the land",
        IconStyle::singularity(),
    );

    fn on_activate(game: &mut Game<'_>) {
        super::starwyrm::select_singularity(game);
    }
}
