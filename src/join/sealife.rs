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
        berths::{BERTHS, ROUTES},
        boat::{self, Boat, Model},
        pilot::pilot,
    };
    use serde_json::Value;
    use std::path::{Path, PathBuf};

    fn read(path: impl AsRef<Path>) -> Option<String> {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)).ok()
    }
    fn json(path: impl AsRef<Path>) -> Option<Value> {
        serde_json::from_str(&read(path)?).ok()
    }
    fn vec(v: &Value) -> Option<Vec<f32>> {
        v.as_array()?.iter().map(|n| n.as_f64().map(|n| n as f32)).collect()
    }
    /// A boat's or an aircraft's solid parts seen from above, middle and half size, and its length. Cars have none of these files.
    fn plan(model: &str) -> Option<(Vec<(Vec2, Vec2)>, f32)> {
        let file = ["boats", "aircraft"].iter().find_map(|d| json(format!("assets/{d}/{model}.json")))?;
        let part = |b: &Value| vec(&b["at"]).zip(vec(&b["half"])).map(|(at, half)| (Vec2::new(at[0], at[2]), Vec2::new(half[0], half[2])));
        Some((file["solids"].as_array()?.iter().filter_map(part).collect(), vec(&file["size"])?[2]))
    }
    /// How far a place is from the hull of the whale boat in its berth.
    fn off(p: Vec2) -> f32 {
        const HALF: Vec2 = Vec2::new(5.25, 1.7);
        ((p - BERTH).abs() - HALF).max(Vec2::ZERO).length()
    }

    /// Whatever lies in the way there keeps the whale boat from coming: other boats, aircraft on the water, what missions put
    /// down, boats on their rounds, and the ferry.
    #[test]
    fn nobody_else_has_the_whale_boats_berth() {
        let mut lying: Vec<(String, String, Vec2, f32)> = Vec::new();
        for b in &BERTHS {
            let m = Model::read(&read(format!("assets/boats/{}.json", b.boat)).unwrap()).unwrap();
            lying.push(("the harbour".into(), b.boat.into(), b.place(&m), b.yaw));
        }
        lying.extend(oc_air::places::SPOTS.iter().map(|s| ("the airfield".into(), s.model.into(), Vec2::new(s.at.x, s.at.z), s.yaw)));
        let missions = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/missions");
        for file in std::fs::read_dir(missions).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "json")) {
            let mission = json(&file).unwrap();
            for car in mission["cars"].as_object().into_iter().flat_map(|c| c.values()) {
                // Some stand at a place with a name, on land.
                if let (Some(model), Some(at)) = (car["model"].as_str(), vec(&car["at"])) {
                    let yaw = car["yaw"].as_f64().unwrap_or(0.0) as f32;
                    lying.push((file.display().to_string(), model.into(), Vec2::new(at[0], at[at.len() - 1]), yaw));
                }
            }
        }
        let mut boats = 0;
        for (who, model, at, yaw) in &lying {
            let Some((parts, _)) = plan(model) else { continue };
            boats += 1;
            let turn = Quat::from_rotation_y(*yaw);
            let spread = |i: i32| i as f32 / 4.0;
            let points = parts.iter().flat_map(|(middle, half)| {
                (-4..=4).flat_map(move |i| (-4..=4).map(move |j| *middle + *half * Vec2::new(spread(i), spread(j))))
            });
            let gap = points.map(|p| off(*at + (turn * Vec3::new(p.x, 0.0, p.y)).xz())).fold(f32::MAX, f32::min);
            // Within eight metres its boat is not even made.
            assert!(gap > 2.0 && at.distance(BERTH) > 8.0, "{model} of {who} at {at}: {gap} m from the whale boat");
        }
        assert!(boats > 30, "only {boats} boats and aircraft found");

        let mut ways: Vec<(&str, &str, Vec2, Vec2)> = Vec::new();
        for r in &ROUTES {
            let next = r.points.iter().cycle().skip(1);
            ways.extend(r.points.iter().zip(next).map(|(a, b)| ("a round", r.boat, *a, *b)));
        }
        // The ferry comes with another crate, and may not be joined yet: its landings are read from the source.
        if let Some(ferry) = read("crates/oc-transit/src/ferry.rs") {
            let all = |what: &str| -> Vec<Vec2> {
                let mark = format!("{what}: Vec2::new(");
                let after = ferry.split(&mark).skip(1).filter_map(|s| s.split_once(')'));
                let pair = after.filter_map(|(s, _)| s.split_once(',')).map(|(x, z)| (x.trim().parse(), z.trim().parse()));
                pair.map(|(x, z)| Vec2::new(x.unwrap(), z.unwrap())).collect()
            };
            let (berths, stages) = (all("berth"), all("stage"));
            assert!(berths.len() > 1 && berths.len() == stages.len(), "the ferry's landings are written differently now");
            ways.extend(berths.windows(2).map(|w| ("the ferry", "heron_cruiser", w[0], w[1])));
            for stage in stages {
                assert!(off(stage) > 6.0, "a stage of the ferry at {stage}");
            }
        }
        for (who, model, a, b) in ways {
            let along = ((BERTH - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            let gap = off(a.lerp(b, along)) - plan(model).unwrap().1 / 2.0;
            assert!(gap > 3.0, "{who}, {model} from {a} to {b}: passes {gap} m from the whale boat");
        }
    }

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
