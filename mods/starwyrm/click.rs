fn starwyrm_click(
    game: &mut crate::game::Game<'_>,
    button: winit::event::MouseButton,
    pressed: bool,
) -> core::ops::ControlFlow<Result<()>> {
    let left = button == winit::event::MouseButton::Left;
    if crate::game::starwyrm::click(game, left, pressed) {
        return core::ops::ControlFlow::Break(Ok(()));
    }
    core::ops::ControlFlow::Continue(())
}
