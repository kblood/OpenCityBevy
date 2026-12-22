//! Joins the farm to the game: tells it who is near and what is loud, passes on what it says, sets its people and vehicles down,
//! and draws what moves.

use crate::{
    batch::{Batch, Eye, Shapes},
    beast::{ahead, flat, lift},
    farm::{Farm, Key, Me, Now, Word},
    herd::{AWAKE, News, Wheels},
    jobs::{When, Who},
    places::{HOUSE, TRACTOR, VAN},
    solids,
    wants::{Bulk, FarmGoal, FarmMesh, RadioLine},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use oc_city::collide::Obb;
use oc_contract::*;

/// Owner of the people and vehicles here, and the name of the part of the save.
pub const US: &str = "farm";
const SEED: u64 = 0x50_44E1;
/// The van is the courier's box van, the tractor is our own.
pub const VAN_MODEL: &str = "dray_box";
pub const TRACTOR_MODEL: &str = "burdock_tractor";
/// People and vehicles come when the player is nearer than this and goes beyond the second distance; nobody appears nearer than
/// the third.
const COMES: f32 = 210.0;
const GOES: f32 = 300.0;
const UNSEEN: f32 = 45.0;
/// So many vehicles near the animals count.
const CARS: usize = 12;
/// How far a fist or a bat reaches, and how wide it hits.
const ARM: f32 = 0.9;
const BLOW: f32 = 0.95;
/// The gates among the numbers of [`Bulk`].
const GATE_KEYS: u32 = 100;

// The vertex format of core's material, by the same ids.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
/// Takes the baked shadow of the ground.
const TAG: u32 = 0x1000_0000 | 0xffffff;

/// Once a day, a different one, on a station that people in cars listen to.
const NEWS: [&str; 6] = [
    "Sorrel End Farm, out on the west road, has work for anybody who gets up. Bring boots.",
    "A cow has been seen on the west road again. She has right of way, and knows it. Ask for Agda at Sorrel End Farm.",
    "Farm news: nine sheep at Sorrel End are due for the vet. The sheep deny everything.",
    "Three doors in town wait for milk from Sorrel End Farm. Drivers wanted. Gentle ones.",
    "The bull at Sorrel End would like it known that the fence is for your benefit.",
    "Fresh eggs at Sorrel End Farm, west of the city, if somebody finds them first.",
];

pub struct FarmPlugin;
impl Plugin for FarmPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Yard>().init_resource::<Bulk>().init_resource::<FarmGoal>().add_message::<RadioLine>();
        app.add_systems(Startup, make_mesh);
        let there = resource_exists::<Town>;
        // A mission may end and a game be loaded in the menu, while nobody thinks.
        app.add_systems(Update, (missions, saves).chain().before(Phase::Think));
        app.add_systems(Update, (keep, think).chain().in_set(Phase::Think).run_if(there));
        app.add_systems(Update, press.in_set(Phase::React).run_if(there));
        app.add_systems(Update, show.in_set(Phase::Show).run_if(there));
    }
}

#[derive(Resource)]
pub struct Yard {
    pub farm: Farm,
    folk: [Option<Entity>; 3],
    van: Option<Entity>,
    tractor: Option<Entity>,
    wait: f32,
    /// The day the radio last spoke of us.
    aired: u32,
    offered: Option<(Key, String)>,
    /// What the farm knew last, for the key.
    known: Option<Known>,
    swings: bool,
    mission: bool,
    words: Vec<Word>,
}
impl Default for Yard {
    fn default() -> Yard {
        Yard {
            farm: Farm::new(SEED),
            folk: [None; 3],
            van: None,
            tractor: None,
            wait: 0.0,
            aired: 0,
            offered: None,
            known: None,
            swings: false,
            mission: false,
            words: Vec::new(),
        }
    }
}

/// [`Now`] without what it borrows.
#[derive(Clone, Copy)]
struct Known {
    when: When,
    hour: f32,
    rain: f32,
    me: Option<Me>,
    eye: Vec3,
    mission: bool,
    stars: u32,
    folk: [Option<Vec3>; 3],
    van: Option<Wheels>,
    tractor: Option<Wheels>,
}
impl Known {
    fn now<'a>(&self, dt: f32, cars: &'a [Wheels]) -> Now<'a> {
        let Known { when, hour, rain, me, eye, mission, stars, folk, van, tractor } = *self;
        Now { dt, when, hour, rain, me, cars, eye, mission, stars, folk, van, tractor }
    }
}

