//! What people do with themselves at their places, in their own frame: from the point between their feet, x to their left, y up,
//! z ahead, for a body of ordinary size. The figures system draws it; without it they just stand there.

use crate::{games::Game, places::Does};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The beats a second of the music they dance to, as made by the sound system.
const BEAT: f32 = 2.0;
/// The band's.
const SLOW_BEAT: f32 = 100.0 / 60.0;

/// How somebody holds themselves. **Written here** each frame on those who do more than stand and walk, and taken away again.
/// **Core** copies it to the figures' `Posed`.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Posture {
    /// On the feet: then the hips are over them, wherever `hips` is.
    pub stands: bool,
    pub hips: Vec3,
    pub turn: Quat,
    /// Left, right; `None` for on the thighs.
    pub hands: Option<[Vec3; 2]>,
    /// Under the ankles.
    pub feet: [Vec3; 2],
    /// How far the back leans forward.
    pub lean: f32,
}

/// A thing in somebody's hands or under their feet, or one that moves by itself. **Core** draws it from [`parts`](crate::shapes::gear).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gear {
    Broom,
    Hoe,
    Hammer,
    Mike,
    Brush,
    Guitar,
    Board,
    Ball,
    /// For the games on the courts of the city.
    Racket,
    TennisBall,
    Football,
    Basketball,
    /// The turning part of the big wheel, and one of its cabins.
    Rim,
    Cabin,
}

fn standing(feet: [Vec3; 2], hands: [Vec3; 2], lean: f32) -> Posture {
    Posture { stands: true, hips: Vec3::Y * 0.9, turn: Quat::IDENTITY, hands: Some(hands), feet, lean }
}
/// Feet side by side, `wide` apart.
fn apart(wide: f32) -> [Vec3; 2] {
    [vec3(wide / 2.0, 0.0, 0.0), vec3(-wide / 2.0, 0.0, 0.0)]
}
fn sitting(hips: f32, feet: [Vec3; 2], hands: Option<[Vec3; 2]>, lean: f32) -> Posture {
    Posture { stands: false, hips: Vec3::Y * hips, turn: Quat::IDENTITY, hands, feet, lean }
}

/// On a seat of a cabin of the wheel.
pub fn cabin() -> Posture {
    Posture { hips: vec3(0.0, 0.55, -0.25), ..sitting(0.0, [vec3(0.12, 0.0, 0.2), vec3(-0.12, 0.0, 0.2)], None, -0.05) }
}

/// On a skateboard: sideways, knees soft, the arms out. The feet are on a board of [`DECK`].
pub fn skating(t: f32) -> Posture {
    let sway = (t * 1.7).sin() * 0.06;
    Posture {
        stands: true,
        hips: Vec3::Y,
        turn: Quat::from_rotation_y(-FRAC_PI_2),
        hands: Some([vec3(-0.12, 1.12 + sway, 0.5), vec3(-0.12, 1.12 - sway, -0.5)]),
        feet: [vec3(0.0, DECK, 0.24), vec3(0.0, DECK, -0.22)],
        lean: 0.14,
    }
}
/// The top of a skateboard.
pub const DECK: f32 = 0.11;

/// Reaching up for a ball, from 0 not at all to 1.
pub fn reaching(arms: f32) -> Posture {
    let up = 1.1 + 0.95 * arms;
    standing(apart(0.34), [vec3(0.14, up, 0.3 - 0.08 * arms), vec3(-0.14, up, 0.3 - 0.08 * arms)], 0.05)
}

/// Between two strokes of tennis: both hands at the racket.
pub fn ready() -> Posture {
    standing(apart(0.42), [vec3(0.10, 1.05, 0.35), vec3(-0.10, 1.0, 0.32)], 0.12)
}
/// A stroke, from -1 far back over 0, where the racket meets the ball, to 1 on the other side.
pub fn swinging(p: f32) -> Posture {
    let (back, meets, over) = (vec3(-0.55, 1.0, -0.2), vec3(-0.5, 0.95, 0.4), vec3(0.25, 1.35, 0.4));
    let right = if p < 0.0 { meets.lerp(back, -p) } else { meets.lerp(over, p) };
    standing([vec3(0.22, 0.0, 0.16), vec3(-0.18, 0.0, -0.12)], [vec3(0.36, 1.12, 0.3), right], 0.08)
}
/// The right leg plays a ball on the ground, from -1 far back over 0 at the ball to 1 ahead.
pub fn kicking(p: f32) -> Posture {
    let foot = vec3(-0.10, 0.04 + 0.10 * p.abs(), 0.24 + 0.26 * p);
    standing([vec3(0.12, 0.0, 0.0), foot], [vec3(0.42, 1.08, 0.16 + 0.1 * p), vec3(-0.42, 1.08, -0.02 - 0.1 * p)], 0.10)
}
/// A ball in both hands: how high its middle is, and how far before them.
pub fn holding(high: f32, far: f32) -> Posture {
    standing(apart(0.32), [vec3(0.12, high, far - 0.02), vec3(-0.12, high, far - 0.02)], 0.05)
}
/// The right hand sends the ball to the ground and meets it again.
pub fn dribbling(high: f32) -> Posture {
    standing(apart(0.36), [vec3(0.36, 1.02, 0.18), vec3(-0.20, high.max(0.78) + 0.12, 0.34)], 0.16)
}

