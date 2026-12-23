//! Tracks in the snow near the player: what wheels pressed and where feet were set. Two rings with hard caps; falling snow closes
//! them soon, and where little is left of the snow nothing of them is seen.

use crate::{
    art::{Atlas, Sprite},
    look::smooth,
    mesh::{Paint, Shape, code},
};
use glam::Vec3;

pub const RUTS: usize = 240;
pub const PRINTS: usize = 160;
/// No farther than this one sees them.
const RUTS_SEEN: f32 = 80.0;
const PRINTS_SEEN: f32 = 30.0;
/// Seconds until the wind has closed them.
const LASTS: f32 = 240.0;

#[derive(Clone, Copy, Debug)]
struct Track {
    from: Vec3,
    to: Vec3,
    half: f32,
    age: f32,
}

/// The newest take the place of the oldest.
#[derive(Clone, Debug, Default)]
struct Ring {
    all: Vec<Track>,
    next: usize,
}
impl Ring {
    fn add(&mut self, track: Track, cap: usize) {
        if self.all.len() < cap {
            self.all.push(track);
        } else {
            self.all[self.next] = track;
            self.next = (self.next + 1) % cap;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tracks {
    ruts: Ring,
    prints: Ring,
}
impl Tracks {
    /// How many ruts and footprints there are.
    pub fn count(&self) -> [usize; 2] {
        [self.ruts.all.len(), self.prints.all.len()]
    }

    /// A wheel rolled from one place on the ground to the next.
    pub fn rut(&mut self, from: Vec3, to: Vec3, half: f32) {
        self.ruts.add(Track { from, to, half, age: 0.0 }, RUTS);
    }

    /// Somebody who walks along `way` set the left or the right foot, a hand's breadth beside where they are.
    pub fn print(&mut self, at: Vec3, way: Vec3, left: bool) {
        let way = way.with_y(0.0).normalize_or(Vec3::Z);
        let right = Vec3::new(-way.z, 0.0, way.x);
        let at = at + right * if left { -0.1 } else { 0.1 };
        self.prints.add(Track { from: at - way * 0.16, to: at + way * 0.16, half: 0.065, age: 0.0 }, PRINTS);
    }

    /// `snow` is how hard it falls.
    pub fn step(&mut self, dt: f32, snow: f32) {
        let dt = dt * (1.0 + 3.0 * snow);
        self.ruts.all.iter_mut().chain(&mut self.prints.all).for_each(|t| t.age += dt);
    }

    /// `cover` is how much snow lies.
    pub fn draw(&self, eye: Vec3, cover: f32, atlas: &Atlas, out: &mut Shape) {
        let lies = smooth(0.3, 0.6, cover);
        if lies <= 0.0 {
            return;
        }
        // Slush on the road under a wheel, and only a shade in the snow under a foot.
        for (ring, seen, sprite, hex, solid) in
            [(&self.ruts, RUTS_SEEN, Sprite::Skid, 0x6f7378, 0.9), (&self.prints, PRINTS_SEEN, Sprite::Step, 0x96a0b0, 1.0)]
        {
            for t in &ring.all {
                let left = 1.0 - smooth(0.5, 1.0, t.age / LASTS);
                let along = t.to - t.from;
                if left <= 0.01 || t.from.distance_squared(eye) > seen * seen || along.length_squared() < 1e-6 {
                    continue;
                }
                let side = along.cross(Vec3::Y).normalize_or(Vec3::X) * t.half;
                let up = Vec3::Y * 0.022;
                let corners = [t.from - side + up, t.from + side + up, t.to + side + up, t.to - side + up];
                out.quad(corners, Vec3::Y, atlas.sprite(sprite), Paint::new(hex, code::MARK).solid(solid * left * lies));
            }
        }
    }
}
