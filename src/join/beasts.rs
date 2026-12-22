//! Joins the kit for animals: whatever shows a batch of it wears the city's material, and its big ones are solid.

use super::{scenes::Moves, solids::key};
use crate::{core::Between, look::Retro, stage::Stage};
use bevy::{mesh::MeshTag, prelude::*};
use oc_beasts::mesh::{Backs, BeastMesh};
use oc_city::collide::Obb;
use oc_contract::{Phase, Town};
use oc_vehicles::wants::ChangeSolids;

pub struct BeastsJoin;
impl Plugin for BeastsJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Backs>()
            .add_systems(Update, backs.in_set(Between::Begin))
            .add_systems(Update, clothe.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// Far from the numbers that a crate gives its own houses under the same name.
const FROM: usize = 0x1000_0000;

fn backs(
    town: Option<Res<Town>>,
    backs: Res<Backs>,
    mut there: Local<Vec<(&'static str, u32, Obb)>>,
    mut change: MessageWriter<ChangeSolids>,
) {
    if town.is_some_and(|t| t.is_changed()) {
        there.clear();
    }
    let now = backs.all();
    there.retain(|a| {
        let stays = now.iter().any(|b| (a.0, a.1) == (b.0, b.1));
        if !stays {
            change.write(ChangeSolids::Remove { key: key(a.0, FROM + a.1 as usize) });
        }
        stays
    });
    for b in now {
        let old = there.iter().position(|a| (a.0, a.1) == (b.0, b.1));
        if old.is_some_and(|i| there[i].2.centre == b.2.centre && there[i].2.axes == b.2.axes && there[i].2.half == b.2.half) {
            continue;
        }
        change.write(ChangeSolids::Put { key: key(b.0, FROM + b.1 as usize), solid: b.2 });
        match old {
            Some(i) => there[i] = *b,
            None => there.push(*b),
        }
    }
}

type Naked = (With<BeastMesh>, Without<MeshMaterial3d<Retro>>);

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<(Entity, &MeshTag), Naked>) {
    for (e, tag) in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
        // Houses and fences wear it too, with a tag of 0: they stay in the picture of a sequence.
        if *tag != MeshTag::new(0) {
            commands.entity(e).try_insert(Moves);
        }
    }
}