/// The strokes of a broom: the hands stay together on the pole, its foot swings from side to side.
pub fn sweeping(t: f32) -> Posture {
    let swing = (t * 3.2).sin();
    standing(apart(0.3), [vec3(0.04 - 0.02 * swing, 1.18, 0.24), vec3(-0.04 + 0.10 * swing, 0.86, 0.40)], 0.16)
}

/// `t` is the time, `seed` the person: no two do quite the same. `None`: standing or walking is all there is to it.
pub fn pose(does: Does, t: f32, seed: u32) -> Option<Posture> {
    let own = (seed % 97) as f32 * 0.31;
    let wave = |hz: f32| ((t * hz + own) * TAU).sin();
    Some(match does {
        Does::Lie => {
            // On the back, the head away from where they face, one knee up.
            let feet = [vec3(0.12, 0.03, 0.55), vec3(-0.12, 0.05, 0.84)];
            let arms = if seed.is_multiple_of(2) {
                [vec3(0.30, 0.06, -0.02), vec3(-0.30, 0.06, -0.02)]
            } else {
                [vec3(0.12, 0.10, -0.72), vec3(-0.30, 0.06, -0.02)]
            };
            Posture { stands: false, hips: Vec3::Y * 0.13, turn: Quat::from_rotation_x(-FRAC_PI_2), hands: Some(arms), feet, lean: 0.0 }
        }
        Does::Low { seat } => {
            let feet = [vec3(0.13, 0.0, 0.50), vec3(-0.13, 0.0, 0.46)];
            let knees = seat + 0.30 + 0.01 * wave(0.2);
            sitting(seat + 0.11, feet, Some([vec3(0.13, knees, 0.32), vec3(-0.13, knees, 0.30)]), 0.14)
        }
        Does::Dance => dance(t, seed),
        Does::Cheer => {
            let clap = 0.12 + 0.10 * (t * SLOW_BEAT * TAU + own).cos().abs();
            let up = 1.62 + 0.14 * wave(0.21);
            let step = 0.03 * (t * SLOW_BEAT * PI + own).sin().max(0.0);
            let mut feet = apart(0.26);
            feet[0].y = step;
            standing(feet, [vec3(clap, up, 0.26), vec3(-clap, up, 0.26)], 0.0)
        }
        Does::Guard => standing(apart(0.34), [vec3(0.05, 0.94, 0.22), vec3(-0.05, 0.92, 0.24)], -0.02),
        Does::Dj => {
            let nod = (t * BEAT * TAU).sin();
            standing(apart(0.28), [vec3(0.24 + 0.04 * wave(0.4), 1.14, 0.42), vec3(-0.22, 1.14 + 0.03 * nod, 0.44)], 0.12 + 0.03 * nod)
        }
        Does::Drum => {
            // One hand on each beat, the other between them.
            let hit = |shift: f32| 0.86 + 0.18 * ((t * SLOW_BEAT + shift) * PI).sin().abs();
            let hands = [vec3(0.22, hit(0.0), 0.46), vec3(-0.18, hit(0.5), 0.48)];
            sitting(0.52, [vec3(0.18, 0.0, 0.42), vec3(-0.18, 0.0, 0.42)], Some(hands), 0.08)
        }
        Does::Sing => {
            let feel = wave(0.17);
            standing(apart(0.24), [vec3(0.05, 1.42, 0.20), vec3(-0.42, 1.12 + 0.22 * feel, 0.28)], 0.04 * feel)
        }
        Does::Strum => {
            let stroke = (t * SLOW_BEAT * TAU).sin();
            standing(apart(0.30), [vec3(0.46, 1.20, 0.24), vec3(-0.10, 1.00 + 0.07 * stroke, 0.26)], 0.06)
        }
        Does::Paint => {
            // The brush goes to and fro over the canvas, and down for paint now and then.
            let dips = ((t * 0.13 + own).fract() < 0.18) as u8 as f32;
            let brush = vec3(-0.06 + 0.12 * wave(0.45), 1.28 + 0.12 * wave(0.17), 0.52);
            standing(apart(0.22), [vec3(0.26, 1.04, 0.28), brush.lerp(vec3(0.10, 1.10, 0.32), dips)], 0.04)
        }
        Does::Knead => {
            let push = wave(0.8);
            standing(apart(0.26), [vec3(0.14, 1.02, 0.42 + 0.07 * push), vec3(-0.14, 1.02, 0.42 - 0.07 * push)], 0.18 + 0.05 * push)
        }
        Does::Hammer => {
            // Up slowly, down at once.
            let beat = (t * 0.9 + own).fract();
            let up = if beat < 0.75 { beat / 0.75 } else { 1.0 - (beat - 0.75) / 0.25 };
            standing(apart(0.40), [vec3(0.20, 0.90, 0.36), vec3(-0.18, 0.98 + 0.62 * up, 0.46 - 0.22 * up)], 0.22 - 0.12 * up)
        }
        Does::Hoe => {
            let pull = wave(0.55);
            standing(
                apart(0.40),
                [vec3(0.06, 1.20 + 0.05 * pull, 0.22 + 0.06 * pull), vec3(-0.10, 0.88 + 0.05 * pull, 0.36 + 0.06 * pull)],
                0.20 + 0.06 * pull,
            )
        }
        Does::Cabin(_) => cabin(),
        _ => return None,
    })
}

