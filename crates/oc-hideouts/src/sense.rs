//! Eyes and ears of the guards.

use crate::layout::Bulb;
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::f32::consts::{PI, TAU};

/// How far a guard makes somebody out who stands in the dark, and in the light.
const DARK: f32 = 9.0;
const LIT: f32 = 24.0;
/// Crouching makes one that much harder to see.
const CROUCHED: f32 = 0.6;
/// Half the field of view, and close by.
const FIELD: f32 = 1.0;
const FIELD_NEAR: f32 = 1.3;
const NEAR: f32 = 4.0;
/// Seconds to be sure, right in front of them and at the edge of the range.
const SURE: (f32, f32) = (0.45, 3.0);
/// The doubt goes away this fast, a second.
pub const FADE: f32 = 0.3;
pub const EYE: f32 = 1.6;

pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
pub fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(to.z - from.z)
}
pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// Somebody the guards may see.
#[derive(Clone, Copy, Debug)]
pub struct Prey {
    /// Feet.
    pub at: Vec3,
    pub speed: f32,
    pub crouched: bool,
    pub in_car: bool,
    /// 0 dark to 1 bright, where they are.
    pub light: f32,
}

/// Daylight from 0 to 1.
pub fn daylight(hour: f32, cloud: f32) -> f32 {
    let dark = (((hour - 12.0).abs() - 6.5) / 2.0).clamp(0.0, 1.0);
    (1.0 - dark) * (1.0 - 0.25 * cloud.clamp(0.0, 1.0))
}

pub fn clear(world: &World, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length();
    far < 0.05 || world.sweep(from, way / far, far, 0.0) > far - 0.05
}
/// Whether somebody who stands at `me` can put a hand on a thing: over a crate, but not through a wall.
pub fn in_hand(world: &World, me: Vec3, thing: Vec3) -> bool {
    let chest = me + Vec3::Y * 1.45;
    clear(world, chest, thing.with_y(chest.y.max(thing.y + 0.25)))
}

/// How bright it is at somebody's feet: the day, or the brightest lamp whose light gets there.
pub fn light_at(world: &World, bulbs: &[Bulb], day: f32, at: Vec3) -> f32 {
    bulbs.iter().fold(day, |best, b| {
        let near = 1.0 - flat(b.at - at).length() / b.reach;
        let glow = (1.6 * near).clamp(0.0, 1.0);
        let lights = glow > best && (b.at.y - at.y).abs() < 6.0 && clear(world, b.at - Vec3::Y * 0.05, at + Vec3::Y);
        if lights { glow } else { best }
    })
}

/// How far away they notice somebody. `fog` from 0 to 1.
pub fn range(prey: &Prey, fog: f32) -> f32 {
    let stance = if prey.in_car {
        1.3
    } else if prey.crouched {
        CROUCHED
    } else {
        1.0
    };
    (DARK + (LIT - DARK) * prey.light.clamp(0.0, 1.0)) * stance * (1.0 - 0.5 * fog.clamp(0.0, 1.0))
}

/// How fast a guard gets sure to see somebody, 0 to about 2 a second. `keen` is 1 for a calm guard, more for one who looks for
/// somebody.
pub fn glimpse(world: &World, feet: Vec3, yaw: f32, prey: &Prey, keen: f32, fog: f32) -> f32 {
    let between = prey.at - feet;
    let (far, range) = (flat(between).length(), range(prey, fog) * keen);
    if far > range || between.y.abs() > 12.0 {
        return 0.0;
    }
    let field = if far < NEAR { FIELD_NEAR } else { FIELD } * keen.min(1.3);
    if far > 0.4 && wrap(yaw_to(feet, prey.at) - yaw).abs() > field {
        return 0.0;
    }
    let eye = feet + Vec3::Y * EYE;
    let heights = match (prey.in_car, prey.crouched) {
        (true, _) => [1.2, 0.8],
        (_, true) => [1.05, 0.6],
        _ => [1.62, 1.0],
    };
    let shown = heights.iter().filter(|h| clear(world, eye, prey.at + Vec3::Y * **h)).count();
    if shown == 0 {
        return 0.0;
    }
    let seconds = SURE.0 + (SURE.1 - SURE.0) * (far / range).powf(1.3);
    let moving = match prey.speed {
        s if s < 0.2 => 0.75,
        s if s > 3.0 => 1.5,
        _ => 1.0,
    };
    shown as f32 * 0.5 / seconds * moving * keen
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseKind {
    Step,
    /// To call one of them over.
    Whistle,
    /// Something thrown.
    Thud,
    Glass,
    Fight,
    Shot,
    Crash,
}
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    pub at: Vec3,
    pub kind: NoiseKind,
    /// Heard this far in the open.
    pub reach: f32,
}

/// How far one's steps are heard.
pub fn steps(speed: f32, crouched: bool, rain: f32) -> f32 {
    let loud = match speed {
        s if s < 0.3 => 0.0,
        _ if crouched => 1.2,
        s if s > 3.0 => 11.0,
        _ => 4.2,
    };
    loud * (1.0 - 0.4 * rain.clamp(0.0, 1.0))
}

/// Walls and floors take half of a sound's reach.
pub fn hears(world: &World, feet: Vec3, noise: &Noise) -> bool {
    let far = feet.distance(noise.at);
    far <= noise.reach && (far <= noise.reach * 0.5 || clear(world, feet + Vec3::Y * EYE, noise.at + Vec3::Y * 0.8))
}
