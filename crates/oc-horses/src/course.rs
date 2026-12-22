//! What one does on a horse here: a race of two laps against three riders, the jumping course against the clock, the ride to the view.
//! Plain rules; the game brings the places and says what comes of it.

use crate::{
    ahead, flat,
    mind::toward,
    places::{ARENA, CLIMB, CLIMB_AT, COURSE_START, FENCE_HALF, FENCES, LAP, LOOKOUT, TRACK_HALF, TRAIL, TRAILHEAD, on_track, track_at},
    ride::{Gait, Horse, Reins},
};
use glam::{Vec2, Vec3};

pub const LAPS: f32 = 2.0;
/// Everybody in the race; the player is the first.
pub const FIELD: usize = 4;
pub const RACE_ENTRY: i64 = 50;
/// For the first three places. The full purse is paid once a day; see [`paid`] for what comes after that.
pub const PURSE: [i64; 3] = [220, 100, 50];
pub const COURSE_ENTRY: i64 = 20;
/// Seconds and dollars, the best first.
pub const PRIZES: [(f32, i64); 3] = [(62.0, 140), (76.0, 70), (100.0, 30)];
/// What a rail on the ground costs, in seconds.
pub const FAULT: f32 = 4.0;
/// Races are ridden between these hours.
pub const RACING: [f32; 2] = [7.0, 20.0];

/// Whoever comes again on the same day gets a third, and never more than they paid to take part: nobody lives on it.
pub fn paid(purse: i64, again: bool, entry: i64) -> i64 {
    if again { (purse / 3 / 5 * 5).min(entry) } else { purse }
}

/// What the game has to tell or do.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// In big letters.
    Big(String),
    Line(String),
    Bell,
    /// Over: the place in the race, from 1, and the time.
    Raced(usize, f32),
    /// Over: the time with its faults, and how many rails fell.
    Jumped(f32, u32),
    /// Up at the bench.
    Lookout,
    Trailed,
    Stopped(&'static str),
}

pub fn time(seconds: f32) -> String {
    let s = seconds.max(0.0);
    format!("{}:{:04.1}", (s / 60.0) as u32, s % 60.0)
}
pub fn place(n: usize) -> &'static str {
    ["1ST", "2ND", "3RD", "4TH"][n.clamp(1, 4) - 1]
}

// ---- the race -----------------------------------------------------------------------------------------------------------

/// Where each starts: behind the line, side by side. The player has the inner rail.
pub fn grid(i: usize) -> (Vec2, f32) {
    on_track(LAP - 3.0 - 1.2 * i as f32, -3.9 + 2.6 * i as f32)
}

/// How far somebody has come. Only who keeps to the track gets on.
#[derive(Clone, Copy, Debug)]
pub struct Runner {
    /// From the line, in metres; a little below 0 at the start.
    pub gone: f32,
    pub done: Option<f32>,
    /// How far outside the middle it runs, and how it shares out its strength.
    lane: f32,
    keeps: f32,
    bursts: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// They ride to the line.
    Gathers(f32),
    Counts(f32),
    Runs(f32),
}

#[derive(Clone, Debug)]
pub struct Race {
    pub stage: Stage,
    pub field: [Runner; FIELD],
    /// The player has been off the track for so long.
    lost: f32,
}

impl Race {
    pub fn new() -> Race {
        let runner = |i: usize| Runner {
            gone: -3.0 - 1.2 * i as f32,
            done: None,
            lane: [-3.9, -2.4, 0.2, 2.6][i],
            // The first gives all at once, the others hold something back.
            keeps: [0.0, 0.05, 0.3, 0.45][i],
            bursts: true,
        };
        Race { stage: Stage::Gathers(0.0), field: [0, 1, 2, 3].map(runner), lost: 0.0 }
    }

    /// The player's place just now, from 1.
    pub fn place(&self) -> usize {
        let me = &self.field[0];
        1 + self.field[1..]
            .iter()
            .filter(|r| match (r.done, me.done) {
                (Some(a), Some(b)) => a < b,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => r.gone > me.gone,
            })
            .count()
    }
    pub fn lap(&self) -> u32 {
        (self.field[0].gone.max(0.0) / LAP) as u32 + 1
    }
    pub fn seconds(&self) -> f32 {
        if let Stage::Runs(t) = self.stage { t } else { 0.0 }
    }

