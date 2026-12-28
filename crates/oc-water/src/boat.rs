//! A boat: its file, and how it floats, planes, turns, bounces and sinks. Fixed steps of [`STEP`] seconds, as the cars have.

use crate::{
    swim::{Hull, TREAD},
    water::{Plot, Sea, bottom, dry, flat, push_out, smooth, walls},
};
use glam::{Quat, Vec2, Vec3};
use oc_city::collide::{Plan, rects};
use serde::Deserialize;
use std::f32::consts::{PI, TAU};

pub const STEP: f32 = 1.0 / 120.0;
const G: f32 = 9.81;
/// A person aboard weighs this much.
const RIDER: f32 = 78.0;
/// How far the boom swings to each side.
const BOOM: f32 = 0.96;
/// The boat lets nobody off, and nobody aboard, above this speed.
pub const BOARDS: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Drive {
    Outboard,
    Inboard,
    Jet,
    Airprop,
    Sail,
    Oars,
}
impl Drive {
    pub fn has_engine(self) -> bool {
        !matches!(self, Drive::Sail | Drive::Oars)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pose {
    #[default]
    Sit,
    Astride,
    Stand,
    Row,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Seat {
    pub at: Vec3,
    #[serde(default)]
    pub yaw: f32,
    pub pose: Pose,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Solid {
    pub at: Vec3,
    pub half: Vec3,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Part {
    pub name: String,
    #[serde(default)]
    pub pivot: Vec3,
    #[serde(default)]
    pub axis: Vec3,
    pub vertices: Vec<[f32; 8]>,
}

/// `assets/boats/<id>.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub id: String,
    pub name: String,
    /// Width, height, length of the hull.
    pub size: Vec3,
    pub waterline: f32,
    pub mass: f32,
    pub drive: Drive,
    pub top_speed: f32,
    pub reverse: f32,
    pub accel_time: f32,
    pub turn_rate: f32,
    #[serde(default)]
    pub plane_speed: Option<f32>,
    pub draught: f32,
    pub thrust: Vec3,
    pub deck: Vec<Vec2>,
    pub deck_y: f32,
    pub seats: Vec<Seat>,
    pub board: Vec<Vec3>,
    /// Feet on the way over the deck, from where one comes aboard to beside the helm. Boats too small to walk about on have none.
    #[serde(default)]
    pub walk: Vec<Vec3>,
    /// x, z, y of each float point.
    pub hull: Vec<Vec3>,
    pub solids: Vec<Solid>,
    pub parts: Vec<Part>,
    /// Worked out in [`Model::read`].
    #[serde(skip)]
    floats: Floats,
    /// What the driver holds: the part and the point on it, the leftmost first.
    #[serde(skip)]
    grips: Vec<(usize, Vec3)>,
}

/// How the hull answers to the water.
#[derive(Clone, Debug, Default)]
struct Floats {
    points: Vec<Vec3>,
    /// Lift of one point per metre under water, as an acceleration of the whole boat.
    lift: f32,
    /// The middle of the lift at rest, ahead and to the side.
    middle: Vec2,
    /// Squared radii of gyration: pitch, roll, yaw.
    pitch: f32,
    roll: f32,
    yaw: f32,
    /// Turning lift per radian.
    pitch_stiff: f32,
    roll_stiff: f32,
}

impl Model {
    pub fn read(text: &str) -> Result<Model, String> {
        let mut m: Model = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let bad = |what: &str| Err(format!("{}: {what}", m.id));
        if m.seats.is_empty() || m.seats.len() > 4 {
            return bad("needs one to four seats");
        }
        if m.hull.len() < 4 || m.deck.len() < 3 || m.board.is_empty() || m.parts.is_empty() {
            return bad("needs a hull, a deck, a place to board and parts");
        }
        if [m.mass, m.top_speed, m.accel_time, m.turn_rate, m.size.x, m.size.y, m.size.z].iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return bad("mass, speeds, times and sizes must be above 0");
        }
        if m.parts
            .iter()
            .any(|p| p.vertices.is_empty() || !p.vertices.len().is_multiple_of(3) || p.vertices.iter().flatten().any(|v| !v.is_finite()))
        {
            return bad("a part is not made of whole triangles");
        }
        m.floats = Floats::of(&m);
        m.grips = grips(&m);
        mark_helm(&mut m);
        Ok(m)
    }

    pub fn half(&self) -> Vec3 {
        self.size / 2.0
    }
    /// How far the hull reaches over the water, and under it.
    pub fn top(&self) -> f32 {
        (self.size.y - self.waterline).max(0.3)
    }
    /// Where the side lamps, red to the left and green to the right, the white one over the stern and the lantern of the bow sit: on the
    /// hull's outside, as the vertices say.
    pub fn lanterns(&self) -> [Vec3; 4] {
        let (half, no_part) = (self.half(), Vec::new());
        let hull = self.part("hull").map_or(&no_part, |p| &p.vertices);
        let within = |from: f32, to: f32| {
            hull.iter().map(|v| Vec3::new(v[0], v[1], v[2])).filter(move |p| p.z >= from * half.z && p.z <= to * half.z)
        };
        let side = |way: f32| {
            let out = within(0.15, 0.6).map(|p| p.x * way).fold(0.2, f32::max);
            // The highest of those that stick out about as far.
            let rim = within(0.15, 0.6).filter(|p| p.x * way > out - 0.08).max_by(|a, b| a.y.total_cmp(&b.y));
            rim.map_or(Vec3::new(out * way, self.top(), half.z * 0.4), |p| Vec3::new(out * way, p.y, p.z))
        };
        let end = |from: f32, to: f32, way: f32| {
            let tip = within(from, to).map(|p| p.z * way).fold(half.z * 0.8, f32::max);
            let top = within(from, to).filter(|p| p.z * way > tip - 0.35).max_by(|a, b| a.y.total_cmp(&b.y));
            top.map_or(Vec3::new(0.0, self.top(), tip * way), |p| p.with_x(0.0))
        };
        [side(1.0), side(-1.0), end(-1.2, -0.6, -1.0), end(0.6, 1.2, 1.0)]
    }
    pub fn part(&self, name: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.name == name)
    }
    /// Where the column of the wheel or the bar ends, or the foot of the stick.
    pub fn hub(&self) -> Option<Vec3> {
        let own = self.part("handlebar").map(|p| p.pivot);
        own.or_else(|| WHEELS.iter().find(|w| w.0 == self.id).map(|w| w.1))
    }
}

/// The corners of what the skipper holds have texture coordinates from here on. The skins repeat, so it looks the same, and the shader
/// knows it apart: whoever looks out of the boat does not see it, but the one that core draws for them, `wants::OwnHelm`.
pub const APART: f32 = 1.5;

/// Marks the wheel, the bar, the stick or the sloop's tiller.
fn mark_helm(m: &mut Model) {
    let wheel = WHEELS.iter().find(|w| w.0 == m.id).map(|w| (w.1, w.3 + 0.06));
    let tiller = m.drive == Drive::Sail;
    for part in &mut m.parts {
        for t in part.vertices.chunks_exact_mut(3) {
            let own = match part.name.as_str() {
                "handlebar" => true,
                "hull" => wheel.is_some_and(|(hub, r)| t.iter().all(|v| hub.distance(Vec3::new(v[0], v[1], v[2])) < r)),
                // Over the blade, and ahead of its aft edge.
                "rudder" => tiller && t.iter().all(|v| v[1] > 0.9 && v[2] > -4.51),
                _ => false,
            };
            if own {
                t.iter_mut().for_each(|v| v[6] += 2.0);
            }
        }
    }
}

/// Wheels that are drawn as a part of the hull and do not turn: the boat, the hub, the column's way to the driver, the radius.
const WHEELS: [(&str, Vec3, Vec3, f32); 4] = [
    ("harbour_rib", Vec3::new(0.0, 1.06, 0.12), Vec3::new(0.0, 0.6, -0.8), 0.17),
    ("harbour_patrol", Vec3::new(-0.4, 1.22, 1.05), Vec3::new(0.0, 0.37, -0.93), 0.20),
    ("cormorant_trawler", Vec3::new(0.0, 1.78, 2.38), Vec3::NEG_Z, 0.27),
    ("heron_cruiser", Vec3::new(-0.55, 1.6, 0.16), Vec3::new(0.0, 0.41, -0.91), 0.21),
];

/// The ends of the oars, the rim of the wheel, the bar or the stick.
fn grips(m: &Model) -> Vec<(usize, Vec3)> {
    // The middle of the vertices that lie farthest along `way`.
    let end = |i: usize, way: Vec3| {
        let points: Vec<Vec3> = m.parts[i].vertices.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect();
        let far = points.iter().map(|p| p.dot(way)).fold(f32::MIN, f32::max);
        let near: Vec<Vec3> = points.into_iter().filter(|p| p.dot(way) > far - 0.06).collect();
        (i, near.iter().sum::<Vec3>() / near.len() as f32)
    };
    let mut out = Vec::new();
    for (i, part) in m.parts.iter().enumerate() {
        match part.name.as_str() {
            "oar_left" => out.push(end(i, Vec3::NEG_X)),
            "oar_right" => out.push(end(i, Vec3::X)),
            // A stick turns about the side axis and is held at its top.
            "handlebar" if part.axis.x.abs() > 0.7 => out.push(end(i, Vec3::Y)),
            "handlebar" => out.extend([end(i, Vec3::X), end(i, Vec3::NEG_X)]),
            _ => {}
        }
    }
    let hull = m.parts.iter().position(|p| p.name == "hull");
    if let (Some(hull), Some((_, hub, way, r))) = (hull, WHEELS.iter().find(|w| w.0 == m.id)) {
        // At ten to two.
        let up = way.cross(Vec3::X).normalize() * way.cross(Vec3::X).y.signum();
        out.extend([1.0, -1.0].map(|side| (hull, *hub + (Vec3::X * side * 0.87 + up * 0.5) * *r)));
    }
    out.sort_by(|a, b| b.1.x.total_cmp(&a.1.x));
    out
}

impl Floats {
    fn of(m: &Model) -> Floats {
        let points: Vec<Vec3> = m.hull.iter().map(|h| Vec3::new(h.x, h.z, h.y)).collect();
        let n = points.len() as f32;
        let deep: f32 = points.iter().map(|p| (-p.y).max(0.0)).sum();
        // The points' lift at rest carries the boat, whatever the file says: it floats at its waterline.
        let deep = if deep > 0.03 * n { deep } else { 0.15 * n };
        let lift = G / deep;
        let middle = points.iter().map(|p| Vec2::new(p.x, p.z) * (-p.y).max(0.0)).sum::<Vec2>() / deep;
        let (pitch, roll) = (m.size.z * m.size.z / 11.0, m.size.x * m.size.x / 8.0);
        let spread = |f: fn(Vec3) -> f32, c: f32| points.iter().map(|p| (f(*p) - c).powi(2)).sum::<f32>();
        Floats {
            lift,
            middle,
            pitch,
            roll,
            yaw: (m.size.z * m.size.z + m.size.x * m.size.x) / 12.0,
            pitch_stiff: lift * spread(|p| p.z, middle.y) / pitch,
            roll_stiff: lift * spread(|p| p.x, middle.x) / roll,
            points,
        }
    }
}

/// The controls, the same signs as the contract's pedals: 1 ahead, 1 left.
#[derive(Clone, Copy, Debug, Default)]
pub struct Helm {
    pub drive: f32,
    pub steer: f32,
    pub brake: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// Ran into something with this speed.
    Hit {
        speed: f32,
        at: Vec3,
    },
    /// Came down hard on the water.
    Slap {
        at: Vec3,
        size: f32,
    },
    Leaks,
    Sunk,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Boat {
    /// The hull's middle at its waterline.
    pub at: Vec3,
    pub yaw: f32,
    /// Bow up, and left side up.
    pub pitch: f32,
    pub roll: f32,
    pub velocity: Vec3,
    pub turn: f32,
    pub(crate) tip: Vec2,
    /// What the engine and the rudder really do; they follow the hands.
    pub throttle: f32,
    pub helm: f32,
    /// 1 whole, 0 wrecked.
    pub shape: f32,
    /// Water inside, 0 to 1.
    pub flood: f32,
    pub sunk: bool,
    /// How much of the sail is out in the wind, 0 to 1, and the boom's angle to the side.
    pub sheet: f32,
    pub boom: f32,
    /// Turns of the propeller and strokes of the oars, 0 to 1 and round again.
    pub spin: f32,
    pub oars: f32,
    /// How much of the hull is wet, and how much of it touches the ground.
    pub wet: f32,
    pub aground: f32,
    /// Lies at its line or anchor here.
    pub tied: Option<(Vec2, f32)>,
    pub(crate) dry: f32,
}

pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
pub fn left(yaw: f32) -> Vec2 {
    Vec2::new(yaw.cos(), -yaw.sin())
}
pub fn turn_to(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// How well a sail pulls when the wind comes from this angle off the bow: nothing straight into it, best from the side.
pub fn sail_pull(angle: f32) -> f32 {
    let a = angle.abs().to_degrees();
    let up = smooth(28.0, 62.0, a);
    up * (1.0 - 0.1 * smooth(120.0, 180.0, a))
}

/// How a hull turns at a speed (1 is the model's top speed) with the engine at `throttle`.
fn steers(drive: Drive, part: f32, throttle: f32) -> f32 {
    let u = part * 2.0;
    let flow = 2.0 * u / (1.0 + u * u);
    match drive {
        // The propeller or the jet itself is turned, so it also works at a stand, but little without power.
        Drive::Outboard => flow * 0.85 + 0.35 * throttle * (1.0 - part.abs()).max(0.0),
        Drive::Jet => flow * (0.22 + 0.78 * throttle.abs()) + 0.4 * throttle * (1.0 - part.abs()).max(0.0),
        // The rudders stand in the propeller's wind.
        Drive::Airprop => 0.9 * throttle.max(0.0) + 0.12 * flow,
        Drive::Inboard => flow + 0.15 * throttle * (1.0 - part.abs()).max(0.0),
        Drive::Sail => flow,
        Drive::Oars => 0.9,
    }
}

/// How fast sliding sideways ends.
fn grip(drive: Drive) -> f32 {
    match drive {
        Drive::Airprop => 0.42,
        Drive::Jet => 1.7,
        Drive::Outboard => 2.0,
        Drive::Inboard | Drive::Oars => 2.4,
        Drive::Sail => 3.4,
    }
}

impl Boat {
    pub fn new(at: Vec2, yaw: f32, sea: &Sea) -> Boat {
        let y = sea.surface(at).map_or(bottom(at), |s| s.height);
        Boat { at: Vec3::new(at.x, y, at.y), yaw, shape: 1.0, sheet: 0.8, ..Default::default() }
    }

    pub fn turned(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch) * Quat::from_rotation_z(self.roll)
    }
    /// From the boat's frame into the world.
    pub fn place(&self, p: Vec3) -> Vec3 {
        self.at + self.turned() * p
    }
    pub fn speed(&self) -> f32 {
        flat(self.velocity).dot(ahead(self.yaw))
    }

    /// The hull from above, a long box and a narrow one for the bow.
    pub fn plans(&self, m: &Model) -> [Plan; 2] {
        let (f, s, half) = (ahead(self.yaw), left(self.yaw), m.half());
        let c = flat(self.at);
        [
            (c - f * half.z * 0.22, s, f, Vec2::new(half.x * 0.96, half.z * 0.76)),
            (c + f * half.z * 0.75, s, f, Vec2::new(half.x * 0.48, half.z * 0.23)),
        ]
    }

    pub fn hull(&self, m: &Model) -> Hull {
        let half = Vec2::new(m.half().x * 0.94, m.half().z * 0.92);
        Hull {
            at: flat(self.at),
            side: left(self.yaw),
            ahead: ahead(self.yaw),
            half,
            low: self.at.y - m.waterline.min(m.draught),
            high: self.at.y + m.top(),
            velocity: flat(self.velocity),
        }
    }

    /// One step of [`STEP`]. `riders` says which seats are taken.
    pub fn step(&mut self, m: &Model, helm: &Helm, riders: [bool; 4], sea: &Sea, news: &mut Vec<News>) {
        let dt = STEP;
        self.controls(m, helm, dt);
        self.float(m, riders, sea, news, dt);
        self.drive(m, helm, sea, dt);
        self.at += self.velocity * dt;
        self.yaw = (self.yaw + self.turn * dt + PI).rem_euclid(TAU) - PI;
        for (a, b) in walls(flat(self.at), m.size.z, self.at.y - m.draught * 0.7, self.at.y + m.top() * 0.8) {
            self.against(m, (a, b), news);
        }
        self.leak(news, dt);
    }

    fn controls(&mut self, m: &Model, helm: &Helm, dt: f32) {
        let alive = self.shape > 0.0 && self.flood < 0.75;
        let want = if alive { helm.drive.clamp(-1.0, 1.0) } else { 0.0 };
        if m.drive == Drive::Sail {
            // The hand is on the sheet: ahead takes it in, back lets it out. It stays where it is left.
            // At its line or anchor the sail comes down by itself.
            let want = if self.tied.is_some() { -0.6 } else { want };
            self.sheet = (self.sheet + want * 0.7 * dt).clamp(0.0, 1.0);
            self.throttle = want;
        } else {
            self.throttle += (want - self.throttle).clamp(-2.6 * dt, 2.6 * dt);
        }
        let steer = helm.steer.clamp(-1.0, 1.0);
        self.helm += (steer - self.helm).clamp(-3.2 * dt, 3.2 * dt);
        if m.drive.has_engine() && self.tied.is_none() {
            // Nobody rows here; the radar goes round by this.
            self.oars = (self.oars + 0.4 * dt).fract();
        }
        let turns = if m.drive == Drive::Airprop { 9.0 } else { 6.0 };
        self.spin = (self.spin + (self.throttle * turns + if self.throttle > 0.02 { 1.5 } else { 0.0 }) * dt).rem_euclid(1.0);
        let pull = self.throttle.abs().max(self.helm.abs() * 0.7);
        if m.drive == Drive::Oars && pull > 0.05 {
            let way = if self.throttle < -0.05 { -1.0 } else { 1.0 };
            self.oars = (self.oars + way * (0.35 + 0.25 * pull) * dt).rem_euclid(1.0);
        }
    }

    /// Up, down, pitch and roll: each float point carries what it has under water.
    fn float(&mut self, m: &Model, riders: [bool; 4], sea: &Sea, news: &mut Vec<News>, dt: f32) {
        let f = &m.floats;
        let n = f.points.len() as f32;
        let (fwd, side) = (ahead(self.yaw), left(self.yaw));
        let (sp, sr) = (self.pitch.sin(), self.roll.sin());
        let damp = (f.lift * n).sqrt() / n;
        let holds = 1.0 - self.flood;
        let (mut heave, mut tip) = (-G, Vec2::ZERO);
        let (mut wet, mut ground, mut clear) = (0.0f32, 0.0f32, f32::MAX);
        for p in &f.points {
            let q = flat(self.at) + side * p.x + fwd * p.z;
            let y = self.at.y + p.y + p.z * sp + p.x * sr;
            let speed = self.velocity.y + p.z * self.tip.x + p.x * self.tip.y;
            let arm = Vec2::new(p.z - f.middle.y, p.x - f.middle.x);
            let mut push = 0.0;
            let ground_here = bottom(q);
            if let Some(s) = sea.surface_over(q, ground_here) {
                let deep = s.height - y;
                clear = clear.min(-deep);
                if deep > 0.0 {
                    wet += 1.0;
                    push += f.lift * holds * deep.min(m.size.y) - damp * (speed - s.rise);
                }
            }
            let bed = ground_here - y;
            if bed > 0.0 {
                ground += 1.0;
                push += (90.0 * bed - 9.0 * speed).max(0.0) / n * 2.0;
            }
            heave += push;
            tip += Vec2::new(arm.x / f.pitch, arm.y / f.roll) * push;
        }
        (self.wet, self.aground) = (wet / n, ground / n);

        // People aboard, each at their seat.
        for (seat, _) in m.seats.iter().zip(riders).filter(|(_, r)| *r) {
            let pull = G * RIDER / m.mass;
            heave -= pull;
            // They sit still but lean against it.
            tip -= Vec2::new((seat.at.z - f.middle.y) / f.pitch, (seat.at.x - f.middle.x) / f.roll) * pull * 0.45;
        }

        // Speed lifts a planing hull, first the bow; turns lean it.
        let v = self.speed();
        let (mut lean, mut trim) = (0.0, 0.0);
        if let Some(plane) = m.plane_speed.filter(|p| *p > 0.0) {
            let s = smooth(0.7, 1.35, v / plane);
            heave += 0.42 * G * s * self.wet;
            let hump = smooth(0.25, 0.8, v / plane) * (1.0 - 0.65 * smooth(0.9, 1.8, v / plane));
            trim = 0.11 * hump * (0.4 + 0.6 * self.throttle.max(0.0));
            lean = (-self.turn * v * 0.028).clamp(-0.36, 0.36);
        } else if m.drive != Drive::Sail {
            // A heavy hull leans out of the turn a little.
            lean = (self.turn * v * 0.012).clamp(-0.09, 0.09);
        }
        if m.drive == Drive::Sail {
            let wind = (sea.wind - flat(self.velocity)).dot(side);
            // The wind from the right presses the boat over to the left: its left side goes down.
            lean -= (wind * wind.abs() * 0.0045 * self.sheet).clamp(-0.42, 0.42) * (1.0 - 0.5 * self.boom.abs().min(1.0));
        }
        tip += Vec2::new(f.pitch_stiff * trim, f.roll_stiff * lean) * holds * self.wet;

        self.velocity.y += heave * dt;
        self.tip += tip * dt;
        if self.wet == 0.0 && self.aground == 0.0 {
            self.dry += dt;
        } else {
            if self.dry > 0.18 && self.velocity.y < -1.0 {
                let size = (-self.velocity.y / 5.0).clamp(0.3, 1.5);
                news.push(News::Slap { at: self.at + Vec3::new(fwd.x, 0.0, fwd.y) * m.half().z * 0.5, size });
            }
            self.dry = 0.0;
        }
        if self.flood >= 1.0 {
            self.velocity.y = self.velocity.y.max(-1.1);
        }
        self.pitch = (self.pitch + self.tip.x * dt).clamp(-0.9, 0.9);
        self.roll = (self.roll + self.tip.y * dt).clamp(-0.9, 0.9);
        self.tip *= (-0.8 * dt).exp();
    }

    /// Ahead, sideways and round.
    fn drive(&mut self, m: &Model, helm: &Helm, sea: &Sea, dt: f32) {
        let (fwd, side) = (ahead(self.yaw), left(self.yaw));
        let mut v = flat(self.velocity);
        let (mut along, mut across) = (v.dot(fwd), v.dot(side));
        let wet = self.wet.min(0.4) / 0.4;
        let mut push = 0.0;
        match m.drive {
            Drive::Sail => {
                // There is always a breeze to sail by.
                let wind = sea.wind.normalize_or(Vec2::new(0.6, 0.8)) * sea.wind.length().max(4.0) - v * 0.35;
                let from = -wind;
                let angle = from.dot(side).atan2(from.dot(fwd));
                let set = smooth(0.35, 1.9, angle.abs()) * 0.7;
                // The boom swings to the side away from the wind; a loose sheet lets it out until the sail only flaps.
                let goal = -angle.signum() * (set + 0.12 + (1.0 - self.sheet) * 0.4).min(BOOM);
                self.boom += (goal - self.boom) * (1.0 - (-2.5 * dt).exp());
                // A light wind already moves a hull well, and no wind drives it much over its own wave.
                let blows = (wind.length() / 5.5).sqrt().min(1.0);
                push = m.top_speed * sail_pull(angle) * blows * self.sheet;
                // Into the wind, and to a berth, one paddles.
                push = if helm.drive < 0.0 && self.sheet < 0.05 { -m.reverse.max(0.6) * 0.7 } else { push.max(0.9 * helm.drive.max(0.0)) };
                // The keel does not hold everything.
                across += wind.dot(side) * 0.05 * self.sheet * dt;
            }
            Drive::Oars => {
                // Each stroke pulls, then the oars go back through the air.
                let pulse = 1.0 + 0.8 * (self.oars * TAU).sin();
                push = pulse * if self.throttle > 0.0 { self.throttle * m.top_speed } else { self.throttle * m.reverse.max(0.5) };
            }
            _ => push += if self.throttle > 0.0 { self.throttle * m.top_speed } else { self.throttle * m.reverse },
        }
        if self.shape < 0.35 && m.drive.has_engine() {
            push *= 0.55;
        }
        let power = (1.0 - 0.6 * self.aground) * (1.0 - self.flood) * if m.drive == Drive::Airprop { 1.0 } else { wet };
        // Hull drag alone gives the exponential run-up the file describes.
        let drag = if push == 0.0 { 0.75 } else { 1.0 } * wet / m.accel_time;
        along += (push * power / m.accel_time - along * drag) * dt;
        if helm.brake {
            along -= along * 0.7 * wet * dt;
        }
        across -= across * grip(m.drive) * wet * dt;
        let rub = (-(3.0 * self.aground + 2.5 * self.flood) * dt).exp();
        (along, across) = (along * rub, across * rub);
        v = fwd * along + side * across;

        // Waves push down their slopes, a little.
        if let Some(s) = sea.surface(flat(self.at)) {
            v -= s.slope * (G * 0.35 * wet * dt);
        }

        let part = along / m.top_speed;
        let answer = steers(m.drive, part, self.throttle) * wet.max(if m.drive == Drive::Airprop { 0.6 } else { 0.0 });
        let goal = self.helm * m.turn_rate * answer * (1.0 - 0.7 * self.aground);
        let quick = 3.4 / (0.7 + m.size.z * 0.13);
        self.turn += (goal - self.turn) * (1.0 - (-quick * dt).exp());

        if let Some((place, yaw)) = self.tied {
            // Lines and fenders: a soft pull back.
            let gap = (place - flat(self.at)).clamp_length_max(1.5);
            v += (gap * 2.2 - v * 2.4) * dt;
            self.turn += (turn_to(self.yaw, yaw) * 1.6 - self.turn * 2.2) * dt;
        }
        (self.velocity.x, self.velocity.z) = (v.x, v.y);
        // Nobody sails off the map: a current turns them back.
        let far = crate::water::FAR;
        if self.at.x > far.x {
            self.velocity.x -= (self.at.x - far.x) * 0.5 * dt;
        }
        if self.at.z.abs() > far.y {
            self.velocity.z -= (self.at.z.abs() - far.y) * self.at.z.signum() * 0.5 * dt;
        }
    }

    fn leak(&mut self, news: &mut Vec<News>, dt: f32) {
        if self.shape < 0.35 && self.wet > 0.0 {
            let before = self.flood;
            self.flood = (self.flood + (0.35 - self.shape) / 0.35 / 16.0 * dt).min(1.0);
            if before == 0.0 && self.flood > 0.0 {
                news.push(News::Leaks);
            }
            if before < 1.0 && self.flood >= 1.0 {
                self.sunk = true;
                news.push(News::Sunk);
            }
        } else if !self.sunk {
            self.flood = (self.flood - dt / 40.0).max(0.0);
        }
    }

    /// Takes damage from a blow of `speed` metres a second, or from shots (`speed` made up by the caller).
    pub fn harm(&mut self, speed: f32) {
        self.shape = (self.shape - ((speed - 3.0).max(0.0) / 14.0).powf(1.25)).max(0.0);
    }

    fn against(&mut self, m: &Model, (a, b): Plot, news: &mut Vec<News>) {
        let wall: Plan = ((a + b) / 2.0, Vec2::X, Vec2::Y, (b - a) / 2.0);
        for plan in self.plans(m) {
            let Some(c) = rects(plan, wall) else { continue };
            self.at += Vec3::new(c.normal.x, 0.0, c.normal.y) * c.depth;
            let hit = self.bounce(m, c.normal, c.point, Vec2::ZERO, 0.0);
            self.felt(hit, c.point, news);
        }
    }

    fn felt(&mut self, speed: f32, at: Vec2, news: &mut Vec<News>) {
        if speed > 1.2 {
            self.harm(speed);
            news.push(News::Hit { speed, at: Vec3::new(at.x, self.at.y + 0.3, at.y) });
        }
    }

    /// How the hull moves at a point.
    fn moves_at(&self, p: Vec2) -> Vec2 {
        let r = p - flat(self.at);
        flat(self.velocity) + Vec2::new(r.y, -r.x) * self.turn
    }

    /// Turns the movement into an obstacle round. `share` is the obstacle's inverse mass over the boat's. Returns the speed of
    /// the blow.
    fn bounce(&mut self, m: &Model, normal: Vec2, at: Vec2, other: Vec2, share: f32) -> f32 {
        let into = (self.moves_at(at) - other).dot(normal);
        if into >= 0.0 {
            return 0.0;
        }
        let r = at - flat(self.at);
        let lever = normal.dot(Vec2::new(r.y, -r.x));
        let spring = if into < -1.5 { 0.38 } else { 0.0 };
        let push = -(1.0 + spring) * into / (1.0 + lever * lever / m.floats.yaw + share);
        self.velocity += Vec3::new(normal.x, 0.0, normal.y) * push;
        self.turn += lever * push / m.floats.yaw;
        // Fenders and wood rub.
        let slide = normal.perp();
        let along = flat(self.velocity).dot(slide);
        let rub = slide * along * 0.004;
        self.velocity -= Vec3::new(rub.x, 0.0, rub.y);
        -into
    }
}

/// Two boats that touch push each other away. Returns whether they did.
pub fn collide(a: &mut Boat, ma: &Model, b: &mut Boat, mb: &Model, news: [&mut Vec<News>; 2]) -> bool {
    let near = (ma.size.z + mb.size.z) * 0.5 + 0.5;
    if a.at.distance_squared(b.at) > near * near || (a.at.y - b.at.y).abs() > ma.top() + mb.top() {
        return false;
    }
    let deepest = a
        .plans(ma)
        .into_iter()
        .flat_map(|p| b.plans(mb).into_iter().filter_map(move |q| rects(p, q)))
        .max_by(|x, y| x.depth.total_cmp(&y.depth));
    let Some(c) = deepest else { return false };
    let light = mb.mass / (ma.mass + mb.mass);
    let push = Vec3::new(c.normal.x, 0.0, c.normal.y) * c.depth;
    a.at += push * light;
    b.at -= push * (1.0 - light);
    let (va, vb) = (a.moves_at(c.point), b.moves_at(c.point));
    let hit = a.bounce(ma, c.normal, c.point, vb, ma.mass / mb.mass);
    b.bounce(mb, -c.normal, c.point, va, mb.mass / ma.mass);
    let [na, nb] = news;
    // The lighter one feels it more.
    a.felt(hit * (0.5 + 0.7 * light), c.point, na);
    b.felt(hit * (0.5 + 0.7 * (1.0 - light)), c.point, nb);
    true
}

// ---- on and off ---------------------------------------------------------------------------------------------------------

/// Where somebody ends up who leaves a boat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Landing {
    /// Feet on a pontoon, the quay, the beach.
    Ashore(Vec3),
    /// Feet in the water beside the boat.
    Water(Vec3),
}

/// How far up somebody gets from a deck: on to the mole from the trawler, on to the quay from a rowing boat.
const CLIMBS: f32 = 2.3;

impl Boat {
    /// How far a point is from the hull, 0 inside.
    pub fn gap(&self, m: &Model, at: Vec3) -> f32 {
        let hull = self.hull(m);
        let out = (hull.local(flat(at)).abs() - hull.half).max(Vec2::ZERO).length();
        let high = (at.y - self.at.y - m.top()).max(self.at.y - 2.0 - at.y).max(0.0);
        out.hypot(high)
    }

    /// Where one gets off from a seat: the nearest place to stand beside the boat, or else into the water.
    pub fn leave(&self, m: &Model, seat: usize, sea: &Sea) -> Landing {
        self.leave_from(m, m.seats[seat.min(m.seats.len() - 1)].at, sea)
    }

    /// The same from anywhere aboard, in the boat's frame.
    pub fn leave_from(&self, m: &Model, from: Vec3, sea: &Sea) -> Landing {
        let hull = self.hull(m);
        // Along both sides, then over the stern and the bow, the nearest to the seat first.
        let mut spots: Vec<Vec2> = Vec::new();
        for reach in [0.45, 0.9, 1.4] {
            for side in [1.0, -1.0] {
                for along in [0.0, 0.8, -0.8, 1.8, -1.8] {
                    let z = (from.z + along).clamp(-hull.half.y, hull.half.y);
                    spots.push(Vec2::new(side * (hull.half.x + reach), z));
                }
            }
            spots.extend([Vec2::new(0.0, -hull.half.y - reach), Vec2::new(0.0, hull.half.y + reach)]);
        }
        let world = |s: Vec2| hull.at + hull.side * s.x + hull.ahead * s.y;
        let high = self.at.y + m.deck_y;
        let ashore = spots.iter().filter_map(|&s| {
            let p = world(s);
            let y = dry(p, high + CLIMBS)?;
            let sees = sea.surface(p).is_none_or(|w| w.height - y < 0.9);
            let fits = push_out(p, 0.3, y + 0.35, y + 1.7).1.is_none();
            (sees && fits && y > high - 2.5).then_some((s, Vec3::new(p.x, y, p.y)))
        });
        let cost = |s: Vec2| s.distance(Vec2::new(from.x, from.z));
        if let Some((_, at)) = ashore.min_by(|a, b| cost(a.0).total_cmp(&cost(b.0))) {
            return Landing::Ashore(at);
        }
        let free = |s: &&Vec2| push_out(world(**s), 0.32, self.at.y - 0.6, self.at.y + 0.5).1.is_none();
        let s = spots[..12].iter().filter(free).min_by(|a, b| cost(**a).total_cmp(&cost(**b))).unwrap_or(&spots[0]);
        let p = world(*s);
        let y = sea.surface(p).map_or(self.at.y, |w| w.height) - TREAD + 0.5;
        Landing::Water(Vec3::new(p.x, y.max(bottom(p)), p.y))
    }
}

// ---- people aboard ------------------------------------------------------------------------------------------------------

/// Where a rider's body is, in the world: the same facts the figures crate wants for riders. On everybody seated in a boat.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rider {
    pub hip: Vec3,
    pub turn: Quat,
    /// Left, right.
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    pub lean: f32,
    pub pose: Pose,
}

impl Boat {
    /// `skipper`: somebody is at the helm, to hold on to.
    pub fn rider(&self, m: &Model, seat: usize, skipper: bool) -> Rider {
        let s = &m.seats[seat.min(m.seats.len() - 1)];
        let own = Quat::from_rotation_y(s.yaw);
        let drives = seat == 0;
        // In the rider's own frame: x to the left, z ahead, from the hip.
        let pair = |x: f32, y: f32, z: f32| [Vec3::new(x, y, z), Vec3::new(-x, y, z)];
        let mut hip = s.at;
        let mut lean = 0.0;
        let (mut hands, feet) = match s.pose {
            Pose::Sit => {
                // Against the back of the seat; the rowing boat's boards have none.
                lean = if m.drive.has_engine() { -0.16 } else { -0.04 };
                (if drives { pair(0.17, 0.32, 0.42) } else { pair(0.16, 0.02, 0.30) }, pair(0.13, -0.40, 0.46))
            }
            Pose::Astride => {
                lean = 0.22;
                // The soles on the floor beside the saddle.
                let floor = (m.deck_y - s.at.y).clamp(-0.78, -0.44);
                let hands = if drives {
                    pair(0.30, 0.34, 0.50)
                } else {
                    let front = m.seats[0].at - s.at;
                    if front.z > 0.7 {
                        // On the back of the seat in front.
                        pair(0.14, front.y + 0.27, front.z - 0.38)
                    } else if skipper {
                        // Round the waist of whoever drives.
                        lean = 0.34;
                        pair(0.18, front.y + 0.19, front.z - 0.05)
                    } else {
                        // On the thighs.
                        pair(0.27, -0.10, 0.16)
                    }
                };
                (hands, pair(0.33, floor, 0.08))
            }
            Pose::Stand => {
                hip.y += 0.93;
                (if drives { pair(0.18, 0.17, 0.40) } else { pair(0.26, 0.02, 0.10) }, pair(0.14, -0.93, 0.0))
            }
            Pose::Row => {
                let (sin, cos) = (self.oars * TAU).sin_cos();
                // Reaches out to the catch, leans back at the end of the pull.
                lean = 0.05 + 0.30 * cos;
                (pair(0.22, 0.24 + 0.06 * sin, 0.40 + 0.16 * cos), pair(0.12, -0.28, 0.62))
            }
        };
        if drives {
            let back = own.inverse();
            let held = m.grips.iter().map(|&(i, p)| {
                let (q, t) = self.part_moves(m, &m.parts[i]);
                back * (q * p + t - hip)
            });
            let mut held: Vec<Vec3> = held.collect();
            held.sort_by(|a, b| b.x.total_cmp(&a.x));
            match held[..] {
                // One stick: the nearer hand; the other lies on the thigh.
                [one] => {
                    let holds = (one.x < 0.0) as usize;
                    hands[holds] = one;
                    if s.pose == Pose::Sit {
                        hands[1 - holds] = pair(0.16, 0.02, 0.30)[1 - holds];
                    }
                }
                [a, b, ..] => {
                    hands = [a, b];
                    // A wheel far ahead: on the edge of the seat, bent towards it.
                    let far = ((a.z + b.z) / 2.0 - 0.48).clamp(0.0, 0.22);
                    if s.pose == Pose::Sit && far > 0.0 {
                        lean = 0.06;
                        hip += own * Vec3::Z * far;
                        hands = hands.map(|h| h - Vec3::Z * far);
                    }
                }
                [] => {}
            }
        }
        let turn = self.turned() * own;
        let put = |p: Vec3| self.place(hip) + turn * p;
        Rider { hip: self.place(hip), turn, hands: hands.map(put), feet: feet.map(put), lean, pose: s.pose }
    }

