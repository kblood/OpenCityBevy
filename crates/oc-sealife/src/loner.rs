//! Those that live alone: they have a home, moods, and an opinion of divers.

use crate::{
    body::{Pose, beat},
    geo::{Luck, ahead, ease, facing, flat, lift, turn, wrap, yaw_of},
    kinds::Kind::{self, *},
    places::level,
    school::{SELDOM, over_there},
    senses::{Guest, News, Senses, Threat, Told},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The sand of the bay's bed.
const SAND: u32 = 0xa89a78;
/// What an octopus takes on where it sits.
const HUES: [u32; 4] = [0x6e6456, 0x5e6a4e, 0x7c4f62, 0xb89a4a];
/// A shark goes so high over the rocks: over the corals as well, for among them nobody would see it.
const CORALS: f32 = 1.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mind {
    /// Goes about, or walks about.
    Roam,
    /// Under the sand, or as still as the rock.
    Hidden,
    /// Shows what it can turn into, before it goes.
    Flash,
    /// Away, for so many seconds.
    Flee(f32),
    /// Goes up for air, and stays there for a while.
    Breathe(f32),
}

#[derive(Clone, Debug)]
pub struct Loner {
    pub kind: Kind,
    pub home: Vec3,
    pub round: f32,
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub pace: f32,
    pub size: f32,
    pub phase: f32,
    pub effort: f32,
    pub spread: f32,
    pub mind: Mind,
    /// Another colour, and how much of it.
    pub dye: (u32, f32),
    pub goal: Vec3,
    /// Until the next idea, and until the next breath or sting.
    wait: f32,
    again: f32,
    /// Held by an old net.
    pub netted: bool,
    /// The time that somebody far away still has to catch up with.
    owed: f32,
    luck: Luck,
}

/// How high over the ground it likes to be, how near a diver may come, and how well it turns.
fn habits(kind: Kind) -> ((f32, f32), f32, f32) {
    match kind {
        Cod => ((0.5, 1.8), 2.2, 1.6),
        Pike => ((0.5, 1.3), 2.0, 2.0),
        Carp => ((0.3, 0.8), 2.5, 1.4),
        Eel => ((0.12, 0.3), 1.6, 2.5),
        Angel => ((0.4, 1.7), 1.1, 2.6),
        Wrasse => ((0.35, 1.2), 1.3, 2.2),
        Grouper => ((0.5, 1.3), 1.9, 1.2),
        Landlord => ((0.9, 1.7), 0.9, 0.7),
        Barracuda => ((2.2, 3.6), 2.2, 2.0),
        Turtle => ((0.8, 3.0), 1.3, 0.8),
        ReefShark => ((3.8, 4.6), 4.6, 1.1),
        Manatee => ((0.5, 1.6), 0.0, 0.7),
        _ => ((0.4, 1.5), 1.8, 2.0),
    }
}
/// Those that walk, sit or stand on the ground.
fn walks(kind: Kind) -> bool {
    matches!(kind, Crab | Lobster | Starfish)
}

impl Loner {
    pub fn new(kind: Kind, home: Vec3, round: f32, mut luck: Luck) -> Loner {
        let (low, high) = kind.facts().length;
        let hidden = matches!(kind, Ray | Flounder | Octopus | Moray);
        Loner {
            kind,
            home,
            round,
            at: home,
            yaw: luck.between(-PI, PI),
            pitch: 0.0,
            roll: 0.0,
            pace: 0.0,
            size: luck.between(low, high),
            phase: luck.between(0.0, 6.0),
            effort: if hidden { 0.0 } else { 0.6 },
            spread: 1.0,
            mind: if hidden { Mind::Hidden } else { Mind::Roam },
            dye: match kind {
                Ray | Flounder => (SAND, 0.8),
                Octopus => (HUES[luck.below(4)], 0.85),
                _ => (0, 0.0),
            },
            goal: home,
            wait: luck.between(1.0, 8.0),
            again: luck.between(20.0, 80.0),
            netted: false,
            // Not all of them at the same step.
            owed: home.x.rem_euclid(1.0) * SELDOM * 0.6,
            luck,
        }
    }

    /// Whom it minds, and how far away they are.
    fn guest<'a>(&self, s: &Senses<'a>) -> Option<(&'a Guest, f32)> {
        let far = |g: &'a Guest| (g, g.at.distance(self.at));
        s.guests.iter().map(far).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    fn somewhere(&mut self, s: &Senses, round: f32) -> Vec3 {
        for _ in 0..4 {
            let p = flat(self.home) + ahead(self.luck.between(-PI, PI)) * round * self.luck.unit().sqrt();
            if s.deep(p, 1.2) || walks(self.kind) {
                let (low, high) = habits(self.kind).0;
                // The shark's round leads over the rocks, not up and down with them.
                let ground = if self.kind == ReefShark { (s.bed)(p) } else { s.floor(p) };
                let y = ground + self.luck.between(low, high);
                return lift(p, y.min(level(p) - 0.8));
            }
        }
        self.home
    }

    pub fn step(&mut self, s: &Senses, threats: &[Threat], dt: f32, told: &mut Told) {
        self.owed += dt;
        // A shot is heard in one frame only.
        let calm = s.loud.is_empty() && !matches!(self.mind, Mind::Flee(_) | Mind::Flash);
        if self.owed < SELDOM && calm && over_there(s, self.at, 0.5, self.kind.facts().pace) {
            return;
        }
        let dt = std::mem::take(&mut self.owed);
        self.wait -= dt;
        self.again -= dt;
        // A shot or a blast: everybody hides or goes. Nobody is ever hurt for good.
        let loud = s.loud.iter().any(|(at, reach)| at.distance(self.at) < *reach);
        match self.kind {
            _ if self.netted => self.held(s, dt),
            Starfish => {}
            Seahorse => self.phase = (self.phase + 1.3 * dt) % (TAU * 100.0),
            Jelly => self.drift(s, dt, told),
            Moray => self.den(s, loud, dt),
            Crab | Lobster => self.crawl(s, loud, dt),
            Octopus => self.octopus(s, loud, dt, told),
            Ray | Flounder => self.bury(s, loud, dt, told),
            _ => self.roam(s, threats, loud, dt, told),
        }
    }

    /// Goes to the goal by itself: turns, leans into it, keeps off the ground and under the surface.
    fn glide(&mut self, s: &Senses, speed: f32, dt: f32) {
        let agile = habits(self.kind).2 * if matches!(self.mind, Mind::Flee(_)) { 1.8 } else { 1.0 };
        let to = self.goal - self.at;
        let far = flat(to).length();
        if far > 0.3 {
            let before = self.yaw;
            self.yaw = turn(self.yaw, yaw_of(flat(to)), agile * dt);
            let bank = (wrap(before - self.yaw) / dt.max(1e-3) * 0.25).clamp(-0.4, 0.4);
            self.roll = ease(self.roll, bank, 3.0, dt);
        }
        self.pace = ease(self.pace, if far < 0.5 { speed * 0.15 } else { speed }, 1.6, dt);
        let rise = (to.y * 0.8).clamp(-0.55 * speed.max(0.4), 0.55 * speed.max(0.4));
        let mut at = self.at + lift(ahead(self.yaw) * self.pace, rise) * dt;
        let p = flat(at);
        if !s.deep(p, 0.7) && s.deep(flat(self.at), 0.7) {
            // The shore: turns round.
            (at.x, at.z) = (self.at.x, self.at.z);
            self.goal = self.home;
        }
        let p = flat(at);
        let (low, climb) = if self.kind == ReefShark {
            // Begins to climb before it is there.
            let floor = [0.0, 1.2, 2.5].map(|on| s.floor(p + ahead(self.yaw) * on));
            (floor.into_iter().fold(f32::MIN, f32::max) + CORALS, 1.5)
        } else {
            (s.floor(p) + self.size * 0.16, 4.0)
        };
        at.y = at.y.max(ease(self.at.y.min(low), low, climb, dt)).min(level(p).max(low - 1.0));
        // It leans the way it really goes: not down into the rock that holds it up.
        let rise = (at.y - self.at.y) / dt.max(1e-3);
        self.pitch = ease(self.pitch, (rise / self.pace.max(0.5)).clamp(-0.55, 0.55), 2.0, dt);
        self.at = at;
        self.effort = ease(self.effort, 0.35 + 0.5 * (self.pace / self.kind.facts().pace.max(0.2)).min(1.6), 3.0, dt);
        self.phase = (self.phase + beat(self.size, self.pace) * dt) % (TAU * 100.0);
    }

    fn roam(&mut self, s: &Senses, threats: &[Threat], loud: bool, dt: f32, told: &mut Told) {
        let pace = self.kind.facts().pace;
        let (_, keep, _) = habits(self.kind);
        let guest = self.guest(s);
        let hull = s.hulls.iter().find(|h| h.velocity.length() > 5.0 && h.at.distance(self.at) < 16.0);
        // Too near: away from there, but not out of the bay.
        let shy = guest.filter(|(_, far)| *far < keep + self.size * 0.4).map(|(g, _)| g.at);
        let boat = hull.filter(|_| self.at.y > level(flat(self.at)) - 2.5).map(|h| h.at);
        let from = shy.or(boat).or_else(|| s.loud.iter().find(|_| loud).map(|l| l.0)).or_else(|| {
            let near = |t: &&Threat| !t.calm && t.at.distance(self.at) < t.reach;
            threats.iter().find(near).map(|t| t.at)
        });
        if let Some(from) = from.filter(|_| !matches!(self.mind, Mind::Flee(t) if t > 1.0)) {
            let mut way = (flat(self.at) - flat(from)).normalize_or(ahead(self.yaw));
            // A wall behind it: past the diver, not into the rock.
            if !s.deep(flat(self.at) + way * 5.0, 1.0) {
                way = way.perp();
            }
            let p = flat(self.at) + way * (6.0 + self.size * 2.0);
            // Manatees sink away from a boat; that is all they can do.
            let y = if self.kind == Manatee { s.floor(p) + 0.5 } else { self.at.y + self.luck.between(-0.4, 0.6) };
            self.goal = lift(p, y.min(level(p) - 0.8));
            self.mind = Mind::Flee(2.2);
        }

        let airy = matches!(self.kind, Turtle | Manatee);
        match self.mind {
            Mind::Flee(t) => {
                // The old one does not hurry for anybody.
                let hurry = if self.kind == Landlord { 1.8 } else { 3.0 };
                self.glide(s, (pace * hurry).max(1.0), dt);
                self.mind = if t > dt { Mind::Flee(t - dt) } else { Mind::Roam };
                self.wait = 0.0;
                return;
            }
            Mind::Breathe(t) => {
                let p = flat(self.at) + ahead(self.yaw) * 2.0;
                let top = (s.swell)(flat(self.at)) - self.size * 0.055;
                self.goal = lift(p, top);
                self.glide(s, pace * if t < 4.0 { 0.25 } else { 1.0 }, dt);
                if self.at.y > top - 0.25 {
                    if t >= 4.0 {
                        told.sound("blow", self.at, 0.25, if self.kind == Turtle { 1.7 } else { 1.3 });
                    }
                    self.pitch = ease(self.pitch, 0.12, 3.0, dt);
                    let left = t.min(3.9) - dt;
                    self.mind = if left > 0.0 { Mind::Breathe(left) } else { Mind::Roam };
                    self.wait = 0.0;
                }
                return;
            }
            _ => {}
        }
        if airy && self.again < 0.0 {
            self.again = self.luck.between(55.0, 95.0);
            self.mind = Mind::Breathe(5.0);
            return;
        }

        if self.wait < 0.0 || flat(self.goal - self.at).length() < 0.8 && self.pace < 0.5 * pace {
            self.wait = self.luck.between(5.0, 16.0);
            self.goal = self.somewhere(s, self.round);
            if self.kind == Manatee && s.under() {
                told.sound("manatee", self.at, 0.6, self.luck.between(0.9, 1.15));
            }
        }
        // Some come to look: barracudas hang beside a diver, manatees come quite near to whoever is calm.
        if let Some((g, far)) = guest.filter(|(g, _)| g.swims && g.velocity.length() < 1.2) {
            let curious = match self.kind {
                Barracuda => Some(4.2),
                Manatee => Some(2.4),
                Landlord => Some(3.0),
                _ => None,
            };
            if let Some(gap) = curious.filter(|gap| far < gap * 3.2 && flat(g.at).distance(flat(self.home)) < self.round + 4.0) {
                let beside = (flat(self.at) - flat(g.at)).normalize_or(Vec2::X) * gap;
                let p = flat(g.at) + beside;
                if s.deep(p, 1.0) {
                    self.goal = lift(p, g.at.y.max(s.floor(p) + 0.6).min(level(p) - 0.7));
                    if far < gap * 1.3 {
                        // Looks at them, as long as they stay.
                        self.yaw = turn(self.yaw, yaw_of(flat(g.at - self.at)), 0.9 * dt);
                        self.goal = lift(flat(self.at), self.goal.y);
                    }
                }
            }
        }
        let sleeps = s.night() && matches!(self.kind, Angel | Wrasse | Turtle) || !s.night() && self.kind == Eel;
        if sleeps {
            // Close to the ground, where nobody goes by.
            self.goal = lift(flat(self.at), s.floor(flat(self.at)) + self.size * 0.2);
        }
        self.glide(s, pace * if sleeps { 0.1 } else { 1.0 }, dt);
    }

    fn held(&mut self, s: &Senses, dt: f32) {
        // Tries now and then, and gives up again.
        let tries = (self.phase * 0.09).sin() > 0.55;
        self.effort = ease(self.effort, if tries { 1.0 } else { 0.12 }, 2.0, dt);
        self.phase = (self.phase + if tries { 7.0 } else { 1.6 } * dt) % (TAU * 100.0);
        self.at.y = ease(self.at.y, s.floor(flat(self.at)) + 0.55 + 0.05 * (self.phase * 0.5).sin(), 2.0, dt);
        self.roll = 0.18 * (self.phase * 0.4).sin();
        self.pitch = 0.1;
    }

    fn drift(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        // One push of the bell every two seconds and a half; it sinks in between. The water carries it round its home.
        self.phase = (self.phase + 2.5 * dt) % (TAU * 100.0);
        let up = 0.32 * self.phase.sin().max(0.0) - 0.095;
        let slow = self.phase * 0.02 + self.size * 40.0;
        let to = flat(self.home) + ahead(slow) * self.round * 0.6 - flat(self.at);
        let step = to.clamp_length_max(0.12) * dt;
        let p = if s.deep(flat(self.at) + step, 1.5) { flat(self.at) + step } else { flat(self.at) };
        let (low, high) = (s.floor(p) + 1.2, level(p) - 0.7);
        let pull = ((self.home.y - self.at.y) * 0.08).clamp(-0.1, 0.1);
        self.at = lift(p, (self.at.y + (up + pull) * dt).clamp(low.min(high), high));
        (self.pitch, self.roll) = (0.12 * (slow * 3.0).sin(), 0.12 * (slow * 3.7).cos());
        // The threads hang half its size below it.
        let threads = self.at - Vec3::Y * self.size * 0.15;
        let touch = s.guests.iter().any(|g| g.player && g.swims && g.at.distance(threads) < 0.55 + self.size * 0.4);
        if touch && self.again < 0.0 {
            self.again = 3.5;
            told.add(News::Sting { at: self.at, amount: 3.0 });
        } else if self.again > 3.5 {
            self.again = 0.0;
        }
    }

    /// The moray: `spread` is how far it looks out of its hole.
    fn den(&mut self, s: &Senses, loud: bool, dt: f32) {
        let guest = self.guest(s);
        // Measured from the hole, or it would come out again as soon as it is in.
        let mouth = guest.map_or(9.0, |(g, _)| g.at.distance(self.home));
        let out = if loud || mouth < 1.6 {
            0.02
        } else if s.night() {
            0.95
        } else {
            0.8
        };
        self.spread = ease(self.spread, out, if out < self.spread { 7.0 } else { 0.5 }, dt);
        // It follows a diver with its head.
        let look =
            guest.filter(|(_, far)| *far < 5.0).map_or(0.0, |(g, _)| wrap(yaw_of(flat(g.at - self.home)) - self.goal.x).clamp(-0.35, 0.35));
        self.yaw = turn(self.yaw, self.goal.x + look, 0.8 * dt);
        self.phase = (self.phase + 1.8 * dt) % (TAU * 100.0);
        self.effort = 0.5 * self.spread;
        self.at = self.home + lift(ahead(self.yaw) * (self.spread * 0.85 - self.size * 0.5), 0.04 * (self.phase * 0.7).sin());
        self.pitch = 0.08 * self.spread;
    }

    fn crawl(&mut self, s: &Senses, loud: bool, dt: f32) {
        let pace = self.kind.facts().pace;
        let guest = self.guest(s).filter(|(_, far)| *far < 2.0);
        if let Some(from) = guest.map(|(g, _)| g.at).or(loud.then_some(self.at + Vec3::X)) {
            let way = (flat(self.at) - flat(from)).normalize_or(Vec2::Y);
            let p = flat(self.at) + Vec2::from_angle(self.luck.between(-0.5, 0.5)).rotate(way) * 2.5;
            // Not farther from home than it knows the way.
            self.goal = if p.distance(flat(self.home)) < self.round + 3.0 { lift(p, 0.0) } else { self.home };
            self.mind = Mind::Flee(1.0);
        } else if self.wait < 0.0 {
            self.wait = self.luck.between(2.0, 9.0);
            // Lobsters stay in by day.
            let round = if self.kind == Lobster && !s.night() { 0.4 } else { self.round };
            self.goal = self.somewhere(s, round);
        }
        let flees = matches!(self.mind, Mind::Flee(_));
        if let Mind::Flee(t) = self.mind {
            self.mind = if t > dt { Mind::Flee(t - dt) } else { Mind::Roam };
        }
        let to = flat(self.goal - self.at);
        let speed = if to.length() < 0.15 {
            0.0
        } else if flees {
            1.5
        } else {
            pace
        };
        self.pace = ease(self.pace, speed, 8.0, dt);
        if speed > 0.0 {
            // Crabs go sideways, lobsters ahead, and backwards when it is urgent.
            let way = yaw_of(to);
            let face = match self.kind {
                Crab if wrap(way + FRAC_PI_2 - self.yaw).abs() < FRAC_PI_2 => way + FRAC_PI_2,
                Crab => way - FRAC_PI_2,
                _ if flees => way + PI,
                _ => way,
            };
            self.yaw = turn(self.yaw, face, 5.0 * dt);
        }
        let p = flat(self.at) + to.normalize_or_zero() * self.pace * dt;
        // Up and down the rock no faster than it can climb.
        let floor = s.floor(p);
        let p = if floor > self.at.y + 0.5 { flat(self.at) } else { p };
        self.at = lift(p, ease(self.at.y, s.floor(p), 10.0, dt));
        self.effort = (self.pace / pace).min(1.5);
        self.phase = (self.phase + (4.0 + 14.0 * self.pace) * dt) % (TAU * 100.0);
    }

    fn octopus(&mut self, s: &Senses, loud: bool, dt: f32, told: &mut Told) {
        let near = self.guest(s).is_some_and(|(_, far)| far < 2.3) || loud;
        let ground = s.floor(flat(self.at));
        self.phase = (self.phase + (1.2 + 5.0 * self.pace) * dt) % (TAU * 100.0);
        match self.mind {
            Mind::Hidden | Mind::Roam | Mind::Breathe(_) => {
                self.spread = ease(self.spread, 1.0, 3.0, dt);
                self.pitch = ease(self.pitch, 0.0, 3.0, dt);
                self.at.y = ease(self.at.y, ground, 5.0, dt);
                if near {
                    (self.mind, self.wait) = (Mind::Flash, 0.9);
                    told.sound("dive", self.at, 0.5, 0.8);
                    return;
                }
                // By day it is the rock; at night it walks over it.
                let walks = s.night();
                self.dye.1 = ease(self.dye.1, if walks { 0.45 } else { 0.88 }, 0.9, dt);
                self.pace = ease(self.pace, if walks { 0.22 } else { 0.0 }, 2.0, dt);
                if self.wait < 0.0 {
                    self.wait = self.luck.between(6.0, 14.0);
                    self.goal = self.somewhere(s, 3.0);
                }
                let to = flat(self.goal - self.at);
                if walks && to.length() > 0.3 {
                    self.yaw = turn(self.yaw, yaw_of(to), 0.8 * dt);
                    self.at += lift(ahead(self.yaw) * self.pace * dt, 0.0);
                }
            }
            Mind::Flash => {
                // White, red, white: look how big I am.
                let white = (self.wait * 7.0).fract() > 0.5;
                self.dye = if white { (0xf4ece0, 0.75) } else { (0x8a1410, 0.75) };
                self.at.y = ease(self.at.y, ground + 0.12, 6.0, dt);
                if self.wait < 0.0 {
                    told.add(News::Ink { at: self.at + Vec3::Y * 0.2, size: self.size });
                    let from = self.guest(s).map_or(self.home, |(g, _)| g.at);
                    let way = (flat(self.at) - flat(from)).normalize_or(ahead(self.yaw));
                    let far = flat(self.at) + Vec2::from_angle(self.luck.between(-0.7, 0.7)).rotate(way) * 8.0;
                    let far = if far.distance(flat(self.home)) < 26.0 && s.deep(far, 2.0) { far } else { flat(self.home) };
                    self.goal = lift(far, s.floor(far));
                    self.yaw = yaw_of(far - flat(self.at));
                    self.pace = 3.4;
                    self.mind = Mind::Flee(3.2);
                }
            }
            Mind::Flee(t) => {
                self.spread = ease(self.spread, 0.0, 9.0, dt);
                self.dye.1 = ease(self.dye.1, 0.2, 2.0, dt);
                // One push after the other.
                self.pace = ease(self.pace, 1.0 + 1.8 * (self.phase * 0.9).sin().max(0.0), 3.0, dt);
                let to = self.goal - self.at;
                self.yaw = turn(self.yaw, yaw_of(flat(to)), 2.5 * dt);
                let step = self.at + lift(ahead(self.yaw) * self.pace, 0.0) * dt;
                let p = flat(step);
                self.at = lift(p, ease(self.at.y, s.floor(p) + 0.7, 2.5, dt).min(level(p) - 0.6));
                self.mind = Mind::Flee(t - dt);
                if t < dt || flat(to).length() < 0.6 {
                    // Another stone, another coat.
                    self.dye = (HUES[self.luck.below(4)], 0.1);
                    (self.mind, self.wait) = (Mind::Hidden, self.luck.between(6.0, 14.0));
                }
            }
        }
    }

    fn bury(&mut self, s: &Senses, loud: bool, dt: f32, told: &mut Told) {
        let reach = if self.kind == Ray { 2.1 } else { 1.4 };
        let near = self.guest(s).filter(|(_, far)| *far < reach).map(|(g, _)| g.at);
        let bed = s.floor(flat(self.at));
        match self.mind {
            Mind::Flee(t) => {
                let pace = self.kind.facts().pace;
                self.dye.1 = ease(self.dye.1, 0.0, 3.0, dt);
                self.effort = ease(self.effort, if t > 2.0 { 1.0 } else { 0.5 }, 4.0, dt);
                self.phase = (self.phase + (4.0 + 1.5 * self.pace) * dt) % (TAU * 100.0);
                self.pace = ease(self.pace, if t > 1.2 { pace * 1.7 } else { pace * 0.4 }, 3.0, dt);
                self.yaw = turn(self.yaw, yaw_of(flat(self.goal - self.at)), 1.8 * dt);
                let p = flat(self.at) + ahead(self.yaw) * self.pace * dt;
                let p = if s.deep(p, 0.6) { p } else { flat(self.at) };
                let over = if t > 1.4 { 0.35 + 0.35 * self.size } else { 0.03 };
                self.at = lift(p, ease(self.at.y, s.floor(p) + over, 2.4, dt));
                self.mind = Mind::Flee(t - dt);
                if t < dt {
                    self.mind = Mind::Hidden;
                    self.wait = self.luck.between(35.0, 80.0);
                    told.add(News::Dust { at: self.at, size: self.size * 0.5 });
                }
            }
            _ => {
                // Only the outline, the eyes and the tail are to be seen.
                self.dye.1 = ease(self.dye.1, 0.8, 0.8, dt);
                self.effort = ease(self.effort, 0.0, 4.0, dt);
                self.pace = 0.0;
                self.at.y = ease(self.at.y, bed + 0.012, 3.0, dt);
                if near.is_some() || loud || self.wait < 0.0 {
                    told.add(News::Dust { at: self.at, size: self.size * 0.7 });
                    self.goal = self.somewhere(s, self.round);
                    // Not towards who woke it.
                    let from = near.unwrap_or(self.at);
                    if flat(self.goal - self.at).dot(flat(self.at - from)) < 0.0 {
                        self.goal = self.at * 2.0 - self.goal;
                    }
                    self.mind = Mind::Flee(self.luck.between(3.8, 5.5));
                }
            }
        }
    }

    pub fn pose(&self) -> Pose {
        Pose {
            at: self.at,
            turn: facing(self.yaw, self.pitch, self.roll),
            size: self.size,
            phase: self.phase,
            effort: self.effort,
            spread: self.spread,
            dye: (self.dye.1 > 0.02).then_some(self.dye),
        }
    }

    /// Puts a moray into its hole.
    pub fn moray(at: Vec3, yaw: f32, luck: Luck) -> Loner {
        let mut m = Loner::new(Moray, at, 0.0, luck);
        // Its goal is only a direction: the way the hole looks.
        (m.yaw, m.goal, m.spread) = (yaw, Vec3::X * yaw, 0.3);
        m
    }
}
