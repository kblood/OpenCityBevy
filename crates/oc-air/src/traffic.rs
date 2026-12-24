//! Now and then somebody else is in the air: a plane that crosses the city, lands, stands on the apron and leaves again, or a
//! helicopter that visits a roof. They follow a line of points; nothing is simulated until something hits them.

use crate::{
    GRAVITY, ahead, flat,
    flight::{Controls, Craft},
    places::{PADS, RUNWAY, RUNWAY_X, TAXI_X},
    spec::Spec,
    turn_between,
};
use glam::{Quat, Vec2, Vec3};

/// A point of a way, and the speed there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: Vec3,
    pub speed: f32,
    /// Seconds to stay there, with the engine off if it is long.
    pub stay: f32,
}

const fn by(x: f32, y: f32, z: f32, speed: f32) -> Point {
    Point { at: Vec3::new(x, y, z), speed, stay: 0.0 }
}
const fn wait(x: f32, y: f32, z: f32, stay: f32) -> Point {
    Point { at: Vec3::new(x, y, z), speed: 0.0, stay }
}

/// The highest roof is at 110 m.
const OVER_CITY: f32 = 150.0;
const DOWNTOWN: Vec2 = Vec2::new(476.0, 51.0);

/// Who may come: model, paint, way. `place` picks the visitor's parking place or roof.
pub fn visitor(pick: u32) -> (&'static str, u32, Vec<Point>) {
    let roofs: Vec<Vec3> = PADS.iter().filter(|p| p.name == "ROOFTOP PAD").map(|p| p.at).collect();
    let place = (pick / 7) as usize;
    let paint = [0xe0ddd0, 0x8fa3b0, 0xd9a02c, 0x3d6fb0][(pick / 3) as usize % 4];
    match pick % 3 {
        0 | 1 => {
            let model = if pick.is_multiple_of(3) { "plover_plane" } else { "courier_twin" };
            let spec = Spec::built_in(model);
            // The big one comes in faster, so it lands longer.
            (model, paint, plane(spec.cruise, spec.stall() * 1.25, place.is_multiple_of(2)))
        }
        _ => ("kestrel_heli", paint, heli(roofs[place % roofs.len()])),
    }
}

fn plane(cruise: f32, slow: f32, over_city: bool) -> Vec<Point> {
    let (x, end) = (RUNWAY_X, RUNWAY.y);
    let taxi = 7.0;
    let mut way = if over_city {
        vec![by(1300.0, OVER_CITY, -260.0, cruise), by(300.0, OVER_CITY, -200.0, cruise), by(-560.0, 110.0, 420.0, cruise)]
    } else {
        vec![by(-200.0, 120.0, -1250.0, cruise), by(-520.0, 110.0, -500.0, cruise), by(-560.0, 100.0, 420.0, cruise)]
    };
    way.extend([
        // Base leg and final, against the usual wind from the south.
        by(-660.0, 80.0, 780.0, cruise * 0.9),
        by(x, 52.0, 820.0, slow * 1.15),
        by(x, 24.0, 460.0, slow),
        by(x, 1.4, end - 25.0, slow),
        by(x, 0.0, end - 60.0, slow * 0.9),
        by(x, 0.0, -140.0, taxi),
        by(x + 3.0, 0.0, -170.0, 4.0),
        by(TAXI_X, 0.0, -175.0, 4.0),
        by(TAXI_X, 0.0, -100.0, taxi),
        by(TAXI_X, 0.0, -4.0, 4.0),
        wait(-838.0, 0.0, 0.0, 50.0),
        by(TAXI_X, 0.0, 6.0, 3.5),
        by(TAXI_X, 0.0, 100.0, taxi),
        by(TAXI_X, 0.0, 166.0, 4.0),
        by(x + 4.0, 0.0, 176.0, 3.5),
        wait(x, 0.0, 150.0, 3.0),
        by(x, 0.0, -20.0, slow * 1.05),
        by(x, 22.0, -200.0, slow * 1.2),
        by(x, 70.0, -600.0, cruise),
        by(-1000.0, 120.0, -1350.0, cruise),
    ]);
    way
}

