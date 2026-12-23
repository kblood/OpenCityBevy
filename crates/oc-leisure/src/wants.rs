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
    /// A board with rings, 0.62 m wide; it looks along +z and turns up about its lower edge, which is the origin.
    Target,
    /// Where a pellet hit.
    Hole,
    /// The four sails of the mill, turning about z; one is 1.95 m long and hangs down.
    Sails,
    /// A cabinet's shining screen, 0.62 by 0.42 m; it looks along +z.
    Screen,
    /// A red and white float. The further out it lies, the larger it is made.
    Float,
    /// Boxes one metre long along +z from the origin, stretched by the scale: a fishing rod, a piece of its line, which is a metre thick
    /// as well, a golf club, and the line that shows where a putt goes.
    Rod,
    Line,
    Club,
    Guide,
}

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

/// What the player sees and holds while a game has the keys (`Focus::Play`). Written by this crate each frame.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Playing {
    /// A game runs. **Core** keeps the player's hands free then (combat's `HandsFull`), unless they sit in a boat.
    pub on: bool,
    /// The camera, in place of core's own behind the player.
    pub camera: Option<Camera>,
    /// Turn the view by this much this frame, in radians: to the left, and up. **Core** passes it on as a `TurnView`.
    pub turn: Vec2,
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
