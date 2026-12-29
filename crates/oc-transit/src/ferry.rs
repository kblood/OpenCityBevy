//! The two ferries, small cabin boats: one between two of the harbour's pontoons and the southern headland, and one from the mole
//! across the bay to Larkhaven. Near the player each is a real boat with a skipper; far away only its place in the round counts.

use crate::tram::Slab;
use glam::{Vec2, Vec3};
use oc_city::outland::{STAGE_HALF, STAGE_TOP, STAGES, Stage};

pub const MODEL: &str = "heron_cruiser";
pub const PAINT: u32 = 0x1f_6f9a;
pub const STANDS: f32 = 22.0;
/// To turn round, to set off and to come alongside, as the real boat needs it.
const SLOW: f32 = 17.0;
const LAST: f32 = 6.0;
/// The deck of a landing, a little over half a metre above still water.
pub const DECK: f32 = STAGE_TOP;

pub struct Landing {
    pub name: &'static str,
    /// The middle of the stage where one waits.
    pub stage: Vec2,
    /// Where the boat lies.
    pub berth: Vec2,
}
const fn landing(name: &'static str, stage: Stage, far: f32) -> Landing {
    let (at, out) = (stage.at, stage.out);
    Landing { name, stage: at, berth: Vec2::new(at.x + out.x * far, at.y + out.y * far) }
}
/// From north to south, and then those of the other ferry.
pub static LANDINGS: [Landing; 5] = [
    landing("Market Pier", STAGES[0], 4.0),
    landing("Harbor Pier", STAGES[1], 4.0),
    landing("South Point", STAGES[2], 3.6),
    landing("Mole End", STAGES[3], 4.0),
    landing("Larkhaven", STAGES[4], 4.0),
];

/// What one of the ferries does all day.
pub struct Ferry {
    /// The order of its round, by [`LANDINGS`].
    pub round: &'static [usize],
    /// Share of full throttle, and the speed that makes.
    pub pace: f32,
    speed: f32,
    pub fare: i64,
}
pub static FERRIES: [Ferry; 2] =
    [Ferry { round: &[0, 1, 2, 1], pace: 0.6, speed: 8.5, fare: 4 }, Ferry { round: &[3, 4], pace: 1.0, speed: 14.0, fare: 12 }];
/// The one that calls at a landing.
pub fn serves(landing: usize) -> usize {
    FERRIES.iter().position(|f| f.round.contains(&landing)).unwrap_or(0)
}
/// The ways between the berths.
pub fn ways() -> impl Iterator<Item = (Vec2, Vec2)> {
    [[0, 1], [1, 2], [3, 4]].into_iter().map(|w| (LANDINGS[w[0]].berth, LANDINGS[w[1]].berth))
}

impl Landing {
    pub fn near(p: Vec2) -> (usize, f32) {
        Self::nearest(p, 0..LANDINGS.len())
    }
    /// The nearest one of a ferry.
    pub fn of(ferry: usize, p: Vec2) -> (usize, f32) {
        Self::nearest(p, FERRIES[ferry].round.iter().copied())
    }
    fn nearest(p: Vec2, all: impl Iterator<Item = usize>) -> (usize, f32) {
        all.map(|i| (i, LANDINGS[i].stage.distance(p))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::INFINITY))
    }
    pub fn deck(&self) -> Vec3 {
        Vec3::new(self.stage.x, DECK, self.stage.y)
    }
    /// The way from the stage to the boat.
    pub fn out(&self) -> Vec2 {
        (self.berth - self.stage).normalize()
    }
    /// On its stage, or farther out. On the pontoon before it people fish: there the use key is not the ferry's.
    pub fn on_stage(&self, p: Vec2) -> bool {
        (p - self.stage).dot(self.out()) >= -1.3
    }
}

