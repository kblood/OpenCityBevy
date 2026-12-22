//! What the animals do: graze, drink, lie, go home in the evening and in the rain, run from what frightens them, follow whoever
//! has feed. A fixed number of them, in fixed steps, with chances of their own: the same days come out the same.

use crate::{
    beast::{Figure, Kind, Luck, ahead, flat, lift, turn},
    places::{self, *},
    rooms::{self, *},
};
use glam::{Vec2, Vec3};

/// One step, in seconds.
pub const STEP: f32 = 1.0 / 30.0;
/// Nobody lives farther away than this, seen from the edge of the farm or its road.
pub const AWAKE: f32 = 240.0;
/// How long somebody who was hit lies or limps.
pub const HURT_FOR: f32 = 12.0;
/// So far off a bucket of feed is smelled.
const SMELL: f32 = 22.0;
/// The bull: how near is too near, how long he warns, and how long he runs and rests.
pub const BULL_NEAR: f32 = 14.0;
pub const WARNS: f32 = 1.2;
const CHARGES: f32 = 2.2;
const RESTS: f32 = 6.0;
/// The geese.
const GEESE_NEAR: f32 = 6.5;
const GEESE_FAR: f32 = 17.0;
/// The dog works this long after a word.
pub const WORKS: f32 = 25.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    Stand,
    Graze,
    Lie,
    /// With what is drunk from, to look at.
    Drink(Vec2),
    /// On the way, and then this.
    Flee,
    Follow,
    /// The bull warns, runs, and gets his breath back.
    Paw,
    Charge(Vec2),
    /// Hit: down for a while. Everybody gets up again.
    Down,
    /// In the hen house.
    Away,
}

#[derive(Clone, Debug)]
pub struct Beast {
    pub herd: Herd,
    pub f: Figure,
    pub room: usize,
    pub doing: Doing,
    /// Where it is going, and what it does there.
    pub goal: Option<((usize, Vec2), Doing)>,
    /// When it thinks again, or when what it does is over.
    pub until: f32,
    /// From which way it was last frightened.
    from: Vec2,
    /// When it bites or runs again.
    pub again: f32,
    /// How long somebody has stood right against it.
    touch: f32,
    /// Something it has heard: it holds its head up and looks there until then.
    heeds: Option<(Vec2, f32)>,
}
impl Beast {
    pub fn at(&self) -> Vec2 {
        flat(self.f.at)
    }
    pub fn up(&self) -> bool {
        !matches!(self.doing, Doing::Down | Doing::Away)
    }
    /// Goes somewhere and does something there.
    fn send(&mut self, to: (usize, Vec2), then: Doing, until: f32) {
        (self.goal, self.doing, self.until) = (Some((to, then)), Doing::Stand, until);
    }
}

/// The player, for the animals.
#[derive(Clone, Copy, Debug)]
pub struct Hero {
    pub at: Vec2,
    pub velocity: Vec2,
    pub on_foot: bool,
    /// On their feet and not held: whoever lies on the ground is left alone.
    pub free: bool,
    /// Carries a bucket of feed.
    pub feed: bool,
}
/// Something on wheels. `half` is across and along.
#[derive(Clone, Copy, Debug)]
pub struct Wheels {
    pub at: Vec2,
    pub velocity: Vec2,
    pub yaw: f32,
    pub half: Vec2,
    pub player: bool,
}
pub struct Senses<'a> {
    pub hour: f32,
    pub rain: f32,
    pub hero: Option<Hero>,
    pub cars: &'a [Wheels],
    /// Where the camera is: voices are heard only near it.
    pub eye: Vec3,
}

/// What happened, for the game to pass on.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Sound {
        name: &'static str,
        at: Vec3,
        volume: f32,
        pitch: f32,
    },
    Dust(Vec3),
    /// The player is hit: how hard, and which way they fly.
    Knock {
        at: Vec3,
        amount: f32,
        push: Vec3,
    },
    /// An animal is hurt; the player did it, or not.
    Harmed {
        at: Vec2,
        player: bool,
    },
}

/// Something in the way of the animals: a box on the ground.
#[derive(Clone, Copy, Debug)]
struct Lump {
    at: Vec2,
    half: Vec2,
    yaw: f32,
}
impl Lump {
    /// The way out for something round.
    fn out(&self, p: Vec2, radius: f32) -> Option<Vec2> {
        let (x, z) = (Vec2::new(self.yaw.cos(), -self.yaw.sin()), ahead(self.yaw));
        let d = p - self.at;
        let on = Vec2::new(d.dot(x), d.dot(z));
        let near = on.clamp(-self.half, self.half);
        let gap = on - near;
        let far = gap.length();
        if far >= radius {
            return None;
        }
        let push = if far > 1e-4 {
            gap / far * (radius - far)
        } else {
            let left = self.half - on.abs();
            let side = if left.x < left.y { Vec2::X } else { Vec2::Y };
            side * (left.dot(side) + radius) * if on.dot(side) < 0.0 { -1.0 } else { 1.0 }
        };
        Some(x * push.x + z * push.y)
    }
}

/// The hours: when the cows are outside, when they are milked, when everybody sleeps.
pub fn is_day(hour: f32) -> bool {
    (6.5..18.5).contains(&hour)
}
pub fn is_milking(hour: f32) -> bool {
    (5.5..6.5).contains(&hour) || (17.5..18.5).contains(&hour)
}
pub fn is_night(hour: f32) -> bool {
    !(5.0..21.0).contains(&hour)
}
const WET: f32 = 0.35;

pub struct Herds {
    pub list: Vec<Beast>,
    lumps: [Vec<Lump>; 9],
    luck: Luck,
    pub time: f32,
    left: f32,
    /// Somebody is near enough to see them.
    pub awake: bool,
    /// The cow that is out on the road, by number, until it is back in the yard.
    pub stray: Option<usize>,
    /// The sheep are being driven: those in the pen stay there.
    pub driving: bool,
    /// Until when the dog works.
    pub works: f32,
    voice: f32,
    crowed: f32,
}

