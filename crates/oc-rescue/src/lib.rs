//! The city cleans up after itself: an ambulance for those who lie in the street, a fire engine for burning cars, and a tow truck
//! for wrecks and for cars that stand in a lane. They come after a call, a few at a time, and they never stop the traffic for good.
//!
//! Everything but `plugin` and `wants` is plain rules without an engine: metres, seconds, `yaw = atan2(x, z)`, and points on the
//! ground as `Vec2(x, z)`.

pub mod calls;
pub mod care;
pub mod danger;
pub mod drive;
pub mod nav;
pub mod park;
pub mod passing;
pub mod roads;
pub mod service;
pub mod shapes;
pub mod trailer;
pub mod water;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

use glam::{Vec2, Vec3};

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
/// Out at sea, in the park's lake or in the wetland, where no lane leads.
pub fn over_water(p: Vec2) -> bool {
    let (middle, half) = oc_city::collide::LAKE;
    p.x > oc_city::collide::QUAY || ((p - middle) / half).length() < 1.0 || oc_city::outland::marsh(p)
}
/// The same angle between minus pi and pi.
pub fn wrap(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}

/// A car or a person seen from above.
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
