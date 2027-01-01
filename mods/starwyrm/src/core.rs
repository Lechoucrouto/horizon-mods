// The menu, and the passing of keys, clicks and frames to abilities.
use self::api::{Ability, Aim, Ctx, DVec3, Frame, Instant, Running, Visual, world};
use super::{Game, Screen};
use horizon_client::gfx::effect::SceneEffect;
use horizon_client::hud::{HudBatch, rgba};
use horizon_client::text::Text;
use std::sync::{LazyLock, Mutex};
use winit::keyboard::KeyCode;

type Entry = (&'static str, &'static dyn Ability, &'static str);

static ALL: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let mut all = abilities::all();
    all.sort_by_key(|a| a.1.info().order);
    all
});

/// Every ability's shader in one, with what picks between them.
static SHADER: LazyLock<String> = LazyLock::new(|| {
    let mut s = String::from(api::PRELUDE);
    let mut icons = String::from("fn icon(i: i32, q: vec2<f32>, t: f32) -> vec3<f32> {\n");
    let mut scenes = String::new();
    for (i, (id, _, wgsl)) in ALL.iter().enumerate() {
        s.push_str(wgsl);
        icons.push_str(&format!("    if (i == {i}) {{ return {id}_icon(q, t); }}\n"));
        scenes.push_str(&format!(
            "    if (mode == {}) {{ return {id}_scene(s); }}\n",
            i + 2
        ));
    }
    icons.push_str("    return vec3<f32>(0.0);\n}\n");
    s.push_str(&icons);
    s.push_str(api::MENU);
    s.push_str(&format!(
        "@fragment\nfn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {{
    let uv = pos.xy / fx.screen.xy;
    let size = fx.screen.zw;
    let raw = textureLoad(depth, vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0)), 0);
    let far = select(10000.0, length(unproject(uv, max(raw, 0.000001))), raw > 0.0);
    let s = Scene(pos, normalize(unproject(uv, 0.5)), far, raw <= 0.0);
    let mode = i32(fx.data[2].x);
    if (mode == 0) {{ return menu(s); }}
    if (mode == 1) {{ return aim_marker(s.dir, s.surface); }}
{scenes}    return vec4<f32>(0.0);
}}\n"
    ));
    s
});

struct Menu {
    opened: Instant,
    orbs: Vec<DVec3>,
}

#[derive(Default)]
struct State {
    menu: Option<Menu>,
    aim: Option<usize>,
    /// Oldest first.
    running: Vec<(usize, Box<dyn Running>)>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);
static EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn hovered(menu: &Menu, look: DVec3) -> Option<usize> {
    menu.orbs.iter().position(|o| o.dot(look) > 0.986)
}

fn cast(state: &mut State, ctx: &mut Ctx<'_, '_>, which: usize, target: DVec3) {
    // One of each at a time.
    state.running.retain(|r| r.0 != which);
    let running = ALL[which].1.cast(ctx, target);
    state.running.push((which, running));
}

pub(super) fn key(game: &mut Game<'_>, key: KeyCode) {
    if game.screen != Screen::Playing || game.player.is_none() {
        return;
    }
    let mut ctx = Ctx { game };
    let mut state = state();
    if key != KeyCode::KeyB {
        for (_, running) in &mut state.running {
            running.key(&mut ctx, key);
        }
        return;
    }
    // B ends the newest thing that wants ending, else opens or shuts the menu.
    if state.aim.take().is_some() || state.menu.take().is_some() {
        return;
    }
    if state.running.iter_mut().rev().any(|r| r.1.stop(&mut ctx)) {
        return;
    }
    let flat = ctx.flat();
    let side = DVec3::new(-flat.z, 0.0, flat.x);
    // Spread over an arc, closer together the more there are.
    let gap = (1.6 / ALL.len().max(1) as f64).min(0.4);
    let orbs = (0..ALL.len())
        .map(|i| {
            let across = (i as f64 - (ALL.len() - 1) as f64 / 2.0) * gap;
            (flat * across.cos() + side * across.sin() + DVec3::Y * 0.08).normalize()
        })
        .collect();
    state.menu = Some(Menu {
        opened: Instant::now(),
        orbs,
    });
}

