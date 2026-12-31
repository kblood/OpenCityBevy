//! What a vehicle has been through: metal, engine, glass, lamps, tyres, fuel and fire, and what that does to its driving.
//!
//! It only gets worse, stage by stage, until somebody repairs it: clean, light smoke, dark smoke, fire, and after some seconds
//! of fire a blast that leaves a burnt wreck.

use crate::blast::{CHAIN_FUSE, LIGHTS, SPARKS};
use crate::dent::{self, Dent};
use crate::facts::Facts;
use crate::tyres::{self, Tyres};
use glam::Vec3;

/// Seconds from the first flame to the blast.
pub const FUSE: f32 = 5.0;
const LEAK_SECONDS: f32 = 12.0;
const BURNS: f32 = 0.08;
const FIRE_AT: f32 = 0.72;
/// Another car's blast that does not light a car leaves it at least this health, and an engine no worse than this.
const SINGED: [f32; 2] = [0.25, 0.45];
/// A blast breaks the windows on its side from this strength on.
const PANES: f32 = 0.2;
/// Speed changes softer than this leave no mark.
const CRUMPLES: f32 = 1.2;
/// What a hit takes per m² / s² over the first few m/s.
const CRASH_SCALE: f32 = 0.0024;
const FREE_SPEED: f32 = 4.0;
/// What a shot takes per point it would take from a person: about thirty pistol rounds stop a car.
const SHOT_SCALE: f32 = 0.0011;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    #[default]
    Clean,
    Light,
    Dark,
    Fire,
    Wreck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Front,
    Rear,
    Left,
    Right,
    Top,
}
/// Permanent damage to individual parts. All masks are in model space, independent of how a car is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Breaks {
    /// Seat doors, bonnet, boot and the second rear door, in that order.
    pub loose: u8,
    pub torn: u8,
    /// Front and rear bumper, left and right mirror.
    pub trim: u8,
    /// Windscreen, rear screen, then the four seat windows.
    pub panes: u8,
}

impl Breaks {
    /// A side hit belongs to the door abreast of it, even on a two-door car.
    fn door(f: &Facts, side: Side, z: f32) -> usize {
        let front = usize::from(side == Side::Right);
        if f.doors.iter().any(|d| d.seat as usize == front + 2 && z < d.hinge.z) { front + 2 } else { front }
    }

    fn strike(&mut self, f: &Facts, side: Side, at: Vec3, speed: f32) {
        if f.doors.is_empty() || side == Side::Top {
            return;
        }
        let end = matches!(side, Side::Front | Side::Rear);
        let slot = if end { 4 + side as usize } else { Self::door(f, side, at.z) };
        if !end {
            let Some(door) = f.doors.iter().find(|d| d.seat as usize == slot) else { return };
            if speed >= 5.0 && slot < 2 && self.torn & (1 << slot) == 0 && (at.z - door.hinge.z).abs() < 0.55 {
                self.trim |= 1 << (slot + 2);
            }
            if !(door.handle.z - 0.25..=door.hinge.z + 0.25).contains(&at.z) {
                return;
            }
        } else if speed >= 12.0 {
            self.trim |= 1 << (side as usize);
        }
        let (spring, tear) = if end { (11.0, 19.0) } else { (8.0, 15.0) };
        if speed >= spring {
            self.loose |= 1 << slot;
        }
        if speed >= tear {
            self.torn |= 1 << slot;
        }
    }
}

/// What has just happened, for sound and effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Glass(Vec3),
    Lamp(Vec3),
    /// A tyre lost its air.
    Tyre(Vec3),
    Leaking,
    Fire,
    Exploded,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
pub struct Damage {
    /// 1 new, 0 falls apart. The engine has its own, 0 good to 1 dead.
    pub health: f32,
    pub engine: f32,
    /// By [`Side`].
    pub sides: [f32; 5],
    pub stage: Stage,
    /// Seconds of leaking fuel, and of fire.
    leak: Option<f32>,
    fire: f32,
    /// The fire lasts this long before the blast.
    fuse: f32,
    /// How many others its own blast may still set alight, see [`crate::blast::share`].
    pub sparks: u8,
    /// For [`dent::dent`], together with the car's mesh.
    pub dents: Vec<Dent>,
    /// Broken: front, rear, left and right.
    pub glass: [bool; 4],
    pub breaks: Breaks,
    /// Broken: front left, front right, rear left, rear right.
    pub lamps: [bool; 4],
    pub tyres: Tyres,
    /// Goes up when the car looks different: rebuild the mesh and the skin.
    pub version: u32,
    /// Plates that the workshop fitted: what is left of the damage of a shot, a crash or a blast. 1 without.
    pub plating: f32,
    /// Soot on a car whose fire is not this machine's to run, such as a friend's: 0 to 1.
    #[serde(default)]
    pub burnt: f32,
}

