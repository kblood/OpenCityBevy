//! Things that fly: how they are thrown, bounce and come to rest, and the arc shown while the arm is back.

use glam::{Quat, Vec2, Vec3};
use oc_city::collide::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Grenade,
    /// Breaks where it lands and burns there.
    Bottle,
    Smoke,
    /// A can of stinging gas. Only the police have it.
    Gas,
    /// Lies and shines.
    Flare,
    /// The burning ball out of the flare gun.
    Ball,
    /// Out of the launcher; goes off at the first thing it meets.
    Shell,
}

/// A weapon that leaves the hand. The rounds loaded are how many are left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thrown {
    pub thing: Thing,
    pub most: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ways {
    /// Metres a second out of the hand or the barrel.
    pub speed: f32,
    pub gravity: f32,
    pub radius: f32,
    /// The share of the speed it has after a bounce.
    pub bounce: f32,
    /// Seconds from the hand until it does what it is for; `None` when it does so where it lands.
    pub fuse: Option<f64>,
}

impl Thing {
    pub const fn ways(self) -> Ways {
        match self {
            Thing::Grenade => Ways { speed: 19.0, gravity: 13.0, radius: 0.07, bounce: 0.34, fuse: Some(3.0) },
            Thing::Bottle => Ways { speed: 17.0, gravity: 13.0, radius: 0.08, bounce: 0.0, fuse: None },
            Thing::Smoke => Ways { speed: 18.0, gravity: 13.0, radius: 0.07, bounce: 0.3, fuse: Some(1.7) },
            Thing::Gas => Ways { speed: 18.0, gravity: 13.0, radius: 0.07, bounce: 0.2, fuse: Some(2.4) },
            Thing::Flare => Ways { speed: 16.0, gravity: 13.0, radius: 0.05, bounce: 0.25, fuse: Some(0.4) },
            Thing::Ball => Ways { speed: 46.0, gravity: 5.0, radius: 0.06, bounce: 0.2, fuse: None },
            // A rocket with its own motor, not a shell: at a helicopter 45 m up it still drops within the hull (about 0.6 m at 1.1 s).
            Thing::Shell => Ways { speed: 40.0, gravity: 1.0, radius: 0.09, bounce: 0.0, fuse: None },
        }
    }
    /// The size of its blast, where 1 is a burning car.
    pub fn blast(self) -> Option<f32> {
        match self {
            Thing::Grenade => Some(0.6),
            Thing::Shell => Some(0.95),
            _ => None,
        }
    }
    /// The name of its shape: what lies about and flies is drawn by it.
    pub fn shape(self) -> &'static str {
        match self {
            Thing::Grenade => "grenade",
            Thing::Bottle => "firebottle",
            Thing::Smoke | Thing::Gas => "smoke",
            Thing::Flare | Thing::Ball => "flare",
            Thing::Shell => "shell",
        }
    }
    /// How far from it people think they are safe; 0 when nobody minds it.
    pub fn feared(self) -> f32 {
        match self {
            Thing::Grenade => 9.0,
            Thing::Bottle | Thing::Shell => 6.0,
            Thing::Ball => 3.0,
            Thing::Smoke | Thing::Gas | Thing::Flare => 0.0,
        }
    }
    /// Lies there live for a while, so that it can be picked up and thrown again.
    pub fn comes_back(self) -> bool {
        matches!(self, Thing::Grenade | Thing::Smoke | Thing::Gas)
    }
    /// A shot sets it off in the air or on the ground.
    pub fn bursts(self) -> bool {
        !matches!(self, Thing::Flare | Thing::Ball)
    }
}

/// How steep [`lob`] can throw, in radians, in the order in which it is worth a try.
pub const STEEP: [f32; 4] = [0.6, 0.85, 1.05, 1.2];

/// The throw at `steep` radians that brings a thing to `to`, or `None` if the arm is too weak for it. It knows nothing of walls.
fn reach(from: Vec3, to: Vec3, steep: f32, ways: &Ways) -> Option<Vec3> {
    let way = Vec2::new(to.x - from.x, to.z - from.z);
    let far = way.length();
    if far < 0.5 {
        return None;
    }
    let (sin, cos) = steep.sin_cos();
    let drop = far * sin / cos - (to.y - from.y);
    if drop < 0.05 {
        return None;
    }
    let speed = (ways.gravity * far * far / (2.0 * cos * cos * drop)).sqrt();
    let level = way / far * cos;
    (speed <= ways.speed * 1.15).then(|| Vec3::new(level.x, sin, level.y) * speed)
}

