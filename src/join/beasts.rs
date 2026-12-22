//! Joins the kit for animals: whatever shows a batch of it wears the city's material.

use crate::{look::Retro, stage::Stage};
use bevy::prelude::*;
use oc_beasts::mesh::BeastMesh;
use oc_contract::Phase;

pub struct BeastsJoin;
impl Plugin for BeastsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, clothe.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<BeastMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}
