//! Joins the horses: the grounds in the city's solids and lamps, riders for the figures and the walker, falls, the bar of breath,
//! the camera behind a horse, and the city's material.

use super::{solids, water};
use crate::{
    collide::Obb,
    core::{self, Between},
    game::{Game, Ride},
    look::Retro,
    player::Walker,
    sim::Knocked,
    stage::Stage,
};
use bevy::prelude::*;
use oc_contract::*;
use oc_figures::wants::{Perch, Rides};
use oc_hideouts::wants::{Lamp, Lamps, Noticed};
use oc_horses::{
    places,
    plugin::{Horses, Mount},
    wants::{Bulk, Gauge, HorseMesh, Jolt, Quiet, Rider, Thrown},
};
use oc_hud::wants::{Bar, Bars};
use oc_sky::wants::Beacons;
use oc_vehicles::wants::{ChangeSolids, Shove};

pub struct HorsesJoin;
impl Plugin for HorsesJoin {
    fn build(&self, app: &mut App) {
        let there = resource_exists::<Town>;
        app.add_systems(Startup, beacons)
            .add_systems(Update, (backs, quiet).in_set(Between::Begin))
            .add_systems(Update, grounds.in_set(Between::Answer).run_if(there))
            .add_systems(Update, (figures, falls).after(Horses::Moves).in_set(Phase::Move))
            .add_systems(
                Update,
                (settle, ride)
                    .chain()
                    .after(core::carry_seated)
                    .after(water::ride)
                    .before(core::follow_player)
                    .in_set(Between::Drive)
                    .run_if(there),
            )
            .add_systems(Update, bars.after(Phase::React).before(Phase::Show))
            .add_systems(Update, (clothe, lights).in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// The barn, the fences and the hill join the city once.
fn grounds(mut town: ResMut<Town>, game: Option<ResMut<Game>>, mut built: Local<bool>) {
    let Some(mut game) = game.filter(|_| !*built) else { return };
    *built = true;
    solids::edit(&mut town, &mut game, |world| world.add(places::solids()));
}

/// The lamps of the yard are seen from far away.
fn beacons(mut all: ResMut<Beacons>) {
    all.0.extend(places::lamps());
}

/// Tells the light of our lamps from that of the hideouts.
const GLOW: u32 = 0xffe0a7;
/// The shader has few bulbs, and the hideouts want theirs.
const BULBS: usize = 4;

/// By night the nearest lamps light the ground.
fn lights(view: Res<View>, light: Res<oc_sky::wants::Light>, mut lamps: ResMut<Lamps>, mut all: Local<Vec<Vec3>>) {
    let here = light.look.night > 0.35 && places::off_grounds(Vec2::new(view.eye.x, view.eye.z)) < 90.0;
    let there = lamps.0.iter().filter(|l| l.colour == GLOW).count();
    if !here {
        if there > 0 {
            lamps.0.retain(|l| l.colour != GLOW);
        }
        return;
    }
    if all.is_empty() {
        all.extend(places::lamps().iter().map(|l| l.0));
    }
    // A handful of lamps: sorting them costs nothing.
    all.sort_by(|a, b| a.distance_squared(view.eye).total_cmp(&b.distance_squared(view.eye)));
    let near = || all.iter().take(BULBS).map(|at| Lamp { at: *at, reach: 9.0, colour: GLOW });
    if there != all.len().min(BULBS) || near().any(|l| !lamps.0.contains(&l)) {
        lamps.0.retain(|l| l.colour != GLOW);
        lamps.0.extend(near());
    }
}

/// Near guards a whistle is meant for them.
fn quiet(noticed: Option<Res<Noticed>>, mut quiet: ResMut<Quiet>) {
    quiet.set_if_neq(Quiet(noticed.is_some_and(|n| n.near)));
}

/// Horses that stand, and the rails of the course, among the city's solids.
fn backs(town: Option<Res<Town>>, bulk: Res<Bulk>, mut there: Local<Vec<(u32, Obb)>>, mut change: MessageWriter<ChangeSolids>) {
    let new = town.is_some_and(|t| t.is_changed());
    if new {
        there.clear();
    } else if !bulk.is_changed() {
        return;
    }
    let same = |a: &(u32, Obb), b: &(u32, Obb)| a.0 == b.0 && a.1.centre == b.1.centre && a.1.axes == b.1.axes;
    for (i, _) in there.iter().filter(|a| !bulk.0.iter().any(|b| a.0 == b.0)) {
        change.write(ChangeSolids::Remove { key: solids::key("horses", *i as usize) });
    }
    for b in bulk.0.iter().filter(|b| !there.iter().any(|a| same(a, b))) {
        change.write(ChangeSolids::Put { key: solids::key("horses", b.0 as usize), solid: b.1 });
    }
    there.clone_from(&bulk.0);
}

fn figures(
    mut commands: Commands,
    mut riders: Query<(Entity, &Rider, Option<&mut Rides>)>,
    mut down: RemovedComponents<Rider>,
    others: Query<(), Without<Rider>>,
) {
    for (who, r, old) in &mut riders {
        let new = Rides { pose: Perch::Astride, seat: r.hip, turn: r.turn, hands: r.hands, feet: r.feet, torso_lean: r.lean };
        match old {
            Some(mut old) => *old = new,
            None => _ = commands.entity(who).try_insert(new),
        }
    }
    for who in down.read().filter(|who| others.contains(*who)) {
        commands.entity(who).try_remove::<Rides>();
    }
}

/// Who is thrown flies as core lets people fly, and a car that met a horse feels it.
fn falls(mut thrown: MessageReader<Thrown>, mut jolts: MessageReader<Jolt>, mut shove: MessageWriter<Shove>) {
    shove.write_batch(thrown.read().map(|t| Shove { who: t.who, change: t.change, spin: t.spin }));
    shove.write_batch(jolts.read().map(|j| Shove { who: j.car, change: j.change, spin: 0.0 }));
}

/// Core's walker waits where the horse has its rider.
fn settle(mut people: Query<(&Body, &mut Walker, &mut Knocked), (With<Person>, With<Rider>)>) {
    for (body, mut walker, mut knocked) in &mut people {
        *walker = Walker::new(body.at, body.yaw);
        (knocked.limp, knocked.down) = (false, 0.0);
    }
}

/// The horse the player rides, for the camera. The water has written what it knows before.
fn ride(mut game: ResMut<Game>, player: Query<&Seated, With<Player>>, horses: Query<(&Mount, &Body)>) {
    let Some((mount, body)) = player.single().ok().and_then(|s| horses.get(s.car).ok()) else { return };
    let kind = mount.horse.kind();
    game.ride = Some(Ride { at: body.at, yaw: body.yaw, velocity: body.velocity, up: kind.back + 0.75, back: kind.half[2] + 3.6 });
}

fn bars(gauge: Res<Gauge>, mut bars: ResMut<Bars>) {
    const KEY: &str = "horses";
    if !gauge.is_changed() {
        return;
    }
    match &gauge.0 {
        Some((text, fill, good)) => _ = bars.0.insert(KEY, Bar { text: text.clone(), fill: *fill, good: *good }),
        None if bars.0.contains_key(KEY) => _ = bars.0.remove(KEY),
        None => {}
    }
}

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<HorseMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::World;
    use oc_horses::breed::RESIDENTS;

    #[test]
    fn the_names_of_the_horses_fit_the_others() {
        for r in &RESIDENTS {
            let model = r.build.kind().model;
            assert_eq!(oc_sound::drive::Make::of(model), oc_sound::drive::Make::Horse, "{model}");
        }
        for name in ["hoof_soft", "hoof_hard", "neigh", "snort", "rail", "whistle", "chime"] {
            assert!(oc_sound::table::sound(name).is_some_and(|s| !s.looped), "{name}");
        }
    }

    #[test]
    fn one_walks_into_the_barn_and_not_through_its_walls() {
        let mut world = World::default();
        world.add(places::solids());
        let walk = |from: Vec3, way: Vec2, seconds: f32| {
            let mut me = Walker::new(from, 0.0);
            for _ in 0..(seconds * 60.0) as usize {
                me.go(way, None, false, water::Land::from(&world), 1.0 / 60.0);
            }
            me.position
        };
        // From the yard through the door into the aisle, and against the wall beside it.
        let inside = walk(Vec3::new(-758.0, 0.0, 700.0), Vec2::new(-2.0, 0.0), 6.0);
        assert!(inside.x < places::BARN.1.x - 3.0, "{inside}");
        let outside = walk(Vec3::new(-758.0, 0.0, 696.0), Vec2::new(-2.0, 0.0), 6.0);
        assert!(outside.x > places::BARN.1.x, "{outside}");
    }
}
