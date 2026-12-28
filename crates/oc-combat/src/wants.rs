//! What this crate needs that the contract does not have yet. Each says who should answer or write it.

use crate::{
    aim::Help,
    pickups::Loot,
    throw::{Arc, Thing},
    wheel::FIELDS,
};
use bevy::prelude::*;

/// A bullet or a swing hit a car. Answered by the vehicles system: it wears the car, breaks glass, starts a fire.
#[derive(Message, Clone, Copy, Debug)]
pub struct ShotCar {
    pub car: Entity,
    pub by: Option<Entity>,
    /// What the same hit would do to a person's chest.
    pub amount: f32,
    pub at: Vec3,
    /// The direction the bullet flew, length 1.
    pub way: Vec3,
}

/// The police have cuffed the player. Written by the police system; this crate answers with the way to the station and `Setback`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Cuffed {
    pub who: Entity,
}

/// Turn the player's view by this much, in radians: recoil, and aim help on a pad. Answered by core, which owns the camera.
#[derive(Message, Clone, Copy, Debug)]
pub struct TurnView {
    /// To the left.
    pub yaw: f32,
    /// Up.
    pub pitch: f32,
}

/// The player's help with aiming. Written by the settings: `magnet` 0 turns the bending of shots off; `pull` should be 0 with a
/// mouse and about 0.6 with a pad.
#[derive(Resource, Clone, Copy, Debug)]
pub struct AimHelp(pub Help);
impl Default for AimHelp {
    fn default() -> Self {
        AimHelp(Help { magnet: 0.35, pull: 0.0 })
    }
}

/// The weapon id a person has in hand, empty for bare hands. Written here on everybody; for figures (draw it) and sound (which shot a
/// `Fired` was).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wields(pub &'static str);

/// The same with what is screwed onto it, such as `rifle-quiet-sight-lamp`. Written here beside [`Wields`]; for the figures.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fitted(pub &'static str);

/// On a car with doors that stand open: a bullet meets their metal. Written by core.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[component(storage = "SparseSet")]
pub struct OpenDoors(pub crate::trace::Doors);

/// On somebody who is drawn low and bent forward on their feet or knees, a medic at a patient or an officer behind a car: their head is
/// lower and further ahead for a bullet, too. Written by core.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kneels;

/// On somebody who carries a box, drags a body or swims: the weapon is put away until it is gone, and no gun, blow, block or
/// cover on foot. Written by core.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HandsFull;

/// The story has taken the player's weapons, or their will to use them: nothing is drawn and no blow starts, on foot or in a car.
/// What they own stays theirs. Written by core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unarmed(pub bool);

/// How dark the screen is while the player is taken to the hospital or the station, 0 to 1, with a word on it. Drawn by the HUD.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Blackout {
    pub dark: f32,
    pub text: &'static str,
}

/// On everybody in a car whose gun is out of the window. Written here, and taken away again. `Act` is then `Aim`, `Fire` or `Reload`
/// instead of `Sit`.
/// - **Core**: while the player has it, do not swing the camera back behind the car.
/// - **Figures**: lean out and hold the arm along `way`; without it the hands stay on the wheel.
/// - **HUD**: `Held::aiming` shows the crosshair as on foot. Its bindings have aim and fire for the car already; `Reload`,
///   `NextWeapon` and `LastWeapon` should count in a car too. Until then an empty gun is loaded by itself.
///
/// People in cars shoot when somebody sends the contract's `Attack` for them, as on foot. **Police, people and missions** decide that
/// with `driveby::answer`, or core does it for them, as crates do not know each other.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CarAim {
    /// The gun, in the world.
    pub from: Vec3,
    /// Where it points, length 1.
    pub way: Vec3,
}

/// The player is behind cover. Written here, `None` otherwise; core may bring the camera closer and to the side they look out of.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct InCover(pub Option<CoverView>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverView {
    /// Out of the wall.
    pub normal: Vec2,
    pub low: bool,
    /// 0 hidden to 1 looking out.
    pub out: f32,
    /// Along the wall: the way they look out, or went last.
    pub towards: Vec2,
    /// They look round an edge and not over the wall.
    pub round: bool,
}

/// On a small thing on the ground that the player picks up by walking over it. Drawn by the figures system from `Transform`: a
/// roll of notes, a box of rounds, a vest, a weapon.
#[derive(Component, Clone, Debug)]
pub struct Pickup {
    pub loot: Loot,
    /// When it goes away. `None` stays.
    pub until: Option<f64>,
}

/// An explosion of something thrown or launched. Answered by the vehicles system, which hurts, breaks, lights and is heard.
#[derive(Message, Clone, Copy, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub by: Option<Entity>,
    /// 1 is a burning car.
    pub size: f32,
}

