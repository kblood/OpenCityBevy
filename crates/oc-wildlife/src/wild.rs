//! The animals of the open country and the wetland. They live in small groups by a home, do what the hour asks for, and notice
//! somebody by sight and by noise: whoever creeps up downwind of nothing but patience gets near.

use crate::{
    creature::{Creature, Kind, Luck, Pose, ahead, flat, left, lift, off_line, turn, way_out, yaw_of},
    places::{Places, Site},
    wants::{BACKS, Din, Hero, Mover, News, Senses, Told, between},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind as Stuff, Obb};
use std::f32::consts::{PI, TAU};

/// So many groups and animals at once, the panther not counted.
pub const BANDS: usize = 6;
pub const BEASTS: usize = 26;
/// Both for the low, the middle and the high quality. Whoever is here already stays until the player is far off.
pub const LEVELS: [(usize, usize); 3] = [(4, 17), (BANDS, BEASTS), (8, 34)];
/// Groups come within the first distance of the camera, and go beyond the second.
const NEAR: f32 = 150.0;
const GONE: f32 = 205.0;
/// Nobody sees one come nearer than this, and in sight only beyond the other.
const UNSEEN: f32 = 28.0;
const FAR_SEEN: f32 = 118.0;
/// Beyond this they are moved every fourth step.
const COARSE: f32 = 95.0;
/// Who fled stays away so long.
const AWAY: f32 = 100.0;
/// Where one is hit, as a share of how wide it is: nearer to the middle than this it falls at once.
const CLEAN: f32 = 0.55;
/// So long one that was hit badly still runs, and how much slower.
const WOUNDED: (f32, f32) = (8.0, 15.0);
const LAME: f32 = 0.62;
/// One that is hit comes at whoever is nearer than this.
const TURNS: f32 = 22.0;
/// Homes that lost one are empty for so long.
const SHY_OF: f32 = 420.0;
/// A step into soft ground every so many metres, and only that near to the camera, unless the animal is wounded.
const STRIDE: f32 = 2.4;
const PRINTS: f32 = 75.0;
/// Numbers under this belong to the hunt's own animals.
const FIRST: u32 = 1000;
/// How long one lies after a blow, and how long an animal may stand on a road.
const STUNNED: f32 = 9.0;
const ON_ROAD: f32 = 6.0;
/// So deep an otter dives.
const UNDER: f32 = 0.9;
/// The noticing at which one looks up, and at which it runs.
pub const UP: f32 = 0.35;

/// Slower than this somebody does not worry a pony.
const CALM: f32 = 2.3;

/// What sets one kind apart from another.
#[derive(Clone, Copy, Debug)]
struct Nature {
    walk: f32,
    run: f32,
    /// How far it sees somebody who walks upright in the open by day.
    eyes: f32,
    /// How well it hears; 1 is like a person.
    ears: f32,
    /// Nearer than this is too near.
    space: f32,
}
fn nature(kind: Kind) -> Nature {
    let n = |walk, run, eyes, ears, space| Nature { walk, run, eyes, ears, space };
    match kind {
        Kind::Deer => n(1.0, 10.5, 58.0, 1.4, 10.0),
        Kind::Boar => n(0.9, 7.6, 30.0, 1.3, 9.0),
        Kind::Piglet => n(1.0, 6.6, 20.0, 1.2, 6.0),
        Kind::Fox => n(1.3, 9.0, 46.0, 1.6, 9.0),
        Kind::Rabbit => n(0.9, 8.4, 30.0, 1.5, 4.0),
        Kind::Armadillo => n(0.5, 3.4, 10.0, 0.9, 2.0),
        Kind::Otter => n(1.1, 3.0, 30.0, 1.1, 6.0),
        Kind::Bear => n(1.0, 8.2, 32.0, 1.2, 11.0),
        Kind::Panther => n(1.3, 12.0, 90.0, 1.6, 55.0),
        Kind::Pony => n(1.1, 10.5, 42.0, 1.1, 5.0),
        _ => n(0.4, 1.0, 6.0, 0.5, 2.0),
    }
}
/// How long one of an ordinary size is, in metres.
fn long(kind: Kind) -> f32 {
    match kind {
        Kind::Deer => 1.4,
        Kind::Boar => 1.55,
        Kind::Rabbit => 0.35,
        Kind::Bear => 1.9,
        Kind::Panther => 1.7,
        Kind::Pony => 1.9,
        _ => 0.7,
    }
}
/// Whose feet can be read on the ground.
fn leaves(kind: Kind) -> bool {
    matches!(kind, Kind::Deer | Kind::Boar | Kind::Rabbit | Kind::Bear)
}
/// So many old prints lead to a home.
const OLD: usize = 14;

/// These go for somebody rather than away.
fn brave(kind: Kind) -> bool {
    matches!(kind, Kind::Boar | Kind::Bear)
}

