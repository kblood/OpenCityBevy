//! One person: what they are doing, and the steps they take. Each thought leaves [`Orders`] that hold until the next one.

use crate::{
    lights::{Car, Lamp, may_cross},
    streets::{RADIUS, Streets, depth, in_solid, right, yaw_of},
    temper::{Reaction, Sort, hash},
    trouble::Trouble,
};
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::collections::{HashMap, VecDeque};

mod life;
pub use life::WET;

/// Any person or car, ours or not. The plugin uses the entity's bits.
pub type Id = u64;

/// Small seeded chance (SplitMix64).
#[derive(Clone, Copy, Debug)]
pub struct Luck(pub u64);
impl Luck {
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u32 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Walker,
    Player,
    Officer,
    Other,
}

/// Anybody in the street, as the others see them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Someone {
    pub id: Id,
    pub at: Vec2,
    pub velocity: Vec2,
    pub kind: Kind,
    /// Who they stand talking with.
    pub talks_to: Option<Id>,
    /// Fleeing, cowering, robbing or otherwise not to be bothered.
    pub busy: bool,
    pub down: bool,
}

/// The player, as far as the street cares.
#[derive(Clone, Copy, Debug, Default)]
pub struct Player {
    pub id: Id,
    pub at: Vec2,
    pub y: f32,
    pub velocity: Vec2,
    /// On foot, alive and in play.
    pub on_foot: bool,
    pub armed: bool,
    pub long_gun: bool,
    /// The face is hidden.
    pub masked: bool,
    /// The line of the aim: the eye and the way it looks.
    pub aim: Option<(Vec3, Vec3)>,
    pub cash: i64,
    pub stars: u8,
}

/// Everything outside the crowd at one moment.
pub struct Scene<'a> {
    pub now: f64,
    pub hour: f32,
    pub rain: f32,
    pub solids: &'a World,
    pub cars: &'a [Car],
    /// The player on foot, officers, mission people: everyone who is not of the crowd.
    pub others: &'a [Someone],
    pub player: Player,
    /// For each crossing of [`Streets::crossings`] what it shows people walking along x and along z; none without a signal.
    pub lamps: &'a [Option<[Lamp; 2]>],
}

