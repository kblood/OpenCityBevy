//! From the driving step, through the actual contact solver, to the point on each car's skin.

use super::*;
use crate::{
    collide::{Kind, Obb},
    sim::{Auto, Sim, TICK},
};
use bevy::prelude::Entity;
use oc_contract::Motion;
use oc_vehicles::{damage::Damage, dent::face, facts};
use std::f32::consts::{FRAC_PI_2, PI};

fn model() -> Model {
    Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cars/mote_hatch.json")).unwrap()
}

fn auto(m: &Model, id: u32, at: Vec3, yaw: f32, velocity: Vec2) -> Auto {
    let mut car = Car::new(at, yaw);
    car.set_middle(m, at, yaw);
    car.velocity = velocity;
    Auto {
        entity: Entity::from_raw_u32(id).unwrap(),
        model: 0,
        car,
        bike: None,
        pedals: Pedals::default(),
        motion: if velocity == Vec2::ZERO { Motion::Still } else { Motion::Free },
        driven: true,
        coasting: false,
        moved: false,
    }
}

fn check(m: &Model, local: Vec3, outward: Vec3, speed: f32) -> Vec3 {
    let f = facts::of(&m.id);
    let (at, way) = face(f, local);
    let mut damage = Damage::default();
    damage.crash(f, at, way, speed);
    let d = damage.dents[0];
    assert_eq!(d.way, -outward, "{local:?}");
    let middle = Vec3::Z * f.middle();
    assert!(((d.at - middle).dot(outward) - f.half().dot(outward.abs())).abs() < 0.002, "{d:?}");
    d.at
}

#[test]
fn walls_and_narrow_posts_reach_the_correct_face_even_when_lowered() {
    let m = model();
    for yaw in [0.0, 0.73, -FRAC_PI_2] {
        let turn = Quat::from_rotation_y(yaw);
        for side in [Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_X] {
            let tangent = Vec3::new(side.z, 0.0, -side.x);
            let half = if side.z == 0.0 { m.half().x } else { m.half().y };
            for (width, offset) in [(12.0, 0.0), (0.18, 0.53)] {
                let centre = turn * (side * (half + 0.12) + tangent * offset) + Vec3::Y;
                let size = side.abs() * 0.18 + tangent.abs() * width + Vec3::Y * 2.0;
                let world = World::from_boxes(vec![Obb::new(centre, size, yaw, 0.0, Kind::Solid)]);
                let v = turn * side * 10.0;
                let mut a = auto(&m, 1, Vec3::ZERO, yaw, Vec2::new(v.x, v.z));
                a.car.worn.drop = 0.06;
                let mut sim = Sim::default();
                sim.autos.push(a);
                sim.step(std::slice::from_ref(&m), &world, Vec2::ZERO, TICK);
                let h = sim.hits[0];
                let at = check(&m, h.local[0], side, h.speed);
                let offset_now = (at - Vec3::Z * Car::ahead(&m)).dot(tangent);
                assert!((at.y - 0.66).abs() < 0.001 && (offset_now - offset).abs() < 0.02, "{h:?}");
            }
        }
    }
}

#[test]
fn a_post_at_one_front_corner_leaves_the_hit_there() {
    let m = model();
    for left in [-1.0, 1.0] {
        let post = Vec3::new(left * (m.half().x - 0.03), 1.0, m.half().y + 0.13);
        let world = World::from_boxes(vec![Obb::new(post, Vec3::new(0.2, 2.0, 0.2), 0.0, 0.0, Kind::Solid)]);
        let mut sim = Sim::default();
        sim.autos.push(auto(&m, 1, Vec3::ZERO, 0.0, Vec2::Y * 10.0));
        sim.step(std::slice::from_ref(&m), &world, Vec2::ZERO, TICK);
        let h = sim.hits[0];
        let at = check(&m, h.local[0], Vec3::Z, h.speed);
        assert!(at.x * left > 0.75, "{at:?}");
    }
}

#[test]
fn a_lighter_rebound_does_not_move_the_hardest_blow_to_the_back() {
    let m = model();
    let wall = |z| Obb::new(Vec3::new(0.0, 1.0, z), Vec3::new(10.0, 2.0, 0.2), 0.0, 0.0, Kind::Solid);
    // At the nose 15 cm of overlap, behind the boot 8 cm of room. Separating the nose brings
    // the boot against the second wall at only 1.8 m/s.
    let world = World::from_boxes(vec![wall(m.z[1] - 0.05), wall(m.z[0] - 0.18)]);
    let mut car = Car::new(Vec3::ZERO, 0.0);
    car.velocity = Vec2::Y * 10.0;
    car.collide(&m, &world);
    assert!(car.velocity.length() < 0.01 && car.impact > 9.9 && car.touched.y > 1.8, "{car:?}");
}

#[test]
fn both_cars_keep_their_own_contact_in_reverse_and_in_motion() {
    let m = model();
    for sign in [-1.0, 1.0] {
        for (yaw, side) in [(0.0, Vec3::NEG_Z), (PI, Vec3::Z), (FRAC_PI_2, Vec3::X), (-FRAC_PI_2, Vec3::NEG_X)] {
            for speed in [0.0, 6.0] {
                let span = if side.z == 0.0 { m.half().x } else { m.half().y };
                let at = Vec3::Z * sign * (m.half().y + span + 0.02);
                let mut sim = Sim::default();
                sim.autos.push(auto(&m, 1, Vec3::ZERO, 0.0, Vec2::Y * sign * 12.0));
                sim.autos.push(auto(&m, 2, at, yaw, -Vec2::Y * sign * speed));
                sim.step(std::slice::from_ref(&m), &World::default(), Vec2::ZERO, TICK);
                let h = sim.hits[0];
                assert_eq!(h.other, Some(sim.autos[1].entity));
                check(&m, h.local[0], Vec3::Z * sign, h.speed * 0.5);
                check(&m, h.local[1], side * sign, h.speed * 0.5);
            }
        }
    }
}

#[test]
fn two_fast_cars_can_pass_the_world_point_before_the_frame_ends() {
    let m = model();
    let mut sim = Sim::default();
    sim.autos.push(auto(&m, 1, Vec3::ZERO, 0.0, Vec2::Y * 44.0));
    sim.autos.push(auto(&m, 2, Vec3::Z * (m.size[2] + 0.02), 0.0, Vec2::Y * 32.0));
    sim.step(std::slice::from_ref(&m), &World::default(), Vec2::ZERO, 0.1);
    let h = sim.hits[0];
    assert!(sim.autos[0].car.middle(&m).z > h.at.z, "the world point would now dent the boot");
    check(&m, h.local[0], Vec3::Z, h.speed * 0.5);
    check(&m, h.local[1], Vec3::NEG_Z, h.speed * 0.5);
}
