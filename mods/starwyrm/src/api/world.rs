// Changing the world. Tasks run on the built-in server, twenty times a second,
// so only in singleplayer: `run` does nothing anyone else can see on a server.
use crate::game::Game;
use crate::game::native_world_edit::{NativeBlockEdit, NativeBlockRun};
use glam::DVec3;
use std::sync::Mutex;

pub trait Task: Send {
    /// One server tick. Return false when finished.
    fn tick(&mut self, world: &mut World<'_, '_>) -> bool;
}

static NEW: Mutex<Vec<Box<dyn Task>>> = Mutex::new(Vec::new());
static RUNNING: Mutex<Vec<Box<dyn Task>>> = Mutex::new(Vec::new());

/// Hands a task to the server.
pub fn run(task: impl Task + 'static) {
    NEW.lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Box::new(task));
}

pub(in crate::game) fn tick(game: &mut Game<'_>) {
    let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    running.append(&mut NEW.lock().unwrap_or_else(|e| e.into_inner()));
    let mut world = World { game };
    running.retain_mut(|task| task.tick(&mut world));
}

pub struct World<'a, 'g> {
    game: &'a mut Game<'g>,
}

impl World<'_, '_> {
    /// The `mobGriefing` game rule: don't damage blocks without it.
    pub fn griefing(&self) -> bool {
        self.game.ui.rules.bool("mob_griefing")
    }
    pub fn explode(&mut self, at: DVec3, power: f32) {
        let source = crate::game::explosion::ExplosionSource::default();
        if let Err(error) = self.game.explode(at.to_array(), power, source) {
            log::warn!("Ability: an explosion failed: {error}");
        }
    }
    /// Drags mobs within `radius` towards `centre`, and lifts them by `lift`.
    pub fn pull_mobs(&mut self, centre: DVec3, radius: f64, strength: f64, lift: f64) {
        for mob in &mut self.game.mobs {
            let (dx, dy, dz) = (
                centre.x - mob.position.x,
                centre.y - mob.position.y,
                centre.z - mob.position.z,
            );
            let far = (dx * dx + dy * dy + dz * dz).sqrt();
            if far < radius && far > 1.0 {
                mob.velocity.x += dx / far * strength;
                mob.velocity.y += dy / far * strength + lift;
                mob.velocity.z += dz / far * strength;
            }
        }
    }
    pub fn is_air(&self, [x, y, z]: [i32; 3]) -> bool {
        self.game.world.is_air(self.game.world.block(x, y, z))
    }
    /// Whether the block's name contains `part`.
    pub fn is(&self, [x, y, z]: [i32; 3], part: &str) -> bool {
        self.game
            .pack
            .assets
            .registry
            .state(self.game.world.block(x, y, z))
            .is_some_and(|s| s.name.contains(part))
    }
    /// Blocks abilities should leave alone.
    pub fn unbreakable(&self, at: [i32; 3]) -> bool {
        ["bedrock", "barrier", "portal", "command_block", "reinforced"]
            .iter()
            .any(|n| self.is(at, n))
    }
    /// Sets one block. `notify` lets water and sand react, at a cost.
    pub fn set(&mut self, at: [i32; 3], name: &str, notify: bool) -> bool {
        let Some(state) = self.game.pack.assets.registry.default_state(name) else {
            return false;
        };
        self.game.place_state(at, state, !notify, true).is_ok()
    }
    /// Many blocks at once, straight into the chunks: far cheaper than `set`.
    /// Each run is `(x, lowest y, z, height, index into palette)`.
    pub fn fill(&mut self, palette: &[&str], runs: &[(i32, i32, i32, u32, u32)]) {
        let edit = NativeBlockEdit {
            palette: palette.iter().map(|&n| n.to_owned()).collect(),
            runs: runs
                .iter()
                .map(|&(x, y, z, height, block)| NativeBlockRun {
                    x,
                    z,
                    y,
                    height,
                    surface: None,
                    block,
                    only: None,
                })
                .collect(),
            ..Default::default()
        };
        let dimension = self.game.dim.id().to_owned();
        if let Err(error) = self.game.native_edit_blocks(&dimension, &edit) {
            log::warn!("Ability: could not fill: {error}");
        }
    }
}

/// Stock task: a ragged crater with a charred skin, spreading from the centre.
pub struct Crater {
    cells: Vec<(f64, [i32; 3], &'static str)>,
    per_tick: usize,
}

impl Crater {
    /// `radius` out, `depth` down and `height` cleared above; below
    /// `lava` of the depth it fills with lava (1.0 for none).
    pub fn new(centre: DVec3, radius: f64, depth: f64, height: f64, lava: f64) -> Self {
        let [cx, cy, cz] = centre.to_array().map(|v| v.floor() as i32);
        let reach = radius as i32 + 2;
        let mut cells = Vec::new();
        for x in -reach..=reach {
            for y in -(depth as i32) - 2..=height as i32 {
                for z in -reach..=reach {
                    let (dx, dy, dz) = (f64::from(x), f64::from(y), f64::from(z));
                    let tall = if dy < 0.0 { depth } else { height };
                    let rough = 0.09 * ((dx * 0.7).sin() + (dz * 0.9).sin() + (dy * 1.3).sin());
                    let q = (dx / radius).powi(2) + (dy / tall).powi(2) + (dz / radius).powi(2)
                        + rough;
                    let block = if q <= 1.0 && dy < -depth * lava {
                        "minecraft:lava"
                    } else if q <= 1.0 {
                        "minecraft:air"
                    } else if q <= 1.2 && dy <= 0.0 {
                        if (x * 31 + y * 17 + z * 13).rem_euclid(7) == 0 {
                            "minecraft:magma_block"
                        } else {
                            "minecraft:blackstone"
                        }
                    } else {
                        continue;
                    };
                    cells.push((dx * dx + dy * dy + dz * dz, [cx + x, cy + y, cz + z], block));
                }
            }
        }
        cells.sort_by(|a, b| b.0.total_cmp(&a.0));
        let per_tick = if cells.len() > 100_000 { 3000 } else { 1500 };
        Self { cells, per_tick }
    }
}

impl Task for Crater {
    fn tick(&mut self, world: &mut World<'_, '_>) -> bool {
        if !world.griefing() {
            return false;
        }
        let mut changed = 0;
        while changed < self.per_tick {
            let Some((_, at, block)) = self.cells.pop() else {
                return false;
            };
            if world.is_air(at) || world.unbreakable(at) {
                continue;
            }
            // Only the skin tells its neighbours.
            let skin = block != "minecraft:air" && block != "minecraft:lava";
            if world.set(at, block, skin) {
                changed += 1;
            }
        }
        true
    }
}

/// Stock task: explosions now, at `(offset from centre, power)`.
pub struct Blasts(pub DVec3, pub Vec<(DVec3, f32)>);

impl Task for Blasts {
    fn tick(&mut self, world: &mut World<'_, '_>) -> bool {
        for &(offset, power) in &self.1 {
            world.explode(self.0 + offset, power);
        }
        false
    }
}
