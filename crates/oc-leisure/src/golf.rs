//! Mini golf: six holes with banks, sand, a side slope, a mill and a bridge. The ball rolls by simple rules in steps of its own, so
//! that the same stroke always ends at the same place.

use crate::{Charge, Keys, ahead};
use glam::Vec2;
use std::sync::LazyLock;

/// The course's north-west corner in the city.
pub const COURSE: Vec2 = Vec2::new(30.0, 24.0);
pub const BALL: f32 = 0.06;
/// The boards round a hole: how thick, and how high over the felt.
pub const BOARD: (f32, f32) = (0.15, 0.13);
pub const CUP: f32 = 0.15;
/// Faster than this it rolls over the cup.
const CUP_SPEED: f32 = 2.7;
/// After so many strokes the ball is picked up.
pub const MOST: u8 = 7;
pub const RISE: f32 = 1.25;
const FASTEST: f32 = 7.2;
const FELT: f32 = 1.15;
const SAND: f32 = 5.5;
const KEEP: f32 = 0.74;
const STEP: f32 = 1.0 / 240.0;
/// Seconds the mill needs for a quarter turn, which brings the next sail down.
pub const QUARTER: f32 = 2.6;
/// The part of a quarter turn in which a sail is in the way.
const SHUT: f32 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub low: Vec2,
    pub high: Vec2,
}
impl Rect {
    pub fn holds(&self, p: Vec2) -> bool {
        p.x >= self.low.x && p.x <= self.high.x && p.y >= self.low.y && p.y <= self.high.y
    }
    pub fn middle(&self) -> Vec2 {
        (self.low + self.high) / 2.0
    }
    pub fn size(&self) -> Vec2 {
        self.high - self.low
    }
}

/// Something the ball bounces off. `half` lies along the box's own axes, turned by `yaw` as everywhere in the city.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub centre: Vec2,
    pub half: Vec2,
    pub yaw: f32,
}
impl Wall {
    /// The way out of it for a ball, and how far.
    fn push(&self, p: Vec2) -> Option<(Vec2, f32)> {
        let (s, c) = self.yaw.sin_cos();
        let (x, z) = (Vec2::new(c, -s), Vec2::new(s, c));
        let d = p - self.centre;
        let own = Vec2::new(d.dot(x), d.dot(z));
        let off = own - own.clamp(-self.half, self.half);
        let far = off.length();
        let (n, deep) = if far > 1e-5 {
            if far >= BALL {
                return None;
            }
            (off / far, BALL - far)
        } else {
            let gap = self.half - own.abs();
            if gap.x < gap.y { (Vec2::new(own.x.signum(), 0.0), gap.x + BALL) } else { (Vec2::new(0.0, own.y.signum()), gap.y + BALL) }
        };
        Some((x * n.x + z * n.y, deep))
    }
}

pub struct Hole {
    pub name: &'static str,
    /// What the player should know.
    pub word: &'static str,
    pub par: u8,
    pub tee: Vec2,
    pub cup: Vec2,
    pub floors: Vec<Rect>,
    pub walls: Vec<Wall>,
    /// The first of the walls that are no border: core draws those higher.
    pub blocks: usize,
    pub sand: Vec<Rect>,
    pub water: Vec<Rect>,
    /// Where the felt leans, and how it pulls.
    pub lean: Option<(Rect, Vec2)>,
    /// The mill's door, shut while a sail is down.
    pub door: Option<Wall>,
}
impl Hole {
    fn ground(&self, p: Vec2) -> (f32, Vec2) {
        let drag = if self.sand.iter().any(|r| r.holds(p)) { SAND } else { FELT };
        (drag, self.lean.filter(|l| l.0.holds(p)).map_or(Vec2::ZERO, |l| l.1))
    }
}

