//! A scene from the first word to the end. It sees the street through [`Scene`] and answers with what everybody does, what the hint
//! line says, and what happens once ([`Order`]). The scenes themselves are in `plays`.

use crate::{
    dice::Dice,
    memory::{Feeling, Known},
    place::Spot,
    plays,
    set::{self, Brick, CARS, PEOPLE, Set},
    tale::Tale,
    ways::Ways,
};
use glam::Vec2;

// ---- what a scene sees --------------------------------------------------------------------------------------------------

/// What the city knows and we do not. Everything works without it, only poorer.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Lay {
    /// The player's own mark on the map.
    pub marker: Option<Vec2>,
    pub workshops: Vec<Vec2>,
    /// Seconds until the ferry next leaves each of [`crate::place::QUAYS`], and how long its round takes; 0 when it does not run.
    pub leaves: [f32; 2],
    pub round: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Press {
    #[default]
    None,
    Tap,
    /// Kept down for a while.
    Hold,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    /// On wheels, and not a boat or a plane.
    pub wheels: bool,
    /// The player sits at the wheel.
    pub drives: bool,
    /// A seat for a guest.
    pub free: Option<u8>,
    /// Which of the scene's own cars it is.
    pub ours: Option<usize>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Hero {
    pub at: Vec2,
    pub yaw: f32,
    /// Of the feet or of the car.
    pub speed: f32,
    pub ride: Option<Ride>,
    pub cash: i64,
    /// Whom of the scene's people the player aims a gun at.
    pub aims: Option<usize>,
    pub armed: bool,
    pub press: Press,
    /// The key is down now.
    pub holding: bool,
    pub stars: u8,
    /// Hard knocks the player's car has had since the scene began.
    pub knocks: u32,
}
impl Hero {
    pub fn on_foot(&self) -> bool {
        self.ride.is_none()
    }
    /// At the wheel of something with wheels.
    pub fn drives(&self) -> bool {
        self.ride.is_some_and(|r| r.wheels && r.drives)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seat {
    #[default]
    None,
    /// In the player's car.
    Guest,
    /// In one of the scene's cars, that the player does not drive.
    Own(usize, u8),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    pub there: bool,
    /// Was there, and is no more.
    pub gone: bool,
    pub at: Vec2,
    pub yaw: f32,
    pub dead: bool,
    /// On the ground, for now or for good.
    pub down: bool,
    /// How often the player has hurt them.
    pub hits: u32,
    pub seat: Seat,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct CarSeen {
    pub there: bool,
    pub gone: bool,
    pub at: Vec2,
    pub yaw: f32,
    pub speed: f32,
    /// 1 new, 0 a wreck.
    pub shape: f32,
    /// The player sits in it.
    pub hero: bool,
    /// They do, and somebody else drives.
    pub guest: bool,
    /// Metres left of the line it drives.
    pub left: f32,
}
pub struct Scene<'a> {
    pub now: f64,
    pub dt: f32,
    pub hero: Hero,
    pub people: &'a [Seen],
    pub cars: &'a [CarSeen],
    pub ways: &'a Ways,
    pub lay: &'a Lay,
}
impl Scene<'_> {
    pub fn person(&self, i: usize) -> Seen {
        self.people.get(i).copied().unwrap_or_default()
    }
    pub fn car(&self, i: usize) -> CarSeen {
        self.cars.get(i).copied().unwrap_or_default()
    }
    /// How far the player is from somebody.
    pub fn off(&self, i: usize) -> f32 {
        self.person(i).at.distance(self.hero.at)
    }
    /// On foot and that near to somebody.
    pub fn close(&self, i: usize, reach: f32) -> bool {
        self.hero.on_foot() && self.off(i) < reach
    }
    /// Nobody to talk to or to fight any more.
    pub fn out(&self, i: usize) -> bool {
        let p = self.person(i);
        p.dead || p.down || p.gone
    }
}

// ---- what a scene wants -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    #[default]
    Plain,
    Talk,
    Phone,
    HandsUp,
    /// Low, with the head down: afraid, or busy with a lock.
    Cower,
    Guitar,
}
/// What somebody does until told otherwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Stand {
        face: Vec2,
        pose: Pose,
    },
    Go {
        to: Vec2,
        speed: f32,
    },
    /// After the player. With `sway` not in a straight line.
    Follow {
        gap: f32,
        speed: f32,
        sway: bool,
    },
    /// From the player, wherever there is room.
    Flee {
        speed: f32,
    },
    /// Against the player, 0 to 1.
    Fight {
        skill: f32,
    },
    /// Against another of the scene.
    Brawl {
        with: usize,
    },
    /// Into the player's car.
    Ride,
    Sit {
        car: usize,
        seat: u8,
    },
    /// Goes on with their day, and out of the scene.
    Leave,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Drives {
    /// Stands with the brake on.
    #[default]
    Rest,
    /// The same with the warning lights.
    Hazard,
    /// The alarm: horn and lights.
    Howl,
    /// Pushed from behind.
    Pushed,
    /// Along [`Show::line`].
    Line { pace: f32, stop: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Hero,
    One(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    Robbery,
    CarTheft,
    Burglary,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Say {
        who: Who,
        text: String,
        seconds: f32,
    },
    Pay {
        amount: i64,
        why: &'static str,
    },
    Notice(String),
    /// A name of the sound table, at a place.
    Sound(&'static str, Vec2),
    Crime {
        wrong: Wrong,
        by: Who,
        victim: Option<usize>,
    },
    /// Everything that lies about, anew.
    Loose(Vec<Brick>),
    /// Somebody rang the police and gave a description of the player.
    Report,
    /// The player gets into one of our cars, beside or behind its driver.
    Board {
        car: usize,
        seat: u8,
    },
    /// The player gets out.
    Alight,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// Somebody who may want something.
    Someone,
    Goal,
    Foe,
}
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub how: &'static str,
    /// Who will remember the player.
    pub from: Option<(usize, Feeling)>,
    /// The next one comes soon.
    pub tip: bool,
}

pub const HERO: usize = usize::MAX;
/// Who says what, one after the other. [`HERO`] is the player.
pub type Lines = &'static [(usize, &'static str)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    Open,
    Ask,
    Work,
    Chase,
    Carry,
    Ride,
    Fight,
    Race,
    Round,
    Wait,
}

