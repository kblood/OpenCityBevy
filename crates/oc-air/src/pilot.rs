//! A helicopter pilot for others, as a plain function: each step it looks at the craft and moves the sticks.
//!
//! ```ignore
//! let spec = Spec::built_in("osprey_heli");
//! let mut craft = Craft::flying(&spec, at, yaw, 20.0);
//! // every 1/120 s:
//! let sticks = pilot::fly(&craft, &spec, &Order::Orbit { centre, height: 34.0, radius: 26.0, speed: 14.0, left: true }, &land);
//! craft.step(&spec, sticks, &land, STEP);
//! ```

use crate::{
    GRAVITY, flat,
    flight::{Controls, Craft, LEAN},
    land::Land,
    spec::Spec,
    turn_between,
};
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Fly there and hang over it. `at.y` is the height to fly at; roofs on the way are cleared by themselves.
    FlyTo { at: glam::Vec3, speed: f32 },
    /// Circle a place, `height` above its floor.
    Orbit { centre: glam::Vec3, height: f32, radius: f32, speed: f32, left: bool },
    /// Stay `behind` and `height` above something that moves, nose towards it.
    Follow { at: glam::Vec3, velocity: glam::Vec3, behind: f32, height: f32 },
    /// Hang still, and look along a yaw.
    Hold { at: glam::Vec3, yaw: f32 },
    /// Come down on a pad, a roof or a street. `at` is the ground there.
    Land { at: glam::Vec3, yaw: f32 },
}

/// The room a pilot leaves over roofs, and beside walls.
pub const CLEAR: f32 = 9.0;
const BESIDE: f32 = 7.0;
/// How far ahead a pilot looks for roofs, in seconds of flight.
const LOOK: f32 = 5.0;
/// This close to the pad it comes down, metres.
const OVER_PAD: f32 = 2.0;