/// Whether a kind is about at this hour and in this weather. The others are always there, if only asleep.
fn about(site: &Site, s: &Senses) -> bool {
    let h = s.hour;
    match site.kind {
        _ if site.road.is_some() && site.kind == Kind::Deer => between(h, 18.0, 21.5) || between(h, 4.5, 7.5),
        Kind::Rabbit => between(h, 4.5, 10.5) || between(h, 16.0, 22.5),
        Kind::Fox => between(h, 17.5, 8.5),
        Kind::Armadillo => between(h, 18.0, 7.0) || s.rain > 0.2,
        Kind::Otter => between(h, 5.5, 20.5),
        Kind::Bear => between(h, 16.5, 9.0),
        Kind::Snake => between(h, 7.0, 20.0) && s.rain < 0.3 && !s.cold(),
        _ => true,
    }
}
/// Whether it lies down now: deer in the heat of the day and in the depth of the night, boar by day, ponies at night.
fn rests(kind: Kind, s: &Senses) -> bool {
    match kind {
        Kind::Deer => between(s.hour, 11.0, 15.5) || between(s.hour, 23.0, 4.0) || s.rain > 0.5,
        Kind::Boar | Kind::Piglet => between(s.hour, 9.5, 16.5),
        Kind::Pony => between(s.hour, 22.5, 5.0),
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    /// Stands, eats, looks round, or lies.
    Idle,
    Go(Vec2),
    /// Quite still, looks at what it has noticed.
    Alert,
    Flee,
    /// Shows somebody that they are too near.
    Bluff,
    /// Runs at somebody.
    Charge,
    /// Turns away with dignity.
    Leave,
    Stunned,
    /// Of a shot, with a licence for it. It lies there until somebody takes it.
    Dead,
    Curled,
    /// A fox jumps at something in the grass.
    Pounce,
    /// To the road, there, and back.
    ToRoad,
    OnRoad,
    /// An otter under water.
    Dive,
}

#[derive(Clone, Copy, Debug)]
pub struct Beast {
    pub body: Creature,
    pub doing: Doing,
    /// Seconds left of that.
    left: f32,
    /// How much of somebody it has noticed: above 1 it is sure.
    pub wary: f32,
    /// Where that was.
    seen: Vec2,
    /// How well it knows the player by now: only a pony ever gets to 1.
    pub trust: f32,
    /// The way it runs.
    way: Vec2,
    luck: Luck,
    /// The same for as long as it lives; 0 until it has one.
    pub id: u32,
    /// Seconds until it falls: it was hit, but not well.
    pub hurt: Option<f32>,
    /// Where its last print is.
    trod: Vec2,
    /// Dead, and moved about by somebody; and shut away in a car.
    hauled: bool,
    pub hidden: bool,
}

#[derive(Clone, Debug)]
pub struct Band {
    pub site: Site,
    pub all: Vec<Beast>,
    /// Until it goes for somebody again.
    peace: f32,
    /// Until it goes to the road.
    road: f32,
}

#[derive(Clone, Debug)]
pub struct Wild {
    pub bands: Vec<Band>,
    /// How many bands and animals there may be: one of [`LEVELS`]. Those of a hunt come on top.
    pub most: (usize, usize),
    /// Game that was shot, until somebody has taken it.
    pub dead: Vec<Beast>,
    /// The number of the next animal.
    next: u32,
    /// Old tracks of those who just came.
    tracks: Vec<News>,
    /// At most one, and seldom.
    pub panther: Option<Beast>,
    /// Seconds until there may be another one.
    pub shy: f32,
    /// A home that is wanted at the next plan, whatever else is there: for trying things out.
    pub asked: Option<Site>,
    /// Homes left empty, and for how long.
    empty: Vec<(u32, f32)>,
    /// Cars that wait already.
    waits: Vec<(u64, f32)>,
    tick: u32,
    luck: Luck,
    /// What the player has been told once.
    told: u32,
}

/// How strongly somebody is noticed, a second.
fn notice(b: &Creature, m: &Mover, s: &Senses, places: &Places) -> f32 {
    let n = nature(b.kind);
    let to = flat(m.at) - b.here();
    let d = to.length();
    let heard = (1.0 - d / (m.loud() * n.ears)).max(0.0) * 1.6;
    let smelt = if m.player && !m.is_vehicle() { s.hunt.smells(flat(m.at), b.here()) } else { 0.0 };
    let mut eyes = n.eyes * (1.0 - 0.55 * s.fog) * (1.0 - 0.25 * s.rain);
    if s.night() {
        eyes *= 0.4;
    }
    if m.low {
        eyes *= if places.cover(flat(m.at)) { 0.16 } else { 0.42 };
    }
    if m.speed() < 0.3 {
        eyes *= 0.55;
    }
    if m.player {
        eyes *= s.hunt.shown;
    }
    // Behind it is hardly seen.
    if ahead(b.yaw + b.look).dot(to) < -0.35 * d {
        eyes *= 0.25;
    }
    let mut seen = (1.0 - d / eyes).max(0.0) * 1.1;
    if seen > 0.0 {
        let from = b.at + Vec3::Y * 0.5;
        let open = s.solids.sweep(from, (lift(flat(m.at), m.at.y + 0.6) - from).normalize_or_zero(), d, 0.0);
        if open < d - 0.6 {
            seen = 0.0;
        }
    }
    heard + seen + smelt
}

impl Beast {
    fn new(kind: Kind, at: Vec3, luck: &mut Luck) -> Beast {
        let yaw = luck.between(-PI, PI);
        let own = Luck(u64::from(luck.roll()) << 20 | u64::from(luck.roll()));
        Beast {
            body: Creature::new(kind, at, yaw, luck),
            doing: Doing::Idle,
            left: luck.between(0.5, 6.0),
            wary: 0.0,
            seen: Vec2::ZERO,
            trust: 0.0,
            way: ahead(yaw),
            luck: own,
            id: 0,
            hurt: None,
            trod: flat(at),
            hauled: false,
            hidden: false,
        }
    }
    fn start(&mut self, doing: Doing, seconds: f32) {
        (self.doing, self.left) = (doing, seconds);
    }
    fn flee(&mut self, from: Vec2, s: &Senses) {
        self.seen = from;
        self.wary = self.wary.max(1.0);
        self.way = way_out(s.solids, self.body.at, from);
        let seconds = self.luck.between(4.0, 7.0);
        self.start(Doing::Flee, seconds);
    }
    /// Struck by something: it lies for a while. Nothing worse ever happens to it.
    fn fall(&mut self, push: Vec3, told: &mut Told) {
        self.body.velocity = push.clamp_length_max(9.0);
        self.start(Doing::Stunned, STUNNED);
        self.wary = 1.0;
        told.sound("body", self.body.at, 0.7, 1.0);
        told.add(News::Dust { at: self.body.at, size: 0.7 });
    }
    pub fn down(&self) -> bool {
        matches!(self.doing, Doing::Stunned | Doing::Dead)
    }
    fn shot(&self, dead: bool) -> News {
        let (kind, size) = (self.body.kind, long(self.body.kind) * self.body.size);
        News::Shot { kind, id: self.id, size, at: self.body.at, dead }
    }
    /// It falls and lies still.
    fn die(&mut self, push: Vec3, told: &mut Told) {
        self.fall(push, told);
        (self.doing, self.hurt) = (Doing::Dead, None);
        told.add(self.shot(true));
    }
    /// Its feet leave something to follow, if it is worth following.
    fn tread_on(&mut self, s: &Senses, told: &mut Told) {
        let here = self.body.here();
        if self.trod.distance(here) < STRIDE || !leaves(self.body.kind) || self.hurt.is_none() && s.far(self.body.at) > PRINTS {
            return;
        }
        let (at, yaw) = (self.body.at, yaw_of(here - self.trod));
        self.trod = here;
        told.add(News::Trod { kind: self.body.kind, at, yaw, hurt: self.hurt.is_some(), age: 0.0 });
    }

    /// Looks and listens for a while of `dt`.
    fn sense(&mut self, s: &Senses, places: &Places, dt: f32) {
        self.wary = (self.wary - 0.1 * dt).max(0.0);
        let mut most = (0.0, Vec2::ZERO);
        for m in s.movers.iter().filter(|m| flat(m.at).distance_squared(self.body.here()) < 90.0 * 90.0) {
            let mut much = notice(&self.body, m, s, places);
            if m.player {
                much *= 1.0 - 0.9 * self.trust;
                if self.body.kind == Kind::Pony && !m.is_vehicle() && m.speed() < CALM {
                    // They are used to people, as long as nobody is in a hurry.
                    much *= 0.22;
                }
            }
            if much > most.0 {
                most = (much, flat(m.at));
            }
        }
        if most.0 > 0.0 {
            self.wary = (self.wary + most.0 * dt).min(1.6);
            self.seen = most.1;
        }
    }

    /// One step of what every kind does alike. `home` is where it stays about.
    fn act(&mut self, s: &Senses, home: (Vec2, f32), rests: bool, dt: f32) {
        if matches!(self.doing, Doing::Bluff | Doing::Charge | Doing::ToRoad | Doing::OnRoad | Doing::Dive) {
            return;
        }
        let n = nature(self.body.kind);
        self.left -= dt;
        let here = self.body.here();
        let over = self.left <= 0.0;
        match self.doing {
            Doing::Idle => {
                self.body.stay(s.solids, dt);
                self.body.look_ahead(dt);
                if over {
                    self.idle(home, rests);
                }
            }
            Doing::Go(to) => {
                let way = to - here;
                self.body.pose = if self.body.kind == Kind::Armadillo { Pose::Low } else { Pose::Stand };
                let blocked = self.body.tread(s.solids, way.normalize_or_zero(), n.walk, dt);
                self.body.look_ahead(dt);
                if way.length() < 0.5 || blocked || over {
                    self.idle(home, rests);
                }
            }
            Doing::Alert => {
                self.body.stay(s.solids, dt);
                self.body.pose = Pose::Alert;
                self.body.watch(self.seen);
                if over {
                    self.start(Doing::Idle, 0.0);
                }
            }
            Doing::Flee => {
                self.body.pose = Pose::Stand;
                let mut way = self.way;
                if self.body.kind == Kind::Rabbit {
                    way = Vec2::from_angle(0.75 * (self.left * 5.0).sin()).rotate(way);
                }
                let run = if self.hurt.is_some() { n.run * LAME } else { n.run };
                if self.body.tread(s.solids, way, run, dt) || self.luck.often(1.2, dt) {
                    self.way = way_out(s.solids, self.body.at, self.seen);
                }
                if over {
                    self.wary = 0.6;
                    self.start(Doing::Alert, 2.5);
                }
            }
            Doing::Leave => {
                self.body.pose = Pose::Stand;
                if self.body.tread(s.solids, self.way, n.walk * 1.7, dt) {
                    self.way = way_out(s.solids, self.body.at, self.seen);
                }
                if over {
                    self.start(Doing::Idle, 0.0);
                }
            }
            Doing::Stunned => {
                self.body.slump(s.solids, dt);
                if over {
                    self.flee(self.seen, s);
                }
            }
            Doing::Dead => {
                if !self.hauled {
                    self.body.slump(s.solids, dt);
                }
            }
            Doing::Curled => {
                self.body.stay(s.solids, dt);
                self.body.pose = Pose::Curl;
                if over {
                    self.wary = 0.2;
                    self.idle(home, false);
                }
            }
            Doing::Pounce => {
                // Up, over, and nose first into the grass.
                let t = 1.0 - (self.left / 0.7).clamp(0.0, 1.0);
                self.body.tread(s.solids, ahead(self.body.yaw), 2.6, dt);
                let ground = self.body.ground.unwrap_or(0.0);
                self.body.pose = Pose::Stand;
                self.body.at.y = ground + 0.9 * (t * PI).sin();
                self.body.pitch = 0.9 * (t * PI).cos();
                if over {
                    self.body.at.y = ground;
                    self.body.pose = Pose::Low;
                    self.start(Doing::Idle, 2.5);
                }
            }
            Doing::Bluff | Doing::Charge | Doing::ToRoad | Doing::OnRoad | Doing::Dive => {}
        }
    }

    /// One that was hit badly runs on for a while, and then no more. True when it falls.
    fn fade(&mut self, s: &Senses, told: &mut Told, dt: f32) -> bool {
        let Some(left) = self.hurt else { return false };
        if self.down() {
            return false;
        }
        if left <= dt {
            self.die(Vec3::ZERO, told);
            return true;
        }
        self.hurt = Some(left - dt);
        if matches!(self.doing, Doing::Idle | Doing::Go(_) | Doing::Alert | Doing::Leave) {
            self.flee(self.seen, s);
        }
        false
    }

    /// What it does next when nobody is about.
    fn idle(&mut self, (home, range): (Vec2, f32), rests: bool) {
        let here = self.body.here();
        let far = here.distance(home) > range;
        if rests && !far {
            self.body.pose = Pose::Lie;
            let seconds = self.luck.between(8.0, 20.0);
            return self.start(Doing::Idle, seconds);
        }
        let roll = self.luck.unit();
        let kind = self.body.kind;
        if far || roll < 0.4 {
            let to = if far { self.luck.round(home, 0.0, range * 0.5) } else { self.luck.round(here, 2.0, 7.0) };
            return self.start(Doing::Go(to), 14.0);
        }
        if kind == Kind::Fox && roll > 0.85 {
            return self.start(Doing::Pounce, 0.7);
        }
        self.body.pose = match kind {
            Kind::Rabbit | Kind::Fox if roll > 0.75 => Pose::Sit,
            Kind::Deer | Kind::Pony if roll > 0.88 => Pose::Alert,
            Kind::Snake => Pose::Stand,
            _ => Pose::Low,
        };
        let seconds = self.luck.between(2.5, 8.0);
        self.start(Doing::Idle, seconds);
    }
}

impl Band {
    fn new(site: Site, s: &Senses, luck: &mut Luck) -> Band {
        let many: &[Kind] = match site.kind {
            Kind::Deer if site.road.is_some() => &[Kind::Deer; 2],
            Kind::Deer => &[Kind::Deer; 5],
            Kind::Boar => &[Kind::Boar, Kind::Boar, Kind::Piglet, Kind::Piglet, Kind::Piglet, Kind::Piglet],
            Kind::Rabbit => &[Kind::Rabbit; 4],
            Kind::Pony => &[Kind::Pony; 4],
            Kind::Otter => &[Kind::Otter; 3],
            Kind::Bear => &[Kind::Bear],
            Kind::Fox => &[Kind::Fox],
            Kind::Armadillo => &[Kind::Armadillo],
            _ => &[Kind::Snake],
        };
        let mut all: Vec<Beast> = Vec::with_capacity(many.len());
        for kind in many {
            for _ in 0..6 {
                let p = luck.round(site.at, 0.5, site.range * 0.7);
                let y = if *kind == Kind::Otter { (s.swell)(p) } else { s.solids.ground(p, 0.8, 0.0) };
                let wet = !s.solids.walks(p, 0.4);
                if wet == (*kind == Kind::Otter) && all.iter().all(|b| b.body.here().distance(p) > 1.2) && y > -10.0 {
                    let mut b = Beast::new(*kind, lift(p, y), luck);
                    if wet {
                        // They come up from below: the camera may look at the water all the time.
                        b.body.at.y -= UNDER;
                        let seconds = luck.between(0.6, 3.0);
                        (b.seen, b.doing, b.left) = (site.at, Doing::Dive, seconds);
                    }
                    // One stag, and the others without antlers.
                    if *kind == Kind::Deer {
                        b.body.coat = if all.is_empty() { 0 } else { 1 + b.body.coat % 3 };
                    }
                    all.push(b);
                    break;
                }
            }
        }
        Band { site, all, peace: 0.0, road: luck.between(4.0, 14.0) }
    }

    /// Everybody runs.
    fn alarm(&mut self, from: Vec2, s: &Senses) {
        for b in self.all.iter_mut().filter(|b| !b.down() && b.doing != Doing::Flee) {
            match b.body.kind {
                Kind::Otter => b.start(Doing::Dive, 4.0),
                Kind::Snake => {}
                _ => b.flee(from, s),
            }
        }
    }
}

/// The nearest place from here where an otter can swim, on a ring round the home.
fn water(s: &Senses, home: Vec2, range: f32, luck: &mut Luck) -> Option<Vec2> {
    (0..6).map(|_| luck.round(home, 0.0, range)).find(|p| !s.solids.walks(*p, 0.3))
}

impl Wild {
    pub fn new(seed: u64) -> Wild {
        Wild {
            bands: Vec::new(),
            most: (BANDS, BEASTS),
            dead: Vec::new(),
            next: FIRST,
            tracks: Vec::new(),
            panther: None,
            shy: 40.0,
            asked: None,
            empty: Vec::new(),
            waits: Vec::new(),
            tick: 0,
            luck: Luck(seed),
            told: 0,
        }
    }
    pub fn all(&self) -> impl Iterator<Item = &Beast> {
        self.bands.iter().flat_map(|b| &b.all).chain(&self.panther)
    }
    /// Dead game that nobody has taken along yet.
    pub fn fallen(&self) -> impl Iterator<Item = &Creature> {
        self.dead.iter().filter(|b| !b.hauled).map(|b| &b.body)
    }
    fn all_mut(&mut self) -> impl Iterator<Item = &mut Beast> {
        self.bands.iter_mut().flat_map(|b| &mut b.all).chain(&mut self.panther)
    }
    /// Says something to the player the first time only.
    fn once(told: &mut Told, said: &mut u32, bit: u32, text: &str) {
        if *said & 1 << bit == 0 {
            *said |= 1 << bit;
            told.tell(text);
        }
    }

    /// Who goes and who comes.
    pub fn plan(&mut self, s: &Senses, places: &Places, fresh: bool, dt: f32) {
        self.empty.retain_mut(|e| {
            e.1 -= dt;
            e.1 > 0.0
        });
        let empty = &mut self.empty;
        self.bands.retain(|b| {
            let gone = b.all.iter().all(|m| {
                let far = s.far(m.body.at);
                // One that was hit falls within seconds, and somebody follows its trail: it does not vanish before.
                m.hurt.is_none()
                    && (far > GONE || (!about(&b.site, s) || m.doing == Doing::Flee && far > 90.0) && s.hidden(m.body.at, 40.0, FAR_SEEN))
            });
            if gone && b.all.iter().any(|m| m.wary > 0.5) {
                empty.push((b.site.id, AWAY));
            }
            !gone
        });
        // The dead stay until the hunt says that they are taken: it knows of each, and nobody sells what is not there.
        if let Some(site) = self.asked.take() {
            self.bands.push(Band::new(site, s, &mut self.luck));
        }
        for (kind, id, size, at) in &s.hunt.special {
            let there = lift(*at, 0.0);
            let known = self.all().chain(&self.dead).any(|b| b.id == *id);
            if !known && s.far(there) < NEAR && (fresh && s.far(there) > 20.0 || s.hidden(there, UNSEEN, FAR_SEEN)) {
                let site = Site { id: *id, kind: *kind, at: *at, range: 8.0, road: None };
                let mut b = Beast::new(*kind, lift(*at, s.solids.ground(*at, 0.8, 0.0)), &mut self.luck);
                (b.id, b.body.size, b.body.coat) = (*id, *size, 0);
                self.bands.push(Band { site, all: vec![b], peace: 0.0, road: 0.0 });
            }
        }
        let many: usize = self.bands.iter().map(|b| b.all.len()).sum();
        if self.bands.len() < self.most.0 && many + 6 <= self.most.1 {
            let eye = flat(s.eye);
            let comes = places.sites.around(eye, NEAR).filter(|(at, site)| {
                let at = lift(*at, 0.0);
                about(site, s)
                    && !self.bands.iter().any(|b| b.site.id == site.id)
                    && !self.empty.iter().any(|e| e.0 == site.id)
                    && (s.far(at) > 34.0 && fresh || s.hidden(at, UNSEEN + site.range, FAR_SEEN) || site.kind == Kind::Otter)
                    && s.far(at) < NEAR
            });
            let nearest = comes.min_by(|a, b| a.0.distance_squared(eye).total_cmp(&b.0.distance_squared(eye)));
            if let Some((_, site)) = nearest {
                let band = Band::new(site, s, &mut self.luck);
                if !band.all.is_empty() {
                    self.came(&band, s);
                    self.bands.push(band);
                }
            }
        }
        self.plan_panther(s, places, dt);
        for b in self.bands.iter_mut().flat_map(|b| &mut b.all).chain(&mut self.panther).filter(|b| b.id == 0) {
            b.id = self.next;
            self.next += 1;
        }
    }

    /// The way a group came some time ago is still to be seen: a line of prints from somewhere to its home.
    fn came(&mut self, band: &Band, s: &Senses) {
        let kind = band.site.kind;
        if !leaves(kind) || !s.solids.walks(band.site.at, 0.3) {
            return;
        }
        let mut turn = self.luck.between(-PI, PI);
        let mut p = band.site.at;
        let mut age = self.luck.between(40.0, 120.0);
        for _ in 0..OLD {
            let next = p + ahead(turn) * STRIDE * 1.3;
            let y = s.solids.ground(next, 0.8, 0.0);
            if !s.solids.walks(next, 0.3) || y < -1.7 {
                break;
            }
            self.tracks.push(News::Trod { kind, at: lift(next, y), yaw: yaw_of(p - next), hurt: false, age });
            (p, turn, age) = (next, turn + self.luck.between(-0.35, 0.35), age + 9.0);
        }
    }

    /// The dead leave their group, and the others leave the place alone for a while.
    fn gather(&mut self) {
        for band in &mut self.bands {
            for k in (0..band.all.len()).rev() {
                if band.all[k].doing == Doing::Dead {
                    self.dead.push(band.all.remove(k));
                    self.empty.push((band.site.id, SHY_OF));
                }
            }
        }
    }
    /// Somebody drags it, carries it or drives it away; it is there now.
    pub fn haul(&mut self, id: u32, at: Vec3, yaw: f32, hidden: bool) {
        if let Some(b) = self.dead.iter_mut().find(|b| b.id == id) {
            (b.body.at, b.body.yaw, b.body.velocity, b.body.ground) = (at, yaw, Vec3::ZERO, None);
            (b.hauled, b.hidden) = (true, hidden);
            b.body.pose = Pose::Limp;
            b.body.keep();
        }
    }
    pub fn take(&mut self, id: u32) {
        self.dead.retain(|b| b.id != id);
    }

    /// In the dusk and at night, far off and only for a while.
    fn plan_panther(&mut self, s: &Senses, places: &Places, dt: f32) {
        if let Some(cat) = &self.panther {
            let far = s.far(cat.body.at);
            if far > 175.0 || cat.left <= 0.0 && s.hidden(cat.body.at, 50.0, 140.0) {
                self.panther = None;
                self.shy = 260.0;
            }
            return;
        }
        self.shy -= dt;
        let eye = flat(s.eye);
        let outside = eye.abs().max_element() > crate::places::CITY + 60.0;
        if self.shy > 0.0 || !outside || !between(s.hour, 18.3, 7.0) || s.eye.y > 30.0 {
            return;
        }
        self.shy = 6.0;
        // It crosses the way somebody looks, at the edge of what can be seen.
        let side = if self.luck.unit() < 0.5 { 1.0 } else { -1.0 };
        let look = flat(s.forward).normalize_or(Vec2::Y);
        let p = eye + Vec2::from_angle(side * self.luck.between(0.3, 0.75)).rotate(look) * self.luck.between(98.0, 112.0);
        let y = s.solids.ground(p, 0.8, 0.0);
        let wild = p.abs().max_element() > crate::places::CITY + 25.0 && y > -1.7 && s.solids.walks(p, 1.0) && !places.on_road(p);
        if wild && crate::creature::free(s.solids, p, y, 0.8) {
            let mut cat = Beast::new(Kind::Panther, lift(p, y), &mut self.luck);
            // Straight across, a little away from the eye.
            let away = (p - eye).normalize_or(Vec2::Y);
            cat.way = (left(away) * side + away * 0.12).normalize_or(away);
            cat.body.yaw = yaw_of(cat.way);
            cat.start(Doing::Go(p), 46.0);
            self.panther = Some(cat);
        }
    }

    pub fn step(&mut self, s: &Senses, places: &Places, told: &mut Told, dt: f32) {
        self.tick = self.tick.wrapping_add(1);
        self.waits.retain_mut(|w| {
            w.1 -= dt;
            w.1 > 0.0
        });
        let tick = self.tick as usize;
        told.0.append(&mut self.tracks);
        let mut fell = false;
        for (i, band) in self.bands.iter_mut().enumerate() {
            band.peace -= dt;
            band.road -= dt;
            let mut fright = None;
            for k in 0..band.all.len() {
                let b = &mut band.all[k];
                b.body.keep();
                let every = if s.far(b.body.at) > COARSE { 4 } else { 1 };
                if !(tick + i + k).is_multiple_of(every) {
                    continue;
                }
                let dt = dt * every as f32;
                if (tick / every + i * 3 + k).is_multiple_of(6) && !b.down() {
                    b.sense(s, places, dt * 6.0);
                }
                let mother = band.all[0].body.here();
                let b = &mut band.all[k];
                let lure = s.hunt.lure(b.body.kind, b.body.here()).filter(|_| b.wary < UP && b.hurt.is_none());
                let home = match b.body.kind {
                    _ if lure.is_some() => (lure.unwrap_or_default(), 7.0),
                    // The young stay with the first of them.
                    Kind::Piglet => (mother, 3.0),
                    _ => (band.site.at, band.site.range),
                };
                let scared = react(b, &mut band.peace, s, told, &mut self.told, dt);
                road(b, &band.site, &mut band.road, s, dt);
                if b.body.kind == Kind::Otter {
                    swim(b, k, band.site.at, band.site.range, s, told, dt);
                } else {
                    if lure.is_some() && b.doing == Doing::Idle {
                        b.left = b.left.min(2.0);
                    }
                    b.act(s, home, rests(b.body.kind, s) && lure.is_none(), dt);
                }
                fell |= b.fade(s, told, dt);
                b.tread_on(s, told);
                if scared {
                    fright = Some(b.seen);
                }
            }
            if let Some(from) = fright {
                band.alarm(from, s);
            }
        }
        if fell {
            self.gather();
        }
        for b in &mut self.dead {
            b.body.keep();
            b.act(s, (Vec2::ZERO, 0.0), false, dt);
        }
        if let Some(cat) = &mut self.panther {
            cat.body.keep();
            prowl(cat, s, dt);
            if cat.doing == Doing::Alert {
                Wild::once(told, &mut self.told, 0, "Far out in the dusk something large and tawny looks back at you.");
            }
        }
        self.traffic(s, told);
    }

    /// Wheels: who can jumps aside, who is hit falls over, and drivers who see one stop.
    fn traffic(&mut self, s: &Senses, told: &mut Told) {
        let mut waits = std::mem::take(&mut self.waits);
        for m in s.movers.iter().filter(|m| m.is_vehicle() && m.speed() > 0.6) {
            for b in self.all_mut() {
                let here = b.body.here();
                if here.distance_squared(flat(m.at)) > 40.0 * 40.0 || (b.body.at.y - m.at.y).abs() > 3.0 {
                    continue;
                }
                if b.down() {
                    // It lies there for a little while only; nobody drives over it.
                    if m.gap(here) > 0.3 {
                        brakes(m, here, &mut waits, told);
                    }
                    continue;
                }
                let (gap, comes, misses) = (m.gap(here), m.nears(here), m.misses(here));
                let wide = b.body.kind.bulk().map_or(0.1, |h| h.x + 0.1);
                if gap < wide && m.speed() > 3.0 {
                    let heavy = b.body.kind.bulk().is_some();
                    b.seen = flat(m.at);
                    b.fall(m.velocity * 0.45 + Vec3::Y * 1.6, told);
                    if heavy {
                        told.add(News::Bump { car: m.id, change: -m.velocity * 0.3 });
                    }
                    continue;
                }
                if misses > 1.8 || comes < 1.0 {
                    continue;
                }
                let soon = gap / comes;
                brakes(m, here, &mut waits, told);
                // A deer in the light of the lamps stands and stares, now and then for too long.
                let stares = b.body.kind == Kind::Deer && s.night() && b.body.coat % 2 == 0;
                if soon < if stares { 0.45 } else { 1.1 } && b.doing != Doing::Flee {
                    let way = flat(m.velocity).normalize_or(Vec2::Y);
                    let side = if (here - flat(m.at)).perp_dot(way) > 0.0 { 1.0 } else { -1.0 };
                    b.flee(here - left(way) * side * 4.0, s);
                    b.way = left(way) * side;
                }
            }
        }
        self.waits = waits;
    }
    /// Drivers wait for somebody small who crosses the street there.
    pub fn crossing(&mut self, at: Vec3, s: &Senses, told: &mut Told) {
        for m in s.movers.iter().filter(|m| m.is_vehicle() && m.speed() > 0.6 && (m.at.y - at.y).abs() < 3.0) {
            brakes(m, flat(at), &mut self.waits, told);
        }
    }

    pub fn hear(&mut self, at: Vec3, din: Din, s: &Senses) {
        for band in &mut self.bands {
            if band.all.iter().any(|b| b.body.at.distance(at) < din.reach()) {
                band.alarm(flat(at), s);
            }
        }
        if let Some(cat) = self.panther.as_mut().filter(|c| c.body.at.distance(at) < din.reach() * 1.5) {
            cat.wary = 1.5;
        }
    }

    /// Whom a shot hits falls over; the others run from it.
    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> Option<Vec3> {
        let mut hit = None;
        for b in self.all_mut().filter(|b| !b.down()) {
            let (wide, _) = b.body.kind.girth();
            if off_line(b.body.middle(), from, to) < wide * b.body.size {
                b.seen = flat(from);
                b.fall((to - from).normalize_or_zero() * 2.0, told);
                hit = Some(b.body.at);
            }
        }
        hit
    }
    /// The player's shot stops at the first it hits. Game in season dies of it, at once or after a while. All others get away with a
    /// fright; a bear is not even frightened. Says where, and whether it was legal.
    pub fn hunted(&mut self, from: Vec3, to: Vec3, s: &Senses, told: &mut Told) -> Option<(Vec3, bool)> {
        // The nearest ones are solid, and the shot ends at their skin.
        let to = to + (to - from).normalize_or_zero() * 0.6;
        let off = |b: &Beast| off_line(b.body.middle(), from, to) / (b.body.kind.girth().0 * b.body.size);
        let near = |b: &Beast| b.body.at.distance_squared(from);
        let b = self.all_mut().filter(|b| !b.down() && off(b) < 1.0).min_by(|a, b| near(a).total_cmp(&near(b)))?;
        let (clean, away, push) = (off(b) < CLEAN, near(b).sqrt(), (to - from).normalize_or_zero() * 2.0);
        // What was hit in season may be finished, also when the day's limit is reached meanwhile.
        let (id, at, open) = (b.id, b.body.at, s.hunt.open.contains(&b.body.kind) || b.hurt.is_some());
        // Whoever only defends themselves has not hunted it.
        if open || !matches!(b.doing, Doing::Charge | Doing::Bluff) {
            told.add(b.shot(false));
        }
        b.seen = flat(from);
        let turns = brave(b.body.kind) && away < TURNS && s.hero.is_some_and(|h| h.on_foot && !h.busy && !h.weak);
        if open && (clean || b.hurt.is_some()) {
            b.die(push, told);
        } else if open || b.body.kind == Kind::Bear {
            if open {
                b.hurt = Some(b.luck.between(WOUNDED.0, WOUNDED.1));
            }
            b.wary = 1.6;
            told.sound(if b.body.kind == Kind::Bear { "huff" } else { "wild_snort" }, b.body.middle(), 0.9, 0.9);
            if turns {
                b.start(Doing::Charge, 4.0);
            } else {
                b.flee(flat(from), s);
            }
        } else {
            b.fall(push, told);
        }
        // The others look up, even if they have heard nothing.
        if let Some(band) = self.bands.iter_mut().find(|band| band.all.iter().any(|b| b.id == id)) {
            for o in band.all.iter_mut().filter(|o| o.id != id && !o.down()) {
                (o.wary, o.seen) = (o.wary.max(0.9), flat(from));
            }
        }
        self.gather();
        Some((at, open))
    }
    pub fn blow(&mut self, at: Vec3, reach: f32, told: &mut Told) -> Option<Vec3> {
        let near = |b: &Beast| b.body.middle().distance(at) - b.body.kind.girth().0 * 0.5;
        let b = self.all_mut().filter(|b| !b.down() && near(b) < reach).min_by(|a, b| near(a).total_cmp(&near(b)))?;
        // Nobody knocks over a bear.
        if b.body.kind == Kind::Bear {
            b.wary = 1.6;
            return None;
        }
        b.seen = flat(at);
        let push = (b.body.here() - flat(at)).normalize_or(Vec2::Y) * 2.0;
        b.fall(lift(push, 1.5), told);
        Some(b.body.at)
    }

    /// A pony that has got used to somebody.
    pub fn tame(&self, hero: &Hero) -> Option<(usize, usize)> {
        let near = |b: &Beast| {
            let to = b.body.here() - hero.here();
            to.length() < 1.75 && to.dot(ahead(hero.yaw)) > 0.0 && b.trust >= 1.0 && !b.down() && b.doing != Doing::Flee
        };
        self.bands
            .iter()
            .enumerate()
            .filter(|(_, b)| b.site.kind == Kind::Pony)
            .find_map(|(i, band)| Some((i, band.all.iter().position(near)?)))
    }
    pub fn stroke(&mut self, (i, k): (usize, usize), hero: &Hero, told: &mut Told) {
        let b = &mut self.bands[i].all[k];
        b.body.pose = Pose::Alert;
        b.body.watch(hero.here());
        b.start(Doing::Idle, 5.0);
        told.sound("wild_snort", b.body.middle(), 0.45, 1.25);
        told.reply("It leans on your hand, and looks for sugar in your pocket.");
    }

    /// What is solid: the big ones at hand, but nobody who runs at somebody, and nothing where somebody or something is already.
    pub fn bulk(&self, eye: Vec3, movers: &[Mover]) -> impl Iterator<Item = Obb> {
        let big = self.all().filter(move |b| {
            let runs = matches!(b.doing, Doing::Charge | Doing::Stunned | Doing::Dead | Doing::Flee);
            !runs && b.body.at.distance_squared(eye) < 34.0 * 34.0
        });
        let boxes = big.filter_map(move |b| {
            let half = b.body.kind.bulk()? * b.body.size;
            if !movers.iter().all(|m| m.leaves_room(b.body.at, b.body.yaw, half)) {
                return None;
            }
            let low = if b.body.pose == Pose::Lie { 0.55 } else { 1.0 };
            let size = Vec3::new(half.x, half.y * low, half.z) * 2.0;
            Some(Obb::new(b.body.at + Vec3::Y * size.y * 0.5, size, b.body.yaw, 0.0, Stuff::Solid))
        });
        boxes.take(BACKS)
    }
}

/// The driver of a car that comes straight at a place waits for a moment, and again if it is still taken then.
fn brakes(m: &Mover, here: Vec2, waits: &mut Vec<(u64, f32)>, told: &mut Told) {
    let comes = m.misses(here) <= 1.8 && m.nears(here) >= 1.0 && m.gap(here) < 7.0 + 1.4 * m.speed();
    if comes && !m.player && !waits.iter().any(|w| w.0 == m.id) {
        waits.push((m.id, 0.8));
        told.add(News::Brake { car: m.id, seconds: 1.2 });
    }
}

/// What one makes of what it has noticed. True if the whole group is to run.
fn react(b: &mut Beast, peace: &mut f32, s: &Senses, told: &mut Told, said: &mut u32, dt: f32) -> bool {
    let kind = b.body.kind;
    let n = nature(kind);
    let here = b.body.here();
    if b.down() || matches!(b.doing, Doing::Curled | Doing::Pounce | Doing::Dive) {
        return false;
    }
    // Somebody on foot who may be warned, and how far they are.
    let hero = s.hero.filter(|h| h.on_foot && !h.swims && (h.at.y - b.body.at.y).abs() < 2.5);
    let near = hero.map_or(f32::MAX, |h| h.here().distance(here));
    if brave(kind)
        && let Some(h) = hero.filter(|h| !h.busy && !h.weak)
    {
        match b.doing {
            Doing::Bluff => {
                b.body.stay(s.solids, dt);
                b.body.face(yaw_of(h.here() - here), 3.0 * dt);
                b.body.pose = if kind == Kind::Bear { Pose::Rear } else { Pose::Threat };
                b.left -= dt;
                b.seen = h.here();
                if near > n.space + 2.5 {
                    // Understood.
                    b.way = way_out(s.solids, b.body.at, h.here());
                    b.start(Doing::Leave, 3.0);
                    (*peace, b.wary) = (8.0, 0.2);
                } else if b.left <= 0.0 || near < 2.2 {
                    b.start(Doing::Charge, 3.2);
                    told.sound(if kind == Kind::Bear { "huff" } else { "wild_snort" }, b.body.middle(), 1.0, 0.8);
                }
                return false;
            }
            Doing::Charge => {
                b.left -= dt;
                b.body.pose = if kind == Kind::Bear { Pose::Stand } else { Pose::Threat };
                b.body.tread(s.solids, (h.here() - here).normalize_or_zero(), n.run, dt);
                let struck = near < 1.35;
                if struck {
                    let way = (h.here() - here).normalize_or(ahead(b.body.yaw));
                    let (amount, hard) = if kind == Kind::Bear { (26.0, 5.5) } else { (16.0, 4.5) };
                    told.add(News::Knock { at: h.at, amount, push: lift(way * hard, 1.8) });
                    told.sound("body", h.at, 0.9, 0.9);
                    let text = if kind == Kind::Bear { "The bear has made its point." } else { "The boar has made its point." };
                    told.tell(text);
                }
                if struck || b.left <= 0.0 || near > 24.0 {
                    b.seen = h.here();
                    b.way = way_out(s.solids, b.body.at, h.here());
                    b.start(Doing::Leave, 6.0);
                    (*peace, b.wary) = (16.0, 0.0);
                }
                return false;
            }
            _ if *peace <= 0.0 && (near < n.space && b.wary > UP || near < n.space * 0.5) => {
                b.start(Doing::Bluff, 3.2);
                // One of them at a time.
                *peace = 7.0;
                let (sound, text) = if kind == Kind::Bear {
                    ("huff", "The bear stands up to look at you. Back away slowly.")
                } else {
                    ("wild_snort", "The boar scrapes the ground. Back away from her young.")
                };
                told.sound(sound, b.body.middle(), 1.0, 1.0);
                Wild::once(told, said, if kind == Kind::Bear { 1 } else { 2 }, text);
                return false;
            }
            _ => {}
        }
    } else if matches!(b.doing, Doing::Bluff | Doing::Charge) {
        // Whom it meant is gone, up a wall or in a car.
        b.start(Doing::Idle, 1.0);
    }
    if b.doing == Doing::Flee || b.doing == Doing::Leave {
        return false;
    }
    if kind == Kind::Pony
        && let Some(h) = hero
    {
        let calm = flat(h.velocity).length() < CALM;
        if near < 9.0 && calm && b.wary < 1.0 {
            b.trust = (b.trust + dt * if h.low { 0.16 } else { 0.11 }).min(1.0);
        } else if near < 14.0 && !calm {
            b.trust = (b.trust - 0.6 * dt).max(0.0);
        }
        if b.trust > 0.3 && near < 9.0 {
            Wild::once(told, said, 3, "The ponies watch you. Stand still for a little, then come slowly.");
        }
    }
    if kind == Kind::Snake {
        if near < 2.0 && b.doing != Doing::Alert && *peace <= 0.0 {
            told.sound("hiss", b.body.at, 0.5, 1.2);
            b.seen = here;
            b.start(Doing::Alert, 3.0);
            *peace = 7.0;
        }
        if b.doing == Doing::Alert {
            b.body.pose = Pose::Threat;
        }
        return false;
    }
    if kind == Kind::Bear && b.doing == Doing::Idle && b.left <= dt && b.luck.unit() < 0.45 {
        return bins(b, s, told);
    }
    if b.wary >= 1.0 {
        if kind == Kind::Armadillo && b.seen.distance(here) < 3.2 {
            b.start(Doing::Curled, 6.0);
            told.sound("chitter", b.body.at, 0.3, 0.6);
            Wild::once(told, said, 4, "The armadillo is closed.");
            return false;
        }
        if brave(kind) {
            // Too far away to be rude about it.
            if b.seen.distance(here) < n.space * 1.6 || b.wary < 1.5 {
                b.start(Doing::Alert, 2.0);
                b.wary = 0.9;
                return false;
            }
        }
        b.flee(b.seen, s);
        if kind == Kind::Deer && b.luck.unit() < 0.5 {
            told.sound("wild_snort", b.body.middle(), 0.7, 1.1);
        }
        return !matches!(kind, Kind::Bear | Kind::Piglet);
    }
    if b.wary > UP && matches!(b.doing, Doing::Idle | Doing::Go(_)) {
        b.start(Doing::Alert, 2.0);
    }
    false
}

/// The bear and the camp's bins: it goes to one, stands up at it, and has a look inside.
fn bins(b: &mut Beast, s: &Senses, told: &mut Told) -> bool {
    let bin = crate::station::CAMP_BINS.map(flat);
    let near = bin.into_iter().min_by(|x, y| x.distance(b.body.here()).total_cmp(&y.distance(b.body.here())));
    let Some(to) = near.filter(|_| s.solids.ground(LOOK, 1.0, 0.0) < -1.0) else { return false };
    let before = to + Vec2::Y * 1.35;
    if b.body.here().distance(before) > 0.9 {
        b.start(Doing::Go(before), 25.0);
    } else {
        b.body.face(yaw_of(to - b.body.here()), PI);
        b.body.pose = if b.luck.unit() < 0.6 { Pose::Low } else { Pose::Rear };
        b.start(Doing::Idle, 5.0);
        told.sound("metal_light", lift(to, 0.8), 0.8, 0.7);
    }
    false
}
/// Water where the wetland's lagoon is.
const LOOK: Vec2 = Vec2::new(262.0, -845.0);

/// Now and then one goes over to the road, stands in it, and thinks better of it.
fn road(b: &mut Beast, site: &Site, wait: &mut f32, s: &Senses, dt: f32) {
    let Some(road) = site.road else { return };
    let here = b.body.here();
    let n = nature(b.body.kind);
    let snake = b.body.kind == Kind::Snake;
    match b.doing {
        Doing::Idle if *wait <= 0.0 => {
            *wait = b.luck.between(24.0, 50.0);
            // A snake crosses, from whichever side it is on; a deer goes to the middle.
            let other = road * 2.0 - site.at;
            b.seen = match (snake, here.distance(site.at) < here.distance(other)) {
                (false, _) => road,
                (true, true) => other,
                (true, false) => site.at,
            };
            b.start(Doing::ToRoad, 40.0);
        }
        Doing::ToRoad => {
            b.left -= dt;
            b.body.pose = Pose::Stand;
            let to = b.seen;
            let blocked = b.body.tread(s.solids, (to - here).normalize_or_zero(), n.walk * 1.4, dt);
            if here.distance(to) < 0.7 {
                b.start(if snake { Doing::Idle } else { Doing::OnRoad }, if snake { 6.0 } else { ON_ROAD });
            } else if blocked || b.left <= 0.0 {
                b.start(Doing::Go(site.at), 30.0);
            }
        }
        Doing::OnRoad => {
            b.left -= dt;
            b.body.stay(s.solids, dt);
            b.body.pose = Pose::Alert;
            b.body.look = 0.9 * (b.left * 1.1).sin();
            if b.left <= 0.0 {
                b.start(Doing::Go(site.at), 40.0);
            }
        }
        _ => {}
    }
}

/// Otters: one behind the other in a ring, then on the back, then gone under water.
fn swim(b: &mut Beast, k: usize, home: Vec2, range: f32, s: &Senses, told: &mut Told, dt: f32) {
    if b.down() {
        // Afloat, belly up.
        b.left -= dt;
        b.body.pose = Pose::Float;
        b.body.velocity = Vec3::ZERO;
        if b.left <= 0.0 {
            b.start(Doing::Dive, 4.0);
        }
        return;
    }
    b.left -= dt;
    let here = b.body.here();
    let top = (s.swell)(here);
    b.body.ground = None;
    let mut deep = 0.0;
    match b.doing {
        Doing::Dive => {
            deep = UNDER;
            if b.left <= 0.0 {
                told.add(News::Splash { at: lift(here, top), size: 0.35 });
                b.start(Doing::Go(home), 12.0);
            }
        }
        _ if b.wary >= 1.0 => {
            b.wary = 0.5;
            told.sound("chitter", b.body.at, 0.6, 1.15);
            told.add(News::Splash { at: lift(here, top), size: 0.4 });
            b.start(Doing::Dive, 4.5);
        }
        Doing::Idle => {
            b.body.pose = Pose::Float;
            b.body.velocity *= 1.0 - dt;
            b.body.face(b.body.yaw + 0.2 * dt, 1.0);
            if b.left <= 0.0 {
                b.start(Doing::Go(home), 14.0);
            }
        }
        _ if b.left <= 0.0 => match b.luck.below(3) {
            0 => b.start(Doing::Idle, 8.0),
            1 => {
                told.add(News::Splash { at: lift(here, top), size: 0.3 });
                b.start(Doing::Dive, 2.2);
            }
            _ => {
                told.sound("chitter", b.body.at, 0.35, 1.3);
                b.start(Doing::Go(home), 12.0);
            }
        },
        _ => b.body.pose = Pose::Swim,
    }
    if b.doing != Doing::Idle {
        // Each a third of a ring behind the one before, and a wobble that makes a game of it.
        b.body.pose = Pose::Swim;
        let t = b.body.phase * 0.03 + k as f32 * 0.7;
        let to = home + ahead(t) * range * (0.42 + 0.14 * (t * 2.3).sin());
        let away = if b.doing == Doing::Dive { here - b.seen } else { Vec2::ZERO };
        let way = (to - here).normalize_or_zero() + away.normalize_or_zero() * 0.6;
        let speed = if b.doing == Doing::Dive { 2.4 } else { 1.5 };
        b.body.face(yaw_of(way), 2.6 * dt);
        let next = here + ahead(b.body.yaw) * speed * dt;
        // Against the bank it turns round.
        if s.solids.walks(next, 0.1) {
            b.body.face(yaw_of(home - here), 6.0 * dt);
        } else {
            b.body.at = lift(next, b.body.at.y);
        }
        b.body.velocity = lift(ahead(b.body.yaw) * speed, 0.0);
        b.body.phase += speed * dt / 0.5 * TAU * 0.5;
        if s.solids.walks(b.body.here(), 0.1)
            && let Some(p) = water(s, home, range, &mut b.luck)
        {
            b.body.at = lift(p, top - 1.0);
        }
    }
    let want = top - deep;
    b.body.at.y += (want - b.body.at.y) * (3.0 * dt).min(1.0);
}

/// The panther goes its way, stops once to look, and lets nobody come near.
fn prowl(b: &mut Beast, s: &Senses, dt: f32) {
    let n = nature(Kind::Panther);
    let here = b.body.here();
    b.left -= dt;
    let eye = flat(s.eye);
    let near = s.movers.iter().filter(|m| m.player || m.is_vehicle()).map(|m| flat(m.at).distance(here)).fold(f32::MAX, f32::min);
    match b.doing {
        Doing::Stunned => {
            b.body.slump(s.solids, dt);
            if b.left <= 0.0 {
                b.flee(eye, s);
            }
        }
        Doing::Flee => {
            b.body.pose = Pose::Stand;
            b.left = 0.0;
            if b.body.tread(s.solids, b.way, n.run, dt) {
                b.way = way_out(s.solids, b.body.at, eye);
            }
        }
        _ if near < n.space || b.wary > 1.4 => b.flee(eye, s),
        Doing::Alert => {
            b.body.stay(s.solids, dt);
            b.body.pose = Pose::Alert;
            b.body.watch(eye);
            if b.left < 20.0 {
                b.start(Doing::Go(here), 19.9);
            }
        }
        _ => {
            // One look, half way.
            if (20.0..24.5).contains(&b.left) {
                b.doing = Doing::Alert;
            }
            b.body.pose = if b.left > 34.0 { Pose::Creep } else { Pose::Stand };
            b.body.look_ahead(dt);
            if b.body.tread(s.solids, b.way, n.walk, dt) {
                let to = yaw_of(b.way) + turn(yaw_of(b.way), yaw_of(here - eye)).signum() * 0.5;
                b.way = ahead(to);
            }
        }
    }
}