/// How far the ferry is on its round.
#[derive(Clone, Copy, Debug, Default)]
pub struct Trip {
    /// One of [`FERRIES`].
    ferry: usize,
    leg: usize,
    /// Seconds it still lies at the landing where the leg begins.
    pub stands: f32,
    /// Seconds under way.
    pub gone: f32,
    /// Seconds a real boat still has on this leg, from where it is. None without one.
    rest: Option<f32>,
}
impl Trip {
    pub fn new(ferry: usize) -> Trip {
        Trip { ferry, ..Trip::default() }
    }
    fn stop(&self, leg: usize) -> &'static Landing {
        &LANDINGS[self.at(leg)]
    }
    fn at(&self, leg: usize) -> usize {
        let round = FERRIES[self.ferry].round;
        round[leg % round.len()]
    }
    fn legs(&self) -> usize {
        FERRIES[self.ferry].round.len()
    }
    /// The landing it lies at or came from, and the one it goes to.
    pub fn from(&self) -> usize {
        self.at(self.leg)
    }
    pub fn to(&self) -> usize {
        self.at(self.leg + 1)
    }
    pub fn lies(&self) -> bool {
        self.stands > 0.0
    }
    fn seconds(&self, leg: usize) -> f32 {
        self.stop(leg).berth.distance(self.stop(leg + 1).berth) / FERRIES[self.ferry].speed + SLOW
    }
    /// Where it is by the timetable.
    pub fn place(&self) -> Vec2 {
        if self.lies() {
            return LANDINGS[self.from()].berth;
        }
        let t = (self.gone / self.seconds(self.leg)).clamp(0.0, 1.0);
        LANDINGS[self.from()].berth.lerp(LANDINGS[self.to()].berth, t * t * (3.0 - 2.0 * t))
    }
    /// Where a boat at this place steers. The one across the bay lies with its bow to the land and turns away from its stage first.
    pub fn course(&self, at: Vec2) -> Vec2 {
        let from = &LANDINGS[self.from()];
        let off = at - from.berth;
        if self.ferry == 1 && off.length() < 30.0 && off.dot(from.out()) < 8.0 {
            from.berth + from.out() * 25.0
        } else {
            LANDINGS[self.to()].berth
        }
    }
    /// It makes fast at the landing it was bound for.
    pub fn arrive(&mut self) {
        *self = Trip { leg: (self.leg + 1) % self.legs(), stands: STANDS, ..Trip::new(self.ferry) };
    }
    /// A real boat is still so far from the landing it is bound for, its bow so far off the way there, in radians.
    pub fn measure(&mut self, far: f32, off: f32) {
        self.rest = Some(far / FERRIES[self.ferry].speed + LAST + (SLOW - LAST) * off.abs() / std::f32::consts::PI);
    }
    /// Back to where it was `dt` seconds ago by the timetable.
    pub fn back(&mut self, dt: f32) {
        self.rest = None;
        if self.lies() {
            self.stands += dt;
            if self.stands > STANDS {
                let leg = (self.leg + self.legs() - 1) % self.legs();
                *self = Trip { leg, gone: self.seconds(leg), ..Trip::new(self.ferry) };
            }
        } else {
            self.gone = self.gone.min(self.seconds(self.leg)) - dt;
            if self.gone <= 0.0 {
                (self.stands, self.gone) = (dt, 0.0);
            }
        }
    }
    /// Time passes. `real` boats arrive when they are there; the others when it is time.
    pub fn pass(&mut self, dt: f32, real: bool) {
        self.rest = self.rest.filter(|_| real);
        if self.lies() {
            self.stands -= dt;
            return;
        }
        self.gone += dt;
        if !real && self.gone >= self.seconds(self.leg) {
            self.arrive();
        }
    }
    /// Much too long under way: something holds it.
    pub fn late(&self) -> bool {
        self.gone > 2.0 * self.seconds(self.leg) + 30.0
    }
    /// Seconds until it next leaves a landing.
    pub fn leaves(&self, landing: usize) -> f32 {
        let left = if self.lies() && self.from() == landing { self.stands } else { STANDS };
        self.eta(landing) + left
    }
    /// How long a whole round takes, by the timetable.
    pub fn round(&self) -> f32 {
        (0..self.legs()).map(|leg| self.seconds(leg) + STANDS).sum()
    }
    /// Seconds until it lies at a landing of its round.
    pub fn eta(&self, landing: usize) -> f32 {
        if self.lies() && self.from() == landing {
            return 0.0;
        }
        let mut t = self.stands.max(0.0);
        for n in 0..self.legs() {
            t += match self.rest {
                Some(rest) if n == 0 && !self.lies() => rest,
                _ if n == 0 => self.seconds(self.leg) - self.gone,
                _ => self.seconds(self.leg + n),
            };
            if self.at(self.leg + n + 1) == landing {
                break;
            }
            t += STANDS;
        }
        t.max(1.0)
    }
}

