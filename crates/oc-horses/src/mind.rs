//! What a horse does when nobody holds its reins, and how a rider who is no player holds them: ways to go, with an eye for walls.

use crate::{
    Luck, ahead, flat, left, lift,
    pose::Head,
    ride::{Doing, Gait, Horse, Reins, drive_for},
    turn, yaw_of,
};
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::f32::consts::{FRAC_PI_2, PI};

/// Horses sleep on their feet between these hours.
pub const NIGHT: [f32; 2] = [21.5, 6.0];
pub fn night(hour: f32) -> bool {
    hour >= NIGHT[0] || hour < NIGHT[1]
}

/// Goes round what stands in its way. It looks a few times a second and keeps to what it chose.
#[derive(Clone, Copy, Debug, Default)]
pub struct Feeler {
    wait: f32,
    aside: f32,
}
impl Feeler {
    /// The yaw to take instead of the one wished for.
    fn look(&mut self, h: &Horse, wish: f32, far: f32, world: &World, dt: f32) -> f32 {
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = 0.12;
            let look = (4.0 + 0.9 * h.speed).min(far + 0.5);
            let free = |by: f32| {
                let way = ahead(wish + by);
                let far = world.sweep(h.at + Vec3::Y * 1.0, lift(way, 0.0), look, h.half().x + 0.2);
                // What it can walk up is not in the way, nor is the flat ground after it.
                let floor = |by: f32| world.ground(flat(h.at) + way * (far + by), h.at.y + 2.5, 0.0);
                let climbs = || {
                    let rise = [floor(-0.2), floor(0.7), floor(1.6)];
                    rise[2] - rise[0] > 0.02 && rise.windows(2).all(|r| (-0.02..0.45).contains(&(r[1] - r[0])))
                };
                if far >= look || climbs() { 1.0 } else { far / look }
            };
            // What it took before is as good as a little more room.
            let kept = |by: f32| if by == self.aside { 0.12 } else { 0.0 };
            let mut best = (0.0, free(0.0) + kept(0.0) + 0.1);
            if best.1 < 1.0 {
                for by in [0.45, -0.45, 0.9, -0.9, 1.5, -1.5] {
                    let room = free(by) + kept(by) - by.abs() * 0.12;
                    if room > best.1 {
                        best = (by, room);
                    }
                }
            }
            self.aside = best.0;
        }
        wish + self.aside
    }
}

/// Reins that bring a horse to a place. `stops` there, or goes through.
pub fn toward(h: &Horse, to: Vec2, gait: Gait, stops: bool, feel: Option<(&mut Feeler, &World, f32)>) -> Reins {
    let d = to - flat(h.at);
    let far = d.length();
    let mut wish = yaw_of(d);
    if let Some((feeler, world, dt)) = feel {
        wish = feeler.look(h, wish, far, world, dt);
    }
    let off = turn(h.yaw, wish);
    let steer = (off * 2.4 - h.spin * 0.25).clamp(-1.0, 1.0);
    // It turns on the spot when the place lies behind it or close beside it.
    let round = h.speed.abs() / h.kind().turn;
    let narrow = stops && gait == Gait::Walk && off.abs() > 0.35;
    let gait = if narrow || off.abs() > 0.5 && far < round * 2.0 + 2.2 || off.abs() > 1.2 { Gait::Stand } else { gait };
    let brakes = if stops { h.speed * h.speed / (2.0 * 4.5) + 0.1 } else { 0.0 };
    let gait = if far < brakes { Gait::Stand } else { gait };
    let mut drive = drive_for(gait);
    if gait == Gait::Stand && h.speed > 0.6 {
        drive = -0.2;
    }
    Reins { drive, steer, ..Reins::default() }
}

/// Turns on the spot.
pub fn face(h: &Horse, yaw: f32) -> Reins {
    let off = turn(h.yaw, yaw);
    Reins { steer: if off.abs() < 0.04 { 0.0 } else { (off * 2.4 - h.spin * 0.3).clamp(-1.0, 1.0) }, ..Reins::default() }
}

/// What a horse without a rider is about.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Task {
    /// Stays where it is.
    #[default]
    Waits,
    /// In its box, at this place.
    Home(Vec3, f32),
    /// Out on the grass round this place.
    Grazes(Vec3),
    /// Comes to whoever whistled.
    Comes,
    /// Goes its way and then looks there; with `true` it is in its box then.
    Leads(f32, bool),
}

