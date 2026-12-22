//! Shots against walls, cars and people.

use crate::health::Part;
use glam::{Vec2, Vec3};
use oc_city::collide::World;

pub const CHEST: f32 = 1.4;
const HEAD: f32 = 1.62;
const HEAD_RADIUS: f32 = 0.13;
const TRUNK_RADIUS: f32 = 0.24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    Standing,
    /// Crouched behind something: the head at this height.
    Low(f32),
    /// On the ground, head away from `yaw`.
    Lying,
    /// In a car, by seat.
    Seat(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Someone<K> {
    pub id: K,
    /// Feet, or the middle of the car when seated.
    pub at: Vec3,
    pub yaw: f32,
    pub pose: Pose,
    /// The car they sit in.
    pub car: Option<K>,
}

#[derive(Clone, Copy, Debug)]
pub struct Car<K> {
    pub id: K,
    /// The middle at road height.
    pub at: Vec3,
    pub yaw: f32,
    pub half: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Struck<K> {
    Nothing,
    Wall,
    Person(K, Part),
    Car(K),
}

#[derive(Clone, Copy, Debug)]
pub struct Hit<K> {
    pub what: Struck<K>,
    pub distance: f32,
    pub at: Vec3,
    /// The car whose window it went through on the way.
    pub through: Option<K>,
}

pub fn forward(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0.0, yaw.cos())
}
pub fn left(yaw: f32) -> Vec3 {
    Vec3::new(yaw.cos(), 0.0, -yaw.sin())
}
pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// How high the metal of a car goes; the windows are above it.
pub fn sill(half: Vec3) -> f32 {
    half.y * 2.0 * if half.x < 0.6 { 0.75 } else { 0.6 }
}

/// Distance along the unit ray to a ball; 0 from inside.
fn ball(from: Vec3, dir: Vec3, centre: Vec3, radius: f32) -> Option<f32> {
    let to = centre - from;
    let along = to.dot(dir);
    let miss = to.length_squared() - along * along;
    if miss > radius * radius || (along < 0.0 && to.length_squared() > radius * radius) {
        return None;
    }
    Some((along - (radius * radius - miss).sqrt()).max(0.0))
}

/// Distance along the unit ray to a thick line from `a` to `b`.
fn capsule(from: Vec3, dir: Vec3, a: Vec3, b: Vec3, radius: f32) -> Option<f32> {
    let (ab, o) = (b - a, from - a);
    let (dd, od, oo) = (ab.dot(dir), ab.dot(o), ab.length_squared());
    let qa = oo - dd * dd;
    let qb = oo * o.dot(dir) - od * dd;
    let qc = oo * o.length_squared() - od * od - radius * radius * oo;
    let root = qb * qb - qa * qc;
    if qa > 1e-6 && root >= 0.0 {
        let t = (-qb - root.sqrt()) / qa;
        let along = od + t * dd;
        if t >= 0.0 && along > 0.0 && along < oo {
            return Some(t);
        }
    }
    [ball(from, dir, a, radius), ball(from, dir, b, radius)].into_iter().flatten().reduce(f32::min)
}

/// Distance to a box that stands upright; `None` from inside.
fn upright_box(from: Vec3, dir: Vec3, centre: Vec3, half: Vec3, yaw: f32) -> Option<f32> {
    let (z, x) = (forward(yaw), left(yaw));
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    for (axis, half) in [(x, half.x), (Vec3::Y, half.y), (z, half.z)] {
        let (e, f) = (axis.dot(centre - from), axis.dot(dir));
        if f.abs() < 1e-7 {
            if e.abs() > half {
                return None;
            }
            continue;
        }
        let (a, b) = ((e - half) / f, (e + half) / f);
        (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
    }
    (near <= far && near >= 0.0).then_some(near)
}

impl<K: Copy> Someone<K> {
    /// Where to aim to hit the trunk.
    pub fn chest(&self) -> Vec3 {
        match self.pose {
            Pose::Standing => self.at + Vec3::Y * 1.2,
            Pose::Low(head) => self.at + Vec3::Y * (head - 0.25),
            Pose::Lying => self.at + Vec3::Y * 0.25,
            // Over the door, where the window is.
            Pose::Seat(seat) => self.at + self.seat(seat) + Vec3::Y * 1.0,
        }
    }

    fn seat(&self, seat: u8) -> Vec3 {
        let side = if seat.is_multiple_of(2) { 0.38 } else { -0.38 };
        left(self.yaw) * side + forward(self.yaw) * if seat < 2 { 0.05 } else { -0.85 }
    }

    fn hit(&self, from: Vec3, dir: Vec3) -> Option<(f32, Part)> {
        let head = |at: Vec3| ball(from, dir, at, HEAD_RADIUS).map(|t| (t, Part::Head));
        let nearer = |a: Option<(f32, Part)>, b: Option<(f32, Part)>| match (a, b) {
            (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
            (a, b) => a.or(b),
        };
        match self.pose {
            Pose::Standing => {
                let trunk = capsule(from, dir, self.at + Vec3::Y * 0.25, self.at + Vec3::Y * 1.3, TRUNK_RADIUS).map(|t| {
                    let p = from + dir * t - self.at;
                    let sideways = p.dot(left(self.yaw)).abs();
                    let part = match p.y {
                        y if y < 0.875 => Part::Leg,
                        y if y > 0.95 && sideways > 0.7 * TRUNK_RADIUS => Part::Arm,
                        _ => Part::Chest,
                    };
                    (t, part)
                });
                nearer(head(self.at + Vec3::Y * HEAD), trunk)
            }
            Pose::Low(top) => {
                let trunk = capsule(from, dir, self.at + Vec3::Y * 0.25, self.at + Vec3::Y * (top - 0.4).max(0.3), 0.28);
                nearer(head(self.at + Vec3::Y * (top - HEAD_RADIUS)), trunk.map(|t| (t, Part::Chest)))
            }
            Pose::Lying => {
                let way = forward(self.yaw);
                let trunk = capsule(from, dir, self.at + Vec3::Y * 0.2 - way * 0.65, self.at + Vec3::Y * 0.2 + way * 0.65, TRUNK_RADIUS);
                trunk.map(|t| (t, Part::Chest))
            }
            Pose::Seat(seat) => {
                let at = self.at + self.seat(seat);
                let trunk = capsule(from, dir, at + Vec3::Y * 0.6, at + Vec3::Y * 0.95, TRUNK_RADIUS).map(|t| (t, Part::Chest));
                nearer(head(at + Vec3::Y * 1.2), trunk)
            }
        }
    }
}

impl<K: Copy> Car<K> {
    /// The metal below the windows, and the windows with the roof. Something as narrow as a motorbike has no windows.
    fn hit(&self, from: Vec3, dir: Vec3) -> (Option<f32>, Option<f32>) {
        let (half, height) = (self.half, self.half.y * 2.0);
        let low = 0.22;
        let sill = sill(half);
        let part = |low: f32, high: f32, wide: f32, long: f32| {
            let half = Vec3::new(half.x * wide, (high - low) / 2.0, half.z * long);
            upright_box(from, dir, self.at + Vec3::Y * (low + high) / 2.0, half, self.yaw)
        };
        (part(low, sill, 1.0, 1.0), (half.x >= 0.6).then(|| part(sill, height, 0.85, 0.55)).flatten())
    }

    /// Distance along a ray to the car, for finding cover behind it.
    pub fn reach(&self, from: Vec3, dir: Vec3) -> Option<f32> {
        let (body, cabin) = self.hit(from, dir);
        [body, cabin].into_iter().flatten().reduce(f32::min)
    }
}

/// Everything a bullet can meet. `skip` are the shooter and what it sits in.
pub struct Scene<'a, K> {
    pub solids: &'a World,
    pub people: &'a [Someone<K>],
    pub cars: &'a [Car<K>],
}
impl<K: Copy + PartialEq> Scene<'_, K> {
    pub fn shoot(&self, skip: &[K], from: Vec3, dir: Vec3, range: f32) -> Hit<K> {
        let mut distance = self.solids.sweep(from, dir, range, 0.0);
        let mut what = if distance < range { Struck::Wall } else { Struck::Nothing };
        let near = |at: Vec3, size: f32| {
            let to = at - from;
            let along = to.dot(dir).clamp(0.0, range);
            (to - dir * along).length_squared() < size * size
        };
        let mut windows = vec![];
        for car in self.cars.iter().filter(|c| !skip.contains(&c.id) && near(c.at, c.half.length() + 1.0)) {
            let (body, cabin) = car.hit(from, dir);
            if let Some(t) = body.filter(|t| *t < distance) {
                (distance, what) = (t, Struck::Car(car.id));
            }
            if let Some(t) = cabin {
                windows.push((t, car.id));
            }
        }
        for one in self.people.iter().filter(|p| !skip.contains(&p.id) && near(p.at, 2.5)) {
            if let Some((t, part)) = one.hit(from, dir)
                && t < distance
            {
                (distance, what) = (t, Struck::Person(one.id, part));
            }
        }
        // A window stops the bullet unless the one it hits sits behind it.
        let sits_in = |id: K| self.people.iter().find(|p| p.id == id).and_then(|p| p.car);
        let mut through = None;
        windows.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (t, car) in windows {
            if t >= distance {
                break;
            }
            if let Struck::Person(who, _) = what
                && sits_in(who) == Some(car)
            {
                through = Some(car);
            } else {
                (distance, what, through) = (t, Struck::Car(car), None);
                break;
            }
        }
        Hit { what, distance, at: from + dir * distance, through }
    }

    /// Can a shot from `from` get to `to` without meeting anything but `target`?
    pub fn clear(&self, skip: &[K], from: Vec3, to: Vec3, target: Option<K>) -> bool {
        let way = to - from;
        let length = way.length();
        if length < 0.05 {
            return true;
        }
        match self.shoot(skip, from, way / length, length).what {
            Struck::Nothing => true,
            Struck::Person(id, _) | Struck::Car(id) => target == Some(id),
            Struck::Wall => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb};

    fn person(id: u32, at: Vec3) -> Someone<u32> {
        Someone { id, at, yaw: std::f32::consts::PI, pose: Pose::Standing, car: None }
    }
    fn wall(at: Vec3, size: Vec3) -> World {
        World::from_boxes(vec![Obb::new(at, size, 0.0, 0.0, Kind::Solid)])
    }

    #[test]
    fn the_height_decides_the_part() {
        let (solids, people) = (World::default(), [person(7, Vec3::new(0.0, 0.0, 20.0))]);
        let scene = Scene { solids: &solids, people: &people, cars: &[] };
        for (x, y, part) in [
            (0.0, 1.65, Some(Part::Head)),
            (0.0, 1.2, Some(Part::Chest)),
            (0.0, 0.5, Some(Part::Leg)),
            (0.21, 1.2, Some(Part::Arm)),
            (0.3, 1.2, None),
            (0.0, 1.8, None),
            (0.18, 1.7, None),
        ] {
            let hit = scene.shoot(&[], Vec3::new(x, y, 0.0), Vec3::Z, 60.0);
            let wanted = part.map_or(Struck::Nothing, |p| Struck::Person(7, p));
            assert_eq!(hit.what, wanted, "{x} {y}");
        }
        assert_eq!(scene.shoot(&[7], Vec3::Y, Vec3::Z, 60.0).what, Struck::Nothing, "nobody shoots himself");
    }

    #[test]
    fn walls_and_bystanders_block_the_line() {
        let me = Vec3::Y * CHEST;
        let people = [person(1, Vec3::new(0.0, 0.0, 10.0)), person(2, Vec3::new(4.0, 0.0, 5.0))];
        let (open, low) = (World::default(), wall(Vec3::new(0.0, 0.5, 5.0), Vec3::new(4.0, 1.0, 0.4)));
        let high = wall(Vec3::new(0.0, 2.0, 5.0), Vec3::new(4.0, 4.0, 0.4));
        let clear =
            |solids: &World, people: &[Someone<u32>]| Scene { solids, people, cars: &[] }.clear(&[], me, people[0].chest(), Some(1));
        assert!(clear(&open, &people) && clear(&low, &people), "over a low wall");
        assert!(!clear(&high, &people));
        let mut crowd = people;
        crowd[1].at = Vec3::new(0.1, 0.0, 5.0);
        assert!(!clear(&open, &crowd), "a bystander stands in the way");
        // The one behind the low wall ducks.
        let ducked = [Someone { pose: Pose::Low(0.95), at: Vec3::new(0.0, 0.0, 5.6), ..people[0] }];
        assert!(!clear(&low, &ducked));
    }

    #[test]
    fn a_car_stops_bullets_but_its_windows_do_not_save_the_driver() {
        let solids = World::default();
        let car = Car { id: 9, at: Vec3::new(0.0, 0.0, 10.0), yaw: 0.0, half: Vec3::new(0.9, 0.74, 2.1) };
        let driver = Someone { id: 1, at: car.at, yaw: 0.0, pose: Pose::Seat(0), car: Some(9) };
        let behind = person(2, Vec3::new(0.0, 0.0, 14.0));
        let people = [driver, behind];
        let scene = Scene { solids: &solids, people: &people, cars: &[car] };
        // From the left side at window height, then at door height.
        let from = |y: f32| Vec3::new(8.0, y, 10.05);
        let hit = scene.shoot(&[], from(1.15), Vec3::NEG_X, 60.0);
        assert!(matches!(hit.what, Struck::Person(1, _)) && hit.through == Some(9));
        assert_eq!(scene.shoot(&[], from(0.6), Vec3::NEG_X, 60.0).what, Struck::Car(9));
        // Along the car, past the driver's seat: the glass stops it before the one behind.
        assert_eq!(scene.shoot(&[], Vec3::new(-0.05, 1.0, 0.0), Vec3::Z, 60.0).what, Struck::Car(9));
        assert_eq!(scene.shoot(&[1, 9], Vec3::new(0.0, 1.0, 10.0), Vec3::Z, 60.0).what, Struck::Person(2, Part::Chest));
    }
}
