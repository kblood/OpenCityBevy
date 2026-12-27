//! Shots against walls, cars and people.

use crate::health::Part;
use glam::{Vec2, Vec3};
use oc_city::collide::World;

pub const CHEST: f32 = 1.4;
const HEAD: f32 = 1.62;
/// The same for the tallest: with a head that ended lower a shot between their eyes went over it.
const TALLEST: f32 = 1.74;
/// The head of somebody who kneels: this far ahead, from so high for somebody small to so high.
const BENT: f32 = 0.19;
const KNEELS: (f32, f32) = (1.28, 1.48);
const HEAD_RADIUS: f32 = 0.13;
const TRUNK_RADIUS: f32 = 0.24;
/// Where somebody sits of whom only the seat is known: to the side, up, and ahead of the middle of a saloon. The rear seats are so far
/// behind the front ones.
const BENCH: Vec3 = Vec3::new(0.38, 0.52, 0.05);
const REAR: f32 = 0.9;
/// A car with its metal up to here or higher stands so tall that its people do not sit where those of a saloon do. Its windows begin
/// this far above their hips, and from so far behind the last to so far ahead of the first of them a shot goes in.
const TALL: f32 = 1.1;
const BELT: f32 = 0.42;
const BEHIND: f32 = 0.6;
const AHEAD: f32 = 0.55;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    Standing,
    /// Crouched behind something: the head at this height.
    Low(f32),
    /// Low and bent forward, as in [`crate::wants::Kneels`].
    Kneeling,
    /// On the ground, head away from `yaw`.
    Lying,
    /// In a car, with the hips at this place in the world: [`Car::hips`].
    Seat(Vec3),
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
    pub doors: Doors,
}

/// A door that stands open, in the car's own frame: x to its left, y ahead, from its middle, and the metal below the window by its
/// height over the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    pub hinge: Vec2,
    pub edge: Vec2,
    pub low: f32,
    pub high: f32,
}
pub type Doors = [Option<Leaf>; 4];
/// Whoever stands this near to an open door shoots past it.
const LEANS: f32 = 0.95;

impl Leaf {
    /// Distance along the unit ray to its metal, on a car that stands at `at`.
    fn hit(&self, at: Vec3, yaw: f32, from: Vec3, dir: Vec3) -> Option<f32> {
        let own = |v: Vec3| Vec2::new(v.dot(left(yaw)), v.dot(forward(yaw)));
        let (o, way, leaf) = (own(from - at), own(dir), self.edge - self.hinge);
        let nearest = self.hinge + leaf * ((o - self.hinge).dot(leaf) / leaf.length_squared().max(1e-4)).clamp(0.0, 1.0);
        let cross = way.perp_dot(leaf);
        if cross.abs() < 1e-5 || nearest.distance(o) < LEANS {
            return None;
        }
        let off = self.hinge - o;
        let (t, share) = (off.perp_dot(leaf) / cross, off.perp_dot(way) / cross);
        let high = from.y + dir.y * t - at.y;
        (t >= 0.0 && (0.0..=1.0).contains(&share) && (self.low..=self.high).contains(&high)).then_some(t)
    }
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

/// Where people sit in a tall car: how high its windows begin, and from where to where along it they are.
#[derive(Clone, Copy, Debug)]
struct Cab {
    belt: f32,
    back: f32,
    front: f32,
}

impl<K: Copy> Someone<K> {
    /// The place their body is about.
    fn place(&self) -> Vec3 {
        if let Pose::Seat(hips) = self.pose { hips } else { self.at }
    }

    /// Where to aim to hit the trunk.
    pub fn chest(&self) -> Vec3 {
        match self.pose {
            Pose::Standing | Pose::Kneeling => self.at + Vec3::Y * 1.2,
            Pose::Low(head) => self.at + Vec3::Y * (head - 0.25),
            Pose::Lying => self.at + Vec3::Y * 0.25,
            // Over the door, where the window is.
            Pose::Seat(hips) => hips + Vec3::Y * 0.48,
        }
    }

