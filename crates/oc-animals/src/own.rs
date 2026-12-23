//! The player's own dog: follows, rides along, fetches a ball, barks at who is after the player, waits at home. It can be stunned,
//! and it gets up again. It is never lost: whoever leaves it behind finds it at their heels a little later.

use crate::{
    breeds::{Breed, dogs},
    creature::{ahead, flat, lift, off_line, yaw_of},
    pets::{runs_down, shoved},
    places::free,
    wants::{Hero, Senses},
};
use glam::{Vec2, Vec3};
use oc_beasts::{Beast, Luck, Pose};

/// From this near the player reaches it. As far away it stays sitting, or there would be no way to pet a dog at one's side.
const HAND: f32 = 2.8;
/// Left farther behind than this, it comes by a way nobody sees.
const LOST: f32 = 45.0;
/// A player who is farther away than this has forgotten that it waits: it goes home.
const BORED: f32 = 120.0;
/// It barks at people from no nearer than this, and never bites.
const RESPECT: f32 = 3.6;
/// A horn this near is worth an answer.
const HONKED: f32 = 18.0;
/// So near a car it hops in.
const HOP: f32 = 4.5;
const HOP_TAKES: f32 = 0.35;
const BALL: f32 = 0.045;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mind {
    /// Goes with the player.
    Follows,
    /// Sits where it was told to.
    Waits,
    /// On its way home, or there.
    Home {
        there: bool,
    },
    /// After the ball, and back with it.
    Fetches {
        left: f32,
    },
    Brings {
        left: f32,
    },
    /// Barks at somebody who is after the player.
    Guards {
        at: Vec3,
        left: f32,
    },
    Rides,
    Stunned(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub at: Vec3,
    pub velocity: Vec3,
    was: Vec3,
}

/// The door of a home the player has.
#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    pub name: String,
    pub at: Vec2,
}

/// What the dog knows of the world in one step.
pub struct Around<'a> {
    pub s: Senses<'a>,
    /// A free seat of the car in which the player sits, and which way it looks.
    pub seat: Option<(Vec3, f32)>,
    pub homes: &'a [Door],
    /// Where it waits while the player has no home.
    pub shelter: Vec2,
}

/// What comes of a step.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Sound {
        name: &'static str,
        at: Vec3,
        volume: f32,
        pitch: f32,
    },
    Tell(String),
    /// The answer to a key just pressed.
    Reply(String),
}

#[derive(Clone, Debug)]
pub struct OwnDog {
    pub breed: usize,
    pub name: String,
    pub body: Beast,
    pub mind: Mind,
    pub ball: Option<Ball>,
    /// Seconds in which it wags for joy, and in which the ball may be thrown again.
    joy: f32,
    again: f32,
    home: Vec3,
    /// Where it was told to wait.
    post: Vec3,
    /// Goes just now, though it is near; seconds it has stood, has not got on, and until it barks again.
    goes: bool,
    idle: f32,
    stuck: f32,
    call: f32,
    /// Round something in its way, or out of the way of a car: where to, for how long, and how fast.
    detour: Option<(Vec2, f32, f32)>,
    side: f32,
    /// On its way into the car: from where, a share of the way.
    hop: Option<(Vec3, f32)>,
    luck: Luck,
}

