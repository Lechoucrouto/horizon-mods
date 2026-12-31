//! Public building blocks for Starwyrm abilities.
//!
//! An ability is a small type implementing [`Ability`]. The registry stores
//! its callbacks, so the game hooks do not need to know about individual
//! abilities.

use glam::DVec3;
use horizon_client::gfx::effect::SceneEffect;
use horizon_client::hud::HudBatch;
use winit::keyboard::KeyCode;

use super::Game;

/// Maximum number of entries supported by the built-in selection shader.
pub const MAX_ABILITIES: usize = 8;
/// Maximum number of world-space points available to a scene-effect shader.
pub const MAX_SCENE_POINTS: usize = 48;

/// A linear RGB colour used to tint a selection icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb {
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    pub fn to_vec3(self) -> DVec3 {
        DVec3::new(f64::from(self.r), f64::from(self.g), f64::from(self.b))
    }
}

/// The built-in silhouette used by an ability's selection-menu icon.
///
/// `Sigil` is a reusable star/ring motif. To add a completely new silhouette,
/// add a variant here and a matching branch in `menu()` in `runtime.rs`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconShape {
    Dragon = 0,
    Singularity = 1,
    Constellation = 2,
    Moonfall = 3,
    Unmaking = 4,
    Sigil = 5,
}

/// Shape and two-colour palette for the selection-menu icon.
#[derive(Clone, Copy, Debug)]
pub struct IconStyle {
    pub shape: IconShape,
    pub primary: Rgb,
    pub secondary: Rgb,
}

impl IconStyle {
    pub const fn new(shape: IconShape, primary: Rgb, secondary: Rgb) -> Self {
        Self { shape, primary, secondary }
    }

    pub const fn dragon() -> Self {
        Self::new(IconShape::Dragon, Rgb::new(0.55, 0.32, 1.0), Rgb::new(0.2, 0.9, 0.85))
    }

    pub const fn singularity() -> Self {
        Self::new(IconShape::Singularity, Rgb::new(1.0, 0.55, 0.15), Rgb::new(0.85, 0.1, 0.55))
    }

    pub const fn constellation() -> Self {
        Self::new(IconShape::Constellation, Rgb::new(0.3, 0.7, 1.0), Rgb::new(1.0, 0.9, 0.6))
    }

    pub const fn moonfall() -> Self {
        Self::new(IconShape::Moonfall, Rgb::new(1.0, 0.36, 0.05), Rgb::new(0.78, 0.76, 0.72))
    }

    pub const fn unmaking() -> Self {
        Self::new(IconShape::Unmaking, Rgb::new(0.75, 0.82, 1.0), Rgb::new(0.55, 0.25, 1.0))
    }

    /// A generic animated sigil tinted with the supplied colours.
    pub const fn custom(primary: Rgb, secondary: Rgb) -> Self {
        Self::new(IconShape::Sigil, primary, secondary)
    }
}

/// The name and selection-menu presentation of an ability.
#[derive(Clone, Copy, Debug)]
pub struct AbilityInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub icon: IconStyle,
}

impl AbilityInfo {
    pub const fn new(
        id: &'static str,
        name: &'static str,
        subtitle: &'static str,
        icon: IconStyle,
    ) -> Self {
        Self { id, name, subtitle, icon }
    }
}

/// An ability's optional hooks. Implement only the hooks the ability needs.
///
/// Hooks are called from the existing Starwyrm input, frame, and built-in
/// server tick injections. `on_activate` is called when its menu entry is
/// selected. Return `true` from input hooks when the ability consumed input.
pub trait Ability {
    const INFO: AbilityInfo;

    fn on_activate(game: &mut Game<'_>);

    fn on_key(_game: &mut Game<'_>, _key: KeyCode) -> bool {
        false
    }

    fn on_click(_game: &mut Game<'_>, _left: bool, _pressed: bool) -> bool {
        false
    }

    fn on_frame(_game: &mut Game<'_>, _batch: &mut HudBatch) -> Option<SceneEffect> {
        None
    }

    fn on_server_tick(_game: &mut Game<'_>) {}
}

/// A type-erased ability entry used by [`AbilityRegistry`].
#[derive(Clone, Copy)]
pub struct AbilityRegistration {
    pub info: AbilityInfo,
    activate: for<'a> fn(&mut Game<'a>),
    key: for<'a> fn(&mut Game<'a>, KeyCode) -> bool,
    click: for<'a> fn(&mut Game<'a>, bool, bool) -> bool,
    frame: for<'a> fn(&mut Game<'a>, &mut HudBatch) -> Option<SceneEffect>,
    server_tick: for<'a> fn(&mut Game<'a>),
}