impl Default for Damage {
    fn default() -> Self {
        Damage {
            health: 1.0,
            engine: 0.0,
            sides: [0.0; 5],
            stage: Stage::Clean,
            leak: None,
            fire: 0.0,
            fuse: FUSE,
            sparks: SPARKS,
            dents: Vec::new(),
            glass: [false; 4],
            breaks: Breaks::default(),
            lamps: [false; 4],
            tyres: Tyres::default(),
            version: 0,
            plating: 1.0,
            burnt: 0.0,
        }
    }
}

/// How the driving changes. Core reads it from the car; without it a car is as new.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
pub struct Handling {
    /// Multiply the engine's force.
    pub power: f32,
    /// Multiply the tyres' grip and the brakes.
    pub grip: f32,
    /// Add to the steering pedal, 1 is full left. Only counts while it rolls.
    pub pull: f32,
    /// Extra drag against the way it rolls, newtons.
    pub drag: f32,
    /// No engine force above this speed, m/s.
    pub top: f32,
}
impl Default for Handling {
    fn default() -> Self {
        Handling { power: 1.0, grip: 1.0, pull: 0.0, drag: 0.0, top: f32::MAX }
    }
}

/// How much a change of speed takes from a car: nothing for bumps, then with the square.
pub fn crash_cost(speed: f32) -> f32 {
    let u = speed - FREE_SPEED;
    let excess = match u {
        ..=-1.0 => 0.0,
        1.0.. => u * u,
        _ => (u + 1.0).powi(4) / 16.0,
    };
    (excess * CRASH_SCALE).min(1.0)
}

/// Which side a push into the body comes from.
fn side_of(way: Vec3) -> Side {
    if way.y < -0.75 {
        Side::Top
    } else if way.x.abs() > way.z.abs() {
        if way.x < 0.0 { Side::Left } else { Side::Right }
    } else if way.z < 0.0 {
        Side::Front
    } else {
        Side::Rear
    }
}

impl Damage {
    /// A used car whose `Vehicle::shape` is all that is known, such as one from a save: its marks follow from the number.
    pub fn used(facts: &Facts, shape: f32) -> Damage {
        let mut d = Damage::default();
        let worn = (1.0 - shape).clamp(0.0, 0.95);
        if worn < 0.02 {
            return d;
        }
        // So that `shape` gives the same number back.
        d.engine = worn * 0.68;
        d.health = (1.0 - worn) / (1.0 - 0.35 * d.engine);
        let half = facts.half();
        let marks = [
            (Vec3::new(0.4, 0.45, 1.0), Vec3::NEG_Z),
            (Vec3::new(1.0, 0.45, -0.3), Vec3::NEG_X),
            (Vec3::new(-1.0, 0.45, 0.35), Vec3::X),
            (Vec3::new(-0.35, 0.45, -1.0), Vec3::Z),
        ];
        for (i, (at, way)) in marks.into_iter().enumerate().take((worn * 5.0).ceil() as usize) {
            let at = Vec3::new(at.x * half.x, at.y * facts.size.y, facts.middle() + at.z * half.z);
            d.sides[side_of(way) as usize] = worn * 0.8;
            d.dents.push(Dent::small(at, way, (0.03 + worn * 0.25) * (1.0 - 0.15 * i as f32)));
        }
        d.lamps[0] = worn > 0.45;
        d.glass[2] = worn > 0.6;
        if d.glass[2] {
            d.breaks.panes |= 1 << 2;
        }
        d.restage();
        d.version = 1;
        d
    }

    /// `Vehicle::shape`.
    pub fn shape(&self) -> f32 {
        let best = if self.breaks == Breaks::default() { 1.0 } else { 0.99 };
        if self.stage == Stage::Wreck { 0.0 } else { (self.health * (1.0 - 0.35 * self.engine)).clamp(0.01, best) }
    }
    pub fn on_fire(&self) -> bool {
        self.stage == Stage::Fire
    }
    /// It does not drive any more.
    pub fn dead(&self) -> bool {
        self.stage >= Stage::Wreck || self.health <= 0.0 || self.engine >= 1.0
    }
    pub fn leaking(&self) -> bool {
        self.leak.is_some()
    }