/// The longest that any scene lasts, or twice that when the player is in the middle of something, and how long one waits for a
/// player who does not come.
const LONGEST: f64 = 420.0;
const UNSEEN: f64 = 100.0;
/// Farther than this the player has gone somewhere else. A car often has to drive away first to get round to a place.
const LOST: f32 = 210.0;
const LOST_BY_CAR: f32 = 320.0;
/// Words carry so far.
const EAR: f32 = 34.0;

pub struct Show {
    pub tale: Tale,
    pub spot: Spot,
    pub set: Set,
    pub old: Option<Known>,
    /// How often this tale has been played through; stakes go up.
    pub times: u32,
    pub dice: Dice,
    pub beat: Beat,
    pub since: f64,
    began: f64,
    /// The player was near it.
    pub met: bool,
    pub does: [Does; PEOPLE],
    pub drives: [Drives; CARS],
    /// The road for the first car, and how many it has had.
    pub line: Vec<Vec2>,
    pub lines: u32,
    pub goal: Option<Vec2>,
    /// Whatever a scene has to count.
    pub count: u32,
    pub clock: f32,
    pub sum: i64,
    pub flag: bool,
    /// Hard knocks since a guest got in who minds each of them.
    pub bumps: u32,
    /// How far a job of the hands has come, in seconds.
    pub work: f32,
    /// Where each of the three cups stands, and which two change places.
    pub places: [usize; 3],
    pub pair: (usize, usize),
    /// Where the player stood when a race was counted down.
    pub line_up: Vec2,

    pub tap: Option<String>,
    pub hold: Option<String>,
    /// What is offered here can be done anywhere: any other hint goes first.
    pub aside: bool,
    pub mark: Option<(Vec2, Sign)>,
    pub out: Vec<Order>,
    pub end: Option<End>,

    talk: Lines,
    said: usize,
    next: f64,
    hits: [u32; PEOPLE],
    aimed: Option<(usize, f32)>,
}

/// How long a line takes to read.
pub fn reading(text: &str) -> f32 {
    (1.2 + text.len() as f32 * 0.052).min(6.0)
}

