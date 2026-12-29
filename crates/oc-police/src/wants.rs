//! What this crate needs or offers that `oc-contract` does not have yet, and who answers it.

use crate::shapes;
pub use crate::{
    course::{Answer, Deed, Outcome, Stage},
    hide::House,
    likeness::Clothes,
    stops::Fault,
};
use bevy::prelude::*;
use oc_contract::Crime;
use std::collections::{BTreeMap, HashSet};

/// Somebody who saw a crime is telling the police and will be done in `calls_in_seconds`. **This crate answers.** Core turns the
/// `Witnessed` of the people and the economy crates into this.
#[derive(Message, Clone, Copy, Debug)]
pub struct Report {
    pub who: Entity,
    pub crime: Crime,
    pub calls_in_seconds: f32,
}

/// The tracker of a stolen car tells where it is. It knows no face: they look for that car, and whoever drives it. **Core writes it**
/// from the theft system, **this crate answers**.
#[derive(Message, Clone, Copy, Debug)]
pub struct Traced {
    pub car: Entity,
    /// The player sits in it.
    pub driven: bool,
}

/// Somebody leads them a dance here, so that they look here and not for the player. **Core writes it** from the friend who comes along,
/// **this crate answers**, unless an officer has the player in sight.
#[derive(Message, Clone, Copy, Debug)]
pub struct Decoy(pub Vec3);

/// What the player looks like at this moment, for descriptions. **The wardrobe writes it**, by way of core. Nothing means that nobody
/// goes by clothes.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Appearance(pub Option<Clothes>);

/// A camera has kept a picture of the player, and the police look at it now: from here on they know the face and these clothes. **Core
/// writes it** from the robberies, **this crate answers**, if there are stars.
#[derive(Message, Clone, Copy, Debug)]
pub struct Pictured(pub Clothes);

/// The player's car was driven like that. **This crate answers**, and only when a patrol sees it. Core turns the `BrokeRule` of traffic
/// into this.
#[derive(Message, Clone, Copy, Debug)]
pub struct BrokeRule {
    pub car: Entity,
    pub fault: Fault,
}

/// The lines at the traffic lights. **Core writes it.** A crew without a siren waits there at red, and at green while there is no room
/// in the junction.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct StopLines(pub Vec<StopLine>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopLine {
    /// The middle of the lane, and the way its cars drive.
    pub at: Vec2,
    pub way: Vec2,
    pub green: bool,
}

/// Which walk signals show "walk", by junction id (`graph.json`): for people walking along x, then along z. **Core writes it** from the
/// signals of the traffic. Officers with somebody in handcuffs cross by them; at a junction that is not listed they wait for a gap.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct WalkSigns(pub BTreeMap<String, [bool; 2]>);

/// No patrol stops the player for how they drive: the player has switched it off, works against the clock, or drives a vehicle with a
/// siren. **Core writes it.** A mission is seen from its `Goal`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoStops(pub bool);

/// A story sends the air unit to this place, as long as it says so; `None` whenever no story does. **Core writes it** each frame, from the
/// missions. From three stars on a helicopter is there within some ten seconds, circles in the player's sight, and flies home when this
/// ends, whatever the stars say then. It adds no stars and changes nothing else: what it does up there is what every other one does.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SendAir(pub Option<AirCall>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirCall {
    pub at: Vec2,
    /// Of whoever is there.
    pub velocity: Vec2,
}

/// The caller was hurt or fled before the call was over. **This crate answers.** Core turns the `CallStopped` of people into this. The crowd shows the prompt and the mark on the map for it.
#[derive(Message, Clone, Copy, Debug)]
pub struct ReportStopped {
    pub who: Entity,
}

/// All stars, calls and searches end now. **This crate answers.** Core turns the `ClearWanted` of the economy (respray) into this.
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct ClearStars;

/// At least this many stars, with the police on their way to the player. **This crate answers.** Missions send it.
#[derive(Message, Clone, Copy, Debug)]
pub struct SetStars {
    pub stars: u8,
}

