//! When the police, the soldiers and the gangs use what the player can use as well: seldom, only against somebody who stays where
//! they are, never beside others, and never without a warning first.

use crate::throw::Thing;
use glam::{Vec2, Vec3};
use oc_city::collide::World as Solids;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Police,
    Army,
    Gang,
}
pub const SIDES: [Side; 3] = [Side::Police, Side::Army, Side::Gang];

/// What a side throws, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ploy {
    pub thing: Thing,
    /// What is seen in the hand meanwhile: a weapon's id.
    pub hand: &'static str,
    /// From this many stars on.
    pub stars: u8,
    /// Only at somebody they cannot simply shoot at.
    pub hidden: bool,
    /// Seconds in one spot until the first, and between two.
    pub after: f64,
    pub every: f64,
    /// So many until they lose sight of each other for good.
    pub most: u32,
    /// Metres between the two.
    pub range: (f32, f32),
    /// It ends no farther than this from where it is meant to.
    pub close: f32,
    /// Seconds from the hand until it goes off; `None` leaves the thing's own.
    pub fuse: Option<f64>,
    /// Nobody else may be this near to where it ends; comrades six tenths of it.
    pub danger: f32,
    pub who: &'static str,
    pub shouts: [&'static str; 2],
}

impl Side {
    /// By the contract's `Owner` of a person.
    pub fn of(owner: &str) -> Option<Side> {
        match owner {
            "police" => Some(Side::Police),
            "army" => Some(Side::Army),
            "hideouts" => Some(Side::Gang),
            _ => None,
        }
    }

    pub const fn ploy(self) -> Ploy {
        match self {
            Side::Police => Ploy {
                thing: Thing::Gas,
                hand: "smoke",
                stars: 3,
                hidden: true,
                after: 10.0,
                every: 18.0,
                most: 5,
                range: (7.0, 25.0),
                close: 4.0,
                fuse: None,
                danger: 6.5,
                who: "Officer",
                shouts: ["Gas! Last chance, come out!", "Gas going in! Come out with your hands up!"],
            },
            Side::Army => Ploy {
                thing: Thing::Grenade,
                hand: "grenade",
                stars: 5,
                hidden: false,
                after: 9.0,
                every: 16.0,
                most: 6,
                range: (12.0, 27.0),
                close: 4.5,
                fuse: Some(4.4),
                danger: 10.0,
                who: "Soldier",
                shouts: ["Grenade out! Get clear!", "Grenade! Heads down!"],
            },
            Side::Gang => Ploy {
                thing: Thing::Bottle,
                hand: "firebottle",
                stars: 0,
                hidden: false,
                after: 8.0,
                every: 22.0,
                most: 2,
                range: (7.0, 18.0),
                close: 1.8,
                fuse: None,
                danger: 6.0,
                who: "Lookout",
                shouts: ["Fire bottle! Burn them out!", "Fire bottle! Stand back!"],
            },
        }
    }
}

/// From the shout until it leaves the hand.
pub const WARNING: f64 = 1.3;
/// Within this many metres is one spot.
const SPOT: f32 = 6.5;
/// They go on believing that somebody is there this long after they saw them last.
const BELIEVES: f64 = 20.0;

/// What one side knows of somebody who holds up somewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Siege {
    /// Where the player settled, where they were seen last, and when.
    spot: Option<(Vec3, f64)>,
    pub seen: Vec3,
    seen_at: f64,
    next: f64,
    thrown: u32,
    /// Counts the ways that were tried, so that each look tries another one.
    pub turn: usize,
}

impl Siege {
    /// `sees`: where this side sees the player now.
    pub fn watch(&mut self, sees: Option<Vec3>, now: f64) {
        if let Some(at) = sees {
            (self.seen, self.seen_at) = (at, now);
            if self.spot.is_none_or(|(spot, _)| spot.distance(at) > SPOT) {
                self.spot = Some((at, now));
            }
        } else if now - self.seen_at > BELIEVES || now < self.seen_at {
            *self = Siege::default();
        }
    }

    pub fn due(&self, ploy: &Ploy, now: f64) -> bool {
        self.spot.is_some_and(|(_, since)| now - since >= ploy.after) && now >= self.next && self.thrown < ploy.most
    }

    /// One is on its way. `chance` is 0 to 1.
    pub fn done(&mut self, ploy: &Ploy, now: f64, chance: f32) {
        self.thrown += 1;
        self.next = now + ploy.every * (0.85 + 0.3 * f64::from(chance));
    }
}

