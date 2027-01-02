//! What this crate offers and needs beyond `oc-contract`, and who answers it. The games run without the answers, only poorer.

use crate::build::Block;
use bevy::prelude::*;
use std::sync::Arc;

/// Walls, counters, felt and signs. **Core answers** exactly as it does for the economy's message of the same name: draw the boxes,
/// make the solid ones solid. Sent once for each place when the city is loaded.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}

/// The lamps of our places that are lit now: where the bulb hangs and how far it lights the ground, as the hideouts' `Lamps`. Empty
/// by day. **Core** lights the street with them.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Lamps(pub Vec<(Vec3, f32)>);

/// A small thing that moves or shines. This crate spawns it, and moves it by its `Transform` and `Visibility`. **Core draws it.**
/// The shapes are for a scale of 1 and round their own origin.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    /// A basketball of the real size.
    Basketball,
    GolfBall,
    /// The other player's, in another colour.
    TheirBall,
    /// A board with rings, 0.62 m wide; it looks along +z and turns up about its lower edge, which is the origin.
    Target,
    /// Where a pellet hit.
    Hole,
    /// The lamp over a board, 0.2 m wide round its middle: dark, lit, right or wrong.
    Lamp(crate::lights::Lamp),
    /// The four sails of the mill, turning about z; one is 1.95 m long and hangs down.
    Sails,
    /// The shining screen of a cabinet by its number, 0.62 by 0.42 m; it looks along +z.
    Screen(u8),
    /// A red and white float. The further out it lies, the larger it is made.
    Float,
    /// Boxes one metre long along +z from the origin, stretched by the scale: a fishing rod, a piece of its line, which is a metre thick
    /// as well, a golf club, and the line that shows where a putt goes.
    Rod,
    Line,
    Club,
    Guide,
    /// Held at the origin, its strings below; and a ball a little larger than life.
    Racket,
    TennisBall,
    /// A ring on the ground, 0.45 m from the middle: stand here, or there it goes.
    Spot,
    /// The balls of pool by their number, the cue ball is 0, round their middle; and a cue one metre long along +z, its tip ahead.
    PoolBall(u8),
    Cue,
    /// A dartboard round its middle, which looks along +z; and a dart along +z, its tip at the origin.
    DartBoard,
    Dart,
    /// A disc for four in a row, 0.07 m wide, flat against z: the player's is 0. And a card by its number of 52, lying round the
    /// origin with its face up, read from +z.
    Disc(u8),
    Card(u8),
    /// A yellow frame lying flat round a card on a table: what the pointer has chosen. 0.15 by 0.2 m.
    Mark,
    /// A mug standing on its origin, its handle to +x: the player's is 0.
    Mug(u8),
    /// What marks a pot in the water, a metre of stick and flag over the waterline; and a pot, 0.7 m wide, standing on its origin.
    Buoy,
    Pot,
    /// A fish by its number in [`crate::fish::SPECIES`], one metre long along +z, its nose ahead and its back up.
    Fish(u8),
}

/// Somebody is with the player who carries a second box of fish. **Core** writes it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Helps(pub bool);

/// "Fishing" on the phone: how many kinds they have caught, of how many. None before they began. **Core** makes the row.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct OnPhone(pub Option<(usize, usize)>);
/// That row was chosen, and the phone is shut. **Core** sends it.
#[derive(Message, Clone, Copy, Debug)]
pub struct OpenApp;
/// Our page is shut again. **Core** brings the phone back.
#[derive(Message, Clone, Copy, Debug)]
pub struct AppShut;
/// Set the player's own mark on the map here. **Core** passes it on.
#[derive(Message, Clone, Copy, Debug)]
pub struct MarkMap(pub Vec2);

/// The shops that take a parcel now and for some time yet, see [`crate::courier::OPEN`]. **Core** writes them.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Doors(pub Vec<crate::courier::Door>);
/// The courier's parcel. **Core** puts it into the player's arms as a box of the hideouts, or takes it out of them.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parcel {
    New,
    Handed,
}
/// What is in the player's arms: nothing, or something, and whether that is our parcel. **Core** writes it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arms(pub Option<bool>);
/// A parcel is on its way: text, 0 to 1, and whether there is time enough. **The HUD** shows it as one of its bars.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Errand(pub Option<(String, f32, bool)>);

