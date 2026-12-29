// The built-in server is the game with no renderer.
fn starwyrm_server(game: &mut crate::game::Game<'_>) {
    if game.renderer.is_none() {
        crate::game::starwyrm::server_tick(game);
    }
}
