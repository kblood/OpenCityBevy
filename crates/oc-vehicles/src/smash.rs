//! Street furniture that breaks: solid until something hits it hard enough, then it falls or flies, costs the car speed, lies
//! in the way, and stands again once nobody has looked for a while.

use crate::{G, STEP, chance, facts::Facts, forward, left};
use glam::{Mat3, Quat, Vec2, Vec3};
use oc_city::{
    collide::{self, Kind as Solid, Obb, Plan, World},
    export::City,
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Lamp,
    Hydrant,
    Bin,
    Bench,
    Sign,
    Fence,
    Tree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Breaks at the foot and topples.
    Snap,
    /// Is thrown up, and water follows.
    Pop,
    /// Rolls away.
    Tumble,
}

pub struct Traits {
    way: Way,
    pub mass: f32,
    /// The speed that breaks it, for a vehicle and for a person.
    pub knock: f32,
    person: f32,
    /// Per m/s of the hit: speed lost, dent and damage.
    loss: f32,
    dent: f32,
    damage: f32,
    /// Half width and half depth standing.
    foot: Vec2,
    /// Width, height and depth of what flies off, and how high its lower edge was.
    pub piece: Vec3,
    lift: f32,
}

const MAX_LOSS: f32 = 3.0;
const MAX_DAMAGE: f32 = 0.12;
const PAD: f32 = 0.12;
/// Seconds before a broken thing may stand again, how long nobody may have seen it, and how far away the player must be.
const AWAY: f32 = 8.0;
const UNSEEN: f32 = 2.5;
const FAR: f32 = 60.0;
const MAX_PIECES: usize = 36;
const MAX_JETS: usize = 6;
const LONGEST_AWAKE: f32 = 14.0;
const CELL: f32 = 8.0;

impl Kind {
    pub fn traits(self) -> Traits {
        let t = |way, mass, knock, person, [loss, dent, damage]: [f32; 3], foot: [f32; 2], piece: [f32; 3], lift| Traits {
            way,
            mass,
            knock,
            person,
            loss,
            dent,
            damage,
            foot: Vec2::from(foot),
            piece: Vec3::from(piece),
            lift,
        };
        const NEVER: f32 = f32::INFINITY;
        match self {
            Kind::Lamp => t(Way::Snap, 150.0, 5.0, NEVER, [0.14, 0.12, 0.0035], [0.11, 0.11], [0.2, 5.5, 0.2], 0.0),
            Kind::Hydrant => t(Way::Pop, 95.0, 4.5, NEVER, [0.10, 0.10, 0.0025], [0.23, 0.23], [0.34, 0.62, 0.34], 0.3),
            Kind::Bin => t(Way::Tumble, 16.0, 0.8, 4.0, [0.03, 0.035, 0.0], [0.3, 0.3], [0.55, 0.96, 0.55], 0.0),
            Kind::Bench => t(Way::Tumble, 60.0, 1.5, NEVER, [0.06, 0.06, 0.0], [0.9, 0.3], [1.8, 0.85, 0.6], 0.0),
            Kind::Sign => t(Way::Snap, 22.0, 2.5, NEVER, [0.04, 0.04, 0.0005], [0.08, 0.08], [0.08, 2.4, 0.08], 0.0),
            Kind::Fence => t(Way::Snap, 40.0, 3.0, NEVER, [0.05, 0.05, 0.0008], [0.95, 0.06], [1.9, 1.1, 0.08], 0.0),
            Kind::Tree => t(Way::Snap, 240.0, 8.0, NEVER, [0.2, 0.16, 0.005], [0.17, 0.17], [0.34, 4.2, 0.34], 0.0),
        }
    }

