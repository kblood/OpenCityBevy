//! The money box: a small safe against a wall of every garage and home the player owns, where the dirty money of the laundry waits
//! (see `oc-laundry`'s stashes). Each box stands where no door, parking bay or thing of the home is in the way; `spot` finds it.
//! A box belongs to the home with the same id, so one home has one box, and a home the player does not own has none.

use crate::buildings::Block;
use crate::estate::{End, Estate, HOMES};
use crate::garage::{self, WALL};
use crate::house::{self, House};
use crate::shops;
use glam::{Vec2, Vec3};

/// Half the size of a box on the ground, in metres.
pub const HALF: f32 = 0.3;
/// What a box holds, in dollars: the same as the laundry's stash (`oc_laundry::stash::STASH_CAPACITY`, checked by a test there).
pub const CAPACITY: i64 = 3000;
/// Nothing of the home stands nearer to a box than this, across the ground (its own use of a thing needs about a metre).
const CLEAR: f32 = 1.1;
/// How far in front of the box the player stands to use it (the prompt then shows at a metre or so).
const IN_FRONT: f32 = 1.0;
/// The height of the stand the box sits on: hip height.
const STAND: f32 = 0.8;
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
        // On the side wall just inside the roller door, where the light from the door reaches it, and turned into the room.
        let across = g.width() / 2.0 - WALL - HALF - 0.08;
        let at = g.point(across, 1.6);
        let into = g.point(0.0, 2.5) - at;
        return Some(Spot { at, yaw: into.x.atan2(into.y) });
    }
    let h = house::find(id)?;
    let (across, deep) = house_spot(h)?;
    let to = Vec2::new(-across, h.deep / 2.0 - deep).normalize_or_zero();
    // Forward is (sin yaw, cos yaw) in the world, as in `House::spot`.
    let look = Vec2::new(to.x, -to.y) * h.out;
    Some(Spot { at: h.at(across, deep), yaw: look.x.atan2(look.y) })
}

/// The box as it stands on the floor: a steel case about 46 cm long, with a lid, a lock plate and a handle. Each part is solid, so the
/// box is its own collider; `ground` is the height of the floor there.
pub fn blocks(id: &str, ground: f32) -> Vec<Block> {
    let Some(s) = spot(id) else { return Vec::new() };
    let turn = glam::Quat::from_rotation_y(s.yaw);
    let part = |off: Vec3, size: Vec3, colour: u32| Block {
        centre: Vec3::new(s.at.x, ground, s.at.y) + turn * off,
        size,
        yaw: s.yaw,
        colour,
        solid: true,
    };
    let lamp = Block { solid: false, ..part(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.14, 0.07, 0.14), 0xfff0b0) };
    vec![
        part(Vec3::new(0.0, STAND / 2.0, 0.0), Vec3::new(0.56, STAND, 0.40), 0x3b4046),
        part(Vec3::new(0.0, STAND + 0.18, 0.0), Vec3::new(0.52, 0.36, 0.36), 0x2f5d45),
        part(Vec3::new(0.0, STAND + 0.37, 0.0), Vec3::new(0.53, 0.03, 0.37), 0x3d7355),
        part(Vec3::new(0.0, STAND + 0.2, 0.185), Vec3::new(0.12, 0.08, 0.01), 0xd9b44a),
        part(Vec3::new(0.0, STAND + 0.34, 0.185), Vec3::new(0.24, 0.025, 0.025), 0x2a2f36),
        lamp,
    ]
}

/// The box's place in a home, across and in from the front wall: the free wall spot farthest from the home's things and its door.
/// Upstairs the windows are in the back wall, so only the side walls are used there.
/// A wall spot whose front, where the player stands to use the box, is out of reach of every fitting of the home (so only the box
/// prompts there); none such, the spot with the most room around it.
fn house_spot(h: &House) -> Option<(f32, f32)> {
    house_spot_with(h, true).or_else(|| house_spot_with(h, false))
}

fn house_spot_with(h: &House, front_clear: bool) -> Option<(f32, f32)> {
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
        if front_clear {
            let inward = Vec2::new(-a, h.deep / 2.0 - b).normalize_or_zero();
            let front = p + inward * IN_FRONT;
            if things.iter().any(|t| t.distance(front) < shops::REACH + 0.2) {
                continue;
            }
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
    /// The steel case is solid, about 46 cm long, and stands on the floor of its spot: every part is within its size of the spot.
    #[test]
    fn the_money_box_is_a_solid_case_on_the_floor_at_its_spot() {
        for h in HOMES {
            let Some(s) = spot(h.id) else { continue };
            let list = blocks(h.id, 2.0);
            assert_eq!(list.len(), 6, "{}", h.id);
            assert!(list[..5].iter().all(|b| b.solid) && !list[5].solid, "{}", h.id);
            let body = list[1];
            assert!((body.size.x - 0.52).abs() < 1e-4 && body.centre.y > 2.9 && body.centre.y < 3.1, "{}", h.id);
            assert!(list.iter().all(|b| Vec2::new(b.centre.x, b.centre.z).distance(s.at) < 0.3), "{}", h.id);
        }
    }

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
                assert!(l.y > 0.8 && l.y < 2.5, "{}: the box is on the side wall just inside the door", h.id);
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