/// The sticks for this step. It never flies into a roof it could have seen, and never looks further than about 200 metres.
pub fn fly(craft: &Craft, spec: &Spec, order: &Order, land: &Land) -> Controls {
    let here = craft.at.xz();
    let going = craft.velocity.xz();
    // The pull that keeps it on a circle, m/s².
    let mut curve = Vec2::ZERO;
    // Where to, how high, how fast over the ground, and where to look.
    let (way, height, face, coming_down) = match *order {
        Order::FlyTo { at, speed } => (arrive(at.xz() - here, speed), at.y, None, false),
        Order::Orbit { centre, height, radius, speed, left } => {
            let out = here - centre.xz();
            let r = out.length();
            if r > radius * 2.0 + 30.0 {
                // Come in beside the circle, not across it.
                let side = Vec2::new(-out.y, out.x) / r * radius * if left { -1.0 } else { 1.0 };
                (arrive(centre.xz() + side - here, spec.cruise).normalize_or_zero() * spec.cruise, centre.y + height, None, false)
            } else {
                let out = if r > 0.5 { out / r } else { Vec2::X };
                // Seen from above with x to the left of z, a left turn goes from +z to +x.
                let round = Vec2::new(out.y, -out.x) * if left { 1.0 } else { -1.0 };
                let speed = speed.min((radius * 5.0).sqrt());
                let inwards = ((r - radius) * 0.35).clamp(-speed, speed);
                curve = -out * speed * speed / radius.max(8.0);
                (round * speed - out * inwards, centre.y + height, Some(round.x.atan2(round.y)), false)
            }
        }
        Order::Follow { at, velocity, behind, height } => {
            let to = at.xz() - here;
            let lead = velocity.xz();
            let back = if lead.length() > 3.0 { -lead.normalize() } else { -to.normalize_or(Vec2::Y) };
            let goal = at.xz() + back * behind - here;
            let want = lead + arrive(goal, spec.top_speed * 0.6);
            (want.clamp_length_max(spec.top_speed * 0.95), at.y + height, (to.length() > 6.0).then(|| to.x.atan2(to.y)), false)
        }
        Order::Hold { at, yaw } => (arrive(at.xz() - here, spec.cruise), at.y, (here.distance(at.xz()) < 25.0).then_some(yaw), false),
        Order::Land { at, yaw } => {
            let off = here.distance(at.xz());
            let near = off < 25.0;
            (arrive(at.xz() - here, spec.cruise), at.y + if off < OVER_PAD { -4.0 } else { CLEAR }, near.then_some(yaw), off < OVER_PAD)
        }
    };

    // Roofs ahead: rise in time, and wait in front of them if there was none.
    let mut way = way;
    let mut height = height;
    if !coming_down {
        let reach = (going * LOOK).clamp_length(8.0, 180.0);
        let landing = matches!(order, Order::Land { at, .. } if here.distance(at.xz()) < 14.0);
        let margin = if landing { 3.0 } else { BESIDE };
        let ahead = land.highest(here, here + reach, margin).max(land.highest(here, here + way.clamp_length_max(30.0), margin));
        let free = ahead + if landing { 2.0 } else { CLEAR };
        height = height.max(free);
        let short = free - craft.at.y;
        if short > 1.0 {
            way *= (1.0 - (short - 1.0) / 8.0).clamp(0.0, 1.0);
        }
    }

    let yaw = craft.yaw();
    let (nose, left) = (crate::ahead(yaw), Vec2::new(yaw.cos(), -yaw.sin()));
    let miss = way - going;
    // The lean that keeps the wished speed, and some more while it is not reached.
    let breeze = land.wind * (craft.height(land) / 12.0).clamp(0.0, 1.0);
    let still_air = way - breeze;
    let keep = spec.hold(Vec2::new(still_air.dot(nose), still_air.dot(left)));
    let nose_down = keep.x + miss.dot(nose) * 0.09 + (curve.dot(nose) / GRAVITY).atan() / LEAN.x;
    let bank = keep.y + miss.dot(left) * 0.075 + (curve.dot(left) / GRAVITY).atan() / LEAN.y;
    let look = face.or((way.length() > 4.0).then(|| way.x.atan2(way.y)));
    let turn = look.map_or(0.0, |f| turn_between(yaw, f) * 1.4 - craft.spin.y * 0.25);
    let climb = (height - craft.at.y) * 0.6;
    let lift = if coming_down { -1.0 } else { climb / spec.climb };
    // Exactly 0 would let the machine brake by itself.
    let held = |v: f32| if v.abs() < 0.06 { 0.06f32.copysign(v) } else { v.clamp(-1.0, 1.0) };
    let still = way.length() < 0.6 && going.length() < 2.0;
    Controls {
        nose: if still { nose_down.clamp(-1.0, 1.0) } else { held(nose_down) },
        bank: if still { bank.clamp(-1.0, 1.0) } else { held(bank) },
        yaw: turn.clamp(-1.0, 1.0),
        lift: lift.clamp(-1.0, 1.0),
    }
}

/// Whether the order is fulfilled: arrived, on the circle, close behind, or down on the pad.
pub fn done(craft: &Craft, order: &Order) -> bool {
    let here = flat(craft.at);
    match *order {
        Order::FlyTo { at, .. } => here.distance(at.xz()) < 6.0,
        Order::Orbit { centre, radius, .. } => (here.distance(centre.xz()) - radius).abs() < radius * 0.35,
        Order::Follow { at, behind, .. } => here.distance(at.xz()) < behind + 12.0,
        Order::Hold { at, .. } => here.distance(at.xz()) < 2.0 && craft.speed() < 1.5,
        Order::Land { at, .. } => craft.touching && here.distance(at.xz()) < 4.0 && craft.speed() < 0.5,
    }
}