/// The player's arms are full already: a box of goods, somebody they drag. **Core** writes it; no game begins meanwhile.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Laden(pub bool);

/// How high the hips of a player in a boat are over their `Body::at`: a rower's bench and a helmsman's seat differ by a metre. **Core**
/// writes it.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Hips(pub f32);
impl Default for Hips {
    fn default() -> Hips {
        Hips(0.45)
    }
}

/// The tennis courts about. **Core** copies them from the places of the city.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Courts(pub Vec<Court>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Court {
    pub id: usize,
    /// The middle, on the ground, and which way the side of the second player is.
    pub at: Vec3,
    pub yaw: f32,
    /// Who plays there now: the first stands against `yaw`, the second along it.
    pub players: Option<[Entity; 2]>,
}
/// The player's own match, while there is one. **Core** passes it on to the places, who move the other player by it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Match(pub Option<Turn>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub id: usize,
    /// The side that is the player's: 0 or 1.
    pub side: u8,
    /// Where the rival runs, and how fast.
    pub goal: Vec2,
    pub pace: f32,
    /// Their arm, from -1 far back over 0 at the ball to 1.
    pub arm: Option<f32>,
    /// The rival is the player's own friend: both who played there make room. And the way the rival looks, to the net.
    pub guest: bool,
    pub looks: f32,
}

/// A friend beside the player who would play against them. **Core** writes it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Friend(pub Option<Mate>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mate {
    pub who: Entity,
    pub name: &'static str,
    /// From 0 to 1: with cue and dart, at tennis and basketball, with the golf club, and at a table.
    pub skill: [f32; 4],
}
/// Where that friend goes in the game that runs, which way they look there, and how fast they run at most. **Core** moves them.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct FriendGoes(pub Option<(Vec2, f32, f32)>);
/// A game against the friend is over. **Core** has them say something.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Friendly {
    pub won: bool,
}

/// Who plays beside the player, and how they hold their cue, while there is such a game. **Core** puts their hands there as it does
/// the player's own.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Partner(pub Option<(Entity, Grip)>);

/// What the player sees and holds while a game has the keys (`Focus::Play`). Written by this crate each frame.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Playing {
    /// A game runs. **Core** keeps the player's hands free then (combat's `HandsFull`), unless they sit in a boat.
    pub on: bool,
    /// The camera, in place of core's own behind the player.
    pub camera: Option<Camera>,
    /// Turn the view by this much this frame, in radians: to the left, and up. **Core** passes it on as a `TurnView`.
    pub turn: Vec2,
    /// The mouse and the right stick do not turn the view this frame: a game that points with them (a pointer on a table) keeps
    /// the camera steady. **Core** leaves the player's look alone then.
    pub still: bool,
    /// A box of help at the edge of the picture. **The HUD** shows it in place of its tips; `{fire}` and so on are the player's keys.
    pub title: String,
    pub text: String,
    pub hint: String,
    /// A cross in the middle of the picture.
    pub cross: bool,
    /// Text, 0 to 1, and whether it is good. **The HUD** shows it as one of its bars.
    pub bar: Option<(&'static str, f32, bool)>,
    /// The weapon id in the player's hands, only to be seen; empty for bare hands. **Figures** draw it.
    pub tool: &'static str,
    /// Where both hands are on the rod, the ball, the club or the cabinet. **Figures** put them there.
    pub hands: Option<Grip>,
    /// The cabinet's screen. **The HUD** fills the picture with it.
    pub picture: Option<Picture>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    /// The left and the right palm, from the player's feet: to the left, up and ahead, in metres.
    pub at: [Vec3; 2],
    /// The way they face for it. On foot the body has that already; in a boat the rider turns on their seat.
    pub yaw: f32,
    /// Closed round it, or flat against its sides.
    pub fists: bool,
    /// Bent over it.
    pub bent: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub anchor: Vec3,
    /// Metres behind the anchor.
    pub back: f32,
    /// Degrees.
    pub fov: f32,
}
/// Four bytes a dot, row by row from the top. `count` is another one for every new picture.
#[derive(Clone, Debug)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub count: u32,
    pub dots: Arc<Vec<u8>>,
}
impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.count == other.count
    }
}

/// How dark the picture is, 0 to 1: a cut between two holes. **Core** copies it to the HUD.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade(pub f32);
