//! Finds a place for a scene near the player. Whether anybody can see it, and whether it is free, is asked by who calls.

use crate::{
    dice::Dice,
    left,
    tale::Needs,
    ways::{Ways, along, kerb, length, onto},
};
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The middle of the pavement, or of the car at the kerb.
    pub at: Vec2,
    /// Along the street; at the kerb the way the cars go.
    pub way: Vec2,
    /// From the houses to the carriageway, length 1.
    pub road: Vec2,
    /// The middle of the pavement beside it.
    pub walk: Vec2,
    /// Out on the water: where the boat is, and where it belongs.
    pub water: Option<(Vec2, Vec2)>,
}

/// Nothing begins this near to something else on the map.
pub const CLEAR: f32 = 14.0;
/// Where a boat can come loose: who misses it, where it drifts, and where it belongs. Whoever misses it stands clear of the stalls
/// and of everybody else on the quay who has a mark on the map, or it could never begin.
const SHORES: [(Vec2, Vec2, Vec2); 3] = [
    (Vec2::new(606.0, 104.0), Vec2::new(678.0, 100.0), Vec2::new(633.0, 80.0)),
    (Vec2::new(606.0, 228.0), Vec2::new(684.0, 258.0), Vec2::new(633.0, 236.0)),
    (Vec2::new(604.0, -236.0), Vec2::new(700.0, -228.0), Vec2::new(656.0, -216.0)),
];
/// The ferry's stages that one reaches by road, Market Pier and Harbor Pier. The joined game checks them.
pub const QUAYS: [Vec2; 2] = [Vec2::new(653.2, 55.0), Vec2::new(653.2, 415.0)];
/// Where one stands to use each cash machine, and which way along z its wall looks. They are the places of the crate that hangs
/// them there; the joined game checks that.
const MACHINES: [(Vec2, f32); 16] = [
    (Vec2::new(52.97, 91.9), -1.0),
    (Vec2::new(104.97, 91.9), -1.0),
    (Vec2::new(87.02, 139.62), -1.0),
    (Vec2::new(198.58, 357.42), 1.0),
    (Vec2::new(487.13, 27.86), -1.0),
    (Vec2::new(-366.57, -541.7), -1.0),
    (Vec2::new(-536.31, -244.54), -1.0),
    (Vec2::new(-235.0, -58.86), 1.0),
    (Vec2::new(-92.39, -115.76), -1.0),
    (Vec2::new(-251.48, -406.86), -1.0),
    (Vec2::new(-540.32, -42.38), 1.0),
    (Vec2::new(-368.97, -261.02), -1.0),
    (Vec2::new(2395.3, 15.53), -1.0),
    (Vec2::new(2233.94, -107.96), -1.0),
    (Vec2::new(2088.86, -124.44), -1.0),
    (Vec2::new(2143.39, -42.38), 1.0),
];
pub fn machines() -> impl Iterator<Item = (Vec2, f32)> {
    MACHINES.into_iter()
}
/// Where those who miss a boat stand.
pub fn owners() -> impl Iterator<Item = Vec2> {
    SHORES.iter().map(|s| s.0)
}

/// How far from the player it may be, by foot and by car.
pub const ON_FOOT: (f32, f32) = (36.0, 95.0);
pub const BY_CAR: (f32, f32) = (70.0, 190.0);
/// Those who stand at the water are seen from farther off.
const SHORE: (f32, f32) = (30.0, 190.0);

/// Picks one of many without a list: what lies ahead counts three times.
struct Draw<'a> {
    hero: Vec2,
    ahead: Option<Vec2>,
    ring: (f32, f32),
    dice: &'a mut Dice,
    sum: f32,
}
impl Draw<'_> {
    fn takes(&mut self, at: Vec2) -> bool {
        let off = at.distance(self.hero);
        if !(self.ring.0..self.ring.1).contains(&off) {
            return false;
        }
        let share = if self.ahead.is_some_and(|w| (at - self.hero).dot(w) > off * 0.5) { 3.0 } else { 1.0 };
        self.sum += share;
        self.dice.unit() * self.sum < share
    }
}

/// `ahead` is where the player is going. `wide` is the least width of the pavement.
pub fn find(ways: &Ways, needs: Needs, wide: f32, hero: Vec2, ahead: Option<Vec2>, ring: (f32, f32), dice: &mut Dice) -> Option<Spot> {
    let ring = if needs == Needs::Shore { SHORE } else { ring };
    let mut draw = Draw { hero, ahead, ring, dice, sum: 0.0 };
    let mut found = None;
    match needs {
        Needs::Pavement => {
            for side in ways.sides.iter().filter(|s| !s.crossing && s.width >= wide) {
                let (a, b) = ways.ends(side);
                let long = a.distance(b);
                if long < 18.0 {
                    continue;
                }
                let at = a.lerp(b, draw.dice.between(7.0, long - 7.0) / long);
                if draw.takes(at) {
                    found = Some((at, (b - a) / long));
                }
            }
            let (at, way) = found?;
            let lane = ways.lane(at, None)?;
            let road = left(way) * if (lane.at - at).dot(left(way)) < 0.0 { -1.0 } else { 1.0 };
            Some(Spot { at, way, road, walk: at, water: None })
        }
        Needs::Kerb | Needs::Lights => {
            for path in ways.kerbs.iter().map(|&k| &ways.lanes[k].path) {
                let long = length(path);
                let s = if needs == Needs::Kerb { draw.dice.between(13.0, long - 26.0) } else { long - draw.dice.between(11.0, 18.0) };
                let end = path[path.len() - 1];
                if needs == Needs::Lights && !ways.lights.iter().any(|l| l.distance(end) < 24.0) {
                    continue;
                }
                let at = along(path, s);
                if draw.takes(at) {
                    found = Some((at, onto(path, at).2));
                }
            }
            let (on, way) = found?;
            let at = kerb(on, way);
            let walk = ways.pavement(at)?.1;
            // A lane without a pavement next to it is a bridge or a ramp.
            (walk.distance(at) < 6.0).then_some(Spot { at, way, road: left(way), walk, water: None })
        }
        Needs::ShopDoor => {
            for shop in &ways.shops {
                if draw.takes(shop.door) {
                    found = Some((shop.door, shop.out));
                }
            }
            let (door, road) = found?;
            let at = door + road * 2.2;
            Some(Spot { at, way: left(road), road, walk: at, water: None })
        }
        Needs::Shore => {
            let mut best = None;
            for s in SHORES.iter().filter(|s| draw.takes(s.0)) {
                best = Some(*s);
            }
            let (at, boat, home) = best?;
            Some(Spot { at, way: Vec2::Y, road: Vec2::X, walk: at, water: Some((boat, home)) })
        }
        Needs::Machine => {
            for (at, out) in MACHINES {
                if draw.takes(at) {
                    found = Some((at, Vec2::Y * out));
                }
            }
            let (at, road) = found?;
            // Trouble comes from either side.
            let way = left(road) * if draw.dice.chance(0.5) { 1.0 } else { -1.0 };
            Some(Spot { at, way, road, walk: at, water: None })
        }
    }
}