/// Everybody on a grid, for looking round.
#[derive(Default)]
pub struct Near {
    pub all: Vec<Someone>,
    heads: Vec<u32>,
    next: Vec<u32>,
    index: HashMap<Id, u32>,
}
const BUCKETS: usize = 512;
const REACH: f32 = 3.0;
fn bucket(x: i32, z: i32) -> usize {
    ((x.wrapping_mul(73_856_093) ^ z.wrapping_mul(19_349_663)) as u32 as usize) % BUCKETS
}
impl Near {
    pub fn clear(&mut self) {
        self.all.clear();
        self.next.clear();
        self.index.clear();
        self.heads.clear();
        self.heads.resize(BUCKETS, u32::MAX);
    }
    pub fn add(&mut self, who: Someone) {
        let i = self.all.len() as u32;
        let head = &mut self.heads[bucket((who.at.x / REACH).floor() as i32, (who.at.y / REACH).floor() as i32)];
        self.next.push(*head);
        *head = i;
        self.index.insert(who.id, i);
        self.all.push(who);
    }
    pub fn find(&self, id: Id) -> Option<&Someone> {
        self.index.get(&id).map(|&i| &self.all[i as usize])
    }
    /// Which of two comes first. Not by their numbers: a computer hands those out in another order each time.
    pub fn before(&self, a: Id, b: Id) -> bool {
        self.index.get(&a) < self.index.get(&b)
    }
    /// Everyone within 3 m or so of `p`.
    pub fn round(&self, p: Vec2) -> impl Iterator<Item = &Someone> {
        let (x, z) = ((p.x / REACH).floor() as i32, (p.y / REACH).floor() as i32);
        let cells = (0..if self.heads.is_empty() { 0 } else { 9 }).map(move |i| (x + i % 3 - 1, z + i / 3 - 1));
        cells.flat_map(move |(cx, cz)| {
            let first = self.heads[bucket(cx, cz)];
            std::iter::successors((first != u32::MAX).then_some(first), |&i| {
                let next = self.next[i as usize];
                (next != u32::MAX).then_some(next)
            })
            .map(|i| &self.all[i as usize])
            // Two cells may share a bucket.
            .filter(move |s| ((s.at.x / REACH).floor() as i32, (s.at.y / REACH).floor() as i32) == (cx, cz))
        })
    }
    pub fn within(&self, p: Vec2, reach: f32) -> usize {
        self.all.iter().filter(|s| s.at.distance_squared(p) < reach * reach).count()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    #[default]
    Move,
    Talk,
    Phone,
    /// The phone held up at something.
    Film,
    /// Plays the guitar.
    Play,
    Sit,
    Cower,
    HandsUp,
    /// A weapon held on somebody.
    Threaten,
}

/// What the body is to do until the next thought.
#[derive(Clone, Copy, Debug, Default)]
pub struct Orders {
    pub velocity: Vec2,
    pub face: Option<f32>,
    pub pose: Pose,
    /// Sitting: the seat, and where to stand up again.
    pub seat: Option<Seat>,
}
/// Seconds a walk to a door may take before the mind gives it up and walks away instead.
pub const ENTRY_GIVE_UP: f64 = 12.0;

/// A walk off the pavement: each point is walked to in turn; standing at the last one for `hold` seconds ends it (`done`).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub points: Vec<Vec2>,
    pub at: usize,
    /// When the current point began to be walked to.
    pub since: f64,
    pub hold: f64,
    pub done: Option<f64>,
}
impl Entry {
    pub fn new(points: Vec<Vec2>, hold: f64, now: f64) -> Entry {
        Entry { points, at: 0, since: now, hold, done: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub at: Vec2,
    pub yaw: f32,
    pub up: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    Walk,
    /// At a crossing that does not let them over yet.
    Wait,
    Idle,
    Phone,
    Talk(Id),
    Sit {
        bench: u16,
        seat: u8,
    },
    /// Under the roof of a bus stop: for the bus, or until the rain stops.
    Shelter {
        shelter: u16,
        place: u8,
    },
    /// At a stage: place 0 plays, the others listen.
    Band {
        stage: u16,
        place: u8,
    },
    /// Has something to say to somebody's face.
    Speak(Id),
    Look(Vec2),
    /// Films what happened there.
    Film(Vec2),
    BackOff(Vec2),
    Cower,
    /// Held up by somebody.
    HandsUp(Id),
    Flee(Vec2),
    Fight(Id),
    /// On the phone to the police.
    Call,
    /// A criminal on the way to a victim, then holding them up.
    Stalk(Id),
    Rob(Id),
    /// Walks to a parked car, looks round and sees to its lock.
    Breaks(Id),
    /// Gets into somebody else's car: core moves the body there.
    GetsIn(Id),
    /// On the ground.
    Down,
}
impl Doing {
    /// Which frights still get through: only stronger ones than what they are doing about already.
    pub fn rank(self) -> i32 {
        match self {
            // Whoever talks with the player does not turn away for a horn or a siren.
            Doing::Look(_) | Doing::Film(_) | Doing::Speak(_) => Reaction::Look as i32,
            Doing::BackOff(_) => Reaction::BackOff as i32,
            Doing::Cower => Reaction::Cower as i32,
            Doing::Flee(_) => Reaction::Flee as i32,
            // Someone on the phone or in a mugger's hands goes on until it gets really dangerous.
            Doing::HandsUp(_) | Doing::Call | Doing::Stalk(_) | Doing::Rob(_) | Doing::Breaks(_) => Reaction::BackOff as i32,
            Doing::Fight(_) | Doing::GetsIn(_) | Doing::Down => i32::MAX,
            _ => 0,
        }
    }
    /// About their own business, as on any day.
    pub fn at_ease(self) -> bool {
        use Doing::*;
        matches!(self, Walk | Wait | Idle | Phone | Talk(_) | Sit { .. } | Shelter { .. } | Band { .. })
    }
    pub fn busy(self) -> bool {
        self.rank() >= Reaction::BackOff as i32
    }
}

/// A call to the police that somebody means to make, or is making.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    /// The host's number of the crime.
    pub crime: u32,
    pub by: Id,
    pub grave: u8,
    pub at: Vec2,
    /// Over the first shock: from here on they take the phone out as soon as they feel safe.
    pub ready: f64,
    /// Dialling and talking.
    pub seconds: f32,
    pub begun: bool,
}

/// What people do to others or tell the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Attack {
        who: Id,
        whom: Id,
        skill: f32,
    },
    /// Held somebody up. The host reports the robbery.
    Robbed {
        by: Id,
        victim: Id,
        at: Vec2,
    },
    /// Somebody phones about crime number `crime`.
    Phones {
        who: Id,
        crime: u32,
        seconds: f32,
    },
    HangsUp {
        who: Id,
    },
    /// Cash falls to the ground.
    Drops {
        at: Vec2,
        amount: i64,
    },
    /// A mugger takes the player's money.
    Takes {
        from: Id,
        amount: i64,
    },
    /// Somebody the player helped gives him this.
    Rewards {
        amount: i64,
    },
    Says {
        who: Id,
        line: Speech,
    },
    /// The button at a crossing: the crossing, and 0 for walking along x or 1 along z.
    Presses {
        crossing: u32,
        axis: usize,
    },
    /// A criminal draws.
    Arms {
        who: Id,
    },
    /// Gets in at the wheel of a car that is not theirs, over the driver if there is one.
    TakesCar {
        who: Id,
        car: Id,
    },
    /// Far away, or one too many: take them out of the world.
    Leaves {
        who: Id,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speech {
    /// A mugger to the player, and how it ends.
    Demand,
    Thanks,
    Refused,
    /// Somebody the player holds up.
    TakeIt,
    FightsBack,
    /// A caller the player stops.
    PutsPhoneAway,
    /// Somebody in the hands of a mugger, and when the player has helped.
    Help,
    Saved,
    /// A mugger the player disturbs: he fights, or he runs.
    StayOut,
    NotWorthIt,
    /// Somebody at the lock of a car whom the player disturbs, in the same two ways; and the car's owner after that.
    WalkOn,
    WrongCar,
    KeptWatch,
    /// To a driver, and what the owner of a stolen car shouts. Which of the lines it is comes from the seed.
    OutOfTheCar,
    MyCar(u32),
    /// The player ran into them. Which of the lines it is comes from the seed.
    Hey(u32),
    /// A car behind them blew its horn. The line comes from the seed.
    Honked(u32),
    ComeHere,
    KeepRunning,
    /// Beside an accident.
    Films(u32),
    /// After some music.
    Likes(u32),
}

/// Orders from one mind to another, carried out after everybody has thought.
#[derive(Clone, Copy, Debug)]
pub enum Nudge {
    HandsUp {
        who: Id,
        by: Id,
    },
    /// The mugger `by` has what he wants and turns away.
    LetGo {
        who: Id,
        by: Id,
    },
}

pub struct Mind {
    pub id: Id,
    pub seed: u32,
    pub sort: Sort,
    /// 0 fearful to 1 fearless.
    pub nerve: f32,
    pub criminal: bool,
    pub luck: Luck,
    pub at: Vec2,
    pub y: f32,
    pub velocity: Vec2,
    /// Which way they face, from where they last moved.
    pub facing: Vec2,
    pub link: u32,
    pub route: VecDeque<u32>,
    /// Which part of the pavement they like, -1 left to 1 right.
    side: f32,
    pub pace: f32,
    pub hurry_until: f64,
    /// Out for a run.
    pub jogs: bool,
    /// The stage they play at.
    pub plays: Option<u16>,
    /// Under an open umbrella, unless they sit or run.
    pub umbrella: bool,
    /// Has brought something to eat to the bench.
    pub eats: bool,
    /// How often the player ran into them lately, and when last.
    pub(crate) pushed: (u32, f64),
    pub doing: Doing,
    pub since: f64,
    pub until: f64,
    /// A spot off the line to stand in.
    spot: Option<Vec2>,
    /// A walk off the pavement: through a door, or to the front of a house. See [`Entry`].
    pub entry: Option<Entry>,
    /// On the way to a car they go by here first, and why they last left one alone.
    via: Option<Vec2>,
    pub(crate) gave_up: &'static str,
    /// Which side they pass others on, kept for a moment so that nobody dithers.
    pass: f32,
    pass_until: f64,
    /// Sent back to the kerb once already: goes however late next time.
    late: bool,
    pub next: f64,
    anchor: Vec2,
    anchor_at: f64,
    /// How often in a row they got nowhere.
    pub stuck: u8,
    pub orders: Orders,
    pub call: Option<Call>,
    /// Whose drawn weapon they have reacted to, and until when that holds.
    pub used_to: Option<(Id, f64)>,
    /// Muggings: when a criminal may try again, what he took from the player, when the police are after him; whether somebody
    /// was held up before.
    pub ready_at: f64,
    pub loot: i64,
    /// How much of that was the player's.
    pub from_player: i64,
    pub hot_until: f64,
    pub robbed: bool,
    /// Has done the one thing that starts what they are doing: pressed the button, sat down.
    told: bool,
    /// Cowers because there is no way out.
    cornered: bool,
    /// When they look for a bench or a bus stop again, and in the rain for a roof.
    bench_at: f64,
    roof_at: f64,
    strike_at: f64,
    pub born: f64,
}

/// What a mind can see and write while it thinks.
pub struct Ctx<'a> {
    pub scene: &'a Scene<'a>,
    pub streets: &'a Streets,
    pub near: &'a Near,
    pub trouble: &'a Trouble,
    pub deeds: &'a mut Vec<Deed>,
    pub nudges: &'a mut Vec<Nudge>,
    /// Taken seats, as bench and place.
    pub seats: &'a mut Vec<(u16, u8)>,
    /// Taken places under a roof, as shelter and place.
    pub stands: &'a mut Vec<(u16, u8)>,
    /// Taken places at a stage; whoever has number 0 plays.
    pub band: &'a mut Vec<(u16, u8)>,
}

const RUN: f32 = 3.35;
/// This near to a player whom others shoot at, people are in the line of fire of all of them.
const HEART: f32 = 18.0;
/// There they lie frozen only this long.
const FROZEN: f64 = 2.5;
/// This near to that player they stop everybody from shooting, wherever the shot comes from, and lie there no longer than this.
const BESIDE: f32 = 8.0;
const SHOCK: f64 = 0.8;
static CALM: Trouble = Trouble { places: Vec::new() };

