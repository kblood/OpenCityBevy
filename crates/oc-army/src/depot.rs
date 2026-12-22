//! The depot of the Coastal Reserve: a fence, a gate, three parked vehicles and a handful of guards.

use crate::facts::Kind;
use glam::{Vec2, Vec3};
use serde::Deserialize;

/// The guards and the parked vehicles are there while the player is within the first distance, and go beyond the second.
pub const NEAR: (f32, f32) = (330.0, 390.0);
/// Guards who fell and vehicles that were taken are missed for this long, and until the player has been away.
pub const RESTOCK: f64 = 600.0;
/// The guards call to somebody this near the fence.
const CALL: f32 = 8.0;
const CALL_AGAIN: f64 = 14.0;
/// A stolen vehicle is away at this distance from the fence.
const AWAY: f32 = 70.0;
/// The alarm rings this long after the player was last near.
const CALM: f64 = 60.0;

/// A box to draw, and to bump into when it is solid.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Piece {
    pub at: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB.
    pub colour: u32,
    pub solid: bool,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Bay {
    pub model: String,
    pub at: Vec2,
    pub yaw: f32,
}
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Start {
    pub at: Vec2,
    pub yaw: f32,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Depot {
    /// Lowest x and z, highest x and z.
    pub area: [f32; 4],
    pub gate: Vec2,
    /// Where its drive meets the road.
    pub road: Vec2,
    pub blocks: Vec<Piece>,
    /// The barrier at the gate.
    pub boom: Vec<Piece>,
    pub bays: Vec<Bay>,
    /// Where a column forms up.
    pub start: Start,
    pub pad: Vec2,
    /// The rounds of the guards; one point is a post.
    pub guards: Vec<Vec<Vec2>>,
}
impl Depot {
    pub fn built_in() -> Depot {
        serde_json::from_str(include_str!("../../../assets/army/depot.json")).expect("the depot file belongs to this crate")
    }
    /// Metres from `p` to the fence, negative inside.
    pub fn off(&self, p: Vec2) -> f32 {
        let [x0, z0, x1, z1] = self.area;
        let out = (Vec2::new(x0, z0) - p).max(p - Vec2::new(x1, z1));
        if out.max_element() < 0.0 { out.max_element() } else { out.max(Vec2::ZERO).length() }
    }
    pub fn inside(&self, p: Vec2) -> bool {
        self.off(p) < 0.0
    }
    pub fn middle(&self) -> Vec2 {
        Vec2::new(self.area[0] + self.area[2], self.area[1] + self.area[3]) / 2.0
    }
    /// The way out from a place on the drive, up to the road.
    pub fn way_out(&self, from: Vec2) -> [Vec2; 4] {
        [from, Vec2::new(self.gate.x - 4.0, self.gate.y), Vec2::new(self.road.x + 6.0, self.road.y), self.road + Vec2::new(1.7, -11.0)]
    }
}

/// What the guards and the alarm notice this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Notice {
    pub now: f64,
    /// The player's place.
    pub at: Vec2,
    /// A guard sees them.
    pub seen: bool,
    /// Somebody shot in there, or a guard was hurt.
    pub noise: bool,
    /// The parked vehicle the player sits at the wheel of.
    pub took: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// "Military area, turn round."
    Call,
    Entered,
    /// The siren: at least this many stars.
    Alarm(u8),
    Stolen(u64),
    /// The stolen vehicle got away from the depot.
    Away(u64),
}

#[derive(Clone, Debug, Default)]
pub struct Watch {
    pub alarm: bool,
    /// For missions that sneak in: no alarm until a guard sees somebody or a shot falls. Otherwise the gate raises it.
    pub quiet: bool,
    guests: bool,
    inside: bool,
    calls_at: f64,
    calm_since: f64,
    took: Option<u64>,
    seen_for: f64,
    last: f64,
}
impl Watch {
    pub fn rules(&mut self, quiet: bool, guests: bool) {
        // An alarm from before is forgotten when a visit begins.
        self.alarm &= !guests || self.guests;
        (self.quiet, self.guests) = (quiet, guests);
    }
    /// The player is taken for somebody who belongs there.
    pub fn welcome(&self) -> bool {
        self.guests && !self.alarm
    }
    pub fn step(&mut self, depot: &Depot, n: &Notice) -> Vec<News> {
        let mut news = vec![];
        let off = depot.off(n.at);
        let dt = (n.now - self.last).clamp(0.0, 0.2);
        self.last = n.now;
        if off < 0.0 && !self.inside {
            news.push(News::Entered);
        }
        self.inside = off < 0.0;
        let (welcome, quiet) = (self.welcome(), self.quiet || self.guests);
        self.seen_for = if n.seen && self.inside && !welcome { self.seen_for + dt } else { 0.0 };
        // Half a second to get out of sight again.
        let caught = self.inside && (!quiet || self.seen_for > 0.5) || n.noise && off < 60.0;
        if caught && !self.alarm {
            self.alarm = true;
            news.push(News::Alarm(4));
        }
        if let Some(car) = n.took
            && self.took != Some(car)
            && off < 5.0
        {
            self.took = Some(car);
            news.push(News::Stolen(car));
            // Somebody hears an engine start, unless nobody is looking.
            if !quiet || self.alarm || n.seen {
                self.alarm = true;
                news.push(News::Alarm(5));
            }
        }
        if let Some(car) = self.took
            && off > AWAY
        {
            self.took = None;
            news.push(News::Away(car));
        }
        if off < 30.0 {
            self.calm_since = n.now;
        } else if n.now - self.calm_since > CALM {
            self.alarm = false;
        }
        if n.seen && !self.alarm && !welcome && (0.0..CALL).contains(&off) && n.now >= self.calls_at {
            self.calls_at = n.now + CALL_AGAIN;
            news.push(News::Call);
        }
        news
    }
}