impl Show {
    pub fn new(tale: Tale, spot: Spot, set: Set, old: Option<Known>, times: u32, seed: u64, now: f64) -> Show {
        let mut does = [Does::Leave; PEOPLE];
        for (d, p) in does.iter_mut().zip(&set.people) {
            *d = match p.sits {
                Some((car, seat)) => Does::Sit { car, seat },
                None => Does::Stand { face: p.at + crate::forward(p.yaw) * 5.0, pose: Pose::Plain },
            };
        }
        Show {
            tale,
            spot,
            goal: set.goal,
            set,
            old,
            times,
            dice: Dice(seed),
            beat: Beat::Open,
            since: now,
            began: now,
            // What lies on the player's back seat is with them from the start.
            met: tale == Tale::Bag,
            does,
            drives: [Drives::Rest; CARS],
            line: Vec::new(),
            lines: 0,
            count: 0,
            clock: 0.0,
            sum: 0,
            flag: false,
            bumps: 0,
            work: 0.0,
            places: [0, 1, 2],
            pair: (0, 1),
            line_up: Vec2::ZERO,
            tap: None,
            hold: None,
            aside: false,
            mark: None,
            out: Vec::new(),
            end: None,
            talk: &[],
            said: 0,
            next: 0.0,
            hits: [0; PEOPLE],
            aimed: None,
        }
    }

    /// Once a frame while it is on.
    pub fn step(&mut self, s: &Scene) {
        (self.tap, self.hold, self.mark, self.aside) = (None, None, None, false);
        if self.end.is_some() {
            return;
        }
        if !self.set.people.iter().enumerate().all(|(i, _)| s.person(i).there || s.person(i).gone) {
            // They are still being made.
            return;
        }
        self.speak(s);
        let near = (0..self.set.people.len()).map(|i| s.off(i)).fold(f32::INFINITY, f32::min);
        self.met |= near < 24.0;
        let lost = if s.hero.drives() { LOST_BY_CAR } else { LOST };
        let far = near > lost
            && s.cars.iter().all(|c| c.at.distance(s.hero.at) > lost)
            && !matches!(self.beat, Beat::Carry | Beat::Race)
            && self.tale != Tale::Bag;
        let busy = matches!(self.beat, Beat::Carry | Beat::Ride | Beat::Race | Beat::Chase | Beat::Fight);
        let longest = if busy { 2.0 * LONGEST } else { LONGEST };
        if s.now - self.began > longest || far || !self.met && s.now - self.began > UNSEEN {
            return self.finish("nobody came");
        }
        if self.wronged(s) {
            return;
        }
        plays::play(self, s);
    }

    /// Whoever has done nothing does not stay to be hurt.
    fn wronged(&mut self, s: &Scene) -> bool {
        self.aimed = s.hero.aims.map(|who| {
            let held = self.aimed.filter(|a| a.0 == who).map_or(0.0, |a| a.1);
            (who, held + s.dt)
        });
        for i in 0..self.set.people.len() {
            let (p, mild) = (s.person(i), self.set.people[i].mild);
            let hit = p.hits > self.hits[i];
            self.hits[i] = p.hits;
            if !mild {
                continue;
            }
            if p.dead || p.gone {
                self.scatter();
                self.finish("somebody died");
                return true;
            }
            if hit || self.aimed.is_some_and(|(who, held)| who == i && held > 0.5) {
                let text =
                    ["Help! Somebody! Anybody else!", "What did I ever do to you?", "I will remember that face!"][self.dice.below(3)];
                self.say(s, i, text);
                self.scatter();
                self.does[i] = Does::Flee { speed: 4.0 };
                let from = self.dice.chance(0.5).then_some((i, Feeling::Grudge));
                self.end = Some(End { how: "the player turned on them", from, tip: false });
                return true;
            }
        }
        false
    }

    /// A mission or something else came in between.
    pub fn call_off(&mut self) {
        if self.end.is_none() {
            self.scatter();
            self.finish("called off");
        }
    }
    fn scatter(&mut self) {
        self.does = [Does::Leave; PEOPLE];
    }

    // ---- for the plays ----