/// The boards round floors that touch: every edge that has no floor on its other side.
pub fn borders(floors: &[Rect]) -> Vec<Wall> {
    let mut out = Vec::new();
    let inside = |p: Vec2| floors.iter().any(|r| r.holds(p));
    for r in floors {
        for side in 0..4 {
            let upright = side < 2;
            let (edge, out_way) = [(r.high.x, 1.0), (r.low.x, -1.0), (r.high.y, 1.0), (r.low.y, -1.0)][side];
            let (from, to) = if upright { (r.low.y, r.high.y) } else { (r.low.x, r.high.x) };
            let point = |along: f32, off: f32| {
                let across = edge + out_way * off;
                if upright { Vec2::new(across, along) } else { Vec2::new(along, across) }
            };
            let mut cuts = vec![from, to];
            let ends = floors.iter().flat_map(|o| if upright { [o.low.y, o.high.y] } else { [o.low.x, o.high.x] });
            cuts.extend(ends.filter(|v| *v > from && *v < to));
            cuts.sort_by(f32::total_cmp);
            for pair in cuts.windows(2) {
                let (mut a, mut b) = (pair[0], pair[1]);
                if b - a < 1e-3 || inside(point((a + b) / 2.0, 0.01)) {
                    continue;
                }
                // An outer corner is closed; at an inner one the other floor begins.
                let half = BOARD.0 / 2.0;
                if a == from && !inside(point(a - half, half)) {
                    a -= BOARD.0;
                }
                if b == to && !inside(point(b + half, half)) {
                    b += BOARD.0;
                }
                let long = (b - a) / 2.0;
                let half = if upright { Vec2::new(half, long) } else { Vec2::new(long, half) };
                out.push(Wall { centre: point((a + b) / 2.0, BOARD.0 / 2.0), half, yaw: 0.0 });
            }
        }
    }
    out
}

type Four = (f32, f32, f32, f32);

/// All six, in the city's own metres.
pub static HOLES: LazyLock<Vec<Hole>> = LazyLock::new(|| {
    let hole = |corner: (f32, f32),
                (name, word, par): (&'static str, &'static str, u8),
                tee: (f32, f32),
                cup: (f32, f32),
                floors: &[Four],
                blocks: &[(Four, f32)],
                sand: &[Four],
                water: &[Four]| {
        let from = COURSE + Vec2::from(corner);
        let rect = |r: &Four| Rect { low: from + Vec2::new(r.0, r.1), high: from + Vec2::new(r.2, r.3) };
        let floors: Vec<Rect> = floors.iter().map(rect).collect();
        let mut walls = borders(&floors);
        let first = walls.len();
        walls.extend(blocks.iter().map(|(r, yaw)| {
            let r = rect(r);
            Wall { centre: r.middle(), half: r.size() / 2.0, yaw: *yaw }
        }));
        Hole {
            name,
            word,
            par,
            tee: from + Vec2::from(tee),
            cup: from + Vec2::from(cup),
            floors,
            walls,
            blocks: first,
            sand: sand.iter().map(rect).collect(),
            water: water.iter().map(rect).collect(),
            lean: None,
            door: None,
        }
    };
    let turned = std::f32::consts::FRAC_PI_4;
    let mut all = vec![
        hole(
            (0.0, 22.0),
            ("Good Morning", "A block stands in the way. Go past it, or off the boards.", 2),
            (6.0, 12.0),
            (6.0, 2.2),
            &[(4.6, 1.0, 7.4, 13.0)],
            &[((5.5, 6.8, 6.5, 7.2), 0.0)],
            &[],
            &[],
        ),
        hole(
            (14.0, 22.0),
            ("The Elbow", "The slanting board in the corner sends the ball round.", 2),
            (2.5, 12.0),
            (10.0, 2.0),
            &[(1.0, 1.0, 4.0, 13.0), (4.0, 1.0, 11.0, 4.0)],
            &[((0.5, 2.1, 3.9, 2.3), turned)],
            &[],
            &[],
        ),
        hole(
            (28.0, 22.0),
            ("Dry Dock", "Sand stops a ball. There is a way round both pits.", 3),
            (6.0, 12.0),
            (4.2, 2.0),
            &[(3.0, 1.0, 9.0, 13.0)],
            &[],
            &[(3.0, 6.0, 6.6, 8.4), (5.6, 3.4, 9.0, 4.8)],
            &[],
        ),
        hole(
            (28.0, 1.0),
            ("Side Wind", "The light felt leans to the right. Aim against it.", 3),
            (4.8, 13.0),
            (5.0, 2.2),
            &[(3.5, 1.0, 8.5, 14.0)],
            &[],
            &[],
            &[],
        ),
        hole(
            (14.0, 1.0),
            ("The Mill", "Through the door between two sails.", 2),
            (6.0, 13.0),
            (5.2, 2.4),
            &[(4.0, 1.0, 8.0, 14.0)],
            &[((4.0, 6.4, 5.5, 8.0), 0.0), ((6.5, 6.4, 8.0, 8.0), 0.0)],
            &[],
            &[],
        ),
        hole(
            (0.0, 1.0),
            ("Harbour Bridge", "Over the bridge. Water costs a stroke.", 3),
            (4.5, 13.0),
            (7.6, 2.2),
            &[(3.0, 1.0, 9.0, 14.0)],
            &[],
            &[],
            &[(3.0, 5.0, 5.3, 8.0), (6.7, 5.0, 9.0, 8.0)],
        ),
    ];
    let floor = all[3].floors[0];
    let part = Rect { low: Vec2::new(floor.low.x, floor.low.y + 3.0), high: Vec2::new(floor.high.x, floor.low.y + 9.0) };
    // To the right for somebody who plays north.
    all[3].lean = Some((part, Vec2::new(0.75, 0.0)));
    let (left, right) = (all[4].walls[all[4].blocks], all[4].walls[all[4].blocks + 1]);
    let front = left.centre.y + left.half.y - 0.1;
    let middle = Vec2::new((left.centre.x + right.centre.x) / 2.0, front);
    all[4].door = Some(Wall { centre: middle, half: Vec2::new(0.5, 0.08), yaw: 0.0 });
    all
});

