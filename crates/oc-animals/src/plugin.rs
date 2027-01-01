//! Joins the rules to the game: tells the animals who is near and what is loud, passes on what they do, and draws them.

use crate::{
    batch::{Batch, Eye, Shapes},
    creature::{ahead, flat, lift},
    fauna::{Fauna, spare},
    kennel,
    places::{POND, Places, SEA, ring},
    signs,
    walks::Led,
    wants::{AnimalMesh, Bulk, Din, Hero, InWater, Lanes, Mover, News, Senses, Swell, Told},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use oc_city::collide::{Obb, QUAY};
use oc_contract::*;
use oc_platform::task;

/// The owner of the people who walk dogs.
const US: &str = "animals";
/// Whom we release to it walks on in the crowd.
const CROWD: &str = "people";
const SEED: u64 = 0x0A17_1A15;
/// People and vehicles farther from the camera than this mean nothing to any animal.
const PEOPLE_NEAR: f32 = 75.0;
const CARS_NEAR: f32 = 120.0;
/// Noises and shots farther away are not passed on.
const HEARD: f32 = 320.0;
/// Shots and blasts so near keep the people with the dogs at home, for so many seconds; and so long after a hunt.
const SHOOTING: f32 = 130.0;
const AFRAID: f32 = 30.0;
const HUNTED: f32 = 10.0;
/// Horns and sirens go on and on; animals start at the first one only.
const AGAIN: f64 = 1.5;
/// Prompts: less than whatever else the key does here, or an animal beside the door would hide the shop, the hideout or the way
/// past a scene; a board less than an animal.
const RANK: u8 = 2;
const BOARD_RANK: u8 = 0;
/// How far a fist or a bat reaches, and how wide it hits.
const ARM: f32 = 0.9;
const BLOW: f32 = 0.95;

// The vertex format of core's material, by the same ids.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
/// Takes the baked shadow of the ground.
const TAG: u32 = 0x1000_0000 | 0xffffff;

pub struct AnimalsPlugin;
impl Plugin for AnimalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lanes>().init_resource::<Swell>().init_resource::<InWater>().init_resource::<Bulk>().init_resource::<Zoo>();
        app.add_systems(Startup, make_mesh).add_message::<Quarry>().add_message::<Whistled>();
        let there = resource_exists::<Town>;
        // The title and the pause stop `Think`, and the places are looked for meanwhile.
        app.add_systems(Update, (look_up.run_if(there), missions).before(Phase::Think));
        app.add_systems(Update, (settle, think).chain().in_set(Phase::Think).run_if(there));
        app.add_systems(Update, stroke.in_set(Phase::React).run_if(there));
        app.add_systems(Update, show.in_set(Phase::Show).run_if(there));
        kennel::build(app);
    }
}

/// The walker of a dog, by the number of the walk.
#[derive(Clone, Copy)]
struct Walker {
    id: u32,
    entity: Entity,
    freed: bool,
}