    /// How a moving part stands in the boat's frame: a vertex `v` of the file is at `turn * v + shift`.
    pub fn part_moves(&self, m: &Model, part: &Part) -> (Quat, Vec3) {
        let own = self.part_turn(part);
        let shift = part.pivot - own * part.pivot;
        // An outboard's propeller first turns by itself, then with the engine.
        match m.part("outboard").filter(|_| part.name == "propeller") {
            Some(engine) => {
                let (turn, by) = self.part_moves(m, engine);
                (turn * own, turn * shift + by)
            }
            None => (own, shift),
        }
    }

    /// 1 or -1 along x for sails: they are drawn full to the left and are mirrored for the other side.
    pub fn part_mirror(&self, part: &Part) -> f32 {
        if matches!(part.name.as_str(), "sail" | "jib") && self.boom < 0.0 { -1.0 } else { 1.0 }
    }

    /// How far the sails are up: the first half of the sheet's way raises them, the rest hauls them in.
    pub fn hoist(&self) -> f32 {
        smooth(0.0, 0.55, self.sheet)
    }

    /// Where a part stands in the boat's frame when it is drawn: its place, how it turns, and how large it is. A sail goes up from the
    /// boom, and a jib runs up its stay.
    pub fn part_drawn(&self, m: &Model, part: &Part) -> (Vec3, Quat, Vec3) {
        let (turn, shift) = self.part_moves(m, part);
        let up = 0.05 + 0.95 * self.hoist();
        let size = match part.name.as_str() {
            "sail" => Vec3::new(self.part_mirror(part), up, 1.0),
            "jib" => Vec3::new(self.part_mirror(part), up, up),
            _ => return (shift, turn, Vec3::ONE),
        };
        (shift + turn * (part.pivot * (Vec3::ONE - size.abs())), turn, size)
    }