pub fn par() -> u32 {
    HOLES.iter().map(|h| h.par as u32).sum()
}

/// How far the mill's sails have turned; at every quarter turn one hangs straight down.
pub fn sails(seconds: f64) -> f32 {
    ((seconds / QUARTER as f64) % 4.0) as f32 * std::f32::consts::FRAC_PI_2
}
/// A sail is before the door.
pub fn is_shut(seconds: f64) -> bool {
    let part = ((seconds / QUARTER as f64) % 1.0) as f32;
    !(SHUT / 2.0..1.0 - SHUT / 2.0).contains(&part)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Struck(f32),
    /// Off a board, with this speed into it.
    Knock(Vec2, f32),
    Splash(Vec2),
    /// In after so many strokes, on a hole of this par.
    Sunk(u8, u8),
    PickedUp,
    /// The next hole begins.
    Next(usize),
    Over(u32),
}

#[derive(Clone, Debug)]
pub struct Golf {
    pub hole: usize,
    pub ball: Vec2,
    pub velocity: Vec2,
    pub strokes: u8,
    /// Strokes of the holes played.
    pub card: Vec<u8>,
    pub charge: Charge,
    /// Seconds since the ball went in or was picked up.
    pub done: Option<f32>,
    pub over: bool,
    last: Vec2,
    rest: f32,
}
impl Default for Golf {
    fn default() -> Self {
        Golf::at(0)
    }
}

impl Golf {
    pub fn at(hole: usize) -> Golf {
        let tee = HOLES[hole].tee;
        Golf {
            hole,
            ball: tee,
            velocity: Vec2::ZERO,
            strokes: 0,
            card: Vec::new(),
            charge: Charge::default(),
            done: None,
            over: false,
            last: tee,
            rest: 0.0,
        }
    }
    pub fn rolls(&self) -> bool {
        self.velocity != Vec2::ZERO
    }
    /// Strokes over or under par so far, with the holes played.
    pub fn against_par(&self) -> i32 {
        self.card.iter().zip(HOLES.iter()).map(|(s, h)| *s as i32 - h.par as i32).sum()
    }
    pub fn total(&self) -> u32 {
        self.card.iter().map(|s| *s as u32).sum()
    }