/// Nobody but the player where it ends. `others` are places, and whether a comrade of the thrower stands there.
pub fn nobody_near(to: Vec3, danger: f32, mut others: impl Iterator<Item = (Vec3, bool)>) -> bool {
    others.all(|(at, comrade)| {
        let far = if comrade { danger * 0.6 } else { danger };
        (at.y - to.y).abs() > 5.0 || Vec2::new(at.x - to.x, at.z - to.z).length() > far
    })
}

// ---- the stunner --------------------------------------------------------------------------------------------------------

/// Somebody who runs from an arrest this long, at least this fast, is stunned instead of shot at.
pub const RUNS_FOR: f64 = 1.0;
pub const RUNS: f32 = 3.0;
/// The shout comes no farther away than the first, the shot no farther than the second.
pub const STUN_RANGE: (f32, f32) = (7.0, 8.8);
/// From the shout to the shot, long enough to read it and to give in; standing still this long ends it.
pub const STUN_WARNING: f64 = 2.4;
pub const GIVES_IN: f64 = 0.3;
pub const STUN_AGAIN: f64 = 11.0;
/// The player lies this long: enough for the officer to walk up, not enough for a nap.
pub const PLAYER_LIES: f64 = 2.6;

/// Whoever stands this much higher than the officer slides off, at a quarter of this many metres a second or more.
pub const UP: f32 = 0.6;
pub const TOPPLES: f32 = 22.0;
/// A fall from higher than this does harm; an edge farther off than this is not reached.
const HARMLESS: f32 = 2.6;
const EDGE: f32 = 3.0;

/// The push that brings somebody who is stunned at `at` down from there: over the nearest edge they fall from without harm, best the
/// one on the side `towards` the officer. Without such an edge, just that way.
pub fn topple(solids: &Solids, at: Vec3, towards: Vec2) -> Vec3 {
    // As core has the bodies: how far they reach round their middle, what they step over, how tall they are, how far over an edge
    // they still stand.
    const WIDE: f32 = 0.34;
    const KNEE: f32 = 0.35;
    const HEAD: f32 = 1.76;
    const STANDS: f32 = 0.14;
    let from = Vec2::new(at.x, at.z);
    let edge = |way: Vec2| {
        for i in 1..=(EDGE / 0.1) as u32 {
            let far = i as f32 * 0.1;
            let q = from + way * far;
            if solids.slide(q, WIDE, at.y + KNEE, at.y + HEAD).1.is_some() {
                return None;
            }
            let drop = at.y - solids.ground(q, at.y + KNEE, STANDS);
            if drop > UP {
                return (drop < HARMLESS).then_some(far);
            }
        }
        None
    };
    // The roof of a car is not among the solids: they are off it soon.
    let stands = solids.ground(from, at.y + KNEE, STANDS) > at.y - KNEE;
    let ways = (0..16).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0).rotate(towards));
    let worth = |(way, far): &(Vec2, f32)| far + 0.5 * (1.0 - way.dot(towards));
    let best = ways.filter(|_| stands).filter_map(|w| Some((w, edge(w)?))).min_by(|a, b| worth(a).total_cmp(&worth(b)));
    let (way, push) = best.map_or((towards, TOPPLES), |(way, far)| {
        // A limp body loses 6.5 m/s in a second, and a little before it is limp.
        (way, (4.0 * ((2.0 * 6.5 * (far + 0.4)).sqrt() + 1.5)).max(TOPPLES))
    });
    Vec3::new(way.x, 0.0, way.y) * push
}

/// Nobody else beside the line of the shot, and a little beyond its end.
pub fn free_lane(from: Vec3, to: Vec3, mut others: impl Iterator<Item = Vec3>) -> bool {
    let way = to - from;
    let far = way.length().max(0.01);
    let dir = way / far;
    others.all(|at| {
        let off = at - from;
        let along = off.dot(dir).clamp(0.0, far + 2.5);
        off.distance(dir * along) > 1.3
    })
}

// ---- the gas ------------------------------------------------------------------------------------------------------------

/// It never takes more health than down to this.
pub const LEAVES: f32 = 12.0;
/// Health a second, once it bites.
const BITES: f32 = 2.4;

/// How much of it somebody has in the eyes and the throat, 0 to 1.
pub fn choke(level: f32, inside: bool, dt: f32) -> f32 {
    (level + if inside { 0.45 } else { -0.3 } * dt).clamp(0.0, 1.0)
}