/// The speed towards something `off` away that still lets a pilot stop there.
fn arrive(off: Vec2, speed: f32) -> Vec2 {
    let d = off.length();
    if d < 0.01 {
        return Vec2::ZERO;
    }
    off / d * speed.min((d * 0.35).min((d * 3.2).sqrt()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STEP;
    use glam::Vec3;
    use oc_city::collide::{Kind, Obb, World};

    fn city() -> World {
        World::from_boxes(vec![
            Obb::new(Vec3::new(0.0, 20.0, 120.0), Vec3::new(60.0, 40.0, 30.0), 0.0, 0.0, Kind::Solid),
            Obb::new(Vec3::new(0.0, 5.0, 260.0), Vec3::new(24.0, 10.0, 24.0), 0.0, 0.0, Kind::Solid),
        ])
    }

    fn follow(c: &mut Craft, spec: &Spec, land: &Land, seconds: f32, mut order: impl FnMut(f32) -> Order) {
        for i in 0..(seconds / STEP) as usize {
            let sticks = fly(c, spec, &order(i as f32 * STEP), land);
            let hits = c.step(spec, sticks, land, STEP);
            assert!(hits.is_empty(), "{:.1} s: {hits:?} {c:?}", i as f32 * STEP);
        }
    }

    #[test]
    fn it_flies_over_the_tower_and_lands_on_the_roof() {
        let world = city();
        let land = Land { solids: &world, wind: Vec2::new(3.0, -4.0) };
        for id in ["kestrel_heli", "osprey_heli"] {
            let spec = Spec::built_in(id);
            let mut c = Craft { engine: true, ..Craft::new(Vec3::ZERO, 0.0) };
            let roof = Vec3::new(0.0, 10.0, 260.0);
            follow(&mut c, &spec, &land, 70.0, |_| Order::Land { at: roof, yaw: 1.0 });
            assert!(done(&c, &Order::Land { at: roof, yaw: 1.0 }), "{id}: {c:?}");
            assert!((c.at.y - 10.0).abs() < 0.3 && turn_between(c.yaw(), 1.0).abs() < 0.3, "{id}: {c:?}");
        }
    }

    #[test]
    fn it_circles_and_follows_a_car() {
        let world = city();
        let land = Land { solids: &world, wind: Vec2::new(4.0, 0.0) };
        let spec = Spec::built_in("osprey_heli");
        for left in [true, false] {
            let order = Order::Orbit { centre: Vec3::new(-200.0, 0.0, 0.0), height: 34.0, radius: 28.0, speed: 13.0, left };
            let mut c = Craft::flying(&spec, Vec3::new(-60.0, 40.0, -20.0), 0.0, 10.0);
            follow(&mut c, &spec, &land, 25.0, |_| order);
            let mut turned = 0.0;
            for _ in 0..8 {
                let before = c.yaw();
                follow(&mut c, &spec, &land, 1.0, |_| order);
                turned += turn_between(before, c.yaw());
                let r = flat(c.at).distance(Vec2::new(-200.0, 0.0));
                assert!((18.0..40.0).contains(&r) && (c.at.y - 34.0).abs() < 5.0, "left {left}: {r} {c:?}");
            }
            assert!(if left { turned > 1.5 } else { turned < -1.5 }, "left {left}: {turned}");
        }
        // A car that drives round a block.
        let mut c = Craft::flying(&spec, Vec3::new(-300.0, 40.0, -300.0), 0.0, 10.0);
        let car = |t: f32| Vec3::new(-250.0 + (t * 0.15).sin() * 100.0, 0.0, -250.0 + (t * 0.15).cos() * 100.0);
        let order = |t: f32| Order::Follow { at: car(t), velocity: (car(t + 0.1) - car(t)) * 10.0, behind: 14.0, height: 26.0 };
        follow(&mut c, &spec, &land, 40.0, order);
        let gap = flat(c.at).distance(flat(car(40.0)));
        assert!(gap < 35.0 && (c.at.y - 26.0).abs() < 6.0, "{gap} {c:?}");
    }

    #[test]
    fn it_holds_a_place_in_the_wind() {
        let world = World::default();
        let land = Land { solids: &world, wind: Vec2::new(-6.0, 5.0) };
        let spec = Spec::built_in("kestrel_heli");
        let mut c = Craft::flying(&spec, Vec3::new(30.0, 30.0, 50.0), 0.0, 20.0);
        let order = Order::Hold { at: Vec3::new(0.0, 25.0, 0.0), yaw: -2.0 };
        follow(&mut c, &spec, &land, 30.0, |_| order);
        assert!(flat(c.at).length() < 4.0 && (c.at.y - 25.0).abs() < 1.5 && turn_between(c.yaw(), -2.0).abs() < 0.2, "{c:?}");
    }
}
