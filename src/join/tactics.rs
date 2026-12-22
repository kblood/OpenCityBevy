//! What the police need for their tactics and what shows of them: clothes of the special crews, the dog, torches at night, and
//! what the police may know of hiding places and of the player's clothes.

use super::{scenes::Moves, shapes::dress};
use crate::{
    core::Between,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_contract::{Body, Clock, Person, Phase, Town, View};
use {oc_combat::wants as combat, oc_figures::wants as figures, oc_hideouts::wants as hideouts, oc_police::wants as police};

pub struct TacticsJoin;
impl Plugin for TacticsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (team, plain, kneels, rooms, lenient, air, reach, smoke).in_set(Between::Begin))
            .add_systems(Update, (dog, torches).in_set(Phase::Show).run_if(resource_exists::<Stage>.and_then(resource_exists::<Town>)));
    }
}

/// Dark blue-grey, without any sign on it.
const TEAM: figures::FieldDress = figures::FieldDress {
    helmet: 0x262b33,
    helmet_band: 0x15181d,
    vest: 0x1e2229,
    shirt: 0x39414d,
    trousers: 0x2f3640,
    trim: 0x4b5461,
    boots: 0x17181b,
    soles: 0x0f1012,
    pack: None,
    goggles: Some(0x5b6570),
};
/// Tops and trousers of officers in plain clothes.
const PLAIN: [(u32, u32); 4] = [(0x6b5a48, 0x35383f), (0x4f5b52, 0x2f3340), (0x5a6270, 0x4a4038), (0x7a7468, 0x2c2f36)];

type Undressed = (With<Person>, With<police::Tactical>, Without<figures::FieldDress>);
fn team(mut commands: Commands, new: Query<Entity, Undressed>) {
    for e in &new {
        commands.entity(e).try_insert(TEAM);
    }
}

type Uniformed = (With<police::PlainClothes>, Without<figures::Colours>);
fn plain(mut commands: Commands, new: Query<(Entity, &Person), Uniformed>) {
    for (e, person) in &new {
        let (top, legs) = PLAIN[person.seed as usize % PLAIN.len()];
        commands.entity(e).try_insert(figures::Colours { top, legs, hat: None });
    }
}

fn kneels(mut commands: Commands, new: Query<Entity, Added<police::Kneels>>, mut up: RemovedComponents<police::Kneels>) {
    for e in up.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<figures::Stance>();
        }
    }
    for e in &new {
        commands.entity(e).try_insert(figures::Stance { crouch: true, lean: 0.0 });
    }
}

/// Hideouts are where somebody hides. They never move, so once is enough.
fn rooms(places: Res<hideouts::Hideouts>, mut rooms: ResMut<police::Rooms>) {
    if rooms.0.len() == places.0.len() {
        return;
    }
    let room = |h: &hideouts::Hideout| {
        // Nobody searches from the roof or out of the water.
        let doors = h.ways_in.iter().filter(|w| w.0 != "roof" && w.0 != "water").map(|w| w.1).collect();
        police::Room { at: h.at, radius: h.radius, doors }
    };
    rooms.0 = places.0.iter().map(room).collect();
}

fn lenient(from: Res<police::Lenient>, mut to: ResMut<combat::Lenient>) {
    to.set_if_neq(combat::Lenient(from.0));
}

/// Never the team's smoke and stinging gas at once.
fn air(
    smoke: Res<police::SmokeOut>,
    gas: Res<combat::GasOut>,
    mut no_gas: ResMut<combat::TeamSmoke>,
    mut no_smoke: ResMut<police::GasOut>,
) {
    no_gas.set_if_neq(combat::TeamSmoke(smoke.0));
    no_smoke.set_if_neq(police::GasOut(gas.0));
}

fn reach(from: Res<police::OutOfReach>, mut to: ResMut<combat::OutOfReach>) {
    to.set_if_neq(combat::OutOfReach(from.0));
}

/// Nobody in a hideout sees through the team's smoke either.
fn smoke(all: Res<police::Smokes>, team: Res<police::TeamSmoke>, mut gangs: ResMut<hideouts::Smokes>) {
    if !gangs.0.iter().eq(all.0.iter().chain(&team.0)) {
        gangs.0 = [&all.0[..], &team.0].concat();
    }
}

// ---- the dog ------------------------------------------------------------------------------------------------------------