#[derive(Resource, Default)]
pub struct Zoo {
    /// `None` until the first step in a city.
    pub fauna: Option<Fauna>,
    /// Is being made, away from the game's own thread.
    coming: Option<task::Task<Fauna>>,
    walkers: Vec<Walker>,
    /// Who and what is near the camera, and the player: as of this frame.
    pub(crate) movers: Vec<Mover>,
    pub(crate) hero: Option<Hero>,
    told: Told,
    /// What the prompt offers now, and to whom.
    offered: Option<(&'static str, Hero)>,
    /// When a horn or a siren was last heard.
    honked: f64,
    swings: bool,
    /// The player is on a mission.
    mission: bool,
}

/// Finds the places once for each city, beside the game.
fn look_up(town: Res<Town>, mut zoo: ResMut<Zoo>) {
    if !town.is_changed() {
        return;
    }
    let (city, solids) = (town.city.clone(), town.solids.clone());
    let work = async move { Fauna::new(SEED, Places::find(&city, &solids), Vec::new(), signs::plan(&solids)) };
    // Whoever walks here goes on with the crowd's rules: the next plan lets them go.
    let walkers = std::mem::take(&mut zoo.walkers);
    *zoo = Zoo { coming: Some(task::begin(work)), walkers, mission: zoo.mission, ..default() };
}

/// Also while the game stands still: a mission may end in the menu, when another game is loaded.
fn missions(mut started: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>, mut zoo: ResMut<Zoo>) {
    let (over, new) = (ended.read().count() > 0, started.read().count() > 0);
    if over || new {
        zoo.mission = new;
    }
}

/// The animals are there from the first step on: how fast the computer finds the places must not decide who is seen where.
/// The pavements come a frame or more after the city; without them nobody walks a dog.
fn settle(lanes: Res<Lanes>, mut zoo: ResMut<Zoo>) {
    let new = zoo.coming.take().map(task::wait);
    let came = new.is_some();
    if came {
        zoo.fauna = new;
    }
    if (came || lanes.is_changed())
        && let Some(fauna) = &mut zoo.fauna
    {
        fauna.walks.legs.clone_from(&lanes.0);
    }
}

/// As near as this to another player, nobody is taken away for being far from this one.
const WATCHED: f32 = 105.0;

pub(crate) type PersonRow = (Entity, &'static Body, &'static Act, &'static Owner, Has<Player>, Has<Dead>, Has<Seated>);

#[derive(SystemParam)]
pub(crate) struct Around<'w, 's> {
    people: Query<'w, 's, PersonRow, With<Person>>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle)>,
    alarms: MessageReader<'w, 's, Alarm>,
    whistles: MessageReader<'w, 's, Whistled>,
    shots: MessageReader<'w, 's, Fired>,
    health: Query<'w, 's, &'static Health>,
    walks: Query<'w, 's, &'static mut Walk>,
    led: Query<'w, 's, (Entity, &'static Body, &'static Owner, &'static OnLead, Has<Dead>, Has<Seated>), With<Person>>,
}

#[derive(SystemParam)]
pub(crate) struct Out<'w> {
    sounds: MessageWriter<'w, PlaySound>,
    effects: MessageWriter<'w, Effect>,
    notices: MessageWriter<'w, Notice>,
    says: MessageWriter<'w, Say>,
    hurts: MessageWriter<'w, Hurt>,
    make: MessageWriter<'w, MakePerson>,
    release: MessageWriter<'w, Release>,
    quarry: MessageWriter<'w, Quarry>,
}

fn din(kind: AlarmKind) -> Option<Din> {
    Some(match kind {
        AlarmKind::Gunshot => Din::Shot,
        AlarmKind::Blast => Din::Blast,
        AlarmKind::Crash => Din::Crash,
        AlarmKind::Horn | AlarmKind::Fight => Din::Horn,
        AlarmKind::Siren => Din::Siren,
        _ => return None,
    })
}

/// The owner of a puppet: somebody another player's machine keeps.
const NET: &str = "net";

/// Without the game's own water it is flat.
pub(crate) fn still(p: Vec2) -> f32 {
    if p.x > QUAY + 1.0 {
        SEA
    } else if ring(p) < 1.0 {
        POND
    } else {
        -100.0
    }
}

pub(crate) fn think(
    mut commands: Commands,
    (town, clock, view, pressed, turf): (Res<Town>, Res<Clock>, Res<View>, Res<Pressed>, Option<Res<Turf>>),
    (weather, swell, wet, wanted, plenty): (Option<Res<Weather>>, Res<Swell>, Res<InWater>, Option<Res<Wanted>>, Option<Res<Plenty>>),
    mut zoo: ResMut<Zoo>,
    mut prompt: ResMut<Prompt>,
    mut near: Around,
    mut out: Out,
) {
    let zoo = &mut *zoo;
    zoo.hero = None;
    let (Some(fauna), told) = (&mut zoo.fauna, &mut zoo.told) else {
        near.alarms.clear();
        near.whistles.clear();
        near.shots.clear();
        return;
    };

    // Who is near.
    let movers = &mut zoo.movers;
    movers.clear();
    let (mut hero, mut me) = (None, None);
    for (entity, body, act, _, player, dead, seated) in &near.people {
        if player && !dead {
            let low = pressed.is(Action::Crouch);
            let held = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::GetIn | Act::GetOut);
            let busy = held || zoo.mission || pressed.focus != Focus::Game;
            hero = Some(Hero { at: body.at, velocity: body.velocity, on_foot: !seated, swims: wet.0 && !seated, low, busy });
            me = Some(entity);
            // A blow counts once, when the arm goes out.
            let swings = matches!(act, Act::Punch(_) | Act::Swing(_)) && !seated;
            if swings && !zoo.swings {
                fauna.blow(body.at + lift(ahead(body.yaw) * ARM, 0.5), BLOW, told);
            }
            zoo.swings = swings;
        }
        if !dead && !seated && flat(body.at).distance_squared(flat(view.eye)) < PEOPLE_NEAR * PEOPLE_NEAR {
            let low = player && pressed.is(Action::Crouch);
            movers.push(Mover { at: body.at, velocity: body.velocity, yaw: body.yaw, half: Vec3::ZERO, player, low });
        }
    }
    for (body, car) in &near.cars {
        if flat(body.at).distance_squared(flat(view.eye)) < CARS_NEAR * CARS_NEAR {
            let player = me.is_some_and(|me| car.seats.contains(&Some(me)));
            movers.push(Mover { at: body.at, velocity: body.velocity, yaw: body.yaw, half: body.half, player, low: false });
        }
    }