    /// Boxes to draw it with, about the middle of its piece: middle, half size, 0xRRGGBB.
    pub fn parts(self) -> Vec<(Vec3, Vec3, u32)> {
        let v = Vec3::new;
        const STEEL: u32 = 0x4A5054;
        match self {
            Kind::Lamp => vec![
                (v(0.0, 0.0, 0.0), v(0.07, 2.75, 0.07), STEEL),
                (v(0.0, -2.5, 0.0), v(0.14, 0.25, 0.14), STEEL),
                (v(0.0, 2.72, 0.5), v(0.035, 0.035, 0.5), STEEL),
                (v(0.0, 2.7, 1.1), v(0.13, 0.07, 0.32), 0x8C9090),
            ],
            Kind::Hydrant => vec![
                (v(0.0, -0.04, 0.0), v(0.11, 0.27, 0.11), 0xC2402C),
                (v(0.0, 0.05, 0.0), v(0.17, 0.05, 0.05), 0xC2402C),
                (v(0.0, 0.27, 0.0), v(0.09, 0.05, 0.09), 0xD9D5C8),
            ],
            Kind::Bin => vec![(v(0.0, -0.07, 0.0), v(0.25, 0.4, 0.25), 0x3F5A4B), (v(0.0, 0.4, 0.0), v(0.27, 0.07, 0.27), 0x2C3833)],
            Kind::Bench => {
                let mut all: Vec<_> = [-0.17, 0.0, 0.17].map(|z| (v(0.0, 0.025, z), v(0.88, 0.03, 0.07), 0x8A6342)).to_vec();
                all.extend([0.195, 0.355].map(|y| (v(0.0, y, -0.27), v(0.88, 0.06, 0.025), 0x8A6342)));
                all.extend([-0.7, 0.7].map(|x| (v(x, -0.215, 0.0), v(0.04, 0.21, 0.24), STEEL)));
                all
            }
            Kind::Sign => vec![(v(0.0, 0.0, 0.0), v(0.03, 1.2, 0.03), 0x8C9090), (v(0.0, 0.9, 0.04), v(0.3, 0.3, 0.015), 0xD8DCD8)],
            Kind::Fence => {
                let mut all: Vec<_> = [-0.35, 0.3].map(|y| (v(0.0, y, 0.0), v(0.95, 0.04, 0.03), 0x7A6248)).to_vec();
                all.extend((0..7).map(|i| (v(-0.84 + 0.28 * i as f32, 0.0, 0.03), v(0.06, 0.55, 0.012), 0x8F7657)));
                all
            }
            Kind::Tree => vec![
                (v(0.0, 0.0, 0.0), v(0.11, 2.1, 0.11), 0x5C4A3A),
                (v(0.0, 2.3, 0.0), v(1.2, 0.9, 1.2), 0x4F7A3C),
                (v(0.2, 3.4, -0.1), v(0.8, 0.6, 0.8), 0x5B8846),
            ],
        }
    }
}

/// A vehicle, or a running person, for one frame.
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub plan: Plan,
    /// Bottom and top of the mover, in world metres.
    pub height: [f32; 2],
    pub velocity: Vec2,
    pub mass: f32,
    pub person: bool,
    /// Where the driver pushes, which topples light things at any speed; zero for nowhere.
    pub pushing: Vec2,
}
impl Mover {
    pub fn vehicle(facts: &Facts, at: Vec3, yaw: f32, velocity: Vec2, pushing: Vec2) -> Mover {
        Mover { plan: facts.plan(at, yaw), height: [at.y, at.y + facts.size.y], velocity, mass: facts.mass, person: false, pushing }
    }
    fn overlaps_height(&self, bottom: f32, top: f32) -> bool {
        self.height[0] < top && self.height[1] > bottom
    }
    /// The ground it covers until its next move, and a little more.
    fn swept(&self, dt: f32) -> Plan {
        let (centre, side, ahead, half) = self.plan;
        let go = self.velocity * dt;
        let grow = Vec2::new(go.dot(side).abs(), go.dot(ahead).abs()) / 2.0 + PAD;
        (centre + go / 2.0, side, ahead, half + grow)
    }
}

/// What breaking something does to who hit it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cost {
    /// m/s, against the way it goes.
    pub speed: f32,
    /// As the speed of a crash that dents as much.
    pub dent: f32,
    /// Off the car's health.
    pub damage: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// Index into [`Street::props`], or the key of a loose piece.
    pub prop: usize,
    pub kind: Kind,
    pub at: Vec3,
    /// From the vehicle to the thing.
    pub way: Vec2,
    pub speed: f32,
    pub cost: Cost,
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub kind: Kind,
    pub at: Vec3,
    pub yaw: f32,
    pub broken: bool,
}
impl Prop {
    fn plan(&self) -> Plan {
        (Vec2::new(self.at.x, self.at.z), left(self.yaw), forward(self.yaw), self.kind.traits().foot)
    }
    /// Its box while it stands, for things that are not in the city's own solids.
    pub fn solid(&self) -> Obb {
        let t = self.kind.traits();
        let height = t.piece.y + t.lift;
        Obb::new(self.at + Vec3::Y * height / 2.0, Vec3::new(t.foot.x * 2.0, height, t.foot.y * 2.0), self.yaw, 0.0, Solid::Solid)
    }
}

