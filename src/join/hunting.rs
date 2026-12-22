//! Joins the hunt: its solid lodge and hides, the lantern, what the player carries, arms full of game, what the police hear of, the
//! sign on the HUD, the clothes of its people and the city's material.

use super::solids::key;
use crate::{core::Between, look::Retro, stage::Stage};
use bevy::prelude::*;
use oc_combat::{plugin::Combatant, wants::HandsFull};
use oc_contract::{Phase, Player};
use oc_figures::wants::Colours;
use oc_hideouts::wants::Carries;
use oc_hud::wants::{Bar, Bars};
use oc_hunting::wants::{Arms, ArmsFull, Burden, Dress, HuntingMesh, LAMP, Reported, Sign, Walls, Who};
use oc_police::wants::Learned;
use oc_sky::wants::Beacons;
use oc_vehicles::wants::ChangeSolids;

/// The keys of what is solid of it, and of its bar.
const OURS: &str = "hunting";

pub struct HuntingJoin;
impl Plugin for HuntingJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, |mut beacons: ResMut<Beacons>| beacons.0.push(LAMP))
            .add_systems(Update, (walls, arms, load, dress, reports).in_set(Between::Begin))
            .add_systems(Update, sign.in_set(Between::Answer))
            .add_systems(Update, clothe.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// The lodge and the hides stand among the city's solids.
fn walls(walls: Res<Walls>, mut there: Local<usize>, mut change: MessageWriter<ChangeSolids>) {
    if !walls.is_changed() {
        return;
    }
    for i in walls.0.len()..*there {
        change.write(ChangeSolids::Remove { key: key(OURS, i) });
    }
    for (i, solid) in walls.0.iter().enumerate() {
        change.write(ChangeSolids::Put { key: key(OURS, i), solid: *solid });
    }
    *there = walls.0.len();
}

fn arms(me: Query<&Combatant, With<Player>>, mut arms: ResMut<Arms>) {
    let now = || me.single().ok().map(|c| c.arms.all().iter().map(|a| a.weapon.id));
    let same = match (&arms.0, now()) {
        (Some(old), Some(new)) => old.iter().copied().eq(new),
        (old, new) => old.is_none() && new.is_none(),
    };
    if !same {
        arms.0 = now().map(Iterator::collect);
    }
}

type Load = (Entity, Has<HandsFull>, Has<Burden>, Has<Carries>);

/// Whoever drags game can neither shoot nor draw; whoever has their arms full already cannot take hold of any.
fn load(mut commands: Commands, me: Query<Load, With<Player>>, mut let_go: RemovedComponents<Burden>, mut full: ResMut<ArmsFull>) {
    let Ok((entity, hands, burden, carries)) = me.single() else { return };
    let was_ours = let_go.read().any(|e| e == entity);
    if burden && !hands {
        commands.entity(entity).try_insert(HandsFull);
    } else if was_ours && !burden && !carries {
        commands.entity(entity).try_remove::<HandsFull>();
    }
    full.set_if_neq(ArmsFull(hands && !burden && !was_ours));
}

/// Whoever shoots at something protected loses the licence once the police know of it.
fn reports(mut learned: MessageReader<Learned>, mut reported: MessageWriter<Reported>) {
    reported.write_batch(learned.read().map(|l| Reported { began: l.began }));
}

/// Red while the hunter is easily noticed.
fn sign(sign: Res<Sign>, mut bars: ResMut<Bars>) {
    if !sign.is_changed() {
        return;
    }
    if let Some((text, fill)) = sign.0 {
        bars.0.insert(OURS, Bar { text: text.into(), fill, good: fill < 0.4 });
    } else if bars.0.contains_key(OURS) {
        bars.0.remove(OURS);
    }
}

/// The hunter in green with a hat, the poacher in brown and with a cap.
fn dress(mut commands: Commands, new: Query<(Entity, &Dress), Added<Dress>>) {
    for (e, dress) in &new {
        let (top, legs, hat) = match dress.0 {
            Who::Hunter => (0x4a5a34, 0x5a4a34, 0x3f4a2c),
            Who::Poacher => (0x3c3630, 0x33363a, 0x2a2c30),
        };
        commands.entity(e).try_insert(Colours { top, legs, hat: Some(hat) });
    }
}

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<HuntingMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}

#[cfg(test)]
mod tests {
    use oc_city::{collide::World, export::City};
    use oc_hunting::lodge::{HIDES, Places};
    use std::path::Path;

    #[test]
    fn the_real_city_has_room_for_the_lodge_and_every_hide() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let mut world = World::from_city(&City::read(&folder).unwrap());
        world.add(oc_interiors::solids(&oc_interiors::rooms()));
        world.add(oc_wilds::places::solids());
        let places = Places::find(&world);
        assert!(places.lodge && places.hides.len() == HIDES.len(), "{places:?}");
    }
}