    fn part_turn(&self, part: &Part) -> Quat {
        let axis = part.axis.normalize_or(Vec3::Y);
        let by = match part.name.as_str() {
            "propeller" => self.spin * TAU,
            "radar" => self.oars * TAU,
            // The blade goes to the side the boat is to turn to, the bar's front too.
            "rudder" => -self.helm * 0.55,
            "outboard" => -self.helm * 0.5,
            // A stick is pushed, a wheel goes far round, a bar a little.
            "handlebar" if axis.x.abs() > 0.7 => self.helm * 0.25,
            "handlebar" if axis.y < 0.7 => self.helm * 0.9,
            "handlebar" => self.helm * 0.45,
            "sail" | "boom" => -self.boom,
            "jib" => -self.boom * 0.6,
            "oar_left" => return self.oar(1.0),
            "oar_right" => return self.oar(-1.0),
            _ => 0.0,
        };
        Quat::from_axis_angle(axis, by)
    }

    /// The oar on one side, 1 left: the blade goes aft in the water and back through the air. Nobody aboard: laid along the boat.
    fn oar(&self, side: f32) -> Quat {
        let (sweep, lift) = if self.tied.is_some() {
            (1.36, 0.12)
        } else {
            // To turn left the right oar pulls more.
            let pull = (self.throttle.abs() + (self.helm * -side).max(0.0)).min(1.0);
            let (sin, cos) = (self.oars * TAU).sin_cos();
            ((-0.17 - 0.48 * cos) * pull, 0.05 * (1.0 - pull) - 0.10 * sin * pull)
        };
        Quat::from_rotation_y(side * sweep) * Quat::from_rotation_z(side * lift)
    }
}
