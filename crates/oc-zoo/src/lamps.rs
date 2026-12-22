//! The lamps that light the ground at night, for whoever draws it.

use crate::{build::LAMP_HIGH, flat, layout::*, lift};
use glam::{Vec3, Vec4};
use std::sync::LazyLock;

/// How far a lamp lights, and those in the snake house.
const REACH: f32 = 13.0;
const INDOORS: f32 = 7.0;
/// Lamps farther away are not worth one of the few the shader has.
const NEAR: f32 = 80.0;

/// Each lamp's place and reach.
pub static BULBS: LazyLock<Vec<Vec4>> = LazyLock::new(|| {
    let house = &PENS[SNAKES];
    let outside = LAMPS.iter().map(|l| lift(*l, LAMP_HIGH - 0.3).extend(REACH));
    let doors =
        [lift(house.at(2.6, -1.0), LAMP_HIGH - 0.3).extend(REACH), lift(CAFE_LIGHT, 2.8).extend(9.0), lift(OFFICE_LIGHT, 2.4).extend(8.0)];
    let inside = [4.5, 14.0].map(|d| lift(house.at(0.0, d), 2.6).extend(INDOORS));
    outside.chain(doors).chain(inside).collect()
});
const CAFE_LIGHT: glam::Vec2 = v(CAFE[2] + 1.2, (CAFE[1] + CAFE[3]) / 2.0);
const OFFICE_LIGHT: glam::Vec2 = v((OFFICE[0] + OFFICE[2]) / 2.0, OFFICE[3] + 0.8);

/// Those near an eye; none when it is not at the zoo.
pub fn near(eye: Vec3) -> impl Iterator<Item = Vec4> {
    let there = away(flat(eye)) < NEAR;
    BULBS.iter().copied().filter(move |b| there && b.truncate().distance_squared(eye) < NEAR * NEAR)
}
