fn starwyrm_key(
    game: &mut crate::game::Game<'_>,
    raw: winit::keyboard::KeyCode,
    pressed: bool,
    repeat: bool,
) {
    if pressed && !repeat {
        crate::game::starwyrm::key(game, raw);
    }
}
