//! The needles of whatever the player drives, rides, sails or flies, as they see them in first person. The dials are a part of the
//! dashboard; a needle is an entity of its own, all with one mesh, and there are none unless somebody looks at them.

use crate::{
    game::Game,
    join::shapes,
    look::TAG_TINT,
    stage::{Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_air::plugin::Aircraft;
use oc_cockpit::{Face, needle};
use oc_contract::Body;
use oc_fuel::wants::Gauge;

/// A dial of the vehicle: where its middle is and how it leans, how large it is, and what it tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dial {
    pub at: Vec3,
    pub leans: Quat,
    pub r: f32,
    pub face: Face,
}

#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Needle(Dial);

/// What the dials can tell now: metres a second, 0 to 1, metres over the sea, and metres a second upwards.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Told {
    speed: f32,
    fuel: f32,
    height: f32,
    climb: f32,
}

/// One turn of the needle is so many metres of height, and to one end of its scale so many metres a second of climb.
const ROUND: f32 = 500.0;
const CLIMBS: f32 = 20.0;

impl Told {
    fn turn(&self, face: Face) -> f32 {
        face.turn(match face {
            Face::Speed(_) => face.part(self.speed),
            Face::Fuel => self.fuel,
            Face::Height => (self.height.max(0.0) / ROUND).fract(),
            Face::Climb => 0.5 + 0.5 * self.climb / CLIMBS,
        })
    }
}

/// Puts a needle on each of these, as parts of `on`. `made` keeps the one mesh.
pub(super) fn add(
    commands: &mut Commands,
    (stage, meshes): (&Res<Stage>, &mut Assets<Mesh>),
    made: &mut Option<Drawn>,
    on: Entity,
    dials: &[Dial],
) {
    let drawn = made.get_or_insert_with(|| {
        let mut fit = super::Fit(default());
        fit.add(&needle(1.0));
        shapes::dress(stage, meshes, fit.0.finish())
    });
    for dial in dials {
        let at = Transform::from_translation(dial.at).with_rotation(dial.leans).with_scale(Vec3::splat(dial.r));
        commands.spawn((drawn.clone(), at, MeshTag::new(TAG_TINT | 0xff_ffff), Needle(*dial), ChildOf(on)));
    }
}

/// Turns them.
pub(crate) fn turn(
    (game, gauge): (Res<Game>, Option<Res<Gauge>>),
    bodies: Query<&Body>,
    crafts: Query<&Aircraft>,
    mut needles: Query<(&Needle, &mut Transform)>,
) {
    if needles.is_empty() {
        return;
    }
    let Some(vehicle) = game.at_wheel else { return };
    // What has no tank never runs dry.
    let fuel = gauge.and_then(|g| g.0).unwrap_or(1.0);
    let told = if let Ok(Aircraft { craft, .. }) = crafts.get(vehicle) {
        Told { speed: craft.velocity.length(), fuel, height: craft.at.y, climb: craft.velocity.y }
    } else {
        // As the HUD counts it.
        let speed = bodies.get(vehicle).map_or(0.0, |b| b.velocity.with_y(0.0).length());
        Told { speed, fuel, ..default() }
    };
    for (needle, mut at) in &mut needles {
        let to = needle.0.leans * Quat::from_rotation_z(told.turn(needle.0.face));
        if at.rotation != to {
            at.rotation = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_needles_go_with_the_clock_as_more_is_told() {
        let speed = Face::speed(50.0);
        let of = |face: Face, told: Told| told.turn(face);
        let slow = Told { speed: 10.0, fuel: 0.2, height: 40.0, climb: -5.0 };
        let fast = Told { speed: 30.0, fuel: 0.9, height: 120.0, climb: 5.0 };
        for face in [speed, Face::Fuel, Face::Height, Face::Climb] {
            assert!(of(face, slow) < of(face, fast) - 0.3, "{face:?}");
        }
        // At rest the needle stands on the first mark, and one that has no more scale stays at its end.
        assert_eq!(of(speed, Told::default()), -oc_cockpit::DIAL_TURNS);
        assert_eq!(of(speed, Told { speed: 400.0, ..default() }), oc_cockpit::DIAL_TURNS);
        // Level flight points to the left, as in a real one.
        assert!((of(Face::Climb, Told::default()) + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    }

    /// The needle starts straight up and is seen turning with the clock: to the driver's right, where x is less.
    #[test]
    fn with_the_clock_is_to_the_right() {
        let tip = Quat::from_rotation_z(0.5) * Vec3::Y;
        assert!(tip.x < -0.4 && tip.y > 0.8);
    }
}
