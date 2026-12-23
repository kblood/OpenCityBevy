//! Where every joint is: legs that follow the way gone, heads that go down to the grass, a body that lies down.

use crate::{
    beast::{Figure, Kind},
    model::{JOINTS, Model, PARENT},
};
use glam::{Affine3A, EulerRot, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

/// The joints in the world; one that is not shown now is `None`.
pub type Joints = [Option<Affine3A>; JOINTS];

struct Turns {
    /// Moves the whole animal, seen from its feet.
    shift: Vec3,
    /// Tips the nose up, and the left side up.
    tip: f32,
    side: f32,
    turn: [Quat; JOINTS],
    /// How far the neck sinks in the chest.
    sink: f32,
    legless: bool,
}
impl Turns {
    fn nod(&mut self, joint: usize, a: f32) {
        self.turn[joint] = Quat::from_rotation_x(a);
    }
    fn legs(&mut self, left: usize, a: f32, b: f32) {
        self.nod(left, a);
        self.nod(left + 1, b);
    }
}

/// Nose down and to the left.
fn look(left: f32, down: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, left, down, 0.0)
}
fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

fn four_feet(f: &Figure, model: &Model, t: &mut Turns, time: f32) {
    let facts = f.kind.facts();
    let small = matches!(f.kind, Kind::Dog | Kind::Cat);
    let up = 1.0 - f.rest.max(f.fall);
    let p = f.phase;

    // The head: chewing at the grass, or turned to somebody.
    let chews = if f.down > 0.6 { 0.05 * (time * 3.1).sin() } else { 0.0 };
    t.turn[1] = look(f.look * 0.55 + f.down * 0.12 * (time * 0.45).sin(), model.bend[0] * f.down + 0.2 * f.rest + chews);
    t.turn[2] = look(f.look * 0.5, model.bend[1] * f.down + 0.12 * f.rest - chews);

    t.sink = model.bend[2] * f.down;

    // Tails swing slowly, a dog's quickly.
    let wag = match f.kind {
        Kind::Dog => 0.5 * (time * 9.0).sin() * (1.0 - f.fall),
        Kind::Pig | Kind::Sheep | Kind::Goat => 0.3 * (time * 5.0).sin() * (time * 0.7).sin().max(0.0),
        _ => 0.22 * (time * 1.3).sin() + 0.35 * (time * 4.0).sin() * (time * 0.31).sin().max(0.0),
    };
    t.turn[3] = look(wag, if small { 0.0 } else { -0.05 });
    t.turn[12] = look(wag * 0.8, 0.0);

    // At a trot the legs go crosswise; when it runs, first the fore and then the hind ones.
    let goes = (f.speed / 0.25).min(1.0) * up;
    if goes > 0.0 {
        let wide = mix(0.36, 0.72, ((f.speed - facts.walk) / (facts.run - facts.walk)).clamp(0.0, 1.0));
        let runs = f.speed > facts.walk + (facts.run - facts.walk) * 0.45;
        let later = if runs {
            [0.0, 0.5, PI - 0.4, PI + 0.1]
        } else if f.speed < facts.walk * 1.4 {
            // A walk: one foot after the other.
            [0.0, PI, PI * 1.5, PI * 0.5]
        } else {
            [0.0, PI, PI, 0.0]
        };
        for (i, late) in later.into_iter().enumerate() {
            let q = p - late;
            t.nod(4 + i, -wide * q.sin() * goes);
            t.nod(8 + i, q.cos().max(0.0) * wide * 1.35 * goes);
        }
        if runs {
            t.shift.y = 0.07 * facts.half.y * p.sin().abs();
            t.tip = 0.08 * (p + 0.8).sin();
        } else {
            // The head nods with the step.
            t.turn[1] *= Quat::from_rotation_x(0.05 * (2.0 * p).sin() * goes);
        }
    }
    if f.paws {
        let q = (time * 5.5).sin();
        t.nod(4, -0.35 + 0.45 * q);
        t.nod(8, 0.75 - 0.5 * q);
    }

    if f.rest > 0.0 {
        let fold = |t: &mut Turns, left: usize, a: f32| {
            for j in [left, left + 1] {
                t.turn[j] = t.turn[j].slerp(Quat::from_rotation_x(a), f.rest);
            }
        };
        if small {
            // A dog or a cat lies with its paws ahead.
            fold(t, 4, -1.4);
            fold(t, 8, 0.0);
        } else {
            fold(t, 4, -1.25);
            fold(t, 8, 2.6);
        }
        fold(t, 6, -1.25);
        fold(t, 10, 2.45);
        t.shift.y -= (model.belly - 0.03 * facts.half.y) * f.rest;
    }
    if f.fall > 0.0 {
        // On its side, breathing.
        t.side = FRAC_PI_2 * f.fall;
        t.shift = Vec3::new(facts.half.y * 0.6, facts.half.x * 0.92, 0.0) * f.fall;
        t.legs(4, -0.35 * f.fall, -0.1 * f.fall);
        t.legs(6, 0.3 * f.fall, 0.1 * f.fall);
        t.turn[1] = look(0.0, 0.25 * f.fall + 0.03 * (time * 2.0).sin());
    }
}