    /// Reins for a rival, by its number in the field. Before the start they go to their places.
    pub fn reins(&mut self, i: usize, h: &Horse, ahead_free: f32) -> Reins {
        if !matches!(self.stage, Stage::Runs(_)) {
            let (at, yaw) = grid(i);
            if flat(h.at).distance(at) < 0.7 {
                return crate::mind::face(h, yaw);
            }
            // Round into the lane first, so that they come up to the line from behind.
            let (along, out) = track_at(flat(h.at));
            let lane = -3.9 + 2.6 * i as f32;
            let left = (LAP - 3.0 - 1.2 * i as f32 - along).rem_euclid(LAP);
            let to = if left < 7.0 || (out - lane).abs() < 0.4 && left < 12.0 { at } else { on_track(along + 7.0, lane).0 };
            return toward(h, to, if left > 14.0 { Gait::Canter } else { Gait::Walk }, to == at, None);
        }
        let r = &mut self.field[i];
        let (along, _) = track_at(flat(h.at));
        if r.done.is_some() {
            // Out of the way, to the outer side, and slowly on.
            return toward(h, on_track(along + 9.0, 3.6).0, Gait::Trot, false, None);
        }
        if h.breath < r.keeps.max(0.04) {
            r.bursts = false;
        } else if h.breath > r.keeps + 0.22 || LAPS * LAP - r.gone < 13.0 * h.breath * h.kind().breath {
            r.bursts = true;
        }
        let gait = if r.bursts { Gait::Gallop } else { Gait::Canter };
        // Round whoever is slower.
        let lane = if ahead_free < 6.0 { (r.lane + 2.6).min(TRACK_HALF - 1.6) } else { r.lane };
        toward(h, on_track(along + 7.0 + h.speed * 0.5, lane).0, gait, false, None)
    }

    /// One moment of `dt`. `at` is where all are, the player first; `ready` whether the rivals stand at the line.
    pub fn step(&mut self, at: [Vec2; FIELD], ready: bool, dt: f32, told: &mut Vec<Told>) {
        match &mut self.stage {
            Stage::Gathers(t) => {
                *t += dt;
                let (line, _) = grid(0);
                if ready && at[0].distance(line) < 4.0 {
                    self.stage = Stage::Counts(3.6);
                    told.push(Told::Line("STEADY NOW. ON GO, NOT BEFORE.".into()));
                } else if *t > 75.0 {
                    told.push(Told::Stopped("THE RACE WENT ON WITHOUT YOU"));
                }
            }
            Stage::Counts(t) => {
                let before = t.ceil();
                *t -= dt;
                if track_at(at[0]).0 < LAP / 2.0 && at[0].distance(grid(0).0) < 25.0 {
                    told.push(Told::Line("FALSE START. BACK BEHIND THE LINE.".into()));
                    self.stage = Stage::Gathers(0.0);
                } else if *t <= 0.0 {
                    self.stage = Stage::Runs(0.0);
                    told.extend([Told::Big("GO".into()), Told::Bell, Told::Line("THEY ARE OFF".into())]);
                } else if t.ceil() < before {
                    told.push(Told::Big(format!("{}", t.ceil())));
                }
            }
            Stage::Runs(t) => {
                *t += dt;
                let t = *t;
                for (r, p) in self.field.iter_mut().zip(at) {
                    let (along, out) = track_at(p);
                    let on = (along - r.gone + LAP / 2.0).rem_euclid(LAP) - LAP / 2.0;
                    // Nobody runs faster than this, and nobody gets on across the grass.
                    if out.abs() < TRACK_HALF + 1.5 && on.abs() < 25.0 {
                        r.gone += on.clamp(-20.0 * dt, 20.0 * dt);
                    }
                    if r.done.is_none() && r.gone >= LAPS * LAP {
                        r.done = Some(t);
                    }
                }
                let me = self.field[0];
                if let Some(time) = me.done {
                    told.push(Told::Raced(self.place(), time));
                    return;
                }
                let (along, out) = track_at(at[0]);
                let behind = (along - me.gone + LAP / 2.0).rem_euclid(LAP) - LAP / 2.0;
                let off = out.abs() > TRACK_HALF + 1.5 || behind.abs() > 25.0;
                let was = self.lost;
                self.lost = if off { self.lost + dt } else { 0.0 };
                if was < 2.0 && self.lost >= 2.0 {
                    told.push(Told::Line("BACK TO THE TRACK, WHERE YOU LEFT IT".into()));
                } else if self.lost > 20.0 {
                    told.push(Told::Stopped("OUT OF THE RACE"));
                } else if t > 260.0 {
                    told.push(Told::Stopped("THEY HAVE GONE HOME TO TEA"));
                }
            }
        }
    }

    /// Where the player has to go next.
    pub fn mark(&self) -> Vec2 {
        match self.stage {
            Stage::Runs(_) => {
                // The quarter posts, one after the other.
                let quarter = LAP / 4.0;
                let next = ((self.field[0].gone + 4.0) / quarter).floor() + 1.0;
                on_track(next * quarter, 0.0).0
            }
            _ => grid(0).0,
        }
    }
}
impl Default for Race {
    fn default() -> Race {
        Race::new()
    }
}

// ---- the jumping course -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct Course {
    /// The fence that comes next.
    pub next: usize,
    pub faults: u32,
    /// Runs from the line on.
    pub time: f32,
    pub started: bool,
    last: Option<Vec2>,
    out: f32,
}