/// Three ways to dance, all on the beat.
fn dance(t: f32, seed: u32) -> Posture {
    let beat = t * BEAT * PI;
    let (left, right) = (beat.sin().max(0.0), (-beat.sin()).max(0.0));
    let sway = 0.05 * beat.sin();
    let feet = [vec3(0.15 + sway, 0.07 * left, 0.02), vec3(-0.15 + sway, 0.07 * right, -0.02)];
    let hands = match seed % 3 {
        0 => [vec3(0.28 + sway, 1.16 + 0.12 * left, 0.30), vec3(-0.28 + sway, 1.16 + 0.12 * right, 0.30)],
        1 => [vec3(0.20 + sway, 1.80 + 0.10 * left, 0.14), vec3(-0.30 + sway, 1.08 + 0.10 * right, 0.24)],
        _ => [vec3(0.40 + 2.0 * sway, 0.98 + 0.08 * left, 0.16), vec3(-0.40 + 2.0 * sway, 0.98 + 0.08 * right, 0.16)],
    };
    // They look round a little.
    let turn = Quat::from_rotation_y(0.35 * (t * 0.7 + seed as f32).sin());
    Posture { turn, ..standing(feet, hands.map(|h| turn * h), 0.05) }
}

/// What they hold, and how it lies in their own frame. A tool with a pole has its top at the origin and points down.
pub fn tool(does: Does, p: &Posture) -> Option<(Gear, Vec3, Quat)> {
    let [left, right] = p.hands?;
    let along = |a: Vec3, b: Vec3| Quat::from_rotation_arc(Vec3::NEG_Y, (b - a).normalize_or(Vec3::NEG_Y));
    // A little of the pole is over the upper hand.
    let pole = |gear| Some((gear, left - (right - left).normalize_or(Vec3::NEG_Y) * 0.12, along(left, right)));
    match does {
        Does::Sweep { .. } => pole(Gear::Broom),
        Does::Hoe => pole(Gear::Hoe),
        // The handle goes on out of the fist.
        Does::Hammer => Some((Gear::Hammer, right, Quat::from_rotation_x(-0.4 - (right.y - 0.98)))),
        Does::Sing => Some((Gear::Mike, left, Quat::from_rotation_x(-0.5))),
        Does::Paint => Some((Gear::Brush, right, Quat::IDENTITY)),
        Does::Strum => Some((Gear::Guitar, vec3(-0.06, 1.02, 0.19), Quat::from_rotation_z(0.32))),
        // Out to the side where the ball is met, and round with the arm.
        Does::Play { on, .. } if on.game == Game::Tennis => {
            let round = right.z.atan2(right.x + 0.2) + 0.93;
            let along = vec3(round.cos(), 0.2, round.sin()).normalize();
            Some((Gear::Racket, right, Quat::from_rotation_arc(Vec3::NEG_Y, along)))
        }
        Does::Skate { .. } => Some((Gear::Board, Vec3::ZERO, Quat::IDENTITY)),
        _ => None,
    }
}
