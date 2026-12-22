//! Shapes, steps, poses, blows and falls, without Bevy.

use glam::{Affine3A, Quat, Vec2, Vec3, Vec3Swizzles};
use oc_city::collide::{Kind as Solid, Obb, World};
use oc_figures::{
    acts::Doing,
    body,
    figure::{Figure, Now, Seat},
    limp::{Bumper, Limp},
    looks::{Kind, Looks},
    rig::*,
    sculpt::Batch,
};
use std::f32::consts::PI;

const DT: f32 = 1.0 / 60.0;

fn now(solids: &World) -> Now<'_> {
    Now {
        at: Vec3::ZERO,
        yaw: 0.0,
        velocity: Vec3::ZERO,
        doing: Doing::Move,
        wields: "",
        crouch: false,
        lean: 0.0,
        seat: None,
        target: None,
        dt: DT,
        solids,
        cars: &[],
    }
}

fn person(seed: u32) -> Figure {
    Figure::new(Looks::new(Kind::Civilian, seed), seed as f32)
}

fn stairs(up: bool) -> World {
    let steps = (0..30).map(|i| {
        let high = 0.17 * if up { i + 1 } else { 30 - i } as f32;
        Obb::new(Vec3::new(0.0, high / 2.0, 1.0 + 0.30 * i as f32), Vec3::new(4.0, high, 0.30), 0.0, 0.0, Solid::Floor)
    });
    World::from_boxes(steps.collect())
}

fn slope() -> World {
    World::from_boxes(vec![Obb::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(30.0, 4.0, 30.0), 0.0, 0.3, Solid::Floor)])
}

// ---- shapes -------------------------------------------------------------------------------------------------------------

#[test]
fn everybody_is_made_of_few_triangles() {
    for kind in Kind::ALL {
        for seed in 0..60 {
            let [near, far] = Figure::new(Looks::new(kind, seed), 0.0).triangles();
            assert!((250..=620).contains(&near), "{kind:?} {seed}: {near} near");
            assert!((40..=90).contains(&far), "{kind:?} {seed}: {far} far");
        }
    }
}

#[test]
fn a_seed_is_always_the_same_person_and_seeds_differ() {
    let crowd: Vec<Looks> = (0..60).map(|s| Looks::new(Kind::Civilian, s)).collect();
    assert!(crowd.iter().enumerate().all(|(s, l)| *l == Looks::new(Kind::Civilian, s as u32)));
    let twins = crowd.iter().enumerate().flat_map(|(i, a)| crowd[..i].iter().filter(move |b| a == *b)).count();
    assert_eq!(twins, 0);
    let women = crowd.iter().filter(|l| l.woman).count();
    assert!((18..=42).contains(&women), "{women} women of 60");
    // The player keeps the face and changes the clothes.
    let (a, b) = (Looks::new(Kind::Player, 0), Looks::new(Kind::Player, 7));
    assert!(a.skin == b.skin && a.hair == b.hair && a.size == b.size && a != b);
}

/// A body in its rest pose is the shape as it was sewn, and stands on the ground.
#[test]
fn skin_follows_the_bones() {
    let f = body::frame(&Looks::new(Kind::Officer, 3));
    let shape = body::near(&Looks::new(Kind::Officer, 3));
    let bones = Pose::rest(&f).place(&f, &Affine3A::IDENTITY);
    let mut b = Batch::default();
    b.skinned(&shape, &std::array::from_fn(|i| bones[i] * Affine3A::from_translation(-f.rest[i])));
    let worst = shape.verts.iter().zip(&b.positions).map(|(v, p)| Vec3::from(v.at).distance(Vec3::from(*p))).fold(0.0, f32::max);
    assert!(worst < 1e-4, "{worst}");
    let low = b.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let high = b.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!(low.abs() < 0.01 && (1.55..2.05).contains(&high), "{low} to {high}");
}

// ---- limbs --------------------------------------------------------------------------------------------------------------

#[test]
fn limbs_reach_their_goals_and_bend_the_right_way() {
    let f = body::frame(&Looks::new(Kind::Player, 0));
    for i in 0..200 {
        let a = i as f32;
        let way = Vec3::new((a * 1.3).sin(), -(0.3 + (a * 0.7).sin().abs()), (a * 2.1).cos()).normalize();
        let to = way * (0.30 + 0.0025 * a).min(f.thigh + f.shin - 0.01);
        let r = reach(Vec3::ZERO, to, f.thigh, f.shin, Vec3::Z, -1.0);
        let knee = r.upper * (Vec3::NEG_Y * f.thigh);
        let ankle = knee + r.lower * (Vec3::NEG_Y * f.shin);
        assert!(ankle.distance(to) < 1e-3, "{i}: {}", ankle.distance(to));
        // The shin folds back from the thigh.
        assert!((r.upper.inverse() * r.lower * Vec3::NEG_Y).z < 1e-3, "{i}");
    }
}