/// A part that flew off. It moves as a box until it rests.
#[derive(Clone, Debug)]
pub struct Piece {
    pub kind: Kind,
    pub at: Vec3,
    pub turn: Quat,
    velocity: Vec3,
    spin: Vec3,
    half: Vec3,
    mass: f32,
    awake: f32,
    calm: f32,
    pub resting: bool,
    home: Vec3,
    bumped: f32,
}

/// A thing that is broken now.
#[derive(Clone, Debug)]
pub struct Broken {
    pub prop: usize,
    pub piece: Option<Piece>,
    age: f32,
    unseen: f32,
    /// Seconds of water left.
    pub jet: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Change {
    /// The piece lies still: a new solid.
    Rests(usize, Obb),
    /// The piece moves again: take the solid away.
    Moves(usize),
    /// The thing stands again.
    Stands(usize),
}

#[derive(Clone, Default)]
pub struct Street {
    pub props: Vec<Prop>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    pub broken: Vec<Broken>,
}

fn cell(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

impl Street {
    /// Everything in the city that can break. The bigger trees and the signal poles stay for ever.
    pub fn from_city(city: &City) -> Street {
        let mut street = Street::default();
        for tile in &city.tiles {
            for l in &tile.lamps {
                street.add(Kind::Lamp, Vec3::new(l.x, 0.0, l.z), (l.bulb[0] - l.x).atan2(l.bulb[2] - l.z));
            }
            for t in tile.trees.iter().filter(|t| t.scale < 2.0) {
                street.add(Kind::Tree, Vec3::new(t.x, 0.0, t.z), t.yaw);
            }
            for p in &tile.props {
                let kind = match p.kind.as_str() {
                    "hydrant" => Kind::Hydrant,
                    "bin" => Kind::Bin,
                    "bench" => Kind::Bench,
                    "sign" => Kind::Sign,
                    "fence" => Kind::Fence,
                    _ => continue,
                };
                street.add(kind, Vec3::new(p.x, p.y, p.z), p.yaw);
            }
        }
        street
    }

    pub fn add(&mut self, kind: Kind, at: Vec3, yaw: f32) -> usize {
        self.cells.entry(cell(Vec2::new(at.x, at.z))).or_default().push(self.props.len() as u32);
        self.props.push(Prop { kind, at, yaw, broken: false });
        self.props.len() - 1
    }

    /// Standing things within `reach`.
    pub fn near(&self, p: Vec2, reach: f32) -> impl Iterator<Item = usize> + '_ {
        let ((x0, z0), (x1, z1)) = (cell(p - reach), cell(p + reach));
        (z0..=z1)
            .flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
            .filter_map(|c| self.cells.get(&c))
            .flatten()
            .map(|i| *i as usize)
            .filter(move |i| !self.props[*i].broken && Vec2::new(self.props[*i].at.x, self.props[*i].at.z).distance(p) <= reach)
    }

    /// What `mover` breaks before its next move. Call it before core moves things, so that the solid is gone in time.
    pub fn hits(&self, mover: &Mover, dt: f32) -> Vec<Hit> {
        let speed = mover.velocity.length();
        if speed < 0.05 && mover.pushing == Vec2::ZERO {
            return Vec::new();
        }
        let swept = mover.swept(dt);
        let reach = swept.3.length() + 1.0;
        self.near(swept.0, reach)
            .filter_map(|i| {
                let prop = &self.props[i];
                let traits = prop.kind.traits();
                if !mover.overlaps_height(prop.at.y, prop.at.y + traits.piece.y + traits.lift) {
                    return None;
                }
                let contact = collide::rects(swept, prop.plan())?;
                let way = -contact.normal;
                let into = mover.velocity.dot(way).max(0.5 * speed);
                let knock = if mover.person { traits.person } else { traits.knock };
                let pushed = mover.pushing.dot(way) > 0.5 && speed < 2.0 && traits.mass <= 60.0 && !mover.person;
                if into < knock && !pushed {
                    return None;
                }
                let hit = into.max(if pushed { traits.knock } else { 0.0 });
                Some(Hit { prop: i, kind: prop.kind, at: prop.at, way, speed: hit, cost: traits.cost(hit, mover.mass) })
            })
            .collect()
    }

    /// Breaks it. `way` and `speed` are those of the hit.
    pub fn smash(&mut self, prop: usize, way: Vec2, speed: f32) {
        let p = &mut self.props[prop];
        if p.broken {
            return;
        }
        p.broken = true;
        // When too many lie about, the next ones just go.
        let room = self.broken.iter().filter(|b| b.piece.is_some()).count() < MAX_PIECES;
        let piece = room.then(|| Piece::launch(p, way.normalize_or(Vec2::Y), speed, chance(prop as u32, 1) - 0.5));
        let jets = self.broken.iter().filter(|b| b.jet > 0.0).count();
        let jet = if p.kind == Kind::Hydrant && jets < MAX_JETS { 20.0 + 10.0 * chance(prop as u32, 2) } else { 0.0 };
        self.broken.push(Broken { prop, piece, age: 0.0, unseen: 0.0, jet });
    }

    /// Loose pieces a mover runs into: they are pushed on, and it feels a little of it.
    pub fn bump(&mut self, mover: &Mover, dt: f32, changes: &mut Vec<Change>) -> Vec<Hit> {
        let speed = mover.velocity.length();
        let mut hits = Vec::new();
        if speed < 0.6 {
            return hits;
        }
        let swept = mover.swept(dt);
        for b in &mut self.broken {
            let Some(piece) = &mut b.piece else { continue };
            let p = Vec2::new(piece.at.x, piece.at.z);
            if piece.bumped > 0.0 || p.distance(swept.0) > swept.3.length() + piece.half.length() {
                continue;
            }
            let (solid, plan) = piece.lying();
            if !mover.overlaps_height(solid.bottom(), solid.top()) {
                continue;
            }
            let Some(contact) = collide::rects(swept, plan) else { continue };
            let way = -contact.normal;
            let into = mover.velocity.dot(way);
            // Slow walkers and feather-light touches leave it as an obstacle.
            if into < 0.6 || mover.person && piece.mass > 40.0 {
                continue;
            }
            let share = piece.mass / (piece.mass + mover.mass);
            let jolt = into * share;
            let onward = (into + 2.0).min(into * (1.0 - share) * 1.2);
            piece.velocity += Vec3::new(way.x, 0.25, way.y) * onward;
            piece.spin += Vec3::new(way.y, 0.3, -way.x) * onward * 0.6;
            piece.bumped = 0.6;
            if std::mem::take(&mut piece.resting) {
                changes.push(Change::Moves(b.prop));
            }
            (piece.awake, piece.calm) = (0.0, 0.0);
            let damage = (into * 0.0025 * (piece.mass / 150.0).min(1.0)).min(0.03);
            let cost = Cost { speed: jolt.min(1.5), dent: into * 0.04, damage };
            hits.push(Hit { prop: b.prop, kind: piece.kind, at: piece.at, way, speed: into, cost });
        }
        hits
    }

    /// Moves pieces, and lets things stand again that nobody `seen` for a while, away from `player`. Where a car stands (`taken`)
    /// nothing becomes solid before it is gone.
    pub fn step(
        &mut self,
        world: &World,
        dt: f32,
        player: Vec3,
        seen: impl Fn(Vec3) -> bool,
        taken: impl Fn(Plan) -> bool,
        changes: &mut Vec<Change>,
    ) {
        for b in &mut self.broken {
            b.age += dt;
            b.jet = (b.jet - dt).max(0.0);
            let mut look = seen(self.props[b.prop].at);
            if let Some(piece) = &mut b.piece {
                look |= seen(piece.at);
                if !piece.resting && piece.step(world, dt) {
                    let (solid, plan) = piece.lying();
                    piece.resting = !taken(plan);
                    if piece.resting {
                        changes.push(Change::Rests(b.prop, solid));
                    }
                }
            }
            b.unseen = if look { 0.0 } else { b.unseen + dt };
        }
        let props = &mut self.props;
        self.broken.retain(|b| {
            let home = props[b.prop].at;
            let gone = b.age > AWAY && b.unseen > UNSEEN && home.distance(player) > FAR && !taken(props[b.prop].plan());
            if gone {
                if b.piece.as_ref().is_some_and(|p| p.resting) {
                    changes.push(Change::Moves(b.prop));
                }
                props[b.prop].broken = false;
                changes.push(Change::Stands(b.prop));
            }
            !gone
        });
    }
}

impl Traits {
    fn cost(&self, speed: f32, mass: f32) -> Cost {
        // The numbers are for a middling car; a truck feels less and a bike more.
        let felt = (1400.0 / mass).clamp(0.25, 1.6);
        let bike = if mass < 500.0 { speed * self.mass / (self.mass + mass) } else { 0.0 };
        Cost {
            speed: (speed * self.loss * felt).min(MAX_LOSS).max(bike.min(speed * 0.8)),
            dent: speed * self.dent * 2.0,
            damage: (speed * self.damage * felt).min(MAX_DAMAGE),
        }
    }
}

impl Piece {
    fn launch(prop: &Prop, way: Vec2, v: f32, side: f32) -> Piece {
        let t = prop.kind.traits();
        let (x, z) = (way.x, way.y);
        let (velocity, spin) = match t.way {
            Way::Snap => {
                let rate = (1.4 + 0.06 * v).clamp(1.0, 3.4);
                let w = Vec3::new(z * rate, side * 0.2, -x * rate);
                // It turns about its foot.
                (Vec3::new(-w.z, 0.0, w.x) * t.piece.y / 2.0, w)
            }
            Way::Pop => {
                let carry = (0.35 * v).min(6.0);
                (Vec3::new(x * carry + 1.4 * side, 4.4 + 0.18 * v, z * carry - 1.1 * side), Vec3::new(5.0, 3.0, -4.0) * side)
            }
            Way::Tumble => {
                let (carry, rate) = ((0.85 * v).min(13.0), (0.9 * v).clamp(2.0, 11.0));
                let up = 1.1 + (0.1 * v).min(3.5);
                (
                    Vec3::new(x * carry - z * side * 1.5, up, z * carry + x * side * 1.5),
                    Vec3::new(z * rate + 2.0 * side, 5.0 * side, -x * rate - 2.0 * side),
                )
            }
        };
        let mass = if prop.kind == Kind::Hydrant { 38.0 } else { t.mass };
        Piece {
            kind: prop.kind,
            at: prop.at + Vec3::Y * (t.lift + t.piece.y / 2.0),
            turn: Quat::from_rotation_y(prop.yaw),
            velocity,
            spin,
            half: t.piece / 2.0,
            mass,
            awake: 0.0,
            calm: 0.0,
            resting: false,
            home: prop.at,
            bumped: 0.6,
        }
    }