    fn restage(&mut self) {
        let now = if self.engine >= FIRE_AT {
            Stage::Fire
        } else if self.engine >= 0.55 || self.health <= 0.0 {
            Stage::Dark
        } else if self.engine >= 0.38 || self.health < 0.5 {
            Stage::Light
        } else {
            Stage::Clean
        };
        self.stage = self.stage.max(now);
    }

    fn wear(&mut self, side: Side, amount: f32) {
        self.sides[side as usize] = (self.sides[side as usize] + amount * 1.35).min(1.0);
        if self.health > 0.0 {
            self.health = (self.health - amount).max(0.0);
            self.engine += amount * if side == Side::Front { 1.25 } else { 0.34 };
        } else {
            self.engine += amount;
        }
        self.engine = self.engine.min(1.0);
        self.restage();
    }

    pub fn ignite(&mut self) {
        if self.stage < Stage::Fire {
            self.engine = self.engine.max(FIRE_AT);
            self.stage = Stage::Fire;
        }
    }

    /// A fire that takes its time, `seconds` until the blast. One that burns already goes on as it was.
    pub fn ignite_for(&mut self, seconds: f32) {
        if self.stage < Stage::Fire {
            self.fuse = seconds.max(FUSE);
        }
        self.ignite();
    }

    /// Seconds until the blast, if it burns.
    pub fn blows_up_in(&self) -> Option<f32> {
        self.on_fire().then(|| (self.fuse - self.fire).max(0.0))
    }

    /// If it burns, the blast is at least so many seconds away from now on. A fire that has longer keeps its time.
    pub fn hold_off(&mut self, seconds: f32) {
        if self.on_fire() {
            self.fuse = self.fuse.max(self.fire + seconds);
        }
    }

    /// Ran into something, or was run into: `way` points into the body, `speed` is the change of its own speed.
    pub fn crash(&mut self, facts: &Facts, at: Vec3, way: Vec3, speed: f32) -> Vec<News> {
        let mut news = Vec::new();
        if self.stage == Stage::Wreck || speed < CRUMPLES {
            return news;
        }
        if let Some(d) = Dent::from_hit(at, way, speed) {
            dent::add(&mut self.dents, d);
            self.version += 1;
        }
        let side = side_of(way);
        self.breaks.strike(facts, side, at, speed);
        self.wear(side, crash_cost(speed) * facts.armour * self.plating);
        if speed >= 9.0 {
            self.window(facts, side, at, &mut news);
        }
        self.shatter(facts, side, at, &mut news);
        news
    }

    /// A torn hinge leaves a repairable car even when the body itself cleared the post.
    pub fn rip(&mut self, slot: usize) {
        let bit = 1 << slot;
        if self.breaks.torn & bit == 0 {
            self.breaks.torn |= bit;
            self.version += 1;
        }
    }

    fn window(&mut self, facts: &Facts, side: Side, at: Vec3, news: &mut Vec<News>) {
        let pane = match side {
            Side::Front | Side::Rear => side as usize,
            Side::Left | Side::Right => 2 + Breaks::door(facts, side, at.z),
            Side::Top => return,
        };
        if self.breaks.panes & (1 << pane) == 0 {
            self.breaks.panes |= 1 << pane;
            self.glass[side as usize] = true;
            let mut point = facts.pane(side as usize);
            if pane >= 2 {
                point.z = at.z;
            }
            news.push(News::Glass(point));
            self.version += 1;
        }
    }

    /// Lamps and glass that give way with the metal around them.
    fn shatter(&mut self, facts: &Facts, side: Side, at: Vec3, news: &mut Vec<News>) {
        let hurt = self.sides[side as usize];
        let end = match side {
            Side::Front => 0,
            Side::Rear => 2,
            _ => usize::MAX,
        };
        if end != usize::MAX && hurt > 0.12 {
            for k in 0..2 {
                let own = if k == 0 { at.x > -0.15 } else { at.x < 0.15 };
                if (own || hurt > 0.44) && !self.lamps[end + k] {
                    self.lamps[end + k] = true;
                    news.push(News::Lamp(facts.lamp(end + k)));
                }
            }
        }
        if hurt > 0.45 {
            self.window(facts, side, at, news);
        }
        if !news.is_empty() {
            self.version += 1;
        }
    }