impl Mind {
    pub fn new(id: Id, seed: u32, criminal: bool, at: Vec2, y: f32, link: u32, now: f64) -> Mind {
        let mut luck = Luck(u64::from(seed) ^ 0x0C70_17D5);
        Mind {
            id,
            seed,
            sort: Sort::of(seed),
            nerve: hash(seed ^ 0x5EED) as f32 / u32::MAX as f32,
            criminal,
            at,
            y,
            velocity: Vec2::ZERO,
            facing: Vec2::Y,
            link,
            route: VecDeque::new(),
            // People keep right, more or less.
            side: luck.between(-0.35, 0.95),
            pace: luck.between(1.05, 1.5),
            hurry_until: 0.0,
            jogs: false,
            plays: None,
            umbrella: false,
            eats: false,
            pushed: (0, f64::NEG_INFINITY),
            doing: Doing::Walk,
            since: now,
            until: 0.0,
            spot: None,
            entry: None,
            via: None,
            gave_up: "",
            pass: 1.0,
            pass_until: 0.0,
            late: false,
            next: now + f64::from(luck.between(0.0, 0.15)),
            anchor: at,
            anchor_at: now,
            stuck: 0,
            orders: Orders::default(),
            call: None,
            used_to: None,
            ready_at: now + f64::from(luck.between(8.0, 30.0)),
            loot: 0,
            from_player: 0,
            hot_until: 0.0,
            robbed: false,
            told: false,
            cornered: false,
            bench_at: now + f64::from(luck.between(2.0, 20.0)),
            roof_at: now + f64::from(luck.between(0.0, 3.0)),
            strike_at: 0.0,
            born: now,
            luck,
        }
    }

    pub fn someone(&self) -> Someone {
        Someone {
            id: self.id,
            at: self.at,
            velocity: self.velocity,
            kind: Kind::Walker,
            talks_to: if let Doing::Talk(with) = self.doing { Some(with) } else { None },
            busy: self.doing.busy(),
            down: self.doing == Doing::Down,
        }
    }

    pub fn dead(&self) -> bool {
        self.doing == Doing::Down && self.until == f64::INFINITY
    }

    pub fn start(&mut self, doing: Doing, now: f64, seconds: f32) {
        self.doing = doing;
        self.since = now;
        self.until = now + f64::from(seconds);
        self.spot = None;
        self.orders = Orders::default();
        self.next = now;
        self.told = false;
        self.cornered = false;
        (self.anchor, self.anchor_at) = (self.at, now);
    }

    pub fn on_crossing(&self, streets: &Streets) -> bool {
        streets.link(self.link).crossing.is_some()
    }

    /// Seconds between two thoughts: people near the player think faster.
    pub fn rest(&self, player: Vec2) -> f64 {
        let hz = match self.at.distance(player) {
            d if d < 25.0 => 12.0,
            d if d < 60.0 || self.doing.busy() => 8.0,
            _ => 5.0,
        };
        1.0 / hz
    }

    // ---- frights --------------------------------------------------------------------------------------------------------------

    pub fn flee(&mut self, from: Vec2, streets: &Streets, now: f64) {
        let seconds = self.luck.between(9.0, 14.0);
        if let Doing::Flee(_) = self.doing {
            // Another shot: keep running, from there.
            (self.doing, self.until) = (Doing::Flee(from), now + f64::from(seconds));
            return;
        }
        self.start(Doing::Flee(from), now, seconds);
        // The way on is found at the end of this line, see `plan`.
        self.route.clear();
        let link = streets.link(self.link);
        // Turn round when the line leads towards the danger. Far out on a crossing, go on to the nearer kerb.
        let toward = (link.b - self.at).dot(self.at - from) < 0.0;
        let halfway = link.crossing.is_some() && link.place(self.at).0 > link.length * 0.5;
        if toward && !halfway {
            self.link ^= 1;
        }
        self.stuck = 0;
    }

    pub fn frighten(&mut self, reaction: Reaction, from: Vec2, streets: &Streets, now: f64) {
        let crossing = self.on_crossing(streets) && self.doing != Doing::Wait;
        match reaction {
            Reaction::Ignore => {}
            // Nobody stands about on a crossing.
            Reaction::Look | Reaction::BackOff if crossing => self.hurry_until = now + 8.0,
            Reaction::Look => {
                let seconds = self.luck.between(3.5, 9.0);
                self.start(Doing::Look(from), now, seconds);
            }
            Reaction::BackOff => {
                let seconds = self.luck.between(2.0, 3.5);
                self.start(Doing::BackOff(from), now, seconds);
            }
            Reaction::Cower if !crossing => {
                let seconds = 4.5 + self.luck.between(0.0, 2.5);
                if self.doing != Doing::Cower {
                    self.start(Doing::Cower, now, seconds);
                }
                self.until = now + f64::from(seconds);
            }
            // Nowhere to run: they stay down.
            Reaction::Flee if self.cornered => self.until = now + f64::from(self.luck.between(3.0, 6.0)),
            Reaction::Cower | Reaction::Flee => self.flee(from, streets, now),
        }
    }

    /// Walks on, away from `from`, in some haste.
    fn walk_away(&mut self, from: Vec2, c: &Ctx) {
        let (streets, now) = (c.streets, c.scene.now);
        self.start(Doing::Walk, now, 0.0);
        let link = streets.link(self.link);
        if (link.b - self.at).dot(self.at - from) < 0.0 && link.crossing.is_none() {
            self.link ^= 1;
        }
        self.route = streets.escape(streets.link(self.link).to, from, c.trouble).into();
        self.hurry_until = now + 10.0;
    }

    /// Runs out of a dangerous place, and turns round before one that lies ahead.
    fn keep_clear(&mut self, c: &Ctx) {
        let now = c.scene.now;
        let stands_about = matches!(self.doing, Doing::Look(_) | Doing::Film(_) | Doing::Speak(_) | Doing::BackOff(_));
        if !self.doing.at_ease() && !stands_about {
            return;
        }
        if let Some(p) = c.trouble.around(self.at, 0.0) {
            return self.flee(self.heart(c).unwrap_or(p.at), c.streets, now);
        }
        if self.doing != Doing::Walk || self.on_crossing(c.streets) {
            return;
        }
        let link = c.streets.link(self.link);
        if let Some(p) = c.trouble.bars(self.at, link.b) {
            if c.trouble.bars(self.at, link.a).is_some() {
                return self.look_on(p.at, now);
            }
            self.link ^= 1;
            self.route.clear();
            self.hurry_until = now + 8.0;
        }
    }

    /// Stops where it is safe and looks that way.
    fn look_on(&mut self, at: Vec2, now: f64) {
        let seconds = self.luck.between(4.0, 9.0);
        self.start(Doing::Look(at), now, seconds);
    }

    /// Where the player is, when others fight them there and this one is in the middle of it.
    fn heart(&self, c: &Ctx) -> Option<Vec2> {
        let p = c.scene.player.at;
        (self.at.distance_squared(p) < HEART * HEART && c.trouble.around(p, 0.0).is_some()).then_some(p)
    }

