// The ability API: what an ability implements, and what it can use.
use crate::game::Game;
use horizon_client::text::Text;
use winit::keyboard::KeyCode;
pub use glam::DVec3;
pub use horizon_os::time::Instant;

/// How an ability shows in the menu. Lower `order` is further left.
pub struct Info {
    pub name: &'static str,
    pub about: &'static str,
    pub order: u32,
}

/// What happens between picking an ability and casting it.
pub enum Aim {
    /// Cast at once.
    Now,
    /// A marker follows the crosshair until a click: never nearer than
    /// `least`, showing harm out to `reach`, with a ghost ball of radius
    /// `ghost` hanging `height` above the ground.
    Ground { least: f64, reach: f32, ghost: f32, height: f32 },
}

/// What the ability's shader gets this frame: `value(0..12)` and `point(i)`.
#[derive(Default)]
pub struct Visual {
    pub values: [f32; 12],
    pub points: Vec<DVec3>,
}

impl Visual {
    pub fn new(values: &[f32], points: Vec<DVec3>) -> Self {
        let mut all = [0.0; 12];
        all[..values.len()].copy_from_slice(values);
        Self { values: all, points }
    }
}

/// A running ability's answer each frame.
pub enum Frame {
    Show(Visual),
    /// Still running, with nothing to draw.
    Idle,
    Done,
}

/// An ability: override what differs from the default.
pub trait Ability: Sync {
    fn info(&self) -> Info;
    fn aim(&self) -> Aim {
        Aim::Now
    }
    /// Starts it. `target` is the aimed ground, or the player's feet.
    fn cast(&self, ctx: &mut Ctx<'_, '_>, target: DVec3) -> Box<dyn Running>;
}

/// An ability while it is going on.
pub trait Running: Send {
    fn frame(&mut self, ctx: &mut Ctx<'_, '_>) -> Frame;
    /// A mouse button. Return true to keep the game from acting on it.
    fn click(&mut self, _ctx: &mut Ctx<'_, '_>, _left: bool, _pressed: bool) -> bool {
        false
    }
    /// Any other key pressed while playing.
    fn key(&mut self, _ctx: &mut Ctx<'_, '_>, _key: KeyCode) {}
    /// B was pressed. Return true if that ended or changed the ability; false
    /// lets B open the menu.
    fn stop(&mut self, _ctx: &mut Ctx<'_, '_>) -> bool {
        false
    }
}

/// The player's side of the game, as abilities see it.
pub struct Ctx<'a, 'g> {
    pub(in crate::game) game: &'a mut Game<'g>,
}

impl Ctx<'_, '_> {
    pub fn feet(&self) -> DVec3 {
        self.game.player.as_ref().map_or(DVec3::ZERO, |p| {
            DVec3::new(p.position.x, p.position.y, p.position.z)
        })
    }
    pub fn eye(&self) -> DVec3 {
        self.feet() + DVec3::Y * 1.62
    }
    /// `(yaw, pitch)` of the player's aim, in radians.
    fn angles(&mut self) -> (f64, f64) {
        self.game.player_camera_entity().map_or((0.0, 0.0), |a| {
            (f64::from(a.y_rot).to_radians(), f64::from(a.x_rot).to_radians())
        })
    }
    /// The way the player faces, kept level.
    pub fn flat(&mut self) -> DVec3 {
        let (yaw, _) = self.angles();
        DVec3::new(-yaw.sin(), 0.0, yaw.cos())
    }
    pub fn look(&mut self) -> DVec3 {
        let (_, pitch) = self.angles();
        self.flat() * pitch.cos() - DVec3::Y * pitch.sin()
    }
    /// The block under the crosshair (true), or the point `reach` along it.
    pub fn looked_at(&mut self, reach: f64) -> (DVec3, bool) {
        let eye = self.eye();
        let far = eye + self.look() * reach;
        let v = |a: DVec3| horizon_core::geometry::Vec3::new(a.x, a.y, a.z);
        let hit = self.game.mob_world_base(&[]).clip_block(v(eye), v(far));
        hit.map_or((far, false), |h| (DVec3::new(h.x, h.y, h.z), true))
    }
    /// Ground under the crosshair, at least `least` blocks away.
    pub fn aimed_ground(&mut self, least: f64) -> DVec3 {
        let (mut ground, hit) = self.looked_at(96.0);
        let feet = self.feet();
        if !hit {
            ground.y = feet.y;
        }
        let away = DVec3::new(ground.x - feet.x, 0.0, ground.z - feet.z);
        if away.length() < least {
            let out = away.normalize_or(self.flat()) * least;
            ground = DVec3::new(feet.x + out.x, ground.y, feet.z + out.z);
        }
        ground
    }
    /// A message over the hotbar.
    pub fn say(&mut self, message: &str) {
        self.game.send_overlay_message(Text::literal(message.to_owned()));
    }
    /// Whether this is the player's own world, where `world::run` acts.
    pub fn singleplayer(&self) -> bool {
        self.game.integrated.is_some()
    }
}