    fn hit(&self, from: Vec3, dir: Vec3) -> Option<(f32, Part)> {
        let head = |at: Vec3| ball(from, dir, at, HEAD_RADIUS).map(|t| (t, Part::Head));
        let nearer = |a: Option<(f32, Part)>, b: Option<(f32, Part)>| match (a, b) {
            (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
            (a, b) => a.or(b),
        };
        match self.pose {
            Pose::Standing | Pose::Kneeling => {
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
                let (neck, low, high) = match self.pose {
                    Pose::Kneeling => (self.at + forward(self.yaw) * BENT, KNEELS.0, KNEELS.1),
                    _ => (self.at, HEAD, TALLEST),
                };
                let head = capsule(from, dir, neck + Vec3::Y * low, neck + Vec3::Y * high, HEAD_RADIUS);
                nearer(head.map(|t| (t, Part::Head)), trunk)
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
            Pose::Seat(hips) => {
                let trunk = capsule(from, dir, hips + Vec3::Y * 0.08, hips + Vec3::Y * 0.43, TRUNK_RADIUS).map(|t| (t, Part::Chest));
                nearer(head(hips + Vec3::Y * 0.68), trunk)
            }
        }
    }
}

impl<K: Copy> Car<K> {
    /// The hips of whoever sits in this seat. `body` is where core has them; when that is not inside the car, somewhere in a saloon.
    pub fn hips(&self, seat: u8, body: Vec3) -> Vec3 {
        let off = body - self.at;
        let inside = off.dot(left(self.yaw)).abs() < self.half.x && off.dot(forward(self.yaw)).abs() < self.half.z;
        if inside && (0.2..self.half.y * 2.0).contains(&off.y) {
            return body;
        }
        let side = if seat.is_multiple_of(2) { BENCH.x } else { -BENCH.x };
        let ahead = if seat < 2 { BENCH.z } else { BENCH.z - REAR };
        self.at + left(self.yaw) * side + Vec3::Y * BENCH.y + forward(self.yaw) * ahead
    }

    /// The metal below the windows, and the windows with the roof. Something as narrow as a motorbike has no windows. In a tall car
    /// with people the windows are where they sit, and what is behind them is metal as high as ever.
    fn hit(&self, from: Vec3, dir: Vec3, cab: Option<Cab>) -> (Option<f32>, Option<f32>) {
        let (half, height) = (self.half, self.half.y * 2.0);
        let (low, sill, glass) = (0.22, sill(half), half.z * 0.55);
        let part = |up: (f32, f32), wide: f32, along: (f32, f32)| {
            let middle = self.at + Vec3::Y * (up.0 + up.1) / 2.0 + forward(self.yaw) * (along.0 + along.1) / 2.0;
            let half = Vec3::new(half.x * wide, (up.1 - up.0) / 2.0, (along.1 - along.0) / 2.0);
            (half.y > 0.0 && half.z > 0.0).then(|| upright_box(from, dir, middle, half, self.yaw)).flatten()
        };
        let Some(cab) = cab.filter(|c| c.belt < sill) else {
            let windows = (half.x >= 0.6).then(|| part((sill, height), 0.85, (-glass, glass))).flatten();
            return (part((low, sill), 1.0, (-half.z, half.z)), windows);
        };
        let metal = [part((low, cab.belt), 1.0, (-half.z, half.z)), part((cab.belt, sill), 1.0, (-half.z, cab.back))];
        (metal.into_iter().flatten().reduce(f32::min), part((cab.belt, height), 0.85, (-glass, cab.front.clamp(glass, half.z))))
    }

    /// Distance along a ray to the car, for finding cover behind it.
    pub fn reach(&self, from: Vec3, dir: Vec3) -> Option<f32> {
        let (body, cabin) = self.hit(from, dir, None);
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
    /// Where the people of a tall car sit. Of a low one the size says enough.
    fn cab(&self, car: &Car<K>) -> Option<Cab> {
        if sill(car.half) < TALL {
            return None;
        }
        let hips = self.people.iter().filter(|p| p.car == Some(car.id)).filter_map(|p| match p.pose {
            Pose::Seat(hips) => Some(hips - car.at),
            _ => None,
        });
        hips.fold(None, |cab: Option<Cab>, hips| {
            let along = hips.dot(forward(car.yaw));
            let one = Cab { belt: hips.y + BELT, back: along - BEHIND, front: along + AHEAD };
            Some(cab.map_or(one, |c| Cab { belt: c.belt.min(one.belt), back: c.back.min(one.back), front: c.front.max(one.front) }))
        })
    }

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
            let (body, cabin) = car.hit(from, dir, self.cab(car));
            if let Some(t) = body.filter(|t| *t < distance) {
                (distance, what) = (t, Struck::Car(car.id));
            }
            for t in car.doors.iter().flatten().filter_map(|d| d.hit(car.at, car.yaw, from, dir)) {
                if t < distance {
                    (distance, what) = (t, Struck::Car(car.id));
                }
            }
            if let Some(t) = cabin {
                windows.push((t, car.id));
            }
        }
        for one in self.people.iter().filter(|p| !skip.contains(&p.id) && near(p.place(), 2.5)) {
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
            // Between the eyes of somebody tall, and over everybody.
            (0.0, 1.78, Some(Part::Head)),
            (0.0, 1.9, None),
            (0.18, 1.7, None),
        ] {
            let hit = scene.shoot(&[], Vec3::new(x, y, 0.0), Vec3::Z, 60.0);
            let wanted = part.map_or(Struck::Nothing, |p| Struck::Person(7, p));
            assert_eq!(hit.what, wanted, "{x} {y}");
        }
        assert_eq!(scene.shoot(&[7], Vec3::Y, Vec3::Z, 60.0).what, Struck::Nothing, "nobody shoots himself");
    }

    /// From the side a shot at the head of a medic at a patient went past before their chest.
    #[test]
    fn the_head_of_somebody_who_kneels_is_low_and_ahead() {
        let solids = World::default();
        let medic = Someone { pose: Pose::Kneeling, yaw: 0.0, ..person(7, Vec3::new(20.0, 0.0, 0.0)) };
        let shot = |pose: Pose, y: f32, z: f32| {
            let scene = Scene { solids: &solids, people: &[Someone { pose, ..medic }], cars: &[] };
            scene.shoot(&[], Vec3::new(0.0, y, z), Vec3::X, 60.0).what
        };
        assert_eq!(shot(Pose::Kneeling, 1.47, 0.2), Struck::Person(7, Part::Head));
        assert_eq!(shot(Pose::Kneeling, 0.92, 0.0), Struck::Person(7, Part::Chest));
        assert_eq!((shot(Pose::Standing, 1.47, 0.2), shot(Pose::Kneeling, 1.75, 0.0)), (Struck::Nothing, Struck::Nothing));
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
        let car = Car { id: 9, at: Vec3::new(0.0, 0.0, 10.0), yaw: 0.0, half: Vec3::new(0.9, 0.74, 2.1), doors: Doors::default() };
        let driver = Someone { id: 1, at: car.at, yaw: 0.0, pose: Pose::Seat(car.hips(0, car.at)), car: Some(9) };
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

    /// The driver of an ambulance, a fire engine, a tow truck and a box truck, by the sizes and the seats of the real ones. The windows
    /// of such a car are much lower than its roof lets one think.
    /// An officer behind the open door of their car: safe while down, but not when they come up.
    #[test]
    fn an_open_door_stops_what_comes_below_its_window() {
        let solids = World::from_boxes(vec![]);
        let door = Leaf { hinge: Vec2::new(0.86, 0.95), edge: Vec2::new(1.85, 0.5), low: 0.2, high: 0.99 };
        let mut car = Car { id: 9, at: Vec3::ZERO, yaw: 0.0, half: Vec3::new(0.95, 0.83, 2.43), doors: [Some(door), None, None, None] };
        let from = Vec3::new(1.45, 1.4, 15.0);
        let shot = |car: Car<u32>, pose: Pose, high: f32| {
            let officer = Someone { pose, ..person(1, Vec3::new(1.45, 0.0, 0.1)) };
            let to = officer.at + Vec3::Y * high;
            Scene { solids: &solids, people: &[officer], cars: &[car] }.shoot(&[], from, (to - from).normalize(), 40.0).what
        };
        assert_eq!(shot(car, Pose::Kneeling, 0.6), Struck::Car(9));
        assert!(matches!(shot(car, Pose::Standing, 1.25), Struck::Person(1, _)), "over the metal, through the window");
        // Out from behind it: the muzzle is right at the door.
        let (muzzle, out) = (Vec3::new(1.45, 0.9, 0.3), Vec3::Z);
        assert_eq!(Scene { solids: &solids, people: &[], cars: &[car] }.shoot(&[], muzzle, out, 40.0).what, Struck::Nothing);
        car.doors = Doors::default();
        assert!(matches!(shot(car, Pose::Kneeling, 0.6), Struck::Person(1, _)), "shut or torn off");
    }

    #[test]
    fn whoever_sits_in_a_tall_car_is_hit_through_its_windows() {
        let solids = World::default();
        for (half, hips) in [
            (Vec3::new(1.1, 1.475, 3.15), Vec3::new(0.5, 1.02, 1.2)),
            (Vec3::new(1.25, 1.6, 4.2), Vec3::new(0.75, 1.35, 2.95)),
            (Vec3::new(1.18, 1.35, 3.35), Vec3::new(0.55, 1.1, 1.95)),
            (Vec3::new(1.236, 1.7, 3.808), Vec3::new(0.6, 1.45, 2.6)),
        ] {
            for yaw in [0.0, 1.1, -2.6] {
                let car = Car { id: 9, at: Vec3::new(40.0, 0.3, -7.0), yaw, half, doors: Doors::default() };
                let world = |p: Vec3| car.at + left(yaw) * p.x + Vec3::Y * p.y + forward(yaw) * p.z;
                let seat = |id: u32, x: f32| {
                    let body = world(hips * Vec3::new(x, 1.0, 1.0));
                    Someone { id, at: car.at, yaw, pose: Pose::Seat(car.hips(id as u8, body)), car: Some(9) }
                };
                let crew = [seat(0, 1.0), seat(1, -1.0)];
                let scene = Scene { solids: &solids, people: &crew, cars: &[car] };
                let shot = |from: Vec3, to: Vec3| scene.shoot(&[], world(from), (world(to) - world(from)).normalize(), 90.0);
                let eye = 1.4;
                // Head and chest, from each side and through the windscreen.
                for up in [0.55, 0.68] {
                    for (who, x) in [(0, 1.0), (1, -1.0)] {
                        let to = Vec3::new(hips.x * x, hips.y + up, hips.z);
                        for from in [Vec3::new(9.0 * x, eye, hips.z + 1.0), Vec3::new(1.5 * x, eye, half.z + 9.0)] {
                            let hit = shot(from, to);
                            let right = matches!(hit.what, Struck::Person(p, _) if p == who) && hit.through == Some(9);
                            assert!(right, "{half} {yaw}: seat {who} from {from} at {to}: {hit:?}");
                        }
                    }
                }
                // Not through the door below the window, nor from behind through all that is in the back.
                assert_eq!(shot(Vec3::new(9.0, 0.9, hips.z), Vec3::new(0.0, 0.9, hips.z)).what, Struck::Car(9));
                let chest = Vec3::new(hips.x, hips.y + 0.48, hips.z);
                assert_eq!(shot(Vec3::new(hips.x, eye, -half.z - 9.0), chest).what, Struck::Car(9), "{half}");
                // The glass and the metal still stop what is meant for somebody else.
                let far = person(5, world(Vec3::new(-6.0, 0.0, hips.z - 0.4)));
                let people = [crew[0], crew[1], far];
                let scene = Scene { solids: &solids, people: &people, cars: &[car] };
                let from = world(Vec3::new(9.0, hips.y + 0.47, hips.z - 0.4));
                assert_eq!(scene.shoot(&[], from, -left(yaw), 90.0).what, Struck::Car(9));
            }
        }
    }

    /// Without anybody inside a tall car is what it was: soldiers and those behind cover count on it.
    #[test]
    fn an_empty_van_is_metal_and_glass_as_before() {
        let solids = World::default();
        let car = Car { id: 9, at: Vec3::ZERO, yaw: 0.0, half: Vec3::new(1.1, 1.475, 3.15), doors: Doors::default() };
        let scene = Scene { solids: &solids, people: &[], cars: &[car] };
        for (y, z, hits) in [(1.5, 3.0, true), (1.9, 3.0, false), (1.9, 1.5, true), (3.1, 0.0, false)] {
            let hit = scene.shoot(&[], Vec3::new(9.0, y, z), Vec3::NEG_X, 60.0).what == Struck::Car(9);
            assert_eq!(hit, hits, "{y} {z}");
        }
    }
}
