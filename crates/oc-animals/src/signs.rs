//! Boards that warn of the animals, or say what lives here: a picture on a post, and words for whoever stands in front of it.

use crate::{
    creature::{ahead, flat, left, lift, yaw_of},
    places::{free, lake},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind as Solid, LAKE, Obb, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Alligator,
    Shark,
    Pelican,
    Dolphin,
}
impl Picture {
    pub fn words(self) -> &'static str {
        match self {
            Picture::Alligator => "ALLIGATORS LIVE HERE · STAY SIX METRES AWAY",
            Picture::Shark => "A SHARK COMES TO THE DEEP WATER · IF IT CIRCLES YOU, LEAVE",
            Picture::Pelican => "PELICANS REST ON THE PILES · THEY FISH OFF THE MOLE",
            Picture::Dolphin => "DOLPHINS PASS OFF THIS QUAY · THEY LIKE A FAST BOAT",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sign {
    pub at: Vec3,
    /// The board looks this way.
    pub yaw: f32,
    pub picture: Picture,
}

/// Bottom of the board, its width and height.
pub const BOARD: (f32, f32, f32) = (1.15, 0.9, 0.62);
const NEAR: f32 = 2.4;

impl Sign {
    pub fn solids(&self) -> [Obb; 2] {
        let (foot, wide, high) = BOARD;
        let box_of = |low: f32, high: f32, wide: f32| {
            Obb::new(self.at + Vec3::Y * (low + high) / 2.0, Vec3::new(wide, high - low, 0.1), self.yaw, 0.0, Solid::Solid)
        };
        [box_of(0.0, foot, 0.1), box_of(foot, foot + high, wide)]
    }
    /// Whether somebody there can read it.
    pub fn is_read_from(&self, at: Vec3) -> bool {
        let d = flat(at) - flat(self.at);
        d.length() < NEAR && (at.y - self.at.y).abs() < 1.0 && d.dot(ahead(self.yaw)) > 0.0
    }
}

/// Finds a free place for each board near where it is wanted. A place with none has no board.
pub fn plan(solids: &World) -> Vec<Sign> {
    let bank = |angle: f32| {
        let p = lake(angle, 1.0);
        (p + (p - LAKE.0).normalize_or_zero() * 2.0, yaw_of(p - LAKE.0))
    };
    let (east, west) = (bank(1.35), bank(-1.35));
    let half = std::f32::consts::FRAC_PI_2;
    let wishes = [
        (east.0, east.1, Picture::Alligator),
        (west.0, west.1, Picture::Alligator),
        // Beside the jetty, for who comes from the city.
        (Vec2::new(LAKE.0.x + 3.0, 566.0), std::f32::consts::PI, Picture::Alligator),
        // Their fronts look to the land.
        (Vec2::new(608.0, -400.0), -half, Picture::Shark),
        (Vec2::new(608.0, -230.0), -half, Picture::Shark),
        (Vec2::new(608.0, -144.0), -half, Picture::Pelican),
        (Vec2::new(608.0, 61.0), -half, Picture::Dolphin),
    ];
    wishes.into_iter().filter_map(|(p, yaw, picture)| Some(Sign { at: near(solids, p, yaw)?, yaw, picture })).collect()
}

/// The free ground nearest to a wish, with room for a reader in front.
fn near(solids: &World, wish: Vec2, yaw: f32) -> Option<Vec3> {
    let (way, side) = (ahead(yaw), left(ahead(yaw)));
    let good = |p: Vec2| {
        let y = solids.ground(p, 0.5, 0.0);
        let front = p + way * 1.2;
        let open = free(solids, p, y, 0.6) && free(solids, front, y, 0.4);
        (y >= -0.01 && open && solids.walks(p, 0.3) && solids.walks(front, 0.4)).then_some(lift(p, y))
    };
    let steps =
        (0..7).flat_map(|back| (0..9).map(move |i| (back as f32 * 0.8, (i / 2 + i % 2) as f32 * if i % 2 == 0 { 1.2 } else { -1.2 })));
    steps.map(|(back, aside)| wish + way * back + side * aside).find_map(good)
}