/// Kind, coat, size and herd of all of them.
fn crowd() -> impl Iterator<Item = (Kind, u8, f32, Herd)> {
    let cows = (0..10).map(|i| (Kind::Cow, [0, 1, 0, 2, 0, 1, 2, 0, 1, 2][i], 0.96 + 0.02 * (i % 4) as f32, Herd::Cows));
    let calves = (0..3).map(|i| (Kind::Calf, i, 1.0, Herd::Cows));
    let sheep = (0..9).map(|i| (Kind::Sheep, [0, 0, 1, 0, 0, 2, 0, 1, 0][i], 0.94 + 0.03 * (i % 4) as f32, Herd::Sheep));
    let goats = (0..4).map(|i| (Kind::Goat, (i % 3) as u8, 1.0 - 0.05 * i as f32, Herd::Goats));
    let pigs = (0..5).map(|i| (Kind::Pig, (i % 3) as u8, [1.0, 1.05, 0.95, 0.6, 0.55][i], Herd::Pigs));
    let hens = (0..9).map(|i| (Kind::Hen, (i % 3) as u8, 1.0, Herd::Hens));
    let ducks = (0..5).map(|i| (Kind::Duck, (i % 3) as u8, 1.0, Herd::Pond));
    let geese = (0..3).map(|i| (Kind::Goose, 0, 1.0 - 0.05 * i as f32, Herd::Pond));
    let rest = [
        (Kind::Bull, 0, 1.0, Herd::Bull),
        (Kind::Donkey, 0, 1.0, Herd::Goats),
        (Kind::Rooster, 0, 1.0, Herd::Hens),
        (Kind::Cat, 0, 1.0, Herd::Cat),
        (Kind::Dog, 0, 1.0, Herd::Dog),
    ];
    cows.chain(calves).chain(sheep).chain(goats).chain(pigs).chain(hens).chain(ducks).chain(geese).chain(rest)
}

impl Herds {
    pub fn new(seed: u64) -> Herds {
        let mut luck = Luck(seed);
        let list = crowd().map(|(kind, coat, size, herd)| {
            let mut f = Figure { size, ..Figure::new(kind, coat, Vec3::ZERO, luck.between(-3.1, 3.1)) };
            f.seed = luck.between(0.0, 50.0);
            Beast { herd, f, room: 0, doing: Doing::Stand, goal: None, until: 0.0, from: Vec2::X, again: 0.0, touch: 0.0, heeds: None }
        });
        let list: Vec<Beast> = list.collect();
        // Only what stands free inside the rooms counts; walls and fences lie outside of them.
        let lumps = Herd::ALL.map(|herd| {
            let near = |b: &&crate::shape::Brick| {
                let (at, half) = (flat(b.at), b.size / 2.0);
                let low = b.at.y - half.y < 1.0 && b.at.y + half.y > 0.3 && half.x.max(half.z) < 10.0;
                low && herd.rooms().iter().any(|r| gap(at, &r.plot) < half.x.min(half.z) + 0.3)
            };
            let all = places::solid().filter(near).map(|b| Lump { at: flat(b.at), half: Vec2::new(b.size.x, b.size.z) / 2.0, yaw: b.yaw });
            all.collect()
        });
        let mut all = Herds {
            list,
            lumps,
            luck,
            time: 0.0,
            left: 0.0,
            awake: false,
            stray: None,
            driving: false,
            works: 0.0,
            voice: 0.0,
            crowed: -99.0,
        };
        all.settle(12.0, 0.0);
        all
    }

    /// Puts everybody where the clock wants them. For when nobody is looking.
    pub fn settle(&mut self, hour: f32, rain: f32) {
        for i in 0..self.list.len() {
            if self.stray == Some(i) || self.driving && self.list[i].herd == Herd::Sheep {
                continue;
            }
            let (to, then) = self.wish(i, hour, rain);
            let time = self.time;
            let b = &mut self.list[i];
            (b.room, b.goal, b.doing) = (to.0, None, then);
            b.f.at = lift(to.1, 0.0);
            b.f.yaw = self.luck.between(-3.1, 3.1);
            b.until = time + self.luck.between(1.0, 14.0);
            (b.f.rest, b.f.fall, b.f.down) = (if then == Doing::Lie { 1.0 } else { 0.0 }, 0.0, 0.0);
            self.stand(i);
        }
    }

    /// A free place for one of them in a rectangle.
    fn free(&mut self, i: usize, plot: &Plot) -> Vec2 {
        let (herd, room) = (self.list[i].herd, self.list[i].f.kind.room());
        let mut p = self.luck.within(plot.0, plot.1);
        for _ in 0..8 {
            let near = |b: &Beast| b.goal.map_or(b.at(), |g| g.0.1).distance(p) < room + b.f.kind.room() + 0.4;
            let taken = self.list.iter().enumerate().any(|(k, b)| k != i && b.herd == herd && near(b));
            if !taken && !self.lumps[herd as usize].iter().any(|l| l.out(p, room + 0.2).is_some()) {
                break;
            }
            p = self.luck.within(plot.0, plot.1);
        }
        p
    }