    /// True when it has just come to rest.
    fn step(&mut self, world: &World, dt: f32) -> bool {
        let steps = (dt / STEP).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as usize {
            self.tick(world, h);
        }
        self.awake += dt;
        self.bumped = (self.bumped - dt).max(0.0);
        let still = self.velocity.length() < 0.16 && self.spin.length() < 0.5;
        self.calm = if still { self.calm + dt } else { 0.0 };
        if self.calm > 0.7 || self.awake > LONGEST_AWAKE {
            (self.velocity, self.spin, self.resting) = (Vec3::ZERO, Vec3::ZERO, true);
        }
        self.resting
    }

    fn tick(&mut self, world: &World, h: f32) {
        self.velocity.y -= G * h;
        self.velocity *= 1.0 - 0.05 * h;
        self.spin *= 1.0 - 0.6 * h;
        let flat = Vec3::new(self.velocity.x, 0.0, self.velocity.z);
        // Walls throw it back. Its own former place, still a box in the city, does not count.
        let speed = flat.length();
        let from_home = Vec2::new(self.at.x - self.home.x, self.at.z - self.home.z).length();
        if speed > 0.5 && from_home > 1.2 {
            let reach = self.half.min_element().max(0.15);
            if world.sweep(self.at, flat / speed, speed * h + reach, 0.05) < speed * h + reach - 1e-3 {
                (self.velocity.x, self.velocity.z) = (-0.3 * self.velocity.x, -0.3 * self.velocity.z);
            }
        }
        self.at += self.velocity * h;
        self.turn = (Quat::from_scaled_axis(self.spin * h) * self.turn).normalize();
        let axes = Mat3::from_quat(self.turn);
        let s = self.half * self.half;
        let inertia = Vec3::new(s.y + s.z, s.x + s.z, s.x + s.y) * self.mass / 3.0;
        let yields = |v: Vec3| axes * ((axes.transpose() * v) / inertia);
        let mut deepest = 0.0f32;
        for i in 0..8 {
            let sign = |bit: u32| if i >> bit & 1 == 0 { 1.0 } else { -1.0 };
            let r = axes * (self.half * Vec3::new(sign(0), sign(1), sign(2)));
            let p = self.at + r;
            if p.y > 0.6 + self.home.y {
                continue;
            }
            let depth = world.ground(Vec2::new(p.x, p.z), p.y + 0.3, 0.0) - p.y;
            if depth <= 0.0 {
                continue;
            }
            deepest = deepest.max(depth);
            let v = self.velocity + self.spin.cross(r);
            if v.y >= 0.0 {
                continue;
            }
            let bounce = if v.y < -1.0 { 0.25 } else { 0.0 };
            let up = r.cross(Vec3::Y);
            let push = -(1.0 + bounce) * v.y / (1.0 / self.mass + up.dot(yields(up)));
            let slide = Vec3::new(v.x, 0.0, v.z);
            let mut impulse = Vec3::Y * push;
            if let Some(way) = slide.try_normalize() {
                let turn = r.cross(way);
                let stop = slide.length() / (1.0 / self.mass + turn.dot(yields(turn)));
                impulse -= way * stop.min(0.55 * push);
            }
            self.velocity += impulse / self.mass;
            self.spin += yields(r.cross(impulse));
        }
        self.at.y += (deepest - 0.004).max(0.0) * 0.6;
    }

