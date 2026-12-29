//! Joins the building on the plots: its boxes go to the economy's, and the crew on the plots is drawn as boxes.
//! The plugin itself decides what stands and where; this only carries it over.

use super::shapes::dress;
use crate::{core::Between, look::*, stage::Stage};
use bevy::prelude::*;
use oc_build::{
    plugin::{BuildPlugin, Crew},
    wants::{Block, Blocks},
};
use oc_contract::Phase;
use oc_economy::{buildings, wants as economy};

pub struct BuildJoin;
impl Plugin for BuildJoin {
    fn build(&self, app: &mut App) {
        app.add_plugins(BuildPlugin)
            .add_systems(Update, boxes.in_set(Between::Answer))
            .add_systems(Update, crew_meshes.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

fn boxes(mut asked: MessageReader<Blocks>, mut build: MessageWriter<economy::Blocks>) {
    let one = |b: &Block| buildings::Block {
        centre: Vec3::from_array(b.centre),
        size: Vec3::from_array(b.size),
        yaw: b.yaw,
        colour: b.colour,
        solid: b.solid,
    };
    build.write_batch(asked.read().map(|b| economy::Blocks { key: b.key.clone(), blocks: b.blocks.iter().map(one).collect() }));
}

/// A box for each crew member, drawn at its feet, once it has been made.
fn crew_meshes(mut commands: Commands, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, fresh: Query<(Entity, &Crew), Added<Crew>>) {
    for (entity, crew) in &fresh {
        let mut out = Builder::default();
        out.block(Vec3::new(0.0, crew.size.y / 2.0, 0.0), crew.size, Paint::new(crew.colour, Layer::Plain).code(LAMP));
        commands.entity(entity).insert(dress(&stage, &mut meshes, out.finish()));
    }
}