    /// What to run from. In the middle of a fight that is only the middle: whoever weighs up every gun around it stays there, in
    /// everybody's line of fire.
    fn danger<'a>(&self, c: &Ctx<'a>, from: Vec2) -> (Vec2, &'a Trouble) {
        self.heart(c).map_or((from, c.trouble), |p| (p, &CALM))
    }

    /// Whether there is anywhere to run from here, away from `from`.
    fn way_out(&self, c: &Ctx, from: Vec2) -> bool {
        let (from, trouble) = self.danger(c, from);
        let link = c.streets.link(self.link);
        // The same end of the line that `flee` runs to.
        let (end, node) = if (link.b - self.at).dot(self.at - from) < 0.0 { (link.a, link.from) } else { (link.b, link.to) };
        // Off the pavement both ends may lie behind the danger.
        let onward = end.distance(from) > self.at.distance(from) - 0.5;
        let ways = || !c.streets.escape(node, from, trouble).is_empty() || self.way_over(c, node, from).is_some();
        onward && (self.at.distance(end) > 4.0 || ways())
    }

    /// Open ground off the pavement, farther from `from`, for whoever has no other way.
    fn open_ground(&self, c: &Ctx, from: Vec2) -> Option<Vec2> {
        let (away, here) = ((self.at - from).normalize_or(Vec2::X), self.at.distance(from));
        let turns = [0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5].map(|t| Vec2::from_angle(t).rotate(away));
        let spots = [9.0f32, 6.0, 3.0].into_iter().flat_map(|far| turns.map(|way| (way, far)));
        let open = |&(way, far): &(Vec2, f32)| {
            let steps = (far / 0.5) as i32;
            (self.at + way * far).distance(from) > here + 1.5
                && (1..=steps).all(|i| self.may_stand(c, self.at + way * (i as f32 * 0.5), 0.0, false))
        };
        spots.into_iter().find(open).map(|(way, far)| self.at + way * far)
    }

    /// A crossing from `node` that leads away from all danger, when it can be crossed now.
    fn way_over(&self, c: &Ctx, node: u32, from: Vec2) -> Option<u32> {
        let (from, trouble) = self.danger(c, from);
        let gap = |l: &u32| trouble.gap(c.streets.link(*l).b, from);
        let here = trouble.gap(c.streets.nodes[node as usize], from);
        let ways = c.streets.out[node as usize].iter().copied().filter(|&l| c.streets.link(l).crossing.is_some());
        ways.filter(|l| gap(l) > here + 3.0 && self.may_go(c, *l, 0.0)).max_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    // ---- thinking -------------------------------------------------------------------------------------------------------------

    pub fn think(&mut self, c: &mut Ctx) {
        let now = c.scene.now;
        self.next = now + self.rest(c.scene.player.at);
        self.orders = Orders::default();
        if self.doing == Doing::Down {
            if now >= self.until {
                self.start(Doing::Walk, now, 0.0);
                self.hurry_until = now + 10.0;
            }
            return;
        }
        // The walk to the door is taken up only when calm; somebody frightened or held up keeps it for later.
        if matches!(self.doing, Doing::Walk | Doing::Idle)
            && let Some(e) = self.entry.take()
        {
            return self.through(c, e);
        }
        if let Doing::GetsIn(car) = self.doing {
            if now >= self.until {
                // Nothing came of it.
                let from = c.scene.cars.iter().find(|o| o.id == car).map_or(self.at + Vec2::X, |o| o.at);
                self.flee(from, c.streets, now);
            }
            return;
        }
        if !matches!(self.doing, Doing::Sit { .. })
            && let Some(leap) = self.dodge(c)
        {
            self.orders.velocity = leap;
            return;
        }
        self.phone_police(c);
        self.keep_clear(c);
        self.open_umbrella(c.scene.rain);
        let over = now >= self.until;
        match self.doing {
            Doing::Down => {}
            Doing::Walk => self.stroll(c, 1.0),
            Doing::Wait => self.wait(c),
            Doing::Idle | Doing::Phone => {
                if over {
                    self.start(Doing::Walk, now, 0.0);
                    return self.stroll(c, 1.0);
                }
                if self.go_to_spot(c, self.pace) {
                    self.orders.pose = if self.doing == Doing::Phone { Pose::Phone } else { Pose::Move };
                    self.make_way(c);
                }
            }
            Doing::Talk(with) => self.talk(c, with, over),
            Doing::Sit { bench, seat } => self.sit(c, bench, seat, over),
            Doing::Shelter { shelter, place } => self.shelter(c, shelter, place, over),
            Doing::Band { stage, place } => self.band(c, stage, place, over),
            Doing::Speak(to) => self.speak(c, to, over),
            Doing::Film(at) => self.onlook(c, at, over),
            Doing::Look(at) => {
                if over {
                    self.start(Doing::Walk, now, 0.0);
                    return;
                }
                self.orders.face = Some(yaw_of(at - self.at));
                self.make_way(c);
            }
            Doing::BackOff(from) => {
                if over {
                    return self.walk_away(from, c);
                }
                self.orders.velocity = self.steer(c, (self.at - from).normalize_or(Vec2::X) * 1.1);
                self.orders.face = Some(yaw_of(from - self.at));
            }
            Doing::Cower => {
                let heart = self.heart(c);
                // In the middle of it nobody lies still for long, however many shots there are.
                let frozen = |p: Vec2| if self.at.distance(p) < BESIDE { SHOCK } else { FROZEN };
                let up = over || heart.is_some_and(|p| now - self.since > frozen(p));
                if up && let Some(p) = heart.or(c.trouble.around(self.at, 0.0).map(|p| p.at)) {
                    // It goes on: up to run, or not at all.
                    if self.way_out(c, p) {
                        return self.flee(p, c.streets, now);
                    }
                    self.cornered = true;
                    self.since = now;
                    self.spot = self.spot.or_else(|| self.open_ground(c, p));
                    self.until = now + f64::from(self.luck.between(3.0, 6.0));
                } else if over {
                    let from = self.call.map_or(c.scene.player.at, |call| call.at);
                    return self.walk_away(from, c);
                }
                if self.go_to_spot(c, RUN) {
                    self.orders.pose = Pose::Cower;
                }
            }
            Doing::HandsUp(by) => {
                let Some(by) = c.near.find(by).filter(|b| !over && !b.down) else {
                    let from = c.near.find(by).map_or(self.at + Vec2::X, |b| b.at);
                    return self.flee(from, c.streets, now);
                };
                self.orders.pose = Pose::HandsUp;
                self.orders.face = Some(yaw_of(by.at - self.at));
            }
            Doing::Flee(from) => {
                let gone = self.at.distance(from);
                // Not before they are out of it, however long that takes.
                if over && gone > 18.0 && !self.on_crossing(c.streets) && c.trouble.around(self.at, 6.0).is_none() {
                    self.start(Doing::Walk, now, 0.0);
                    self.hurry_until = now + 10.0;
                    return self.stroll(c, 1.0);
                }
                if over && gone <= 18.0 && !self.on_crossing(c.streets) {
                    let seconds = self.luck.between(3.0, 6.0);
                    return self.start(Doing::Cower, now, seconds);
                }
                self.stroll(c, RUN / self.pace * (0.92 + 0.3 * self.nerve));
            }
            Doing::Fight(whom) => self.fight(c, whom, over),
            Doing::Call => {
                self.orders.pose = Pose::Phone;
                if let Some(call) = self.call {
                    self.orders.face = Some(yaw_of(call.at - self.at));
                }
                self.make_way(c);
                if over {
                    self.call = None;
                    let from = self.orders.face.map_or(Vec2::ZERO, |f| Vec2::new(f.sin(), f.cos())) + self.at;
                    self.walk_away(from, c);
                }
            }
            Doing::Stalk(whom) => self.stalk(c, whom, over),
            Doing::Rob(whom) => self.rob(c, whom),
            Doing::Breaks(car) => self.break_in(c, car, over),
            Doing::GetsIn(_) => {}
        }
        if self.criminal && matches!(self.doing, Doing::Walk | Doing::Idle | Doing::Wait) {
            self.prowl(c);
        }
        self.watch_progress(c);
    }

    /// Someone who wants to move but gets nowhere takes the other side, then another way.
    fn watch_progress(&mut self, c: &Ctx) {
        let now = c.scene.now;
        let to_car = matches!(self.doing, Doing::Breaks(_)) && !self.told;
        let moving = to_car || matches!(self.doing, Doing::Walk | Doing::Flee(_));
        if !moving || self.at.distance(self.anchor) > 1.0 {
            (self.anchor, self.anchor_at) = (self.at, now);
            if moving {
                self.stuck = 0;
            }
            return;
        }
        if now - self.anchor_at < 2.5 {
            return;
        }
        self.anchor_at = now;
        self.stuck = self.stuck.saturating_add(1);
        self.pass = -self.pass;
        self.pass_until = now + 2.0;
        self.side = -self.side;
        if to_car {
            // The other way round it, and then straight for the car.
            self.via = self.via.filter(|_| self.stuck < 2);
            return;
        }
        if self.stuck.is_multiple_of(2) {
            // Never back over a road whose light has changed: out there they just go on.
            if !c.streets.on_road(self.at, 0.0) {
                self.link ^= 1;
            }
            self.route.clear();
            self.spot = None;
        }
        // Lost behind something: the nearest line will do.
        if self.stuck.is_multiple_of(5)
            && let Some((link, ..)) = c.streets.nearest(self.at)
        {
            self.link = link;
        }
    }

    // ---- steps ----------------------------------------------------------------------------------------------------------------

    /// May a walker's middle be there? Not on the road unless on a crossing's strip, in nothing solid, in no car.
    fn may_stand(&self, c: &Ctx, p: Vec2, now_in: f32, near_road: bool) -> bool {
        let link = c.streets.link(self.link);
        if c.streets.on_road(p, if near_road { 0.0 } else { 0.15 }) {
            let (along, side) = link.place(p);
            if link.crossing.is_none() || side.abs() > 1.8 || along < -0.5 || along > link.length + 0.5 {
                return false;
            }
        }
        depth(c.scene.solids, p, self.y) <= now_in + 0.01
            && c.scene.cars.iter().all(|car| {
                car.at.distance_squared(p) > 36.0 || {
                    let gap = car.gap(p);
                    gap > RADIUS || gap > car.gap(self.at)
                }
            })
    }

    /// Turns a wished velocity into one that keeps clear of people, walls, cars and the road.
    fn steer(&mut self, c: &Ctx, wish: Vec2) -> Vec2 {
        let speed = wish.length();
        if speed < 0.02 {
            return Vec2::ZERO;
        }
        let (heading, now) = (wish / speed, c.scene.now);
        let mut push = Vec2::ZERO;
        for other in c.near.round(self.at).filter(|o| o.id != self.id && !o.down) {
            let to = other.at - self.at;
            let distance = to.length();
            if distance < 1e-3 {
                push += right(heading) * if c.near.before(self.id, other.id) { 0.5 } else { -0.5 };
                continue;
            }
            if distance < 0.9 {
                push -= to / distance * (0.9 - distance) / 0.9 * 1.6;
            }
            let (ahead, side) = (to.dot(heading), to.dot(right(heading)));
            let closing = speed - other.velocity.dot(heading);
            if ahead > 0.0 && ahead < 2.4 && side.abs() < 0.7 && closing > 0.15 && ahead / closing < 2.2 {
                if now > self.pass_until {
                    // Dead ahead: everybody passes on the right.
                    self.pass = if side.abs() < 0.12 { 1.0 } else { -side.signum() };
                    self.pass_until = now + 1.2;
                }
                push += right(heading) * self.pass * 0.9 * (1.0 - ahead / 2.6);
            }
        }
        let mut v = wish + push * speed.max(0.5);
        v = v.clamp_length_max(speed * 1.15);
        let Some(way) = v.try_normalize() else { return Vec2::ZERO };
        let look = (v.length() * (self.next - now) as f32 + 0.12).clamp(0.25, 1.1);
        let (sunk, near_road) = (depth(c.scene.solids, self.at, self.y), c.streets.on_road(self.at, 0.15));
        for turn in [0.0f32, 0.4, 0.85, 1.35, 1.9] {
            for sign in [self.pass, -self.pass] {
                let way = Vec2::from_angle(turn * sign).rotate(way);
                let open = |reach: f32| self.may_stand(c, self.at + way * reach, sunk, near_road);
                if open(look) && open(look * 0.5) {
                    return way * v.length() * (1.0 - 0.15 * turn);
                }
                if turn == 0.0 {
                    break;
                }
            }
        }
        Vec2::ZERO
    }

    /// Steps aside for someone who walks at them, above all the player.
    fn make_way(&mut self, c: &Ctx) {
        let mut aside = Vec2::ZERO;
        for other in c.near.round(self.at).filter(|o| o.id != self.id && !o.down) {
            let to = self.at - other.at;
            let distance = to.length().max(1e-3);
            if distance < 0.6 {
                aside += to / distance * 0.6;
            }
            let Some(heading) = other.velocity.try_normalize().filter(|_| other.velocity.length() > 0.4) else { continue };
            let (ahead, side) = (to.dot(heading), to.dot(right(heading)));
            if ahead > 0.0 && ahead < other.velocity.length() * 1.2 && side.abs() < 0.7 {
                let sign = if side.abs() < 0.05 { if self.seed.is_multiple_of(2) { 1.0 } else { -1.0 } } else { side.signum() };
                aside += right(heading) * sign * if other.kind == Kind::Player { 1.6 } else { 0.7 };
            }
        }
        if aside != Vec2::ZERO {
            let face = self.orders.face.or((self.at != self.anchor).then(|| yaw_of(self.at - self.anchor)));
            self.orders.velocity = self.steer(c, aside.clamp_length_max(1.6));
            self.orders.face = face;
        }
    }

    /// Jumps out of the way of a fast car.
    fn dodge(&mut self, c: &Ctx) -> Option<Vec2> {
        // On the pavement only at the last moment: cars that turn a corner point at people all the time.
        let notice = if c.streets.on_road(self.at, 0.0) { 1.3 } else { 0.45 };
        let threat = c.scene.cars.iter().find(|car| {
            let speed = car.velocity.dot(car.way);
            if speed.abs() < 3.0 || car.at.distance_squared(self.at) > 1600.0 {
                return false;
            }
            let l = car.local(self.at + self.velocity * 0.3);
            let ahead = l.y * speed.signum();
            ahead > 0.0 && ahead < speed.abs() * notice + car.half.y && l.x.abs() < car.half.x + 0.55
        })?;
        let side = threat.local(self.at).x;
        let sign = if side.abs() < 0.1 { self.pass } else { side.signum() };
        let out = right(threat.way);
        [out * sign, -out * sign].into_iter().find(|w| !in_solid(c.scene.solids, self.at + *w * 0.8, self.y)).map(|w| w * 3.6)
    }

    /// Off the pavement without a crossing (pushed, or after a jump): the way back.
    fn back_to_pavement(&self, c: &Ctx) -> Option<Vec2> {
        if !c.streets.on_road(self.at, 0.0) {
            return None;
        }
        let link = c.streets.link(self.link);
        let (along, side) = link.place(self.at);
        if link.crossing.is_some() {
            return (side.abs() > 1.8).then(|| (link.point(along.clamp(0.0, link.length), 0.0) - self.at).normalize_or_zero() * 2.0);
        }
        let (_, on, _) = c.streets.nearest(self.at)?;
        Some((on - self.at).normalize_or_zero() * 2.4)
    }

    /// The same walk, but along a car that stands in the way instead of against its side, to the nearer end.
    fn round_cars(&self, c: &Ctx, wish: Vec2) -> Vec2 {
        let ahead = self.at + wish.normalize_or_zero() * 0.5;
        let near = |car: &&Car| car.at.distance_squared(self.at) < 64.0 && car.gap(ahead) < (RADIUS + 0.06).min(car.gap(self.at));
        let Some(car) = c.scene.cars.iter().find(near) else { return wish };
        let (side, on) = (right(car.way), car.local(self.at));
        let along = if wish.dot(side).abs() > wish.dot(car.way).abs() {
            car.way * if on.y < 0.0 { -1.0 } else { 1.0 }
        } else {
            side * if on.x < 0.0 { -1.0 } else { 1.0 }
        };
        along * wish.length()
    }

    /// Walks the entry's points in turn, then stands at the last one for its hold. Gives up after a while, and then walks away.
    fn through(&mut self, c: &mut Ctx, mut e: Entry) {
        let now = c.scene.now;
        if e.done.is_some() {
            self.orders.pose = Pose::Move;
            self.entry = Some(e);
            return;
        }
        let to = e.points[e.at];
        let d = to - self.at;
        if d.length() < 0.3 {
            if e.at + 1 < e.points.len() {
                (e.at, e.since) = (e.at + 1, now);
            } else if now - e.since >= e.hold {
                e.done = Some(now);
            }
            self.entry = Some(e);
            return;
        }
        if now - e.since > ENTRY_GIVE_UP {
            // Nothing came of it: on along the pavement, out of the way.
            let start = c.streets.link(self.link).to;
            self.route = c.streets.escape(start, self.at, c.trouble).into();
            return self.start(Doing::Walk, now, 0.0);
        }
        self.orders.pose = Pose::Move;
        self.orders.velocity = self.steer(c, d.normalize_or_zero() * self.pace.min(d.length() * 3.0));
        self.entry = Some(e);
    }

    /// Walks along the route, `haste` times as fast as usual.
    fn stroll(&mut self, c: &mut Ctx, haste: f32) {
        let now = c.scene.now;
        if let Some(back) = self.back_to_pavement(c) {
            self.orders.velocity = self.round_cars(c, back);
            return;
        }
        let fleeing = matches!(self.doing, Doing::Flee(_));
        // A corner is made of short lines; several may be passed at once.
        for _ in 0..4 {
            let link = c.streets.link(self.link);
            let (along, side) = link.place(self.at);
            if along < link.length - 0.55 || side.abs() > 2.0 && self.at.distance(link.b) > 1.2 {
                break;
            }
            let next = match self.route.front() {
                Some(&l) if c.streets.link(l).from == link.to && (fleeing || !barred(c, l)) => l,
                _ => match self.plan(c, fleeing) {
                    Some(l) => l,
                    None => return,
                },
            };
            if c.streets.link(next).crossing.is_some() && !self.may_go(c, next, 0.0) {
                if fleeing {
                    // No way on but the road: stay low.
                    let seconds = self.luck.between(3.0, 6.0);
                    return self.start(Doing::Cower, now, seconds);
                }
                self.start(Doing::Wait, now, 0.0);
                return self.wait(c);
            }
            self.step_onto(next);
        }
        let link = *c.streets.link(self.link);
        let (along, _) = link.place(self.at);
        let mut speed = self.pace * haste * if fleeing { 1.0 } else { self.haste(c.scene.rain) };
        if now < self.hurry_until && !fleeing && !self.jogs {
            speed *= 1.35;
        }
        let ahead = (along + 1.6).clamp(0.3f32.min(link.length), link.length);
        let side = if let Some(id) = link.crossing {
            let lamp = c.scene.lamps.get(id as usize).copied().flatten().map(|l| l[link.axis()]);
            let out = c.streets.on_road(self.at, 0.0);
            if !fleeing {
                speed *= if out && lamp.is_some_and(|l| l != Lamp::Walk) { 1.6 } else { 1.25 };
                // The light changed before they reached the road: back, but not twice in a row.
                if !out && !self.late && along < link.length * 0.5 && lamp.is_some_and(|l| l != Lamp::Walk) {
                    self.late = true;
                    self.route.push_front(self.link);
                    self.link ^= 1;
                    return self.stroll_back(c);
                }
                if out && self.car_cuts_in(c, along) {
                    self.orders.face = Some(yaw_of(link.way));
                    return;
                }
            }
            0.45
        } else {
            self.late = false;
            c.streets.clear_side(c.scene.solids, self.link, along.max(0.0), self.side * link.half_at(ahead))
        };
        let wish = (link.point(ahead, side) - self.at).normalize_or(link.way) * speed;
        self.orders.velocity = self.steer(c, wish);
        if !fleeing {
            self.maybe_rest(c);
        }
    }

    fn stroll_back(&mut self, c: &Ctx) {
        let link = c.streets.link(self.link);
        self.orders.velocity = self.steer(c, (link.b - self.at).normalize_or(link.way) * self.pace);
    }

    fn step_onto(&mut self, link: u32) {
        if self.route.front() == Some(&link) {
            self.route.pop_front();
        }
        self.link = link;
        self.spot = None;
    }

    fn may_go(&self, c: &Ctx, link: u32, waited: f32) -> bool {
        let link = c.streets.link(link);
        let lamp = link.crossing.and_then(|id| c.scene.lamps.get(id as usize).copied().flatten()).map(|l| l[link.axis()]);
        may_cross(c.streets, link, lamp, c.scene.cars, self.pace * 1.25, waited)
    }

    /// A moving car is about to pass just ahead on the crossing.
    fn car_cuts_in(&self, c: &Ctx, along: f32) -> bool {
        let link = c.streets.link(self.link);
        c.scene.cars.iter().any(|car| {
            let across = car.velocity.dot(right(link.way));
            if across.abs() < 2.0 || car.at.distance_squared(self.at) > 900.0 {
                return false;
            }
            let (s, side) = link.place(car.at);
            let t = -side / across;
            let meets = s + car.velocity.dot(link.way) * t - along;
            t > -car.half.y / across.abs() && t < 1.6 && meets > 0.9 && meets < 3.8
        })
    }

    /// The next way once a route is walked. Now and then they stop first: none, and `doing` has changed.
    fn plan(&mut self, c: &Ctx, fleeing: bool) -> Option<u32> {
        let now = c.scene.now;
        let link = *c.streets.link(self.link);
        if let Doing::Flee(from) = self.doing
            && fleeing
        {
            let (away, trouble) = self.danger(c, from);
            self.route = c.streets.escape(link.to, away, trouble).into();
            if self.route.is_empty() {
                self.route.extend(self.way_over(c, link.to, from));
            }
            if self.route.is_empty() {
                // As far as the pavements go: out of sight or on the ground.
                let seconds = self.luck.between(4.0, 7.0);
                if self.at.distance(from) > 35.0 && c.trouble.around(self.at, 0.0).is_none() {
                    self.start(Doing::Look(from), now, seconds)
                } else {
                    self.start(Doing::Cower, now, seconds);
                    self.cornered = true;
                }
            }
            return self.route.front().copied();
        }
        let roll = self.luck.unit();
        let calm = now > self.hurry_until && !self.jogs && c.scene.rain < 0.4 && c.trouble.around(self.at, 20.0).is_none();
        if link.crossing.is_none() && self.stuck == 0 && calm && roll < 0.4 {
            let (doing, seconds) = if roll < 0.18 { (Doing::Phone, (5.0, 14.0)) } else { (Doing::Idle, (2.0, 7.0)) };
            let seconds = self.luck.between(seconds.0, seconds.1);
            self.start(doing, now, seconds);
            self.spot = self.aside(c, link.way);
            // The stop is over the trip's end; the next one begins from here.
            self.hurry_until = self.until + 6.0;
            return None;
        }
        self.route = c.streets.trip(link.to, link.from, c.scene.player.at, 95.0, self.luck.unit(), c.trouble).into();
        if self.route.is_empty() {
            if let Some(p) = c.trouble.bars(link.b, link.a) {
                self.look_on(p.at, now);
                return None;
            }
            // A dead end: back the same way.
            self.route.push_back(self.link ^ 1);
        }
        self.route.front().copied()
    }

    /// A free place to stand beside the line, away from the road if there is one.
    fn aside(&self, c: &Ctx, way: Vec2) -> Option<Vec2> {
        let free = |p: &Vec2| {
            !c.streets.on_road(*p, 0.5)
                && !in_solid(c.scene.solids, *p, self.y)
                && c.near.round(*p).all(|o| o.id == self.id || o.at.distance(*p) > 0.7)
        };
        let out = right(way);
        let mut spots = [out * 1.3, -out * 1.3, out * 0.9, -out * 0.9].map(|d| self.at + d);
        if c.streets.on_road(self.at + out * 4.0, 0.0) {
            spots.swap(0, 1);
            spots.swap(2, 3);
        }
        spots.into_iter().find(free)
    }

    /// Whether they stand in their spot; else they walk there.
    fn go_to_spot(&mut self, c: &Ctx, speed: f32) -> bool {
        let Some(spot) = self.spot else { return true };
        let to = spot - self.at;
        if to.length() < 0.25 || c.scene.now - self.since > 6.0 {
            self.spot = None;
            return true;
        }
        self.orders.velocity = self.steer(c, to.normalize_or_zero() * speed.min(to.length() * 3.0));
        false
    }

    fn wait(&mut self, c: &mut Ctx) {
        let now = c.scene.now;
        let Some(&next) = self.route.front().filter(|&&l| c.streets.link(l).crossing.is_some()) else {
            return self.start(Doing::Walk, now, 0.0);
        };
        if barred(c, next) {
            self.route.clear();
            return self.start(Doing::Walk, now, 0.0);
        }
        let waited = (now - self.since) as f32;
        if self.may_go(c, next, waited) {
            self.step_onto(next);
            self.start(Doing::Walk, now, 0.0);
            return self.stroll(c, 1.0);
        }
        let link = *c.streets.link(next);
        if waited > 75.0 {
            // Fed up: some other way.
            self.route = c.streets.escape(link.from, link.b, c.trouble).into();
            self.start(Doing::Walk, now, 0.0);
            return;
        }
        if !self.told {
            self.told = true;
            if let Some(crossing) = link.crossing.filter(|&id| c.streets.crossings[id as usize].signalled) {
                c.deeds.push(Deed::Presses { crossing, axis: link.axis() });
            }
            // A spot beside the crossing's mouth, so that those who come over can pass.
            let spots = [(0.4, 0.7), (0.9, 1.3), (1.0, 0.6), (0.4, -0.8), (1.6, 0.9), (1.0, -1.3), (1.7, -0.6), (2.3, 0.6)];
            self.spot = spots.into_iter().map(|(back, side)| link.point(-back, side)).find(|p| {
                !c.streets.on_road(*p, 0.4)
                    && !in_solid(c.scene.solids, *p, self.y)
                    && c.near.round(*p).all(|o| o.id == self.id || o.at.distance(*p) > 0.6)
            });
        }
        if self.go_to_spot(c, self.pace) {
            self.orders.face = Some(yaw_of(link.way));
            self.make_way(c);
        }
    }

    // ---- fists ----------------------------------------------------------------------------------------------------------------

    fn fight(&mut self, c: &mut Ctx, whom: Id, over: bool) {
        let now = c.scene.now;
        let Some(foe) = c.near.find(whom).copied() else { return self.start(Doing::Walk, now, 0.0) };
        let to = foe.at - self.at;
        let distance = to.length();
        if foe.down || over || distance > 11.0 {
            if !foe.down && !over {
                self.shout_after(c, whom);
            }
            // Won, or enough of it. A criminal gets away either way.
            return if over || self.criminal { self.flee(foe.at, c.streets, now) } else { self.walk_away(foe.at, c) };
        }
        self.orders.face = Some(yaw_of(to));
        if distance > 1.25 {
            self.orders.velocity = self.steer(c, to / distance * RUN);
        }
        if distance < 1.7 && now >= self.strike_at {
            self.strike_at = now + f64::from(self.luck.between(0.8, 1.4));
            c.deeds.push(Deed::Attack { who: self.id, whom, skill: 0.2 + 0.5 * self.nerve });
        }
    }

    // ---- calling the police ---------------------------------------------------------------------------------------------------

    fn phone_police(&mut self, c: &mut Ctx) {
        let now = c.scene.now;
        let Some(call) = &mut self.call else { return };
        if call.begun {
            if self.doing != Doing::Call {
                c.deeds.push(Deed::HangsUp { who: self.id });
                self.call = None;
            }
            return;
        }
        if now < call.ready {
            return;
        }
        if now > call.ready + 14.0 {
            // Never safe enough: no call.
            self.call = None;
            return;
        }
        let culprit = c.near.find(call.by).map_or(call.at, |s| s.at);
        let safe = match self.doing {
            Doing::HandsUp(_) | Doing::Fight(_) | Doing::Cower => false,
            // Run far, or get out of the culprit's sight at a real distance, behind cover; then phone.
            Doing::Flee(_) => {
                let away = self.at.distance(culprit);
                away > 30.0 || away >= 15.0 && !sees(c.scene.solids, self.at, self.y, culprit, 0.0)
            }
            _ => self.at.distance(culprit) > 5.0,
        };
        if safe && !c.streets.on_road(self.at, 0.1) {
            call.begun = true;
            let call = *call;
            self.start(Doing::Call, now, call.seconds);
            self.next = now + self.rest(c.scene.player.at);
            c.deeds.push(Deed::Phones { who: self.id, crime: call.crime, seconds: call.seconds });
        }
    }

    // ---- criminals ------------------------------------------------------------------------------------------------------------

    /// Looks for somebody to hold up: alone, near, with no police about.
    fn prowl(&mut self, c: &mut Ctx) {
        let now = c.scene.now;
        let police = |reach: f32| c.near.all.iter().any(|s| s.kind == Kind::Officer && s.at.distance(self.at) < reach);
        if now < self.hot_until && police(25.0) {
            let from = c.near.all.iter().find(|s| s.kind == Kind::Officer).map_or(self.at, |s| s.at);
            return self.flee(from, c.streets, now);
        }
        if now < self.ready_at || self.doing == Doing::Wait || self.on_crossing(c.streets) {
            return;
        }
        self.ready_at = now + f64::from(self.luck.between(4.0, 9.0));
        if police(45.0) || c.trouble.around(self.at, 30.0).is_some() {
            return;
        }
        let player = &c.scene.player;
        let game = player.on_foot && !player.armed && player.stars == 0 && player.cash >= 20 && self.luck.unit() < 0.35;
        let quiet = |s: &Someone| c.near.within(s.at, 9.0) <= 4;
        let fits = |s: &&Someone| {
            let kind = match s.kind {
                Kind::Player => game,
                Kind::Walker => !s.busy && !s.down && s.id != self.id,
                _ => false,
            };
            kind && s.at.distance_squared(self.at) < 24.0 * 24.0 && quiet(s) && self.open_way(c, s.at)
        };
        let nearest = |a: &&Someone, b: &&Someone| a.at.distance_squared(self.at).total_cmp(&b.at.distance_squared(self.at));
        if let Some(victim) = c.near.all.iter().filter(fits).min_by(nearest) {
            let id = victim.id;
            self.start(Doing::Stalk(id), now, 18.0);
        }
    }

    /// Clear sight and no road between here and `p`.
    fn open_way(&self, c: &Ctx, p: Vec2) -> bool {
        way_open(c.streets, c.scene.solids, self.at, self.y, p)
    }

    /// Off to a parked car: to the spot beside it, by way of the other one if there is something between.
    pub(crate) fn go_for(&mut self, car: Id, (spot, via): (Vec2, Option<Vec2>), now: f64) {
        self.start(Doing::Breaks(car), now, 24.0);
        (self.spot, self.via, self.stuck) = (Some(spot), via, 0);
        self.gave_up = "was disturbed";
    }

    /// Core has a few seconds to put them into it.
    pub(crate) fn get_in(&mut self, car: Id, now: f64) {
        self.start(Doing::GetsIn(car), now, 9.0);
        self.gave_up = "did not get into the car";
    }

    /// Stands at the car already.
    pub(crate) fn at_lock(&self) -> bool {
        matches!(self.doing, Doing::Breaks(_)) && self.told
    }

    /// To the car, a look up and down the street, and then in.
    fn break_in(&mut self, c: &mut Ctx, car: Id, over: bool) {
        let now = c.scene.now;
        let there = c.scene.cars.iter().find(|o| o.id == car && o.velocity.length() < 0.5);
        let police = c.near.all.iter().find(|s| s.kind == Kind::Officer && s.at.distance(self.at) < 30.0);
        let (Some(it), None, false) = (there, police, over) else {
            // Gone, or not now.
            self.ready_at = now + 20.0;
            self.gave_up = match (there, police) {
                (None, _) => "the car was gone",
                (_, Some(_)) => "an officer was near",
                _ => "did not get to the car in time",
            };
            let from = police.map_or(self.at, |p| p.at);
            return if police.is_some() { self.walk_away(from, c) } else { self.start(Doing::Walk, now, 0.0) };
        };
        if !self.told {
            if self.via.is_some_and(|p| p.distance(self.at) < 0.6) {
                self.via = None;
            }
            let to = self.via.or(self.spot).unwrap_or(self.at) - self.at;
            // Who gets no nearer to the door than this breaks in from there.
            let will_do = self.stuck > 1 && it.gap(self.at) < 1.3;
            if to.length() > 0.45 && !will_do {
                self.orders.velocity = self.steer(c, to.normalize_or_zero() * self.pace.max(1.4).min(to.length() * 3.0));
                return;
            }
            (self.told, self.since, self.until) = (true, now, now + 20.0);
            self.hot_until = now + 90.0;
        }
        let held = (now - self.since) as f32;
        // With the player near it takes a little longer: time to step in.
        let p = &c.scene.player;
        let enough = if p.on_foot && p.at.distance(self.at) < 40.0 { 6.0 } else { 3.5 };
        let to_car = yaw_of(it.at - self.at);
        // Left, right, left, and then the lock.
        let glance = if held < enough - 1.8 { [1.3, -1.3][(held / 0.9) as usize % 2] } else { 0.0 };
        self.orders.face = Some(to_car + glance);
        if held > enough {
            self.get_in(car, now);
            c.deeds.push(Deed::TakesCar { who: self.id, car });
        }
    }

    fn stalk(&mut self, c: &mut Ctx, whom: Id, over: bool) {
        let now = c.scene.now;
        let victim = c.near.find(whom).copied().filter(|v| !v.down && !v.busy && !over);
        let Some(victim) = victim.filter(|v| self.open_way(c, v.at)) else {
            self.ready_at = now + 12.0;
            return self.start(Doing::Walk, now, 0.0);
        };
        let to = victim.at - self.at;
        if to.length() < 1.9 {
            self.start(Doing::Rob(whom), now, 0.0);
            self.orders.pose = Pose::Threaten;
            c.deeds.push(Deed::Arms { who: self.id });
            c.deeds.push(Deed::Robbed { by: self.id, victim: whom, at: self.at });
            if victim.kind == Kind::Player {
                c.deeds.push(Deed::Says { who: self.id, line: Speech::Demand });
            } else {
                c.nudges.push(Nudge::HandsUp { who: whom, by: self.id });
                c.deeds.push(Deed::Says { who: whom, line: Speech::Help });
            }
            self.hot_until = now + 90.0;
            return;
        }
        self.orders.velocity = self.steer(c, to.normalize_or_zero() * self.pace.max(1.5) * 1.35);
    }

    fn rob(&mut self, c: &mut Ctx, whom: Id) {
        let now = c.scene.now;
        let held = now - self.since;
        self.ready_at = now + f64::from(self.luck.between(70.0, 130.0));
        let Some(victim) = c.near.find(whom).copied().filter(|v| !v.down) else {
            return self.flee(self.at + Vec2::X, c.streets, now);
        };
        let to = victim.at - self.at;
        self.orders.face = Some(yaw_of(to));
        self.orders.pose = Pose::Threaten;
        if victim.kind != Kind::Player {
            // The victim's own temper decides after a moment (see `Crowd::step`).
            // With the player near it takes a little longer: time to step in.
            let p = &c.scene.player;
            let enough = if p.on_foot && p.at.distance(self.at) < 40.0 { 7.0 } else { 2.4 };
            if held > enough {
                c.nudges.push(Nudge::LetGo { who: whom, by: self.id });
                self.flee(victim.at, c.streets, now);
            }
            return;
        }
        let player = &c.scene.player;
        if player.armed && held > 0.4 {
            // The player drew: it takes nerve to go on.
            return if self.nerve > 0.6 { self.start(Doing::Fight(whom), now, 12.0) } else { self.flee(player.at, c.streets, now) };
        }
        if to.length() > 13.0 || held > 12.0 {
            c.deeds.push(Deed::Says { who: self.id, line: Speech::Refused });
            return self.flee(player.at, c.streets, now);
        }
        if to.length() > 2.6 {
            // The player walks off: after them, and hit out.
            self.orders.pose = Pose::Move;
            self.orders.velocity = self.steer(c, to.normalize_or_zero() * 3.1);
            return;
        }
        if held > 4.0 && player.cash > 0 {
            let amount = (self.luck.between(30.0, 120.0) as i64).min(player.cash);
            self.loot += amount;
            self.from_player += amount;
            c.deeds.push(Deed::Takes { from: whom, amount });
            c.deeds.push(Deed::Says { who: self.id, line: Speech::Thanks });
            self.flee(player.at, c.streets, now);
        }
    }
}