/// What the vehicles in the bays are.
pub fn kind(bay: &Bay) -> Kind {
    Kind::of(&bay.model).unwrap_or(Kind::Truck)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ahead, nav};
    use oc_city::collide::{self, Obb, World};

    fn world(d: &Depot, boom: bool) -> World {
        let solid = d.blocks.iter().chain(d.boom.iter().filter(|_| boom)).filter(|p| p.solid);
        World::from_boxes(solid.map(|p| Obb::new(p.at, p.size, p.yaw, 0.0, collide::Kind::Solid)).collect())
    }

    #[test]
    fn the_depot_is_shut_has_room_for_all_and_lets_its_own_out() {
        let d = Depot::built_in();
        let (open, shut) = (world(&d, false), world(&d, true));
        let fits = |w: &World, at: Vec2, yaw: f32, k: Kind| {
            let half = Vec2::new(k.facts().size.x, k.facts().size.z) / 2.0;
            w.rect_contact(at, ahead(yaw), half, 0.35, 1.4).is_none()
        };
        for bay in &d.bays {
            assert!(fits(&shut, bay.at, bay.yaw, kind(bay)) && d.inside(bay.at), "{}", bay.model);
        }
        assert_eq!(d.bays.iter().map(kind).collect::<Vec<_>>(), [Kind::Truck, Kind::Scout, Kind::Tracked]);
        // The widest one drives out, but not through the barrier.
        let way = d.way_out(d.start.at);
        let drive = |w: &World| (0..60).all(|i| fits(w, way[0].lerp(way[1], i as f32 / 59.0), d.start.yaw, Kind::Tracked));
        assert!(drive(&open) && !drive(&shut));
        assert!(d.guards.iter().flatten().all(|p| nav::stands(&shut, 0.0, *p, &[])), "a guard in a wall");
        // Nobody walks in from any side but over or through something.
        let middle = Vec3::new(d.middle().x, 0.0, d.middle().y);
        for i in 0..72 {
            let to = d.middle() + ahead(i as f32 * 0.0873) * 90.0;
            assert!(!nav::clear(&shut, middle, to, &[]), "a hole in the fence towards {to}");
        }
    }

    #[test]
    fn going_in_raises_the_alarm_at_once_but_a_mission_can_sneak() {
        let d = Depot::built_in();
        let (gate, yard) = (d.gate - Vec2::X * 4.0, d.gate + Vec2::X * 20.0);
        let play = |quiet: bool, seen: bool| {
            let mut w = Watch { quiet, ..Watch::default() };
            let mut all = vec![];
            let mut go = |from: f64, at: Vec2, took: Option<u64>| {
                for i in 0..20 {
                    all.extend(w.step(&d, &Notice { now: from + i as f64 * 0.1, at, seen, noise: false, took }));
                }
            };
            go(1.0, gate, None);
            go(3.0, yard, None);
            go(5.0, yard, Some(9));
            go(7.0, gate - Vec2::X * 90.0, Some(9));
            go(80.0, gate - Vec2::X * 90.0, None);
            assert!(!w.alarm);
            all
        };
        let taken = [News::Stolen(9), News::Alarm(5), News::Away(9)];
        assert_eq!(play(false, false), [&[News::Entered, News::Alarm(4)][..], &taken].concat());
        assert_eq!(play(false, true), [&[News::Call, News::Entered, News::Alarm(4)][..], &taken].concat());
        assert_eq!(play(true, false), [News::Entered, News::Stolen(9), News::Away(9)]);
        assert_eq!(play(true, true)[..3], [News::Call, News::Entered, News::Alarm(4)]);
    }
}