    /// Where one of them wants to be now, and what it does there.
    fn wish(&mut self, i: usize, hour: f32, rain: f32) -> ((usize, Vec2), Doing) {
        let (herd, kind, here) = (self.list[i].herd, self.list[i].f.kind, self.list[i].at());
        let (wet, night, chance) = (rain > WET, is_night(hour), self.luck.unit());
        let rooms = herd.rooms();
        let around = |p: Vec2, by: f32, plot: &Plot| {
            let low = (p - by).clamp(plot.0, plot.1 - 0.5);
            (low, (p + by).clamp(low + 0.4, plot.1))
        };
        let lie = |share: f32| if chance < share { Doing::Lie } else { Doing::Stand };
        match herd {
            Herd::Cows => {
                if kind == Kind::Cow && i < 4 && is_milking(hour) {
                    // Each has her own place, with the head at the wall.
                    return (
                        (MILKING, Vec2::new(-812.9 + 3.25 * i as f32, 455.9)),
                        Doing::Drink(Vec2::new(-812.9 + 3.25 * i as f32, 470.0)),
                    );
                }
                if !is_day(hour) || wet {
                    let plot = if i.is_multiple_of(2) {
                        (rooms[IN_BARN].plot.0, Vec2::new(-842.0, 416.0))
                    } else {
                        (Vec2::new(-858.0, 424.0), rooms[IN_BARN].plot.1)
                    };
                    return ((IN_BARN, self.free(i, &plot)), lie(0.75));
                }
                if chance < 0.12 {
                    return self.drink(i, 0);
                }
                let field = rooms[MEADOW].plot;
                // The herd moves about the meadow with the hours, all together.
                let part = (hour * 0.7).fract() * std::f32::consts::TAU;
                let middle = (field.0 + field.1) / 2.0 + Vec2::new(part.sin() * 38.0, part.cos() * 40.0);
                let rests = (11.5..14.0).contains(&hour) && chance > 0.45;
                ((MEADOW, self.free(i, &around(middle, 17.0, &field))), if rests { Doing::Lie } else { Doing::Graze })
            }
            Herd::Bull => {
                if chance < 0.12 {
                    return self.drink(i, 3);
                }
                let still = night || wet || chance > 0.8;
                (
                    (0, self.free(i, &around(here_or(here, &rooms[0].plot), 12.0, &rooms[0].plot))),
                    if still { Doing::Lie } else { Doing::Graze },
                )
            }
            Herd::Sheep => {
                if self.driving {
                    let plot = rooms[self.list[i].room].plot;
                    return ((self.list[i].room, self.free(i, &around(here, 4.0, &plot))), Doing::Graze);
                }
                if night || wet {
                    return ((FIELD, self.free(i, &(SHEEP_ROOF.0 + 1.0, SHEEP_ROOF.1 - Vec2::new(1.0, 2.2)))), lie(0.8));
                }
                if chance < 0.08 {
                    return self.drink(i, 1);
                }
                let field = rooms[FIELD].plot;
                let part = (hour * 0.45).fract() * std::f32::consts::TAU;
                let middle = (field.0 + field.1) / 2.0 + Vec2::new(part.cos() * 34.0, part.sin() * 36.0);
                ((FIELD, self.free(i, &around(middle, 10.0, &field))), if chance > 0.85 { Doing::Lie } else { Doing::Graze })
            }
            Herd::Goats => {
                if night || wet {
                    return ((0, self.free(i, &(GOAT_ROOF.0 + 1.0, GOAT_ROOF.1 - 1.0))), lie(0.7));
                }
                if chance < 0.1 {
                    return self.drink(i, 2);
                }
                ((0, self.free(i, &rooms[0].plot)), if chance > 0.75 { Doing::Stand } else { Doing::Graze })
            }
            Herd::Pigs => {
                if night || wet {
                    return ((0, self.free(i, &(STY_ROOF.0 + 1.1, STY_ROOF.1 - 0.9))), Doing::Lie);
                }
                if chance < 0.15 {
                    return self.drink(i, 4);
                }
                // The mud is popular in the heat.
                if chance > 0.7 && (10.0..17.0).contains(&hour) {
                    return ((0, self.free(i, &(Vec2::new(-822.5, 384.5), Vec2::new(-817.5, 387.5)))), Doing::Lie);
                }
                ((0, self.free(i, &(Vec2::new(-835.0, 380.0), rooms[0].plot.1))), Doing::Graze)
            }
            Herd::Hens => {
                if night {
                    return ((0, Vec2::new(-801.0, 378.2)), Doing::Away);
                }
                let room = usize::from(chance > 0.55 && !wet && kind == Kind::Hen || kind == Kind::Rooster && chance > 0.3);
                ((room, self.free(i, &rooms[room].plot)), if chance > 0.9 { Doing::Lie } else { Doing::Graze })
            }
            Herd::Pond => {
                let swims = kind == Kind::Duck && chance > 0.25 || kind == Kind::Goose && chance > 0.6;
                let r = if swims && !night { self.luck.between(0.0, 0.8) } else { self.luck.between(1.12, 1.3) };
                let a = self.luck.between(0.0, std::f32::consts::TAU);
                let p = POND + Vec2::new(a.sin(), a.cos()) * POND_RADII * r;
                ((0, p.clamp(rooms[0].plot.0, rooms[0].plot.1)), if night { Doing::Lie } else { Doing::Graze })
            }
            Herd::Cat => {
                // Hay, the step of the shed, the bales in the yard, the sun on the cart.
                const SPOTS: [(usize, Vec2); 5] = [
                    (1, Vec2::new(-856.4, 429.4)),
                    (0, Vec2::new(-802.4, 446.0)),
                    (0, Vec2::new(-832.9, 431.0)),
                    (0, Vec2::new(-826.6, 402.6)),
                    (1, Vec2::new(-843.2, 410.8)),
                ];
                let (room, at) = SPOTS[if wet || night { if chance < 0.5 { 0 } else { 4 } } else { (chance * 4.99) as usize }];
                ((room, at), if chance > 0.3 { Doing::Lie } else { Doing::Stand })
            }
            Herd::Dog => ((0, Vec2::new(-859.6, 512.0)), if chance < 0.6 { Doing::Lie } else { Doing::Stand }),
        }
    }

    /// A place at a trough, on the side where the animal is.
    fn drink(&mut self, i: usize, trough: usize) -> ((usize, Vec2), Doing) {
        let (middle, size) = TROUGHS[trough];
        let (here, long) = (self.list[i].at(), self.list[i].f.kind.facts().half.z * self.list[i].f.size + 0.12);
        let (along, across) = if size.x > size.y { (Vec2::X, Vec2::Y) } else { (Vec2::Y, Vec2::X) };
        let plot = &self.list[i].herd.rooms()[0].plot;
        // Not where the fence is.
        let mut side = if (here - middle).dot(across) < 0.0 { -1.0 } else { 1.0 };
        let mut place =
            |side: f32| middle + along * self.luck.between(-0.4, 0.4) * size.dot(along) + across * side * (size.dot(across) / 2.0 + long);
        let mut p = place(side);
        if !inside(p, plot) {
            side = -side;
            p = place(side);
        }
        ((0, p), Doing::Drink(p - across * side * 5.0))
    }

    // ---- what comes from outside ----------------------------------------------------------------------------------------

    /// Goes on by `dt`. `gap` is how far the camera is from the farm.
    pub fn advance(&mut self, s: &Senses, dt: f32, gap: f32, out: &mut Vec<News>) {
        if gap > AWAKE {
            self.awake = false;
            return;
        }
        if !self.awake {
            self.awake = true;
            self.settle(s.hour, s.rain);
        }
        self.left = (self.left + dt).min(4.0 * STEP);
        while self.left >= STEP {
            self.left -= STEP;
            self.step(s, out);
        }
    }

    fn step(&mut self, s: &Senses, out: &mut Vec<News>) {
        self.time += STEP;
        let sheep = self.flock();
        for i in 0..self.list.len() {
            self.fears(i, s, out);
            match self.list[i].herd {
                Herd::Bull => self.bull(i, s, out),
                Herd::Dog => self.dog(i, s, sheep, out),
                _ => {}
            }
            if self.list[i].f.kind == Kind::Goose {
                self.goose(i, s, out);
            }
            self.think(i, s);
            self.go(i, s, sheep);
            self.stand(i);
        }
        self.run_over(s, out);
        self.voices(s, out);
    }

    /// The middle of the sheep that are not in the pen, how far apart they are, and the one farthest off.
    fn flock(&self) -> Option<(Vec2, f32, Vec2)> {
        let out = || self.list.iter().filter(|b| b.herd == Herd::Sheep && b.room == FIELD).map(Beast::at);
        let n = out().count();
        let middle = out().sum::<Vec2>() / n.max(1) as f32;
        let last = out().max_by(|a, b| a.distance_squared(middle).total_cmp(&b.distance_squared(middle)))?;
        Some((middle, last.distance(middle), last))
    }
    /// How many sheep are in the pen, of how many.
    pub fn penned(&self) -> (u32, u32) {
        let all = || self.list.iter().filter(|b| b.herd == Herd::Sheep);
        (all().filter(|b| b.room == IN_PEN).count() as u32, all().count() as u32)
    }