    zoo.hero = hero;
    if wanted.is_some_and(|w| w.stars > 0) {
        fauna.walks.stay_in(HUNTED);
    }

    // What is loud.
    for a in near.alarms.read().filter(|a| a.at.distance(view.eye) < HEARD) {
        if matches!(a.kind, AlarmKind::Fight | AlarmKind::WeaponDrawn) {
            fauna.walks.threat(a.at, a.reach.min(20.0), told);
        }
        let Some(kind) = din(a.kind) else { continue };
        if matches!(kind, Din::Shot | Din::Blast) && a.at.distance(view.eye) < SHOOTING {
            fauna.walks.stay_in(AFRAID);
        }
        if matches!(kind, Din::Horn | Din::Siren) {
            if clock.seconds - zoo.honked < AGAIN && clock.seconds >= zoo.honked {
                continue;
            }
            zoo.honked = clock.seconds;
        }
        fauna.hear(a.at, kind, told);
    }
    for w in near.whistles.read().filter(|w| w.at.distance(view.eye) < HEARD) {
        fauna.whistled(w.at, told);
    }
    for f in near.shots.read().filter(|f| f.from.distance(view.eye) < HEARD) {
        fauna.shot(f.from, f.to, told);
        if fauna.tame && Some(f.by) == me {
            // Pets are nobody's game: whoever hunts loses the licence.
            out.quarry.write(Quarry { kind: "pet", id: 0, size: 0.5, at: f.to, by: me, state: Bag::Hit });
        }
    }

    // How those with the dogs are.
    for w in &zoo.walkers {
        match near.people.get(w.entity) {
            // Who drives off leaves the dog behind.
            Ok((.., seated)) if seated => fauna.walks.person(w.id, None),
            Ok((_, body, act, owner, _, dead, _)) => {
                let hurt = matches!(act, Act::Limp | Act::Flinch | Act::Cower | Act::HandsUp | Act::Cuffed);
                let up = !dead && !hurt && (w.freed || owner.0 == US);
                fauna.walks.person(w.id, Some((body.at, body.velocity, up)));
            }
            // Just asked for, or gone.
            Err(_) => fauna.walks.person(w.id, None),
        }
    }

    // The dogs of walkers another player's machine keeps, and whether another player sees ours.
    let led = near.led.iter().filter(|(_, _, owner, .., seated)| owner.0 == NET && !seated);
    let led: Vec<Led> = led
        .map(|(e, body, _, dog, dead, _)| Led {
            id: e.to_bits() as u32,
            at: body.at,
            yaw: body.yaw,
            velocity: body.velocity,
            up: !dead,
            coat: dog.coat,
            size: f32::from(dog.size) / 100.0,
        })
        .collect();
    fauna.walks.follow(&led);
    for w in &mut fauna.walks.list {
        w.held = Turf::friend_within(turf.as_deref(), flat(w.dog.at), WATCHED);
    }

