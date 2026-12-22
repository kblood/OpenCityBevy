//! Joins the alligators: the moving water, who swims, the player's leg while one of them has it, and the phone's camera.

use crate::core::Between;
use bevy::prelude::*;
use oc_camera::wants::{Take, Wildlife};
use oc_contract::{Body, Phase, Player};
use oc_gators::{
    plugin::Gators,
    wants::{Gripped, InWater, Snapped, Swell},
};
use oc_water::{plugin::Water, swim::Swimmer, water::Sea};
use std::sync::Arc;

pub struct GatorsJoin;
impl Plugin for GatorsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (water, pictures).in_set(Between::Begin))
            .add_systems(Update, holds_on.after(Water::Moves).in_set(Phase::Move));
    }
}

fn water(sea: Option<Res<Sea>>, mut swell: ResMut<Swell>, mut wet: ResMut<InWater>, me: Query<Has<Swimmer>, With<Player>>) {
    if let Some(sea) = sea {
        let sea = *sea;
        swell.0 = Some(Arc::new(move |p| sea.surface(p).map_or(-100.0, |s| s.height)));
    }
    wet.set_if_neq(InWater(me.single().unwrap_or(false)));
}

/// Whoever is held gets half a metre away, and no farther.
fn holds_on(gripped: Res<Gripped>, mut me: Query<&mut Body, With<Player>>) {
    let (Some(at), Ok(mut body)) = (gripped.0, me.single_mut()) else { return };
    let off = Vec2::new(body.at.x - at.x, body.at.z - at.z);
    let back = off - off.clamp_length_max(0.5);
    if back != Vec2::ZERO {
        (body.at.x, body.at.z) = (body.at.x - back.x, body.at.z - back.y);
    }
}

/// What the camera knows by name, and that a picture is taken.
fn pictures(gators: Res<Gators>, mut wild: ResMut<Wildlife>, mut takes: MessageReader<Take>, mut snapped: MessageWriter<Snapped>) {
    if takes.read().count() > 0 {
        snapped.write(Snapped);
    }
    let ours = |name: &str| name.contains("alligator") || name.contains("crocodile") || name.contains("Landlord");
    if gators.pack.all.is_empty() && !wild.0.iter().any(|w| ours(&w.0)) {
        return;
    }
    wild.0.retain(|w| !ours(&w.0));
    wild.0.extend(gators.pack.seen().take(8).map(|(name, at)| (name.to_string(), at)));
}