impl AbilityRegistration {
    pub const fn of<A: Ability>() -> Self {
        Self {
            info: A::INFO,
            activate: A::on_activate,
            key: A::on_key,
            click: A::on_click,
            frame: A::on_frame,
            server_tick: A::on_server_tick,
        }
    }
}

/// Ordered collection of abilities displayed by Starwyrm's selection menu.
pub struct AbilityRegistry {
    entries: &'static [AbilityRegistration],
}

impl AbilityRegistry {
    pub const fn new(entries: &'static [AbilityRegistration]) -> Self {
        assert!(entries.len() <= MAX_ABILITIES, "too many Starwyrm abilities for the icon shader");
        Self { entries }
    }

    pub fn entries(&self) -> &'static [AbilityRegistration] {
        self.entries
    }

    pub fn activate(&self, index: usize, game: &mut Game<'_>) -> bool {
        let Some(entry) = self.entries.get(index) else {
            return false;
        };
        (entry.activate)(game);
        true
    }

    pub fn on_key(&self, game: &mut Game<'_>, key: KeyCode) -> bool {
        self.entries.iter().any(|entry| (entry.key)(game, key))
    }

    pub fn on_click(&self, game: &mut Game<'_>, left: bool, pressed: bool) -> bool {
        self.entries.iter().any(|entry| (entry.click)(game, left, pressed))
    }

    pub fn on_frame(&self, game: &mut Game<'_>, batch: &mut HudBatch) -> Option<SceneEffect> {
        self.entries.iter().find_map(|entry| (entry.frame)(game, batch))
    }

    pub fn on_server_tick(&self, game: &mut Game<'_>) {
        for entry in self.entries {
            (entry.server_tick)(game);
        }
    }
}

/// Small CPU-side helpers shared by ability implementations.
pub mod visual {
    use super::Rgb;

    pub fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
        if (to - from).abs() <= f32::EPSILON {
            return if value >= to { 1.0 } else { 0.0 };
        }
        let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn pulse(time: f32, frequency: f32) -> f32 {
        0.5 + 0.5 * (time * frequency).sin()
    }

    pub fn glow(distance: f32, falloff: f32) -> f32 {
        (-distance.abs() * falloff.max(0.0)).exp()
    }

    pub fn mix_rgb(a: Rgb, b: Rgb, amount: f32) -> Rgb {
        let t = amount.clamp(0.0, 1.0);
        Rgb::new(
            a.r + (b.r - a.r) * t,
            a.g + (b.g - a.g) * t,
            a.b + (b.b - a.b) * t,
        )
    }
}

/// A convenient way to construct the renderer's scene-effect payload.
pub struct EffectBuilder {
    shader: &'static str,
    data: [f32; 16],
    points: Vec<(DVec3, f32)>,
}

impl EffectBuilder {
    pub fn new(shader: &'static str) -> Self {
        Self { shader, data: [0.0; 16], points: Vec::new() }
    }

    /// Set one of the sixteen scalar slots in the scene-effect uniform.
    pub fn data(mut self, index: usize, value: f32) -> Self {
        assert!(index < self.data.len(), "scene-effect data index is out of range");
        self.data[index] = value;
        self
    }

    pub fn point(mut self, position: DVec3, size: f32) -> Self {
        assert!(self.points.len() < MAX_SCENE_POINTS, "scene-effect point capacity exceeded");
        self.points.push((position, size));
        self
    }

    pub fn points(mut self, points: Vec<(DVec3, f32)>) -> Self {
        assert!(points.len() <= MAX_SCENE_POINTS, "scene-effect point capacity exceeded");
        self.points = points;
        self
    }

    pub fn build(self) -> SceneEffect {
        SceneEffect { shader: self.shader, data: self.data, points: self.points }
    }
}
