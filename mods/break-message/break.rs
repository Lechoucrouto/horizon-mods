// Runs before the game's own `break_block`, which then carries on.
fn before_break(game: &mut crate::game::Game<'_>, pos: [i32; 3]) {
    let [x, y, z] = pos;
    game.send_overlay_message(horizon_client::text::Text::literal(format!(
        "Native mod: broke a block at {x}, {y}, {z}"
    )));
}