/// The health after `dt` seconds of it.
pub fn sting(health: f32, level: f32, dt: f32) -> f32 {
    if level > 0.35 && health > LEAVES { (health - BITES * dt).max(LEAVES) } else { health }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb};

    #[test]
    fn only_who_stays_gets_one_and_only_now_and_then() {
        for side in SIDES {
            let ploy = side.ploy();
            let mut s = Siege::default();
            let mut thrown = vec![];
            // Walks about for twenty seconds, then stays for two minutes.
            for i in 0..1400 {
                let now = 100.0 + i as f64 * 0.1;
                let at = if i < 200 { Vec3::X * i as f32 * 0.4 } else { Vec3::X * 80.0 };
                s.watch(Some(at), now);
                if s.due(&ploy, now) {
                    s.done(&ploy, now, 0.5);
                    thrown.push(now);
                }
            }
            assert!(thrown[0] > 120.0 && thrown[0] < 131.0, "{side:?} {thrown:?}");
            assert!(thrown.windows(2).all(|w| w[1] - w[0] >= ploy.every * 0.85), "{side:?} {thrown:?}");
            assert!(thrown.len() <= ploy.most as usize);
        }
    }

    #[test]
    fn they_believe_for_a_while_and_then_forget() {
        let ploy = Side::Police.ploy();
        let mut s = Siege::default();
        s.watch(Some(Vec3::Z), 10.0);
        s.watch(None, 21.0);
        assert!(s.due(&ploy, 21.0) && s.seen == Vec3::Z);
        s.watch(None, 31.0);
        assert!(!s.due(&ploy, 60.0) && s == Siege::default());
    }

    #[test]
    fn the_stunned_fall_over_the_nearest_edge_that_does_no_harm() {
        let block = |x: f32, z: f32, high: f32, wide: f32, long: f32| {
            Obb::new(Vec3::new(x, high / 2.0, z), Vec3::new(wide, high, long), 0.0, 0.0, Kind::Solid)
        };
        let up = Vec3::Y * 1.96;
        // A long bin with the officer at its far end: over the side. With a house along one side, over the other.
        let bin = block(0.0, 0.0, 1.96, 1.2, 8.0);
        let push = topple(&Solids::from_boxes(vec![bin]), up, Vec2::Y);
        assert!(push.x.abs() > 15.0, "{push}");
        let house = block(1.2, 0.0, 9.0, 0.6, 20.0);
        let push = topple(&Solids::from_boxes(vec![bin, house]), up, Vec2::new(0.8, 0.6));
        assert!(push.x < -15.0, "{push}");
        // The officer's side if it is as good as the others.
        let square = Solids::from_boxes(vec![block(0.0, 0.0, 1.96, 2.0, 2.0)]);
        assert!(topple(&square, up, Vec2::NEG_X).x < -21.9);
        // A wide roof, a high one, and the roof of a car, which nobody sees here: as ever.
        for (solids, at) in [
            (Solids::from_boxes(vec![block(0.0, 0.0, 1.96, 20.0, 20.0)]), up),
            (Solids::from_boxes(vec![block(0.0, 0.0, 9.0, 1.0, 1.0)]), Vec3::Y * 9.0),
            (Solids::default(), Vec3::Y * 1.4),
        ] {
            assert_eq!(topple(&solids, at, Vec2::Y), Vec3::Z * TOPPLES);
        }
    }

    #[test]
    fn nobody_beside_the_player_is_put_at_risk() {
        let to = Vec3::ZERO;
        let near = |all: &[(Vec3, bool)]| nobody_near(to, 10.0, all.iter().copied());
        assert!(near(&[]) && near(&[(Vec3::X * 11.0, false), (Vec3::X * 7.0, true)]));
        assert!(!near(&[(Vec3::X * 9.0, false)]) && !near(&[(Vec3::X * 5.0, true)]));
        assert!(near(&[(Vec3::Y * 9.0, false)]), "on the roof above");

        let lane = |at: Vec3| free_lane(Vec3::ZERO, Vec3::Z * 6.0, [at].into_iter());
        assert!(!lane(Vec3::new(0.8, 0.0, 4.0)) && !lane(Vec3::Z * 8.0));
        assert!(lane(Vec3::new(2.0, 0.0, 4.0)) && lane(Vec3::Z * 12.0) && lane(Vec3::Z * -3.0));
    }

    #[test]
    fn the_gas_drives_out_and_does_not_kill() {
        let (mut level, mut health) = (0.0, 100.0);
        for _ in 0..60 * 60 {
            level = choke(level, true, 1.0 / 60.0);
            health = sting(health, level, 1.0 / 60.0);
        }
        assert_eq!((level, health), (1.0, LEAVES));
        assert_eq!(sting(5.0, 1.0, 1.0), 5.0);
        // Three seconds outside, and most of it is gone.
        for _ in 0..180 {
            level = choke(level, false, 1.0 / 60.0);
        }
        assert!(level < 0.15, "{level}");
    }
}