/// Plays a way and gives back how far a sole slid while it was down, how far under the floor it came and the largest leap of a joint.
fn walk(f: &mut Figure, solids: &World, seconds: f32, mut way: impl FnMut(f32) -> (Vec3, f32, Doing)) -> [f32; 3] {
    let soles = |f: &Figure| {
        let r = &f.frame;
        [0, 1].map(|i| [-r.heel, r.ball].map(|z| f.bones[LEG[i] + 2].transform_point3(Vec3::new(0.0, -r.ankle, z))))
    };
    let mut worst = [0.0f32; 3];
    let mut slid = [0.0f32; 2];
    let (mut old, mut joints) = (None::<[[Vec3; 2]; 2]>, None::<([Vec3; BONES], Vec3)>);
    for frame in 0..(seconds / DT) as usize {
        let (at, yaw, doing) = way(frame as f32 * DT);
        f.update(&Now { at, yaw, doing, ..now(solids) });
        let feet = soles(f);
        for i in 0..2 {
            for p in feet[i] {
                worst[1] = worst[1].max(solids.ground(p.xz(), p.y + 0.12, 0.0) - p.y);
            }
            // The end of the sole that stands on the ground, now and a frame ago.
            let least = old.map_or(0.0, |old| {
                let stands = |p: Vec3| (-0.02..0.004).contains(&(p.y - solids.ground(p.xz(), p.y + 0.1, 0.0)));
                let on = |k: usize| stands(old[i][k]) && stands(feet[i][k]);
                (0..2).filter(|&k| on(k)).map(|k| old[i][k].distance(feet[i][k])).fold(f32::INFINITY, f32::min)
            });
            slid[i] = if least.is_finite() { slid[i] + least } else { 0.0 };
            worst[0] = worst[0].max(slid[i]);
        }
        let all = f.bones.map(|b| Vec3::from(b.translation));
        if let Some((before, was)) = joints {
            for (a, b) in all.iter().zip(before) {
                worst[2] = worst[2].max((*a - at).distance(b - was));
            }
        }
        (old, joints) = (Some(feet), Some((all, at)));
    }
    worst
}

/// The speed of a walk that sets off, goes on and stops again.
fn along(t: f32, speed: f32, seconds: f32) -> f32 {
    let ramp = |t: f32| t.max(0.0).powi(2).min(0.16) / 0.16 * speed;
    if t < seconds - 0.4 { ramp(t - 0.3) } else { ramp(seconds - t) }
}

#[test]
fn feet_that_are_down_do_not_slide() {
    let flat = World::default();
    // Speed, turning, looking away from the way, crouched.
    for (speed, turning, aside) in [
        (1.4, 0.0, 0.0),
        (0.7, 0.0, 0.0),
        (2.6, 0.0, 0.0),
        (5.5, 0.0, 0.0),
        (1.5, 1.3, 0.0),
        (3.8, -0.9, 0.0),
        (1.3, 0.0, 1.5),
        (1.2, 0.0, PI),
    ] {
        let (mut at, mut yaw) = (Vec3::ZERO, 0.0);
        let [slid, under, _] = walk(&mut person(4), &flat, 6.0, |t| {
            yaw += turning * DT;
            at += Vec3::new(yaw.sin(), 0.0, yaw.cos()) * along(t, speed, 5.0) * DT;
            (at, yaw + aside, Doing::Move)
        });
        assert!(slid < 0.02, "{speed} m/s, turning {turning}, aside {aside}: slid {slid}");
        assert!(under < 0.02, "{speed} m/s, turning {turning}, aside {aside}: {under} under the ground");
    }
    // Turning on the spot.
    let [slid, ..] = walk(&mut person(5), &flat, 4.0, |t| (Vec3::ZERO, t * 1.8, Doing::Move));
    assert!(slid < 0.02, "on the spot: {slid}");
}