    /// Whether something near frightens one of them.
    fn fears(&mut self, i: usize, s: &Senses, out: &mut Vec<News>) {
        let time = self.time;
        let b = &mut self.list[i];
        let kind = b.f.kind;
        if !b.up() || matches!(kind, Kind::Bull | Kind::Dog) {
            return;
        }
        let at = b.at();
        let mut from = None;
        for c in s.cars {
            let speed = c.velocity.length();
            let to = at - c.at;
            let near = to.length() - c.half.max_element();
            // Cows think about it longer.
            let shy = if matches!(kind, Kind::Cow | Kind::Donkey) { 2.0 + speed * 0.25 } else { 3.0 + speed * 0.6 };
            if speed > 2.0 && near < shy && to.dot(c.velocity) > -1.0 {
                // Sideways out of the way rather than along in front of it.
                let way = c.velocity / speed;
                let side = way.perp() * if to.dot(way.perp()) < 0.0 { -1.0 } else { 1.0 };
                from = Some(at - (side * 2.0 + to.normalize_or(way)));
            }
        }
        if let Some(h) = s.hero.filter(|h| h.on_foot && !h.feed) {
            let runs = h.velocity.length() > 4.5;
            let shy = match kind {
                Kind::Hen | Kind::Rooster | Kind::Duck => {
                    if runs {
                        4.0
                    } else {
                        1.5
                    }
                }
                Kind::Cat if runs => 4.0,
                Kind::Cow | Kind::Calf | Kind::Goat | Kind::Pig | Kind::Donkey if runs => 3.2,
                // Shooing her on works at a walk too.
                _ => 0.0,
            };
            let shy = if self.stray == Some(i) { 3.4 } else { shy };
            if h.at.distance(at) < shy {
                from = Some(h.at);
            }
        }
        // Sheep have their own rule while they are driven.
        if let Some(p) = from
            && !(b.herd == Herd::Sheep && self.driving)
        {
            if b.doing != Doing::Flee && kind.is_bird() {
                out.push(News::Sound { name: "flutter", at: b.f.at, volume: 0.35, pitch: if kind == Kind::Hen { 0.9 } else { 1.1 } });
            }
            (b.from, b.doing, b.goal, b.until) = (p, Doing::Flee, None, time + if self.stray == Some(i) { 0.6 } else { 1.6 });
        }
    }

    /// A shot, a blast or a horn: whoever can runs from it.
    pub fn alarm(&mut self, at: Vec2, reach: f32) {
        for b in self.list.iter_mut().filter(|b| b.up() && b.f.kind != Kind::Dog && b.at().distance(at) < reach) {
            (b.from, b.doing, b.goal, b.until) = (at, Doing::Flee, None, self.time + 3.5);
        }
    }

    /// A horn or a whistle, too far off to run from: heads go up, and the dog has something to say. What they do they go on with.
    pub fn heed(&mut self, at: Vec2, reach: f32, out: &mut Vec<News>) {
        for b in self.list.iter_mut().filter(|b| b.up() && b.at().distance(at) < reach) {
            if matches!(b.doing, Doing::Flee | Doing::Paw | Doing::Charge(_)) {
                continue;
            }
            // A second horn does not make the dog bark on top of itself.
            if b.f.kind == Kind::Dog && b.heeds.is_none() {
                out.push(News::Sound { name: "bark", at: b.f.at, volume: 0.6, pitch: 1.0 });
            }
            b.heeds = Some((at, self.time + self.luck.between(2.5, 5.0)));
        }
    }

