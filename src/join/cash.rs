//! Joins the cash machines: their boxes stand on the walls, and the screen of each shines. Its sign is one of the sky's.

use super::shapes::dress;
use crate::{
    core::Between,
    look::*,
    stage::{Patch, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_cash::{
    places::{MACHINES, lit},
    wants::{Block, Blocks},
};
use oc_contract::{Phase, Town};
use oc_economy::{buildings, wants as economy};

pub struct CashJoin;
impl Plugin for CashJoin {
    fn build(&self, app: &mut App) {
        let drawn = resource_exists::<Stage>.and_then(resource_exists::<Town>);
        app.add_systems(Update, boxes.in_set(Between::Answer)).add_systems(Update, screens.in_set(Phase::Show).run_if(drawn));
    }
}

fn boxes(mut asked: MessageReader<Blocks>, mut build: MessageWriter<economy::Blocks>) {
    let one = |b: &Block| buildings::Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
    build.write_batch(asked.read().map(|b| economy::Blocks { key: b.key.clone(), blocks: b.blocks.iter().map(one).collect() }));
}

/// A mesh for each machine, once, drawn as far as the houses are.
fn screens(mut commands: Commands, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut done: Local<bool>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    for m in &MACHINES {
        let mut out = Builder::default();
        let b = lit(m);
        out.block(b.centre, b.size, Paint::new(b.colour, Layer::Plain).code(LAMP));
        let patch = Patch { centre: m.stand(), detail: false, gone: false };
        commands.spawn((dress(&stage, &mut meshes, out.finish()), MeshTag::new(0), Transform::IDENTITY, Visibility::Hidden, patch));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{collide::World, export::City};
    use oc_cash::places::{GROUND, SIZE};
    use std::path::Path;

    /// The street robs people at the machines that are there.
    #[test]
    fn those_who_are_robbed_stand_at_a_machine() {
        let robbed: Vec<_> = oc_encounters::place::machines().collect();
        assert_eq!(robbed.len(), MACHINES.len());
        for (m, (at, out)) in MACHINES.iter().zip(robbed) {
            assert!(m.stand().distance(at) < 0.02 && m.out == out, "{} is not at {at}", m.id);
        }
    }

    #[test]
    fn machines_hang_on_walls_and_one_walks_up_to_them() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let world = World::from_city(&City::read(&folder).unwrap());
        let free = |p: Vec2, half: Vec2| world.rect_contact(p, Vec2::Y, half, 0.35, 1.9).is_none();
        for m in &MACHINES {
            assert!((world.ground(m.stand(), 1.0, 0.0) - GROUND).abs() < 0.02, "{} stands on another height", m.id);
            for i in 0..8 {
                assert!(free(m.point(0.0, 0.75 + i as f32 * 0.5), Vec2::splat(0.3)), "{}: something is in the way", m.id);
            }
            assert!(free(m.point(0.0, 0.05), Vec2::new(SIZE.x / 2.0, 0.04)), "{} is in the wall", m.id);
            assert!(!free(m.point(0.0, -SIZE.z / 2.0), Vec2::new(SIZE.x / 2.0, SIZE.z / 2.0 + 0.1)), "{} hangs in the air", m.id);
        }
    }
}