/// Where a throw ends: where it breaks, or where it has come to rest.
pub fn ends(world: &World, from: Vec3, velocity: Vec3, ways: &Ways) -> Vec3 {
    let mut flight = Flight::new(from, velocity);
    for _ in 0..110 {
        let met = flight.step(world, ways, 0.04).is_some();
        if flight.rests || met && ways.fuse.is_none() {
            break;
        }
    }
    flight.at
}

/// A throw over whatever is in between that ends no farther than `close` from `to`, bounces and all, and on the same side of every
/// wall. Two flights are tried.
pub fn lob(world: &World, from: Vec3, to: Vec3, steep: f32, ways: &Ways, close: f32) -> Option<Vec3> {
    let mut aim = to;
    for _ in 0..2 {
        let velocity = reach(from, aim, steep, ways)?;
        let end = ends(world, from, velocity, ways);
        let off = Vec2::new(end.x - to.x, end.z - to.z);
        if off.length() <= close && (end.y - to.y).abs() < 1.2 {
            let (a, b) = (end + Vec3::Y * 0.4, to + Vec3::Y * 0.4);
            let far = a.distance(b);
            if far < 0.1 || world.sweep(a, (b - a) / far, far, 0.05) >= far - 0.01 {
                return Some(velocity);
            }
        }
        // It rolled on: the next one comes down shorter.
        let off = off.clamp_length_max(9.0);
        aim -= Vec3::new(off.x, 0.0, off.y);
    }
    None
}

/// How far a rocket looks for an aircraft, and how far off its way that may be.
pub const SEEK_RANGE: f32 = 150.0;
pub const SEEK_CONE: f32 = 0.45;
/// How fast a rocket may turn towards what it seeks, in radians a second.
pub const SEEK_TURN: f32 = 2.5;

/// The velocity a rocket at `at` with `velocity` has after `dt` seconds of seeking. It looks for the nearest of the aircraft
/// `(at, velocity)` within a cone ahead of it, and steers for where that one will be when it gets there: a helicopter 45 m off
/// moves some metres in the second a rocket takes to arrive. Otherwise the velocity stays as it is.
pub fn seek(at: Vec3, velocity: Vec3, aircraft: &[(Vec3, Vec3)], dt: f32) -> Vec3 {
    let speed = velocity.length();
    if speed < 1e-3 || dt <= 0.0 {
        return velocity;
    }
    let dir = velocity / speed;
    let mut best: Option<(f32, Vec3)> = None;
    for &(craft, craft_velocity) in aircraft {
        let to = craft - at;
        let far = to.length();
        if !(1.0..=SEEK_RANGE).contains(&far) || (to / far).dot(dir) < SEEK_CONE.cos() {
            continue;
        }
        if best.is_none_or(|(near, _)| far < near) {
            best = Some((far, craft + craft_velocity * (far / speed)));
        }
    }
    let Some((_, lead)) = best else { return velocity };
    let want = (lead - at).normalize_or(dir);
    let axis = dir.cross(want);
    let angle = dir.dot(want).clamp(-1.0, 1.0).acos();
    if axis.length_squared() < 1e-10 || angle < 1e-5 {
        return velocity;
    }
    let turn = (SEEK_TURN * dt).min(angle);
    (Quat::from_axis_angle(axis.normalize(), turn) * dir) * speed
}

/// Where the stretch `a` to `b` first meets one of the spheres (middle and radius), if it does: a rocket goes off there.
pub fn meet(a: Vec3, b: Vec3, spheres: &[(Vec3, f32)]) -> Option<Vec3> {
    let way = b - a;
    let len2 = way.length_squared().max(1e-6);
    let mut first: Option<(f32, Vec3)> = None;
    for &(middle, radius) in spheres {
        let t = ((middle - a).dot(way) / len2).clamp(0.0, 1.0);
        let at = a + way * t;
        if at.distance(middle) < radius && first.is_none_or(|(near, _)| t < near) {
            first = Some((t, at));
        }
    }
    first.map(|(_, at)| at)
}

/// Where a throw goes for somebody who looks along `ahead`: a little over it, less so when they look down at their feet.
pub fn toss(ahead: Vec3, speed: f32) -> Vec3 {
    (ahead + Vec3::Y * 0.24 * (1.0 + ahead.y.min(0.0))).normalize_or(Vec3::Z) * speed
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub at: Vec3,
    pub velocity: Vec3,
    pub rests: bool,
}

impl Flight {
    pub fn new(at: Vec3, velocity: Vec3) -> Flight {
        Flight { at, velocity, rests: false }
    }