#[test]
fn stairs_are_climbed_on_the_steps() {
    for up in [true, false] {
        let solids = stairs(up);
        let (mut z, mut y) = (-0.5, solids.ground(Vec2::new(0.0, -0.5), 9.0, 0.0));
        let mut f = person(6);
        let [slid, under, _] = walk(&mut f, &solids, 5.5, |t| {
            z += along(t, 1.4, 6.0) * DT;
            // As core lifts a body onto a step.
            y += (solids.ground(Vec2::new(0.0, z), y + 0.45, 0.14) - y) * (1.0 - (-22.0 * DT).exp());
            (Vec3::new(0.0, y, z), 0.0, Doing::Move)
        });
        assert!(z > 5.0);
        assert!(slid < 0.02 && under < 0.05, "up {up}: slid {slid}, {under} in a step");
    }
}

#[test]
fn a_jump_lifts_the_feet_and_the_knees_take_the_landing() {
    let flat = World::default();
    let mut f = person(2);
    let mut lowest = f32::MAX;
    let (mut y, mut up, mut z) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..150 {
        if i == 40 {
            up = 5.0;
        }
        up -= 14.0 * DT;
        y = (y + up * DT).max(0.0);
        up = if y == 0.0 { 0.0 } else { up };
        z += 3.0 * DT;
        f.update(&Now { at: Vec3::new(0.0, y, z), ..now(&flat) });
        let feet = LEG.map(|l| f.bones[l + 2].translation.y - f.frame.ankle);
        if y > 0.45 {
            assert!(feet.iter().all(|h| *h > 0.15), "{i}: feet at {feet:?}, body at {y}");
        }
        // Down again after 43 frames.
        if i > 82 {
            lowest = lowest.min(f.bones[HIPS].translation.y);
        }
        assert!(feet.iter().all(|h| *h > -0.03), "{i}: {feet:?}");
    }
    let usual = f.bones[HIPS].translation.y;
    assert!(lowest < usual - 0.05, "hips {lowest}, usually {usual}");
}

// ---- acts ---------------------------------------------------------------------------------------------------------------

const ALL_ACTS: [Doing; 28] = [
    Doing::Aim(0.0),
    Doing::Fire(0.3),
    Doing::Reload,
    Doing::Move,
    Doing::Punch(0),
    Doing::Punch(1),
    Doing::Punch(2),
    Doing::Punch(3),
    Doing::Block,
    Doing::Flinch,
    Doing::Cower,
    Doing::HandsUp,
    Doing::Cuffed,
    Doing::Talk,
    Doing::CallPhone,
    Doing::Cover,
    Doing::Move,
    Doing::Swing(0),
    Doing::Swing(1),
    Doing::Swing(2),
    Doing::Swing(4),
    Doing::Punch(5),
    Doing::Punch(6),
    Doing::GetIn,
    Doing::Sit,
    Doing::GetOut,
    Doing::Aim(-0.4),
    Doing::Move,
];

/// Every act after every other kind of act, with all sorts of things in hand: always whole numbers, never a leap.
#[test]
fn acts_flow_into_each_other() {
    let flat = World::default();
    let mut leaps = Vec::new();
    for (n, wields) in ["", "kestrel", "harrier", "bat", "crowbar"].into_iter().enumerate() {
        let mut f = person(n as u32 + 10);
        let mut old: Option<[Vec3; BONES]> = None;
        for i in 0..ALL_ACTS.len() * 36 {
            // Longer and shorter than the motions themselves.
            let doing = ALL_ACTS[i / 36 * (n + 1) % ALL_ACTS.len()];
            let seat = (doing == Doing::Sit).then(|| Seat::bench(Vec3::ZERO, 0.0, f.frame.size));
            f.update(&Now { doing, wields, seat, ..now(&flat) });
            let all = f.bones.map(|b| Vec3::from(b.translation));
            assert!(all.iter().all(|p| p.is_finite() && p.length() < 2.6), "{doing:?} with {wields}: {all:?}");
            if let Some(old) = old {
                let leap = all.iter().zip(old).map(|(a, b)| a.distance(b)).fold(0.0, f32::max);
                if leap > 0.26 {
                    leaps.push(format!("{doing:?} with {wields:?}, frame {} of it: {leap}", i % 36));
                }
            }
            old = Some(all);
        }
    }
    assert!(leaps.is_empty(), "{leaps:#?}");
}