    let water = |p: Vec2| swell.0.as_ref().map_or_else(|| still(p), |s| s(p));
    let senses = Senses {
        solids: &town.solids,
        movers,
        hero,
        eye: view.eye,
        forward: view.forward,
        hour: clock.hour,
        rain: weather.map_or(0.0, |w| w.rain),
        swell: &water,
    };
    fauna.birds.few = plenty.is_some_and(|p| p.0 == 0);
    fauna.advance(&senses, clock.dt, told);

    for news in told.0.drain(..) {
        match news {
            News::Sound { name, at, volume, pitch } => {
                out.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
            }
            News::Splash { at, size } => _ = out.effects.write(Effect { kind: Fx::Splash, at, way: Vec3::Y, size }),
            News::Dust { at, size } => _ = out.effects.write(Effect { kind: Fx::Dust, at, way: Vec3::Y, size }),
            News::Tell(text) => _ = out.notices.write(Notice { text: text.into(), big: false, answer: false }),
            News::Reply(text) => _ = out.notices.write(Notice { text: text.into(), big: false, answer: true }),
            News::Speak(text) => {
                out.says.write(Say { who: "Dog walker".into(), text: text.into(), seconds: 4.5, kind: Spoken::Street });
            }
            News::Bite { at, amount, push, .. } => {
                let Some(who) = me else { continue };
                let amount = near.health.get(who).map_or(0.0, |h| spare(h.now, amount));
                // In the water nobody is knocked over.
                let (how, push) = if wet.0 { (Harm::Fall, Vec3::ZERO) } else { (Harm::Blunt, push) };
                if amount > 0.0 {
                    out.hurts.write(Hurt { who, by: None, amount, how, at, push });
                }
            }
            News::MakeWalker { id, seed, at, yaw } => {
                // A friend who stands nearer brings that street its walkers, dog and all.
                if !Turf::fills(turf.as_deref(), at) {
                    fauna.walks.list.retain(|w| w.id != id);
                    continue;
                }
                let entity = commands.spawn_empty().id();
                out.make.write(MakePerson { entity, owner: US, role: Role::Civilian, seed, at, yaw });
                zoo.walkers.push(Walker { id, entity, freed: false });
            }
            News::FreeWalker(id) => {
                // The crowd takes nobody who is dead: they stay ours, and go when the walk does.
                if let Some(w) = zoo.walkers.iter_mut().find(|w| w.id == id)
                    && near.people.get(w.entity).is_ok_and(|p| !p.5)
                {
                    w.freed = true;
                    // Whom somebody else has taken stays with them.
                    if near.people.get(w.entity).is_ok_and(|p| p.3.0 == US) {
                        out.release.write(Release { entity: w.entity, to: CROWD });
                    }
                }
            }
            News::DropWalker(id) => {
                if let Some(w) = zoo.walkers.iter_mut().find(|w| w.id == id) {
                    // A friend may be looking at them: the living are the crowd's from now on, to take away when nobody does.
                    // The dead the crowd does not take, so they stay here until the friend has gone (below).
                    match near.people.get(w.entity) {
                        Ok(p) if watched(turf.as_deref(), p) => {
                            if !p.5 {
                                w.freed = true;
                                out.release.write(Release { entity: w.entity, to: CROWD });
                            }
                        }
                        _ => remove(&mut commands, &near.people, w.entity),
                    }
                }
            }
        }
    }

    // Walks that are over: the crowd has its people, ours that are left go too.
    zoo.walkers.retain(|w| {
        let walk = fauna.walks.list.iter().find(|k| k.id == w.id);
        if let Some(walk) = walk {
            if !w.freed
                && near.people.get(w.entity).is_ok_and(|p| !p.5)
                && let Ok(mut to) = near.walks.get_mut(w.entity)
            {
                let o = walk.order;
                *to = Walk { way: o.way, speed: o.speed, face: o.face, jump: false };
            }
        } else if !w.freed {
            if near.people.get(w.entity).is_ok_and(|p| watched(turf.as_deref(), p)) {
                return true;
            }
            remove(&mut commands, &near.people, w.entity);
        }
        if walk.is_none() {
            commands.entity(w.entity).try_remove::<OnLead>();
        }
        walk.is_some()
    });
    for w in &zoo.walkers {
        if let Some(k) = fauna.walks.list.iter().find(|k| k.id == w.id) {
            let dog = OnLead { coat: k.dog.coat, size: (k.dog.size * 100.0).round() as u8 };
            commands.entity(w.entity).try_insert_if_new(dog);
        }
    }