fn heli(roof: Vec3) -> Vec<Point> {
    let over = roof + Vec3::Y * 24.0;
    let city = Vec2::new(100.0, -120.0);
    let near = flat(roof) + (city - flat(roof)).normalize() * 90.0;
    // It climbs out on the side where the towers are not.
    let away = flat(roof) + (flat(roof) - DOWNTOWN).normalize() * 170.0;
    vec![
        by(-1300.0, 130.0, 700.0, 28.0),
        by(-700.0, 135.0, 300.0, 28.0),
        by(city.x, 140.0, city.y, 26.0),
        by(near.x, 100.0, near.y, 16.0),
        Point { at: over, speed: 0.5, stay: 1.5 },
        Point { at: roof, speed: 0.0, stay: 45.0 },
        Point { at: over, speed: 0.5, stay: 0.5 },
        by(away.x, 135.0, away.y, 20.0),
        by(250.0, OVER_CITY, -1350.0, 30.0),
    ]
}

/// One visitor on its way.
#[derive(Clone, Debug)]
pub struct Flight {
    pub way: Vec<Point>,
    next: usize,
    stayed: f32,
    pub at: Vec3,
    pub yaw: f32,
    speed: f32,
    climb: f32,
    bank: f32,
    pitch: f32,
    rotor: f32,
    heli: bool,
    /// How long somebody has been in its way.
    held: f32,
}

/// Seconds a pilot waits for somebody in the way.
const PATIENCE: f32 = 30.0;

impl Flight {
    pub fn new(spec: &Spec, way: Vec<Point>) -> Flight {
        let to = way[1].at - way[0].at;
        Flight {
            next: 1,
            stayed: 0.0,
            at: way[0].at,
            yaw: to.x.atan2(to.z),
            speed: way[0].speed,
            climb: 0.0,
            bank: 0.0,
            pitch: 0.0,
            rotor: 1.0,
            heli: spec.is_heli(),
            held: 0.0,
            way,
        }
    }

    pub fn done(&self) -> bool {
        self.next >= self.way.len()
    }
    /// Standing with its engine off, so that somebody could look at it.
    pub fn rests(&self) -> bool {
        self.stayed > 5.0
    }

    /// The place that has to be free before it goes on, and how far round it: ahead of a plane that taxies, and under a helicopter
    /// that comes down. A plane that lands or takes off cannot stop.
    pub fn needs(&self, spec: &Spec) -> Option<(Vec3, f32)> {
        let goal = self.way.get(self.next)?;
        if self.heli {
            let lands = goal.stay > 20.0 && flat(goal.at).distance(flat(self.at)) < 3.0 && self.at.y > goal.at.y + 1.5;
            return lands.then(|| (goal.at, spec.reach()));
        }
        let taxies = self.at.y < 0.05 && self.speed < 9.0 && self.stayed == 0.0;
        taxies.then(|| {
            let half = self.speed * self.speed / 14.4;
            let to = ahead(self.yaw) * (spec.size.z / 2.0 + half + 1.5);
            (self.at + Vec3::new(to.x, 0.0, to.y), half + 2.0)
        })
    }

    /// Instead of [`Flight::step`] while its place is taken. After a while a helicopter leaves again.
    pub fn hold(&mut self, dt: f32) {
        self.held += dt;
        self.speed = (self.speed - 3.6 * dt).max(0.0);
        self.climb -= self.climb * (3.0 * dt).min(1.0);
        let way = ahead(self.yaw) * self.speed * dt;
        self.at += Vec3::new(way.x, self.climb * dt, way.y);
        if self.heli && self.held > PATIENCE {
            (self.next, self.held) = (self.next + 1, 0.0);
        }
    }
    /// The pilot of a plane leaves it where it stands.
    pub fn gave_up(&self) -> bool {
        self.held > PATIENCE
    }

