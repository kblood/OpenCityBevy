//! The Hangline: two cars that hang under beams over the middle of Coral Gate Boulevard. Nobody drives them. Each goes to and fro on
//! its own beam, and where it is depends on nothing but the line's clock.
//!
//! Its stations stand on the median, which is five metres wide and free of trees and lamps all along.

use glam::{Vec2, Vec3};

pub const FARE: i64 = 2;
/// Middle of each car over the road, to both sides of the boulevard's own middle.
pub const TRACK: f32 = 2.9;
pub const FLOOR: f32 = 5.3;
/// Length, height and width of a car, and the height of its middle.
pub const CAR: Vec3 = Vec3::new(9.0, 2.6, 2.2);
pub const CAR_MIDDLE: f32 = 6.4;
const BEAM: [f32; 2] = [8.3, 9.1];
const FAST: f32 = 14.0;
const ACCEL: f32 = 1.2;
pub const STANDS: f32 = 12.0;

pub struct Station {
    pub name: &'static str,
    /// Where the stairs begin, and which way along x they go up.
    pub foot: f32,
    pub up: f32,
}
const fn station(name: &'static str, foot: f32, up: f32) -> Station {
    Station { name, foot, up }
}
/// From west to east.
pub static STATIONS: [Station; 6] = [
    station("Lantern Avenue", -578.0, 1.0),
    station("Seagrape Avenue", -386.0, 1.0),
    station("Palm Hollow", -193.0, 1.0),
    station("Meridian", 18.0, 1.0),
    station("Ibis Avenue", 261.0, -1.0),
    station("Quay Drive", 584.0, -1.0),
];
const STEPS: usize = 30;
const TREAD: f32 = 0.3;
const KERB: f32 = 0.16;
/// Half the platform's length and width.
pub const PLATFORM: Vec2 = Vec2::new(7.5, 1.6);

impl Station {
    /// The middle of the platform.
    pub fn x(&self) -> f32 {
        self.foot + self.up * (STEPS as f32 * TREAD + PLATFORM.x)
    }
    pub fn near(p: Vec2) -> (usize, f32) {
        let far = |s: &Station| Vec2::new(s.x() - p.x, p.y).length();
        STATIONS.iter().map(far).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::INFINITY))
    }
    /// Whether somebody stands on the platform.
    pub fn holds(&self, at: Vec3) -> bool {
        (at.x - self.x()).abs() < PLATFORM.x + 0.3 && at.z.abs() < PLATFORM.y + 0.2 && (at.y - FLOOR).abs() < 0.6
    }
    /// Where one is put who gets out of a car on `side` (1 is the southern beam).
    pub fn off(&self, side: f32) -> Vec3 {
        Vec3::new(self.x() + self.up * 1.5, FLOOR, side * 0.7)
    }
}

/// Seconds for a way from standstill to standstill.
fn ride(way: f32) -> f32 {
    let ramp = FAST * FAST / ACCEL;
    if way > ramp { way / FAST + FAST / ACCEL } else { 2.0 * (way / ACCEL).sqrt() }
}
/// How far one is after `t` of these seconds, and how fast.
fn along(way: f32, t: f32) -> (f32, f32) {
    let all = ride(way);
    let top = FAST.min((way * ACCEL).sqrt());
    let ramp = top / ACCEL;
    match t {
        t if t < ramp => (ACCEL * t * t / 2.0, ACCEL * t),
        t if t > all - ramp => (way - ACCEL * (all - t).max(0.0).powi(2) / 2.0, ACCEL * (all - t).max(0.0)),
        t => (top * ramp / 2.0 + top * (t - ramp), top),
    }
}

/// A car at some moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub x: f32,
    /// Along x.
    pub speed: f32,
    /// Where it goes next, or on to when the doors close.
    pub next: usize,
    /// The station it stands at, and for how long yet.
    pub at: Option<(usize, f32)>,
}