/// On everything that flies or lies there lit, beside its `Transform`. Drawn by the figures system under the name `thing.shape()`.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flies(pub Thing);

/// The way of the throw while the arm is back. Written here; drawn by core as a row of dots and a ring where it comes down.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Aimed(pub Option<Arc>);

/// Smoke out of a can, on an entity with a `Body`; `size` is its radius now. This crate sends `Fx::Smoke` for it. **Whoever looks for
/// people** does not see through it, as through the army's.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SmokeCloud {
    pub size: f32,
}

/// Stinging gas out of a can the police threw, on an entity with a `Body`; `size` is its radius now. One sees through it. This crate
/// sends its `Fx::Smoke`, hurts the player in it and lets everybody else run from it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct GasCloud {
    pub size: f32,
}

/// How much gas the player has in the eyes, 0 to 1. **The HUD** lays a pale veil over the picture.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Choked(pub f32);

/// Where something that others throw at the player will end, or lies by now; from the shout on. Drawn by core as red rings.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Incoming(pub [Option<Vec3>; 3]);

/// Burning ground, on an entity with a `Body` as long as it burns. **Sound** may let it crackle.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Burns;

/// The player looks through the glass on the gun: the field of view, in degrees. **Core** narrows the camera to it, and the **HUD**
/// draws the glass.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Scope(pub Option<f32>);

/// The breath of somebody who looks through the glass, `None` otherwise. Drawn by the **HUD** as a bar.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Breathing(pub Option<BreathView>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreathView {
    /// 1 is full.
    pub left: f32,
    pub held: bool,
}

/// The weapon wheel while it is open. Drawn by the **HUD**. This crate takes the look and the fire keys out of `Pressed` meanwhile.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelNow(pub Option<WheelView>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelView {
    /// The field it points at; the first is bare hands. From the top, clockwise.
    pub at: usize,
    pub fields: [Option<FieldView>; FIELDS],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldView {
    pub id: &'static str,
    pub name: &'static str,
    pub loaded: u32,
    pub spare: u32,
    /// How many are left of something thrown.
    pub thrown: bool,
    pub silenced: bool,
    /// How many weapons lie in this field.
    pub of: usize,
}

/// What there is still room for. `room`: every weapon that is carried, and how many more of it (thrown things) or for it (rounds)
/// can be. A club has room for none.
///
/// The gun that the next silencer, larger magazine, sight and lamp would go on: the one in hand if it takes one, else another that is
/// carried. `None`: nobody should sell one. Written here for the **shops**.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fits {
    pub silencer: Option<&'static str>,
    pub magazine: Option<&'static str>,
    pub sight: Option<&'static str>,
    pub lamp: Option<&'static str>,
    pub room: [Option<(&'static str, u32)>; 24],
}

/// The smoke of the tactical team is out. **Core** copies it from the police. Nobody throws gas meanwhile.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TeamSmoke(pub bool);

/// The player stands where no officer reaches them and does not come down. **Core** copies it from the police. An officer with a clear
/// line warns them and uses the stunner, as on somebody who runs from an arrest.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutOfReach(pub bool);

/// Gas is in the air, or somebody shouted that it comes. Written here; **core** hands it to the police, whose team keeps its smoke.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GasOut(pub bool);

/// The player gave themselves up: they keep their weapons and pay half the bail. **Core** copies it from the police.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lenient(pub bool);

/// Opens the page of the boot of an own car, or of the locker of an own boat, which hold the same. **Core sends it** when the player
/// asks at the open boot or on the deck; answered here.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenBoot {
    Car,
    Boat,
}
/// Opens the cabinet at home, which is another store like the boot. **Core sends it**; answered here.
#[derive(Message, Clone, Copy, Debug)]
pub struct OpenCabinet;
/// They want to change clothes there instead. **The wardrobe** answers, by way of core.
#[derive(Message, Clone, Copy, Debug)]
pub struct ClothesFromBoot;
/// A shop puts this into the boot: a weapon, "vest" or "plates", or with `loose` rounds for that weapon. Answered here.
#[derive(Message, Clone, Debug)]
pub struct Stow {
    pub what: String,
    pub rounds: u32,
    pub loose: bool,
}
/// The player has paid for this weapon, which they were given just now: an arrest does not cost it. Answered here.
#[derive(Message, Clone, Debug)]
pub struct Bought(pub String);
/// What the boot has room for. Written here; **the shops** read it, by way of core.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct BootRoom {
    pub weapons: usize,
    pub vests: usize,
    /// Loose rounds, by weapon.
    pub rounds: Vec<(&'static str, u32)>,
    /// How many more of what is thrown go to those that lie there.
    pub thrown: Vec<(&'static str, u32)>,
}
