//! What this crate needs or offers that `oc-contract` does not have yet, and who answers it. All of it may be missing.

use crate::figure::Seat;
use bevy::prelude::*;
use glam::Affine3A;

pub use crate::{
    figure::{Cabin, Carries, Holds, Own, Perch, Wheel},
    looks::{Diver, FieldDress, Looks},
    swim::{Afloat, Way},
};

/// On the two entities whose `Mesh3d` this crate fills with all people in sight: the crowd and the player. **Core answers** by
/// adding its one material (`MeshMaterial3d<Retro>`) to them; until then nothing is drawn. The vertices are already in the world,
/// and the contact shadows are part of the mesh, so core drops its own figures and their shadows.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum FigureMesh {
    Crowd,
    Player,
}

/// The weapon id a person has in hand, empty for bare hands. **Weapons** write it on everybody (combat has the same component).
/// A gun with a silencer has `-quiet` behind its id, one with a sight `-sight` and one with a lamp `-lamp`, in this order. Without it the player's hand is read from `Held`, and others who aim or swing get a pistol or a baton.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wields(pub &'static str);

/// Colours somebody wears instead of their own: the people of a gang. **Anyone** adds it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    /// `0xrrggbb`
    pub top: u32,
    pub legs: u32,
    /// A cap in this colour; `None` for a bare head.
    pub hat: Option<u32>,
}

/// Exactly what somebody wears, whatever their seed or colours say: the player's wardrobe. **Anyone** adds it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Wears(pub Looks);

/// On whoever sits where nobody can see them, as in closed armour: they are not drawn. **Core** writes it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inside;

/// On the player while the camera is at their own eye, behind the glass on a gun: they are not drawn. **Core** writes it. Not the
/// same as [`Inside`], which whoever keeps the armour takes away again.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unseen;

/// Whether the picture is from the player's own eyes, and from where: they are then drawn without a head, with their hands before
/// the eye, and exactly where the camera is. **Core** writes `now` in every frame before `Phase::Show`; `eye` is **written here**:
/// where the eye of the player is on their seat, from the hips and in the frame of the seat, for whoever places the camera there.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct OwnEyes {
    pub now: Option<Own>,
    pub eye: Vec3,
    /// What their left and right hand are closed round, along it and to the thumb's end, in the world. **Core** writes it for all that
    /// is no steering wheel of a car: that one is in `now`. Without it they have the open hands that everybody has.
    pub rods: Option<[Vec3; 2]>,
}

/// How somebody stands besides their `Act`. **Core** writes `crouch` for walkers, **combat** writes `lean` behind cover. Without
/// it the player crouches while `Action::Crouch` is down.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Stance {
    pub crouch: bool,
    /// Looking out of cover: 1 to the person's left, -1 to the right.
    pub lean: f32,
}

/// Where a rider touches what they ride, in the world: `Bike::rider` of the vehicles crate and `Rider` of the water crate as a
/// component. **Core** writes it on `Seated` people each frame in `Phase::Move`. Without it everybody sits as in a car, which is
/// right for cars.
#[derive(Component, Clone, Copy, Debug)]
pub struct Rides {
    /// `Sit` on bikes, which lean by themselves; in boats the `pose` of the seat.
    pub pose: Perch,
    pub seat: Vec3,
    pub turn: Quat,
    /// Left, right.
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    pub torso_lean: f32,
}
impl Rides {
    pub fn sat(&self) -> Seat {
        let Rides { pose, seat, turn, hands, feet, torso_lean } = *self;
        Seat { perch: pose, hips: seat, turn, hands: Some(hands), feet, lean: torso_lean, bows: 0.0 }
    }
    /// The frame that the body has, from its hips: that of the seat, but who stands stays upright while the boat rolls. `OwnEyes::eye`
    /// is in this one.
    pub fn root(&self) -> Affine3A {
        self.sat().root(1.0)
    }
}

/// Somebody looks at this place in the world, once the lag has passed (seconds): the head turns to it, as far as a neck can.
/// Films and the chat put it on, and take it away when they are done. Nobody else writes it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Glance {
    pub at: Vec3,
    pub lag: f32,
}

/// How somebody on foot holds themselves who does something of their own: they lie on a towel, dance, sweep, stand on a board. All in
/// their own frame: from the point between their feet, x to their left, y up, z ahead. **Anyone** writes it, as often as it moves, and
/// takes it away again. It counts only while nothing more urgent goes on: while `Act` is `Move`, `Sit` or `Talk`.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Posed {
    /// `Stand` puts the hips over the feet; for the others they are at `hips`.
    pub perch: Perch,
    pub hips: Vec3,
    pub turn: Quat,
    /// Left, right. `None`: on the thighs.
    pub hands: Option<[Vec3; 2]>,
    pub feet: [Vec3; 2],
    pub lean: f32,
}

/// Where a limp body really lies, as it falls and slides away from its `Body`. **Written here** while `Act::Limp` lasts. Core
/// lets the person get up there, medics and the police walk there, combat puts what the dead leave there.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Lies {
    pub at: Vec3,
    pub asleep: bool,
}

/// The end of the barrel in the world. **Written here** on everybody near with a gun in hand; effects draw the flash there and
/// the start of the tracer.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Muzzle(pub Vec3);

/// A thing on the ground, on an entity with a `Transform`: a weapon id, or `notes`, `rounds`, `vest`. **Anyone** (combat's
/// `Pickup`) adds it; this crate draws it, slowly turning.
#[derive(Component, Clone, Debug)]
pub struct Loose(pub String);

/// Beside [`Loose`] on what flies through the air, or fell and lies where it fell: it is drawn as its `Transform` turns it, the
/// barrel or the shaft along +z, and does not float over the ground.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Airborne;

/// On everybody in a car whose gun is out of the window: they lean out and hold it along `way`. **Combat** writes it (its own
/// component of this name) and takes it away again; `Act` is then `Aim`, `Fire` or `Reload` instead of `Sit`.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CarAim {
    /// The gun, in the world.
    pub from: Vec3,
    /// Where it points, length 1.
    pub way: Vec3,
}

/// On somebody who lies there and is lifted onto something: the picture goes from how they lie to flat on their back with the hips at
/// `hips`, `share` of the way. `turn` takes somebody who stands to how they lie then. **Anyone** writes it as often as it changes.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Lifted {
    pub hips: Vec3,
    pub turn: Quat,
    pub share: f32,
}

/// On somebody limp whom `by` pulls along by the hands. The pull is all in the picture: the body goes where those hands are, `by`
/// turns round to it and walks backwards. **Core** copies it from the hideouts' `Dragged` (there `by` is always the player) and
/// takes it away with it. Who moves `Body` stays the same.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dragged {
    pub by: Entity,
}