/// Somebody on the side of the police sees the player at this moment and knows them, as if an officer did: soldiers send it about
/// once a second. **This crate answers**, if there are stars.
#[derive(Message, Clone, Copy, Debug)]
pub struct Spotted;

/// On a car that lies on its side or roof and does not roll any more, until it stands again. **Core writes it.** The crew of such a
/// police car leaves it, and it counts as lost for as long as it lies.
#[derive(Component, Clone, Copy, Debug)]
pub struct Overturned;

/// The handcuffs are on the player. **Combat answers** (its message of the same name) with the way to the station and `Setback`.
/// If no `Setback` comes within ten seconds, this crate sends it and moves the player to [`STATION`] itself.
#[derive(Message, Clone, Copy, Debug)]
pub struct Cuffed {
    pub who: Entity,
}

/// A criminal was cuffed, for whoever wants to know (missions, HUD). This crate has already taken them over with `Release`: they
/// are led to a police car and driven away, or run free if somebody sees to that. **Core** gives the player back what they stole.
#[derive(Message, Clone, Copy, Debug)]
pub struct Arrested {
    pub who: Entity,
    pub by: Entity,
}

/// The police let this person go in peace, with a word or a fine; the `Release` to the crowd comes in the same frame. **People answer**
/// (their `StrollOn`, through core): they walk on instead of running away.
#[derive(Message, Clone, Copy, Debug)]
pub struct WalkOn {
    pub who: Entity,
}

/// A patrol talks to the driver of this car, which stays where it is for so long. Sent again every second. **Traffic answers** (its
/// `WaitThere`, through core).
#[derive(Message, Clone, Copy, Debug)]
pub struct HoldCar {
    pub car: Entity,
    pub seconds: f32,
}

/// On an officer who leads somebody in handcuffs: a hand on the arm of the person to their left. **Core** hands it to the figures.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Leads;

/// On an officer who writes a slip. **Core** puts a pad into their hands.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Writes;

/// On somebody in handcuffs who is hurt, for as long as the officers wait for an ambulance or medics are at work on them. **Core** asks
/// the rescue services, and answers with [`Medics`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeedsMedic {
    /// Too badly for a police car: they go with the ambulance.
    pub badly: bool,
}
/// How far the medics are with somebody who [`NeedsMedic`]. **This crate answers**; core writes it from the rescue services.
#[derive(Message, Clone, Copy, Debug)]
pub struct Medics {
    pub who: Entity,
    pub what: Aid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aid {
    /// They are nearly there. It may come again, after shots drove them back.
    Begun,
    /// Good enough for the police car.
    Patched,
    /// The person is in their ambulance and gone.
    Taken,
    /// Nobody comes, or not any more.
    NoWay,
}

/// How the next cases go that the police have with anybody but the player, and whom a patrol speaks to as soon as it can
/// ([`Deed::Small`] or [`Deed::Driving`]). Never in the game itself: **the play scripts** set it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rehearsal {
    pub answer: Option<Answer>,
    pub outcome: Option<Outcome>,
    pub caught: Option<bool>,
    pub check: Option<Deed>,
}

/// Whom officers have in hand at this moment, but for the player, and how far each case has come. Written here, for whoever wants to
/// know; **the play scripts** wait for a stage of it.
#[derive(Resource, Clone, Debug, Default)]
pub struct Cases(pub Vec<InHand>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InHand {
    pub who: Entity,
    /// The officer who talks to them.
    pub by: Entity,
    pub deed: Deed,
    pub stage: Stage,
}

/// The police have just learned of something the player did, by a call or from an officer: of the act that began then, by
/// `Clock::seconds`. It is sent for small things as well, which give no star. **Hunting** takes the licence for it.
#[derive(Message, Clone, Copy, Debug)]
pub struct Learned {
    pub began: f64,
}

/// This car drove over a spike strip: its tyres are flat. **Vehicles answer** with less grip and speed. Sent once for each car.
#[derive(Message, Clone, Copy, Debug)]
pub struct Spiked {
    pub car: Entity,
}

/// What the police do to the player's own body. **Core reads it**: while `by` is set the player cannot walk, turn or get into a
/// car; while `hands_up` is set core leaves the player's `Act` alone, which is written here in `React`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerHeld {
    /// The officer who is putting the cuffs on.
    pub by: Option<Entity>,
    pub hands_up: bool,
}