#[test]
fn blows_land_on_whom_they_are_for() {
    let flat = World::default();
    let blows = [
        (Doing::Punch(0), ""),
        (Doing::Punch(1), ""),
        (Doing::Punch(2), ""),
        (Doing::Punch(3), ""),
        (Doing::Swing(4), "kestrel"),
        (Doing::Swing(0), "bat"),
        (Doing::Swing(1), "bat"),
        (Doing::Swing(2), "bat"),
        (Doing::Swing(0), "crowbar"),
        (Doing::Swing(2), "baton"),
    ];
    for (doing, wields) in blows {
        for (x, z) in [(0.0, 0.85), (0.15, 1.0), (-0.2, 0.9)] {
            let mut f = person(0);
            for _ in 0..30 {
                f.update(&Now { wields, ..now(&flat) });
            }
            let target = Vec3::new(x, 0.0, z);
            let mut nearest = f32::MAX;
            for _ in 0..40 {
                f.update(&Now { doing, wields, target: Some(target), ..now(&flat) });
                let p = f.striking().unwrap();
                // Somebody is 20 cm thick and reaches up to 1.8 m.
                nearest = nearest.min((p - target).xz().length().max(p.y - 1.8).max(0.4 - p.y));
            }
            assert!(nearest < 0.24, "{doing:?} with {wields:?} at {target}: {nearest} m short");
        }
    }
}

#[test]
fn the_barrel_points_where_the_aim_is() {
    let flat = World::default();
    for wields in ["kestrel", "harrier"] {
        for up in [-0.5f32, 0.0, 0.6] {
            let mut f = person(1);
            for _ in 0..60 {
                f.update(&Now { doing: Doing::Aim(up), wields, yaw: 0.7, ..now(&flat) });
            }
            let muzzle = f.muzzle().unwrap();
            let hand = f.bones[ARM[1] + 2];
            // With the fingers round the grip the barrel leaves the fist along the palm's back.
            let barrel = Vec3::from(hand.transform_vector3(Vec3::NEG_Y));
            let want = Quat::from_rotation_y(0.7) * Vec3::new(0.0, up.sin(), up.cos());
            assert!(barrel.angle_between(want) < 0.06, "{wields} {up}: {barrel} for {want}");
            assert!((muzzle - Vec3::from(hand.translation)).dot(want) > 0.1);
            // The other hand is at the gun as well.
            let left = Vec3::from(f.bones[ARM[0] + 2].translation);
            let line = left - Vec3::from(hand.translation);
            assert!(line.reject_from_normalized(want).length() < 0.16, "{wields} {up}: left hand {line}");
        }
    }
}

#[test]
fn drivers_and_riders_hold_on() {
    let flat = World::default();
    let turn = Quat::from_rotation_y(0.4);
    let bike = Seat {
        hips: Vec3::new(5.0, 0.86, 0.0),
        turn,
        hands: Some([1.0f32, -1.0].map(|s| Vec3::new(5.0, 0.86, 0.0) + turn * Vec3::new(0.31 * s, 0.17, 0.52))),
        feet: [1.0f32, -1.0].map(|s| Vec3::new(5.0, 0.86, 0.0) + turn * Vec3::new(0.16 * s, -0.55, 0.12)),
        lean: 0.35,
    };
    for seat in [Seat::car(Vec3::new(5.0, 0.55, 0.0), turn, Some(0.6)), Seat::car(Vec3::new(5.0, 0.55, 0.0), turn, Some(-1.0)), bike] {
        let mut f = Figure::new(Looks::new(Kind::Player, 0), 0.0);
        for _ in 0..40 {
            f.update(&Now { at: seat.hips, yaw: 0.4, seat: Some(seat), ..now(&flat) });
        }
        assert!(Vec3::from(f.bones[HIPS].translation).distance(seat.hips) < 0.01);
        for i in 0..2 {
            let palm = f.bones[ARM[i] + 2].transform_point3(Vec3::NEG_Y * f.frame.palm * 0.62);
            let foot = Vec3::from(f.bones[LEG[i] + 2].translation) - Vec3::Y * f.frame.ankle;
            assert!(palm.distance(seat.hands.unwrap()[i]) < 0.05, "hand {i}: {}", palm.distance(seat.hands.unwrap()[i]));
            assert!(foot.distance(seat.feet[i]) < 0.05, "foot {i}: {}", foot.distance(seat.feet[i]));
        }
    }
}