fn missions(mut started: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>, mut yard: ResMut<Yard>) {
    let (over, new) = (ended.read().count() > 0, started.read().count() > 0);
    if over || new {
        yard.mission = new;
    }
}

/// Only what is finished: how often each job was done, and until when the hens have nothing.
fn saves(
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut yard: ResMut<Yard>,
    mut parts: ResMut<SaveParts>,
) {
    let egg = crate::jobs::Job::Eggs as usize;
    if saving.read().count() > 0 {
        let work = &yard.farm.work;
        parts.0.insert(US.into(), serde_json::json!({ "done": work.count, "eggs": work.again[egg] }));
    }
    if restored.read().count() > 0 {
        yard.farm.forget();
        let part = parts.0.get(US);
        let work = &mut yard.farm.work;
        (work.count, work.again, work.harrowed) = ([0; 5], [0.0; 5], None);
        let done = part.and_then(|p| p.get("done")?.as_array());
        for (to, from) in work.count.iter_mut().zip(done.into_iter().flatten()) {
            *to = from.as_u64().and_then(|n| n.try_into().ok()).unwrap_or(0);
        }
        work.again[egg] = part.and_then(|p| p.get("eggs")?.as_f64()).unwrap_or(0.0);
    }
}

/// Once a second: sets down who is missing while the player is near, clears away what is far behind, and tells the radio.
fn keep(
    clock: Res<Clock>,
    mut yard: ResMut<Yard>,
    mut blips: ResMut<Blips>,
    me: Query<&Body, With<Player>>,
    cars: Query<(&Body, &Vehicle, &Owner)>,
    people: Query<(&Body, &Owner), With<Person>>,
    mut commands: Commands,
    mut person: MessageWriter<MakePerson>,
    mut car: MessageWriter<MakeCar>,
    mut radio: MessageWriter<RadioLine>,
) {
    yard.wait -= clock.dt;
    let Some(me) = me.iter().next().map(|b| flat(b.at)).filter(|_| yard.wait <= 0.0) else { return };
    yard.wait = 1.0;
    let yard = &mut *yard;
    if !blips.0.contains_key("farm/home") {
        blips.0.insert("farm/home".into(), Blip { at: lift(HOUSE.0, 0.0), icon: BlipIcon::Shop, far: false });
    }
    let gap = Farm::gap(me);
    if gap > GOES && clock.hour >= 7.0 && yard.aired != clock.day + 1 {
        yard.aired = clock.day + 1;
        radio.write(RadioLine(NEWS[clock.day as usize % NEWS.len()]));
    }
    // Far away there is nothing to do but to clear up.
    if gap > GOES && yard.folk.iter().chain([&yard.van, &yard.tractor]).all(Option::is_none) {
        return;
    }
    let comes = |at: Vec3| (UNSEEN..COMES).contains(&flat(at).distance(me));
    let awake = (5.0..21.5).contains(&clock.hour);
    for who in Who::ALL {
        let ((at, yaw), i) = (who.stands(), who as usize);
        match yard.folk[i].filter(|e| commands.get_entity(*e).is_ok()) {
            None if comes(at) && awake => {
                let entity = commands.spawn_empty().id();
                let seed = [0x51A7, 0x0B0B, 0x7E11][i];
                person.write(MakePerson { entity, owner: US, role: Role::Civilian, seed, at, yaw });
                yard.folk[i] = Some(entity);
            }
            Some(e) if flat(at).distance(me) > GOES && people.get(e).is_ok_and(|p| p.1.0 == US && flat(p.0.at).distance(me) > COMES) => {
                commands.entity(e).try_despawn();
                yard.folk[i] = None;
            }
            now => yard.folk[i] = now,
        }
    }
    let lent = yard.farm.lends_van();
    let rows = [
        (&mut yard.van, VAN, VAN_MODEL, 0xefe8d6, Keeper::Civilian),
        (&mut yard.tractor, TRACTOR, TRACTOR_MODEL, 0x9c3f2e, Keeper::Nobody),
    ];
    for (i, (have, (at, yaw), model, paint, keeper)) in rows.into_iter().enumerate() {
        match have.filter(|e| commands.get_entity(*e).is_ok()) {
            None if comes(at) => {
                let entity = commands.spawn_empty().id();
                car.write(MakeCar { entity, owner: US, model: model.into(), paint, keeper, at, yaw, motion: Motion::Free });
                *have = Some(entity);
            }
            Some(e) => {
                *have = Some(e);
                let Ok((body, v, owner)) = cars.get(e) else { continue };
                if owner.0 != US {
                    // Somebody has bought, stolen or parked it for good.
                    *have = None;
                } else if flat(body.at).distance(me) > GOES && v.seats.iter().all(Option::is_none) && !(i == 0 && lent) {
                    // Wherever it was left: behind the player's back it goes home.
                    commands.entity(e).try_despawn();
                    *have = None;
                }
            }
            None => *have = None,
        }
    }
}

