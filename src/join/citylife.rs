//! Joins the places that live by the hour: what is built there stands in the way and is drawn, their lamps burn, their stalls sell,
//! their music plays, and their people hold themselves as they should.

use super::{
    scenes::Moves,
    shapes::dress,
    solids::{edit, key},
    water,
};
use crate::{
    collide::{Kind, Obb},
    core::{self, Between},
    game::{Game, Ride},
    look::*,
    stage::{Drawn, Patch, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_citylife::{
    plugin::Shown,
    shapes::{Form, Glow, Part, Set, gear},
    wants::*,
};
use oc_contract::{Phase, Town};
use oc_figures::wants as figures;
use oc_hideouts::wants as hideouts;
use oc_leisure::wants as fun;
use oc_sound::wants::{Hum, RadioNews};
use std::collections::HashMap;

pub struct CitylifeJoin;
impl Plugin for CitylifeJoin {
    fn build(&self, app: &mut App) {
        let answer = (solids, lamps, stalls, music, clothes, bathers, loads, tell, courts);
        app.add_systems(Update, answer.in_set(Between::Answer).run_if(resource_exists::<Town>));
        app.add_systems(Update, ride.after(water::ride).before(core::follow_player).in_set(Between::Drive));
        app.add_systems(Update, (postures, shells, wheel).after(Shown).in_set(Phase::Show));
        app.add_systems(Update, (places, things).after(Shown).in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

// ---- what is built ------------------------------------------------------------------------------------------------------

fn boxes(set: &Set) -> impl Iterator<Item = Obb> {
    set.parts.iter().filter(|p| p.solid).map(|p| Obb::new(p.at, p.size, p.yaw, p.pitch, Kind::Solid))
}

/// What always stands there joins the city once; what is set up for an event comes and goes.
fn solids(town: ResMut<Town>, game: Option<ResMut<Game>>, built: Res<Built>, mut standing: Local<Option<Vec<bool>>>) {
    let new = town.is_changed() || standing.is_none();
    if !(new || built.is_changed()) || built.sets.is_empty() {
        return;
    }
    let (mut town, Some(mut game)) = (town, game) else { return };
    let old = standing.replace(built.up.clone()).filter(|_| !new);
    if old.as_ref() == Some(&built.up) {
        return;
    }
    edit(&mut town, &mut game, |world| {
        if new {
            world.add(built.sets.iter().filter(|s| s.always).flat_map(boxes));
        }
        for (i, set) in built.sets.iter().enumerate().filter(|(_, s)| !s.always) {
            let (was, is) = (old.as_ref().is_some_and(|o| o[i]), built.up[i]);
            if was == is {
                continue;
            }
            let name = format!("citylife/{}", set.key);
            for (k, solid) in boxes(set).enumerate() {
                if is {
                    world.put(key(&name, k), solid);
                } else {
                    world.remove(key(&name, k));
                }
            }
        }
    });
}

pub(super) fn mesh(parts: &[Part]) -> (Mesh, Aabb) {
    let mut out = Builder::default();
    for p in parts {
        let paint = Paint::new(p.colour, Layer::Plain);
        let paint = match p.glow {
            Glow::No => paint,
            Glow::Lamp => paint.code(LAMP),
            Glow::Cloth => paint.code(CLOTH),
            // The lamps of the crossings, each at another time and in another colour.
            Glow::Party(n) => paint.code(SIGNAL + (n % 8) * 6 + (n & 1) * 3 + (n & 2)),
        };
        match p.form {
            Form::Box => out.cuboid(p.at, p.size / 2.0, Mat3::from_quat(p.turn()), 0x3f, paint, paint),
            Form::Round => out.cone(p.at - Vec3::Y * (p.size.y / 2.0), p.size.x / 2.0, p.size.z / 2.0, p.size.y, 8, p.yaw, paint, true),
        }
    }
    out.finish()
}

/// One piece for each set, hidden while it is not up.
fn places(
    mut commands: Commands,
    stage: Res<Stage>,
    built: Res<Built>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Vec<Entity>>,
    mut patches: Query<&mut Patch>,
    mut known: Local<Vec<Set>>,
) {
    if !built.is_changed() {
        return;
    }
    if *known == built.sets {
        for (e, up) in drawn.iter().zip(&built.up) {
            if let Ok(mut patch) = patches.get_mut(*e)
                && patch.gone == *up
            {
                patch.gone = !up;
            }
        }
        return;
    }
    known.clone_from(&built.sets);
    drawn.drain(..).for_each(|e| commands.entity(e).try_despawn());
    for (set, up) in built.sets.iter().zip(&built.up) {
        let (mesh, bounds) = mesh(&set.parts);
        let patch = Patch { centre: Vec2::new(bounds.center.x, bounds.center.z), detail: false, gone: !up };
        let parts = (dress(&stage, &mut meshes, (mesh, bounds)), MeshTag::new(0), patch, Transform::IDENTITY, Visibility::Hidden);
        drawn.push(commands.spawn(parts).id());
    }
}

/// Brooms, balls and the wheel.
fn things(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    new: Query<(Entity, &Thing), Added<Thing>>,
    mut known: Local<HashMap<Gear, Drawn>>,
) {
    for (e, thing) in &new {
        let drawn = known.entry(thing.0).or_insert_with(|| dress(&stage, &mut meshes, mesh(&gear(thing.0))));
        commands.entity(e).try_insert((drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), Visibility::Visible));
        // The wheel belongs to the city also while it stands.
        if !matches!(thing.0, Gear::Rim | Gear::Cabin) {
            commands.entity(e).try_insert(Moves);
        }
    }
}

// ---- what is copied -----------------------------------------------------------------------------------------------------

/// Whoever plays tennis there may be asked for a game, and the games for fun know how that goes.
fn courts(courts: Res<Courts>, turn: Res<fun::Match>, mut open: ResMut<fun::Courts>, mut joined: ResMut<Joined>) {
    if courts.is_changed() {
        let one = |c: &Open| fun::Court { id: c.id, at: c.at, yaw: c.yaw, players: c.players };
        open.set_if_neq(fun::Courts(courts.0.iter().map(one).collect()));
    }
    let with = |t: fun::Turn| Match { id: t.id, side: t.side, both: t.guest, goal: t.goal, pace: t.pace, arm: t.arm };
    joined.set_if_neq(Joined(turn.0.map(with)));
}

/// Our lamps stand at the end of the list; the hideouts write theirs anew now and then, and then ours are put back.
fn lamps(ours: Res<Lamps>, mut all: ResMut<hideouts::Lamps>, mut put: Local<Vec<hideouts::Lamp>>) {
    let there = !put.is_empty() && all.0.ends_with(&put);
    if !ours.is_changed() && (there || put.is_empty()) {
        return;
    }
    if there {
        let left = all.0.len() - put.len();
        all.0.truncate(left);
    }
    *put = ours.0.iter().map(|l| hideouts::Lamp { at: l.at, reach: l.reach, colour: l.colour }).collect();
    if !put.is_empty() {
        all.0.extend(put.iter().copied());
    }
}

fn stalls(ours: Res<Stalls>, mut open: ResMut<oc_economy::wants::Stalls>) {
    if ours.is_changed() {
        open.0.clone_from(&ours.0);
    }
}

fn music(mut commands: Commands, new: Query<(Entity, &Music), Added<Music>>) {
    for (e, m) in &new {
        commands.entity(e).try_insert(Hum { sound: m.sound, volume: m.volume, pitch: 1.0 });
    }
}

/// The big wheel is heard while it turns.
fn wheel(mut commands: Commands, things: Query<(Entity, &Thing, Ref<Transform>, Has<Hum>)>) {
    for (e, _, at, hums) in things.iter().filter(|t| t.1.0 == Gear::Rim) {
        let turns = at.is_changed() && !at.is_added();
        if turns && !hums {
            commands.entity(e).try_insert(Hum { sound: "big_wheel", volume: 1.0, pitch: 1.0 });
        } else if hums && !turns {
            commands.entity(e).try_remove::<Hum>();
        }
    }
}

fn clothes(mut commands: Commands, new: Query<(Entity, &Outfit), Added<Outfit>>) {
    for (e, &Outfit(top, legs, cap)) in &new {
        commands.entity(e).try_insert(figures::Colours { top, legs, hat: Some(cap) });
    }
}

fn bathers(mut commands: Commands, new: Query<Entity, Added<Bathes>>) {
    for e in &new {
        commands.entity(e).try_insert(oc_water::wants::Bather);
    }
}

fn loads(mut commands: Commands, new: Query<(Entity, &Load), Added<Load>>, mut put_down: RemovedComponents<Load>) {
    for e in put_down.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<figures::Carries>();
        }
    }
    for (e, load) in &new {
        commands.entity(e).try_insert(figures::Carries { size: load.size, colour: load.colour });
    }
}

/// The radio, the crowd they give people back to, and the police.
fn tell(
    mut news: MessageReader<News>,
    mut radio: MessageWriter<RadioNews>,
    mut back: MessageReader<Return>,
    mut stroll: MessageWriter<oc_people::wants::StrollOn>,
    mut saw: MessageReader<Witnessed>,
    mut reports: MessageWriter<oc_police::wants::Report>,
    mut stopped: MessageReader<CallStopped>,
    mut silent: MessageWriter<oc_police::wants::ReportStopped>,
) {
    radio.write_batch(news.read().map(|n| RadioNews { station: n.station.into(), text: n.text.into() }));
    stroll.write_batch(back.read().map(|b| oc_people::wants::StrollOn { who: b.who }));
    let report = |w: &Witnessed| oc_police::wants::Report { who: w.who, crime: w.crime, calls_in_seconds: w.calls_in_seconds };
    reports.write_batch(saw.read().map(report));
    silent.write_batch(stopped.read().map(|s| oc_police::wants::ReportStopped { who: s.who }));
}

/// The wheel is looked at from outside, like a boat.
fn ride(rider: Option<Res<Rider>>, game: Option<ResMut<Game>>) {
    if let (Some(Rider(Some(seat))), Some(mut game)) = (rider.as_deref(), game) {
        game.ride = Some(Ride { at: seat.at, yaw: seat.yaw, velocity: seat.velocity, up: 1.9, back: 4.5 });
    }
}

fn postures(
    mut commands: Commands,
    mut people: Query<(Entity, &Posture, Option<&mut figures::Posed>), Changed<Posture>>,
    mut done: RemovedComponents<Posture>,
) {
    for e in done.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<figures::Posed>();
        }
    }
    for (e, p, posed) in &mut people {
        let perch = if p.stands { figures::Perch::Stand } else { figures::Perch::Sit };
        let new = figures::Posed { perch, hips: p.hips, turn: p.turn, hands: p.hands, feet: p.feet, lean: p.lean };
        match posed {
            Some(mut posed) => *posed = new,
            None => _ = commands.entity(e).try_insert(new),
        }
    }
}