    let on_foot = hero.filter(|h| h.on_foot && !h.swims);
    zoo.offered = on_foot.and_then(|h| Some((fauna.offer(&h)?, h)));
    if let Some((text, _)) = zoo.offered {
        prompt.offer(RANK, text);
    } else if let Some(words) = on_foot.and_then(|h| fauna.reads(&h)) {
        prompt.offer(BOARD_RANK, words);
    }
}

/// Takes one of ours away; whoever belongs to somebody else by now is left alone.
/// Ours, and another player stands near enough to see them go.
fn watched(turf: Option<&Turf>, p: (Entity, &Body, &Act, &Owner, bool, bool, bool)) -> bool {
    p.3.0 == US && Turf::friend_within(turf, flat(p.1.at), WATCHED)
}

fn remove(commands: &mut Commands, people: &Query<PersonRow, With<Person>>, entity: Entity) {
    let theirs = people.get(entity).is_ok_and(|p| p.3.0 != US);
    if !theirs && let Ok(mut e) = commands.get_entity(entity) {
        e.try_despawn();
    }
}

/// The key does what the prompt says, if that is still ours.
fn stroke(pressed: Res<Pressed>, prompt: Res<Prompt>, mut zoo: ResMut<Zoo>) {
    if pressed.focus != Focus::Game || !pressed.now(Action::Interact) {
        return;
    }
    let zoo = &mut *zoo;
    if let (Some((text, hero)), Some(fauna)) = (zoo.offered, &mut zoo.fauna)
        && prompt.text == text
    {
        fauna.interact(&hero, &mut zoo.told);
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
    commands.spawn((AnimalMesh, mesh, MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible));
}

fn mesh_of(mut b: Batch) -> Mesh {
    if b.indices.is_empty() {
        // The renderer wants something: one triangle without a size.
        b.positions = vec![[0.0, -100.0, 0.0]; 3];
        (b.normals, b.uvs, b.colours, b.indices) = (vec![[0, 127, 0, 0]; 3], vec![[0.0; 2]; 3], vec![[0; 4]; 3], vec![0, 1, 2]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.positions)
        .with_inserted_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(b.normals))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uvs)
        .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(b.colours))
        .with_inserted_indices(Indices::U32(b.indices))
}

/// What [`show`] keeps from frame to frame.
#[derive(Default)]
struct Kept {
    shapes: Shapes,
    /// Vertices of the last picture.
    room: usize,
}

