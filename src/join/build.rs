//! Joins the building on the plots: its boxes go to the economy's. The van and the crew are made by the game's own cars and people,
//! so there is nothing to draw here. The plugin decides what stands and where; this only carries it over.

use crate::core::Between;
use bevy::prelude::*;
use oc_build::{
    plugin::BuildPlugin,
    wants::{Block, Blocks, Changed},
};
use oc_economy::{buildings, wants as economy};

pub struct BuildJoin;
impl Plugin for BuildJoin {
    fn build(&self, app: &mut App) {
        if crate::systems::early_in(app) {
            app.add_plugins(BuildPlugin).add_systems(Update, boxes.in_set(Between::Answer));
        } else {
            // The streets listen for it whether anybody builds or not.
            app.add_message::<Changed>();
        }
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