fn shells(mut shells: MessageReader<Shell>, mut sky: MessageWriter<oc_sky::wants::Firework>) {
    sky.write_batch(shells.read().map(|s| oc_sky::wants::Firework { at: s.at, colour: s.colour, size: s.size }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::World;

    /// Everything that can be drawn has a form with some extent, and the solids of the club hold somebody up on its floor.
    #[test]
    fn what_stands_there_is_drawn_and_solid() {
        let sets = oc_citylife::shapes::sets(&|_| 0.0);
        for set in &sets {
            let (_, bounds) = mesh(&set.parts);
            assert!(bounds.half_extents.min_element() > 0.1 && bounds.half_extents.is_finite(), "{}", set.key);
        }
        use Gear::*;
        for thing in [Broom, Hoe, Hammer, Mike, Brush, Guitar, Board, Ball, Racket, TennisBall, Football, Basketball] {
            let (_, bounds) = mesh(&gear(thing));
            assert!(bounds.half_extents.max_element() < 1.0, "{thing:?}");
        }
        let club = sets.iter().find(|s| s.key == "club").unwrap();
        let world = World::from_boxes(boxes(club).collect());
        let floor = world.ground(Vec2::new(560.0, -30.0), 1.0, 0.0);
        assert!((floor - oc_citylife::places::CLUB_UP).abs() < 0.01, "{floor}");
    }

    #[test]
    fn lamps_of_two_systems_share_the_list() {
        let theirs = hideouts::Lamp { at: Vec3::X, reach: 5.0, colour: 0xffffff };
        let lamp = |x: f32| Lamp { at: Vec3::splat(x), reach: 9.0, colour: 0xffffff };
        let mut app = App::new();
        app.insert_resource(hideouts::Lamps(vec![theirs])).insert_resource(Lamps(vec![lamp(1.0), lamp(2.0)]));
        app.add_systems(Update, lamps);
        let count = |app: &App| app.world().resource::<hideouts::Lamps>().0.len();
        app.update();
        app.update();
        assert_eq!(count(&app), 3);
        // The hideouts write their list anew.
        app.insert_resource(hideouts::Lamps(vec![theirs, theirs]));
        app.update();
        assert_eq!(count(&app), 4);
        app.insert_resource(Lamps(Vec::new()));
        app.update();
        app.update();
        assert_eq!(app.world().resource::<hideouts::Lamps>().0, vec![theirs, theirs]);
    }

    #[test]
    fn torches_at_night_do_not_make_the_lamps_more_and_more() {
        let lamp = Lamp { at: Vec3::ONE, reach: 9.0, colour: 0xffffff };
        let mut app = App::new();
        app.init_resource::<hideouts::Lamps>().insert_resource(Lamps(vec![lamp]));
        let torches = |mut all: ResMut<hideouts::Lamps>| super::super::tactics::shine(&mut all.0, [Vec3::X, Vec3::Z].into_iter());
        app.add_systems(Update, (lamps, torches).chain());
        (0..9).for_each(|_| app.update());
        let all = &app.world().resource::<hideouts::Lamps>().0;
        assert_eq!(all.iter().map(|l| l.at).collect::<Vec<_>>(), [Vec3::X, Vec3::Z, Vec3::ONE]);
    }
}