/// The stations in the order of one car's day: there and back.
const ROUND: usize = 2 * (STATIONS.len() - 1);
fn nth(n: usize) -> usize {
    let n = n % ROUND;
    n.min(ROUND - n)
}
fn leg(n: usize) -> f32 {
    ride((STATIONS[nth(n)].x() - STATIONS[nth(n + 1)].x()).abs())
}
/// Seconds there and back.
pub fn period() -> f32 {
    (0..ROUND).map(|n| STANDS + leg(n)).sum()
}
/// The second car is half a round behind.
fn phase(car: usize, clock: f32) -> f32 {
    (clock + car as f32 * period() / 2.0).rem_euclid(period())
}
/// `side` of the beam a car hangs under: southern or northern.
pub fn side(car: usize) -> f32 {
    if car == 0 { 1.0 } else { -1.0 }
}

pub fn car(car: usize, clock: f32) -> Car {
    let mut t = phase(car, clock);
    for n in 0..ROUND {
        let (from, next) = (nth(n), nth(n + 1));
        if t < STANDS {
            return Car { x: STATIONS[from].x(), speed: 0.0, next, at: Some((from, STANDS - t)) };
        }
        t -= STANDS;
        let time = leg(n);
        if t < time {
            let (a, b) = (STATIONS[from].x(), STATIONS[next].x());
            let (way, speed) = along((b - a).abs(), t);
            return Car { x: a + way * (b - a).signum(), speed: speed * (b - a).signum(), next, at: None };
        }
        t -= time;
    }
    Car { x: STATIONS[0].x(), speed: 0.0, next: 1, at: Some((0, STANDS)) }
}

/// Seconds until a car stands at a station and goes on from there to the east or to the west; 0 when it stands there now.
pub fn wait(which: usize, clock: f32, station: usize, east: bool) -> f32 {
    let (now, all, mut t) = (phase(which, clock), period(), 0.0);
    let mut best = f32::INFINITY;
    for n in 0..ROUND {
        if nth(n) == station && (nth(n + 1) > station) == east {
            let left = t - now;
            best = best.min(if (-STANDS..=0.0).contains(&left) { 0.0 } else { left.rem_euclid(all) });
        }
        t += STANDS + leg(n);
    }
    best
}
/// The next car for a station in either direction: which, seconds, eastward.
pub fn first(clock: f32, station: usize) -> (usize, f32, bool) {
    let all = [(0, true), (0, false), (1, true), (1, false)].map(|(c, east)| (c, wait(c, clock, station, east), east));
    all.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0, true))
}

// ---- what is built --------------------------------------------------------------------------------------------------------

/// A box of the line. `lit` ones are lamps, drawn apart and not solid.
#[derive(Clone, Copy, Debug)]
pub struct Slab {
    pub at: Vec3,
    pub size: Vec3,
    pub colour: u32,
    pub solid: bool,
    pub lit: bool,
}
const CONCRETE: u32 = 0xb4_b0a6;
const STEEL: u32 = 0x3f_6f78;
const DARK: u32 = 0x3a_3f44;
const DECK: u32 = 0x8f_8c86;
const PANEL: u32 = 0x9c_c2c6;
const ROOF: u32 = 0xe6_dfca;

/// Where the median is whole, between the junctions.
pub const MEDIANS: [[f32; 2]; 10] = [
    [-580.0, -409.9],
    [-388.4, -313.1],
    [-288.5, -216.6],
    [-195.1, -15.7],
    [15.7, 141.5],
    [163.0, 263.5],
    [281.7, 292.4],
    [313.9, 437.7],
    [459.2, 518.7],
    [536.9, 587.0],
];

/// The columns that carry the beams: no farther apart than a junction makes them, none on the stairs.
pub fn columns() -> Vec<f32> {
    let mut all: Vec<f32> = STATIONS.iter().flat_map(|s| [s.x() - 5.6, s.x() + 5.6]).collect();
    for [a, b] in MEDIANS {
        let n = ((b - a - 4.0) / 28.0).ceil().max(1.0) as usize;
        all.extend((0..=n).map(|i| a + 2.0 + (b - a - 4.0) * i as f32 / n as f32));
    }
    let taken = |x: f32| {
        STATIONS.iter().any(|s| {
            (-1.6..STEPS as f32 * TREAD + PLATFORM.x * 2.0 + 3.0).contains(&((x - s.foot) * s.up)) && ((x - s.x()).abs() - 5.6).abs() > 0.01
        })
    };
    all.retain(|x| !taken(*x));
    all.sort_by(f32::total_cmp);
    all
}