/// How far its legs are in their swing.
#[derive(Component, Default)]
struct Gait(f32);
/// A leg: where it hangs, and its share of the swing.
#[derive(Component, Clone, Copy)]
struct Leg {
    hip: Vec3,
    share: f32,
}
const LEGS: [Leg; 4] = [
    Leg { hip: Vec3::new(0.085, 0.44, 0.24), share: 0.0 },
    Leg { hip: Vec3::new(-0.085, 0.44, 0.24), share: std::f32::consts::PI },
    Leg { hip: Vec3::new(0.085, 0.44, -0.24), share: std::f32::consts::PI },
    Leg { hip: Vec3::new(-0.085, 0.44, -0.24), share: 0.0 },
];

/// A brown and black shepherd in a plain harness.
fn trunk() -> Builder {
    let [coat, back, harness] = [0x9a6b3c, 0x2b2420, 0x33404d].map(|c| Paint::new(c, Layer::Plain));
    let mut b = Builder::default();
    b.block(Vec3::new(0.0, 0.5, -0.02), Vec3::new(0.21, 0.2, 0.62), coat);
    b.block(Vec3::new(0.0, 0.61, -0.06), Vec3::new(0.19, 0.05, 0.56), back);
    b.block(Vec3::new(0.0, 0.52, 0.2), Vec3::new(0.25, 0.27, 0.2), harness);
    b.block(Vec3::new(0.0, 0.68, 0.34), Vec3::new(0.14, 0.22, 0.16), coat);
    b.block(Vec3::new(0.0, 0.82, 0.44), Vec3::new(0.17, 0.16, 0.2), coat);
    b.block(Vec3::new(0.0, 0.78, 0.6), Vec3::new(0.09, 0.09, 0.15), back);
    for side in [-0.06, 0.06] {
        b.block(Vec3::new(side, 0.94, 0.39), Vec3::new(0.05, 0.11, 0.04), back);
    }
    b.block(Vec3::new(0.0, 0.5, -0.45), Vec3::new(0.06, 0.06, 0.28), back);
    b
}

fn dog(
    mut commands: Commands,
    clock: Res<Clock>,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Option<(Drawn, Drawn)>>,
    new: Query<Entity, (With<police::Dog>, Without<Gait>)>,
    mut dogs: Query<(&Body, &police::Dog, &Children, &mut Gait, &mut Transform)>,
    mut legs: Query<(&Leg, &mut Transform), Without<Gait>>,
) {
    let tag = MeshTag::new(TAG_TINT | 0xff_ffff);
    for e in &new {
        let (body, leg) = drawn.get_or_insert_with(|| {
            let mut leg = Builder::default();
            leg.block(Vec3::new(0.0, -0.21, 0.0), Vec3::new(0.07, 0.42, 0.08), Paint::new(0x86592f, Layer::Plain));
            (dress(&stage, &mut meshes, trunk().finish()), dress(&stage, &mut meshes, leg.finish()))
        });
        commands.entity(e).try_insert((Gait::default(), Transform::IDENTITY, Visibility::Visible)).with_children(|c| {
            c.spawn((body.clone(), tag.clone(), Transform::IDENTITY, Visibility::Inherited));
            for part in LEGS {
                c.spawn((leg.clone(), tag.clone(), Transform::from_translation(part.hip), Visibility::Inherited, part));
            }
        });
    }
    for (body, dog, children, mut gait, mut at) in &mut dogs {
        // Holding on, it leans back and pulls.
        let pitch = if dog.holds { 0.12 + 0.05 * (clock.seconds as f32 * 17.0).sin() } else { 0.0 };
        let turn = Quat::from_rotation_y(body.yaw) * Quat::from_rotation_x(-pitch);
        at.set_if_neq(Transform::from_translation(body.at).with_rotation(turn));
        gait.0 = (gait.0 + dog.speed * clock.dt * 5.5) % std::f32::consts::TAU;
        let wide = (dog.speed * 0.2).min(0.75);
        for child in children.iter() {
            let Ok((leg, mut own)) = legs.get_mut(child) else { continue };
            let swing = Quat::from_rotation_x((gait.0 + leg.share).sin() * wide);
            own.set_if_neq(Transform::from_translation(leg.hip).with_rotation(swing));
        }
    }
}

// ---- torches ------------------------------------------------------------------------------------------------------------

/// Only the nearest shine: the shader has room for eight lamps in all, and those of the hideouts need some.
const TORCHES: usize = 4;
/// Their colour, which also tells them from the lamps of the hideouts.
const BEAM: u32 = 0xfff2d8;
const SEEN: f32 = 90.0;