    /// A bullet or a blow. `amount` is what it would do to a person's chest, `way` is its flight.
    pub fn shot(&mut self, facts: &Facts, at: Vec3, way: Vec3, amount: f32) -> Vec<News> {
        let mut news = Vec::new();
        if self.stage == Stage::Wreck {
            return news;
        }
        // Tyres of armoured vehicles run on when they are shot.
        if facts.armour > 0.5
            && let Some(wheel) = Tyres::met(facts, at, way)
        {
            let tyre = &mut self.tyres.0[wheel];
            let whole = tyre.damage < 0.25;
            tyre.hit(tyres::SHOT * (amount / 25.0).max(0.9), false);
            if whole {
                self.version += 1;
                news.push(News::Tyre(facts.wheels[wheel]));
            }
            return news;
        }
        let half = facts.half();
        let along = (at.z - facts.middle()) / half.z;
        let side = if along > 0.96 {
            Side::Front
        } else if along < -0.96 {
            Side::Rear
        } else {
            side_of(way)
        };
        let pane = side as usize;
        if pane < 4 && at.y > facts.belt - 0.02 && at.y < facts.size.y - 0.08 {
            // Through the window: the glass goes, the car itself hardly notices.
            self.window(facts, side, at, &mut news);
            return news;
        }
        let tank = facts.armour > 0.5 && at.distance(facts.tank) < half.x + 0.25 && at.y < facts.belt * 0.8;
        if tank && self.stage < Stage::Fire {
            // The first hit opens the tank, one into the leaking fuel lights it.
            if self.leak.is_some() {
                self.ignite();
                self.sparks = SPARKS;
                news.push(News::Fire);
            } else {
                self.leak = Some(0.0);
                news.push(News::Leaking);
            }
        }
        for lamp in 0..4 {
            if !self.lamps[lamp] && at.distance(facts.lamp(lamp)) < 0.3 {
                self.lamps[lamp] = true;
                self.version += 1;
                news.push(News::Lamp(at));
            }
        }
        dent::add(&mut self.dents, Dent::small(at, way, 0.012));
        self.version += 1;
        let before = self.stage;
        self.wear(side, amount * SHOT_SCALE * facts.armour * self.plating);
        if self.stage == Stage::Fire && before < Stage::Fire {
            self.sparks = SPARKS;
            news.push(News::Fire);
        }
        news
    }

    /// Would an explosion of this strength set it alight?
    pub fn catches(&self, facts: &Facts, strength: f32) -> bool {
        self.stage < Stage::Fire && strength * facts.armour * self.plating >= LIGHTS
    }

    /// The blast of another car: as [`Damage::blast`], but it only lights the car when `lit` says how many sparks that one
    /// passes on. Otherwise the car is battered, still drives, and starts no chain of its own if it burns later.
    pub fn blast_of_car(&mut self, facts: &Facts, from: Vec3, strength: f32, lit: Option<u8>) -> Vec<News> {
        let force = strength * facts.armour * self.plating;
        if self.stage == Stage::Wreck || force <= 0.0 {
            return Vec::new();
        }
        let mut news = self.press(facts, from, force);
        let [health, engine] = SINGED;
        self.health = (self.health - 1.2 * force).max(health.min(self.health));
        self.engine = (self.engine + 0.9 * force).min(engine.max(self.engine));
        self.restage();
        if self.stage < Stage::Fire {
            self.sparks = lit.unwrap_or(0);
            if lit.is_some() {
                self.ignite_for(CHAIN_FUSE);
                news.push(News::Fire);
            }
        }
        news
    }

    /// An explosion of this strength at the car, 0 to 1.
    pub fn blast(&mut self, facts: &Facts, from: Vec3, strength: f32) -> Vec<News> {
        let strength = strength * facts.armour * self.plating;
        if self.stage == Stage::Wreck || strength <= 0.0 {
            return Vec::new();
        }
        let mut news = self.press(facts, from, strength);
        self.health = (self.health - 1.2 * strength).max(0.0);
        self.engine = (self.engine + 0.9 * strength).min(1.0);
        let before = self.stage;
        self.restage();
        if strength >= LIGHTS {
            self.ignite();
        }
        if self.stage == Stage::Fire && before < Stage::Fire {
            news.push(News::Fire);
        }
        news
    }

    /// What the pressure does to the metal and the glass.
    fn press(&mut self, facts: &Facts, from: Vec3, strength: f32) -> Vec<News> {
        let mut news = Vec::new();
        let way = Vec3::new(-from.x, 0.0, facts.middle() - from.z).normalize_or(Vec3::NEG_Y);
        let half = facts.half();
        let at = Vec3::new(from.x.clamp(-half.x, half.x), facts.size.y * 0.45, from.z.clamp(facts.z[0], facts.z[1]));
        dent::add(&mut self.dents, Dent::small(at, way, 0.06 + 0.2 * strength));
        self.version += 1;
        let side = side_of(way);
        self.sides[side as usize] = (self.sides[side as usize] + strength).min(1.0);
        self.shatter(facts, side, at, &mut news);
        if strength >= PANES {
            self.window(facts, side, at, &mut news);
        }
        news
    }