/// A click while playing. True when the game shouldn't act on it.
pub(super) fn click(game: &mut Game<'_>, left: bool, pressed: bool) -> bool {
    let mut ctx = Ctx { game };
    let mut state = state();
    if let Some(which) = state.aim {
        if pressed {
            state.aim = None;
            if left && let Aim::Ground { least, .. } = ALL[which].1.aim() {
                let target = ctx.aimed_ground(least);
                cast(&mut state, &mut ctx, which, target);
            }
        }
        return true;
    }
    if state.menu.is_some() {
        if !pressed {
            return true;
        }
        if !left {
            state.menu = None;
            return true;
        }
        let look = ctx.look();
        let picked = state.menu.as_ref().and_then(|m| hovered(m, look));
        if let Some(which) = picked {
            state.menu = None;
            match ALL[which].1.aim() {
                Aim::Now => {
                    let feet = ctx.feet();
                    cast(&mut state, &mut ctx, which, feet);
                }
                Aim::Ground { .. } => {
                    state.aim = Some(which);
                    ctx.say("Left-click: place it. Right-click: cancel");
                }
            }
        }
        return true;
    }
    state
        .running
        .iter_mut()
        .rev()
        .any(|r| r.1.click(&mut ctx, left, pressed))
}

/// Makes the frame's scene and draws the menu's labels.
pub(super) fn frame(game: &mut Game<'_>, batch: &mut HudBatch) {
    let mut state = state();
    if game.player.is_none() {
        *state = State::default();
    }
    let playing = game.screen == Screen::Playing;
    let mut ctx = Ctx { game };
    // Every ability moves on; the newest with something to show is drawn.
    let mut shown: Option<(f32, Visual)> = None;
    let mut index = 0;
    while index < state.running.len() {
        let (which, running) = &mut state.running[index];
        match running.frame(&mut ctx) {
            Frame::Show(visual) => shown = Some(((*which + 2) as f32, visual)),
            Frame::Idle => {}
            Frame::Done => {
                state.running.remove(index);
                continue;
            }
        }
        index += 1;
    }
    let mut hover = -1.0;
    if let Some(which) = state.aim
        && let Aim::Ground {
            least,
            reach,
            ghost,
            height,
        } = ALL[which].1.aim()
    {
        let ground = ctx.aimed_ground(least);
        let time = EPOCH.elapsed().as_secs_f32();
        shown = Some((1.0, Visual::new(&[time, reach, ghost, height], vec![ground])));
    }
    if playing && let Some(menu) = &state.menu {
        let (eye, look) = (ctx.eye(), ctx.look());
        let over = hovered(menu, look);
        for (i, (_, ability, _)) in ALL.iter().enumerate() {
            let info = ability.info();
            let at = eye + menu.orbs[i] * 10.0 - DVec3::Y * 1.9;
            let Some([x, y]) = ctx.game.native_project(at.to_array()) else {
                continue;
            };
            let lines: &[&str] = if over == Some(i) {
                &[info.name, info.about]
            } else {
                &[info.name]
            };
            let color = if over == Some(i) {
                rgba(120, 40, 200, 255)
            } else {
                rgba(40, 40, 60, 255)
            };
            for (row, line) in lines.iter().enumerate() {
                let text = Text::literal(*line);
                let width = ctx.game.gui.atlas.font.width_text(&text);
                let y = y + 11.0 * row as f32;
                batch.text_styled(&ctx.game.gui.atlas, &text, x - width / 2.0, y, color, false);
            }
        }
        hover = over.map_or(-1.0, |i| i as f32);
        let points = menu.orbs.iter().map(|o| eye + *o * 10.0).collect();
        let values = [menu.opened.elapsed().as_secs_f32(), ALL.len() as f32];
        shown = Some((0.0, Visual::new(&values, points)));
    }
    let effect = shown.map(|(mode, visual)| {
        static BUILT: LazyLock<&'static str> = LazyLock::new(|| SHADER.as_str());
        let mut data = [0.0; 16];
        data[..8].copy_from_slice(&visual.values[..8]);
        data[8] = mode;
        data[9] = hover;
        data[12..].copy_from_slice(&visual.values[8..]);
        SceneEffect {
            shader: *BUILT,
            data,
            points: visual.points.into_iter().map(|p| (p, 0.0)).collect(),
        }
    });
    if let Some(renderer) = &mut ctx.game.renderer {
        renderer.set_scene_effect(effect);
    }
}

pub(super) fn server_tick(game: &mut Game<'_>) {
    world::tick(game);
}