    /// Moves it on. Gives the side of whatever solid it met, `None` when it met nothing. It never ends inside a wall.
    pub fn step(&mut self, world: &World, ways: &Ways, dt: f32) -> Option<Vec3> {
        if self.rests || dt <= 0.0 {
            return None;
        }
        self.velocity.y -= ways.gravity * dt;
        let (mut left, mut met) = (dt, None);
        // A bounce, and what is left of the step after it.
        for _ in 0..2 {
            let way = self.velocity * left;
            let far = way.length();
            if far < 1e-5 {
                break;
            }
            let dir = way / far;
            let free = world.sweep(self.at, dir, far, ways.radius);
            if free >= far - 1e-4 {
                self.at += way;
                break;
            }
            self.at += dir * (free - 0.01).max(0.0);
            left *= 1.0 - (free / far).clamp(0.0, 1.0);
            let side = self.side(world, ways.radius, dir);
            met = met.or(Some(side));
            let into = self.velocity.dot(side).min(0.0);
            self.velocity -= side * into * (1.0 + ways.bounce);
            if side.y > 0.5 {
                self.at.y += 0.012;
                if self.velocity.y < 1.1 {
                    // It rolls.
                    self.velocity.y = 0.0;
                    self.velocity *= (-3.5 * dt).exp();
                    if self.velocity.length_squared() < 0.36 {
                        (self.velocity, self.rests) = (Vec3::ZERO, true);
                        break;
                    }
                } else {
                    self.velocity *= Vec3::new(0.72, 1.0, 0.72);
                }
            } else {
                self.velocity *= 0.8;
            }
        }
        met
    }

    /// Which way the solid faces that it has just come up against. The world tells how far, not what.
    fn side(&self, world: &World, radius: f32, dir: Vec3) -> Vec3 {
        let p = Vec2::new(self.at.x, self.at.z);
        if dir.y < 0.0 && self.at.y - world.ground(p, self.at.y + 0.1, radius) < radius + 0.1 {
            return Vec3::Y;
        }
        if let (_, Some(n)) = world.slide(p, radius + 0.06, self.at.y - 0.08, self.at.y + 0.08) {
            return Vec3::new(n.x, 0.0, n.y);
        }
        if dir.y > 0.0 { Vec3::NEG_Y } else { Vec3::Y }
    }
}

/// The most points of an arc.
pub const DOTS: usize = 24;

/// The way a throw would take, for the eye: points along it, and where it comes down first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arc {
    pub dots: [Vec3; DOTS],
    pub count: usize,
    pub end: Option<Vec3>,
}