    /// Time passes: fuel leaks, tyres empty, fire spreads.
    pub fn step(&mut self, facts: &Facts, speed: f32, dt: f32) -> Vec<News> {
        let mut news = Vec::new();
        if self.stage == Stage::Wreck {
            return news;
        }
        if self.tyres.step(speed.abs(), dt) {
            self.version += 1;
        }
        if let Some(t) = &mut self.leak {
            *t += dt;
            if *t > LEAK_SECONDS {
                self.leak = None;
            }
        }
        if self.stage == Stage::Fire {
            if self.fire == 0.0 {
                news.push(News::Fire);
            }
            self.fire += dt;
            self.health = (self.health - BURNS * FUSE / self.fuse * dt).max(0.0);
            if self.fire >= self.fuse {
                self.wreck(facts);
                news.push(News::Exploded);
            }
        }
        news
    }

    /// Burnt out, whatever happened before.
    pub fn wreck(&mut self, facts: &Facts) {
        (self.health, self.engine, self.stage, self.leak) = (0.0, 1.0, Stage::Wreck, None);
        (self.glass, self.lamps, self.sides) = ([true; 4], [true; 4], [1.0; 5]);
        self.breaks.panes = 0x3f;
        self.tyres.0.iter_mut().for_each(|t| t.hit(1.0, true));
        // The roof sinks and the engine bay opens.
        let (h, middle) = (facts.size.y, facts.middle());
        dent::add(&mut self.dents, Dent { at: Vec3::new(0.0, h, middle), way: Vec3::NEG_Y, depth: 0.14, radius: 1.3 });
        dent::add(&mut self.dents, Dent { at: facts.engine.with_y(h * 0.7), way: Vec3::NEG_Y, depth: 0.18, radius: 0.9 });
        self.version += 1;
    }

    /// As good as new.
    pub fn repair(&mut self) {
        *self = Damage { version: self.version + 1, ..Damage::default() };
    }

    /// The engine and the tyres as good as new, as far as tools at the roadside go: dents, glass, lamps and loose doors stay.
    pub fn mend(&mut self) {
        if self.stage >= Stage::Fire {
            return;
        }
        (self.engine, self.leak, self.tyres, self.stage) = (0.0, None, Tyres::default(), Stage::Clean);
        // Battered as it is, it runs without smoke.
        self.health = self.health.max(0.5);
        self.version += 1;
        self.restage();
    }

    /// `tick` counts frames, or anything else that goes on: a sick engine skips beats.
    pub fn handling(&self, facts: &Facts, tick: u32) -> Handling {
        let r = self.tyres.rolling(facts);
        let mut power = 1.0 - 0.85 * self.engine;
        if self.dead() {
            power = 0.0;
        } else if self.engine >= 0.5 {
            let skipped = 2 + ((self.engine - 0.5) * 12.0) as u32;
            if tick % 29 < skipped.min(7) {
                power *= 0.3;
            }
        }
        Handling { power, grip: r.grip, pull: r.pull, drag: r.drag, top: r.top }
    }

    /// Paint turns this much towards soot, 0 to 1.
    pub fn soot(&self) -> f32 {
        let own = match self.stage {
            Stage::Wreck => 1.0,
            Stage::Fire => 0.3 * (self.fire / self.fuse).min(1.0),
            _ => 0.0,
        };
        own.max(self.burnt)
    }
}

impl Facts {
    /// A lamp: front left, front right, rear left, rear right.
    pub fn lamp(&self, i: usize) -> Vec3 {
        let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
        let x = if self.wheels[1].x.abs() < 0.1 { 0.0 } else { self.size.x * 0.36 };
        Vec3::new(x * side, self.belt * 0.66, self.z[if i < 2 { 1 } else { 0 }])
    }
    /// The middle of a window: front, rear, left, right.
    pub fn pane(&self, i: usize) -> Vec3 {
        let y = (self.belt + self.size.y) / 2.0;
        let seat = self.seats[0].z;
        match i {
            0 => Vec3::new(0.0, y, seat + 0.7),
            1 => Vec3::new(0.0, y, self.z[0] * 0.6),
            _ => Vec3::new(self.size.x * if i == 2 { 0.42 } else { -0.42 }, y, seat),
        }
    }
}

