//! Bays on the ground, and what "he parked here" means.

use glam::{Quat, Vec2, Vec3};
use oc_city::outland;

/// Slower than this for [`REST`] seconds counts as parked.
const STILL: f32 = 1.2;
const REST: f32 = 0.5;

pub fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
/// The ground direction a yaw looks along.
pub fn heading(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// The yaw that looks from one point at another.
pub fn facing(from: Vec2, to: Vec2) -> f32 {
    let d = to - from;
    d.x.atan2(d.y)
}
/// Turns an offset (x across, z along the yaw) into the world.
pub fn turned(offset: Vec3, yaw: f32) -> Vec3 {
    Quat::from_rotation_y(yaw) * offset
}

/// A rectangle on the ground; `half` is across and along its yaw.
#[derive(Clone, Copy, Debug)]
pub struct Bay {
    pub at: Vec2,
    pub half: Vec2,
    pub yaw: f32,
}
impl Bay {
    pub const fn new(x: f32, z: f32, across: f32, along: f32, yaw: f32) -> Bay {
        Bay { at: Vec2::new(x, z), half: Vec2::new(across, along), yaw }
    }
    /// Where a point is in the bay: across, along.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let (d, f) = (p - self.at, heading(self.yaw));
        Vec2::new(d.x * f.y - d.y * f.x, d.dot(f))
    }
    pub fn holds(&self, p: Vec2) -> bool {
        self.local(p).abs().cmple(self.half).all()
    }
}

/// One stay in a bay. It counts once: he must leave and come back for the next.
#[derive(Clone, Copy, Debug, Default)]
pub struct Visit {
    rest: f32,
    pub done: bool,
}
impl Visit {
    /// True in the one frame in which the car has come to rest inside.
    pub fn tick(&mut self, inside: bool, speed: f32, dt: f32) -> bool {
        if !inside {
            *self = Visit::default();
            return false;
        }
        self.rest = if speed < STILL { self.rest + dt } else { 0.0 };
        let now = !self.done && self.rest >= REST;
        self.done |= now;
        now
    }
    pub fn at_rest(&self) -> bool {
        self.rest >= REST
    }
}

/// The part of the city a point lies in, or of the land outside it.
pub fn district(p: Vec2) -> &'static str {
    if outland::marsh(p) {
        return "Heron Flats";
    }
    if let Some(name) = outland::larkhaven(p) {
        return name;
    }
    if p.x > outland::MARSH.1.x {
        let ashore = outland::ISLES.iter().zip(["Gannet Light", "Merrow Key", "Rust Bank"]).find(|(i, _)| i.inland(p) > -20.0);
        return ashore.map_or("The bay", |(_, name)| name);
    }
    match (p.x >= 0.0, p.y >= 0.0) {
        (true, true) if p.y > 506.0 => "Lakeside",
        (true, true) => "Downtown",
        (false, true) => "Midrise",
        (false, false) => "Corridor",
        (true, false) => "Suburbs",
    }
}
