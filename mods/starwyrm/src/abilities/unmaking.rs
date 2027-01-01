// Reality cracks, a void swells, and at the flash the land inside is gone.
use super::super::api::{Ability, Aim, Ctx, DVec3, Frame, Info, Instant, Running, Visual, world};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const VOID: f64 = 72.0;
const WAKE: f64 = 4.0;
const GROW: f64 = 20.0;
const SHUT: f64 = 27.0;
const DONE: f64 = 36.0;
const BREAK: f64 = 29.25;
const AWAY: f64 = 95.0;
const SKIN: f64 = 1.6;

pub struct Def;

impl Ability for Def {
    fn info(&self) -> Info {
        Info {
            name: "The Unmaking",
            about: "Erase a piece of the world. Run",
            order: 5,
        }
    }
    fn aim(&self) -> Aim {
        Aim::Ground {
            least: AWAY,
            reach: VOID as f32,
            ghost: 10.0,
            height: 4.0,
        }
    }
    fn cast(&self, ctx: &mut Ctx<'_, '_>, target: DVec3) -> Box<dyn Running> {
        let flash = Arc::new(AtomicBool::new(false));
        world::run(Erase::new(target, flash.clone()));
        ctx.say("Reality is breaking");
        Box::new(Unmaking {
            born: Instant::now(),
            centre: target,
            flash,
        })
    }
}

struct Unmaking {
    born: Instant,
    centre: DVec3,
    /// Set as the screen whites out.
    flash: Arc<AtomicBool>,
}

impl Running for Unmaking {
    fn frame(&mut self, _ctx: &mut Ctx<'_, '_>) -> Frame {
        let age = self.born.elapsed().as_secs_f64();
        if age > DONE {
            return Frame::Done;
        }
        if age >= BREAK {
            self.flash.store(true, Ordering::Relaxed);
        }
        let radius = void_radius(age) * (1.0 - smooth(SHUT, SHUT + 2.0, age));
        Frame::Show(Visual::new(&[age as f32, radius as f32], vec![self.centre]))
    }
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far the void means to have reached, `t` seconds after it was called.
fn void_radius(t: f64) -> f64 {
    let x = ((t - WAKE) / GROW).clamp(0.0, 1.0);
    // A lurch at first, then a steady swell.
    VOID * (0.12 * smooth(0.0, 0.05, x) + 0.88 * x.powf(0.8))
}


type Run = (i32, i32, i32, u32, u32);

/// Works the crater out while the void swells, then writes it at the flash.
struct Erase {
    centre: [i32; 3],
    ticks: u64,
    flash: Arc<AtomicBool>,
    /// Chunks still to work out.
    chunks: Vec<[i32; 2]>,
    hollow: Vec<Vec<Run>>,
    skin: Vec<Vec<Run>>,
}

impl Erase {
    fn new(centre: DVec3, flash: Arc<AtomicBool>) -> Self {
        let centre = centre.to_array().map(|v| v.floor() as i32);
        let reach = (VOID + SKIN) as i32 + 1;
        let span = |c: i32| (c - reach).div_euclid(16)..=(c + reach).div_euclid(16);
        Self {
            centre,
            ticks: 0,
            flash,
            chunks: span(centre[0])
                .flat_map(|x| span(centre[2]).map(move |z| [x, z]))
                .collect(),
            hollow: Vec::new(),
            skin: Vec::new(),
        }
    }

    fn work_out(&mut self, w: &world::World<'_, '_>, [cx, cz]: [i32; 2]) {
        let [x0, y0, z0] = self.centre;
        let (mut hollow, mut skin) = (Vec::new(), Vec::new());
        for x in cx * 16..cx * 16 + 16 {
            for z in cz * 16..cz * 16 + 16 {
                let flat = f64::from((x - x0).pow(2) + (z - z0).pow(2));
                let outer = (VOID + SKIN) * (VOID + SKIN) - flat;
                if outer <= 0.0 {
                    continue;
                }
                let deep = y0 - outer.sqrt() as i32;
                let inner = VOID * VOID - flat;
                let floor = (inner > 0.0).then(|| {
                    let half = inner.sqrt() as i32;
                    let mut low = y0 - half;
                    // Bedrock stays.
                    while low < y0 + half && w.is([x, low, z], "bedrock") {
                        low += 1;
                    }
                    hollow.push((x, low, z, (y0 + half - low + 1) as u32, 0));
                    low
                });
                // Under the hole, or the column's part of its rim.
                for y in deep..floor.unwrap_or(y0 + 1) {
                    if w.is_air([x, y, z]) || w.is([x, y, z], "bedrock") {
                        continue;
                    }
                    let weeping = (x * 31 + y * 17 + z * 13).rem_euclid(11) == 0;
                    skin.push((x, y, z, 1, u32::from(weeping)));
                }
            }
        }
        if !hollow.is_empty() {
            self.hollow.push(hollow);
        }
        if !skin.is_empty() {
            self.skin.push(skin);
        }
    }
}

impl world::Task for Erase {
    fn tick(&mut self, w: &mut world::World<'_, '_>) -> bool {
        self.ticks += 1;
        let time = self.ticks as f64 / 20.0;
        let [x, y, z] = self.centre.map(f64::from);
        if time < SHUT {
            w.pull_mobs(DVec3::new(x, y, z), VOID * 1.5, 0.11, 0.07);
        }
        if !w.griefing() {
            return false;
        }
        for _ in 0..3 {
            if let Some(chunk) = self.chunks.pop() {
                self.work_out(w, chunk);
            }
        }
        // The flash; or, should the player's side have gone, long after it.
        let flashed = self.flash.load(Ordering::Relaxed) || time > 90.0;
        if !flashed || !self.chunks.is_empty() {
            return true;
        }
        for _ in 0..8 {
            // The whole hole first, then its skin.
            if let Some(runs) = self.hollow.pop() {
                w.fill(&["minecraft:air"], &runs);
            } else if let Some(runs) = self.skin.pop() {
                w.fill(&["minecraft:blackstone", "minecraft:crying_obsidian"], &runs);
            }
        }
        !self.hollow.is_empty() || !self.skin.is_empty()
    }
}
