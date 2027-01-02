//! The money box: a small safe against a wall of every garage and home the player owns, where the dirty money of the laundry waits
//! (see `oc-laundry`'s stashes). Each box stands where no door, parking bay or thing of the home is in the way; `spot` finds it.
//! A box belongs to the home with the same id, so one home has one box, and a home the player does not own has none.

use crate::estate::{End, Estate, HOMES};
use crate::garage::{self, DEPTH, WALL};
use crate::house::{self, House};
use glam::Vec2;
use std::f32::consts::PI;

/// Half the size of a box on the ground, in metres.
pub const HALF: f32 = 0.3;
/// What a box holds, in dollars: the same as the laundry's stash (`oc_laundry::stash::STASH_CAPACITY`, checked by a test there).
pub const CAPACITY: i64 = 3000;
/// Nothing of the home stands nearer to a box than this, across the ground (its own use of a thing needs about a metre).
const CLEAR: f32 = 1.1;
/// A box is not put this near the door of a home.
const DOOR_CLEAR: f32 = 1.8;
/// Along a wall, the candidates are this far apart.
const STEP: f32 = 0.25;

/// Where a box stands on the ground, and the way it faces: into the room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec2,
    pub yaw: f32,
}

/// The box of the home with this id: in its garage when it has one, else in the home itself. None when neither is there.
pub fn spot(id: &str) -> Option<Spot> {
    if let Some(g) = garage::find(id).filter(|g| g.with_home) {
        let across = g.width() / 2.0 - WALL - HALF - 0.08;
        return Some(Spot { at: g.point(across, DEPTH - 0.8), yaw: g.yaw + PI });
    }
    let h = house::find(id)?;
    let (across, deep) = house_spot(h)?;
    let to = Vec2::new(-across, h.deep / 2.0 - deep).normalize_or_zero();
    // Forward is (sin yaw, cos yaw) in the world, as in `House::spot`.
    let look = Vec2::new(to.x, -to.y) * h.out;
    Some(Spot { at: h.at(across, deep), yaw: look.x.atan2(look.y) })
}

/// The box's place in a home, across and in from the front wall: the free wall spot farthest from the home's things and its door.
/// Upstairs the windows are in the back wall, so only the side walls are used there.
fn house_spot(h: &House) -> Option<(f32, f32)> {
    let (half, d) = (h.half() - WALL - HALF, h.deep);
    let mut walls: Vec<(f32, f32)> = Vec::new();
    let mut k = HALF;
    while k <= d - HALF + 1e-4 {
        walls.push((-half, k));
        walls.push((half, k));
        k += STEP;
    }
    if !h.upstairs() {
        let mut a = -half;
        while a <= half + 1e-4 {
            walls.push((a, d - HALF - WALL));
            a += STEP;
        }
    }
    let things: Vec<Vec2> = h.things().iter().map(|t| t.at).collect();
    let mut best: Option<(f32, (f32, f32))> = None;
    for (a, b) in walls {
        let p = Vec2::new(a, b);
        let near = things.iter().map(|t| t.distance(p)).fold(f32::MAX, f32::min);
        if near < CLEAR || p.length() < DOOR_CLEAR {
            continue;
        }
        if best.is_none_or(|(score, _)| near > score) {
            best = Some((near, (a, b)));
        }
    }
    best.map(|(_, p)| p)
}

/// The boxes the player has, by home id: the homes he owns that have a box, in the order of the homes.
pub fn owned(estate: &Estate, end: End) -> Vec<&'static str> {
    HOMES.iter().filter(|h| estate.has(h, end)).filter(|h| spot(h.id).is_some()).map(|h| h.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::estate::HOMES;

    /// Every home with a garage or a house has a box, and its box stands inside that building, clear of its door and of the
    /// parking bays and things.
    #[test]
    fn every_owned_home_kind_has_a_free_spot_for_its_box() {
        let mut checked = 0;
        for h in HOMES.iter() {
            let Some(s) = spot(h.id) else { continue };
            checked += 1;
            if let Some(g) = garage::find(h.id).filter(|g| g.with_home) {
                let l = g.local(s.at);
                assert!(l.y > 5.5 && l.y < DEPTH, "{}: the box is at the back of the garage", h.id);
                assert!(l.x.abs() + HALF < g.width() / 2.0, "{}: the box is inside the walls", h.id);
                for b in 0..g.bays {
                    let bay = g.bay_across(b);
                    assert!((l.x - bay).abs() > 0.9 + HALF, "{}: the box is not in a parking bay", h.id);
                }
            } else {
                let house = house::find(h.id).expect("a house");
                let p = house.from(s.at);
                let (across, deep) = (p.x, p.y);
                assert!(house.holds(s.at), "{}: the box is in the home", h.id);
                assert!(house.things().iter().all(|t| t.at.distance(Vec2::new(across, deep)) >= CLEAR), "{}: clear of things", h.id);
                assert!(Vec2::new(across, deep).length() >= DOOR_CLEAR, "{}: clear of the door", h.id);
            }
        }
        assert!(checked >= 8, "the garages and homes with a box: {checked}");
    }

    #[test]
    fn a_home_the_player_does_not_own_has_no_box_and_an_owned_one_does() {
        let mut estate = Estate::default();
        assert!(owned(&estate, End::Open).is_empty());
        estate.homes.insert("alder".into());
        assert_eq!(owned(&estate, End::Open), vec!["alder"]);
    }
}