fn show(
    (view, clock, zoo): (Res<View>, Res<Clock>, Res<Zoo>),
    mut bulk: ResMut<Bulk>,
    mut meshes: ResMut<Assets<Mesh>>,
    drawn_on: Query<&Mesh3d, With<AnimalMesh>>,
    mut kept: Local<Kept>,
    filming: Option<Res<Filming>>,
) {
    let Some(fauna) = &zoo.fauna else {
        if !bulk.0.is_empty() {
            bulk.0.clear();
        }
        return;
    };
    // Only the boards are, and they never move.
    let boards =
        fauna.signs.iter().enumerate().flat_map(|(i, s)| s.solids().into_iter().enumerate().map(move |(k, b)| (100 + 2 * i + k, b)));
    let solid = || boards.clone();
    let moved = |a: &(u32, Obb), b: &(usize, Obb)| {
        a.0 as usize != b.0 || a.1.centre.distance_squared(b.1.centre) > 0.0025 || a.1.axes.z_axis.dot(b.1.axes.z_axis) < 0.999
    };
    if solid().count() != bulk.0.len() || solid().zip(&bulk.0).any(|(b, a)| moved(a, &b)) {
        bulk.0 = solid().map(|(i, b)| (i as u32, b)).collect();
    }

    let eye = Eye { at: view.eye, forward: view.forward, time: (clock.seconds % 3600.0) as f32 };
    let mut batch = Batch::with_room(kept.room);
    // Nobody walks through a sequence.
    if !filming.is_some_and(|f| f.hides(false)) {
        fauna.draw(&kept.shapes, &eye, &mut batch);
    }
    let empty = batch.indices.is_empty();
    if empty && kept.room == 0 {
        return;
    }
    // A little more than now, so that the next frame need not grow it.
    kept.room = if empty { 0 } else { batch.positions.len() * 9 / 8 + 64 };
    if let Ok(on) = drawn_on.single() {
        _ = meshes.insert(&on.0, mesh_of(batch));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        creature::{Kind, Luck},
        pets::Pet,
    };
    use oc_city::{collide::World as Solids, export::City};
    use std::sync::Arc;

    /// Stands in for core: makes people and moves them.
    fn core(
        mut clock: ResMut<Clock>,
        (mut make, mut release): (MessageReader<MakePerson>, MessageReader<Release>),
        mut commands: Commands,
        mut prompt: ResMut<Prompt>,
    ) {
        clock.dt = 1.0 / 30.0;
        clock.seconds += 1.0 / 30.0;
        *prompt = Prompt::default();
        for p in make.read() {
            let (body, person) = (Body { at: p.at, yaw: p.yaw, ..default() }, Person { role: p.role, seed: p.seed });
            commands.entity(p.entity).insert((body, person, Owner(p.owner), Walk::default(), Act::Move));
        }
        for r in release.read() {
            commands.entity(r.entity).insert(Owner(r.to));
        }
    }

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.configure_sets(Update, (Phase::Think, Phase::React, Phase::Show).chain());
        app.add_message::<MakePerson>().add_message::<Release>().add_message::<PlaySound>().add_message::<Effect>();
        app.add_message::<Notice>().add_message::<Say>().add_message::<Hurt>().add_message::<Alarm>().add_message::<Fired>();
        app.add_message::<MissionStarted>().add_message::<MissionEnded>();
        app.add_message::<Pay>().add_message::<Attack>().add_message::<Saving>().add_message::<Restored>();
        app.init_resource::<Blips>().init_resource::<Menu>().init_resource::<Wallet>().init_resource::<SaveParts>();
        app.init_resource::<Clock>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Assets<Mesh>>();
        app.world_mut().resource_mut::<Clock>().hour = 12.0;
        app.insert_resource(View { eye: Vec3::Y * 2.0, forward: Vec3::Z });
        app.add_plugins(AnimalsPlugin).add_systems(Update, core.before(Phase::Think));
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::default()), folder: "nowhere".into() });
        let body = Body { at: Vec3::ZERO, ..default() };
        app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 0 }, Act::Move, Owner("core")));
        // From far away at first, so that the next look is one after a leap.
        app.world_mut().resource_mut::<View>().eye.x = 300.0;
        app.update();
        assert!(app.world().resource::<Zoo>().fauna.is_some(), "the first step is without animals");
        // The game knows its pavements only after the city.
        app.insert_resource(Lanes(crate::tests::block()));
        app.world_mut().resource_mut::<View>().eye.x = 0.0;
        app
    }

    #[test]
    fn hurt_dead_or_gone_nobody_is_left_over() {
        let mut app = game();
        (0..40).for_each(|_| app.update());
        let all: Vec<Entity> = app.world().resource::<Zoo>().walkers.iter().map(|w| w.entity).collect();
        let [dead, struck] = all[..] else { panic!("{} people walk a dog", all.len()) };
        app.world_mut().entity_mut(dead).insert(Dead { since: 0.0, by: None });
        app.world_mut().entity_mut(struck).insert(Act::Flinch);
        (0..4).for_each(|_| app.update());
        let owner = |app: &App, e: Entity| app.world().get::<Owner>(e).unwrap().0;
        assert_eq!((owner(&app, dead), owner(&app, struck)), (US, CROWD));

        // One of them gets into a car: the dog stays, and is a stray.
        app.world_mut().entity_mut(struck).insert(Seated { car: Entity::PLACEHOLDER, seat: 0 });
        (0..30).for_each(|_| app.update());
        let fauna = app.world().resource::<Zoo>().fauna.as_ref().unwrap();
        assert_eq!((fauna.walks.list.len(), fauna.pets.list.len()), (1, 1));

        // The crowd has the one, and we take the other away when nobody is there.
        app.world_mut().resource_mut::<View>().eye.x = 500.0;
        (0..60).for_each(|_| app.update());
        assert!(app.world().get_entity(dead).is_err() && app.world().get_entity(struck).is_ok());
    }

    #[test]
    fn a_mission_may_begin_and_end_while_the_game_stands_still() {
        let mut app = game();
        let on = |app: &App| app.world().resource::<Zoo>().mission;
        app.configure_sets(Update, Phase::Think.run_if(|| false));
        app.world_mut().write_message(MissionStarted { id: "a".into() });
        app.update();
        assert!(on(&app));
        app.world_mut().write_message(MissionEnded { id: "a".into(), won: false });
        app.update();
        assert!(!on(&app));
    }

    #[test]
    fn whatever_else_the_key_does_comes_first() {
        // The lowest of the others is the way past a scene, with 3.
        for scene_first in [true, false] {
            let mut prompt = Prompt::default();
            prompt.offer(BOARD_RANK, "a board");
            assert_eq!(prompt.text, "a board");
            let mut both = [(RANK, "a dog"), (3, "a scene")];
            if scene_first {
                both.reverse();
            }
            both.into_iter().for_each(|(rank, text)| prompt.offer(rank, text));
            assert_eq!(prompt.text, "a scene");
        }
    }

    #[test]
    fn the_own_dog_listens_beside_a_parked_car_but_not_before_the_police() {
        let mut app = game();
        let offers = |app: &mut App, text: &'static str| {
            app.add_systems(Update, (move |mut prompt: ResMut<Prompt>| prompt.offer(20, text)).in_set(Phase::Think));
        };
        let own = |app: &mut App| {
            let dog = crate::own::OwnDog::new(0, "PIP", Vec3::Z * 1.4, 0.0);
            app.world_mut().resource_mut::<kennel::Kennel>().own = Some(dog);
        };
        let press = |app: &mut App| {
            app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
            app.update();
            app.world_mut().resource_mut::<Pressed>().just.clear();
        };
        offers(&mut app, "F  STEAL THE HALDEN SUV");
        own(&mut app);
        app.update();
        assert_eq!(app.world().resource::<Prompt>().line(), "E  PIP: PET, PLAY, WAIT · F  STEAL");
        press(&mut app);
        assert!(!app.world().resource::<Menu>().owner.is_empty(), "the key opens the dog's menu");

        let mut app = game();
        offers(&mut app, "E  GIVE UP");
        own(&mut app);
        press(&mut app);
        assert_eq!(app.world().resource::<Prompt>().text, "E  GIVE UP");
        assert!(app.world().resource::<Menu>().owner.is_empty());
    }

    #[test]
    fn somebody_a_friend_is_looking_at_is_left_to_the_crowd() {
        let mut app = game();
        (0..40).for_each(|_| app.update());
        let all: Vec<Entity> = app.world().resource::<Zoo>().walkers.iter().map(|w| w.entity).collect();
        assert!(!all.is_empty());
        let at = app.world().get::<Body>(all[0]).unwrap().at;
        app.insert_resource(Turf { me: Vec3::ZERO, others: vec![(at, 0.0)] });
        app.world_mut().resource_mut::<View>().eye = Vec3::new(500.0, 2.0, 0.0);
        (0..60).for_each(|_| app.update());
        // The walk goes on as long as the friend looks, lead and all.
        assert_eq!(app.world().get::<Owner>(all[0]).map(|o| o.0), Some(US));
        assert!(app.world().get::<OnLead>(all[0]).is_some());
        app.insert_resource(Turf { me: Vec3::ZERO, others: vec![(at + Vec3::X * 400.0, 0.0)] });
        (0..60).for_each(|_| app.update());
        assert!(app.world().get_entity(all[0]).is_err());
    }

    #[test]
    fn a_friends_walker_has_a_dog_here_while_they_are_here() {
        let mut app = game();
        app.update();
        let dog = OnLead { coat: 3, size: 104 };
        let at = Vec3::new(0.0, 0.0, 5.0);
        let body = Body { at, ..default() };
        let person = Person { role: Role::Civilian, seed: 1 };
        let walker = app.world_mut().spawn((body, person, Owner(NET), Act::Move, dog)).id();
        (0..30).for_each(|_| app.update());
        let guests = |app: &App| app.world().resource::<Zoo>().fauna.as_ref().unwrap().walks.guests.clone();
        let one = guests(&app);
        assert_eq!(one.len(), 1);
        assert!(one[0].lead().is_some() && one[0].dog.at.distance(at) < 3.0, "{}", one[0].dog.at);
        // They walk on, and the dog comes along on its lead.
        for _ in 0..150 {
            let mut body = app.world_mut().get_mut::<Body>(walker).unwrap();
            (body.at.x, body.velocity) = (body.at.x + 0.04, Vec3::X * 1.2);
            app.update();
        }
        let now = app.world().get::<Body>(walker).unwrap().at;
        assert!(guests(&app)[0].dog.at.distance(now) < 3.0, "{} {now}", guests(&app)[0].dog.at);
        app.world_mut().despawn(walker);
        app.update();
        assert!(guests(&app).is_empty());
    }

    #[test]
    fn the_dead_stay_while_a_friend_is_there() {
        let mut app = game();
        (0..40).for_each(|_| app.update());
        let one = app.world().resource::<Zoo>().walkers[0].entity;
        let at = app.world().get::<Body>(one).unwrap().at;
        app.world_mut().entity_mut(one).insert(Dead { since: 0.0, by: None });
        app.insert_resource(Turf { me: Vec3::ZERO, others: vec![(at, 0.0)] });
        app.world_mut().resource_mut::<View>().eye = Vec3::new(500.0, 2.0, 0.0);
        (0..60).for_each(|_| app.update());
        assert_eq!(app.world().get::<Owner>(one).map(|o| o.0), Some(US));
        app.insert_resource(Turf { me: Vec3::ZERO, others: vec![(at + Vec3::X * 400.0, 0.0)] });
        (0..60).for_each(|_| app.update());
        assert!(app.world().get_entity(one).is_err());
    }

    #[test]
    fn somebody_walks_a_dog_and_a_stray_is_stroked_with_the_key() {
        let mut app = game();
        (0..40).for_each(|_| app.update());
        let ours = |app: &mut App| {
            let mut all = app.world_mut().query::<(&Owner, &Walk)>();
            all.iter(app.world()).filter(|(o, w)| o.0 == US && w.speed > 0.5).count()
        };
        assert_eq!(ours(&mut app), 2);

        let stray = Pet::new(Kind::Dog, Vec3::Z * 1.4, 0.0, &mut Luck(4));
        app.world_mut().resource_mut::<Zoo>().fauna.as_mut().unwrap().pets.list.push(stray);
        app.update();
        assert_eq!(app.world().resource::<Prompt>().text, "E  STROKE THE DOG");
        app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
        app.update();
        assert_eq!(app.world().resource::<Prompt>().text, "E  TELL THE DOG TO STAY");

        // Another system takes the walkers: they are left alone.
        let taken: Vec<Entity> = app.world().resource::<Zoo>().walkers.iter().map(|w| w.entity).collect();
        for e in &taken {
            app.world_mut().entity_mut(*e).insert(Owner("police"));
        }
        app.world_mut().resource_mut::<View>().eye = Vec3::new(500.0, 2.0, 0.0);
        (0..60).for_each(|_| app.update());
        assert!(taken.iter().all(|e| app.world().get::<Body>(*e).is_some()));
        assert!(app.world().resource::<Zoo>().walkers.iter().all(|w| !taken.contains(&w.entity)));
    }
}