    fn finish(&mut self) {
        self.velocity = Vec2::ZERO;
        self.card.push(self.strokes);
        self.done = Some(0.0);
    }

    /// `ready` is that the player has got to the ball; `seconds` turns the mill.
    pub fn step(&mut self, keys: &Keys, ready: bool, seconds: f64, dt: f32, news: &mut Vec<News>) {
        if self.over {
            return;
        }
        if let Some(t) = &mut self.done {
            *t += dt;
            if *t < 1.8 {
                return;
            }
            if self.hole + 1 == HOLES.len() {
                self.over = true;
                news.push(News::Over(self.total()));
            } else {
                *self = Golf { card: std::mem::take(&mut self.card), ..Golf::at(self.hole + 1) };
                news.push(News::Next(self.hole));
            }
            return;
        }
        if !self.rolls() {
            if ready && let Some(power) = self.charge.step(keys, RISE, dt) {
                self.last = self.ball;
                self.strokes += 1;
                self.rest = 0.0;
                self.velocity = ahead(keys.aim) * (0.25 + (FASTEST - 0.25) * power.powf(1.4));
                news.push(News::Struck(power));
            }
            return;
        }
        self.rest += dt;
        while self.rest >= STEP && self.rolls() {
            self.rest -= STEP;
            // Where the mill stood when this part of the frame passed.
            self.roll(seconds - self.rest as f64, news);
        }
        if !self.rolls() && self.done.is_none() && self.strokes >= MOST {
            news.push(News::PickedUp);
            self.finish();
        }
    }