/// The mind of one horse.
#[derive(Clone, Debug)]
pub struct Mind {
    pub task: Task,
    pub head: Head,
    /// The way of a horse that goes somewhere by corners, and which is next.
    pub way: Vec<Vec2>,
    next: usize,
    feeler: Feeler,
    luck: Luck,
    /// Until it thinks of something else, and what it thinks of: 0 nothing, 1 grazing, 2 looking about, 3 a few steps.
    wait: f32,
    whim: u8,
    aim: Vec2,
    look: f32,
    /// How long it has got no nearer, and how near it was.
    pub stuck: f32,
    near: f32,
    /// Whether it has looked for a place beside whoever called it, and that place from their feet: none without room on either side.
    chosen: bool,
    beside: Option<Vec2>,
}

/// What it knows of the world just now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sees {
    pub hour: f32,
    /// Where the player is.
    pub me: Option<Vec3>,
    /// The side of the player that the camera does not look over, and the way from them to the camera.
    pub aside: Vec2,
    pub back: Vec2,
    pub dt: f32,
}

/// A called horse leaves so much room between its side and the player: enough to turn on the spot, and near enough to get on.
const ARM: f32 = 1.2;
/// From here on it knows on which side it will stop, and beyond the other it thinks again.
const CHOOSES: [f32; 2] = [14.0, 20.0];
/// Where it stops without room beside them: an arm's length off, or behind the camera when it comes from there.
const STANDS: [f32; 2] = [2.2, 8.0];

/// The place beside the player where a horse has room, from their feet: on the wished side, or else on the other one. Behind
/// them it would stand before the camera.
fn beside(h: &Horse, world: &World, me: Vec3, aside: Vec2) -> Option<Vec2> {
    // Its long side lies along the way they look.
    let along = left(aside);
    let half = h.half();
    [aside, -aside].into_iter().map(|side| side * (half.x + ARM)).find(|to| {
        let p = flat(me) + *to;
        let level = (world.ground(p, me.y + 0.6, 0.0) - me.y).abs() < 0.6 && world.keep_wheels(p, 0.4).distance_squared(p) < 0.04;
        let way = to.normalize_or_zero();
        let free = || world.rect_contact(p, along, half + 0.1, me.y + 0.6, me.y + 2.2).is_none();
        level && free() && world.sweep(me + Vec3::Y * 1.0, lift(way, 0.0), to.length(), 0.05) >= to.length()
    })
}

fn ease(now: &mut f32, to: f32, by: f32) {
    *now += (to - *now).clamp(-by, by);
}

impl Mind {
    pub fn new(seed: u64, task: Task) -> Mind {
        let mut luck = Luck(seed);
        let wait = luck.between(0.5, 6.0);
        Mind {
            task,
            head: Head::default(),
            way: Vec::new(),
            next: 0,
            feeler: Feeler::default(),
            luck,
            wait,
            whim: 0,
            aim: Vec2::ZERO,
            look: 0.0,
            stuck: 0.0,
            near: f32::MAX,
            chosen: false,
            beside: None,
        }
    }

    pub fn set(&mut self, task: Task) {
        (self.task, self.stuck, self.near, self.whim, self.wait) = (task, 0.0, f32::MAX, 0, 1.0);
        (self.chosen, self.beside) = (false, None);
    }
    /// Sends it along these corners.
    pub fn send(&mut self, way: Vec<Vec2>, yaw: f32, home: bool) {
        self.set(Task::Leads(yaw, home));
        (self.way, self.next) = (way, 0);
    }

    /// Counts how long it has come no nearer.
    fn progress(&mut self, far: f32, dt: f32) {
        if far < self.near - 0.25 {
            (self.near, self.stuck) = (far, 0.0);
        } else {
            self.stuck += dt;
        }
    }

    /// Moves the head. `ridden` or in a hurry it holds it up.
    pub fn nod(&mut self, h: &Horse, busy: bool, sleepy: bool, dt: f32) {
        let calm = !busy && h.speed.abs() < 0.3 && h.fright < 0.15 && h.doing == Doing::Goes;
        ease(&mut self.head.grazes, if calm && self.whim == 1 && !sleepy { 1.0 } else { 0.0 }, dt * 0.9);
        ease(&mut self.head.sleeps, if calm && sleepy { 1.0 } else { 0.0 }, dt * 0.5);
        ease(&mut self.head.turn, if calm && self.whim == 2 && !sleepy { self.look } else { 0.0 }, dt * 1.3);
        ease(&mut self.head.calls, if h.fright > 0.3 { 1.0 } else { 0.0 }, dt * if h.fright > 0.3 { 4.0 } else { 0.8 });
    }