type MeRow = (Entity, &'static Body, &'static Act, &'static Health, Has<Dead>, Has<Seated>);

#[derive(SystemParam)]
struct Around<'w, 's> {
    me: Query<'w, 's, MeRow, With<Player>>,
    people: Query<'w, 's, (&'static Body, &'static mut Walk, &'static Owner, &'static Act), (With<Person>, Without<Dead>, Without<Player>)>,
    cars: Query<'w, 's, (Entity, &'static Body, &'static mut Vehicle)>,
    alarms: MessageReader<'w, 's, Alarm>,
    shots: MessageReader<'w, 's, Fired>,
    crashes: MessageReader<'w, 's, Crash>,
}
#[derive(SystemParam)]
struct Out<'w> {
    sounds: MessageWriter<'w, PlaySound>,
    effects: MessageWriter<'w, Effect>,
    notices: MessageWriter<'w, Notice>,
    says: MessageWriter<'w, Say>,
    hurts: MessageWriter<'w, Hurt>,
    pays: MessageWriter<'w, Pay>,
}
impl Out<'_> {
    /// Passes on what the farm said.
    fn tell(&mut self, words: &mut Vec<Word>, me: Option<(Entity, f32)>) {
        for word in words.drain(..) {
            match word {
                Word::Herd(News::Sound { name, at, volume, pitch }) => {
                    self.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
                }
                Word::Herd(News::Dust(at)) => _ = self.effects.write(Effect { kind: Fx::Dust, at, way: Vec3::Y, size: 1.0 }),
                Word::Herd(News::Knock { at, amount, push }) => {
                    // It throws people over; it does not kill them.
                    let Some((who, health)) = me else { continue };
                    let amount = amount.min(health - 5.0).max(0.0);
                    self.hurts.write(Hurt { who, by: None, amount, how: Harm::Blunt, at, push });
                }
                Word::Herd(News::Harmed { .. }) => {}
                Word::Say { who, text } => {
                    self.says.write(Say { who: who.name().into(), text: text.into(), seconds: 6.0, kind: Spoken::Street });
                }
                Word::Note { text, big, answer } => _ = self.notices.write(Notice { text, big, answer }),
                Word::Pay { amount, why } => {
                    self.pays.write(Pay { amount, why: why.to_lowercase() });
                    self.sounds.write(PlaySound { name: "cash".into(), at: None, volume: 0.6, pitch: 1.0 });
                }
            }
        }
    }
}

