use super::starwyrm_api::{AbilityRegistration, AbilityRegistry};

/// The order here is the order shown in the selection menu.
pub static REGISTRY: AbilityRegistry = AbilityRegistry::new(&[
    AbilityRegistration::of::<super::starwyrm_ability_starwyrm::Starwyrm>(),
    AbilityRegistration::of::<super::starwyrm_ability_singularity::Singularity>(),
    AbilityRegistration::of::<super::starwyrm_ability_constellation::Constellation>(),
    AbilityRegistration::of::<super::starwyrm_ability_moonfall::Moonfall>(),
    AbilityRegistration::of::<super::starwyrm_ability_unmaking::Unmaking>(),
    AbilityRegistration::of::<super::starwyrm_ability_pale_engine::PaleEngine>(),
    AbilityRegistration::of::<super::starwyrm_ability_echo_chamber::EchoChamber>(),
]);