#[test]
fn a_hit_throws_the_chest_the_way_it_goes() {
    let flat = World::default();
    for (push, ahead, left) in [(Vec3::NEG_Z, -1.0, 0.0), (Vec3::Z, 1.0, 0.0), (Vec3::X, 0.0, 1.0)] {
        let mut f = person(3);
        for _ in 0..20 {
            f.update(&now(&flat));
        }
        let head = |f: &Figure| Vec3::from(f.bones[HEAD].translation - f.bones[HIPS].translation);
        let before = head(&f);
        f.hit(push * 4.0, Vec3::Y * 1.3);
        let mut most = Vec3::ZERO;
        for _ in 0..12 {
            f.update(&Now { doing: Doing::Flinch, ..now(&flat) });
            let off = head(&f) - before;
            most = if off.dot(push) > most.dot(push) { off } else { most };
        }
        assert!(most.dot(Vec3::new(left, 0.0, ahead)) > 0.05, "pushed {push}: {most}");
    }
}

// ---- falling ------------------------------------------------------------------------------------------------------------

/// Falls of all sorts: where, on what, how fast and how hard hit.
fn falls() -> Vec<(&'static str, World, Vec3, Vec3, Vec3)> {
    let wall = || World::from_boxes(vec![Obb::new(Vec3::new(0.0, 1.5, 1.2), Vec3::new(6.0, 3.0, 0.4), 0.0, 0.0, Solid::Solid)]);
    let mut all = Vec::new();
    for i in 0..8 {
        let a = i as f32 * 0.9;
        let way = Vec3::new(a.sin(), 0.0, a.cos());
        all.push(("flat", World::default(), Vec3::X * a, way * (i % 3) as f32 * 2.5, way * 2.8 * ((i + 1) % 3) as f32));
        all.push(("slope", slope(), Vec3::new(a, 0.0, 0.0), Vec3::ZERO, way * 3.0));
        all.push(("stairs", stairs(false), Vec3::new(0.2 * a, 0.0, 1.6), Vec3::Z * (i % 2) as f32, way * 2.0));
        all.push(("wall", wall(), Vec3::new(0.3 * a, 0.0, 0.3), Vec3::ZERO, way.with_z(way.z.abs()) * 4.0));
    }
    all
}

fn standing(solids: &World, at: Vec3, seed: u32) -> (Frame, [Affine3A; BONES]) {
    let f = body::frame(&Looks::new(Kind::Civilian, seed));
    let at = at.with_y(solids.ground(at.xz(), 20.0, 0.0));
    let root = Affine3A::from_rotation_translation(Quat::from_rotation_y(seed as f32), at);
    (f, Pose::rest(&f).place(&f, &root))
}

#[test]
fn the_limp_come_to_rest_on_the_ground_with_whole_joints() {
    for (n, (name, solids, at, velocity, blow)) in falls().into_iter().enumerate() {
        let (f, bones) = standing(&solids, at, n as u32);
        let start = Vec3::from(bones[HIPS].translation);
        let mut l = Limp::new(&f, &bones, velocity, blow, Some(start + Vec3::Y * 0.4));
        let mut seconds = 0.0;
        while !l.asleep && seconds < 9.0 {
            l.step(DT, &solids, &[]);
            seconds += DT;
            assert!(l.clearance(&solids) > -0.05, "{name} {n}: {} under the ground after {seconds} s", l.clearance(&solids));
            assert!(l.at.iter().all(|p| p.is_finite()));
        }
        assert!(l.asleep, "{name} {n}: still moving at {} m/s", l.speed());
        let middle = l.middle();
        let floor = solids.ground(middle.xz(), middle.y + 0.1, 0.0);
        assert!(middle.y - floor < 0.55, "{name} {n}: the middle is {} up", middle.y - floor);
        assert!(middle.distance(start) < 7.0, "{name} {n}: thrown {} m", middle.distance(start));
        let b = l.bends();
        for i in 0..2 {
            assert!(b.knee[i] < 2.55 && b.knee_forward[i] < 0.30, "{name} {n}: knee {} forward {}", b.knee[i], b.knee_forward[i]);
            assert!(b.elbow[i] < 2.75, "{name} {n}: elbow {}", b.elbow[i]);
            assert!(b.thigh_back[i] < 0.55, "{name} {n}: thigh back {}", b.thigh_back[i]);
        }
        assert!(b.back < 0.5, "{name} {n}: back bent back {}", b.back);
        assert!(b.neck < 1.1, "{name} {n}: neck {}", b.neck);
        // The bones drawn are where the points are.
        let root = Affine3A::from_translation(at);
        let drawn = l.pose(&f, &root).place(&f, &root);
        let head = Vec3::from(drawn[HEAD].translation);
        assert!(head.distance(l.at[5]) < 0.16, "{name} {n}: head drawn {} away", head.distance(l.at[5]));
    }
}