    /// A ball from a gun. Whoever is hit falls stunned and gets up later.
    pub fn shot(&mut self, from: Vec3, to: Vec3, player: bool, out: &mut Vec<News>) {
        // A ball ends at the hide, which is some way from the middle.
        let to = to + (to - from).normalize_or_zero() * 1.2;
        let way = to - from;
        let hit = self.list.iter().enumerate().filter(|(_, b)| b.up()).filter_map(|(i, b)| {
            let half = b.f.kind.facts().half * b.f.size;
            let middle = b.f.at + Vec3::Y * half.y * 0.6;
            let t = ((middle - from).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let off = (from + way * t - middle).abs();
            (off.y < half.y * 0.5 && flat(off).length() < half.x.midpoint(half.z)).then_some((t, i))
        });
        if let Some((_, i)) = hit.min_by(|a, b| a.0.total_cmp(&b.0)) {
            self.hurt(i, player, out);
        }
    }
    /// A blast, or a fist or a bat, which only makes the big ones run.
    pub fn blow(&mut self, at: Vec3, radius: f32, fist: bool, player: bool, out: &mut Vec<News>) {
        for i in 0..self.list.len() {
            let b = &self.list[i];
            let near = b.f.at.y + b.f.kind.facts().half.y > at.y - radius;
            if b.up() && near && b.at().distance(flat(at)) < radius + b.f.kind.facts().half.x {
                if fist && b.f.kind.is_big() && b.f.kind != Kind::Bull {
                    let from = flat(at);
                    out.push(News::Harmed { at: b.at(), player });
                    let b = &mut self.list[i];
                    (b.from, b.doing, b.goal, b.until) = (from, Doing::Flee, None, self.time + 2.5);
                } else {
                    self.hurt(i, player, out);
                }
            }
        }
    }
    fn hurt(&mut self, i: usize, player: bool, out: &mut Vec<News>) {
        let b = &mut self.list[i];
        (b.doing, b.goal, b.until) = (Doing::Down, None, self.time + HURT_FOR);
        out.push(News::Sound { name: voice(b.f.kind).0, at: b.f.at, volume: 0.8, pitch: voice(b.f.kind).1 * 1.2 });
        out.push(News::Dust(b.f.at));
        out.push(News::Harmed { at: b.at(), player });
    }

    fn run_over(&mut self, s: &Senses, out: &mut Vec<News>) {
        for c in s.cars.iter().filter(|c| c.velocity.length() > 3.5) {
            let (z, x) = (ahead(c.yaw), Vec2::new(c.yaw.cos(), -c.yaw.sin()));
            for i in 0..self.list.len() {
                let b = &self.list[i];
                let (d, half) = (b.at() - c.at, b.f.kind.facts().half);
                // Small ones are quicker than any wheel.
                if b.up() && b.f.kind.is_big() && d.dot(x).abs() < c.half.x + half.x && d.dot(z).abs() < c.half.y + half.x + 0.3 {
                    self.hurt(i, c.player, out);
                }
            }
        }
    }

    // ---- those with a will of their own ---------------------------------------------------------------------------------

    fn bull(&mut self, i: usize, s: &Senses, out: &mut Vec<News>) {
        let time = self.time;
        let b = &mut self.list[i];
        let at = b.at();
        let near = s.hero.filter(|h| h.on_foot && h.free && inside(h.at, &BULL_FIELD));
        match b.doing {
            Doing::Down => {}
            Doing::Paw => {
                let Some(h) = near else {
                    (b.doing, b.until) = (Doing::Stand, time);
                    return;
                };
                b.f.yaw += turn(b.f.yaw, (h.at.x - at.x).atan2(h.at.y - at.y)).clamp(-3.0 * STEP, 3.0 * STEP);
                if time > b.until {
                    // He aims once, at where they are and a little on.
                    let way = (h.at + h.velocity * 0.35 - at).normalize_or(ahead(b.f.yaw));
                    (b.doing, b.until) = (Doing::Charge(way), time + CHARGES);
                    out.push(News::Sound { name: "moo", at: b.f.at, volume: 1.0, pitch: 0.62 });
                }
            }
            Doing::Charge(way) => {
                let hit = near.filter(|h| {
                    let d = h.at - at;
                    d.dot(way) > -0.4 && d.dot(way) < 1.9 && d.perp_dot(way).abs() < 0.85
                });
                if let Some(h) = hit {
                    let push = lift(way * 6.5, 3.2);
                    out.push(News::Knock { at: lift(h.at, 0.9), amount: 22.0, push });
                    out.push(News::Dust(lift(h.at, 0.1)));
                }
                let past = !inside(at + way * 1.2, &b.herd.rooms()[0].plot);
                if hit.is_some() || past || time > b.until {
                    (b.doing, b.goal, b.until, b.again) = (Doing::Stand, None, time + 2.5, time + RESTS);
                }
            }
            _ if time > b.again && near.is_some_and(|h| h.at.distance(at) < BULL_NEAR) => {
                (b.doing, b.goal, b.until) = (Doing::Paw, None, time + WARNS);
                out.push(News::Sound { name: "moo", at: b.f.at, volume: 0.9, pitch: 0.7 });
                out.push(News::Dust(b.f.at));
            }
            _ => {}
        }
    }

    fn goose(&mut self, i: usize, s: &Senses, out: &mut Vec<News>) {
        let time = self.time;
        let b = &mut self.list[i];
        // With a goal it follows a bucket, without one it is angry.
        let on = b.doing == Doing::Follow && b.goal.is_none();
        let Some(h) = s.hero.filter(|h| h.on_foot && h.free && !h.feed) else {
            // Gone, in a car, or on the ground: it has won.
            if on {
                (b.doing, b.until, b.again) = (Doing::Stand, time + 1.0, time + 5.0);
            }
            return;
        };
        let far = h.at.distance(b.at());
        if !b.up() || b.doing == Doing::Flee {
            return;
        }
        if on && (far > GEESE_FAR || !inside(h.at, &b.herd.rooms()[0].plot)) {
            (b.doing, b.goal, b.until, b.again) = (Doing::Stand, None, time + 1.0, time + 5.0);
        } else if !on && far < GEESE_NEAR && time > b.again && inside(h.at, &b.herd.rooms()[0].plot) {
            (b.doing, b.goal, b.until) = (Doing::Follow, None, time + 99.0);
            out.push(News::Sound { name: "gaggle", at: b.f.at, volume: 0.8, pitch: 1.0 });
        } else if on && far < 0.85 && time > b.again {
            b.again = time + 1.6;
            let push = lift((h.at - b.at()).normalize_or(Vec2::X) * 1.2, 0.0);
            out.push(News::Knock { at: lift(h.at, 0.5), amount: 2.0, push });
            out.push(News::Sound { name: "hiss", at: b.f.at, volume: 0.6, pitch: 0.9 });
        }
    }

    /// The dog lies beside the shepherd until it hears a word; then it gets behind the sheep and brings them to whoever spoke.
    fn dog(&mut self, i: usize, s: &Senses, sheep: Option<(Vec2, f32, Vec2)>, out: &mut Vec<News>) {
        let time = self.time;
        let b = &mut self.list[i];
        if b.doing == Doing::Down {
            return;
        }
        let (Some((middle, spread, last)), true, Some(h)) = (sheep, self.driving && time < self.works, s.hero) else {
            if b.doing == Doing::Follow {
                // Lies down where it is; goes home when the work is over.
                (b.doing, b.goal, b.until) = (Doing::Lie, None, if self.driving { time + 999.0 } else { time + 1.0 });
            } else if !self.driving && b.until > time + 60.0 {
                b.until = time;
            }
            return;
        };
        if b.doing != Doing::Follow {
            out.push(News::Sound { name: "bark", at: b.f.at, volume: 0.6, pitch: 1.15 });
        }
        // Near the pen it knows what is meant.
        let pen = Vec2::new(PEN.0.x - 2.0, 501.0);
        let mut to = if h.at.distance(pen) < 25.0 { pen } else { h.at };
        let (mut who, mut reach) = (middle, spread.min(7.0));
        if spread > 11.0 {
            (who, reach, to) = (last, 0.0, middle);
        }
        let back = (who - to).normalize_or(Vec2::NEG_X);
        let from = b.at() - who;
        let off = turn(from.x.atan2(from.y), back.x.atan2(back.y));
        // Round them, never through them.
        let place = if off.abs() > 0.5 {
            who + ahead(from.x.atan2(from.y) + 0.45 * off.signum()) * (reach + 8.0)
        } else {
            // It weaves, and presses in and out: a dog that lies in wait moves nobody.
            who + back * (reach + 0.5 - 2.0 * (time * 0.9).sin()) + back.perp() * 3.0 * (time * 0.55).sin()
        };
        let field = b.herd.rooms()[1].plot;
        (b.doing, b.goal, b.until) = (Doing::Follow, Some(((1, place.clamp(field.0, field.1)), Doing::Follow)), time + 1.0);
        b.again = if off.abs() > 0.5 { 7.5 } else { 3.8 };
    }

    // ---- thinking and going ---------------------------------------------------------------------------------------------

    fn think(&mut self, i: usize, s: &Senses) {
        let time = self.time;
        let b = &self.list[i];
        let (at, kind, herd) = (b.at(), b.f.kind, b.herd);
        if matches!(b.doing, Doing::Paw | Doing::Charge(_)) || b.herd == Herd::Dog && b.doing == Doing::Follow {
            return;
        }
        if kind.is_big() && kind != Kind::Bull && self.makes_room(i, s) {
            return;
        }
        let b = &self.list[i];
        // Whoever has feed is worth following, but not for the bull, the cat and the dog.
        let feeds = s.hero.filter(|h| h.feed && h.on_foot && h.at.distance(at) < SMELL);
        let eats = !matches!(kind, Kind::Bull | Kind::Cat | Kind::Dog) && !(self.driving && herd == Herd::Sheep);
        if let Some(h) = feeds.filter(|_| eats && !matches!(b.doing, Doing::Down | Doing::Away | Doing::Flee)) {
            let rooms = herd.rooms();
            let room = room_at(rooms, h.at);
            // Up to the fence, or to a polite distance.
            let place = h.at + (at - h.at).normalize_or(Vec2::X) * (1.4 + kind.facts().half.z);
            let place = place.clamp(rooms[room].plot.0, rooms[room].plot.1);
            let b = &mut self.list[i];
            (b.doing, b.goal, b.until) = (Doing::Follow, Some(((room, place), Doing::Stand)), time + 0.5);
            return;
        }
        if time < b.until {
            return;
        }
        if self.stray == Some(i) {
            // She has found good grass and stays.
            let b = &mut self.list[i];
            let home = b.room != ON_ROAD;
            (b.doing, b.goal, b.until) = (if home { Doing::Stand } else { Doing::Graze }, None, time + 1.0);
            return;
        }
        let (to, then) = self.wish(i, s.hour, s.rain);
        let long = match then {
            Doing::Lie => self.luck.between(20.0, 60.0),
            Doing::Away => 30.0,
            Doing::Drink(_) if is_milking(s.hour) => 60.0,
            Doing::Drink(_) => self.luck.between(6.0, 12.0),
            _ if kind.is_bird() => self.luck.between(2.0, 7.0),
            _ => self.luck.between(5.0, 18.0),
        };
        // It stays when it lies well and may go on doing so.
        let b = &mut self.list[i];
        if b.doing == then && b.goal.is_none() && to.0 == b.room && matches!(then, Doing::Lie | Doing::Away) && b.at().distance(to.1) < 25.0
        {
            b.until = time + long;
            return;
        }
        // A bite here, a step there: most of the time the next grass is near.
        let near = then == Doing::Graze && to.0 == b.room && b.at().distance(to.1) > 6.0 && b.at().distance(to.1) < 26.0;
        let place = if near { b.at() + (to.1 - b.at()).clamp_length_max(4.0) } else { to.1 };
        let way = place.distance(b.at()) / kind.facts().walk;
        b.send((to.0, place), then, time + way * 2.0 + long + if to.0 == b.room { 0.0 } else { 60.0 });
    }

    /// A big one that somebody has stood against for a while goes aside, so that it shuts nobody in.
    fn makes_room(&mut self, i: usize, s: &Senses) -> bool {
        let b = &mut self.list[i];
        let (at, half) = (b.at(), b.f.kind.facts().half * b.f.size);
        let hide = Lump { at, half: Vec2::new(half.x, half.z) * 0.85, yaw: b.f.yaw };
        let free = matches!(b.doing, Doing::Stand | Doing::Graze | Doing::Lie | Doing::Drink(_));
        let Some(h) = s.hero.filter(|h| free && h.on_foot && !h.feed && hide.out(h.at, 0.5).is_some()) else {
            b.touch = 0.0;
            return false;
        };
        b.touch += STEP;
        if b.touch < 2.5 {
            return false;
        }
        let (away, rooms) = ((at - h.at).normalize_or(Vec2::X), b.herd.rooms());
        let ways = [away, away.perp(), -away.perp()].map(|w| keep(rooms, at + w * 2.5));
        let to = ways.into_iter().find(|p| p.distance(at) > 1.5).unwrap_or(ways[0]);
        b.touch = 0.0;
        b.send((room_at(rooms, to), to), Doing::Stand, self.time + 4.0);
        true
    }

    /// Moves one of them, and bends it into what it does.
    fn go(&mut self, i: usize, s: &Senses, sheep: Option<(Vec2, f32, Vec2)>) {
        let (time, driving, stray) = (self.time, self.driving, self.stray == Some(i));
        let (luck_until, b) = (self.luck.between(4.0, 14.0), &self.list[i]);
        let (at, kind, facts, herd, room_for) = (b.at(), b.f.kind, b.f.kind.facts(), b.herd, b.f.kind.room());
        let rooms = herd.rooms();
        let (mut way, mut speed) = (Vec2::ZERO, 0.0);
        let mut here = b.room;
        let mut doing = b.doing;
        let (mut goal, mut until) = (b.goal, b.until);

        if driving && herd == Herd::Sheep && b.up() {
            (way, speed) = self.driven(i, s, sheep);
        } else {
            match doing {
                Doing::Down | Doing::Away | Doing::Paw => {}
                Doing::Flee => {
                    way = (at - b.from).normalize_or(ahead(b.f.yaw));
                    speed = if stray { facts.walk * 2.0 } else { facts.run };
                    // The stray goes home when she is shooed from the city's side.
                    if stray {
                        way.y *= 0.2;
                    }
                    let past = keep(rooms, at + way * 2.0);
                    way = (past - at).normalize_or_zero();
                    if time > until {
                        (doing, until) = (Doing::Stand, time + 1.5);
                    }
                }
                Doing::Charge(to) => (way, speed) = (to, facts.run),
                Doing::Follow if kind == Kind::Goose && goal.is_none() => {
                    if let Some(h) = s.hero.filter(|h| h.on_foot) {
                        (way, speed) = ((h.at - at).normalize_or_zero(), facts.run);
                    }
                }
                _ => {
                    if let Some((to, then)) = goal {
                        let next = rooms::next(rooms, &mut here, at, to);
                        let far = next - at;
                        let there = here == to.0 && at.distance(to.1) < 0.35 + 0.25 * room_for;
                        if there && doing != Doing::Follow {
                            (goal, doing) = (None, then);
                            if then == Doing::Graze || then == Doing::Stand {
                                until = until.min(time + luck_until);
                            }
                        } else if !there {
                            way = far.normalize_or_zero();
                            let hurry = if doing == Doing::Follow {
                                2.2
                            } else if s.rain > WET {
                                1.7
                            } else {
                                1.0
                            };
                            speed = if herd == Herd::Dog && doing == Doing::Follow { b.again } else { facts.walk * hurry };
                            if at.distance(to.1) < 1.2 && here == to.0 {
                                speed = speed.min(facts.walk);
                            }
                        }
                    }
                }
            }
        }

        // Room between them, and round what stands in the way.
        let mut push = Vec2::ZERO;
        if b.up() {
            for o in self.list.iter().filter(|o| o.herd == herd && o.up()) {
                let (d, least) = (at - o.at(), room_for + o.f.kind.room());
                let far = d.length();
                if far > 1e-3 && far < least {
                    push += d / far * (least - far) * if speed > 0.0 { 1.4 } else { 0.5 };
                }
            }
        }
        // Nobody walks into people, or into something that stands there.
        let on_foot = s.hero.filter(|h| h.on_foot);
        if speed > 0.0 && !matches!(doing, Doing::Charge(_)) && kind != Kind::Goose {
            let reach = facts.half.z + 0.45;
            if on_foot.is_some_and(|h| h.at.distance(at) < reach + 0.5 && (h.at - at).dot(way) > 0.0) {
                speed = 0.0;
            }
        }
        let b = &mut self.list[i];
        let f = &mut b.f;
        let mut target = f.yaw;
        if speed > 0.0 {
            target = way.x.atan2(way.y);
        } else if let Doing::Drink(to) = doing {
            target = (to.x - at.x).atan2(to.y - at.y);
        }
        let big = matches!(kind, Kind::Cow | Kind::Bull | Kind::Donkey);
        let quick = if big { 1.7 } else { 4.5 } * if speed > facts.walk * 1.8 { 1.8 } else { 1.0 };
        let off = turn(f.yaw, target);
        f.yaw = turn(0.0, f.yaw + off.clamp(-quick * STEP, quick * STEP));
        let goes = speed * off.cos().max(0.0);
        let gain = if matches!(doing, Doing::Charge(_)) { 11.0 } else { 5.5 } * STEP;
        f.speed += (goes - f.speed).clamp(-gain, gain);
        let mut p = at + ahead(f.yaw) * f.speed * STEP + push * (2.0 * STEP);
        for l in &self.lumps[herd as usize] {
            if let Some(out) = l.out(p, room_for) {
                p += out;
                // Along the edge, or it would stand there for ever.
                let along = out.normalize_or_zero().perp();
                p += along * if along.dot(way) < 0.0 { -1.0 } else { 1.0 } * f.speed.min(1.5) * 0.6 * STEP;
            }
        }
        // A car that hardly moves is a thing like any other: it pushes them aside, and is not shut in by them.
        for c in s.cars.iter().filter(|c| c.velocity.length() < 2.5) {
            let car = Lump { at: c.at, half: c.half, yaw: c.yaw };
            p += car.out(p, room_for).unwrap_or(Vec2::ZERO);
        }
        // The driven flock may take the pen's door, everybody else keeps to the rooms; both stay inside.
        p = keep(rooms, p);
        if driving && herd == Herd::Sheep {
            if here == FIELD && p.x > PEN.0.x + 1.0 {
                here = IN_PEN;
            } else if here == IN_PEN {
                p = p.clamp(rooms[IN_PEN].plot.0, rooms[IN_PEN].plot.1);
            }
        } else if matches!(doing, Doing::Flee | Doing::Follow) || stray {
            here = room_at(rooms, p);
        }
        f.phase = (f.phase + f.speed * STEP / (facts.stride * f.size) * std::f32::consts::TAU).rem_euclid(1e4);
        f.at = lift(p, f.at.y);
        (b.room, b.doing, b.goal, b.until) = (here, doing, goal, until);
        self.bend(i);
        if self.list[i].doing == Doing::Down && time > until {
            let b = &mut self.list[i];
            (b.doing, b.until) = (Doing::Stand, time + 2.0);
        }
    }

    /// Sheep in front of a dog: away from it and from people, together, and through the open pen when they see it.
    fn driven(&self, i: usize, s: &Senses, sheep: Option<(Vec2, f32, Vec2)>) -> (Vec2, f32) {
        let b = &self.list[i];
        let at = b.at();
        let (mut force, mut pressed) = (Vec2::ZERO, 0.0f32);
        let mut from = |p: Vec2, reach: f32, strong: f32| {
            let near = 1.0 - at.distance(p) / reach;
            if near > 0.0 {
                force += (at - p).normalize_or(Vec2::X) * near * strong;
                pressed = pressed.max(near);
            }
        };
        if let Some(d) = self.list.iter().find(|b| b.herd == Herd::Dog && b.up() && (b.room == 1 || b.doing == Doing::Follow)) {
            // A dog that lies frightens nobody.
            from(d.at(), if d.doing == Doing::Follow { 10.0 } else { 3.0 }, 2.2);
        }
        if let Some(h) = s.hero {
            from(h.at, if h.on_foot { 4.5 } else { 9.0 }, 2.0);
        }
        let deep = Vec2::new(-858.0, 501.0);
        let door = Vec2::new(PEN.0.x, 501.0);
        let far = door.distance(at);
        if b.room == IN_PEN {
            force += (deep - at) * 0.15;
        } else if far < 3.6 {
            // In the door already: on, with or without a dog.
            force += (deep - at).normalize_or_zero() * 1.1;
        } else if pressed > 0.0 {
            if let Some((middle, ..)) = sheep {
                force += (middle - at).normalize_or_zero() * 0.55 * (middle.distance(at) / 5.0).min(1.0);
            }
            if far < 16.0 {
                force += (door - at).normalize_or_zero() * 1.1;
            }
        }
        let strong = force.length();
        if strong > 0.12 { (force / strong, (strong * 2.2).min(5.0)) } else { (Vec2::ZERO, 0.0) }
    }

    /// Head, legs and wings go after what it does, never at once.
    fn bend(&mut self, i: usize) {
        let time = self.time;
        let b = &mut self.list[i];
        b.heeds = b.heeds.filter(|h| time < h.1);
        let heeds = b.heeds.map(|h| h.0 - b.at());
        let (doing, going) = (b.doing, b.goal.is_some() || b.f.speed > 0.15);
        let f = &mut b.f;
        let ease = |now: &mut f32, to: f32, rate: f32| *now += (to - *now).clamp(-rate * STEP, rate * STEP);
        let bird = f.kind.is_bird();
        let beat = (time * if bird { 1.7 } else { 0.21 } + f.seed).sin();
        let down = match doing {
            _ if going || heeds.is_some() => 0.0,
            // Between bites they look up.
            Doing::Graze if beat > if bird { 0.1 } else { -0.75 } => 1.0,
            Doing::Drink(_) => 0.55,
            Doing::Paw => 0.45,
            _ => 0.0,
        };
        let down = if matches!(doing, Doing::Charge(_)) { 0.5 } else { down };
        ease(&mut f.down, down, if bird { 4.5 } else { 1.3 });
        ease(&mut f.rest, f32::from(u8::from(doing == Doing::Lie && !going)), if bird { 2.0 } else { 0.7 });
        ease(&mut f.fall, f32::from(u8::from(doing == Doing::Down)), 2.6);
        let wings = bird && (doing == Doing::Flee || doing == Doing::Follow && f.kind == Kind::Goose);
        ease(&mut f.flap, f32::from(u8::from(wings)), 5.0);
        let look = match heeds {
            Some(to) if !going => turn(f.yaw, to.x.atan2(to.y)).clamp(-0.9, 0.9),
            _ => (time * 0.31 + f.seed).sin().powi(3) * if going { 0.2 } else { 0.7 },
        };
        ease(&mut f.look, look, if heeds.is_some() { 2.4 } else { 0.9 });
        f.paws = doing == Doing::Paw;
    }

    /// The height under it, and whether it swims.
    fn stand(&mut self, i: usize) {
        let b = &mut self.list[i];
        let ring = if b.herd == Herd::Pond { ((b.at() - POND) / POND_RADII).length() } else { 9.0 };
        let on_pond = ring < 0.96;
        let floor = match b.herd {
            Herd::Cows if b.room == IN_BARN || b.room == MILKING => 0.055,
            Herd::Cat if b.room == 1 => 0.05,
            _ if on_pond => POND_TOP,
            // The bank, as it is built.
            _ if ring < 1.07 => 0.09 + (ring - 0.98).max(0.0) * 0.9,
            _ if ring < 1.18 => 0.17 - (ring - 1.07) * 1.27,
            _ => 0.03,
        };
        let to = f32::from(u8::from(on_pond));
        b.f.float += (to - b.f.float).clamp(-4.0 * STEP, 4.0 * STEP);
        b.f.at.y += (floor - b.f.at.y).clamp(-0.6 * STEP, 0.6 * STEP);
    }

    /// Now and then somebody says something.
    fn voices(&mut self, s: &Senses, out: &mut Vec<News>) {
        if self.time < self.voice {
            return;
        }
        self.voice = self.time + self.luck.between(2.5, 7.0);
        let i = (self.luck.unit() * self.list.len() as f32) as usize;
        let b = &self.list[i];
        let dawn = (4.8..8.0).contains(&s.hour);
        if (dawn || b.f.kind == Kind::Rooster) && !is_night(s.hour) && self.time > self.crowed + if dawn { 45.0 } else { 90.0 } {
            if let Some(r) = self.list.iter().find(|b| b.f.kind == Kind::Rooster && b.up()) {
                self.crowed = self.time;
                out.push(News::Sound { name: "crow", at: r.f.at, volume: 0.9, pitch: 1.0 });
            }
            return;
        }
        let asleep = is_night(s.hour) && self.luck.unit() < 0.8;
        if b.up() && !asleep && b.f.at.distance(s.eye) < 70.0 && !matches!(b.f.kind, Kind::Cat | Kind::Dog | Kind::Rooster) {
            let (name, pitch) = voice(b.f.kind);
            out.push(News::Sound { name, at: b.f.at, volume: 0.55, pitch: pitch * self.luck.between(0.92, 1.08) });
        }
    }

    // ---- for the player -------------------------------------------------------------------------------------------------

    /// The friendly animal in reach.
    pub fn in_reach(&self, at: Vec2, yaw: f32) -> Option<usize> {
        let ok = |b: &Beast| b.up() && !matches!(b.f.kind, Kind::Bull | Kind::Hen | Kind::Rooster | Kind::Duck | Kind::Goose);
        let near = |b: &Beast| b.at().distance(at) - b.f.kind.facts().half.x;
        let all = self.list.iter().enumerate().filter(|(_, b)| ok(b) && near(b) < 1.5 && (b.at() - at).dot(ahead(yaw)) > 0.0);
        all.min_by(|a, b| near(a.1).total_cmp(&near(b.1))).map(|(i, _)| i)
    }
    /// It stands still for a pat, and says something.
    pub fn pat(&mut self, i: usize, out: &mut Vec<News>) {
        let time = self.time;
        let b = &mut self.list[i];
        let (name, pitch) = voice(b.f.kind);
        out.push(News::Sound { name, at: b.f.at, volume: 0.6, pitch });
        b.touch = -4.0;
        if !matches!(b.doing, Doing::Lie | Doing::Flee) {
            (b.doing, b.goal, b.until) = (Doing::Stand, None, time + 4.0);
        }
    }

    /// Lets a cow out onto the road.
    pub fn let_out(&mut self, at: Vec2) -> usize {
        let i = 5;
        let b = &mut self.list[i];
        b.f.at = lift(at, 0.03);
        (b.room, b.doing, b.goal, b.until) = (ON_ROAD, Doing::Graze, None, self.time + 1.0);
        self.stray = Some(i);
        i
    }

    /// Big ones near a place as they stand in the way: number, middle, half size and direction.
    pub fn bulk(&self, eye: Vec2) -> impl Iterator<Item = (usize, Vec3, Vec3, f32)> {
        const NEAR: f32 = 26.0;
        const MOST: usize = 14;
        let near =
            move |b: &Beast| self.awake && b.up() && b.f.kind.is_big() && b.f.fall < 0.1 && b.at().distance_squared(eye) < NEAR * NEAR;
        let all = self.list.iter().enumerate().filter(move |(_, b)| near(b)).take(MOST);
        all.map(|(i, b)| {
            let half = b.f.kind.facts().half * b.f.size;
            let high = half.y * (1.0 - 0.45 * b.f.rest);
            (i, lift(b.at(), high / 2.0), Vec3::new(half.x * 0.85, high / 2.0, half.z * 0.85), b.f.yaw)
        })
    }
}

fn here_or(p: Vec2, plot: &Plot) -> Vec2 {
    if inside(p, plot) { p } else { (plot.0 + plot.1) / 2.0 }
}

/// The sound of a kind, and how high it is.
pub fn voice(kind: Kind) -> (&'static str, f32) {
    match kind {
        Kind::Cow => ("moo", 1.0),
        Kind::Calf => ("moo", 1.5),
        Kind::Bull => ("moo", 0.7),
        Kind::Sheep => ("baa", 1.0),
        Kind::Goat => ("baa", 1.35),
        Kind::Pig => ("oink", 1.0),
        Kind::Donkey => ("gaggle", 0.55),
        Kind::Dog => ("bark", 1.1),
        Kind::Cat => ("purr", 1.0),
        Kind::Hen => ("cluck", 1.0),
        Kind::Rooster => ("cluck", 0.8),
        Kind::Duck => ("gaggle", 1.6),
        Kind::Goose => ("gaggle", 1.0),
    }
}