impl Course {
    pub fn step(&mut self, at: Vec2, dt: f32, told: &mut Vec<Told>) {
        let before = self.last.replace(at).unwrap_or(at);
        self.out = if at.distance(at.clamp(ARENA.0, ARENA.1)) > 6.0 { self.out + dt } else { 0.0 };
        if self.out > 6.0 {
            told.push(Told::Stopped("THE COURSE IS THAT WAY. WAS."));
            return;
        }
        if !self.started {
            // Over the line, westward.
            if before.x >= COURSE_START.x && at.x < COURSE_START.x && (at.y - COURSE_START.y).abs() < 4.0 {
                self.started = true;
                told.push(Told::Bell);
            }
            return;
        }
        self.time += dt;
        if self.time > 240.0 {
            told.push(Told::Stopped("THE JUDGE HAS GONE HOME"));
            return;
        }
        let crossed = |i: usize| {
            let ((a, _), (b, aside)) = (FENCES[i].seen_from(before), FENCES[i].seen_from(at));
            a < 0.0 && b >= 0.0 && aside.abs() < FENCE_HALF
        };
        if crossed(self.next) {
            self.next += 1;
            if self.next == FENCES.len() {
                told.push(Told::Bell);
                told.push(Told::Jumped(self.time + self.faults as f32 * FAULT, self.faults));
            }
        } else if let Some(i) = (0..FENCES.len()).find(|i| *i != self.next && crossed(*i)) {
            told.push(Told::Line(format!("THAT WAS {}. YOU WANT {}.", i + 1, self.next + 1)));
        }
    }

    pub fn rail_fell(&mut self) {
        if self.started {
            self.faults += 1;
        }
    }

    pub fn mark(&self) -> Vec2 {
        if self.started { FENCES[self.next.min(FENCES.len() - 1)].at } else { COURSE_START }
    }
}

pub fn prize(time: f32) -> Option<(usize, i64)> {
    PRIZES.iter().position(|p| time <= p.0).map(|i| (i, PRIZES[i].1))
}

// ---- the trail ----------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct Trail {
    pub next: usize,
    pub time: f32,
}

/// The places one comes by: to the turning, up to the bench, and round the grounds back to the trailhead.
pub fn stops() -> Vec<Vec3> {
    let low = |p: &Vec2| Vec3::new(p.x, 0.0, p.y);
    let mut all: Vec<Vec3> = TRAIL[1..=CLIMB_AT].iter().map(low).collect();
    all.extend([low(&CLIMB[1]), LOOKOUT, low(&CLIMB[1])]);
    all.extend(TRAIL[CLIMB_AT + 1..].iter().map(low));
    all.push(TRAILHEAD);
    all
}

impl Trail {
    pub fn step(&mut self, at: Vec3, stops: &[Vec3], dt: f32, told: &mut Vec<Told>) {
        self.time += dt;
        let Some(&to) = stops.get(self.next) else { return };
        if at.distance(to) < if to == LOOKOUT { 3.5 } else { 8.0 } {
            self.next += 1;
            if to == LOOKOUT {
                told.push(Told::Lookout);
            } else if self.next == stops.len() {
                told.push(Told::Trailed);
            }
        } else if self.time > 1500.0 || at.distance(to) > 420.0 {
            told.push(Told::Stopped("THE TRAIL WILL STILL BE THERE TOMORROW"));
        }
    }
}

impl Event {
    /// What it cost, and gives back as long as it has not begun.
    pub fn owes(&self) -> Option<(i64, &'static str)> {
        match self {
            Event::Race(r) if !matches!(r.stage, Stage::Runs(_)) => Some((RACE_ENTRY, "RACE")),
            Event::Course(c) if !c.started => Some((COURSE_ENTRY, "JUMPING COURSE")),
            _ => None,
        }
    }
}

/// Whichever of them is on.
#[derive(Clone, Debug, Default)]
pub enum Event {
    #[default]
    None,
    Race(Race),
    Course(Course),
    Trail(Trail),
}

/// Whether somebody who rides looks at the start of a thing: near its place, and slowly.
pub fn at_start(h: &Horse) -> Option<Event> {
    let p = flat(h.at);
    if h.speed.abs() > 4.5 {
        return None;
    }
    let (along, out) = track_at(p);
    if out.abs() < TRACK_HALF && (along > LAP - 40.0 || along < 4.0) {
        Some(Event::Race(Race::new()))
    } else if p.distance(COURSE_START + Vec2::new(4.0, 0.0)) < 7.0 {
        Some(Event::Course(Course::default()))
    } else if p.distance(flat(TRAILHEAD)) < 7.0 {
        Some(Event::Trail(Trail::default()))
    } else {
        None
    }
}

/// Two bars of light beside a mark, for the drawing: where their feet are.
pub fn posts(mark: Vec2, way: f32, half: f32) -> [Vec2; 2] {
    let side = crate::left(ahead(way));
    [mark + side * half, mark - side * half]
}