    /// The upright box round it, as a solid and in the plane.
    pub fn lying(&self) -> (Obb, Plan) {
        let axes = Mat3::from_quat(self.turn);
        // Turned along the longest axis that lies flat enough.
        let arms = [axes.x_axis * self.half.x, axes.y_axis * self.half.y, axes.z_axis * self.half.z];
        let longest = arms.into_iter().max_by(|a, b| a.x.hypot(a.z).total_cmp(&b.x.hypot(b.z))).unwrap_or(Vec3::Z);
        let yaw = longest.x.atan2(longest.z);
        let (side, ahead) = (left(yaw), forward(yaw));
        let along = |d: Vec3| arms.iter().map(|a| a.dot(d).abs()).sum::<f32>();
        let half = Vec3::new(along(Vec3::new(side.x, 0.0, side.y)), along(Vec3::Y), along(Vec3::new(ahead.x, 0.0, ahead.y)));
        let solid = Obb::new(self.at, half * 2.0, yaw, 0.0, Solid::Solid);
        (solid, (Vec2::new(self.at.x, self.at.z), side, ahead, Vec2::new(half.x, half.z)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts;

    fn driving(model: &str, z: f32, speed: f32) -> Mover {
        Mover::vehicle(facts::of(model), Vec3::new(0.0, 0.0, z), 0.0, Vec2::new(0.0, speed), Vec2::ZERO)
    }

    #[test]
    fn a_lamp_stands_until_it_is_hit_hard_and_a_truck_hardly_notices() {
        let mut street = Street::default();
        let lamp = street.add(Kind::Lamp, Vec3::new(0.3, 0.0, 10.0), 0.0);
        // Mover uses the footprint centre. Put each nose at the same distance from the post.
        let front = facts::of("mote_hatch").half().z;
        assert!(street.hits(&driving("mote_hatch", 9.5 - front, 3.0), 0.016).is_empty(), "too slow");
        assert!(street.hits(&driving("mote_hatch", 8.0 - front, 15.0), 0.016).is_empty(), "not there yet");
        let hit = street.hits(&driving("mote_hatch", 9.6 - front, 15.0), 0.016)[0];
        assert!(hit.prop == lamp && hit.way.y > 0.9 && hit.cost.speed > 1.5 && hit.cost.speed <= MAX_LOSS, "{hit:?}");
        let truck = facts::of("tolvan_box").half().z;
        assert!(street.hits(&driving("tolvan_box", 9.6 - truck, 15.0), 0.016)[0].cost.speed < hit.cost.speed * 0.6);
        street.smash(lamp, hit.way, hit.speed);
        assert!(street.hits(&driving("mote_hatch", 9.6 - front, 15.0), 0.016).is_empty());

        let mut street = Street::default();
        street.add(Kind::Bin, Vec3::new(0.0, 0.0, 10.0), 0.0);
        let z = 9.6 - front;
        let mut car = driving("mote_hatch", z, 0.0);
        assert!(street.hits(&car, 0.016).is_empty());
        car.pushing = Vec2::NEG_Y;
        assert!(street.hits(&car, 0.016).is_empty(), "backing away");
        car.pushing = Vec2::Y;
        assert_eq!(street.hits(&car, 0.016).len(), 1);
    }

    #[test]
    fn everything_falls_lies_in_the_way_and_comes_back_unseen() {
        let world = World::default();
        for kind in [Kind::Lamp, Kind::Hydrant, Kind::Bin, Kind::Bench, Kind::Sign, Kind::Fence, Kind::Tree] {
            let mut street = Street::default();
            let i = street.add(kind, Vec3::new(3.0, 0.0, 5.0), 0.7);
            street.smash(i, Vec2::Y, 12.0);
            let (mut changes, mut highest) = (Vec::new(), 0.0f32);
            for _ in 0..60 * 15 {
                street.step(&world, 1.0 / 60.0, Vec3::ZERO, |_| true, |_| false, &mut changes);
                highest = highest.max(street.broken[0].piece.as_ref().unwrap().at.y);
            }
            // It lies under a car: no solid until that has gone.
            let mut under = street.clone();
            under.broken[0].piece.as_mut().unwrap().resting = false;
            let mut none = Vec::new();
            for _ in 0..120 {
                under.step(&world, 1.0 / 60.0, Vec3::ZERO, |_| true, |_| true, &mut none);
            }
            assert!(none.is_empty());
            for _ in 0..120 {
                under.step(&world, 1.0 / 60.0, Vec3::ZERO, |_| true, |_| false, &mut none);
            }
            assert!(matches!(none[..], [Change::Rests(..)]), "{kind:?}: {none:?}");
            let piece = street.broken[0].piece.clone().unwrap();
            assert!(piece.resting && matches!(changes[..], [Change::Rests(..)]), "{kind:?}: {changes:?}");
            let (solid, _) = piece.lying();
            assert!(solid.bottom().abs() < 0.08 && highest < 6.0, "{kind:?}: {} {highest}", solid.bottom());
            assert!(kind != Kind::Lamp || solid.top() < 0.5 && piece.at.z > 6.5, "the lamp lies ahead: {piece:?}");
            assert_eq!(street.broken[0].jet > 0.0, kind == Kind::Hydrant);
            // A car pushes the part on and it is no solid any more until it rests again.
            changes.clear();
            let mut car = driving("mote_hatch", 0.0, 8.0);
            car.plan.0 = Vec2::new(piece.at.x, piece.at.z - 2.2 - solid.half.z.max(solid.half.x) * 0.2);
            assert_eq!(street.bump(&car, 0.016, &mut changes).len(), 1, "{kind:?}");
            assert!(matches!(changes[..], [Change::Moves(_)]));
            // In view it never comes back, nor while the player is near.
            street.step(&world, 5.0, Vec3::ZERO, |_| false, |_| false, &mut changes);
            assert!(street.props[i].broken);
            changes.clear();
            street.step(&world, 0.02, Vec3::X * 100.0, |_| false, |_| true, &mut changes);
            assert!(street.props[i].broken && changes.is_empty(), "a car stands there");
            street.step(&world, 0.02, Vec3::X * 100.0, |_| false, |_| false, &mut changes);
            assert!(!street.props[i].broken && matches!(changes.last(), Some(Change::Stands(_))), "{kind:?}: {changes:?}");
        }
    }
}
