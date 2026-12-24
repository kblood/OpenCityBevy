//! Stray dogs and cats. Each has a fear between 0 and 1 that grows when somebody comes fast or something bangs, and fades again: it
//! looks up, warns, backs away or bolts. Whoever is slow may stroke it; a dog then comes along for a while. Cats like garden walls.

use crate::{
    creature::{Creature, Kind, Luck, Pose, ahead, flat, left, lift, off_line, yaw_of},
    places::{Class, Places, free},
    wants::{Din, Hero, Mover, News, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::f32::consts::TAU;

pub const DOGS: usize = 2;
pub const CATS: usize = 3;
/// Farther from the camera than this a stray is forgotten; a friend is not forgotten so soon.
const GONE: f32 = 110.0;
/// From this near one can stroke it.
const HAND: f32 = 1.9;
/// How long a stroked dog comes along, in seconds.
const FRIENDS: f32 = 180.0;
/// So far off a dog that is nobody's cares for a whistle.
const WHISTLE: f32 = 18.0;
/// Fear: looks up, warns, bolts.
const ALERT: f32 = 0.25;
const WARNS: f32 = 0.5;
const BOLTS: f32 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mind {
    /// Sits, lies or stands for so many seconds.
    Rests(f32),
    Roams(Vec2),
    /// Away from there, for so many seconds; the way changes now and then.
    Bolts {
        from: Vec2,
        way: Vec2,
        left: f32,
        look: f32,
    },
    /// Faces somebody and barks or hisses.
    Warns {
        at: Vec2,
        left: f32,
    },
    /// A dog runs after somebody who runs.
    Chases {
        left: f32,
    },
    /// Goes with the player.
    Follows,
    /// In a leap to a place, a share of the way.
    Leaps {
        from: Vec3,
        to: Vec3,
        t: f32,
    },
    Stunned(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Pet {
    pub body: Creature,
    pub mind: Mind,
    pub fear: f32,
    /// Seconds it still is the player's friend.
    pub friend: f32,
    /// It was hurt: slower for so many seconds.
    pub sore: f32,
    home: Vec3,
    /// The garden wall it sits on, by number.
    wall: Option<usize>,
    /// Until it calls again.
    call: f32,
}

impl Pet {
    pub fn new(kind: Kind, at: Vec3, yaw: f32, luck: &mut Luck) -> Pet {
        let mut body = Creature::new(kind, at, yaw, luck);
        body.ground = Some(at.y);
        body.pose = if luck.unit() < 0.5 { Pose::Sit } else { Pose::Lie };
        let rest = luck.between(3.0, 12.0);
        Pet { body, mind: Mind::Rests(rest), fear: 0.0, friend: 0.0, sore: 0.0, home: at, wall: None, call: 0.0 }
    }
    fn dog(&self) -> bool {
        self.body.kind == Kind::Dog
    }
    pub fn stunned(&self) -> bool {
        matches!(self.mind, Mind::Stunned(_))
    }
    fn runs(&self) -> f32 {
        let fast = self.body.breed().map_or(7.6, |b| b.runs);
        if self.sore > 0.0 { fast * 0.55 } else { fast }
    }
    fn bolt(&mut self, from: Vec2, seconds: f32) {
        if !self.stunned() {
            let way = (flat(self.body.at) - from).normalize_or(ahead(self.body.yaw));
            self.mind = Mind::Bolts { from, way, left: seconds, look: 0.0 };
            self.friend = 0.0;
        }
    }
    /// Struck or shot at: down for a while, then it limps away.
    pub fn stun(&mut self, push: Vec3, seconds: f32, told: &mut Told) {
        if !self.stunned() {
            told.sound(if self.dog() { "yelp" } else { "hiss" }, self.body.at, 0.9, self.body.voice());
        }
        self.body.velocity = push.clamp_length_max(7.0);
        self.mind = Mind::Stunned(seconds);
        (self.wall, self.fear, self.friend, self.sore) = (None, 1.0, 0.0, seconds + 45.0);
    }
    fn calls(&mut self, luck: &mut Luck, told: &mut Told) {
        if self.call > 0.0 {
            return;
        }
        let (name, volume) = if self.dog() { ("bark", 0.9) } else { ("hiss", 0.6) };
        self.call = if self.dog() { luck.between(0.35, 0.9) } else { luck.between(2.0, 3.5) };
        told.sound(name, self.body.at + Vec3::Y * 0.4, volume, luck.between(0.9, 1.15) * self.body.voice() / self.body.size);
    }
}

/// A vehicle that will hit something at this place soon.
pub(crate) fn runs_down(m: &Mover, p: Vec2) -> bool {
    m.is_vehicle() && m.speed() > 2.0 && m.nears(p) > 1.0 && m.misses(p) < 1.2 && m.gap(p) < 2.0 + m.speed() * 1.1
}

/// Keeps an animal on its feet out of people and vehicles; a fast one knocks it over. Returns the blow.
pub fn bumped(body: &mut Creature, solids: &World, movers: &[Mover]) -> Option<Vec3> {
    shoved(&mut body.at, body.yaw, solids, movers, true)
}
/// The same for a place alone. Without `people` it lets them walk through.
pub fn shoved(at: &mut Vec3, yaw: f32, solids: &World, movers: &[Mover], people: bool) -> Option<Vec3> {
    let p = flat(*at);
    for m in movers.iter().filter(|m| people || m.is_vehicle()) {
        let (radius, gap) = (if m.is_vehicle() { 0.24 } else { 0.14 }, m.gap(p));
        let high = if m.is_vehicle() { m.at.y + m.half.y * 2.0 } else { m.at.y + 1.7 };
        if gap > radius || at.y > high || m.at.y > at.y + 0.6 {
            continue;
        }
        if m.is_vehicle() && m.speed() > 3.0 && m.nears(p) > 0.0 {
            return Some(m.velocity * 0.6 + Vec3::Y * 2.5);
        }
        let out = if m.is_vehicle() {
            let side = left(ahead(m.yaw));
            side * (p - flat(m.at)).dot(side).signum()
        } else {
            (p - flat(m.at)).normalize_or(ahead(yaw))
        };
        let to = solids.slide(p + out * (radius - gap).min(0.12), 0.18, at.y + 0.25, at.y + 0.6).0;
        if solids.walks(to, 0.1) {
            *at = lift(to, at.y);
        }
    }
    None
}

/// The way out of a danger that has the most room, not across a wall.
fn way_out(solids: &World, at: Vec3, from: Vec2) -> Vec2 {
    let away = (flat(at) - from).normalize_or(Vec2::Y);
    let start = at + Vec3::Y * 0.45;
    let room = |turn: f32| {
        let way = Vec2::from_angle(turn).rotate(away);
        let open = solids.sweep(start, lift(way, 0.0), 9.0, 0.2);
        let dry = if solids.walks(flat(at) + way * 5.0, 0.3) { 1.0 } else { 0.2 };
        (way, open * dry * (1.3 + turn.cos()))
    };
    let ways = [0.0, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9].map(room);
    ways.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(away, |w| w.0)
}

#[derive(Clone, Debug)]
pub struct Pets {
    pub list: Vec<Pet>,
    luck: Luck,
}

impl Pets {
    pub fn new(seed: u64) -> Pets {
        Pets { list: Vec::new(), luck: Luck(seed) }
    }

    pub fn plan(&mut self, s: &Senses, places: &Places, fresh: bool) {
        self.list.retain(|p| {
            let far = s.far(p.body.at);
            let gone = if p.friend > 0.0 { far > GONE * 1.6 } else { far > GONE || far > 60.0 && (fresh || s.hidden(p.body.at, 60.0)) };
            !gone
        });
        let near = if fresh { 7.0 } else { 24.0 };
        for (kind, most) in [(Kind::Dog, DOGS), (Kind::Cat, CATS)] {
            if self.list.iter().filter(|p| p.body.kind == kind).count() >= most {
                continue;
            }
            // Most streets have no garden wall: there every cat is on the ground.
            let wall = || places.walls.iter().any(|w| (near..=52.0).contains(&s.far(w.middle())));
            let on_wall = kind == Kind::Cat && self.luck.unit() < 0.7 && wall();
            let (mut found, mut count) = (None, 0);
            let walls = places.walls.iter().enumerate().filter(|_| on_wall).map(|(i, w)| (w.middle(), Some(i)));
            let alleys = places.alleys.iter().filter(|_| !on_wall).map(|a| (*a, None));
            let open = places.sites.iter().filter(|c| !on_wall && c.class == Class::Ground).map(|c| (c.spots[c.spots.len() - 1], None));
            for (at, wall) in walls.chain(alleys).chain(open) {
                let far = s.far(at);
                let alone = |p: &Pet| flat(p.body.at).distance(flat(at)) > 14.0;
                if far < near || far > 52.0 || !(fresh || s.hidden(at, near)) || !self.list.iter().all(alone) {
                    continue;
                }
                if s.movers.iter().any(|m| m.gap(flat(at)) < 4.0) {
                    continue;
                }
                count += 1;
                if self.luck.below(count) == 0 {
                    found = Some((at, wall));
                }
            }
            if let Some((at, wall)) = found {
                let yaw = wall.map_or(self.luck.between(-3.1, 3.1), |w| yaw_of(flat(places.walls[w].b - places.walls[w].a)) + 1.57);
                let mut pet = Pet::new(kind, at, yaw, &mut self.luck);
                pet.wall = wall;
                self.list.push(pet);
            }
        }
    }

    pub fn hear(&mut self, at: Vec3, din: Din, told: &mut Told) {
        for p in &mut self.list {
            let far = p.body.at.distance(at);
            let reach = din.reach();
            if far > reach || p.stunned() {
                continue;
            }
            let start = match din {
                Din::Shot | Din::Blast => 1.4,
                Din::Crash => 0.9,
                Din::Horn | Din::Siren => 0.6,
            };
            p.fear = (p.fear + start * (1.1 - far / reach)).min(1.0);
            if p.fear > BOLTS {
                p.bolt(flat(at), 4.0 + 4.0 * self.luck.unit());
            } else if p.dog() && matches!(p.mind, Mind::Rests(_) | Mind::Roams(_)) {
                p.mind = Mind::Warns { at: flat(at), left: 2.5 };
                p.calls(&mut self.luck, told);
            }
        }
    }

    /// Somebody whistles there. A dog that is the player's friend comes back to them; of the others some come to have a look, and
    /// some say something. A cat has heard it, and that is all.
    pub fn whistled(&mut self, at: Vec3, places: &Places, told: &mut Told) {
        for p in self.list.iter_mut().filter(|p| p.dog() && p.body.at.distance(at) < WHISTLE) {
            let calm = p.sore <= 0.0 && p.fear < WARNS && matches!(p.mind, Mind::Rests(_) | Mind::Roams(_) | Mind::Follows);
            if !calm {
                continue;
            }
            if p.friend > 0.0 {
                p.mind = Mind::Follows;
                continue;
            }
            // Up to a polite distance.
            let to = flat(at) + (flat(p.body.at) - flat(at)).clamp_length_max(1.7);
            if self.luck.unit() < 0.5 && !places.no_goal(to) {
                p.mind = Mind::Roams(to);
            } else {
                (p.mind, p.body.pose) = (Mind::Rests(4.0), Pose::Stand);
                p.calls(&mut self.luck, told);
            }
        }
    }

    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> bool {
        let mut touched = false;
        for p in &mut self.list {
            if off_line(p.body.middle(), from, to) < p.body.girth().0 {
                p.stun((to - from).normalize_or_zero() * 2.0, self.luck.between(12.0, 18.0), told);
                touched = true;
            }
        }
        touched
    }

    /// A fist or a bat at a place.
    pub fn blow(&mut self, at: Vec3, reach: f32, told: &mut Told) -> bool {
        let near = |p: &&mut Pet| p.body.middle().distance(at) < reach;
        let Some(p) = self.list.iter_mut().filter(near).min_by(|a, b| a.body.at.distance(at).total_cmp(&b.body.at.distance(at))) else {
            return false;
        };
        let push = lift((flat(p.body.at) - flat(at)).normalize_or_zero() * 2.0, 1.0);
        p.stun(push, self.luck.between(8.0, 12.0), told);
        true
    }

    /// The nearest stray at hand, by number.
    fn at_hand(&self, hero: &Hero) -> Option<usize> {
        let far = |p: &Pet| flat(p.body.at).distance(flat(hero.at));
        let fits = |p: &Pet| {
            let high = p.body.at.y - hero.at.y;
            let busy = matches!(p.mind, Mind::Stunned(_) | Mind::Bolts { .. } | Mind::Leaps { .. } | Mind::Chases { .. });
            !busy && far(p) < HAND && (-0.6..2.0).contains(&high)
        };
        let near = self.list.iter().enumerate().filter(|(_, p)| fits(p));
        near.min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|p| p.0)
    }

    /// What the player reads who stands beside one.
    pub fn offer(&self, hero: &Hero) -> Option<&'static str> {
        let p = &self.list[self.at_hand(hero)?];
        Some(match (p.dog(), p.fear < ALERT + 0.1) {
            (true, true) if p.friend > 0.0 => "E  TELL THE DOG TO STAY",
            (true, true) => "E  STROKE THE DOG",
            (false, true) => "E  STROKE THE CAT",
            (true, false) => "THE DOG IS AFRAID · GO SLOWLY, OR CROUCH",
            (false, false) => "THE CAT IS AFRAID · GO SLOWLY, OR CROUCH",
        })
    }

    /// The player presses the key.
    pub fn stroke(&mut self, hero: &Hero, told: &mut Told) {
        let Some(i) = self.at_hand(hero) else { return };
        let p = &mut self.list[i];
        if p.fear >= ALERT + 0.1 {
            return;
        }
        p.fear = 0.0;
        if p.friend > 0.0 {
            (p.friend, p.mind, p.home) = (0.0, Mind::Rests(20.0), p.body.at);
            p.body.pose = Pose::Sit;
            told.add(News::Reply("THE DOG STAYS HERE"));
        } else if p.dog() {
            (p.friend, p.mind) = (FRIENDS, Mind::Follows);
            told.sound("bark", p.body.at, 0.5, 1.25 * p.body.voice());
            told.add(News::Reply("THE DOG COMES WITH YOU FOR A WHILE"));
        } else {
            p.mind = Mind::Rests(12.0);
            p.body.pose = Pose::Sit;
            told.sound("purr", p.body.at, 0.7, 1.0);
        }
    }

    pub fn step(&mut self, s: &Senses, places: &Places, told: &mut Told, dt: f32) {
        for p in &mut self.list {
            p.body.keep();
            p.body.tail = if p.friend > 0.0 {
                1.0
            } else if p.dog() {
                0.35
            } else {
                0.15
            };
            let luck = &mut self.luck;
            p.call = (p.call - dt).max(0.0);
            p.sore = (p.sore - dt).max(0.0);
            if !matches!(p.mind, Mind::Stunned(_) | Mind::Leaps { .. }) {
                feel(p, s, dt);
            }
            act(p, s, places, luck, told, dt);
            // A cat without a worry says so now and then.
            let calm = !p.dog() && p.call <= 0.0 && p.fear < 0.2 && matches!(p.mind, Mind::Rests(_) | Mind::Roams(_));
            if calm && s.eye.distance(p.body.at) < 16.0 && luck.often(0.05, dt) {
                p.call = 3.0;
                told.sound("meow", p.body.at, 0.7, luck.between(0.92, 1.12) * p.body.voice());
            }
            if p.wall.is_none()
                && !matches!(p.mind, Mind::Stunned(_) | Mind::Leaps { .. })
                && let Some(push) = bumped(&mut p.body, s.solids, s.movers)
            {
                p.stun(push, luck.between(12.0, 18.0), told);
            }
        }
    }
}

/// Fear of who comes too near too fast, and of cars.
fn feel(p: &mut Pet, s: &Senses, dt: f32) {
    let here = flat(p.body.at);
    let mut most: Option<(f32, &Mover)> = None;
    for m in s.movers.iter().filter(|m| (m.at.y - p.body.at.y).abs() < 3.0) {
        if p.wall.is_none() && runs_down(m, here) {
            // Off the road, across the way it comes.
            let side = left(ahead(m.yaw));
            let out = side * (here - flat(m.at)).dot(side).signum();
            p.fear = p.fear.max(BOLTS);
            if !matches!(p.mind, Mind::Bolts { .. }) {
                p.mind = Mind::Bolts { from: here - out * 6.0, way: out, left: 1.4, look: 1.0 };
            }
            return;
        }
        if m.is_vehicle() || m.player && p.friend > 0.0 {
            continue;
        }
        let gap = m.gap(here);
        let comfort = if p.wall.is_some() {
            1.0
        } else if p.dog() {
            2.6
        } else {
            3.2
        };
        let nears = m.nears(here).max(0.0);
        // Who strolls is nothing much; who runs is.
        let reach = comfort + (nears - 1.0).max(0.0) * 1.6;
        let fright = (1.0 - gap / reach) * (0.12 + 0.4 * nears) * if m.low { 0.35 } else { 1.0 };
        let fright = if p.friend > 0.0 { fright * 0.3 } else { fright };
        if fright > 0.0 && most.is_none_or(|b| fright > b.0) {
            most = Some((fright, m));
        }
    }
    let Some((fright, m)) = most else {
        p.fear = (p.fear - 0.16 * dt).max(0.0);
        p.body.look *= 1.0 - (3.0 * dt).min(1.0);
        return;
    };
    p.fear = (p.fear + (fright * 1.5 - 0.2) * dt).clamp(0.0, 1.0);
    let at = flat(m.at);
    if matches!(p.mind, Mind::Chases { .. }) {
        p.fear = p.fear.min(WARNS);
        return;
    }
    if p.fear > ALERT || fright > 0.05 {
        p.body.watch(at);
    }
    if p.fear > BOLTS {
        if !matches!(p.mind, Mind::Bolts { .. }) {
            // A dog does not run from everybody who runs: now and then it runs after them.
            if p.dog() && m.speed() > 3.5 && p.sore <= 0.0 && p.body.coat.is_multiple_of(2) {
                p.mind = Mind::Chases { left: 6.0 };
                p.fear = WARNS;
            } else {
                p.bolt(at, 3.5);
            }
        }
    } else if p.fear > WARNS && matches!(p.mind, Mind::Rests(_) | Mind::Roams(_)) {
        p.mind = Mind::Warns { at, left: 2.0 };
    }
}

fn act(p: &mut Pet, s: &Senses, places: &Places, luck: &mut Luck, told: &mut Told, dt: f32) {
    let here = flat(p.body.at);
    match p.mind {
        Mind::Rests(left) => {
            if left < dt && s.night() && p.friend <= 0.0 && p.dog() && !places.on_road(here) {
                p.mind = Mind::Rests(20.0);
                p.body.pose = Pose::Lie;
            } else if left < dt {
                p.mind = next(p, s, places, luck);
            } else {
                p.mind = Mind::Rests(left - dt);
            }
            p.body.velocity = Vec3::ZERO;
            if p.wall.is_none() {
                p.body.tread(s.solids, Vec2::ZERO, 0.0, dt);
            }
        }
        Mind::Roams(to) => {
            p.body.pose = Pose::Stand;
            let way = to - here;
            let speed = if p.dog() { 1.5 } else { 1.0 };
            let blocked = if let Some(w) = p.wall {
                // Along the top, one paw before the other.
                let top = places.walls[w].nearest(here + way.clamp_length_max(1.0) * speed * dt);
                p.body.face(yaw_of(way), 5.0 * dt);
                let gone = top.distance(p.body.at);
                let stride = p.body.breed().map_or(0.4, |b| b.model.build.stride(speed)) * p.body.size;
                (p.body.at, p.body.phase) = (top, p.body.phase + gone / stride * TAU);
                p.body.velocity = lift(way.normalize_or_zero() * gone / dt, 0.0);
                gone < 0.2 * speed * dt
            } else {
                p.body.tread(s.solids, way, speed, dt)
            };
            if blocked || way.length() < 0.3 {
                // Not in the middle of the street.
                (p.mind, p.body.pose) = if places.on_road(here) {
                    (Mind::Rests(0.5), Pose::Stand)
                } else {
                    (Mind::Rests(luck.between(4.0, 14.0)), rest_pose(luck))
                };
            }
        }
        Mind::Bolts { from, mut way, left, look } => {
            p.body.pose = Pose::Stand;
            if let Some(w) = p.wall.take() {
                // Down on the far side.
                let wall = &places.walls[w];
                let across = left_of(wall.b - wall.a);
                let across = if across.dot(here - from) < 0.0 { -across } else { across };
                let ground = |side: Vec2| (here + side * 1.1, s.solids.ground(here + side * 1.1, p.body.at.y, 0.0));
                let good = |side: Vec2| free(s.solids, ground(side).0, ground(side).1, 0.15);
                let side = if good(across) || !good(-across) { across } else { -across };
                let (to, y) = ground(side);
                p.mind = Mind::Leaps { from: p.body.at, to: lift(to, y), t: 0.0 };
                p.body.yaw = yaw_of(side);
                return;
            }
            let mut look = look - dt;
            if look < 0.0 {
                look = 0.5;
                // Up a garden wall, if there is one: up there a cat is safe.
                if !p.dog()
                    && p.sore <= 0.0
                    && let Some((i, top)) = wall_near(places, p.body.at, from)
                {
                    p.wall = Some(i);
                    p.home = top;
                    p.mind = Mind::Leaps { from: p.body.at, to: top, t: 0.0 };
                    p.body.yaw = yaw_of(flat(top) - here);
                    return;
                }
                way = way_out(s.solids, p.body.at, from);
            }
            if p.body.tread(s.solids, way, p.runs(), dt) {
                look = 0.0;
            }
            let left = left - dt;
            p.mind = Mind::Bolts { from, way, left, look };
            if left < 0.0 && here.distance(from) > 11.0 || left < -8.0 {
                (p.fear, p.home) = (ALERT, p.body.at);
                p.mind = Mind::Rests(if p.friend > 0.0 || places.on_road(here) { 0.0 } else { luck.between(5.0, 12.0) });
            }
        }
        Mind::Warns { at, left } => {
            p.body.pose = if p.call > 0.12 || !p.dog() { Pose::Call } else { Pose::Stand };
            p.calls(luck, told);
            p.body.face(yaw_of(at - here), 5.0 * dt);
            if p.wall.is_none() {
                let back = if here.distance(at) < 3.0 { (here - at).normalize_or_zero() * 0.5 * dt } else { Vec2::ZERO };
                let to = s.solids.slide(here + back, 0.2, p.body.at.y + 0.25, p.body.at.y + 0.6).0;
                if s.solids.walks(to, 0.2) {
                    p.body.at = lift(to, p.body.at.y);
                }
            }
            p.mind = if left < dt { Mind::Rests(4.0) } else { Mind::Warns { at, left: left - dt } };
            if left < dt {
                p.body.pose = Pose::Stand;
            }
        }
        Mind::Chases { left } => {
            // After the nearest who runs; it never bites.
            let runner = s.movers.iter().filter(|m| !m.is_vehicle() && m.speed() > 2.0);
            let runner = runner.min_by(|a, b| a.gap(here).total_cmp(&b.gap(here))).filter(|m| m.gap(here) < 18.0);
            let Some(m) = runner.filter(|_| left > 0.0) else {
                p.mind = Mind::Warns { at: here + ahead(p.body.yaw), left: 1.5 };
                return;
            };
            let way = flat(m.at) - here;
            p.body.pose = Pose::Stand;
            p.calls(luck, told);
            let speed = if way.length() > 2.4 { (p.runs() * 0.8).min(6.2) } else { 0.0 };
            p.body.tread(s.solids, way, speed, dt);
            p.mind = Mind::Chases { left: left - dt };
        }
        Mind::Follows => {
            p.friend -= dt;
            let Some(h) = s.hero.filter(|h| p.friend > 0.0 && flat(h.at).distance(here) < 45.0) else {
                (p.friend, p.home) = (0.0, p.body.at);
                p.mind = Mind::Rests(10.0);
                p.body.pose = Pose::Sit;
                return;
            };
            let way = flat(h.at) - here;
            let far = way.length();
            // It lets the player go first, and sits when nothing happens.
            let speed = if far > 2.4 { ((far - 1.6) * 1.6).clamp(1.2, p.runs()) } else { 0.0 };
            if speed > 0.0 {
                p.body.pose = Pose::Stand;
                p.body.tread(s.solids, way, speed, dt);
            } else {
                p.body.tread(s.solids, Vec2::ZERO, 0.0, dt);
                p.body.pose = Pose::Sit;
                p.body.watch(flat(h.at));
            }
        }
        Mind::Leaps { from, to, t } => {
            let t = (t + dt / (0.28 + 0.05 * from.distance(to))).min(1.0);
            let high = (to.y - from.y).max(0.0) + 0.35;
            p.body.at = from.lerp(to, t) + Vec3::Y * high * 4.0 * t * (1.0 - t) * 0.5;
            p.body.velocity = (to - from) * 2.0;
            p.body.pose = Pose::Stand;
            p.body.pitch = (1.0 - 2.0 * t) * 0.6;
            p.body.phase = 1.2;
            p.mind = Mind::Leaps { from, to, t };
            if t >= 1.0 {
                (p.body.at, p.body.pitch, p.body.velocity) = (to, 0.0, Vec3::ZERO);
                p.body.ground = Some(to.y);
                p.mind = if p.wall.is_some() {
                    p.body.pose = Pose::Sit;
                    p.fear = p.fear.min(0.4);
                    Mind::Rests(luck.between(10.0, 30.0))
                } else {
                    Mind::Bolts { from: flat(from), way: flat(to - from).normalize_or(Vec2::Y), left: 2.0, look: 0.8 }
                };
            }
        }
        Mind::Stunned(left) => {
            p.body.slump(s.solids, dt);
            p.mind = Mind::Stunned(left - dt);
            if left < dt {
                p.body.pose = Pose::Stand;
                p.bolt_after(luck);
            }
        }
    }
}

fn left_of(way: Vec3) -> Vec2 {
    left(flat(way).normalize_or(Vec2::Y))
}

impl Pet {
    /// Up again, and away from where it was hurt.
    fn bolt_after(&mut self, luck: &mut Luck) {
        self.mind = Mind::Rests(0.0);
        self.fear = BOLTS;
        self.bolt(flat(self.body.at) - ahead(self.body.yaw) * 3.0, luck.between(4.0, 7.0));
    }
}

fn rest_pose(luck: &mut Luck) -> Pose {
    [Pose::Sit, Pose::Lie, Pose::Stand, Pose::Low][luck.below(4)]
}

/// What it does when it has rested. It may cross a street, but it has nothing to look for on it.
fn next(p: &mut Pet, s: &Senses, places: &Places, luck: &mut Luck) -> Mind {
    if p.friend > 0.0 {
        return Mind::Follows;
    }
    let home = places.kerb(flat(p.home));
    for _ in 0..6 {
        let far = if p.wall.is_some() { 3.0 } else { 9.0 };
        let to = home + ahead(luck.between(-3.1, 3.1)) * luck.between(1.0, far);
        if p.wall.is_some() || !places.no_goal(to) && free(s.solids, to, p.body.at.y, 0.3) && s.solids.walks(to, 0.4) {
            return Mind::Roams(to);
        }
    }
    if p.wall.is_none() && places.on_road(flat(p.body.at)) {
        return Mind::Roams(home);
    }
    p.body.pose = rest_pose(luck);
    Mind::Rests(luck.between(4.0, 10.0))
}

/// The nearest garden wall a cat can jump on from here, not towards the danger.
fn wall_near(places: &Places, at: Vec3, danger: Vec2) -> Option<(usize, Vec3)> {
    let here = flat(at);
    let tops = places.walls.iter().enumerate().map(|(i, w)| (i, w.nearest(here)));
    let good = tops.filter(|(_, top)| {
        let way = flat(*top) - here;
        way.length() < 2.8 && top.y - at.y < 2.8 && top.y > at.y && way.dot(here - danger) > -0.5
    });
    good.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
}
