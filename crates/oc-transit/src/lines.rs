//! The three bus lines: their stops, colours, buses and prices. The stops are the shelters the city was built with.

use crate::{chance, right, roads::Halt, roads::Roads, roads::Route, yaw_of};
use glam::Vec2;

pub const FARE: i64 = 3;
/// A bus halts with its front axle this far beyond the middle of the shelter, so that the front door is just after its end.
const AXLE: f32 = 2.25;
/// How far the bus pulls over where nobody parks between the lane and the kerb.
const PULL: f32 = 1.4;

pub struct Stop {
    pub name: &'static str,
    /// The middle of the shelter.
    pub shelter: Vec2,
    /// The lane beside it, and the way the traffic goes there.
    pub lane: Vec2,
    pub way: Vec2,
    pub pull: f32,
    /// Where the bus says it is going when it leaves this stop.
    pub toward: &'static str,
}

pub struct Line {
    pub number: u16,
    pub name: &'static str,
    pub colour: u32,
    pub buses: usize,
    pub stops: &'static [Stop],
    /// Its way on the map, simplified.
    pub drawn: &'static [[f32; 2]],
}

const fn stop(name: &'static str, shelter: [f32; 2], lane: [f32; 2], way: [f32; 2], pull: f32, toward: &'static str) -> Stop {
    Stop { name, shelter: Vec2::from_array(shelter), lane: Vec2::from_array(lane), way: Vec2::from_array(way), pull, toward }
}
const SOUTH: [f32; 2] = [0.0, 1.0];
const NORTH: [f32; 2] = [0.0, -1.0];
const EAST: [f32; 2] = [1.0, 0.0];
const WEST: [f32; 2] = [-1.0, 0.0];

pub static LINES: [Line; 3] = [
    Line {
        number: 10,
        name: "Meridian",
        colour: 0x1f_8a86,
        buses: 3,
        stops: &[
            stop("North Meridian", [-13.6, -372.0], [-7.475, -372.0], SOUTH, PULL, "Lake Road"),
            stop("Coral Gate", [-13.6, -34.6], [-7.475, -34.6], SOUTH, PULL, "Lake Road"),
            stop("Ledger High", [-13.6, 182.4], [-7.475, 182.4], SOUTH, PULL, "Lake Road"),
            stop("Lake Road", [-13.6, 555.5], [-7.475, 555.5], SOUTH, PULL, "North Meridian"),
            stop("Lake Road", [13.6, 555.5], [7.475, 555.5], NORTH, PULL, "North Meridian"),
            stop("Ledger High", [13.6, 182.4], [7.475, 182.4], NORTH, PULL, "North Meridian"),
            stop("Coral Gate", [13.6, -34.6], [7.475, -34.6], NORTH, PULL, "North Meridian"),
            stop("North Meridian", [13.6, -372.0], [7.475, -372.0], NORTH, PULL, "Lake Road"),
        ],
        drawn: &[
            [-7.0, -394.0],
            [-7.0, 608.0],
            [7.0, 608.0],
            [7.0, 122.0],
            [8.0, -497.0],
            [266.0, -499.0],
            [272.0, -494.0],
            [271.0, -404.0],
            [0.0, -401.0],
            [-7.0, -394.0],
        ],
    },
    Line {
        number: 20,
        name: "Downtown Loop",
        colour: 0xc8_642a,
        buses: 2,
        stops: &[
            stop("Ibis Avenue", [244.4, 13.6], [244.4, 7.475], EAST, PULL, "Harbor Street"),
            stop("Customs Street", [295.6, 298.3], [301.5, 298.3], SOUTH, 0.0, "Harbor Street"),
            stop("Harbor Street", [295.6, 475.6], [301.5, 475.6], SOUTH, 0.0, "Quayside"),
            stop("Quayside", [568.4, 372.0], [568.4, 377.9], WEST, 0.0, "Ibis Avenue"),
            stop("Anchor Street", [223.3, 372.0], [223.3, 377.9], WEST, 0.0, "Ibis Avenue"),
        ],
        drawn: &[
            [160.0, 7.0],
            [301.0, 11.0],
            [304.0, 505.0],
            [590.0, 507.0],
            [599.0, 498.0],
            [599.0, 387.0],
            [593.0, 378.0],
            [155.0, 376.0],
            [154.0, 11.0],
            [160.0, 7.0],
        ],
    },
    Line {
        number: 30,
        name: "Crosstown",
        colour: 0x7a_54b0,
        buses: 3,
        stops: &[
            stop("Ibis Avenue", [244.4, -13.6], [244.4, -7.475], WEST, PULL, "West Coral Gate"),
            stop("Meridian West", [-91.0, -13.6], [-91.0, -7.475], WEST, PULL, "West Coral Gate"),
            stop("West Coral Gate", [-436.0, -13.6], [-436.0, -7.475], WEST, PULL, "Ibis Avenue"),
            stop("West Coral Gate", [-436.0, 13.6], [-436.0, 7.475], EAST, PULL, "Ibis Avenue"),
            stop("Meridian West", [-91.0, 13.6], [-91.0, 7.475], EAST, PULL, "Ibis Avenue"),
            stop("Ibis Avenue", [244.4, 13.6], [244.4, 7.475], EAST, PULL, "West Coral Gate"),
        ],
        drawn: &[
            [266.0, -7.0],
            [-583.0, -7.0],
            [-596.0, -4.0],
            [-599.0, 101.0],
            [-590.0, 110.0],
            [-404.0, 111.0],
            [-401.0, 206.0],
            [-407.0, 210.0],
            [-593.0, 210.0],
            [-596.0, 117.0],
            [-596.0, 7.0],
            [441.0, 7.0],
            [447.0, 13.0],
            [447.0, 122.0],
            [442.0, 128.0],
            [306.0, 127.0],
            [305.0, 9.0],
            [299.0, -7.0],
            [266.0, -7.0],
        ],
    },
];