/// What the player may know of the police's work. Written here in `Phase::Show`. **The HUD** fills its eye and its bars with it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Watch {
    /// How sure the surest officer is of having found the suspect, 0 to 1.
    pub sure: f32,
    /// The middle of the area they search.
    pub middle: Vec2,
    /// How wide they search, in metres. 0 when nobody does.
    pub radius: f32,
    /// How far out they would know the suspect if they came past, though nobody searches there.
    pub wide: f32,
    /// A witness near the player is telling them: how far the call is, 0 to 1.
    pub call: Option<f32>,
    /// The player works at getting out of the cuffs, 0 to 1.
    pub free: Option<f32>,
}

/// Lanes (ids in graph.json) closed by a roadblock. **Traffic reads it** and sends no cars there.
#[derive(Resource, Clone, Debug, Default)]
pub struct RedLanes(pub HashSet<String>);

/// The police helicopter, next to its `Body` (the middle of the cabin, [`crate::heli::SKID`] above its skids; the origin of the
/// model file is on the ground, so draw that at `Body::at - Vec3::Y * SKID`). **Core draws** the model [`HELICOPTER_MODEL`], turning
/// its parts `main_rotor` and `tail_rotor` while `turns`; until that file is there, the boxes [`shapes::HELICOPTER`],
/// [`shapes::ROTOR`] and [`shapes::TAIL`]. While `lit` a cone of light goes from it to `beam`. **Sound** hums `rotor` on it while
/// `turns`, and its gunner's `Fired` come from this entity: core gives it `Wields("smg")` for the right bang.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Helicopter {
    /// Where the light falls.
    pub beam: Vec3,
    pub lit: bool,
    /// Nose down and right side down are positive, in radians.
    pub pitch: f32,
    pub roll: f32,
    /// The rotors turn. Not on the pad, and not in a wreck.
    pub turns: bool,
    /// Shot down and lying there: **core makes it solid** while it does. This crate removes it later, when nobody looks.
    pub wreck: bool,
    /// Its crew sees the player and knows them.
    pub sees: bool,
}
impl Helicopter {
    /// The turn of the big rotor at a time, in radians.
    pub fn rotor(seconds: f64) -> f32 {
        ((seconds * 34.0) % std::f64::consts::TAU) as f32
    }
}
pub const HELICOPTER_MODEL: &str = "osprey_heli";
/// Where the light is in the model's own frame (+z ahead, +x left, origin on the ground). It shines along +z: turn it to `beam`.
pub const LAMP: Vec3 = Vec3::new(0.5, 0.36, 1.78);

/// The middle of the pad on the flat roof of the police station, and the heading of a helicopter there. **Core draws** the pad.
pub const PAD: (Vec2, f32) = (Vec2::new(227.7, 155.2), std::f32::consts::FRAC_PI_2);

/// What hides the player from the police besides walls. **Core writes it** from water (diving) and from houses one can go into.
/// Under water only somebody close by still sees them. Indoors the helicopter does not; for all others the walls and the open door
/// decide. If somebody sees them go there, the police know the place.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Concealed {
    /// The head is below the surface.
    pub under_water: bool,
    pub indoors: bool,
    /// The house they are in, where officers can follow through its door.
    pub house: Option<House>,
}

/// Where soldiers fight, as circles (middle, radius); empty without them. **Core writes it** from the army. The police wait outside,
/// put no roadblock there, and their gunner does not shoot into it.
#[derive(Resource, Clone, Debug, Default)]
pub struct ArmyFront(pub Vec<(Vec2, f32)>);

