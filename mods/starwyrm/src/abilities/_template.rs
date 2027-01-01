// Sunburst: a small, complete ability to copy. Files starting with _ are left
// out of the mod: copy both to `sunburst.rs` and `sunburst.wgsl` to use it.
use super::super::api::{Ability, Aim, Ctx, DVec3, Frame, Info, Instant, Running, Visual, world};

pub struct Def;

impl Ability for Def {
    fn info(&self) -> Info {
        Info {
            name: "Sunburst",
            about: "A little sun, wherever you like",
            order: 10,
        }
    }
    fn aim(&self) -> Aim {
        Aim::Ground {
            least: 12.0,
            reach: 8.0,
            ghost: 2.0,
            height: 3.0,
        }
    }
    fn cast(&self, ctx: &mut Ctx<'_, '_>, target: DVec3) -> Box<dyn Running> {
        ctx.say("Sunburst!");
        world::run(world::Blasts(target, vec![(DVec3::Y, 6.0)]));
        Box::new(Sun {
            born: Instant::now(),
            at: target + DVec3::Y * 3.0,
        })
    }
}

struct Sun {
    born: Instant,
    at: DVec3,
}

impl Running for Sun {
    fn frame(&mut self, _ctx: &mut Ctx<'_, '_>) -> Frame {
        let age = self.born.elapsed().as_secs_f32();
        if age > 3.0 {
            return Frame::Done;
        }
        // These arrive in the shader as value(0) and point(0).
        Frame::Show(Visual::new(&[age], vec![self.at]))
    }
}
