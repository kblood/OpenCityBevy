//! The guns on vehicles and in the helicopter: turrets that need time to turn, bursts with rests, and a cannon that announces itself.

use crate::{Plan, ahead, facts::Gun, flat, from_frame, wrap, yaw_of};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

/// What one round does to the player on foot. Everybody else takes [`ROUND`].
pub const ROUND_PLAYER: f32 = 5.0;
pub const ROUND: f32 = 34.0;
pub const RANGE: f32 = 110.0;
/// Rounds in a burst, the time between them, and the rest after it.
const BURST: u32 = 8;
const GAP: f64 = 0.11;
const REST: f64 = 2.4;
/// The cannon: seconds it holds its aim after the shout, and seconds to load.
pub const LAY: f64 = 2.4;
pub const LOAD: f64 = 10.0;
/// It fires at where the target was this long ago.
pub const LATE: f64 = 0.7;
pub const SHELL: f32 = 0.9;
/// Nobody else may be this near to where the shell lands, and the player not nearer than this to the vehicle.
pub const SHELL_CLEAR: f32 = 10.0;
pub const SHELL_NEAR: f32 = 16.0;
/// It is not fired when something stands in the way: it may end this far from the target.
pub const SHELL_OFF: f32 = 4.0;
/// Whoever is this near to the target has hold of it, or is about to.
pub const HOLD: f32 = 3.0;
/// A round that misses may still hit somebody this far behind the target.
const BEHIND: f32 = 15.0;

/// A turret's own angles: yaw from the vehicle's nose to the left, pitch up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aim {
    pub yaw: f32,
    pub pitch: f32,
}
impl Aim {
    /// Turns towards a point in the world. Says how far it is still off, in radians.
    pub fn turn(&mut self, gun: &Gun, at: Vec3, yaw: f32, to: Vec3, dt: f32) -> f32 {
        // From the axis, at the height of the gun: the barrel lies on that line.
        let from = from_frame(at, yaw, Vec3::new(gun.turret.x, gun.gun.y, gun.turret.z));
        let way = to - from;
        let want = Aim { yaw: wrap(yaw_of(flat(way)) - yaw), pitch: way.y.atan2(flat(way).length()).clamp(-0.6, 0.7) };
        let step = gun.turn * dt;
        self.yaw = wrap(self.yaw + wrap(want.yaw - self.yaw).clamp(-step, step));
        self.pitch += (want.pitch - self.pitch).clamp(-step, step);
        wrap(want.yaw - self.yaw).abs().max((want.pitch - self.pitch).abs())
    }
    /// The end of the barrel in the world, and the way it points.
    pub fn muzzle(&self, gun: &Gun, at: Vec3, yaw: f32) -> (Vec3, Vec3) {
        // The turret turns about its pivot; the gun nods about its own.
        let around = |p: Vec3| gun.turret + turn_left(p - gun.turret, self.yaw);
        let long = gun.muzzle - gun.gun;
        let nod =
            Vec3::new(0.0, long.y * self.pitch.cos() + long.z * self.pitch.sin(), long.z * self.pitch.cos() - long.y * self.pitch.sin());
        let place = from_frame(at, yaw, around(gun.gun + nod));
        let flat = crate::ahead(yaw + self.yaw) * self.pitch.cos();
        (place, Vec3::new(flat.x, self.pitch.sin(), flat.y))
    }
}
/// In a vehicle's frame, where +x is left: from the nose to the left.
fn turn_left(p: Vec3, angle: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    Vec3::new(p.x * c + p.z * s, p.y, p.z * c - p.x * s)
}