impl OwnDog {
    pub fn new(breed: usize, name: impl Into<String>, at: Vec3, yaw: f32) -> OwnDog {
        let mut luck = Luck(0xD06 + breed as u64);
        let mut body = Beast::new(at, yaw, &mut luck);
        body.size = 1.0;
        OwnDog {
            breed: breed % dogs().len(),
            name: name.into(),
            body,
            mind: Mind::Follows,
            ball: None,
            joy: 3.0,
            again: 0.0,
            home: at,
            post: at,
            goes: false,
            idle: 0.0,
            stuck: 0.0,
            call: 0.0,
            detour: None,
            side: 1.0,
            hop: None,
            luck,
        }
    }
    pub fn kind(&self) -> &'static Breed {
        &dogs()[self.breed]
    }
    /// With the player, and not told to stay anywhere.
    pub fn comes_along(&self) -> bool {
        !matches!(self.mind, Mind::Waits | Mind::Home { .. })
    }
    pub fn stunned(&self) -> bool {
        matches!(self.mind, Mind::Stunned(_))
    }

    fn bark(&mut self, volume: f32, high: f32, out: &mut Vec<Word>) {
        if self.call > 0.0 {
            return;
        }
        self.call = self.luck.between(0.35, 0.85);
        let pitch = self.kind().voice * high * self.luck.between(0.94, 1.07);
        out.push(Word::Sound { name: "bark", at: self.body.at + Vec3::Y * 0.4, volume, pitch });
    }

    // ---- what the player does with it ----

    /// What the key does with it now. It is only offered to who stands still and looks at it, for it is always at their heels.
    pub fn offer(&self, h: &Hero, forward: Vec3) -> Option<String> {
        let to = self.body.at - h.at;
        let near = h.on_foot && !h.swims && !h.busy && flat(to).length() <= HAND && to.y.abs() < 1.2;
        if !near || flat(h.velocity).length() > 0.5 || flat(to).dot(flat(forward)) < 0.0 {
            return None;
        }
        match self.mind {
            Mind::Stunned(_) => Some(format!("{} IS ONLY STUNNED, AND GETS UP", self.name)),
            Mind::Follows if self.again > 0.0 => Some("E  THROW IT AGAIN".into()),
            Mind::Follows | Mind::Waits | Mind::Home { there: true } => Some(format!("E  {}: PET, PLAY, WAIT", self.name)),
            _ => None,
        }
    }
    pub fn wants_ball(&self) -> bool {
        self.again > 0.0 && self.mind == Mind::Follows
    }

    pub fn stroke(&mut self, out: &mut Vec<Word>) {
        (self.joy, self.idle) = (6.0, 5.0);
        self.bark(0.45, 1.25, out);
        out.push(Word::Reply(format!("{} THINKS THE WORLD OF YOU", self.name)));
    }

    /// Throws the ball that way.
    pub fn throw(&mut self, h: &Hero, forward: Vec3) {
        let way = flat(forward).normalize_or(ahead(self.body.yaw));
        let at = h.at + lift(way * 0.5, 1.5);
        self.ball = Some(Ball { at, velocity: lift(way * 11.5, 4.6), was: at });
        (self.mind, self.again, self.joy, self.detour) = (Mind::Fetches { left: 14.0 }, 0.0, 4.0, None);
    }

    pub fn wait_here(&mut self, out: &mut Vec<Word>) {
        (self.mind, self.again, self.post, self.goes, self.stuck) = (Mind::Waits, 0.0, self.body.at, false, 0.0);
        out.push(Word::Reply(format!("{} WAITS HERE", self.name)));
    }
    pub fn come(&mut self, out: &mut Vec<Word>) {
        (self.mind, self.joy, self.stuck) = (Mind::Follows, 4.0, 0.0);
        self.bark(0.6, 1.1, out);
        out.push(Word::Reply(format!("{} COMES WITH YOU", self.name)));
    }

    /// The player whistles for it, from there.
    pub fn whistled(&mut self, at: Vec3, reach: f32, out: &mut Vec<Word>) {
        if self.body.at.distance(at) > reach {
            return;
        }
        match self.mind {
            Mind::Waits | Mind::Home { .. } => self.come(out),
            Mind::Follows => {
                // On its way already, or at their heels: it says so, and stops looking for a way round.
                (self.joy, self.stuck, self.detour) = (self.joy.max(2.5), 0.0, None);
                self.bark(0.5, 1.2, out);
            }
            // The ball comes first, and so does whoever is after the player.
            _ => {}
        }
    }
    /// A horn beside it: now and then it answers, out of the window too.
    pub fn honked(&mut self, at: Vec3, out: &mut Vec<Word>) {
        if !self.stunned() && self.body.at.distance(at) < HONKED && self.luck.unit() < 0.6 {
            self.bark(0.65, 1.0, out);
        }
    }

    /// Sends it to the nearest home, or to the shelter. Returns the name of the place.
    pub fn go_home(&mut self, a: &Around) -> String {
        let here = flat(self.body.at);
        let near = a.homes.iter().min_by(|p, q| p.at.distance(here).total_cmp(&q.at.distance(here)));
        let (name, door) = near.map_or(("THE SHELTER".into(), a.shelter), |d| (d.name.to_uppercase(), d.at));
        self.home = self.beside(a, door);
        (self.mind, self.again, self.ball) = (Mind::Home { there: false }, 0.0, None);
        name
    }
    /// A free place beside a door.
    fn beside(&self, a: &Around, door: Vec2) -> Vec3 {
        let solids = a.s.solids;
        let y = |p: Vec2| solids.ground(p, 1.5, 0.0);
        let ring = (0..16).map(|i| door + ahead(i as f32 * 0.785) * if i < 8 { 1.5 } else { 2.4 });
        let mut good = ring.filter(|p| solids.walks(*p, 0.4) && free(solids, *p, y(*p), self.kind().model.build.radius));
        let at = good.next().unwrap_or(door);
        lift(at, y(at))
    }

    // ---- what happens to it ----

    /// Somebody is after the player, there.
    pub fn foe(&mut self, at: Vec3, out: &mut Vec<Word>) {
        match self.mind {
            Mind::Rides => self.bark(0.7, 1.0, out),
            Mind::Follows | Mind::Guards { .. } if flat(at).distance(flat(self.body.at)) < 24.0 => {
                self.mind = Mind::Guards { at, left: 3.0 };
            }
            _ => {}
        }
    }

    /// Hurt: it lies stunned for a while. Nothing worse ever happens to it.
    pub fn stun(&mut self, push: Vec3, out: &mut Vec<Word>) {
        if self.stunned() || self.mind == Mind::Rides {
            return;
        }
        self.body.velocity = push.clamp_length_max(7.0);
        let seconds = self.luck.between(8.0, 12.0);
        (self.mind, self.ball, self.again, self.detour) = (Mind::Stunned(seconds), None, 0.0, None);
        out.push(Word::Sound { name: "yelp", at: self.body.at, volume: 0.9, pitch: self.kind().voice });
        out.push(Word::Tell(format!("{} is stunned, and will be up again in a moment", self.name)));
    }
    pub fn shot(&mut self, from: Vec3, to: Vec3, out: &mut Vec<Word>) {
        let b = &self.kind().model.build;
        if off_line(self.body.middle(b), from, to) < b.hit * self.body.size {
            self.stun((to - from).normalize_or_zero() * 2.0, out);
        }
    }
    pub fn blast(&mut self, at: Vec3, out: &mut Vec<Word>) {
        let off = self.body.at - at;
        if off.length() < 7.0 {
            self.stun(off.normalize_or(Vec3::X) * 4.0 + Vec3::Y * 2.0, out);
        }
    }

    // ---- a step ----

    pub fn step(&mut self, a: &Around, out: &mut Vec<Word>, dt: f32) {
        let (s, kind) = (&a.s, self.kind());
        let b = &kind.model.build;
        self.body.keep(dt);
        for t in [&mut self.joy, &mut self.again, &mut self.call] {
            *t = (*t - dt).max(0.0);
        }
        self.body.tail = if self.joy > 0.0 { 1.0 } else { 0.35 };
        self.roll(s, dt);

        match self.mind {
            Mind::Stunned(left) => {
                self.body.slump(b, s.solids, dt);
                self.mind = Mind::Stunned(left - dt);
                if left < dt {
                    self.body.take(Pose::Stand);
                    (self.mind, self.stuck) = (Mind::Follows, 0.0);
                }
                return;
            }
            Mind::Rides => return self.ride(a, dt),
            _ => {}
        }
        if self.comes_along()
            && let Some((seat, _)) = a.seat
        {
            // The player drives: into the car, and if it drove off, by a way nobody sees.
            let near = self.body.at.distance(seat) < HOP;
            let from = if near { self.body.at } else { seat };
            if near || self.stuck > 4.0 && s.hidden(self.body.at, 10.0) || flat(self.body.at).distance(flat(seat)) > LOST {
                (self.mind, self.ball, self.hop, self.detour) = (Mind::Rides, None, near.then_some((from, 0.0)), None);
                self.stuck = 0.0;
                return self.ride(a, dt);
            }
            self.stuck += dt;
        }

        // Cars.
        let here = flat(self.body.at);
        if let Some(m) = s.movers.iter().find(|m| (m.at.y - self.body.at.y).abs() < 3.0 && runs_down(m, here)) {
            let across = ahead(m.yaw).perp();
            self.detour = Some((across * (here - flat(m.at)).dot(across).signum(), 0.7, kind.runs));
        }
        if let Some(push) = shoved(&mut self.body.at, self.body.yaw, s.solids, s.movers, false) {
            return self.stun(push, out);
        }

        let Some(h) = s.hero else {
            self.rest(s, false, dt);
            return;
        };
        let far = flat(h.at).distance(here);
        match self.mind {
            Mind::Follows => {
                if far > LOST || self.stuck > 3.5 || (h.at.y - self.body.at.y).abs() > 3.5 {
                    self.catch_up(&h, s);
                }
                let far = flat(h.at).distance(flat(self.body.at));
                // Not into the water, nor after a car for ever.
                self.goes = !h.swims && far < LOST * 1.3 && far > if self.goes { 1.9 } else { HAND };
                if self.goes {
                    let speed = ((far - 1.4) * 1.5).clamp(1.0, kind.runs);
                    self.go(s, flat(h.at), speed, dt);
                } else {
                    self.body.watch(Some(flat(h.at)));
                    self.rest(s, false, dt);
                }
            }
            Mind::Waits => {
                // Back to its place after it had to run from a car, unless one stands there now.
                let post = flat(self.post);
                let off = post.distance(flat(self.body.at));
                let taken = s.movers.iter().any(|m| m.is_vehicle() && m.gap(post) < 0.6);
                self.goes = !taken && off > if self.goes { 0.3 } else { 0.8 };
                if self.goes {
                    self.go(s, post, 2.2, dt);
                    if self.stuck > 4.0 {
                        (self.post, self.stuck) = (self.body.at, 0.0);
                    }
                } else {
                    self.body.watch((far < 14.0).then_some(flat(h.at)));
                    self.rest(s, false, dt);
                }
                if far > BORED {
                    let place = self.go_home(a);
                    out.push(Word::Tell(format!("{} got bored and went home: {}", self.name, place)));
                }
            }
            Mind::Home { there: false } => {
                self.go(s, flat(self.home), 2.2, dt);
                let gone = s.far(self.body.at) > 70.0 || s.hidden(self.body.at, 14.0) || self.stuck > 6.0;
                let arrived = flat(self.home).distance(flat(self.body.at)) < 0.6;
                if arrived || gone && (s.far(self.home) > 70.0 || s.hidden(self.home, 14.0)) {
                    if !arrived {
                        self.set_down(self.home);
                    }
                    self.mind = Mind::Home { there: true };
                }
            }
            Mind::Home { there: true } => {
                let greets = far < 10.0;
                if greets {
                    self.joy = self.joy.max(0.5);
                }
                self.body.watch(greets.then_some(flat(h.at)));
                self.rest(s, s.night() && !greets, dt);
            }
            Mind::Fetches { left } => {
                let Some(ball) = self.ball else {
                    self.mind = Mind::Follows;
                    return;
                };
                self.mind = Mind::Fetches { left: left - dt };
                self.go(s, flat(ball.at), kind.runs, dt);
                let at = flat(self.body.at);
                if flat(ball.at).distance(at) < 0.35 + b.length * 0.5 && ball.at.y - self.body.at.y < 0.7 {
                    self.mind = Mind::Brings { left: 25.0 };
                } else if left < dt || self.stuck > 3.0 {
                    (self.mind, self.ball, self.stuck) = (Mind::Follows, None, 0.0);
                    out.push(Word::Tell(format!("{} gives up on that ball. You have more", self.name)));
                }
            }
            Mind::Brings { left } => {
                self.mind = Mind::Brings { left: left - dt };
                self.go(s, flat(h.at), kind.runs * 0.65, dt);
                let mouth = self.body.at + lift(ahead(self.body.yaw) * b.length * 0.75, b.high * 1.02);
                self.ball = self.ball.map(|o| Ball { at: mouth, velocity: Vec3::ZERO, was: o.at });
                if flat(h.at).distance(flat(self.body.at)) < 1.6 {
                    (self.mind, self.ball, self.again, self.joy) = (Mind::Follows, None, 9.0, 6.0);
                    self.bark(0.5, 1.15, out);
                } else if left < dt || self.stuck > 3.0 {
                    (self.mind, self.ball) = (Mind::Follows, None);
                }
            }
            Mind::Guards { at, left } => {
                // Between the two, but not far from the player.
                let foe = flat(at);
                let near = foe + (flat(self.body.at) - foe).normalize_or(Vec2::X) * RESPECT;
                let post = flat(h.at) + (near - flat(h.at)).clamp_length_max(9.0);
                let way = post - flat(self.body.at);
                if way.length() > 0.7 {
                    self.go(s, post, (way.length() * 2.5).min(kind.runs * 0.8), dt);
                } else {
                    self.body.face(yaw_of(foe - flat(self.body.at)), b.quick * dt);
                    self.body.tread(b, s.solids, Vec2::ZERO, 0.0, dt);
                    self.body.take(if self.call > 0.15 { Pose::Call } else { Pose::Stand });
                }
                self.bark(0.95, 0.92, out);
                self.mind = if left < dt { Mind::Follows } else { Mind::Guards { at, left: left - dt } };
            }
            Mind::Rides | Mind::Stunned(_) => {}
        }
    }

    /// On its feet towards a place, round what is in the way.
    fn go(&mut self, s: &Senses, to: Vec2, speed: f32, dt: f32) {
        let b = &self.kind().model.build;
        let here = flat(self.body.at);
        self.idle = 0.0;
        self.body.take(Pose::Stand);
        self.body.watch(None);
        let (way, speed) = match self.detour {
            Some((way, _, fast)) => (way, fast.max(speed)),
            None => (to - here, speed),
        };
        self.detour = self.detour.map(|d| (d.0, d.1 - dt, d.2)).filter(|d| d.1 > 0.0);
        let blocked = self.body.tread(b, s.solids, way, speed, dt);
        if blocked {
            self.stuck += dt;
            if self.detour.is_none() {
                // Along what is in the way: once to this side, once to the other, each time a little longer.
                self.side = -self.side;
                let out = Vec2::from_angle(self.side * 1.35).rotate((to - here).normalize_or(Vec2::Y));
                self.detour = Some((out, 0.5 + self.stuck * 0.5, speed));
            }
        } else if self.detour.is_none() {
            self.stuck = (self.stuck - dt * 0.5).max(0.0);
        }
    }

    /// Stands, and sits down after a moment; or lies and sleeps.
    fn rest(&mut self, s: &Senses, asleep: bool, dt: f32) {
        self.idle += dt;
        if let Some((way, left, fast)) = self.detour {
            self.detour = (left > dt).then_some((way, left - dt, fast));
            self.body.take(Pose::Stand);
            self.body.tread(&self.kind().model.build, s.solids, way, fast, dt);
            return;
        }
        self.stuck = (self.stuck - dt).max(0.0);
        self.body.take(match self.idle {
            _ if asleep => Pose::Sleep,
            t if t > 25.0 => Pose::Lie,
            t if t > 1.2 => Pose::Sit,
            _ => Pose::Stand,
        });
        self.body.tread(&self.kind().model.build, s.solids, Vec2::ZERO, 0.0, dt);
    }

    fn set_down(&mut self, at: Vec3) {
        (self.body.at, self.body.velocity, self.body.ground) = (at, Vec3::ZERO, Some(at.y));
        (self.body.pitch, self.body.roll, self.stuck, self.detour) = (0.0, 0.0, 0.0, None);
        self.body.put(Pose::Stand);
        // It did not fly here.
        self.body.keep(0.0);
    }

    /// To the player's heels by a way that nobody sees; not while either end of it is in the picture.
    fn catch_up(&mut self, h: &Hero, s: &Senses) {
        let seen = !s.hidden(self.body.at, 9.0) && s.far(self.body.at) < 90.0;
        if seen || !h.on_foot || h.swims {
            return;
        }
        let behind = -flat(s.forward).normalize_or(Vec2::Y);
        let radius = self.kind().model.build.radius;
        for i in 0..15 {
            let turn = [0.0, 0.5, -0.5, 1.0, -1.0][i % 5];
            let p = flat(h.at) + Vec2::from_angle(turn).rotate(behind) * [8.0, 12.0, 5.0][i / 5];
            let y = s.solids.ground(p, h.at.y + 1.0, 0.0);
            let good = (y - h.at.y).abs() < 1.5 && s.solids.walks(p, 0.4) && free(s.solids, p, y, radius);
            if good && s.hidden(lift(p, y), 3.0) {
                self.set_down(lift(p, y));
                self.body.yaw = yaw_of(flat(h.at) - p);
                return;
            }
        }
    }

    /// In the car, or out of it again.
    fn ride(&mut self, a: &Around, dt: f32) {
        self.body.velocity = Vec3::ZERO;
        let Some((seat, yaw)) = a.seat else {
            self.hop = None;
            self.mind = Mind::Follows;
            let at = match a.s.hero.filter(|h| h.on_foot && !h.swims) {
                Some(h) => self.beside_player(&h, &a.s),
                None => lift(flat(self.body.at), a.s.solids.ground(flat(self.body.at), self.body.at.y, 0.0)),
            };
            return self.set_down(at);
        };
        (self.body.pitch, self.body.roll, self.body.ground) = (0.0, 0.0, None);
        self.body.yaw = yaw;
        self.body.watch(None);
        // The tall ones have no room to sit up.
        self.body.take(if self.kind().model.build.high > 0.58 { Pose::Lie } else { Pose::Sit });
        self.hop = self.hop.map(|(from, t)| (from, t + dt / HOP_TAKES)).filter(|h| h.1 < 1.0);
        self.body.at = self.hop.map_or(seat, |(from, t)| from.lerp(seat, t) + Vec3::Y * 2.4 * t * (1.0 - t));
    }
    fn beside_player(&self, h: &Hero, s: &Senses) -> Vec3 {
        let radius = self.kind().model.build.radius;
        let ring = (0..12).map(|i| flat(h.at) + ahead(self.body.yaw + i as f32 * 0.52 + 2.6) * 1.5);
        let y = |p: Vec2| s.solids.ground(p, h.at.y + 0.6, 0.0);
        let clear = |p: &Vec2| s.movers.iter().all(|m| m.gap(*p) > 0.2);
        let mut good =
            ring.filter(|p| (y(*p) - h.at.y).abs() < 0.6 && s.solids.walks(*p, 0.3) && free(s.solids, *p, y(*p), radius) && clear(p));
        good.next().map_or(h.at, |p| lift(p, y(p)))
    }
    /// It sits in the car and has come to its place there: draw it on the car's seat of this very frame.
    pub fn is_seated(&self) -> bool {
        self.mind == Mind::Rides && self.hop.is_none()
    }

    /// The ball flies, bounces and rolls out.
    fn roll(&mut self, s: &Senses, dt: f32) {
        if matches!(self.mind, Mind::Brings { .. }) {
            return;
        }
        let Some(ball) = &mut self.ball else { return };
        ball.was = ball.at;
        ball.velocity.y -= 9.8 * dt;
        let step = ball.velocity * dt;
        let way = step.normalize_or_zero();
        let open = s.solids.sweep(ball.at, way, step.length(), BALL).max(0.0);
        ball.at += way * open;
        let floor = s.solids.ground(flat(ball.at), ball.at.y + 0.1, 0.0) + BALL;
        let wet = (s.swell)(flat(ball.at)) + BALL * 0.5;
        if ball.at.y <= wet {
            // It floats.
            (ball.at.y, ball.velocity) = (wet, ball.velocity * (1.0 - 2.0 * dt));
            ball.velocity.y = 0.0;
        } else if ball.at.y + ball.velocity.y.min(0.0) * dt <= floor + 0.02 {
            ball.at.y = ball.at.y.max(floor);
            let up = if ball.velocity.y < -1.0 { -0.55 * ball.velocity.y } else { 0.0 };
            let slow = if up > 0.0 { 0.8 } else { 1.0 - 1.4 * dt };
            ball.velocity = lift(flat(ball.velocity) * slow, up);
        } else if open < step.length() - 1e-4 {
            // Off a wall.
            ball.velocity = lift(flat(ball.velocity) * -0.4, ball.velocity.y);
        }
    }
    /// Where the ball is in the picture, a share of a step after the last but one.
    pub fn ball_between(&self, t: f32) -> Option<Vec3> {
        self.ball.map(|b| b.was.lerp(b.at, t))
    }
}
