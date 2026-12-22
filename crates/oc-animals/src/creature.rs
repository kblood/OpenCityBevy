//! What every animal has: a place, a way it faces and something it does; and how one gets about on foot.

use crate::breeds::{self, Breed};
use glam::{Vec2, Vec3};
use oc_beasts::Beast;
use oc_city::collide::World;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Pigeon,
    Gull,
    Pelican,
    Heron,
    Dog,
    Cat,
    Alligator,
    Turtle,
    Dolphin,
    Manta,
    Shark,
}
impl Kind {
    pub const ALL: [Kind; 11] = [
        Kind::Pigeon,
        Kind::Gull,
        Kind::Pelican,
        Kind::Heron,
        Kind::Dog,
        Kind::Cat,
        Kind::Alligator,
        Kind::Turtle,
        Kind::Dolphin,
        Kind::Manta,
        Kind::Shark,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pigeon => "pigeon",
            Kind::Gull => "gull",
            Kind::Pelican => "pelican",
            Kind::Heron => "heron",
            Kind::Dog => "dog",
            Kind::Cat => "cat",
            Kind::Alligator => "alligator",
            Kind::Turtle => "turtle",
            Kind::Dolphin => "dolphin",
            Kind::Manta => "manta",
            Kind::Shark => "shark",
        }
    }
    pub fn is_bird(self) -> bool {
        matches!(self, Kind::Pigeon | Kind::Gull | Kind::Pelican | Kind::Heron)
    }
    /// Its place is the middle of the body, and not the feet.
    pub fn swims(self) -> bool {
        matches!(self, Kind::Dolphin | Kind::Manta | Kind::Shark)
    }
    /// How far from its place a shot still hits, and how high over the place the middle of the body is. Dogs and cats have the
    /// measures of their breed: ask [`Creature::girth`].
    pub fn girth(self) -> (f32, f32) {
        match self {
            Kind::Pigeon => (0.22, 0.12),
            Kind::Gull => (0.3, 0.16),
            Kind::Pelican => (0.45, 0.35),
            Kind::Heron => (0.4, 0.65),
            Kind::Dog => (0.42, 0.4),
            Kind::Cat => (0.25, 0.18),
            Kind::Alligator => (0.7, 0.2),
            Kind::Turtle => (0.3, 0.1),
            Kind::Dolphin => (0.8, 0.0),
            Kind::Manta => (1.1, 0.0),
            Kind::Shark => (1.0, 0.0),
        }
    }
}

/// What it does, for the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    /// On its feet, still or walking: the legs follow the phase and the speed.
    #[default]
    Stand,
    Sit,
    Lie,
    /// Head to the ground: a bird that picks, a dog that sniffs.
    Low,
    /// Mouth open: barks, hisses.
    Call,
    /// Wings that beat.
    Fly,
    /// Wings held out.
    Glide,
    /// Wings back, beak down.
    Plunge,
    /// On the water.
    Float,
    Swim,
    /// Head and legs in the shell.
    Hide,
    /// Down and stunned.
    Limp,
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

/// What was and what is, so that the picture runs smoothly between two steps.
#[derive(Clone, Copy, Debug, Default)]
struct Was {
    at: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    phase: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Creature {
    pub kind: Kind,
    /// Which of the coats it wears; of dogs and cats the number of the breed.
    pub coat: u8,
    pub size: f32,
    /// The feet; of what swims under water the middle.
    pub at: Vec3,
    pub yaw: f32,
    /// Nose up, and left side up, in radians.
    pub pitch: f32,
    pub roll: f32,
    pub velocity: Vec3,
    pub pose: Pose,
    /// Runs on with the steps, the wing beats or the strokes, in radians.
    pub phase: f32,
    /// The head turned to the left, in radians.
    pub look: f32,
    /// How much a tail wags: 1 is joy.
    pub tail: f32,
    /// The ground under it, where its shadow falls.
    pub ground: Option<f32>,
    was: Was,
    /// How dogs and cats look: their poses run softly from one to the other.
    show: Beast,
}

impl Creature {
    pub fn new(kind: Kind, at: Vec3, yaw: f32, luck: &mut Luck) -> Creature {
        let size = luck.between(0.92, 1.08);
        let phase = luck.between(0.0, TAU);
        let was = Was { at, yaw, pitch: 0.0, roll: 0.0, phase };
        Creature {
            kind,
            coat: (luck.roll() as usize % breeds::coats(kind)) as u8,
            size,
            at,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            velocity: Vec3::ZERO,
            pose: Pose::Stand,
            phase,
            look: 0.0,
            tail: if kind == Kind::Dog { 0.35 } else { 0.15 },
            ground: None,
            was,
            show: Beast::new(at, yaw, &mut oc_beasts::Luck(u64::from(phase.to_bits()))),
        }
    }

