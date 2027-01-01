// Stars pinned to the land, then set alight along the lines between them.
use super::super::api::{Ability, Ctx, DVec3, Frame, Info, Instant, Running, Visual, world};

const MOST_STARS: usize = 8;
const GATHER: f64 = 1.2;
const RUN: f64 = 30.0;
const LINGER: f64 = 4.0;

pub struct Def;

impl Ability for Def {
    fn info(&self) -> Info {
        Info {
            name: "Constellation",
            about: "Draw with stars, then set them alight",
            order: 3,
        }
    }
    fn cast(&self, ctx: &mut Ctx<'_, '_>, _target: DVec3) -> Box<dyn Running> {
        ctx.say("Left-click: pin a star. Right-click: ignite");
        Box::new(Sky {
            born: Instant::now(),
            stars: Vec::new(),
            lit: None,
            dropped: false,
        })
    }
}

struct Sky {
    born: Instant,
    stars: Vec<DVec3>,
    lit: Option<Instant>,
    dropped: bool,
}

impl Sky {
    fn ignite(&mut self, ctx: &mut Ctx<'_, '_>) {
        self.lit = Some(Instant::now());
        world::run(burn(&self.stars));
        ctx.say("The sky falls");
    }
}

impl Running for Sky {
    fn click(&mut self, ctx: &mut Ctx<'_, '_>, left: bool, pressed: bool) -> bool {
        if self.lit.is_some() || self.dropped {
            return false;
        }
        if !pressed {
            return true;
        }
        if left {
            if let (at, true) = ctx.looked_at(96.0) {
                self.stars.push(at);
                if self.stars.len() == MOST_STARS {
                    self.ignite(ctx);
                }
            }
        } else if self.stars.len() >= 2 {
            self.ignite(ctx);
        } else {
            self.dropped = true;
        }
        true
    }
    /// B throws an unlit drawing away.
    fn stop(&mut self, _ctx: &mut Ctx<'_, '_>) -> bool {
        if self.lit.is_some() || self.dropped {
            return false;
        }
        self.dropped = true;
        true
    }
    fn frame(&mut self, ctx: &mut Ctx<'_, '_>) -> Frame {
        let over = self.lit.is_some_and(|l| {
            l.elapsed().as_secs_f64() > GATHER + path_length(&self.stars) / RUN + LINGER
        });
        if over || self.dropped {
            return Frame::Done;
        }
        let mut points = self.stars.clone();
        // While drawing, a thread follows the crosshair.
        if self.lit.is_none()
            && let (at, true) = ctx.looked_at(96.0)
        {
            points.push(at);
        }
        let values = [
            self.born.elapsed().as_secs_f32(),
            self.lit.map_or(-1.0, |l| l.elapsed().as_secs_f32()),
            points.len() as f32,
            self.stars.len() as f32,
        ];
        Frame::Show(Visual::new(&values, points))
    }
}

fn path_length(stars: &[glam::DVec3]) -> f64 {
    stars.windows(2).map(|w| w[0].distance(w[1])).sum()
}


struct Burn {
    /// `(distance along the lines, block, charred)`, the farthest first.
    cells: Vec<(f64, [i32; 3], bool)>,
    /// `(distance along the lines, star)` still to explode.
    stars: Vec<(f64, DVec3)>,
    ticks: u64,
}

/// The trench under the lines: every block within reach, by how far the fire
/// has to run to get there.
fn burn(stars: &[DVec3]) -> Burn {
    let mut cells = std::collections::HashMap::new();
    let mut marks = vec![(0.0, stars[0])];
    let mut run = 0.0;
    for pair in stars.windows(2) {
        let length = pair[0].distance(pair[1]);
        let steps = (length / 0.8).ceil().max(1.0) as u32;
        for step in 0..=steps {
            let t = f64::from(step) / f64::from(steps);
            let at = pair[0].lerp(pair[1], t);
            let [x, y, z] = at.to_array().map(|v| v.floor() as i32);
            for dx in -4i32..=4 {
                for dy in -8i32..=4 {
                    for dz in -4i32..=4 {
                        let wide = f64::from(dx * dx + dz * dz).sqrt();
                        // Narrowing as it goes down.
                        let reach = 3.2 + f64::from(dy.min(0)) * 0.3;
                        let inside = wide <= reach && dy >= -7;
                        let skin = !inside && wide <= reach + 1.2 && dy <= 0;
                        if inside || skin {
                            let cell = cells
                                .entry([x + dx, y + dy, z + dz])
                                .or_insert((run + length * t, skin));
                            cell.1 &= skin;
                        }
                    }
                }
            }
        }
        run += length;
        marks.push((run, pair[1]));
    }
    let mut cells: Vec<_> = cells.into_iter().map(|(at, (d, c))| (d, at, c)).collect();
    cells.sort_by(|a, b| b.0.total_cmp(&a.0));
    marks.reverse();
    Burn {
        cells,
        stars: marks,
        ticks: 0,
    }
}

impl world::Task for Burn {
    fn tick(&mut self, w: &mut world::World<'_, '_>) -> bool {
        self.ticks += 1;
        // How far the fire has run.
        let front = (self.ticks as f64 / 20.0 - GATHER) * RUN;
        while let Some(&(at, star)) = self.stars.last()
            && at <= front
        {
            self.stars.pop();
            w.explode(star + DVec3::Y, 5.0);
        }
        let grief = w.griefing();
        let mut changed = 0;
        while changed < 1500 && self.cells.last().is_some_and(|c| c.0 <= front) {
            let Some((_, at, charred)) = self.cells.pop() else {
                break;
            };
            if !grief || w.is_air(at) || w.unbreakable(at) {
                continue;
            }
            let [x, y, z] = at;
            let block = if !charred {
                "minecraft:air"
            } else if (x * 31 + y * 17 + z * 13).rem_euclid(3) == 0 {
                "minecraft:magma_block"
            } else {
                "minecraft:blackstone"
            };
            if w.set(at, block, charred) {
                changed += 1;
            }
        }
        !self.cells.is_empty() || !self.stars.is_empty()
    }
}

