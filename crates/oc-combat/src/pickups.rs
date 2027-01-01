//! What the dead drop, and what lies about: money, rounds, armour and weapons.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Loot {
    Cash(i64),
    /// This many rounds for each gun carried, 0 for a magazine.
    Rounds(u32),
    Armour,
    /// With so many rounds in it.
    Weapon(String, u32),
}

/// Dropped things are gone after this, once nobody looks at them.
pub const SECONDS: f64 = 35.0;
/// The same for weapons.
pub const WEAPON_SECONDS: f64 = 120.0;
/// More dropped things than this, and the oldest goes: money and rounds before any weapon.
pub const MOST: usize = 20;

/// A dropped thing: whether it is a weapon, until when it lies there, and whether the player sees it.
#[derive(Clone, Copy, Debug)]
pub struct Lies {
    pub weapon: bool,
    pub until: f64,
    pub seen: bool,
}

/// Which of them go now, when `new` more have just been dropped. A weapon never does while the player sees it.
pub fn gone(lying: &[Lies], new: usize, now: f64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..lying.len()).collect();
    order.sort_by(|a, b| (lying[*a].weapon.cmp(&lying[*b].weapon)).then(lying[*a].until.total_cmp(&lying[*b].until)));
    let mut extra = (lying.len() + new).saturating_sub(MOST);
    order.retain(|i| {
        let l = lying[*i];
        let goes = extra > 0 && !(l.weapon && l.seen) || l.until <= now && !l.seen;
        extra = extra.saturating_sub(usize::from(goes));
        goes
    });
    order
}

/// Whether the player might see a small thing on the ground go.
pub fn watched(eye: Vec3, forward: Vec3, at: Vec3) -> bool {
    let to = at - eye;
    let far = to.length();
    far < 6.0 || far < 45.0 && to.dot(forward) > far * 0.4
}

pub fn in_reach(feet: Vec3, at: Vec3) -> bool {
    (at.x - feet.x).hypot(at.z - feet.z) <= 1.0 && (at.y - feet.y).abs() <= 1.4
}

/// What somebody had on them. `chance` is from 0 to 1.
pub fn purse(usual: f32, chance: f32) -> i64 {
    ((usual * (0.6 + 0.8 * chance)).round() as i64).max(1)
}

/// Beside the body, not on top of what lies there already, and so far off that a body that falls that way does not cover it all.
pub fn beside(feet: Vec3, n: usize) -> Vec3 {
    let (sin, cos) = (n as f32 * 2.4).sin_cos();
    feet + Vec3::new(sin, 0.0, cos) * 0.9
}

/// Where a thing that leaves the body lies: beside the feet, out of any wall or car in the way, and on the floor under it: the road,
/// the pavement, the stairs or the floor of a room. Never in the ground and never in the air.
pub fn lying(solids: &oc_city::collide::World, feet: Vec3, n: usize) -> Vec3 {
    let at = beside(feet, n);
    // Only what stands in the way at the height of the thing, not a stair or a kerb that the body lies on.
    let (flat, _) = solids.slide(Vec2::new(at.x, at.z), 0.12, feet.y + 0.3, feet.y + 1.2);
    Vec3::new(flat.x, solids.ground(flat, feet.y + 1.0, 0.0), flat.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_falls_lies_on_the_floor_under_it_and_never_in_a_wall() {
        use oc_city::collide::{Kind, Obb, World};
        let flat = World::from_boxes(Vec::new());
        let feet = Vec3::new(5.0, 0.0, -3.0);
        for n in 0..6 {
            let at = lying(&flat, feet, n);
            assert!(at.y.abs() < 1e-3, "on the road: {at}");
            assert!((Vec2::new(at.x, at.z) - Vec2::new(feet.x, feet.z)).length() < 1.5, "beside the body: {at}");
        }
        // A body that lies on a step: the thing lies on the step too, not on the road below.
        let step = Obb::new(Vec3::new(5.0, 0.2, -2.45), Vec3::new(2.0, 0.4, 2.0), 0.0, 0.0, Kind::Solid);
        let stepped = World::from_boxes(vec![step]);
        let at = lying(&stepped, Vec3::new(5.0, 0.4, -3.0), 0);
        assert!((at.y - 0.4).abs() < 1e-3, "on the step: {at}");
        // A wall between the body and the thing: it is pushed out of the wall, and lies on the road.
        let wall = Obb::new(Vec3::new(5.0, 1.0, -2.45), Vec3::new(0.6, 2.0, 2.0), 0.0, 0.0, Kind::Solid);
        let walled = World::from_boxes(vec![wall]);
        let at = lying(&walled, feet, 0);
        assert!((at.x - 5.0).abs() > 0.3, "in the wall: {at}");
        assert!(at.y.abs() < 1e-3, "on the road beside the wall: {at}");
    }

    #[test]
    fn money_and_rounds_go_before_weapons_and_no_weapon_goes_before_the_players_eyes() {
        let lies = |weapon, until, seen| Lies { weapon, until, seen };
        // The weapons are the oldest, and there is one thing too many, then five.
        let mut all = vec![lies(true, 10.0, false); 17];
        all.extend([lies(false, 40.0, true), lies(false, 30.0, false), lies(false, 50.0, false)]);
        assert_eq!(gone(&all, 1, 0.0), [18]);
        assert_eq!(gone(&all, 5, 0.0), [18, 17, 19, 0, 1]);
        all.iter_mut().for_each(|l| l.seen = true);
        assert_eq!(gone(&all, 5, 0.0), [18, 17, 19], "no weapon that is seen");
        // Their time is up.
        assert!(gone(&all, 0, 100.0).is_empty());
        assert_eq!(gone(&[lies(true, 10.0, false), lies(true, 200.0, false), lies(false, 10.0, true)], 0, 100.0), [0]);
    }
}