#[test]
fn bodies_stay_on_slopes_and_stairs() {
    for solids in [slope(), stairs(false)] {
        let (f, bones) = standing(&solids, Vec3::new(0.0, 0.0, 3.0), 1);
        let mut l = Limp::new(&f, &bones, Vec3::ZERO, Vec3::X * 0.5, None);
        let mut lay = None;
        for i in 0..900 {
            l.step(DT, &solids, &[]);
            if i == 150 {
                lay = Some(l.middle());
            }
        }
        let crept = l.middle().distance(lay.unwrap());
        assert!(l.asleep && crept < 0.25, "crept {crept}");
    }
}

#[test]
fn a_car_pushes_a_body_and_it_sleeps_again() {
    let flat = World::default();
    let (f, bones) = standing(&flat, Vec3::ZERO, 2);
    let mut l = Limp::new(&f, &bones, Vec3::ZERO, Vec3::ZERO, None);
    for _ in 0..400 {
        l.step(DT, &flat, &[]);
    }
    assert!(l.asleep);
    let before = l.middle();
    let mut car = Bumper { at: Vec3::new(0.0, 0.0, -6.0), yaw: 0.0, half: Vec3::new(0.9, 0.7, 2.1), velocity: Vec3::Z * 5.0 };
    // A standing car does not wake it.
    l.step(DT, &flat, &[Bumper { at: before, velocity: Vec3::ZERO, ..car }]);
    assert!(l.asleep);
    for _ in 0..60 {
        car.at += car.velocity * DT;
        l.step(DT, &flat, &[car]);
    }
    let shoved = l.middle().z - before.z;
    assert!((0.5..6.0).contains(&shoved), "shoved {shoved} m");
    for _ in 0..500 {
        l.step(DT, &flat, &[]);
    }
    assert!(l.asleep && l.clearance(&flat) > -0.03);
}

/// Struck down while running, lies, and gets up again to walk off.
#[test]
fn falling_and_getting_up_have_no_leaps() {
    let flat = World::default();
    for seed in 0..6 {
        let mut f = person(seed);
        let mut at = Vec3::ZERO;
        let mut old: Option<[Vec3; BONES]> = None;
        for i in 0..420 {
            let t = i as f32 * DT;
            let (doing, speed) = match t {
                t if t < 1.0 => (Doing::Move, 4.0),
                t if t < 4.0 => (Doing::Limp, 0.0),
                t if t < 5.5 => (Doing::Move, 0.0),
                _ => (Doing::Move, 1.4),
            };
            if i == 60 {
                f.hit(Vec3::new((seed as f32).sin(), 0.0, (seed as f32).cos()) * 12.0, at + Vec3::Y * 1.3);
            }
            if i == 240 {
                // Core lets people get up where they lie.
                at = f.limp.as_ref().unwrap().middle().with_y(0.0);
            }
            at.z += speed * DT;
            f.update(&Now { at, doing, velocity: Vec3::Z * speed, ..now(&flat) });
            let all = f.bones.map(|b| Vec3::from(b.translation));
            if let Some(old) = old {
                let leap = all.iter().zip(old).map(|(a, b)| a.distance(b)).fold(0.0, f32::max);
                assert!(leap < 0.30, "{seed}, {t:.2} s: {leap}");
            }
            old = Some(all);
        }
        let up = f.bones[HEAD].translation.y;
        assert!(f.limp.is_none() && up > 1.2, "{seed}: head at {up}");
        assert!(Vec3::from(f.bones[HIPS].translation).xz().distance(at.xz()) < 0.15);
    }
}

/// Poses and vertices of 150 people. The goal is 2 ms; a busy test machine may take longer, but not many times longer.
#[test]
fn a_crowd_is_cheap() {
    let flat = World::default();
    let mut all: Vec<Figure> = (0..150).map(|i| Figure::new(Looks::new(Kind::ALL[i % 7], i as u32), i as f32)).collect();
    let mut best = f32::MAX;
    for frame in 0..60 {
        let start = std::time::Instant::now();
        let mut b = Batch::with_room(48_000);
        for (i, f) in all.iter_mut().enumerate() {
            let at = Vec3::new(i as f32, 0.0, frame as f32 * DT * 1.4);
            if i < 60 || (i + frame) % 3 == 0 {
                f.update(&Now { at, ..now(&flat) });
            }
            f.draw(i < 60, &mut b);
        }
        best = best.min(start.elapsed().as_secs_f32() * 1000.0);
    }
    println!("150 people: {best:.2} ms");
    assert!(best < 8.0, "{best} ms");
}