    pub fn step(&mut self, dt: f32) {
        self.held = 0.0;
        let Some(&goal) = self.way.get(self.next) else { return };
        let from = self.way[self.next - 1].at;
        let (here, to) = (flat(self.at), flat(goal.at));
        let leg = to - flat(from);
        let left = to.distance(here);
        let upright = leg.length() < 1.0;

        // Speed: slow down in time for the point.
        let hard = if self.heli { 3.0 } else { 3.6 };
        let top = if upright { 0.0 } else { goal.speed.max(self.way[self.next - 1].speed) };
        let most = (goal.speed * goal.speed + 2.0 * hard * 0.7 * left).sqrt();
        let want = if upright { 0.0 } else { top.max(3.0).min(most).max(if goal.stay > 0.0 { (left * 0.8).min(1.2) } else { 0.0 }) };
        // Close to where it stops it turns first, or it would circle the place for ever.
        let astray = turn_between(self.yaw, (to - here).x.atan2((to - here).y));
        let want = if goal.stay > 0.0 && left < 12.0 && left > 0.4 { want * astray.cos().max(0.15) } else { want };
        self.speed += (want - self.speed).clamp(-hard * dt, hard * 0.8 * dt);

        // Course: towards a place on the leg's line some way ahead, never turning tighter than it could.
        let was = self.yaw;
        if !upright && left > 0.4 {
            let along = leg.normalize();
            let done = (here - flat(from)).dot(along) + (self.speed * 2.2).clamp(4.0, 70.0);
            // Past a place where it wants to stop it comes back.
            let aim = flat(from) + along * if goal.stay > 0.0 { done.min(leg.length()) } else { done } - here;
            let sharp = if self.at.y - goal.at.y.min(from.y) < 0.5 && !self.heli { 0.9 } else { GRAVITY * 0.7 / self.speed.max(8.0) };
            let aim = if goal.stay > 0.0 && left < 12.0 { to - here } else { aim };
            self.yaw += turn_between(self.yaw, aim.x.atan2(aim.y)).clamp(-sharp * dt, sharp * dt);
        }
        let turning = turn_between(was, self.yaw) / dt.max(1e-4);

        // Height: at the goal's height when it gets there.
        // Surface legs can follow the water below the airfield's zero-height runway.
        let floor = from.y.min(goal.at.y).min(0.0);
        let rise = goal.at.y - self.at.y;
        let climb = if upright {
            rise.clamp(-2.6, 3.0).clamp(-0.5 - rise.abs(), 0.5 + rise.abs())
        } else {
            (rise / (left / self.speed.max(1.0)).max(0.4)).clamp(-7.0, 7.0)
        };
        self.climb += (climb - self.climb) * (1.8 * dt).min(1.0);
        if self.at.y <= floor && self.climb < 0.0 || self.rests() {
            self.climb = 0.0;
        }

        let way = ahead(self.yaw) * self.speed * dt;
        self.at += Vec3::new(way.x, self.climb * dt, way.y);
        if self.at.y < floor || upright && goal.stay > 0.0 && rise.abs() < 0.03 {
            self.at.y = goal.at.y.max(floor);
        }

        // How it leans.
        let flies = f32::from(self.speed > 12.0 || self.heli && !self.rests());
        let lean = (turning * self.speed / GRAVITY).atan().clamp(-0.7, 0.7) * flies;
        self.bank += (lean - self.bank) * (2.5 * dt).min(1.0);
        let dip = if self.heli { (want - self.speed) * 0.02 + self.speed * 0.006 } else { -(self.climb / self.speed.max(12.0)) - 0.03 };
        self.pitch += (dip.clamp(-0.3, 0.3) * flies - self.pitch) * (2.0 * dt).min(1.0);

        // Next point: past it, or there and stayed long enough.
        if goal.stay > 0.0 || upright {
            let there = left < 1.2 && rise.abs() < 0.6 && self.speed < 1.5;
            if there {
                self.speed = 0.0;
                self.stayed += dt;
            }
            let off = goal.stay > 20.0 && self.stayed > 4.0 && self.stayed < goal.stay - 5.0;
            self.rotor = (self.rotor + if off { -dt / 5.0 } else { dt / 4.0 }).clamp(0.0, 1.0);
            if there && self.stayed >= goal.stay {
                (self.next, self.stayed) = (self.next + 1, 0.0);
            }
        } else if left < 3.0 || (here - to).dot(leg) > 0.0 {
            self.next += 1;
        }
    }

    pub fn velocity(&self) -> Vec3 {
        let v = ahead(self.yaw) * self.speed;
        Vec3::new(v.x, self.climb, v.y)
    }