fn think(
    (clock, view, pressed): (Res<Clock>, Res<View>, Res<Pressed>),
    (weather, wanted): (Option<Res<Weather>>, Option<Res<Wanted>>),
    mut yard: ResMut<Yard>,
    (mut prompt, mut goal, mut blips): (ResMut<Prompt>, ResMut<FarmGoal>, ResMut<Blips>),
    mut near: Around,
    mut out: Out,
) {
    let yard = &mut *yard;
    let far = Farm::gap(flat(view.eye));
    if far > AWAKE && yard.farm.work.task.is_none() {
        // Nobody here sees or hears anything.
        near.alarms.clear();
        near.shots.clear();
        near.crashes.clear();
        (yard.offered, yard.known, yard.farm.herds.awake) = (None, None, false);
        if goal.0.is_some() {
            goal.0 = None;
            blips.0.remove("farm/goal");
        }
        return;
    }
    let farm = &mut yard.farm;
    let mut news = std::mem::take(&mut farm.news);

    // The player.
    let row = near.me.single().ok();
    let entity = row.map(|r| r.0);
    let me = row.filter(|r| !r.4).map(|(_, body, act, _, _, seated)| {
        let held = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::GetIn | Act::GetOut);
        Me { at: body.at, yaw: body.yaw, velocity: flat(body.velocity), on_foot: !seated, free: !held }
    });
    if let Some((_, body, act, ..)) = row {
        // A blow counts once, when the arm goes out.
        let swings = matches!(act, Act::Punch(_) | Act::Swing(_));
        if swings && !yard.swings {
            farm.herds.blow(body.at + lift(ahead(body.yaw) * ARM, 0.5), BLOW, true, true, &mut news);
        }
        yard.swings = swings;
    }

    // What is loud.
    for a in near.alarms.read().filter(|a| Farm::gap(flat(a.at)) < 60.0) {
        let mine = a.by.is_some() && a.by == entity;
        match a.kind {
            AlarmKind::Blast => {
                farm.herds.blow(a.at, 6.0, false, mine, &mut news);
                farm.herds.alarm(flat(a.at), 110.0);
            }
            AlarmKind::Gunshot => farm.herds.alarm(flat(a.at), 60.0),
            AlarmKind::Crash => farm.herds.alarm(flat(a.at), 26.0),
            AlarmKind::Horn | AlarmKind::Siren => farm.herds.alarm(flat(a.at), 13.0),
            _ => {}
        }
    }
    for f in near.shots.read().filter(|f| Farm::gap(flat(f.to)) < 5.0) {
        farm.herds.shot(f.from, f.to, Some(f.by) == entity, &mut news);
    }

    // Vehicles: ours, and those near the animals.
    let wheels = |body: &Body, v: &Vehicle| Wheels {
        at: flat(body.at),
        velocity: flat(body.velocity),
        yaw: body.yaw,
        half: Vec2::new(body.half.x, body.half.z),
        player: entity.is_some() && v.seats[0] == entity,
    };
    let mut cars = [Wheels { at: Vec2::ZERO, velocity: Vec2::ZERO, yaw: 0.0, half: Vec2::ONE, player: false }; CARS];
    let mut n = 0;
    if far < AWAKE {
        for (_, body, v) in near.cars.iter().filter(|c| Farm::gap(flat(c.1.at)) < 12.0).take(CARS) {
            cars[n] = wheels(body, v);
            n += 1;
        }
    }
    let lent = farm.lends_van();
    if let Some((_, _, mut v)) = yard.van.and_then(|e| near.cars.get_mut(e).ok()) {
        let keeper = if lent { Keeper::Player } else { Keeper::Civilian };
        if v.keeper != keeper && v.keeper != Keeper::Story {
            v.keeper = keeper;
        }
    }
    let whole = |e: Option<Entity>| {
        let (_, body, v) = near.cars.get(e?).ok()?;
        (!v.on_fire && v.shape > 0.02).then(|| wheels(body, v))
    };
    let known = Known {
        when: When { seconds: clock.seconds, hours: f64::from(clock.day) * 24.0 + f64::from(clock.hour) },
        hour: clock.hour,
        rain: weather.map_or(0.0, |w| w.rain),
        me,
        eye: view.eye,
        mission: yard.mission,
        stars: wanted.map_or(0, |w| u32::from(w.stars)),
        folk: yard.folk.map(|e| {
            let (body, _, owner, act) = near.people.get(e?).ok()?;
            let well = !matches!(act, Act::Limp | Act::Cower | Act::HandsUp | Act::Cuffed);
            (owner.0 == US && well).then_some(body.at)
        }),
        // Just asked for, it is not there for a frame.
        van: whole(yard.van),
        tractor: whole(yard.tractor),
    };
    let now = known.now(clock.dt, &cars[..n]);
    farm.news = news;
    farm.step(&now, &mut yard.words);
    for c in near.crashes.read().filter(|c| Some(c.car) == yard.van) {
        farm.knocked(c.speed, &mut yard.words);
    }

    // They look at whoever comes near.
    if let Some(m) = me {
        for e in yard.folk.iter().flatten() {
            if let Ok((body, mut walk, owner, _)) = near.people.get_mut(*e)
                && owner.0 == US
            {
                let to = flat(m.at - body.at);
                let face = (to.length() < 7.0).then(|| to.x.atan2(to.y));
                if walk.face != face {
                    *walk = Walk { way: Vec2::ZERO, speed: 0.0, face, jump: false };
                }
            }
        }
    }

    yard.offered = farm.offer(&now).filter(|_| pressed.focus == Focus::Game);
    if let Some((key, text)) = &yard.offered {
        prompt.offer(key.rank(), text.as_str());
    }
    let aim = farm.aim(&now);
    if let Some((at, _)) = aim.as_ref().and_then(|a| a.at) {
        blips.0.insert("farm/goal".into(), Blip { at, icon: BlipIcon::Goal, far: true });
    } else if goal.0.is_some() {
        blips.0.remove("farm/goal");
    }
    goal.set_if_neq(FarmGoal(aim));
    yard.known = Some(known);
    let health = row.filter(|r| !r.4).map(|r| (r.0, r.3.now));
    out.tell(&mut yard.words, health);
}