/// The stages, with a post for the board and a lamp.
pub fn blocks() -> Vec<(String, Vec<Slab>)> {
    let wood = 0x9a_7b55;
    LANDINGS
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let (mut out, way) = (vec![], l.out());
            // As it is built with the boat towards +x; turned to where it lies.
            let mut put = |x: f32, y: f32, z: f32, size: [f32; 3], colour: u32, solid: bool, lit: bool| {
                let at = l.stage + way * x + way.perp() * z;
                let size = if way.x == 0.0 { [size[2], size[1], size[0]] } else { size };
                out.push(Slab { at: Vec3::new(at.x, y, at.y), size: size.into(), colour, solid, lit })
            };
            put(0.0, DECK - 0.3, 0.0, [2.0 * STAGE_HALF.x, 0.6, 2.0 * STAGE_HALF.y], wood, true, false);
            put(1.22, DECK + 0.02, 0.0, [0.12, 0.05, 7.0], 0xe8_c14a, false, false);
            for z in [-3.2, 3.2] {
                put(1.1, DECK - 1.4, z, [0.24, 4.4, 0.24], 0x4a_4238, true, false);
            }
            // The board stands at the landward end, out of the way.
            for z in [-3.3, -1.7] {
                put(-1.1, DECK + 1.3, z, [0.1, 2.6, 0.1], 0x3a_3f44, true, false);
            }
            put(-1.1, DECK + 2.1, -2.5, [0.08, 0.9, 1.7], 0x1f_4a66, true, false);
            put(-1.1, DECK + 2.66, -2.5, [0.3, 0.06, 1.7], 0xff_ffff, false, true);
            if i == 2 {
                // From the headland down to the stage, along the wall.
                for k in 0..5 {
                    let top = DECK + 0.29 * (k + 1) as f32;
                    put(-0.9, top - 0.75, 1.6 + 0.42 * k as f32, [1.0, 1.5, 0.44], 0x8f_8c86, true, false);
                }
            }
            (format!("transit/landing/{i}"), out)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timetable_is_kept() {
        for (ferry, wants) in [(0, vec![2, 0, 1]), (1, vec![4, 3])] {
            let mut t = Trip { stands: STANDS, ..Trip::new(ferry) };
            keeps(&mut t, &wants);
        }
    }
    fn keeps(t: &mut Trip, wants: &[usize]) {
        for &want in wants {
            let (eta, mut took) = (t.eta(want), 0.0);
            while !(t.lies() && t.from() == want) && took < 600.0 {
                let before = t.place();
                t.pass(0.1, false);
                assert!(before.distance(t.place()) < 2.6, "it does not jump");
                took += 0.1;
            }
            assert!((took - eta).abs() < 1.5, "landing {want}: said {eta}, took {took}");
        }
        assert_eq!(t.eta(wants[wants.len() - 1]), 0.0);
    }

    #[test]
    fn a_real_boat_arrives_when_it_is_there() {
        let mut t = Trip { leg: 1, ..Trip::default() };
        assert_eq!((t.from(), t.to()), (1, 2));
        (0..3000).for_each(|_| t.pass(0.1, true));
        assert!(!t.lies() && t.late());
        // However long it takes, the board goes by where it is.
        t.measure(170.0, 0.0);
        assert!((24.0..30.0).contains(&t.eta(2)) && t.eta(1) > t.eta(2) + STANDS, "{} {}", t.eta(2), t.eta(1));
        t.arrive();
        assert_eq!((t.from(), t.to(), t.lies(), t.late()), (2, 1, true, false));
    }

    #[test]
    fn it_goes_back_the_way_it_came() {
        let mut t = Trip { leg: 2, stands: 5.0, ..Trip::default() };
        let (mut before, mut gone) = (t.place(), 0.0);
        while t.eta(2) < 100.0 {
            t.back(0.5);
            assert!(before.distance(t.place()) < 8.0, "it does not jump");
            (before, gone) = (t.place(), gone + 0.5);
            assert!(gone < 200.0, "it hangs at {t:?}");
        }
        (0..(gone * 10.0) as i32).for_each(|_| t.pass(0.1, false));
        assert!(t.from() == 2 && t.lies(), "{t:?}");
    }

    #[test]
    fn boats_come_alongside_the_stage() {
        for l in &LANDINGS {
            let gap = l.berth.distance(l.stage) - 1.7 - 1.3;
            assert!((0.2..1.2).contains(&gap), "{} {gap}", l.name);
        }
    }
}