    /// To the side of whoever whistled.
    fn comes(&mut self, h: &Horse, world: &World, see: &Sees) -> Reins {
        const HOLD: Reins = Reins { drive: -0.2, steer: 0.0, jump: false, rear: false };
        let (at, dt) = (flat(h.at), see.dt);
        let Some(feet) = see.me else { return Reins::default() };
        let me = flat(feet);
        let off = at - me;
        let far = off.length();
        if far > CHOOSES[1] {
            (self.chosen, self.beside) = (false, None);
        } else if far < CHOOSES[0] && !self.chosen {
            let aside = see.aside.normalize_or(left(-off).normalize_or(Vec2::X));
            // One that stands well already stays there.
            let (f, lies) = (ahead(h.yaw), off.dot(aside));
            let wide = h.half().x * left(f).dot(aside).abs() + h.half().y * f.dot(aside).abs();
            if h.gap(me) < ARM + 0.1 && lies.abs() - wide > if lies > 0.0 { 0.5 } else { 1.0 } {
                self.set(Task::Waits);
                return HOLD;
            }
            self.beside = beside(h, world, feet, aside);
            (self.chosen, self.near, self.stuck) = (true, f32::MAX, 0.0);
        }
        // Without room beside them it stops where it comes from. So it does close to them when something is in its way.
        let stands = STANDS[usize::from(off.dot(see.back) > 0.5 * far)];
        if far < stands + 0.8 && self.beside.is_none() || far < 3.5 && self.stuck > 2.5 {
            self.set(Task::Waits);
            return HOLD;
        }
        let to = me + self.beside.unwrap_or(off.normalize_or_zero() * stands);
        let left_over = at.distance(to);
        self.progress(left_over, dt);
        if let Some(side) = self.beside.filter(|_| left_over < 0.45) {
            // It looks where they look, or the other way when that is nearer.
            let yaw = yaw_of(left(side));
            let turned = turn(h.yaw, yaw);
            let turned = if turned.abs() > FRAC_PI_2 { turn(h.yaw, yaw + PI) } else { turned };
            if h.speed.abs() > 0.3 {
                return HOLD;
            }
            if turned.abs() < 0.3 {
                self.set(Task::Waits);
                return HOLD;
            }
            return face(h, h.yaw + turned);
        }
        // Not through them, but round them on the side where it will stand.
        let way = (to - at).normalize_or_zero();
        let passes = (me - at).dot(way);
        let close = (me - at - way * passes).length() < h.half().x + 0.8;
        let to = if self.beside.is_some() && close && (0.0..left_over).contains(&passes) {
            let round = left(off).normalize_or_zero();
            me + round * if round.dot(to - me) < 0.0 { -2.4 } else { 2.4 }
        } else {
            to
        };
        let gait = match left_over {
            f if f > 24.0 => Gait::Gallop,
            f if f > 11.0 => Gait::Canter,
            f if f > 5.0 => Gait::Trot,
            _ => Gait::Walk,
        };
        toward(h, to, gait, true, Some((&mut self.feeler, world, dt)))
    }

    /// Reins for the next moment. Nobody is in the saddle.
    pub fn think(&mut self, h: &Horse, world: &World, see: &Sees) -> Reins {
        let (at, dt) = (flat(h.at), see.dt);
        let sleepy = night(see.hour);
        self.nod(h, matches!(self.task, Task::Comes | Task::Leads(..)), sleepy, dt);
        match self.task {
            Task::Comes => self.comes(h, world, see),
            Task::Leads(yaw, home) => {
                let Some(&to) = self.way.get(self.next) else {
                    if turn(h.yaw, yaw).abs() < 0.08 {
                        self.set(if home { Task::Home(h.at, yaw) } else { Task::Waits });
                    }
                    return face(h, yaw);
                };
                let last = self.next + 1 == self.way.len();
                let far = at.distance(to);
                if far < if last { 0.35 } else { 0.6 } {
                    self.next += 1;
                    (self.near, self.stuck) = (f32::MAX, 0.0);
                    return Reins::default();
                }
                self.progress(far, dt);
                toward(h, to, if far > 14.0 { Gait::Trot } else { Gait::Walk }, true, None)
            }
            Task::Waits | Task::Home(..) | Task::Grazes(_) => {
                self.wait -= dt;
                let outside = matches!(self.task, Task::Grazes(_));
                if self.wait <= 0.0 {
                    let dice = self.luck.unit();
                    (self.whim, self.wait) = match dice {
                        d if d < 0.5 && !matches!(self.task, Task::Home(..)) => (1, self.luck.between(6.0, 16.0)),
                        d if d < 0.75 => (2, self.luck.between(2.0, 5.0)),
                        d if outside && !sleepy && d < 0.93 => (3, 9.0),
                        _ => (0, self.luck.between(3.0, 9.0)),
                    };
                    self.look = self.luck.between(-0.8, 0.8);
                    if let Task::Grazes(home) = self.task {
                        let to = Vec2::new(self.luck.between(-1.0, 1.0), self.luck.between(-1.0, 1.0));
                        self.aim = flat(home) + to * 6.0;
                    }
                }
                match self.task {
                    // Somebody pushed it, or it was led astray.
                    Task::Home(place, yaw) if at.distance(flat(place)) < 0.6 => face(h, yaw),
                    Task::Home(place, _) => toward(h, flat(place), Gait::Walk, true, None),
                    Task::Grazes(_) if self.whim == 3 && at.distance(self.aim) > 0.8 => {
                        toward(h, self.aim, Gait::Walk, true, Some((&mut self.feeler, world, dt)))
                    }
                    _ => Reins::default(),
                }
            }
        }
    }
}

