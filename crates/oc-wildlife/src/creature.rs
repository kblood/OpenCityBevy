//! What every animal has: a place, a way it faces and something it does; and how one gets about on the ground.

use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Squirrel,
    Raccoon,
    Rat,
    Opossum,
    Iguana,
    Gecko,
    Frog,
    Deer,
    Boar,
    /// A boar's young, with stripes.
    Piglet,
    Fox,
    Rabbit,
    Armadillo,
    Otter,
    Bear,
    Panther,
    Pony,
    Snake,
    Butterfly,
    Dragonfly,
    Firefly,
    Bee,
}

/// How a body is built, and so how it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rig {
    Four,
    /// Legs at the sides, a long tail.
    Lizard,
    Frog,
    Snake,
    Insect,
}

impl Kind {
    pub const ALL: [Kind; 22] = [
        Kind::Squirrel,
        Kind::Raccoon,
        Kind::Rat,
        Kind::Opossum,
        Kind::Iguana,
        Kind::Gecko,
        Kind::Frog,
        Kind::Deer,
        Kind::Boar,
        Kind::Piglet,
        Kind::Fox,
        Kind::Rabbit,
        Kind::Armadillo,
        Kind::Otter,
        Kind::Bear,
        Kind::Panther,
        Kind::Pony,
        Kind::Snake,
        Kind::Butterfly,
        Kind::Dragonfly,
        Kind::Firefly,
        Kind::Bee,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Kind::Squirrel => "squirrel",
            Kind::Raccoon => "raccoon",
            Kind::Rat => "rat",
            Kind::Opossum => "opossum",
            Kind::Iguana => "iguana",
            Kind::Gecko => "gecko",
            Kind::Frog => "frog",
            Kind::Deer => "deer",
            Kind::Boar => "boar",
            Kind::Piglet => "piglet",
            Kind::Fox => "fox",
            Kind::Rabbit => "rabbit",
            Kind::Armadillo => "armadillo",
            Kind::Otter => "otter",
            Kind::Bear => "bear",
            Kind::Panther => "panther",
            Kind::Pony => "pony",
            Kind::Snake => "snake",
            Kind::Butterfly => "butterfly",
            Kind::Dragonfly => "dragonfly",
            Kind::Firefly => "firefly",
            Kind::Bee => "bee",
        }
    }
    pub fn of(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }
    pub fn rig(self) -> Rig {
        match self {
            Kind::Iguana | Kind::Gecko => Rig::Lizard,
            Kind::Frog => Rig::Frog,
            Kind::Snake => Rig::Snake,
            Kind::Butterfly | Kind::Dragonfly | Kind::Firefly | Kind::Bee => Rig::Insect,
            _ => Rig::Four,
        }
    }
    /// How far from its middle a shot still hits, and how high over its feet the middle is.
    pub fn girth(self) -> (f32, f32) {
        match self {
            Kind::Squirrel | Kind::Rat => (0.17, 0.08),
            Kind::Raccoon | Kind::Opossum => (0.28, 0.2),
            Kind::Iguana => (0.25, 0.08),
            Kind::Gecko | Kind::Frog => (0.09, 0.03),
            Kind::Deer => (0.6, 0.8),
            Kind::Boar => (0.55, 0.5),
            Kind::Piglet => (0.24, 0.2),
            Kind::Fox => (0.36, 0.32),
            Kind::Rabbit => (0.2, 0.13),
            Kind::Armadillo => (0.26, 0.14),
            Kind::Otter => (0.32, 0.12),
            Kind::Bear => (0.8, 0.65),
            Kind::Panther => (0.6, 0.5),
            Kind::Pony => (0.8, 0.95),
            Kind::Snake => (0.3, 0.04),
            Kind::Butterfly | Kind::Dragonfly | Kind::Firefly | Kind::Bee => (0.0, 0.0),
        }
    }
    /// Half width, half height and half length of what is solid; nothing small is.
    pub fn bulk(self) -> Option<Vec3> {
        match self {
            Kind::Deer => Some(Vec3::new(0.2, 0.55, 0.55)),
            Kind::Boar => Some(Vec3::new(0.24, 0.42, 0.55)),
            Kind::Bear => Some(Vec3::new(0.4, 0.55, 0.8)),
            Kind::Pony => Some(Vec3::new(0.27, 0.68, 0.8)),
            _ => None,
        }
    }
    /// Its width on the ground, how fast it turns, and how far one round of its legs takes it at a walk.
    fn feet(self) -> (f32, f32, f32) {
        match self {
            Kind::Squirrel | Kind::Rat => (0.08, 14.0, 0.2),
            Kind::Raccoon | Kind::Opossum => (0.16, 8.0, 0.34),
            Kind::Iguana => (0.12, 9.0, 0.3),
            Kind::Gecko | Kind::Frog => (0.05, 14.0, 0.12),
            Kind::Deer => (0.3, 5.5, 1.1),
            Kind::Boar => (0.32, 5.5, 0.7),
            Kind::Piglet => (0.14, 9.0, 0.32),
            Kind::Fox => (0.18, 8.0, 0.6),
            Kind::Rabbit => (0.12, 12.0, 0.4),
            Kind::Armadillo => (0.16, 5.0, 0.26),
            Kind::Otter => (0.18, 7.0, 0.4),
            Kind::Bear => (0.5, 3.4, 1.0),
            Kind::Panther => (0.3, 6.0, 1.0),
            Kind::Pony => (0.42, 4.2, 1.3),
            Kind::Snake => (0.1, 3.2, 0.5),
            _ => (0.05, 9.0, 0.2),
        }
    }
}