    fn roll(&mut self, seconds: f64, news: &mut Vec<News>) {
        let hole = &HOLES[self.hole];
        let (drag, lean) = hole.ground(self.ball);
        self.velocity += lean * STEP;
        let speed = self.velocity.length();
        if speed <= drag * STEP {
            self.velocity = Vec2::ZERO;
            return;
        }
        self.velocity *= (speed - drag * STEP) / speed;
        self.ball += self.velocity * STEP;
        let door = hole.door.as_ref().filter(|_| is_shut(seconds));
        for w in hole.walls.iter().chain(door) {
            if let Some((n, deep)) = w.push(self.ball) {
                self.ball += n * deep;
                let into = self.velocity.dot(n);
                if into < 0.0 {
                    self.velocity -= n * into * (1.0 + KEEP);
                    if into < -0.25 {
                        news.push(News::Knock(self.ball, -into));
                    }
                }
            }
        }
        if hole.water.iter().any(|r| r.holds(self.ball)) {
            news.push(News::Splash(self.ball));
            self.strokes = (self.strokes + 1).min(MOST);
            (self.ball, self.velocity) = (self.last, Vec2::ZERO);
        } else if self.ball.distance(hole.cup) < CUP && self.velocity.length() < CUP_SPEED {
            self.ball = hole.cup;
            news.push(News::Sunk(self.strokes, hole.par));
            self.finish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yaw_of;

    const DT: f32 = 1.0 / 60.0;

    /// One stroke of this strength on a hole, until the ball lies still.
    fn stroke(game: &mut Golf, way: Vec2, power: f32, seconds: f64) -> Vec<News> {
        let mut news = Vec::new();
        game.strokes += 1;
        game.last = game.ball;
        game.velocity = way.normalize() * (0.25 + (FASTEST - 0.25) * power.powf(1.4));
        for i in 0..60 * 30 {
            game.step(&Keys::default(), true, seconds + i as f64 * DT as f64, DT, &mut news);
            assert!(HOLES[game.hole].floors.iter().any(|r| r.holds(game.ball)), "{:?} left hole {}", game.ball, game.hole + 1);
            if !game.rolls() {
                return news;
            }
        }
        panic!("it rolls for ever");
    }

    #[test]
    fn the_boards_close_every_hole() {
        for (i, h) in HOLES.iter().enumerate() {
            assert!(h.floors.iter().any(|r| r.holds(h.tee)) && h.floors.iter().any(|r| r.holds(h.cup)), "{}", h.name);
            for k in 0..24 {
                let mut game = Golf::at(i);
                stroke(&mut game, ahead(k as f32 * 0.2618 + 0.01), 1.0, 0.0);
            }
        }
        assert_eq!(HOLES.len(), 6);
        assert_eq!(par(), 15);
        for h in HOLES.iter() {
            for w in borders(&h.floors) {
                for f in &h.floors {
                    let over = (w.centre + w.half).min(f.high) - (w.centre - w.half).max(f.low);
                    assert!(over.min_element() < 1e-3, "{w:?} in {f:?} of {}", h.name);
                }
            }
        }
    }

    #[test]
    fn a_soft_ball_drops_and_a_hard_one_rolls_over() {
        for (speed, falls) in [(1.5, true), (6.0, false)] {
            let mut game = Golf::at(0);
            game.ball = HOLES[0].cup + Vec2::new(0.0, 0.8);
            (game.strokes, game.velocity) = (1, Vec2::new(0.0, -speed));
            let mut news = Vec::new();
            for _ in 0..45 {
                game.step(&Keys::default(), true, 0.0, DT, &mut news);
            }
            assert_eq!(news.iter().any(|n| matches!(n, News::Sunk(1, 2))), falls, "at {speed} m/s");
        }
    }

    #[test]
    fn water_sand_and_slope_do_their_work() {
        let mut game = Golf::at(5);
        let tee = game.ball;
        let news = stroke(&mut game, Vec2::new(0.0, -1.0), 0.9, 0.0);
        assert!(news.iter().any(|n| matches!(n, News::Splash(_))));
        assert_eq!((game.ball, game.strokes), (tee, 2));
        let mut game = Golf::at(2);
        game.ball = HOLES[2].tee + Vec2::new(-1.5, 0.0);
        stroke(&mut game, Vec2::new(0.0, -1.0), 0.8, 0.0);
        assert!(HOLES[2].sand[0].holds(game.ball), "{:?}", game.ball);
        let mut game = Golf::at(3);
        let from = game.ball.x;
        stroke(&mut game, Vec2::new(0.0, -1.0), 0.62, 0.0);
        assert!(game.ball.x > from + 0.3, "{} from {from}", game.ball.x);
    }

    #[test]
    fn the_mill_lets_a_ball_through_between_two_sails() {
        let through = |seconds: f64| {
            let mut game = Golf::at(4);
            stroke(&mut game, Vec2::new(0.0, -1.0), 0.75, seconds);
            game.ball.y < HOLES[4].walls[HOLES[4].blocks].centre.y
        };
        let passed: Vec<bool> = (0..13).map(|i| through(i as f64 * 0.2)).collect();
        assert!(passed.iter().filter(|p| **p).count() >= 4, "{passed:?}");
        assert!(passed.iter().filter(|p| !**p).count() >= 3, "{passed:?}");
        assert!(is_shut(0.0) && !is_shut(QUARTER as f64 / 2.0) && is_shut(QUARTER as f64 * 3.0));
    }

    #[test]
    fn a_whole_round_ends_with_its_card() {
        let mut game = Golf::default();
        let mut news = Vec::new();
        let mut before = false;
        for i in 0..60 * 1200 {
            if game.over {
                break;
            }
            // Straight at the cup, softly: it needs many strokes, but never hangs.
            let aim = yaw_of(HOLES[game.hole].cup - game.ball);
            let main = !game.rolls() && game.done.is_none() && (!game.charge.on() || game.charge.power() < 0.55);
            game.step(&Keys { main, main_now: main && !before, aim, ..Default::default() }, true, i as f64 * DT as f64, DT, &mut news);
            before = main;
        }
        assert!(game.over && game.card.len() == 6);
        assert!(game.card.iter().all(|s| (1..=MOST).contains(s)), "{:?}", game.card);
        assert_eq!(news.last(), Some(&News::Over(game.total())));
        assert_eq!(game.against_par(), game.total() as i32 - par() as i32);
    }
}
