// A dragon made of night sky, and its supernova.
use super::super::api::{Ability, Ctx, DVec3, Frame, Info, Instant, Running, Visual, world};
use winit::keyboard::KeyCode;

const SPINE: usize = 40;
const STRAIGHT: f64 = 4.5;
const ARRIVE: f64 = 7.0;
const DEPART: f64 = 7.5;
const BLAST: f32 = 1.8;
const NOVA_END: f32 = 9.0;
const CRATER: f64 = 24.0;

struct Portal {
    centre: glam::DVec3,
    /// Towards the side the dragon can be seen on.
    normal: glam::DVec3,
}

struct Leave {
    at: f64,
    from: glam::DVec3,
    speed: glam::DVec3,
    portal: Portal,
}

struct Nova {
    when: Instant,
    target: DVec3,
    exploded: bool,
}
struct Wyrm {
    born: Instant,
    centre: glam::DVec3,
    arrival: Portal,
    leave: Option<Leave>,
    nova: Option<Nova>,
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bezier(p: [glam::DVec3; 4], t: f64) -> glam::DVec3 {
    let u = 1.0 - t;
    p[0] * (u * u * u) + p[1] * (3.0 * u * u * t) + p[2] * (3.0 * u * t * t) + p[3] * (t * t * t)
}

impl Wyrm {
    /// The wide weaving circle, `s` seconds after joining it, from the centre.
    /// It starts behind the player, as they stood at the call.
    fn orbit(&self, s: f64) -> glam::DVec3 {
        let n = self.arrival.normal;
        let a = n.z.atan2(n.x) + std::f64::consts::FRAC_PI_4 + s * 0.55;
        let radius = 16.0 + 3.0 * (s * 0.31).sin();
        glam::DVec3::new(
            a.cos() * radius,
            13.0 + 4.0 * (s * 0.73).sin(),
            a.sin() * radius + 5.0 * (s * 0.47).sin() * smooth(0.0, 4.0, s),
        )
    }

    /// Where the head is `t` seconds after the call.
    fn head(&self, t: f64) -> glam::DVec3 {
        if let Some(leave) = &self.leave
            && t > leave.at
        {
            let since = t - leave.at;
            let out = -leave.portal.normal;
            let end = leave.portal.centre;
            let way = [
                leave.from,
                leave.from + leave.speed * 1.2,
                end - out * 9.0,
                end,
            ];
            return if since < 3.5 {
                bezier(way, since / 3.5)
            } else {
                end + out * (since - 3.5) * 14.0
            };
        }
        if t >= ARRIVE {
            return self.centre + self.orbit(t - ARRIVE);
        }
        // Straight out of the middle of the portal and over the player.
        let (c, n) = (self.arrival.centre, self.arrival.normal);
        let (start, turn_at) = (c - n * 34.0, c + n * 32.0);
        let speed = 66.0 / STRAIGHT;
        if t < STRAIGHT {
            return start + n * speed * t;
        }
        // Then bank into the circle.
        let end = self.centre + self.orbit(0.0);
        let into = (self.orbit(0.1) - self.orbit(0.0)) * 10.0;
        let third = (ARRIVE - STRAIGHT) / 3.0;
        bezier(
            [turn_at, turn_at + n * speed * third, end - into * third, end],
            (t - STRAIGHT) / (ARRIVE - STRAIGHT),
        )
    }
}


pub struct Def;

impl Ability for Def {
    fn info(&self) -> Info {
        Info {
            name: "Starwyrm",
            about: "A dragon of night sky. U: supernova",
            order: 1,
        }
    }
    fn cast(&self, ctx: &mut Ctx<'_, '_>, _target: DVec3) -> Box<dyn Running> {
        let (feet, flat) = (ctx.feet(), ctx.flat());
        ctx.say("A rift opens...");
        // A portal ahead and above, facing the player.
        Box::new(Wyrm {
            born: Instant::now(),
            centre: feet,
            arrival: Portal {
                centre: feet + flat * 24.0 + DVec3::Y * 13.0,
                normal: -flat,
            },
            leave: None,
            nova: None,
        })
    }
}

impl Running for Wyrm {
    /// B sends it home.
    fn stop(&mut self, ctx: &mut Ctx<'_, '_>) -> bool {
        let at = self.born.elapsed().as_secs_f64();
        if self.leave.is_some() || at < DEPART {
            // Too soon, or already going: B may open the menu.
            return self.leave.is_none();
        }
        let from = self.head(at);
        let speed = (from - self.head(at - 0.1)) * 10.0;
        let out = DVec3::new(speed.x, 0.0, speed.z).normalize_or(ctx.flat());
        let mut end = from + out * 28.0;
        end.y = end.y.max(ctx.feet().y + 9.0);
        self.leave = Some(Leave {
            at,
            from,
            speed,
            portal: Portal {
                centre: end,
                normal: -out,
            },
        });
        ctx.say("Starwyrm returns to the void");
        true
    }

    /// U: a supernova where the player looks.
    fn key(&mut self, ctx: &mut Ctx<'_, '_>, key: KeyCode) {
        if key != KeyCode::KeyU || self.nova.is_some() || self.leave.is_some() {
            return;
        }
        let target = ctx.aimed_ground(CRATER + 6.0);
        self.nova = Some(Nova {
            when: Instant::now(),
            target,
            exploded: false,
        });
        ctx.say("Supernova!");
    }

    fn frame(&mut self, ctx: &mut Ctx<'_, '_>) -> Frame {
        let age = self.born.elapsed().as_secs_f64();
        if self.leave.as_ref().is_some_and(|l| age - l.at > DEPART) {
            return Frame::Done;
        }
        // Once it has arrived, the circle drifts after the player.
        if age > ARRIVE && self.leave.is_none() {
            self.centre += (ctx.feet() - self.centre) * 0.01;
        }
        let mut points: Vec<DVec3> = (0..SPINE)
            .map(|i| self.head(age - i as f64 * 0.075))
            .collect();
        let (portal, open, clip, night) = match &self.leave {
            Some(l) => {
                let since = age - l.at;
                (
                    &l.portal,
                    smooth(0.0, 1.0, since) * (1.0 - smooth(6.4, 7.4, since)),
                    true,
                    1.0 - smooth(5.5, DEPART, since),
                )
            }
            None => (
                &self.arrival,
                smooth(0.0, 1.2, age) * (1.0 - smooth(6.3, DEPART, age)),
                age < DEPART,
                smooth(0.0, 2.0, age),
            ),
        };
        let nova = self.nova.as_ref().map_or(-1.0, |n| n.when.elapsed().as_secs_f32());
        let target = self.nova.as_ref().map_or(DVec3::ZERO, |n| n.target);
        points.push(self.head(age + 0.12));
        points.push(portal.centre);
        points.push(target);
        points.push(portal.centre + portal.normal);
        if let Some(n) = &mut self.nova
            && !n.exploded
            && nova >= BLAST
        {
            n.exploded = true;
            world::run(world::Blasts(n.target, vec![(DVec3::Y, 10.0)]));
            world::run(world::Crater::new(n.target, CRATER, 15.0, 14.0, 1.0));
        }
        if nova > NOVA_END {
            self.nova = None;
        }
        let values = [
            age as f32,
            night as f32,
            if nova <= NOVA_END { nova } else { -1.0 },
            open as f32,
            if clip { 1.0 } else { 0.0 },
        ];
        Frame::Show(Visual::new(&values, points))
    }
}