/// What it does, for the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    /// On its feet, still or going: the legs follow the phase and the speed.
    #[default]
    Stand,
    /// Head to the ground: grazes, sniffs, digs in a bin.
    Low,
    /// Upright on its haunches, something between the paws.
    Sit,
    Lie,
    /// Head up, ears up, quite still.
    Alert,
    /// Head down, about to run at somebody.
    Threat,
    /// On the hind legs.
    Rear,
    /// A closed ball.
    Curl,
    /// On its back or side, stiff or stunned.
    Limp,
    /// In the water, belly down or on the back.
    Swim,
    Float,
    /// Belly near the ground, slow.
    Creep,
}

/// Small seeded chance (SplitMix64, the numbers of `oc_contract::Dice`, which the plain rules do not see).
#[derive(Clone, Copy, Debug)]
pub struct Luck(pub u64);
impl Luck {
    pub fn roll(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }
    /// From 0 up to, but not including, 1.
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
    /// From 0 up to, but not including, `n`; 0 when there is nothing to choose from.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }
    /// True this often a second, asked every `dt`.
    pub fn often(&mut self, a_second: f32, dt: f32) -> bool {
        self.unit() < a_second * dt
    }
    /// Somewhere round a place, at least and at most so far.
    pub fn round(&mut self, at: Vec2, least: f32, most: f32) -> Vec2 {
        at + ahead(self.between(-PI, PI)) * self.between(least, most)
    }
}
/// Chance from a place: it does not depend on the order in which places are looked at.
pub fn luck_of(at: Vec2, salt: u64) -> Luck {
    let q = (at * 10.0).round().as_ivec2();
    Luck((u64::from(q.x as u32) << 32) ^ u64::from(q.y as u32) ^ (salt << 17))
}

pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
pub fn lift(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
/// The way a yaw looks.
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// To the left of a way.
pub fn left(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
/// The shorter turn from one yaw to another.
pub fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}
/// Nearer by at most `most`.
pub fn toward(from: f32, to: f32, most: f32) -> f32 {
    from + (to - from).clamp(-most, most)
}
/// How near a point comes to the line between two others.
pub fn off_line(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let way = b - a;
    let t = ((p - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + way * t).distance(p)
}

/// For so many steps whoever stands quite still trusts that the ground under it stays and nothing solid is put into it.
const TRUSTS: u8 = 8;

/// What was, so that the picture runs smoothly between two steps.
#[derive(Clone, Copy, Debug, Default)]
struct Was {
    at: Vec3,
    yaw: f32,
    pitch: f32,
    phase: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Creature {
    pub kind: Kind,
    /// Which of the four coats it wears.
    pub coat: u8,
    pub size: f32,
    /// The feet; on a trunk or a wall where they hold on.
    pub at: Vec3,
    pub yaw: f32,
    /// Nose up, in radians. A quarter turn is up a trunk, with the yaw towards it.
    pub pitch: f32,
    /// Turned about the axis that stands on the ground, the trunk or the wall: half a turn on a trunk is head down.
    pub spin: f32,
    pub velocity: Vec3,
    pub pose: Pose,
    /// Runs on with the steps, in radians.
    pub phase: f32,
    /// The head turned to the left, in radians.
    pub look: f32,
    /// The ground under it, where its shadow falls.
    pub ground: Option<f32>,
    /// Carries something shiny in its mouth.
    pub loot: bool,
    was: Was,
    /// Where it stands quite still, and the steps until it looks at the ground again.
    rest: Option<(Vec3, u8)>,
}

impl Creature {
    pub fn new(kind: Kind, at: Vec3, yaw: f32, luck: &mut Luck) -> Creature {
        let size = luck.between(0.92, 1.08);
        let phase = luck.between(0.0, TAU);
        Creature {
            kind,
            coat: (luck.roll() % 4) as u8,
            size,
            at,
            yaw,
            pitch: 0.0,
            spin: 0.0,
            velocity: Vec3::ZERO,
            pose: Pose::Stand,
            phase,
            look: 0.0,
            ground: Some(at.y),
            loot: false,
            was: Was { at, yaw, pitch: 0.0, phase },
            rest: None,
        }
    }

    /// Before each step.
    pub fn keep(&mut self) {
        self.was = Was { at: self.at, yaw: self.yaw, pitch: self.pitch, phase: self.phase };
    }

    /// As it is seen a share of a step after the last but one.
    pub fn between(&self, t: f32) -> Creature {
        let w = &self.was;
        Creature {
            at: w.at.lerp(self.at, t),
            yaw: w.yaw + turn(w.yaw, self.yaw) * t,
            pitch: w.pitch + (self.pitch - w.pitch) * t,
            phase: w.phase + (self.phase - w.phase) * t,
            ..*self
        }
    }

    pub fn here(&self) -> Vec2 {
        flat(self.at)
    }
    pub fn middle(&self) -> Vec3 {
        // On a trunk or a wall the back looks away from it.
        let out = if self.pitch.abs() > 1.0 { -lift(ahead(self.yaw), 0.0) } else { Vec3::Y };
        self.at + out * self.kind.girth().1 * self.size
    }
    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }

    /// Turns to a yaw, at most so many radians.
    pub fn face(&mut self, yaw: f32, most: f32) {
        self.yaw += turn(self.yaw, yaw).clamp(-most, most);
        self.yaw = turn(0.0, self.yaw);
    }

    /// Looks at a place with the head alone.
    pub fn watch(&mut self, at: Vec2) {
        let to = turn(self.yaw, yaw_of(at - self.here()));
        self.look = toward(self.look, to.clamp(-1.1, 1.1), 0.12);
    }
    pub fn look_ahead(&mut self, dt: f32) {
        self.look *= 1.0 - (3.0 * dt).min(1.0);
    }

    /// Goes that way on foot, round what is solid, and stays out of the water. Returns whether something is in the way.
    pub fn tread(&mut self, solids: &World, way: Vec2, speed: f32, dt: f32) -> bool {
        let (radius, quick, stride) = self.kind.feet();
        // Who runs takes longer steps.
        let stride = stride * (1.0 + 0.22 * speed / stride.max(0.3));
        let mut goes = 0.0;
        if way != Vec2::ZERO && speed > 0.0 {
            let yaw = yaw_of(way);
            self.face(yaw, quick * dt);
            // Tight turns are slow.
            goes = speed * turn(self.yaw, yaw).cos().max(0.0);
        }
        let (from, own) = (self.here(), ahead(self.yaw) * goes * dt);
        let step = 0.32;
        let mut to = solids.slide(from + own, radius, self.at.y + step, self.at.y + step + 0.3).0;
        if !solids.walks(to, radius) && solids.walks(from, radius) {
            to = from;
        }
        let gone = to - from;
        let ground = solids.ground(to, self.at.y + step + 0.1, 0.0);
        self.ground = Some(ground);
        let y = if ground >= self.at.y - 0.12 {
            self.at.y + (ground - self.at.y) * (14.0 * dt).min(1.0)
        } else {
            (self.at.y + (self.velocity.y - 12.0 * dt) * dt).max(ground)
        };
        let falls = (y - self.at.y) / dt;
        self.at = lift(to, y);
        self.velocity = lift(gone / dt, if ground < y - 0.05 { falls } else { 0.0 });
        self.phase += gone.length() / stride * TAU / self.size;
        if goes == 0.0 {
            // The legs come back under the body.
            self.phase += turn(self.phase, 0.0) * (6.0 * dt).min(1.0);
        }
        self.pitch = toward(self.pitch, 0.0, 6.0 * dt);
        self.spin = 0.0;
        goes > 0.3 && gone.length() < 0.3 * goes * dt
    }

    /// Stands where it is.
    pub fn stay(&mut self, solids: &World, dt: f32) {
        // Half a degree of a leg is nothing.
        let stands = |c: &Creature| turn(c.phase, 0.0).abs() < 0.01 && c.pitch == 0.0;
        let from = self.at;
        if let Some((at, steps)) = self.rest
            && steps > 0
            && (at, self.velocity, self.spin) == (from, Vec3::ZERO, 0.0)
            && stands(self)
        {
            self.rest = Some((at, steps - 1));
            return;
        }
        self.tread(solids, Vec2::ZERO, 0.0, dt);
        // Neither is a tenth of a millimetre.
        self.rest = None;
        if self.at.distance_squared(from) < 1e-8 && stands(self) {
            (self.velocity, self.rest) = (Vec3::ZERO, Some((self.at, TRUSTS)));
        }
    }

    /// Slides on after a blow, or falls from a tree, and lies.
    pub fn slump(&mut self, solids: &World, dt: f32) {
        self.pose = Pose::Limp;
        (self.pitch, self.spin) = (toward(self.pitch, 0.0, 7.0 * dt), 0.0);
        let (from, slow) = (self.here(), (1.0 - 3.0 * dt).max(0.0));
        let to = solids.slide(from + flat(self.velocity) * dt, 0.2, self.at.y + 0.2, self.at.y + 0.6).0;
        let to = if solids.walks(to, 0.2) || !solids.walks(from, 0.2) { to } else { from };
        let ground = solids.ground(to, self.at.y + 0.3, 0.0);
        let y = (self.at.y + (self.velocity.y - 12.0 * dt) * dt).max(ground);
        let on = y <= ground + 1e-3;
        self.ground = Some(ground);
        self.velocity = lift(flat(self.velocity) * if on { slow } else { 1.0 }, if on { 0.0 } else { self.velocity.y - 12.0 * dt });
        self.at = lift(to, y);
    }
}

/// Room for something this wide that stands at this height.
pub fn free(solids: &World, p: Vec2, y: f32, radius: f32) -> bool {
    solids.slide(p, radius, y + 0.25, y + 1.6).0.distance_squared(p) < 1e-6
}

/// The way out of a danger that has the most room, not across a wall and not into the water.
pub fn way_out(solids: &World, at: Vec3, from: Vec2) -> Vec2 {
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