/// Everything that stands still, in pieces of the line that are drawn and hidden together.
pub fn blocks() -> Vec<(String, Vec<Slab>)> {
    let solid = |at: [f32; 3], size: [f32; 3], colour| Slab { at: at.into(), size: size.into(), colour, solid: true, lit: false };
    let mut parts: Vec<(String, Vec<Slab>)> =
        STATIONS.iter().enumerate().map(|(i, s)| (format!("transit/station/{i}"), s.blocks())).collect();
    let (west, east) = (STATIONS[0].x() - 7.0, STATIONS[5].x() + 7.0);
    let pieces = 12;
    let long = (east - west) / pieces as f32;
    let columns = columns();
    for i in 0..pieces {
        let (a, b) = (west + long * i as f32, west + long * (i + 1) as f32);
        let mut list = vec![];
        for side in [-TRACK, TRACK] {
            // In four, so that the grid of solids finds them near by.
            for k in 0..4 {
                list.push(solid(
                    [a + long * (k as f32 + 0.5) / 4.0, (BEAM[0] + BEAM[1]) / 2.0, side],
                    [long / 4.0, BEAM[1] - BEAM[0], 0.42],
                    STEEL,
                ));
            }
        }
        for x in columns.iter().filter(|x| (a..b).contains(*x)) {
            list.push(solid([*x, 4.8, 0.0], [0.7, 9.6, 0.7], CONCRETE));
            list.push(solid([*x, 9.4, 0.0], [0.6, 0.6, 2.0 * TRACK + 0.7], CONCRETE));
        }
        parts.push((format!("transit/beam/{i}"), list));
    }
    parts
}