/// The key does what the prompt says, if that is still ours.
fn press(pressed: Res<Pressed>, prompt: Res<Prompt>, mut yard: ResMut<Yard>, me: Query<(Entity, &Health), With<Player>>, mut out: Out) {
    if pressed.focus != Focus::Game || !pressed.now(Action::Interact) {
        return;
    }
    let yard = &mut *yard;
    if let (Some((key, text)), Some(known)) = (&yard.offered, &yard.known)
        && prompt.text == *text
    {
        yard.farm.press(*key, &known.now(0.0, &[]), &mut yard.words);
        out.tell(&mut yard.words, me.single().ok().map(|(e, h)| (e, h.now)));
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
    commands.spawn((FarmMesh, mesh, MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible));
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
    (view, clock, yard): (Res<View>, Res<Clock>, Res<Yard>),
    mut bulk: ResMut<Bulk>,
    mut meshes: ResMut<Assets<Mesh>>,
    drawn_on: Query<&Mesh3d, With<FarmMesh>>,
    mut kept: Local<Kept>,
) {
    let farm = &yard.farm;
    let near = Farm::gap(flat(view.eye)) < AWAKE;
    // The gates are few and stay among the solids; the animals only near the player.
    let gates = solids::gates(farm).map(|(i, b)| (GATE_KEYS + i as u32, b));
    let backs = farm.herds.bulk(flat(view.eye)).map(|(i, at, half, yaw)| {
        let solid = Obb::new(at, half * 2.0, yaw, 0.0, oc_city::collide::Kind::Solid);
        (i as u32, solid)
    });
    let solid: Vec<(u32, Obb)> = if near { gates.chain(backs).collect() } else { Vec::new() };
    let moved = |a: &(u32, Obb), b: &(u32, Obb)| {
        a.0 != b.0 || a.1.centre.distance_squared(b.1.centre) > 0.0025 || a.1.axes.z_axis.dot(b.1.axes.z_axis) < 0.999
    };
    if solid.len() != bulk.0.len() || solid.iter().zip(&bulk.0).any(|(a, b)| moved(a, b)) {
        bulk.0 = solid;
    }

    if !near && kept.room == 0 {
        return;
    }
    let mut batch = Batch::with_room(kept.room);
    if near {
        let eye = Eye { at: view.eye, forward: view.forward, time: (clock.seconds % 3600.0) as f32 };
        farm.draw(&kept.shapes, &eye, yard.known.and_then(|k| k.me), clock.seconds, &mut batch);
    }
    // A little more than now, so that the next frame need not grow it.
    kept.room = if batch.indices.is_empty() { 0 } else { batch.positions.len() * 9 / 8 + 64 };
    if let Ok(on) = drawn_on.single() {
        _ = meshes.insert(&on.0, mesh_of(batch));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{jobs::Job, places::AGDA};
    use oc_city::{collide::World as Solids, export::City};
    use std::sync::Arc;

    /// Stands in for core: makes people and vehicles, and clears the prompt.
    fn core(
        mut clock: ResMut<Clock>,
        (mut people, mut cars): (MessageReader<MakePerson>, MessageReader<MakeCar>),
        mut commands: Commands,
        mut prompt: ResMut<Prompt>,
    ) {
        clock.dt = 1.0 / 30.0;
        clock.seconds += 1.0 / 30.0;
        *prompt = Prompt::default();
        for p in people.read() {
            let (body, person) = (Body { at: p.at, yaw: p.yaw, ..default() }, Person { role: p.role, seed: p.seed });
            commands.entity(p.entity).insert((body, person, Owner(p.owner), Walk::default(), Act::Move));
        }
        for c in cars.read() {
            let vehicle = Vehicle { model: c.model.clone(), keeper: c.keeper, shape: 1.0, ..default() };
            let body = Body { at: c.at, yaw: c.yaw, half: Vec3::new(1.0, 1.2, 2.4), ..default() };
            commands.entity(c.entity).insert((body, vehicle, Owner(c.owner)));
        }
    }

    fn game(at: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.configure_sets(Update, (Phase::Think, Phase::React, Phase::Show).chain());
        app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<PlaySound>().add_message::<Effect>();
        app.add_message::<Notice>().add_message::<Say>().add_message::<Hurt>().add_message::<Pay>().add_message::<Alarm>();
        app.add_message::<Fired>().add_message::<Crash>().add_message::<MissionStarted>().add_message::<MissionEnded>();
        app.add_message::<Saving>().add_message::<Restored>();
        app.init_resource::<Clock>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Assets<Mesh>>();
        app.init_resource::<Blips>().init_resource::<SaveParts>();
        app.world_mut().resource_mut::<Clock>().hour = 10.0;
        app.insert_resource(View { eye: at + Vec3::Y * 2.0, forward: Vec3::Z });
        app.add_plugins(FarmPlugin).add_systems(Update, core.before(Phase::Think));
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::default()), folder: "nowhere".into() });
        let body = Body { at, ..default() };
        let health = Health { now: 100.0, full: 100.0, armour: 0.0 };
        app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 0 }, Act::Move, health, Owner("core")));
        app
    }
    fn to(app: &mut App, at: Vec3) {
        let mut me = app.world_mut().query_filtered::<&mut Body, With<Player>>();
        me.single_mut(app.world_mut()).unwrap().at = at;
        app.world_mut().resource_mut::<View>().eye = at + Vec3::Y * 2.0;
    }
    fn press_key(app: &mut App) {
        app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
    }
    fn runs(app: &mut App, seconds: usize) {
        (0..seconds * 30).for_each(|_| app.update());
    }

    #[test]
    fn people_and_vehicles_come_out_of_sight_and_go_when_nobody_is_near() {
        let mut app = game(Vec3::new(-640.0, 0.0, 420.0));
        runs(&mut app, 3);
        let ours = |app: &mut App| app.world_mut().query::<&Owner>().iter(app.world()).filter(|o| o.0 == US).count();
        assert!(ours(&mut app) >= 4, "{}", ours(&mut app));
        assert!(app.world().resource::<Blips>().0.contains_key("farm/home"));
        to(&mut app, Vec3::new(0.0, 0.0, 0.0));
        runs(&mut app, 3);
        assert_eq!(ours(&mut app), 0);
        assert!(app.world().resource::<Bulk>().0.is_empty() && !app.world().resource::<Yard>().farm.herds.awake);
    }

    #[test]
    fn agda_offers_work_takes_it_back_and_the_goal_goes_with_it() {
        let mut app = game(Vec3::new(-690.0, 0.0, 420.0));
        runs(&mut app, 2);
        to(&mut app, AGDA.0 + Vec3::new(1.2, 0.0, 0.0));
        app.update();
        let text = |app: &App| app.world().resource::<Prompt>().text.clone();
        assert_eq!(text(&app), "E  TALK TO AGDA");
        press_key(&mut app);
        app.update();
        assert_eq!(text(&app), "E  TAKE THE JOB: THE STRAY COW, $40");
        press_key(&mut app);
        app.update();
        assert_eq!(app.world().resource::<Yard>().farm.work.on(Job::Stray).map(|t| t.done), Some(0));
        assert!(app.world().resource::<FarmGoal>().0.is_some() && app.world().resource::<Blips>().0.contains_key("farm/goal"));
        // A mission comes in between.
        app.world_mut().write_message(MissionStarted { id: "a".into() });
        app.update();
        app.update();
        assert!(app.world().resource::<FarmGoal>().0.is_none() && !app.world().resource::<Blips>().0.contains_key("farm/goal"));
    }

    #[test]
    fn what_is_done_is_saved_and_nothing_else() {
        let mut app = game(Vec3::ZERO);
        app.world_mut().resource_mut::<Yard>().farm.work.count = [3, 0, 1, 0, 2];
        app.world_mut().resource_mut::<Yard>().farm.work.again[2] = 41.5;
        app.world_mut().write_message(Saving);
        app.update();
        let part = app.world().resource::<SaveParts>().0[US].to_string();
        assert!(part.len() < 60, "{part}");
        app.insert_resource(Yard::default());
        app.world_mut().write_message(Restored);
        app.update();
        let work = &app.world().resource::<Yard>().farm.work;
        assert_eq!((work.count, work.again[2]), ([3, 0, 1, 0, 2], 41.5));
    }
}
