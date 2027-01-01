// A black hole that drags in mobs, eats the land and then bursts.
use super::super::api::{Ability, Aim, Ctx, DVec3, Frame, Info, Instant, Running, Visual, world};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const FEED: f64 = 14.0;
const COLLAPSE: f64 = 3.0;

pub struct Def;

impl Ability for Def {
    fn info(&self) -> Info {
        Info {
            name: "Singularity",
            about: "A black hole that eats the land",
            order: 2,
        }
    }
    fn aim(&self) -> Aim {
        Aim::Ground {
            least: 26.0,
            reach: 16.0,
            ghost: 2.3,
            height: 11.0,
        }
    }
    fn cast(&self, ctx: &mut Ctx<'_, '_>, target: DVec3) -> Box<dyn Running> {
        let centre = target + DVec3::Y * 11.0;
        let collapsed = Arc::new(AtomicBool::new(false));
        world::run(Feeding {
            centre,
            ticks: 0,
            collapsed: collapsed.clone(),
        });
        ctx.say("Singularity. B collapses it");
        Box::new(Hole {
            born: Instant::now(),
            centre,
            collapse: None,
            collapsed,
        })
    }
}

struct Hole {
    born: Instant,
    centre: DVec3,
    collapse: Option<Instant>,
    /// Tells the server's side to stop feeding and burst.
    collapsed: Arc<AtomicBool>,
}

impl Running for Hole {
    fn stop(&mut self, _ctx: &mut Ctx<'_, '_>) -> bool {
        if self.collapse.is_some() {
            return false;
        }
        self.collapse = Some(Instant::now());
        true
    }
    fn frame(&mut self, _ctx: &mut Ctx<'_, '_>) -> Frame {
        let age = self.born.elapsed().as_secs_f64();
        if self.collapse.is_none() && age > FEED {
            self.collapse = Some(Instant::now());
        }
        let collapse = self.collapse.map_or(-1.0, |c| c.elapsed().as_secs_f64());
        if collapse > COLLAPSE {
            return Frame::Done;
        }
        if collapse > 0.8 {
            self.collapsed.store(true, Ordering::Relaxed);
        }
        let grow = smooth(0.0, 2.0, age) * (1.0 - smooth(0.0, 0.8, collapse));
        let night = smooth(0.0, 1.5, age) * (1.0 - smooth(1.5, COLLAPSE, collapse));
        let values = [age as f32, grow as f32, collapse as f32, night as f32];
        Frame::Show(Visual::new(&values, vec![self.centre]))
    }
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}


struct Feeding {
    centre: DVec3,
    ticks: u64,
    collapsed: Arc<AtomicBool>,
}

impl world::Task for Feeding {
    fn tick(&mut self, w: &mut world::World<'_, '_>) -> bool {
        self.ticks += 1;
        let [cx, cy, cz] = self.centre.to_array();
        if self.collapsed.load(Ordering::Relaxed) || self.ticks > 20 * 20 {
            w.explode(self.centre - DVec3::Y * 6.0, 12.0);
            return false;
        }
        w.pull_mobs(self.centre, 40.0, 0.04, 0.06);
        if !w.griefing() {
            return true;
        }
        // The reach widens as it feeds.
        let reach = 4.0 + (self.ticks as f64 / 20.0).min(12.0);
        for i in 0..14u64 {
            let n = (self.ticks * 14 + i) as f64;
            let angle = n * 2.399963;
            let radius = reach * (n * 0.754877).fract().sqrt();
            let x = (cx + angle.cos() * radius).floor() as i32;
            let z = (cz + angle.sin() * radius).floor() as i32;
            // The top block of this column.
            for y in (cy as i32 - 26..=cy as i32 - 4).rev() {
                if w.is_air([x, y, z]) {
                    continue;
                }
                if !w.unbreakable([x, y, z]) {
                    w.set([x, y, z], "minecraft:air", true);
                }
                break;
            }
        }
        true
    }
}