pub fn arc(world: &World, from: Vec3, velocity: Vec3, ways: &Ways) -> Arc {
    const STEP: f32 = 0.04;
    let mut arc = Arc::default();
    let mut flight = Flight::new(from, velocity);
    for i in 1..=DOTS * 3 {
        if flight.step(world, ways, STEP).is_some() {
            arc.end = Some(flight.at);
            break;
        }
        if i % 3 == 0 {
            arc.dots[arc.count] = flight.at;
            arc.count += 1;
        }
    }
    arc
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb};

    #[test]
    fn a_rocket_goes_off_where_it_meets_the_hull() {
        let hull = [(Vec3::new(5.0, 0.5, 0.3), 1.0), (Vec3::new(20.0, 0.0, 0.0), 0.5)];
        // Where the stretch comes closest to the middle of the first sphere: x = 5, inside its radius.
        let met = meet(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), &hull).expect("it meets the hull");
        assert!((met.x - 5.0).abs() < 1e-4 && met.distance(hull[0].0) < hull[0].1, "{met:?}");
        // Short of it, or wide of it, there is no meeting; the far sphere counts only when the stretch reaches it.
        assert!(meet(Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0), &hull).is_none());
        assert!(meet(Vec3::ZERO, Vec3::new(10.0, 0.0, 9.0), &hull).is_none());
        assert_eq!(meet(Vec3::ZERO, Vec3::new(30.0, 0.0, 0.0), &[]), None);
    }

    #[test]
    fn a_rocket_steers_for_the_helicopter_and_leads_it() {
        // A helicopter 45 m off, crossing sideways at 4 m a second; the rocket is fired straight at where it is.
        let (mut at, mut velocity) = (Vec3::ZERO, Vec3::new(40.0, 0.0, 0.0));
        let (mut craft, craft_velocity) = (Vec3::new(45.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 4.0));
        let dt = 1.0 / 60.0;
        let mut closest = f32::INFINITY;
        // Two seconds: a rocket at 40 m a second is at the helicopter 45 m off after about one.
        for _ in 0..120 {
            velocity = seek(at, velocity, &[(craft, craft_velocity)], dt);
            at += velocity * dt;
            craft += craft_velocity * dt;
            closest = closest.min(at.distance(craft));
        }
        assert!(closest < 1.0, "the rocket passed {closest} m from the helicopter");
        // Nothing behind it, nothing well off to the side, and nothing when there is no aircraft: it keeps its way.
        let still = Vec3::new(40.0, 0.0, 0.0);
        assert_eq!(seek(Vec3::ZERO, still, &[(Vec3::new(-45.0, 0.0, 0.0), Vec3::ZERO)], dt), still);
        assert_eq!(seek(Vec3::ZERO, still, &[(Vec3::new(45.0, 40.0, 0.0), Vec3::ZERO)], dt), still);
        assert_eq!(seek(Vec3::ZERO, still, &[], dt), still);
        // A turn is no faster than it may be.
        let turned = seek(Vec3::ZERO, still, &[(Vec3::new(45.0, 0.0, 10.0), Vec3::ZERO)], dt);
        assert!(turned != still && turned.normalize().angle_between(still.normalize()) <= SEEK_TURN * dt + 1e-4);
    }

    fn wall(z: f32) -> World {
        World::from_boxes(vec![Obb::new(Vec3::new(0.0, 2.0, z), Vec3::new(20.0, 4.0, 0.4), 0.0, 0.0, Kind::Solid)])
    }

    #[test]
    fn a_grenade_comes_back_from_a_wall_and_comes_to_rest() {
        let (world, ways) = (wall(8.0), Thing::Grenade.ways());
        let mut f = Flight::new(Vec3::new(0.0, 1.4, 0.0), toss(Vec3::Z, ways.speed));
        let mut furthest = 0.0f32;
        let mut sides = vec![];
        for _ in 0..300 {
            sides.extend(f.step(&world, &ways, 0.02));
            furthest = furthest.max(f.at.z);
            assert!(f.at.y > 0.0 && f.at.z < 7.8, "{f:?}");
        }
        assert!(furthest > 7.0, "it got there: {furthest}");
        assert!(f.rests && f.at.z < 7.5 && f.at.y < 0.2, "{f:?}");
        assert!(sides[0].z < -0.9, "{:?}", sides[0]);
    }

    #[test]
    fn a_lob_goes_over_the_wall_and_stays_there() {
        // A garden wall 1.4 m high between the two, and somebody 1.5 m behind it.
        let low = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 0.7, 12.0), Vec3::new(12.0, 1.4, 0.3), 0.0, 0.0, Kind::Solid)]);
        let (from, to) = (Vec3::new(0.0, 1.6, 0.0), Vec3::new(0.0, 0.0, 13.8));
        for (thing, close) in [(Thing::Gas, 4.0), (Thing::Bottle, 2.0)] {
            let ways = thing.ways();
            let v = STEEP.iter().find_map(|s| lob(&low, from, to, *s, &ways, close)).unwrap_or_else(|| panic!("{thing:?}"));
            let end = ends(&low, from, v, &ways);
            assert!(end.z > 12.0 && end.distance(to) < close + 0.2, "{thing:?} {end}");
        }
        // Too far for an arm, and through a house.
        let ways = Thing::Gas.ways();
        assert!(STEEP.iter().all(|s| lob(&low, from, Vec3::Z * 60.0, *s, &ways, 4.0).is_none()));
        let high = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 15.0, 12.0), Vec3::new(40.0, 30.0, 0.4), 0.0, 0.0, Kind::Solid)]);
        assert!(STEEP.iter().all(|s| lob(&high, from, Vec3::Z * 20.0, *s, &ways, 4.0).is_none()));
    }

    #[test]
    fn the_arc_ends_where_the_throw_ends() {
        let (world, ways) = (World::from_boxes(vec![]), Thing::Bottle.ways());
        let from = Vec3::new(3.0, 1.4, -2.0);
        let shown = arc(&world, from, toss(Vec3::Z, ways.speed), &ways);
        let end = shown.end.unwrap();
        // Level ground, and a good stone's throw away.
        assert!(end.y < 0.2 && (12.0..25.0).contains(&(end.z - from.z)) && (end.x - from.x).abs() < 1e-3, "{end}");
        assert!(shown.count > 4 && shown.dots[..shown.count].iter().all(|d| d.z > from.z && d.z < end.z));
        // A frame of another length brings it down in nearly the same place.
        let mut f = Flight::new(from, toss(Vec3::Z, ways.speed));
        while f.step(&world, &ways, 1.0 / 60.0).is_none() {}
        assert!(f.at.distance(end) < 0.6, "{} and {end}", f.at);
        // Looking at the feet it goes to the feet.
        let near = arc(&world, from, toss(Vec3::new(0.0, -0.8, 0.6), ways.speed), &ways);
        assert!(near.end.unwrap().z - from.z < 3.0);
    }
}