    /// The same as a real aircraft: for the drawing, and for what falls when somebody hits it.
    pub fn craft(&self) -> Craft {
        Craft {
            turn: Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch) * Quat::from_rotation_z(-self.bank),
            velocity: self.velocity(),
            lever: 0.7,
            rotor: self.rotor,
            engine: self.rotor > 0.3,
            touching: self.climb.abs() < 0.2 && self.speed < 20.0 && !self.heli,
            sticks: Controls { bank: self.bank, ..Default::default() },
            ..Craft::new(self.at, self.yaw)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places;
    use oc_city::collide::{Kind, Obb, World};

    #[test]
    fn a_seaplane_can_taxi_on_a_surface_below_runway_height() {
        let spec = Spec::built_in("pelican_seaplane");
        let sea = -2.0;
        let mut visit = Flight::new(&spec, vec![by(740.0, sea, -120.0, 3.5), by(740.0, sea, 30.0, 3.5)]);
        for _ in 0..30 {
            visit.step(1.0 / 30.0);
        }
        assert_eq!(visit.at.y, sea);
        assert!(visit.at.z > -117.0);
    }

    #[test]
    fn a_helicopter_does_not_land_on_somebody_and_leaves_in_the_end() {
        let (model, _, way) = visitor(2);
        let spec = Spec::built_in(model);
        let mut f = Flight::new(&spec, way);
        let (dt, mut t) = (1.0 / 30.0, 0.0);
        let (mut waited, mut lowest) = (0.0, f32::MAX);
        while !f.done() {
            t += dt;
            assert!(t < 420.0, "it never leaves: {f:?}");
            if let Some((at, round)) = f.needs(&spec) {
                assert!(round > 3.0 && f.at.y > at.y + 15.0, "it waits high over the roof: {f:?}");
                f.hold(dt);
                waited += dt;
            } else {
                f.step(dt);
            }
            lowest = lowest.min(f.at.y);
            assert!(!f.rests() || f.way[f.next].stay < 5.0);
        }
        assert!((PATIENCE..PATIENCE + 1.0).contains(&waited) && lowest > 20.0, "{waited} {lowest}");
    }

    #[test]
    fn visitors_come_land_and_leave_without_touching_anything() {
        // The highest house of the city stands downtown.
        let mut solids: Vec<Obb> = places::solids().collect();
        solids.push(Obb::new(Vec3::new(476.0, 55.0, 51.0), Vec3::new(40.0, 110.0, 40.0), 0.0, 0.0, Kind::Solid));
        let world = World::from_boxes(solids);
        let dt = 1.0 / 30.0;
        for pick in 0..28 {
            let (model, _, way) = visitor(pick);
            let spec = Spec::built_in(model);
            let mut f = Flight::new(&spec, way);
            let (mut t, mut rested, mut on_runway) = (0.0, 0.0, 0.0f32);
            while !f.done() {
                let before = f.at;
                f.step(dt);
                t += dt;
                assert!(t < 420.0, "{pick} {model} never leaves: {f:?}");
                assert!(f.at.is_finite() && f.at.distance(before) < 3.0 && f.at.y > -0.01, "{pick} {model}: {f:?}");
                rested += if f.rests() { dt } else { 0.0 };
                let p = flat(f.at);
                if !spec.is_heli() && f.at.y < 0.05 && f.speed > 9.0 {
                    on_runway += dt;
                    assert!((p.x - RUNWAY_X).abs() < 6.0 && p.y.abs() < RUNWAY.y, "{pick} {model} rolls beside the runway: {f:?}");
                }
                // The hull; roofs are met only by who lands on them.
                let free = world.slide(p, spec.size.z / 2.0 - 0.5, f.at.y + 0.5, f.at.y + 2.0).1.is_none();
                assert!(free, "{pick} {model} hits something: {f:?}");
                assert!(p.cmpgt(Vec2::splat(-1500.0)).all(), "{pick} {model} got lost: {f:?}");
            }
            assert!(rested > 20.0, "{pick} {model} stands a while: {rested}");
            assert!(spec.is_heli() || on_runway > 5.0, "{pick} {model}: {on_runway}");
        }
    }
}