    /// Before each step.
    pub fn keep(&mut self) {
        self.was = Was { at: self.at, yaw: self.yaw, pitch: self.pitch, roll: self.roll, phase: self.phase };
        if self.breed().is_some() {
            self.show.velocity = self.velocity;
            self.show.take(breeds::pose(self));
            self.show.keep(oc_beasts::STEP);
        }
    }

    /// The breed of a dog or a cat.
    pub fn breed(&self) -> Option<&'static Breed> {
        breeds::of(self.kind, self.coat)
    }
    /// A dog or a cat as the kit for animals draws it.
    pub fn beast(&self) -> Beast {
        let mut b = self.show;
        (b.at, b.yaw, b.pitch, b.roll, b.velocity) = (self.at, self.yaw, self.pitch, self.roll, self.velocity);
        (b.phase, b.look, b.size, b.tail, b.ground) = (self.phase, self.look, self.size, self.tail, self.ground);
        b
    }
    /// How far from its middle a shot still hits, and how high the middle is.
    pub fn girth(&self) -> (f32, f32) {
        self.breed().map_or_else(|| self.kind.girth(), |b| (b.model.build.hit, b.model.build.middle))
    }
    /// How high it barks.
    pub fn voice(&self) -> f32 {
        if self.kind == Kind::Dog { self.breed().map_or(1.0, |b| b.voice) } else { 1.0 }
    }

    /// As it is seen a share of a step after the last but one.
    pub fn between(&self, t: f32) -> Creature {
        let w = &self.was;
        Creature {
            at: w.at.lerp(self.at, t),
            yaw: w.yaw + turn(w.yaw, self.yaw) * t,
            pitch: w.pitch + (self.pitch - w.pitch) * t,
            roll: w.roll + (self.roll - w.roll) * t,
            phase: w.phase + (self.phase - w.phase) * t,
            ..*self
        }
    }

    pub fn middle(&self) -> Vec3 {
        self.at + Vec3::Y * self.girth().1 * self.size
    }

    /// Turns to a yaw, at most so many radians.
    pub fn face(&mut self, yaw: f32, most: f32) {
        self.yaw += turn(self.yaw, yaw).clamp(-most, most);
        self.yaw = turn(0.0, self.yaw);
    }

    /// Looks at a place with the head alone.
    pub fn watch(&mut self, at: Vec2) {
        let to = turn(self.yaw, yaw_of(at - flat(self.at)));
        self.look = toward(self.look, to.clamp(-1.1, 1.1), 0.12);
    }

    /// Goes that way on foot, round what is solid, and stays out of the water. Returns whether something is in the way.
    pub fn tread(&mut self, solids: &World, way: Vec2, speed: f32, dt: f32) -> bool {
        // Its width, how far it comes with one round of its legs (farther when it runs), and how fast it turns.
        let (radius, stride, quick) = match (self.breed(), self.kind) {
            (Some(b), _) => (b.model.build.radius, b.model.build.stride(speed / self.size), b.model.build.quick * 1.5),
            (_, Kind::Alligator) => (0.45, 0.86, 1.1),
            (_, Kind::Turtle) => (0.16, 0.24, 1.4),
            (_, Kind::Heron) => (0.16, 0.86, 4.0),
            _ => (0.1, 0.22, 9.0),
        };
        let mut goes = 0.0;
        if way != Vec2::ZERO && speed > 0.0 {
            let yaw = yaw_of(way);
            self.face(yaw, quick * dt);
            // Tight turns are slow.
            goes = speed * turn(self.yaw, yaw).cos().max(0.0);
        }
        let (from, own) = (flat(self.at), ahead(self.yaw) * goes * dt);
        let step = 0.3 * self.size;
        let mut to = solids.slide(from + own, radius, self.at.y + step, self.at.y + step + 0.35).0;
        let wades = matches!(self.kind, Kind::Alligator | Kind::Turtle | Kind::Heron);
        if !wades && !solids.walks(to, radius) && solids.walks(from, radius) {
            to = from;
        }
        let gone = to - from;
        let ground = solids.ground(to, self.at.y + step, 0.0);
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
        goes > 0.3 && gone.length() < 0.3 * goes * dt
    }

    /// Slides on after a blow and lies.
    pub fn slump(&mut self, solids: &World, dt: f32) {
        self.pose = Pose::Limp;
        let (from, slow) = (flat(self.at), (1.0 - 3.0 * dt).max(0.0));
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