/// Clouds of smoke (middle, radius) nobody sees through. **Core writes it** from the army's grenades.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Smokes(pub Vec<(Vec3, f32)>);

/// The same of the tactical team's own smoke, which is not among [`Smokes`]. Core shows it to whoever else must not see through it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct TeamSmoke(pub Vec<(Vec3, f32)>);

/// A round from the police helicopter hit the car, boat or aircraft somebody sits in. **Vehicles, boats and aircraft answer**; core
/// passes it on as their own message for a shot. `amount` is on the scale of a person's health.
#[derive(Message, Clone, Copy, Debug)]
pub struct HitCar {
    pub car: Entity,
    pub by: Entity,
    pub amount: f32,
    pub at: Vec3,
    pub way: Vec3,
}

/// Where a police boat goes. Written here in `Phase::Think`; **core** copies it to the water's own component of the same fields.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Course {
    pub to: Vec2,
    /// Share of full throttle.
    pub pace: f32,
    /// Stops this many metres before.
    pub stop: f32,
}

/// On officers in a boat who have not warned the player yet, or do not see them. **Core**, which lets officers in seats shoot from
/// three stars on, waits until it is gone.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Holds;

/// A spike strip on the road, next to its `Body`. **Core draws it** from [`shapes::strip`]. It is flat, so it is not a solid.
#[derive(Component, Clone, Debug)]
pub struct SpikeStrip {
    pub shape: Vec<shapes::Block>,
}

/// In front of the police station downtown, where somebody arrested comes out, and the heading there.
pub const STATION: (Vec3, f32) = (Vec3::new(227.72, 0.16, 137.64), std::f32::consts::PI);
/// The same in Larkhaven, whose station nobody can enter.
pub const STATION_ACROSS: (Vec3, f32) = (Vec3::new(2543.25, 0.16, 129.3), std::f32::consts::PI);
/// The station to which somebody at `from` is brought.
pub fn station(from: Vec3) -> (Vec3, f32) {
    let near = |s: &(Vec3, f32)| s.0.distance(from);
    if near(&STATION_ACROSS) < near(&STATION) { STATION_ACROSS } else { STATION }
}
/// The room of that station with its door, for whoever is brought in on foot, and how far in they go. **Core's** test
/// holds it against the room itself.
pub const STATION_ROOM: (House, Vec2) = (
    House {
        low: Vec2::new(227.82, 102.82),
        high: Vec2::new(241.59, 118.68),
        outside: Vec2::new(234.72, 119.88),
        inside: Vec2::new(234.72, 117.48),
    },
    Vec2::new(234.72, 113.2),
);

/// In the station, or right before its door.
pub fn at_station(at: Vec2) -> bool {
    let room = STATION_ROOM.0;
    room.holds(at) || room.outside.distance(at) < 2.0
}
/// Where somebody goes who has come to the station: to the middle of its door, and only from there straight in. The door is hardly
/// wider than they are, so nobody gets through it aslant.
pub fn into_station(at: Vec2) -> Vec2 {
    let (room, inside) = STATION_ROOM;
    let lined_up = (at.x - room.outside.x).abs() < 0.3 && at_station(at);
    if lined_up || room.holds(at) { inside } else { room.outside }
}

/// On a police car in plain paint, and on its crew: from two stars on one car of the hunt comes like that. **Core** dresses the crew
/// in ordinary clothes, and puts a blue lamp on the car's roof once it is `shown`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlainClothes {
    /// It has given itself away: siren, lamp and mark on the map. Always false on people.
    pub shown: bool,
}

/// On the car of the tactical team and on its crew, from four stars on. **Core** gives them helmets and vests, without any insignia.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Tactical;

/// On officers who hold a torch: on foot in the dark. **Core draws** its light. Whoever is in it is seen as by day.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Torch;

/// On an officer who kneels beside somebody, and on a robber who has to go down on their knees. **Core** lets the figure crouch.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Kneels;

/// On an officer who is at their place behind the open door of a car, up or down.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct AtDoor;