/// A car's skin (128 × 128 RGBA, see `Model`) after what broke: dark lamps, white cracks and holes for glass, soot. The left and
/// the right side share one picture, so a broken side window shows on both.
pub fn worn_skin(skin: &[u8], damage: &Damage) -> Vec<u8> {
    const W: usize = 128;
    let mut out = skin.to_vec();
    if skin.len() != W * W * 4 {
        return out;
    }
    let soot = damage.soot();
    for (i, p) in out.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % W, i / W);
        // Side, top, front and back views, as `tools/convert-cars.mjs` lays them out.
        let (view, u, v) = match (x, y) {
            (_, ..42) => (2, x, y),
            (_, ..84) => (4, x, y - 42),
            (..64, _) => (0, x, y - 84),
            _ => (1, x - 64, y - 84),
        };
        // The three lowest bits say how much of a second colour a texel has (tools/lib/skin.mjs).
        let code = if p[3] >= 248 { 255 } else { p[3] & 248 };
        let glass = code == 255 && p[2] > p[0] + 12 && p[2] < 110 && p[0] < 80;
        if glass {
            let broken = match view {
                4 => damage.glass[if u >= 64 { 0 } else { 1 }],
                2 => damage.glass[2] || damage.glass[3],
                end => damage.glass[end],
            };
            if broken {
                // A star of cracks round a hole, in every pane.
                let (a, b) = (u as i32 % 14 - 7, v as i32 % 12 - 6);
                let hole = a.abs() + b.abs() < 6;
                let crack = a == 0 || b == 0 || a == b || a == -b;
                p[..3].copy_from_slice(if hole {
                    &[12, 13, 15]
                } else if crack {
                    &[186, 196, 204]
                } else {
                    &[70, 82, 94]
                });
            }
        }
        if code == 64 || code == 32 {
            // Lamps reach round the corners and on top of the wings. Picture left of an end is the vehicle's right; from above that is
            // the upper half. In the picture of the sides the front is on the right.
            let end = usize::from(u < 64) * 2;
            let broken = match view {
                4 => damage.lamps[end + usize::from(v < 21)],
                2 => damage.lamps[end] || damage.lamps[end + 1],
                _ => damage.lamps[view * 2 + usize::from(u < 32)],
            };
            if broken {
                p.copy_from_slice(&[24, 24, 27, 255]);
            }
        }
        if soot > 0.0 {
            let patch = 0.72 + 0.28 * (((x * 7 + y * 13) % 11) as f32 / 10.0);
            let k = soot * patch;
            let base = if code == 128 { [120.0; 3] } else { [p[0], p[1], p[2]].map(f32::from) };
            let burnt = [30.0, 27.0, 25.0];
            for c in 0..3 {
                p[c] = (base[c] + (burnt[c] - base[c]) * k) as u8;
            }
            if soot > 0.9 {
                p[3] = 255;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{G, blast, facts};

    #[test]
    fn a_mirror_can_go_alone_and_a_slam_can_spring_or_tear_just_one_door() {
        let car = facts::of("halden_suv");
        let mut d = Damage::default();
        let front = car.doors[0].hinge;
        d.crash(car, front, Vec3::NEG_X, 5.5);
        assert_eq!(d.breaks, Breaks { trim: 4, ..Breaks::default() });
        d.crash(car, front, Vec3::NEG_X, 8.5);
        assert_eq!((d.breaks.loose, d.breaks.torn), (1, 0));
        d.crash(car, car.doors[3].handle, Vec3::X, 15.0);
        assert_eq!((d.breaks.loose, d.breaks.torn, d.breaks.panes), (9, 8, 32));
        d.repair();
        assert_eq!(d.breaks, Breaks::default());
        d.rip(0);
        assert!(d.shape() < 1.0 && d.handling(car, 0) == Handling::default());
    }

    #[test]
    fn each_end_loses_its_own_latch_before_the_bumper_and_then_the_hinges() {
        let car = facts::of("mote_hatch");
        for (i, way) in [Vec3::NEG_Z, Vec3::Z].into_iter().enumerate() {
            let mut d = Damage::default();
            let at = Vec3::new(0.0, 0.6, car.z[1 - i]);
            d.crash(car, at, way, 11.0);
            assert_eq!((d.breaks.loose, d.breaks.trim), (16 << i, 0));
            d.crash(car, at, way, 12.0);
            assert_eq!((d.breaks.torn, d.breaks.trim, d.breaks.panes), (0, 1 << i, 1 << i));
            d.crash(car, at, way, 19.0);
            assert_eq!(d.breaks.torn, 16 << i);
        }
    }

    #[test]
    fn a_second_window_on_the_same_side_can_still_break() {
        let car = facts::of("halden_suv");
        let mut d = Damage::default();
        for (z, mask) in [(-0.55, 16), (0.4, 20)] {
            let at = Vec3::new(1.0, car.belt + 0.16, z);
            assert!(matches!(d.shot(car, at, Vec3::NEG_X, 20.0)[..], [News::Glass(_)]));
            assert!(d.shot(car, at, Vec3::NEG_X, 20.0).is_empty());
            assert_eq!(d.breaks.panes, mask);
        }
        assert_eq!(d.glass, [false, false, true, false]);
        assert!(d.shape() < 1.0 && d.health == 1.0);
        d.repair();
        assert_eq!(d.breaks.panes, 0);
    }

    #[test]
    fn a_crash_costs_by_its_speed() {
        let car = facts::of("mote_hatch");
        let front = Vec3::new(0.5, 0.6, car.z[1]);
        let mut d = Damage::default();
        d.crash(car, front, Vec3::NEG_Z, 2.0);
        assert!(d.health == 1.0 && d.dents.len() == 1, "a dent, nothing worse");
        d.crash(car, front, Vec3::NEG_Z, 14.0);
        let h = d.handling(car, 28);
        assert!((0.6..0.9).contains(&d.health) && h.power < 0.85 && d.lamps[0] && !d.lamps[2], "{d:?}");
        assert!(d.version >= 2 && d.shape() < d.health);
        d.crash(car, front, Vec3::NEG_Z, 30.0);
        assert!(d.glass[0] && d.dead() && d.handling(car, 28).power == 0.0);
        d.repair();
        assert!(d.shape() == 1.0 && d.dents.is_empty() && d.handling(car, 3) == Handling::default());
    }

    #[test]
    fn a_slow_fire_leaves_time_to_put_it_out() {
        let car = facts::of("mote_hatch");
        let burn = |mut d: Damage| {
            let mut t = 0.0;
            while !d.step(car, 0.0, 0.1).contains(&News::Exploded) {
                assert!(d.shape() > 0.0 && d.on_fire());
                t += 0.1;
            }
            t
        };
        let (mut quick, mut slow) = (Damage::default(), Damage::default());
        quick.ignite();
        slow.ignite_for(28.0);
        let (quick, slow) = (burn(quick), burn(slow));
        assert!((quick - FUSE).abs() < 0.3 && (slow - 28.0).abs() < 0.3, "{quick} {slow}");
    }

    #[test]
    fn a_fire_can_be_held_off_but_never_hurried() {
        let car = facts::of("mote_hatch");
        let mut d = Damage::default();
        d.hold_off(6.0);
        assert!(d == Damage::default() && d.blows_up_in().is_none(), "nothing burns");
        d.ignite();
        d.step(car, 0.0, FUSE - 0.5);
        d.hold_off(6.0);
        assert!((d.blows_up_in().unwrap() - 6.0).abs() < 1e-3, "{d:?}");
        assert!(d.step(car, 0.0, 5.9).is_empty() && d.step(car, 0.0, 0.2).contains(&News::Exploded));
        d.hold_off(6.0);
        assert!(d.stage == Stage::Wreck && d.blows_up_in().is_none(), "too late");
        let mut slow = Damage::default();
        slow.ignite_for(28.0);
        slow.hold_off(6.0);
        assert_eq!(slow.blows_up_in(), Some(28.0));
    }

    #[test]
    fn bullets_make_smoke_then_fire_then_a_blast_and_a_wreck() {
        let car = facts::of("halden_suv");
        let hood = Vec3::new(0.0, 0.7, car.z[1]);
        let mut d = Damage::default();
        let mut stages = vec![d.stage];
        let mut shots = 0;
        while !d.on_fire() {
            d.shot(car, hood, Vec3::NEG_Z, 28.0);
            shots += 1;
            if stages.last() != Some(&d.stage) {
                stages.push(d.stage);
            }
        }
        assert_eq!(stages, [Stage::Clean, Stage::Light, Stage::Dark, Stage::Fire]);
        assert!((12..40).contains(&shots), "{shots}");
        let mut seconds = 0.0;
        while !d.step(car, 0.0, 0.05).contains(&News::Exploded) {
            seconds += 0.05;
        }
        assert!((seconds - FUSE).abs() < 0.2, "{seconds}");
        assert!(d.stage == Stage::Wreck && d.shape() == 0.0 && d.soot() == 1.0);
        assert!(d.shot(car, hood, Vec3::NEG_Z, 500.0).is_empty(), "nothing left to break");
    }

    #[test]
    fn glass_only_breaks_a_leaking_tank_lights_and_a_save_keeps_the_shape() {
        let car = facts::of("vireo_coupe");
        let mut d = Damage::default();
        assert!(matches!(d.shot(car, Vec3::new(1.0, 1.05, 0.0), Vec3::NEG_X, 30.0)[..], [News::Glass(_)]));
        assert!(d.glass == [false, false, true, false] && d.health == 1.0);
        let rear = car.tank.with_z(car.z[0]);
        assert!(d.shot(car, rear, Vec3::Z, 30.0).contains(&News::Leaking) && d.leaking());
        assert!(d.shot(car, rear, Vec3::Z, 30.0).contains(&News::Fire) && d.on_fire());

        let car = facts::of("mote_hatch");
        for shape in [1.0, 0.9, 0.55, 0.2] {
            let d = Damage::used(car, shape);
            assert!((d.shape() - shape).abs() < 0.002 && !d.on_fire() && !d.dead(), "{shape}: {}", d.shape());
        }
    }

    #[test]
    fn blasts_fade_with_distance_and_light_only_the_next_car() {
        assert!(blast::strength(1.0, 1.0) == 1.0 && blast::strength(10.0, 1.0) == 0.0);
        let car = facts::of("mote_hatch");
        let hit = |x: f32| {
            let mut d = Damage::default();
            d.blast(car, Vec3::new(x, 0.5, 0.0), blast::strength(x - 1.0, 1.0));
            d
        };
        assert!(hit(2.5).on_fire() && !hit(7.0).on_fire() && hit(7.0).health < 1.0 && hit(12.0) == Damage::default());
        let up = blast::throw(Vec3::ZERO, Vec3::X * 3.0, 1.0, Some(1135.0));
        assert!(up.x > 3.0 && up.y * up.y / (2.0 * G) < 2.0, "{up}");
    }

    #[test]
    fn armour_takes_its_share() {
        let after = |id: &str| {
            let (facts, mut d) = (facts::of(id), Damage::default());
            for _ in 0..60 {
                d.shot(facts, Vec3::new(facts.half().x, 1.0, 0.0), Vec3::NEG_X, 25.0);
            }
            d.blast(facts, Vec3::new(3.0, 0.5, 0.0), 1.0);
            d
        };
        assert!(after("mote_hatch").on_fire() && after("army_truck").on_fire());
        let (scout, tracked) = (after("army_scout"), after("army_tracked"));
        assert!(!scout.on_fire() && !tracked.on_fire() && scout.health < tracked.health && tracked.health > 0.8, "{scout:?} {tracked:?}");
    }

    #[test]
    fn the_skin_shows_what_broke() {
        let mut skin = vec![0u8; 128 * 128 * 4];
        // One lamp on each side of the front view, one pane on the side view.
        for (x, y, p) in [(10, 100, [246, 240, 214, 64]), (54, 100, [246, 240, 214, 69]), (66, 12, [42, 54, 70, 250])] {
            skin[(y * 128 + x) * 4..][..4].copy_from_slice(&p);
        }
        // The same lamps from above, where the vehicle's left is below, and one end each of a side.
        for (x, y, p) in
            [(120, 46, [246, 240, 214, 64]), (120, 80, [246, 240, 214, 64]), (126, 20, [246, 240, 214, 64]), (1, 20, [186, 26, 24, 32])]
        {
            skin[(y * 128 + x) * 4..][..4].copy_from_slice(&p);
        }
        let mut d = Damage::default();
        assert_eq!(worn_skin(&skin, &d), skin);
        d.lamps[0] = true;
        d.glass[2] = true;
        let worn = worn_skin(&skin, &d);
        let alpha = |x: usize, y: usize| worn[(y * 128 + x) * 4 + 3];
        // The vehicle's left is on the right of the front view.
        assert!(alpha(54, 100) == 255 && alpha(10, 100) == 64);
        assert!(alpha(120, 80) == 255 && alpha(120, 46) == 64 && alpha(126, 20) == 255 && alpha(1, 20) == 32);
        assert_ne!(worn[(12 * 128 + 66) * 4], 42);
    }
}