/// One stop of one line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub line: usize,
    pub stop: usize,
}
impl Place {
    pub fn stop(&self) -> &'static Stop {
        &LINES[self.line].stops[self.stop]
    }
    pub fn all() -> impl Iterator<Item = Place> {
        (0..LINES.len()).flat_map(|line| (0..LINES[line].stops.len()).map(move |stop| Place { line, stop }))
    }
    /// The stop nearest to `p` and how far it is.
    pub fn nearest(p: Vec2) -> (Place, f32) {
        Self::all()
            .map(|q| (q, q.stop().shelter.distance(p)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((Place { line: 0, stop: 0 }, f32::INFINITY))
    }
    /// All lines that halt where this one does.
    pub fn shared(self) -> impl Iterator<Item = Place> {
        Self::all().filter(move |q| q.stop().shelter == self.stop().shelter)
    }
}
impl Stop {
    /// Where the `n`th in the queue stands: between the shelter and the stop's pole.
    pub fn queue(&self, n: usize) -> Vec2 {
        self.shelter + self.way * (4.4 - 0.9 * n as f32) - right(yaw_of(self.way)) * 0.25
    }
    /// A clear place on the pavement for somebody who gets off: before the shelter, out of the way of the queue.
    pub fn off(&self, n: usize) -> Vec2 {
        self.shelter - self.way * (3.4 + 0.9 * n as f32)
    }
}

/// The loops of all lines through the city's own lanes.
pub fn routes(roads: &Roads) -> Result<Vec<Route>, String> {
    let halt = |s: &Stop| Halt { at: s.lane + s.way * AXLE, way: s.way, pull: s.pull };
    LINES
        .iter()
        .map(|l| roads.route(&l.stops.iter().map(halt).collect::<Vec<_>>()).map_err(|e| format!("line {}: {e}", l.number)))
        .collect()
}

/// What a line shows at a stop: "10 LAKE ROAD".
pub fn sign(line: usize, toward: &str) -> String {
    format!("{} {}", LINES[line].number, toward.to_uppercase())
}

/// The money in a bus's fare box.
pub fn takings(seed: u32) -> i64 {
    30 + (chance(seed, 91) * 61.0) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelters_are_at_the_right_hand_of_their_lanes() {
        for p in Place::all() {
            let (s, r) = (p.stop(), right(yaw_of(p.stop().way)));
            let to = s.shelter - s.lane;
            assert!((5.0..6.5).contains(&to.dot(r)) && to.dot(s.way).abs() < 0.1, "{} {to}", s.name);
            assert!(LINES[p.line].stops.iter().any(|q| q.name == s.toward), "{} is on the line", s.toward);
        }
        assert_eq!(Place { line: 1, stop: 0 }.shared().map(|p| LINES[p.line].number).collect::<Vec<_>>(), [20, 30]);
    }

    #[test]
    fn the_queue_and_those_who_get_off_have_their_own_places() {
        let s = Place::nearest(Vec2::new(-90.0, 13.0)).0.stop();
        assert_eq!(s.name, "Meridian West");
        assert!(s.queue(0).distance(s.queue(1)) > 0.8 && s.queue(1).distance(s.shelter) > 3.0);
        assert!(s.off(0).distance(s.queue(1)) > 6.0);
        assert!((30..=90).contains(&takings(5)));
    }

    #[test]
    fn maps_show_closed_loops() {
        for l in &LINES {
            assert_eq!(l.drawn[0], l.drawn[l.drawn.len() - 1], "{}", l.name);
            for s in l.stops {
                let near = l
                    .drawn
                    .windows(2)
                    .map(|w| crate::path::Path::new([w[0].into(), w[1].into()]).beside(s.lane, 0.0, f32::MAX).off)
                    .fold(f32::MAX, f32::min);
                assert!(near < 8.0, "{} {near}", s.name);
            }
        }
    }
}
