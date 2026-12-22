//! Joins the life in the sea: the moving water, who swims, where birds go in, the whale boat's helm, and the city's material. Big
//! animals and the reef are solid: the reef's rocks stand among the city's solids, and whoever swims or sails into one of them is
//! pushed aside.

use crate::{core::Between, look::Retro, stage::Stage};
use bevy::prelude::*;
use oc_city::collide::Obb;
use oc_contract::{Body, Phase, Player, Town};
use oc_sealife::{
    life::Life,
    marks, reef,
    wants::{Bulks, Feeding, Heading, InWater, SeaMesh, Stones, Swell},
};
use oc_water::{
    plugin::{Craft, Water},
    swim::Swimmer,
    wants::{SHORE, Sail},
    water::Sea,
};
use std::sync::Arc;

pub struct SealifeJoin;
impl Plugin for SealifeJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (water, birds, headings).in_set(Between::Begin))
            .add_systems(Update, aside.after(Water::Moves).in_set(Phase::Move).run_if(resource_exists::<Town>))
            .add_systems(Update, clothe.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// What stands there for good, for a new city's solids.
pub fn solids() -> Vec<Obb> {
    let rocks = reef::rocks(&SHORE.bed);
    rocks.iter().map(|r| r.solid()).chain([marks::board()]).collect()
}

fn water(sea: Option<Res<Sea>>, mut swell: ResMut<Swell>, mut wet: ResMut<InWater>, me: Query<Has<Swimmer>, With<Player>>) {
    if let Some(sea) = sea {
        let sea = *sea;
        swell.0 = Some(Arc::new(move |p| sea.surface(p).map_or(-100.0, |s| s.height)));
    }
    wet.set_if_neq(InWater(me.single().unwrap_or(false)));
}

/// Gulls and pelicans that are just going in: there are fish under them.
fn birds(zoo: Option<Res<oc_animals::plugin::Zoo>>, mut feeding: ResMut<Feeding>) {
    let all = zoo.iter().filter_map(|z| z.fauna.as_ref()).flat_map(|f| f.all());
    let dives = all.filter(|c| c.pose == oc_animals::creature::Pose::Plunge && c.at.y < 1.0).map(|c| c.at);
    if !feeding.0.is_empty() {
        feeding.0.clear();
    }
    feeding.0.extend(dives.take(4));
}

fn headings(
    mut commands: Commands,
    mut boats: Query<(Entity, &Heading, Option<&mut Sail>), Changed<Heading>>,
    mut done: RemovedComponents<Heading>,
) {
    for (boat, Heading(h), sail) in &mut boats {
        let new = Sail { to: h.to, pace: h.pace, stop: h.stop };
        match sail {
            Some(mut sail) => _ = sail.set_if_neq(new),
            None => _ = commands.entity(boat).try_insert(new),
        }
    }
    for boat in done.read() {
        if let Ok(mut boat) = commands.get_entity(boat) {
            boat.try_remove::<Sail>();
        }
    }
}

type Swims = (With<Player>, With<Swimmer>, Without<Craft>);

/// The player does not swim through rocks or animals, and a boat does not sail through a whale.
fn aside(
    (bulks, stones): (Res<Bulks>, Res<Stones>),
    mut me: Query<&mut Body, Swims>,
    mut boats: Query<(&mut Craft, &mut Body), Without<Player>>,
) {
    if let Ok(mut body) = me.single_mut() {
        let middle = body.at + Vec3::Y * 1.2;
        let off = Life::keep_out(&stones.0, &bulks.0, middle, 0.35) - middle;
        if off != Vec3::ZERO {
            body.at += off;
        }
    }
    for b in bulks.0.iter().filter(|b| b.heavy) {
        for (mut craft, mut body) in &mut boats {
            if body.at.distance_squared((b.from + b.to) / 2.0) > 900.0 {
                continue;
            }
            // The hull as a row of three round things.
            let (way, wide) = (Quat::from_rotation_y(body.yaw) * Vec3::Z, body.half.x);
            let mut off = Vec3::ZERO;
            for along in [-1.0, 0.0, 1.0] {
                let p = body.at + off + way * along * (body.half.z - wide).max(0.0);
                let out = Life::keep_out(&oc_sealife::reef::Reef::default(), &[*b], p, wide) - p;
                off += Vec3::new(out.x, 0.0, out.z);
            }
            if off != Vec3::ZERO {
                body.at += off;
                craft.boat.at += off;
            }
        }
    }
}

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<SeaMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_sealife::{
        places::{BERTH, BERTH_YAW, REEF},
        senses::Told,
        tasks::{Aboard, Leg, Tasks},
    };
    use oc_water::{
        boat::{self, Boat, Model},
        pilot::pilot,
    };

    /// The skipper's words, the water's pilot and the real hull together.
    #[test]
    fn the_whale_boat_leaves_its_berth_and_finds_it_again() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/boats/heron_cruiser.json");
        let m = Model::read(&std::fs::read_to_string(file).unwrap()).unwrap();
        let sea = Sea::new(0.0, Vec2::ZERO, 0.0);
        // The seaplane at its dock lies just beyond the berth.
        let others = [(Vec2::new(632.0, 238.6), Vec2::ZERO, 6.5)];
        for seed in [1, 2] {
            let (life, mut tasks, mut told, mut news) = (Life::new(seed), Tasks::default(), Told::default(), Vec::new());
            let mut b = Boat::new(BERTH, BERTH_YAW, &sea);
            tasks.trip.leg = Leg::Boarding(75.0);
            let (mut seconds, mut reef) = (0.0, f32::MAX);
            loop {
                let at = Vec2::new(b.at.x, b.at.z);
                let now = Aboard { boat: at, speed: b.speed().abs(), skipper: true, player: true, robbed: false, fit: true };
                let Some(s) = tasks.sail(&now, &life, 0.1, &mut told) else { break };
                let helm = pilot(&Sail { to: s.to, pace: s.pace, stop: s.stop }, &b, &m, &others);
                for _ in 0..(0.1 / boat::STEP).round() as u32 {
                    b.step(&m, &helm, [true, true, false, false], &sea, &mut news);
                }
                seconds += 0.1;
                reef = reef.min(at.distance(REEF));
            }
            let end = Vec2::new(b.at.x, b.at.z);
            assert!(tasks.done.trips == 1 && end.distance(BERTH) < 6.0, "seed {seed}: at {end} after {seconds} s");
            assert!(seconds < 330.0 && reef > 45.0, "seed {seed}: {seconds} s, {reef} m from the reef");
            assert!(news.iter().all(|n| !matches!(n, boat::News::Hit { .. })), "seed {seed}: {news:?}");
        }
    }
}
