//! Walking: straight there when nothing is in the way, else round it on a small grid. The same rules as the police use.

use crate::{Plan, ahead, right};
use glam::{Vec2, Vec3};
use oc_city::{
    collide::World,
    ways::{HIGH, LOW, Outline, RADIUS, REACH, Search},
};

const REPLAN: f64 = 1.5;

pub fn stands(world: &World, feet: f32, p: Vec2, cars: &[Plan]) -> bool {
    world.walks(p, RADIUS) && cars.iter().all(|c| !c.holds(p, RADIUS)) && world.slide(p, RADIUS, feet + LOW, feet + HIGH).1.is_none()
}

/// Whether somebody can walk straight from `from` (feet) to `to`.
pub fn clear(world: &World, from: Vec3, to: Vec2, cars: &[Plan]) -> bool {
    let a = Vec2::new(from.x, from.z);
    let way = to - a;
    let far = way.length();
    if far < 0.05 {
        return true;
    }
    let dir = Vec3::new(way.x / far, 0.0, way.y / far);
    cars.iter().all(|c| c.holds(a, RADIUS) || !c.cuts(a, to, RADIUS))
        // A sweep does not see a wall that is nearer than its radius at the start, so a thin one goes along.
        && [(0.65, 0.8), (1.4, 0.8), (1.0, 0.1)]
            .iter()
            .all(|(h, wide)| world.sweep(from + Vec3::Y * *h, dir, far, RADIUS * wide) >= far - 0.01)
        && (1..=(far / 4.0) as i32).all(|i| {
            let p = a + way / far * (i as f32 * 4.0);
            world.walks(p, 0.0)
        })
}

fn near(from: Vec3, cars: &[Plan]) -> impl Iterator<Item = &Plan> {
    cars.iter().filter(move |c| c.at.distance(Vec2::new(from.x, from.z)) < REACH)
}
fn begin(world: &World, from: Vec3, to: Vec2, cars: &[Plan]) -> Search {
    let outline = |c: &Plan| Outline { at: c.at, right: right(c.yaw), ahead: ahead(c.yaw), half: c.half };
    Search::new(world, from, to, near(from, cars).map(outline).collect())
}
fn corners(search: &Search, world: &World, cars: &[Plan]) -> Vec<Vec2> {
    let near: Vec<Plan> = near(search.from, cars).copied().collect();
    search.corners(|a, b| clear(world, Vec3::new(a.x, search.from.y, a.y), b, &near))
}

/// A way round what is between. If `to` cannot be reached, it leads to the reachable place nearest to it.
pub fn find(world: &World, from: Vec3, to: Vec2, cars: &[Plan]) -> Vec<Vec2> {
    let mut search = begin(world, from, to, cars);
    search.go_on(world, u32::MAX);
    corners(&search, world, cars)
}

/// One person's way to a goal that may move.
#[derive(Clone, Debug, Default)]
pub struct Walker {
    way: Vec<Vec2>,
    /// The next way, while it is looked for: more than one step only with [`World::patience`].
    search: Option<Box<Search>>,
    goal: Vec2,
    looked_at: f64,
    planned_at: f64,
    straight: bool,
    last: Vec2,
    stuck: f32,
}
impl Walker {
    /// The direction to walk now, of length 1, or zero when there. `plans` is how many searches, or pieces of them, may
    /// still be made this frame.
    pub fn way(&mut self, world: &World, cars: &[Plan], at: Vec3, to: Vec2, now: f64, dt: f32, plans: &mut u32) -> Vec2 {
        let p = Vec2::new(at.x, at.z);
        if p.distance(to) < 0.25 {
            (self.way, self.search) = (vec![], None);
            return Vec2::ZERO;
        }
        self.stuck = if p.distance(self.last) < 0.5 * dt { self.stuck + dt } else { (self.stuck - dt).max(0.0) };
        self.last = p;
        let moved = self.goal.distance(to) > 1.5;
        if moved || now - self.looked_at > 0.3 {
            (self.straight, self.looked_at) = (clear(world, at, to, cars), now);
        }
        if self.straight && self.stuck < 0.6 {
            (self.goal, self.way, self.search) = (to, vec![], None);
            return (to - p).normalize_or_zero();
        }
        let stale = now - self.planned_at > REPLAN;
        let wanted = self.search.is_none() && stale;
        if (self.way.is_empty() || moved && stale || self.stuck > 0.6 || now - self.planned_at > 6.0) && wanted && *plans > 0 {
            self.search = Some(Box::new(begin(world, at, to, cars)));
            (self.goal, self.planned_at, self.stuck) = (to, now, 0.0);
        }
        if let Some(search) = self.search.as_mut().filter(|_| *plans > 0) {
            *plans -= 1;
            if search.go_on(world, world.patience.unwrap_or(u32::MAX)) {
                self.way = corners(search, world, cars);
                // Whoever has walked on since it began may have to go back to where it begins.
                let begins = search.from;
                if begins != at && self.way.first().is_some_and(|q| !clear(world, at, *q, cars)) {
                    self.way.insert(0, Vec2::new(begins.x, begins.z));
                }
                (self.search, self.stuck) = (None, 0.0);
            }
        }
        while self.way.first().is_some_and(|q| q.distance(p) < 0.15) {
            self.way.remove(0);
        }
        self.way.first().map_or(Vec2::ZERO, |q| (*q - p).normalize_or_zero())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb};

    #[test]
    fn a_soldier_walks_round_a_house_and_a_car() {
        let house = Obb::new(Vec3::new(0.0, 3.0, 10.0), Vec3::new(16.0, 6.0, 6.0), 0.0, 0.0, Kind::Solid);
        let world = World::from_boxes(vec![house]);
        let cars = [Plan { at: Vec2::new(10.0, 10.0), yaw: 0.0, half: Vec2::new(1.1, 2.4) }];
        let (mut at, to, dt) = (Vec3::ZERO, Vec2::new(1.0, 20.0), 1.0 / 30.0);
        assert!(!clear(&world, at, to, &cars));
        let mut me = Walker::default();
        let mut seconds = 0.0;
        while Vec2::new(at.x, at.z).distance(to) > 0.4 && seconds < 20.0 {
            seconds += dt as f64;
            let way = me.way(&world, &cars, at, to, 10.0 + seconds, dt, &mut 1);
            at += Vec3::new(way.x, 0.0, way.y) * 4.3 * dt;
            let p = Vec2::new(at.x, at.z);
            assert!(!cars[0].holds(p, 0.0), "in the car at {p}");
            assert!(world.slide(p, 0.2, 0.5, 1.5).1.is_none(), "in the wall at {p}");
        }
        assert!(seconds < 10.0, "took {seconds} s");
    }
}