    pub fn to(&mut self, s: &Scene, beat: Beat) {
        (self.beat, self.since, self.clock) = (beat, s.now, 0.0);
    }
    /// Seconds in this beat.
    pub fn t(&self, s: &Scene) -> f32 {
        (s.now - self.since) as f32
    }
    pub fn finish(&mut self, how: &'static str) {
        self.end = Some(End { how, from: None, tip: false });
    }
    /// Over, and somebody will come back for it.
    pub fn finish_with(&mut self, how: &'static str, who: usize, feeling: Feeling, share: f32) {
        let from = self.dice.chance(share).then_some((who, feeling));
        self.end = Some(End { how, from, tip: false });
    }
    pub fn leave(&mut self, who: usize) {
        self.does[who] = Does::Leave;
    }

    pub fn name(&self, who: usize) -> &'static str {
        self.set.people.get(who).map_or("Remy", |p| p.name)
    }
    /// One line now. Nobody hears it across the town.
    pub fn say(&mut self, s: &Scene, who: usize, text: impl Into<String>) {
        let text = text.into();
        if who != HERO && (s.person(who).dead || s.person(who).gone) {
            return;
        }
        if who == HERO || s.person(who).seat == Seat::Guest || s.off(who) < EAR {
            let seconds = reading(&text);
            let who = if who == HERO { Who::Hero } else { Who::One(who) };
            self.out.push(Order::Say { who, text, seconds });
        }
    }
    /// Several lines, each after the one before it. They take the place of what was still to be said.
    pub fn chat(&mut self, s: &Scene, lines: Lines) {
        (self.talk, self.said, self.next) = (lines, 0, s.now);
    }
    pub fn chatting(&self) -> bool {
        self.said < self.talk.len()
    }
    pub fn hush(&mut self) {
        (self.talk, self.said) = (&[], 0);
    }
    fn speak(&mut self, s: &Scene) {
        if let Some(&(who, text)) = self.talk.get(self.said).filter(|_| s.now >= self.next) {
            self.said += 1;
            self.next = s.now + f64::from(reading(text)) + 0.35;
            if who == HERO || !s.out(who) {
                self.say(s, who, text);
            }
        }
    }
    pub fn notice(&mut self, text: impl Into<String>) {
        self.out.push(Order::Notice(text.into()));
    }
    pub fn pay(&mut self, amount: i64, why: &'static str) {
        if amount != 0 {
            self.out.push(Order::Pay { amount, why });
        }
    }
    pub fn sound(&mut self, name: &'static str, at: Vec2) {
        self.out.push(Order::Sound(name, at));
    }
    pub fn crime(&mut self, wrong: Wrong, by: Who, victim: Option<usize>) {
        self.out.push(Order::Crime { wrong, by, victim });
    }
    pub fn loose(&mut self, bricks: Vec<Brick>) {
        self.out.push(Order::Loose(bricks));
    }

    /// A choice on the use key. True when it is taken this frame.
    pub fn tap(&mut self, s: &Scene, text: impl Into<String>) -> bool {
        self.tap = Some(text.into());
        s.hero.press == Press::Tap
    }
    /// A second choice on the same key, for who keeps it down.
    pub fn hold(&mut self, s: &Scene, text: impl Into<String>) -> bool {
        self.hold = Some(text.into());
        s.hero.press == Press::Hold
    }
    pub fn point(&mut self, at: Vec2, sign: Sign) {
        self.mark = Some((at, sign));
    }
    pub fn stand(&mut self, who: usize, face: Vec2, pose: Pose) {
        self.does[who] = Does::Stand { face, pose };
    }
    /// A new road for the first car.
    pub fn road(&mut self, line: Vec<Vec2>) {
        self.line = line;
        self.lines += 1;
    }
    pub fn cup_bricks(&self, places: [f32; 3], shown: Option<usize>) -> Vec<Brick> {
        set::moving_cups(self.goal.unwrap_or(self.spot.at), self.spot, places, shown)
    }

    /// Whom somebody would name: the seed of their name and the seed of their face.
    pub fn known(&self, who: usize, feeling: Feeling, wait: f32) -> Option<Known> {
        let p = self.set.people.get(who)?;
        // Who came back once and still feels the same remembers the first time.
        let tale = self.old.map_or(self.tale, |k| k.tale);
        let place = self.goal.filter(|_| matches!(feeling, Feeling::Rival | Feeling::Victor));
        Some(Known { tale, seed: set::name_seed(p.name), looks: p.seed, feeling, wait, place })
    }
}