/// The rhythm of a machine gun.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bursts {
    left: u32,
    next: f64,
}
impl Bursts {
    /// Whether a round leaves now. A burst that has begun goes on while `on` holds.
    pub fn step(&mut self, now: f64, on: bool) -> bool {
        if !on || now < self.next {
            return false;
        }
        if self.left == 0 {
            self.left = BURST;
        }
        self.left -= 1;
        self.next = now + if self.left == 0 { REST } else { GAP };
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shell {
    /// Shout it now.
    Announce,
    /// At the place aimed at.
    Fire(Vec3),
}
/// The cannon. It needs a target that is seen; whoever keeps moving is never where the shell lands.
#[derive(Clone, Debug, Default)]
pub struct Cannon {
    laying: Option<f64>,
    ready: f64,
    trail: Vec<(f64, Vec3)>,
}
impl Cannon {
    pub fn step(&mut self, now: f64, target: Option<Vec3>, laid: bool, safe: bool) -> Option<Shell> {
        let Some(target) = target else {
            if self.laying.take().is_some() {
                // No new shout at every glimpse.
                self.ready = now + 4.0;
            }
            self.trail.clear();
            return None;
        };
        self.trail.push((now, target));
        self.trail.retain(|t| now - t.0 <= LATE + 0.2);
        if now < self.ready || !laid {
            return None;
        }
        let Some(since) = self.laying else {
            self.laying = safe.then_some(now);
            return safe.then_some(Shell::Announce);
        };
        if now - since < LAY {
            return None;
        }
        self.laying = None;
        if !safe {
            // Somebody ran into it.
            self.ready = now + 2.0;
            return None;
        }
        self.ready = now + LOAD;
        self.trail.first().map(|t| Shell::Fire(t.1))
    }
}

/// Somebody or something a round can hit.
#[derive(Clone, Copy, Debug)]
pub struct Mark<T> {
    pub who: T,
    /// Feet, or a vehicle's middle at the road.
    pub at: Vec3,
    pub height: f32,
    /// A vehicle's outline; nothing for a person.
    pub plan: Option<Plan>,
}

/// Where a round ends, and what it hits. `way` has length 1.
pub fn trace<T: Copy>(world: &World, marks: &[Mark<T>], from: Vec3, way: Vec3, range: f32) -> (Vec3, Option<T>) {
    let mut far = world.sweep(from, way, range, 0.02);
    if way.y < -1e-3 {
        // Down to the street, or on into the bay as deep as a swimmer's chest.
        let down = |y: f32| ((from.y - y) / -way.y).max(0.0);
        let floor = world.ground(flat(from + way * down(0.0)), 0.05, 0.0);
        far = far.min(down(floor.clamp(crate::SEA - 1.0, 0.0)));
    }
    let mut hit = None;
    let level = flat(way);
    for m in marks {
        let along = match m.plan {
            None => {
                let d = (flat(m.at) - flat(from)).dot(level) / level.length_squared().max(1e-4);
                let near = (flat(from) + level * d).distance(flat(m.at)) < 0.34;
                near.then_some(d)
            }
            Some(p) => enters(&p, flat(from), level),
        };
        if let Some(d) = along
            && d > 0.0
            && d < far
            && (m.at.y..m.at.y + m.height).contains(&(from.y + way.y * d))
        {
            (far, hit) = (d, Some(m.who));
        }
    }
    (from + way * far, hit)
}
/// How far along `way` a line comes into an outline.
fn enters(p: &Plan, from: Vec2, way: Vec2) -> Option<f32> {
    let (o, d) = (p.local(from), p.local(from + way) - p.local(from));
    let (mut near, mut far) = (0.0f32, f32::INFINITY);
    for (o, d, h) in [(o.x, d.x, p.half.x), (o.y, d.y, p.half.y)] {
        if d.abs() < 1e-6 {
            if o.abs() >= h {
                return None;
            }
            continue;
        }
        let (a, b) = ((-h - o) / d, (h - o) / d);
        (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
    }
    (near < far).then_some(near)
}

/// How high a rifle is held over the feet.
pub const RIFLE: f32 = 1.4;

/// Whether a vehicle keeps a rifle's round on the way from `a` to `b`: its metal, or its windows and roof, which are narrower and
/// shorter. One shoots over a bonnet and past a windscreen, but not through a van. `plan` and `height` are of the whole vehicle, `y`
/// is the road under it. The same shape as in `oc_combat::trace`, which decides where the round ends.
pub fn stops(plan: &Plan, y: f32, height: f32, a: Vec3, b: Vec3) -> bool {
    let bike = plan.half.x < 0.6;
    let sill = height * if bike { 0.75 } else { 0.6 };
    let part = |low: f32, high: f32, size: Vec2| {
        // Only as much of the way as is between these heights.
        let (mut from, mut to) = (0.0f32, 1.0f32);
        let (low, high, rise) = (y + low - a.y, y + high - a.y, b.y - a.y);
        if rise.abs() < 1e-5 {
            if low > 0.0 || high < 0.0 {
                return false;
            }
        } else {
            let (p, q) = (low / rise, high / rise);
            (from, to) = (from.max(p.min(q)), to.min(p.max(q)));
        }
        let at = |t: f32| flat(a.lerp(b, t));
        from < to && Plan { half: plan.half * size, ..*plan }.cuts(at(from), at(to), 0.0)
    };
    part(0.22, sill, Vec2::ONE) || !bike && part(sill, height, Vec2::new(0.85, 0.55))
}

/// Whether all of these stay well off the line of fire from `a` to `b`, also behind the target. The line is `wide` at the gun and
/// widens by `cone` a metre, as the rounds scatter.
pub fn clear_of(a: Vec2, b: Vec2, others: impl Iterator<Item = Vec2>, wide: f32, cone: f32) -> bool {
    let way = b - a;
    let far = way.length();
    let dir = way / far.max(0.01);
    others.map(|p| p - a).all(|d| {
        let along = d.dot(dir);
        along < 0.2 || along > far + BEHIND || (d - dir * along).length() > wide + along * cone
    })
}

/// How far a rifle's rounds go off in one metre at this distance, with something to spare.
pub fn scatter(far: f32) -> f32 {
    ((1.0 + 0.16 * far).to_radians() * 1.3).min(0.1)
}

/// The nearest `good` place with another line to the target: to the side, as far off or nearer, but not nearer than `least`. Half
/// of the soldiers rather go to the other side.
pub fn aside(at: Vec2, target: Vec2, least: f32, other_side: bool, good: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    const STEP: f32 = 1.6;
    const STEPS: i32 = 14;
    let far = at.distance(target);
    let from = yaw_of((at - target).normalize_or(Vec2::Y));
    let ring = |r: f32| (-STEPS..=STEPS).map(move |i| (i, target + ahead(from + STEP * i as f32 / r.max(1.0)) * r));
    let mut places: Vec<(f32, Vec2)> = ring(far)
        .chain(ring((far * 0.65).max(least).min(far)))
        .map(|(i, q)| (q.distance(at) + if (i < 0) == other_side { 0.0 } else { 1.0 }, q))
        .filter(|(_, q)| q.distance(at) > 0.5)
        .collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    places.into_iter().map(|p| p.1).find(|q| good(*q))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::Kind;

    #[test]
    fn a_turret_turns_no_faster_than_it_can_and_then_hits_the_mark_and_nobody_before_it() {
        let gun = Kind::Tracked.facts().turret.unwrap();
        let (at, yaw, to) = (Vec3::new(5.0, 0.0, 3.0), 0.7, Vec3::new(-30.0, 1.1, 10.0));
        let (mut aim, mut seconds) = (Aim::default(), 0.0);
        while aim.turn(&gun, at, yaw, to, 0.05) > 1e-4 {
            seconds += 0.05;
            assert!(seconds < 7.0);
        }
        assert!(seconds > 2.5, "{seconds}");
        let (from, way) = aim.muzzle(&gun, at, yaw);
        let world = World::from_boxes(vec![]);
        let person = |x: f32| Mark { who: x as i32, at: Vec3::new(-30.0 + x, 0.0, 10.0 - 7.0 * x / 35.0), height: 1.8, plan: None };
        let (_, hit) = trace(&world, &[person(0.0), person(9.0)], from, way, RANGE);
        assert_eq!(hit, Some(9), "the nearer one stands in the way");
        assert_eq!(trace(&world, &[person(0.0)], from, way, RANGE).1, Some(0));
        assert!(!clear_of(flat(at), flat(to), [flat(person(9.0).at)].into_iter(), 1.0, 0.02));
        // Twelve metres behind the target and two beside the line: a rifle at that distance may hit them.
        let behind = [Vec2::new(2.0, 42.0)];
        assert!(clear_of(Vec2::ZERO, Vec2::Y * 30.0, behind.into_iter(), 0.6, 0.0));
        assert!(!clear_of(Vec2::ZERO, Vec2::Y * 30.0, behind.into_iter(), 0.6, 0.1));
        let car = Plan { at: Vec2::new(-20.0, 8.0), yaw: 0.0, half: Vec2::new(1.0, 2.2) };
        let car = Mark { who: 7, at: Vec3::new(-20.0, 0.0, 8.0), height: 1.6, plan: Some(car) };
        assert_eq!(trace(&world, &[person(0.0), car], from, way, RANGE).1, Some(7));
    }

    #[test]
    fn a_round_goes_over_a_bonnet_but_not_through_a_van() {
        let (a, b) = (Vec3::new(0.0, RIFLE, 0.0), Vec3::new(0.0, 1.15, -30.0));
        let across = |x: f32, y: f32| Plan { at: Vec2::new(x, y), yaw: std::f32::consts::FRAC_PI_2, half: Vec2::new(0.9, 2.2) };
        assert!(stops(&across(0.0, -10.0), 0.0, 1.4, a, b), "the windows");
        assert!(!stops(&across(1.7, -10.0), 0.0, 1.4, a, b), "over the bonnet or the boot");
        assert!(stops(&across(1.7, -10.0), 0.0, 2.6, a, b), "a van has metal there");
        assert!(!stops(&across(0.0, 4.0), 0.0, 2.6, a, b) && !stops(&across(0.0, -34.0), 0.0, 2.6, a, b), "behind one of the two");
        assert!(!stops(&across(0.0, -10.0), -4.0, 2.6, a, b), "on the road below a bridge");
        let bike = Plan { half: Vec2::new(0.4, 1.0), ..across(0.0, -10.0) };
        assert!(!stops(&bike, 0.0, 1.3, a, b));
    }

    #[test]
    fn the_cannon_announces_waits_and_misses_whoever_keeps_running() {
        let mut c = Cannon::default();
        let run = |t: f64| Vec3::new(5.0 * t as f32, 0.0, 30.0);
        let (mut said, mut shots) = (None, vec![]);
        for i in 0..1000 {
            let t = i as f64 * 0.05;
            match c.step(t, Some(run(t)), true, true) {
                Some(Shell::Announce) => said = Some(t),
                Some(Shell::Fire(p)) => {
                    assert!(t - said.take().unwrap() >= LAY && p.distance(run(t)) > 3.0);
                    shots.push(t);
                }
                None => {}
            }
        }
        assert!((3..=5).contains(&shots.len()), "{shots:?}");
        // Never with bystanders there.
        let mut c = Cannon::default();
        assert!((0..1000).all(|i| c.step(i as f64 * 0.05, Some(Vec3::ZERO), true, false).is_none()));
        let mut b = Bursts::default();
        let rounds = (0..600).filter(|i| b.step(*i as f64 / 60.0, true)).count();
        assert!((18..=32).contains(&rounds), "{rounds} rounds in ten seconds");
    }
}