/// So much room over somebody's feet lets a horse in; less is a room, and nobody whistles a horse into that.
const HEADROOM: f32 = 4.5;

/// A place from which a called horse can come: out of sight, on level ground under the open sky, with a free start. None for
/// whoever is indoors or on a roof.
pub fn hiding(world: &World, me: Vec3, forward: Vec2, seed: u64) -> Option<(Vec3, f32)> {
    // Under an awning or just inside a door is well enough: it comes to the street before it.
    let low = |by: Vec2| world.ceiling(flat(me) + by * 4.0, me.y + 1.0) < me.y + HEADROOM;
    if [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().all(low) {
        return None;
    }
    let mut luck = Luck(seed);
    let turned = luck.between(-0.3, 0.3);
    let behind = yaw_of(-forward);
    // Behind the player first, then more and more to the sides.
    [80.0, 60.0, 42.0].into_iter().find_map(|far| {
        [0.0, 0.5, -0.5, 1.0, -1.0, 1.35, -1.35].into_iter().find_map(|by| {
            let way = ahead(behind + by + turned);
            let p = flat(me) + way * far;
            let y = world.ground(p, me.y + 1.5, 0.3);
            // The top of something is no place for a horse, however level it is.
            let street = || (y - world.ground(p, 0.6, 0.3)).abs() < 0.05 && world.ceiling(p, y + 0.5) == f32::INFINITY;
            let level = (y - me.y).abs() < 1.6 && street();
            let dry = world.keep_wheels(p, 1.5).distance_squared(p) < 1e-3;
            let clear = || world.slide(p, 1.4, y + 0.3, y + 2.0).1.is_none();
            let open = || world.sweep(lift(p, y + 1.0), lift(-way, 0.0), 12.0, 0.6) >= 12.0;
            (level && dry && clear() && open()).then(|| (lift(p, y), yaw_of(-way)))
        })
    })
}

/// Follows corners with somebody in the saddle: trail riders, and whoever patrols on horseback one day.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Debug, Default)]
pub struct Guide {
    pub way: Vec<Vec2>,
    pub next: usize,
    pub gait: Gait,
    /// Begins anew at the end; otherwise it stops there.
    pub round: bool,
    feeler: Feeler,
}
impl Guide {
    pub fn new(way: Vec<Vec2>, gait: Gait, round: bool) -> Guide {
        Guide { way, gait, round, ..Guide::default() }
    }
    pub fn done(&self) -> bool {
        self.next >= self.way.len()
    }
    /// `room` is how far ahead somebody is in the way.
    pub fn reins(&mut self, h: &Horse, world: &World, room: f32, dt: f32) -> Reins {
        let Some(&to) = self.way.get(self.next) else { return Reins { drive: -0.2, ..Reins::default() } };
        let last = self.next + 1 == self.way.len() && !self.round;
        if flat(h.at).distance(to) < if last { 0.8 } else { 2.0 + h.speed * 0.5 } {
            self.next += 1;
            if self.round && self.next >= self.way.len() {
                self.next = 0;
            }
        }
        if room < 3.0 {
            return Reins { drive: -0.2, ..Reins::default() };
        }
        let gait = if room < 7.0 { self.gait.min(Gait::Walk) } else { self.gait };
        toward(h, to, gait, last, Some((&mut self.feeler, world, dt)))
    }
}

/// How far ahead of a horse somebody is in its way, up to 12 m.
pub fn room(h: &Horse, others: impl Iterator<Item = Vec3>) -> f32 {
    let way = ahead(h.yaw);
    let ahead_of = others.filter_map(|p| {
        let d = flat(p) - flat(h.at);
        let (far, aside) = (d.dot(way) - h.half().y, d.dot(left(way)).abs());
        (far > 0.0 && aside < 1.1 && (p.y - h.at.y).abs() < 2.0).then_some(far)
    });
    ahead_of.fold(12.0, f32::min)
}