fn bird(f: &Figure, model: &Model, t: &mut Turns, time: f32) {
    let p = f.phase;
    let goes = (f.speed / 0.15).min(1.0);
    let swims = f.float > 0.5;
    // A hen picks several times, a goose tears at the grass.
    let quick = if matches!(f.kind, Kind::Hen | Kind::Rooster) { 0.3 * (time * 8.0).sin().max(0.0) } else { 0.12 * (time * 5.0).sin() };
    // The head stays back and then jerks ahead with each step.
    let jerk = if swims { 0.0 } else { 0.16 * (2.0 * p).sin() * goes };
    t.turn[1] = look(f.look * 0.6, (model.bend[0] - quick) * f.down + jerk - 0.25 * f.rest);
    t.turn[2] = look(f.look * 0.5, model.bend[1] * f.down - jerk * 0.7 + 0.25 * f.rest);
    t.turn[3] = look(0.35 * (time * 9.0).sin() * (time * 0.6).sin().max(0.0), 0.0);
    t.tip = -0.4 * f.down * (1.0 - f.float) + 0.12 * f.flap;
    if !swims {
        // The legs stay upright while the body tips.
        let step = 0.55 * p.sin() * goes;
        t.legs(4, t.tip - step, t.tip + step);
    }
    // The wings hang from their hinge and go out sideways.
    let beat = f.flap * (1.35 + 0.65 * (time * 21.0).sin());
    t.turn[6] = Quat::from_rotation_z(beat);
    t.turn[7] = Quat::from_rotation_z(-beat);
    t.shift.y = -model.belly * f.rest.max(f.float * 1.35) + 0.012 * f.float * (time * 1.7).sin();
    t.legless = swims || f.rest > 0.5;
    if f.fall > 0.0 {
        t.side = 1.3 * f.fall;
        t.shift.y = -model.belly * 0.4 * f.fall;
    }
}

/// The joints of an animal as it is drawn. `time` runs on in seconds, for what moves without going anywhere.
pub fn joints(f: &Figure, model: &Model, time: f32) -> Joints {
    let mut t = Turns { shift: Vec3::ZERO, tip: 0.0, side: 0.0, sink: 0.0, turn: [Quat::IDENTITY; JOINTS], legless: false };
    // Not all in the same beat.
    let time = time + f.seed * 40.0;
    if f.kind.is_bird() {
        bird(f, model, &mut t, time);
    } else {
        four_feet(f, model, &mut t, time);
    }
    let turn = Quat::from_euler(EulerRot::YXZ, f.yaw, -t.tip, t.side);
    let at = f.at + Quat::from_rotation_y(f.yaw) * t.shift * f.size;
    let root = Affine3A::from_scale_rotation_translation(Vec3::splat(f.size), turn, at);
    let mut all = [root; JOINTS];
    for i in 1..JOINTS {
        let sink = if i == 1 { t.sink } else { 0.0 };
        let place = model.bones[i] - model.bones[PARENT[i]] - Vec3::Y * sink;
        all[i] = all[PARENT[i]] * Affine3A::from_rotation_translation(t.turn[i], place);
    }
    std::array::from_fn(|i| (!t.legless || !matches!(i, 4 | 5)).then_some(all[i]))
}