/// A front door that stands wide open, seen from above in the car's own frame: x to its right, y ahead, from its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shield {
    pub hinge: Vec2,
    pub edge: Vec2,
}
/// On a police car: its front doors, left and right, for the crew to go down behind. **Core writes it**, and leaves out one that
/// was torn off.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Shields(pub [Option<Shield>; 2]);
/// An officer keeps this front door open, 0 left and 1 right, for a moment more. Sent in each frame. **Core answers.**
#[derive(Message, Clone, Copy, Debug)]
pub struct HoldDoor {
    pub car: Entity,
    pub side: usize,
}

/// The police dog, next to its `Body` (at its feet). **Core draws it.**
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Dog {
    /// Metres a second, for the legs.
    pub speed: f32,
    /// It has the player by the sleeve.
    pub holds: bool,
}

/// The player gave up of their own will and is treated better for it. Written here once the cuffs are on. **Combat** (its own resource
/// of this name, through core) leaves them their weapons and takes half the bail.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lenient(pub bool);

/// Stinging gas is in the air or about to be thrown. **Core writes it** from combat. The tactical team then goes without its smoke:
/// whoever sits in both sees nothing at all and has no way out.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GasOut(pub bool);

/// The player stands where no officer reaches them and stayed there in spite of all orders. Written here; **core** hands it to combat,
/// where an officer with a clear line then uses the stunner.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutOfReach(pub bool);

/// While this is set officers do all they always do, but nobody puts handcuffs on the player or pulls them
/// out of a car. Never in the game itself: **the play
/// scripts** set it to look at what comes before or after an arrest.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HandsOff(pub bool);

/// While this is set no officer, car, boat or helicopter sees the player, as if there were a wall between them. Dogs smell them all the
/// same. Never in the game itself: **the play scripts** set it where a hunt has to begin with a search, whoever comes past.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unseen(pub bool);

/// What the police know of the player's looks, for the box beside the stars. Empty while nobody is after them. Written here; **core**
/// hands it to the HUD.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Described {
    pub signs: Vec<Sign>,
    /// An officer who sees the player would take them for the one they look for.
    pub known: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub of: SignOf,
    pub colour: &'static str,
    /// It is still so.
    pub fits: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignOf {
    Top,
    Legs,
    /// The hat, or else the hair.
    Head,
    Mask,
    /// The model of a car, boat or craft.
    Car(String),
}

/// The tactical team's smoke is out or on its way. Written here; **core** hands it to combat, whose police keep their gas meanwhile.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmokeOut(pub bool);

/// Places with walls and ways in, where somebody may hide. **Core writes it** from the hideouts and whatever other rooms there are.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Rooms(pub Vec<Room>);
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// The middle, on the floor, and how far it reaches.
    pub at: Vec3,
    pub radius: f32,
    /// Just outside each way in.
    pub doors: Vec<Vec3>,
}

/// They look for the car alone, and nobody has seen who drives. Written by the police every frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarOnly(pub bool);

/// The lifts of the houses. **Core writes it**: where they stop, and which of their doors is open.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Lifts(pub Vec<Lift>);
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lift {
    /// The street first.
    pub stops: Vec<Stop>,
    /// Where it is, as the lamps over its doors tell.
    pub at: usize,
    pub open: Option<usize>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// The floor in the middle of the cabin, and where one waits before its door.
    pub cabin: Vec3,
    pub before: Vec3,
    /// Before the front door of the house, at the stop in the street, and the outline of the hall.
    pub street: Option<Vec3>,
    pub hall: (Vec2, Vec2),
}
impl Stop {
    pub fn holds(&self, at: Vec2) -> bool {
        at.cmpge(self.hall.0).all() && at.cmple(self.hall.1).all()
    }
}
/// On an officer who wants to ride from one stop of a lift to another. **Core** sends the lift, and lets it go once they are in it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rides {
    /// Index in [`Lifts`].
    pub lift: usize,
    pub from: usize,
    pub to: usize,
}