/// This frame's torches in place of the last one's. At the front of the list: the end belongs to the lamps of [`super::citylife`].
pub(super) fn shine(lamps: &mut Vec<hideouts::Lamp>, at: impl Iterator<Item = Vec3>) {
    lamps.retain(|l| l.colour != BEAM);
    lamps.splice(..0, at.map(|at| hideouts::Lamp { at, reach: 5.0, colour: BEAM }));
}

/// A torch lights the ground some steps ahead of whoever holds it.
fn torches(
    mut commands: Commands,
    view: Res<View>,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lamps: ResMut<hideouts::Lamps>,
    (mut pool, mut shone): (Local<Vec<Entity>>, Local<bool>),
    held: Query<&Body, With<police::Torch>>,
    mut shown: Query<(&mut Transform, &mut Visibility), Without<Body>>,
) {
    let mut near: Vec<(f32, &Body)> = held.iter().map(|b| (b.at.distance(view.eye), b)).filter(|b| b.0 < SEEN).collect();
    // The hideouts may have made the list anew just now, so it alone does not tell whether torches still hang in the air.
    let before = std::mem::replace(&mut *shone, !near.is_empty());
    if near.is_empty() && !before && !lamps.0.iter().any(|l| l.colour == BEAM) {
        return;
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(TORCHES);
    let way = |b: &Body| Vec3::new(b.yaw.sin(), 0.0, b.yaw.cos());
    shine(&mut lamps.0, near.iter().map(|(_, b)| b.at + way(b) * 4.5 + Vec3::Y * 1.6));
    if pool.is_empty() {
        let mut b = Builder::default();
        // Larger than a real one, or it is less than a point of the picture some steps away.
        b.block(Vec3::ZERO, Vec3::new(0.07, 0.07, 0.3), Paint::new(0x1b1d20, Layer::Plain));
        b.block(Vec3::new(0.0, 0.0, 0.18), Vec3::new(0.14, 0.14, 0.07), Paint::new(BEAM, Layer::Plain).code(GLOW));
        let torch = dress(&stage, &mut meshes, b.finish());
        for _ in 0..TORCHES {
            let parts = (torch.clone(), MeshTag::new(TAG_TINT | TAG_LAMPS | 0xff_ffff), Transform::IDENTITY, Visibility::Hidden, Moves);
            pool.push(commands.spawn(parts).id());
        }
        return;
    }
    for (i, e) in pool.iter().enumerate() {
        let Ok((mut at, mut visible)) = shown.get_mut(*e) else { continue };
        let Some((_, b)) = near.get(i) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        // In the left hand; the right one is for the weapon.
        let ahead = way(b);
        let left = Vec3::new(ahead.z, 0.0, -ahead.x);
        let place = b.at + ahead * 0.46 + left * 0.3 + Vec3::Y * 1.2;
        at.set_if_neq(Transform::from_translation(place).with_rotation(Quat::from_rotation_y(b.yaw)));
        visible.set_if_neq(Visibility::Visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use oc_city::collide::World as Solids;
    use oc_police::{force, nav};
    use std::io::Write;

    /// How many torches hang in the air, and how many of the lamps are theirs.
    fn seen(app: &mut App) -> (usize, usize) {
        app.update();
        let hang = app.world_mut().query::<(&MeshTag, &Visibility)>().iter(app.world()).filter(|(_, v)| **v == Visibility::Visible).count();
        (hang, app.world().resource::<hideouts::Lamps>().0.iter().filter(|l| l.colour == BEAM).count())
    }

    #[test]
    fn torches_shine_with_their_officers_and_go_out_with_them() {
        let mut app = App::new();
        app.init_resource::<View>().init_resource::<Stage>().init_resource::<Assets<Mesh>>().init_resource::<hideouts::Lamps>();
        app.add_systems(Update, torches);
        assert_eq!(seen(&mut app), (0, 0));
        let officers: Vec<Entity> =
            (0..6).map(|i| app.world_mut().spawn((Body { at: Vec3::X * 10.0 * i as f32, ..default() }, police::Torch)).id()).collect();
        seen(&mut app);
        assert_eq!(seen(&mut app), (TORCHES, TORCHES), "the lamps of the hideouts keep the other half of the shader's eight");
        // They leave in the same frame in which a hideout makes its lamps anew.
        let bulb = hideouts::Lamp { at: Vec3::ZERO, reach: 6.0, colour: 0xffe2a8 };
        for e in officers {
            app.world_mut().despawn(e);
        }
        app.world_mut().resource_mut::<hideouts::Lamps>().0 = vec![bulb];
        assert_eq!(seen(&mut app), (0, 0));
        assert_eq!(app.world().resource::<hideouts::Lamps>().0, [bulb]);
    }

    #[test]
    fn a_hideout_hears_of_the_teams_smoke_and_of_its_end() {
        let mut world = World::new();
        let (grenade, thrown) = ((Vec3::X, 3.0), (Vec3::Z, 4.2));
        world.insert_resource(police::Smokes(vec![grenade]));
        world.insert_resource(police::TeamSmoke(vec![thrown]));
        world.init_resource::<hideouts::Smokes>();
        world.run_system_once(smoke).unwrap();
        assert_eq!(world.resource::<hideouts::Smokes>().0, [grenade, thrown]);
        world.resource_mut::<police::TeamSmoke>().0.clear();
        world.run_system_once(smoke).unwrap();
        assert_eq!(world.resource::<hideouts::Smokes>().0, [grenade]);
    }

    /// How an officer on foot leaves the army's fight round `middle` with the suspect at `spot`: seconds until out, if ever, and
    /// how much nearer to the middle the way led. `looks` at the ways first, or goes to any place where one can stand.
    fn leaves(solids: &Solids, middle: Vec2, spot: Vec2, mut at: Vec2, looks: bool) -> (Option<f32>, f32) {
        const DT: f32 = 1.0 / 15.0;
        let (start, mut deeper, mut walker) = (at.distance(middle), 0.0_f32, nav::Walker::default());
        for i in 0..225 {
            let (feet, time) = (Vec3::new(at.x, 0.0, at.y), i as f32 * DT);
            let good = |q: Vec2| nav::stands(solids, 0.0, q, &[]);
            let to = force::make_way(&[(middle, 26.0)], at, spot, good, |q| looks && nav::clear(solids, feet, q, &[]));
            let Some(to) = to.filter(|to| *to != at) else { return (Some(time), deeper) };
            let way = walker.way(solids, &[], feet, solids.ashore(to), 10.0 + f64::from(time), DT, &mut 1);
            let next = at + way * oc_police::officer::RUN * DT;
            at = if good(next) { next } else { at };
            deeper = deeper.max(start - at.distance(middle));
        }
        (None, deeper)
    }

    #[test]
    fn officers_on_foot_do_not_leave_a_fight_through_its_middle() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let solids = Solids::from_city(&oc_city::export::City::read(&folder).unwrap());
        let mut cases = vec![];
        // As it was in the joined test once: the suspect at the edge of the fight and an officer beside them.
        for at in [Vec2::new(247.0, 251.0), Vec2::new(252.0, 252.0), Vec2::new(252.0, 264.0)] {
            cases.push((Vec2::new(270.0, 254.0), Vec2::new(250.0, 254.6), at));
        }
        for n in 0..49 {
            let spot = Vec2::new(139.0 + 37.0 * (n % 7) as f32, 143.0 + 37.0 * (n / 7) as f32);
            let middle = spot + Vec2::from_angle(n as f32 * 2.4) * 20.0;
            let round = (0..10).map(|k| (middle, spot, middle + Vec2::from_angle(k as f32 * 2.4) * (5.0 + 2.0 * k as f32)));
            cases.extend(round.filter(|c| [c.1, c.2].iter().all(|q| nav::stands(&solids, 0.0, *q, &[]))));
        }
        let [any, looks] = [false, true].map(|looks| {
            let ways: Vec<_> = cases.iter().map(|(middle, spot, at)| leaves(&solids, *middle, *spot, *at, looks)).collect();
            let (never, deep) = (ways.iter().filter(|w| w.0.is_none()).count(), ways.iter().filter(|w| w.1 > 5.0).count());
            let mean = ways.iter().filter_map(|w| w.0).sum::<f32>() / (ways.len() - never).max(1) as f32;
            // Past the test's own capture: the numbers belong into every log.
            let _ = writeln!(
                std::io::stderr(),
                "officers leave a fight, look first {looks}: {} of them, {deep} over 5 m deeper in, {never} not out after 15 s, mean \
                 {mean:.1} s; the first three {:.1?}",
                ways.len(),
                &ways[..3]
            );
            (deep, never)
        });
        assert!(cases.len() > 100, "{} cases", cases.len());
        assert!(looks.0 < any.0 && looks.1 <= any.1, "{looks:?} instead of {any:?}");
    }
}
