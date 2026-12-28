//! The insides of the buildings the player can go into. The city export gives them bare walls, a roof high above or none at all,
//! and a few boxes. This crate knows where each room is ([`rooms`]), closes it with a ceiling of its own, lines the walls, lays a
//! floor, hangs lamps ([`shell`]) and says how the light falls ([`Room::light`]). No engine code here: the join `src/join/rooms.rs`
//! draws the pieces when the player is near and makes the solid ones solid.
//!
//! Counters, tills, doors and the places of people stay where the export, the economy and the missions have them. The tests walk
//! through every room of the real city: a way from the door to each of those places must stay free.

pub mod doors;
pub mod fittings;
pub mod kit;
pub mod lifts;
pub mod rooms;
pub mod shell;
#[cfg(test)]
mod tests;

pub use kit::Perch;
pub use rooms::{Kind, Room, rooms};

use glam::Vec3;
use oc_city::collide::{Kind as Stops, Obb};

/// How a surface looks. The join picks the texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Plain,
    Plaster,
    Concrete,
    /// Bricks of concrete.
    Block,
    /// Broad boards.
    Boards,
    /// Dark and light squares of half a metre.
    Checker,
    /// Small wall tiles.
    Tiles,
    /// The plates of a hung ceiling.
    Plates,
    Leaf,
    Glass,
    /// Every other dot is there.
    Pane,
    /// Shelves full of tins and boxes, of bottles, of machines. White shows them as they are.
    Goods,
    Bottles,
    Gear,
    /// Shines in the colour of the room's light.
    Lamp,
    /// Shines in its own colour.
    Glow,
}

/// Sides of a box, as the city's mesh builder has them.
pub const ALL: u8 = 0x3f;

/// An upright box in the world, along its axes.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub centre: Vec3,
    pub size: Vec3,
    /// 0xRRGGBB.
    pub colour: u32,
    pub skin: Skin,
    /// Which sides are drawn: the bits +x -x +y -y +z -z.
    pub faces: u8,
    pub solid: bool,
}
impl Piece {
    pub fn obb(&self) -> Obb {
        Obb::new(self.centre, self.size, 0.0, 0.0, Stops::Solid)
    }
    pub fn triangles(&self) -> u32 {
        self.faces.count_ones() * 2
    }
}

/// Everything in one room.
pub fn pieces(room: &Room) -> Vec<Piece> {
    let mut all = shell::shell(room);
    all.extend(fittings::fittings(room));
    all.extend(lifts::cabin(room));
    all.extend(lifts::walls(room));
    all
}

/// Where one can sit in all rooms.
pub fn seats(rooms: &[Room]) -> Vec<Perch> {
    rooms.iter().flat_map(|r| fittings::furnish(r).1).collect()
}

/// What stands in the way in all rooms.
pub fn solids(rooms: &[Room]) -> Vec<Obb> {
    rooms.iter().flat_map(pieces).filter(|p| p.solid).map(|p| p.obb()).collect()
}