/// Whether somebody can walk straight from `a` to `b`: past everything low as well, and past the cars.
pub(crate) fn walkable(streets: &Streets, s: &Scene, a: Vec2, y: f32, b: Vec2) -> bool {
    let steps = (b.distance(a) / 0.4).ceil().max(1.0) as i32;
    way_open(streets, s.solids, a, y, b)
        && (1..=steps).all(|i| {
            let p = a.lerp(b, i as f32 / steps as f32);
            depth(s.solids, p, y) <= 0.01 && s.cars.iter().all(|c| c.at.distance_squared(p) > 36.0 || c.gap(p) > RADIUS)
        })
}

/// Clear sight and no road between two places on foot.
pub(crate) fn way_open(streets: &Streets, solids: &World, a: Vec2, y: f32, b: Vec2) -> bool {
    let steps = (b.distance(a) / 1.5).ceil().max(1.0) as i32;
    (0..=steps).all(|i| !streets.on_road(a.lerp(b, i as f32 / steps as f32), 0.1)) && sees(solids, a, y, b, y)
}

fn barred(c: &Ctx, link: u32) -> bool {
    let link = c.streets.link(link);
    c.trouble.bars(link.a, link.b).is_some()
}

/// Whether somebody standing at `a` sees somebody at `b`: from eye height to the chest, past everything solid.
pub fn sees(solids: &World, a: Vec2, a_y: f32, b: Vec2, b_y: f32) -> bool {
    let (from, to) = (Vec3::new(a.x, a_y + 1.55, a.y), Vec3::new(b.x, b_y + 1.15, b.y));
    let d = to - from;
    let length = d.length();
    length < 0.3 || solids.sweep(from, d / length, length, 0.02) >= length - 0.35
}
