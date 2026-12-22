//! The army, which comes at five stars.
//!
//! A hunt has a fixed plan ([`hunt::PLAN`]): a warning on the radio, then trucks, a roadblock, a helicopter, an armoured car, one
//! more truck and at last a tracked vehicle. Nobody is ever replaced. When the stars drop or the player is lost, all go home.
//! Its depot ([`depot`]) in the south of the city has its own few guards, day and night.
//!
//! Everything but `plugin` and `wants` is plain rules without an engine: metres, seconds, `yaw = atan2(x, z)`, and points on the
//! ground as `Vec2(x, z)`.

pub mod block;
pub mod cover;
pub mod depot;
pub mod drive;
pub mod facts;
pub mod guns;
pub mod heli;
pub mod hunt;
pub mod nav;
pub mod open;
pub mod roads;
pub mod squad;
pub mod uniform;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

use glam::{Vec2, Vec3};

/// The height of the bay when it is still.
pub const SEA: f32 = -2.0;
/// From so near somebody under water is still seen, in metres. The police have the same.
pub const UNDER: f32 = 6.0;

pub fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
pub fn right(yaw: f32) -> Vec2 {
    Vec2::new(-yaw.cos(), yaw.sin())
}
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
/// The same angle between minus pi and pi.
pub fn wrap(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}
/// A point in a vehicle's own frame (+x left, y up, +z ahead) in the world.
pub fn from_frame(at: Vec3, yaw: f32, p: Vec3) -> Vec3 {
    let side = right(yaw) * -p.x + ahead(yaw) * p.z;
    at + Vec3::new(side.x, p.y, side.y)
}

/// The police stay this far from the middle of a roadblock.
pub const ROADBLOCK: f32 = 22.0;

/// Whether the camera could see something appear at `p`.
pub fn in_picture(eye: Vec3, forward: Vec3, p: Vec2, reach: f32) -> bool {
    let to = p - flat(eye);
    let far = to.length();
    far < 12.0 || (far < reach && to.dot(flat(forward).normalize_or_zero()) > far * 0.55)
}

/// A vehicle or a person seen from above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub at: Vec2,
    pub yaw: f32,
    /// Half width, half length.
    pub half: Vec2,
}
impl Plan {
    /// A point in the plan's own frame: x to the right, y forward.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.at;
        Vec2::new(d.dot(right(self.yaw)), d.dot(ahead(self.yaw)))
    }
    pub fn holds(&self, p: Vec2, grow: f32) -> bool {
        let q = self.local(p).abs();
        q.x < self.half.x + grow && q.y < self.half.y + grow
    }
    /// Whether the way from `a` to `b` goes through the plan grown by `grow`.
    pub fn cuts(&self, a: Vec2, b: Vec2, grow: f32) -> bool {
        let (from, to) = (self.local(a), self.local(b));
        let (way, half) = (to - from, self.half + grow);
        let (mut near, mut far) = (0.0f32, 1.0f32);
        for (o, d, h) in [(from.x, way.x, half.x), (from.y, way.y, half.y)] {
            if d.abs() < 1e-6 {
                if o.abs() >= h {
                    return false;
                }
                continue;
            }
            let (p, q) = ((-h - o) / d, (h - o) / d);
            near = near.max(p.min(q));
            far = far.min(p.max(q));
        }
        near < far
    }
}