impl Station {
    fn blocks(&self) -> Vec<Slab> {
        let mut out = vec![];
        let mut put = |along: f32, y: f32, z: f32, size: [f32; 3], colour: u32, solid: bool, lit: bool| {
            out.push(Slab { at: Vec3::new(self.foot + self.up * along, y, z), size: size.into(), colour, solid, lit })
        };
        let rise = (FLOOR - KERB) / STEPS as f32;
        for i in 0..STEPS {
            let top = KERB + rise * (i + 1) as f32;
            put(
                (i as f32 + 0.5) * TREAD,
                top - 0.16,
                0.0,
                [TREAD + 0.04, 0.32, 2.0],
                if i % 2 == 0 { DECK } else { CONCRETE },
                true,
                false,
            );
        }
        // Sides of the stairs in lengths of five steps, up to the hand.
        for k in 0..STEPS / 5 {
            let low = KERB + rise * (k * 5) as f32;
            let high = low + rise * 5.0 + 0.95;
            for z in [-1.05, 1.05] {
                put((k as f32 + 0.5) * TREAD * 5.0, (low + high) / 2.0, z, [TREAD * 5.0, high - low, 0.08], PANEL, true, false);
            }
        }
        let (start, long, wide) = (STEPS as f32 * TREAD, PLATFORM.x * 2.0, PLATFORM.y);
        let middle = start + PLATFORM.x;
        put(middle, FLOOR - 0.15, 0.0, [long, 0.3, wide * 2.0], DECK, true, false);
        for z in [-wide, wide] {
            // Glass to the breast, all along: one gets on and off with the car's own doors only.
            put(middle, FLOOR + 0.55, z, [long, 1.1, 0.06], PANEL, true, false);
            put(middle, FLOOR + 1.13, z, [long, 0.06, 0.1], DARK, false, false);
            put(middle, FLOOR + 0.03, z - z.signum() * 0.25, [long, 0.02, 0.12], 0xe8_c14a, false, false);
            put(start, FLOOR + 0.55, z - z.signum() * 0.27, [0.06, 1.1, 0.5], PANEL, true, false);
        }
        put(start + long, FLOOR + 0.55, 0.0, [0.06, 1.1, wide * 2.0], PANEL, true, false);
        put(middle, 8.06, 0.0, [long - 1.0, 0.14, wide * 2.0], ROOF, true, false);
        put(middle, 7.95, 0.0, [long - 3.0, 0.06, 0.3], 0xff_ffff, false, true);
        // A bench, and the gate at the foot of the stairs with a board over it.
        put(middle, FLOOR + 0.42, 0.0, [2.4, 0.08, 0.5], 0xb0_7a46, true, false);
        put(middle, FLOOR + 0.2, 0.0, [2.0, 0.36, 0.12], DARK, true, false);
        for z in [-1.15, 1.15] {
            put(-0.5, 1.75, z, [0.14, 3.2, 0.14], STEEL, true, false);
        }
        put(-0.5, 3.2, 0.0, [0.16, 0.7, 2.9], STEEL, true, false);
        put(-0.5, 2.82, 0.0, [0.12, 0.05, 2.0], 0xff_ffff, false, true);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cars_never_jump_and_never_hurry() {
        for c in [0, 1] {
            let (mut last, dt) = (car(c, 0.0), 0.1);
            let mut seen = [false; 6];
            for i in 1..(period() / dt) as i32 + 40 {
                let now = car(c, i as f32 * dt);
                assert!((now.x - last.x).abs() < FAST * dt + 0.01, "{} to {} at {i}", last.x, now.x);
                assert!((now.speed - last.speed).abs() < ACCEL * dt + 0.02, "{last:?} {now:?}");
                if let Some((s, _)) = now.at {
                    seen[s] = true;
                    assert_eq!(now.x, STATIONS[s].x());
                }
                last = now;
            }
            assert!(seen.iter().all(|s| *s));
        }
        assert!((300.0..520.0).contains(&period()), "{}", period());
    }

    #[test]
    fn the_board_is_right() {
        for (station, clock) in [(0, 10.0), (2, 77.0), (3, 200.0), (5, 301.0)] {
            let (c, seconds, east) = first(clock, station);
            assert!(seconds < period() / 2.0 + 1.0);
            let then = car(c, clock + seconds + 0.5);
            let (s, _) = then.at.expect("it stands");
            assert_eq!((s, then.next > s), (station, east));
        }
        assert!(wait(0, 5.0, 5, true).is_infinite(), "nothing goes on east of the last one");
    }

    #[test]
    fn stations_fit_the_median_and_leave_room_for_lorries() {
        let columns = columns();
        for s in &STATIONS {
            let (low, high) = (s.foot.min(s.foot + s.up * 24.0), s.foot.max(s.foot + s.up * 24.0));
            assert!(MEDIANS.iter().any(|m| m[0] <= low && high <= m[1]), "{}", s.name);
            assert_eq!(columns.iter().filter(|x| (low - 0.5..high + 0.5).contains(*x)).count(), 2, "{}", s.name);
            assert!(s.holds(s.off(1.0)) && s.holds(s.off(-1.0)));
        }
        assert!(columns.windows(2).all(|w| w[1] - w[0] < 48.0), "{columns:?}");
        assert!(columns.iter().all(|x| MEDIANS.iter().any(|m| (m[0]..m[1]).contains(x))));
        for (key, list) in blocks() {
            for b in list.iter().filter(|b| b.at.z.abs() + b.size.z / 2.0 > 2.45) {
                assert!(b.at.y - b.size.y / 2.0 > 5.0, "{key} hangs low over the lanes: {b:?}");
            }
        }
        const { assert!(CAR_MIDDLE - CAR.y / 2.0 > 5.0 && CAR_MIDDLE + CAR.y / 2.0 < BEAM[0]) };
    }

    #[test]
    fn one_can_walk_up() {
        for s in &STATIONS {
            let mut tops: Vec<(f32, f32)> = s
                .blocks()
                .iter()
                .filter(|b| b.solid && b.size.z == 2.0)
                .map(|b| ((b.at.x - s.foot) * s.up, b.at.y + b.size.y / 2.0))
                .collect();
            tops.sort_by(|a, b| a.0.total_cmp(&b.0));
            let heights = [KERB].into_iter().chain(tops.iter().map(|t| t.1)).chain([FLOOR]).collect::<Vec<_>>();
            assert!(tops.len() == STEPS && heights.windows(2).all(|h| (-0.001..0.3).contains(&(h[1] - h[0]))), "{heights:?}");
        }
    }
}
