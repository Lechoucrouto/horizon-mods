// The moon comes down.
use super::super::api::{Ability, Aim, Ctx, DVec3, Frame, Info, Instant, Running, Visual, world};

const FALL: f64 = 7.0;
const AFTER: f64 = 12.0;
const CRATER: f64 = 48.0;
const AWAY: f64 = 80.0;

pub struct Def;

impl Ability for Def {
    fn info(&self) -> Info {
        Info {
            name: "Moonfall",
            about: "Bring down the moon. Stand well back",
            order: 4,
        }
    }
    fn aim(&self) -> Aim {
        Aim::Ground {
            least: AWAY,
            reach: CRATER as f32,
            ghost: 36.0,
            height: 30.0,
        }
    }
    fn cast(&self, ctx: &mut Ctx<'_, '_>, target: DVec3) -> Box<dyn Running> {
        // From high up beyond the target, so the caster watches it come.
        let flat = ctx.flat();
        let side = DVec3::new(-flat.z, 0.0, flat.x);
        ctx.say("The moon is falling");
        Box::new(Moon {
            born: Instant::now(),
            target,
            start: target + flat * 110.0 + side * 70.0 + DVec3::Y * 190.0,
            hit: false,
        })
    }
}

struct Moon {
    born: Instant,
    target: DVec3,
    start: DVec3,
    hit: bool,
}

impl Running for Moon {
    fn frame(&mut self, _ctx: &mut Ctx<'_, '_>) -> Frame {
        let age = self.born.elapsed().as_secs_f64();
        if age > FALL + AFTER {
            return Frame::Done;
        }
        if age >= FALL && !self.hit {
            self.hit = true;
            let around = [(0.0, 0.0, 16.0), (30.0, 0.0, 9.0), (-30.0, 0.0, 9.0), (0.0, 30.0, 9.0), (0.0, -30.0, 9.0)];
            world::run(world::Blasts(
                self.target,
                around.map(|(x, z, power)| (DVec3::new(x, 2.0, z), power)).to_vec(),
            ));
            world::run(world::Crater::new(self.target, CRATER, 28.0, 24.0, 0.72));
        }
        // Slow at first, then all at once.
        let k = (age / FALL).min(1.0).powf(2.3);
        let at = self.start.lerp(self.target + DVec3::Y * 8.0, k);
        Frame::Show(Visual::new(&[age as f32], vec![self.target, at, self.start]))
    }
}
