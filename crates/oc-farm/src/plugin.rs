//! Joins the farm to the game: tells it who is near and what is loud, passes on what it says, sets its people and vehicles down,
//! and draws what moves.

use crate::{
    batch::{Batch, Eye, Shapes},
    beast::{ahead, flat, lift},
    farm::{Farm, HOME, Key, Me, Now, Word},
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
/// The owner of all that nobody in particular has.
const CORE: &str = "core";
const SEED: u64 = 0x50_44E1;
/// The van is the courier's box van, the tractor is our own.
pub const VAN_MODEL: &str = "dray_box";
pub const TRACTOR_MODEL: &str = "burdock_tractor";
/// People and vehicles come when the player is nearer than this and goes beyond the second distance; nobody appears nearer than
/// the third.
const COMES: f32 = 210.0;
const GOES: f32 = 300.0;
const UNSEEN: f32 = 45.0;
/// Whoever has come so far within a second was put here, by a load or a cab: then everybody has been here all along.
const LEAP: f32 = 100.0;
/// Our vehicles away from home go when nobody sees them, as core's do: so far off, or so far behind the camera.
const LOST: f32 = 170.0;
const BEHIND: f32 = 90.0;
/// An empty vehicle is left alone for so long before we have it back.
const LEFT_FOR: f32 = 3.0;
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
        app.add_message::<Whistled>().add_systems(Startup, make_mesh);
        let there = resource_exists::<Town>;
        // A mission may end and a game be loaded in the menu, while nobody thinks.
        app.add_systems(Update, (missions, saves).chain().before(Phase::Think));
        app.add_systems(Update, (keep, lend, think).chain().in_set(Phase::Think).run_if(there));
        app.add_systems(Update, press.in_set(Phase::React).run_if(there));
        app.add_systems(Update, show.in_set(Phase::Show).run_if(there));
    }
}

/// The van or the tractor.
#[derive(Clone, Copy, Default)]
struct Ride {
    entity: Option<Entity>,
    /// Lent for work, and not given back since.
    borrowed: bool,
    /// Stolen or sold: no other one comes before the player has been away.
    taken: bool,
    /// How long it has stood there without anybody.
    idle: f32,
}
impl Ride {
    const TAKEN: Ride = Ride { entity: None, borrowed: false, taken: true, idle: 0.0 };
}
/// What they are to others while nobody has borrowed them: taking the van is theft, the tractor is not locked.
const KEEPERS: [Keeper; 2] = [Keeper::Civilian, Keeper::Nobody];

#[derive(Resource)]
pub struct Yard {
    pub farm: Farm,
    folk: [Option<Entity>; 3],
    /// The van and the tractor.
    rides: [Ride; 2],
    /// Where the player was a second ago.
    last: Option<Vec2>,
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
            rides: [Ride::default(); 2],
            last: None,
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

/// Only what is finished: how often each job was done, and from when on it is there again.
fn saves(
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut yard: ResMut<Yard>,
    mut parts: ResMut<SaveParts>,
) {
    if saving.read().count() > 0 {
        let work = &yard.farm.work;
        let again = work.again.map(|h| (h * 100.0).round() / 100.0);
        parts.0.insert(US.into(), serde_json::json!({ "done": work.count, "again": again }));
    }
    if restored.read().count() > 0 {
        yard.farm.forget();
        // No mission is on after a load, and what was lent or stolen belongs to another game.
        (yard.mission, yard.last) = (false, None);
        yard.rides = yard.rides.map(|r| Ride { entity: r.entity, ..Ride::default() });
        let part = parts.0.get(US);
        let work = &mut yard.farm.work;
        (work.count, work.again, work.harrowed) = ([0; 5], [0.0; 5], None);
        let done = part.and_then(|p| p.get("done")?.as_array());
        for (to, from) in work.count.iter_mut().zip(done.into_iter().flatten()) {
            *to = from.as_u64().and_then(|n| n.try_into().ok()).unwrap_or(0);
        }
        let again = part.and_then(|p| p.get("again")?.as_array());
        for (to, from) in work.again.iter_mut().zip(again.into_iter().flatten()) {
            *to = from.as_f64().unwrap_or(0.0);
        }
    }
}

/// Once a second: sets down who is missing while the player is near, clears away what is far behind, and tells the radio.
fn keep(
    (clock, view): (Res<Clock>, Res<View>),
    mut yard: ResMut<Yard>,
    mut blips: ResMut<Blips>,
    me: Query<&Body, With<Player>>,
    cars: Query<(&Body, &Vehicle, &Owner)>,
    people: Query<(&Body, &Owner), With<Person>>,
    mut commands: Commands,
    mut person: MessageWriter<MakePerson>,
    mut car: MessageWriter<MakeCar>,
    mut radio: MessageWriter<RadioLine>,
    turf: Option<Res<Turf>>,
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
    let least = if yard.last.is_none_or(|l| l.distance(me) > LEAP) { 1.0 } else { UNSEEN };
    yard.last = Some(me);
    // Far away there is nothing to do but to clear up.
    if gap > GOES {
        yard.rides.iter_mut().for_each(|r| r.taken = false);
        if yard.folk.iter().chain(&yard.rides.map(|r| r.entity)).all(Option::is_none) {
            return;
        }
    }
    let comes = |at: Vec3| (least..COMES).contains(&flat(at).distance(me));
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
    let unseen = |at: Vec3| {
        let far = flat(at).distance(me);
        far > LOST || far > BEHIND && (at - view.eye).dot(view.forward) < 0.0
    };
    let rows = [(VAN, VAN_MODEL, 0xefe8d6), (TRACTOR, TRACTOR_MODEL, 0x9c3f2e)];
    for (i, ((at, yaw), model, paint)) in rows.into_iter().enumerate() {
        let ride = &mut yard.rides[i];
        let Some(e) = ride.entity.filter(|e| commands.get_entity(*e).is_ok()) else {
            (ride.entity, ride.borrowed) = (None, false);
            let free = || cars.iter().all(|c| c.0.at.distance(at) > 4.5);
            if comes(at) && !ride.taken && free() && Turf::fills(turf.as_deref(), at) {
                let entity = commands.spawn_empty().id();
                car.write(MakeCar { entity, owner: US, model: model.into(), paint, keeper: KEEPERS[i], at, yaw, motion: Motion::Free });
                ride.entity = Some(entity);
            }
            continue;
        };
        let Ok((body, v, owner)) = cars.get(e) else { continue };
        // Wherever it was left: behind the player's back it goes home.
        let gone = if Farm::gap(flat(body.at)) < HOME { flat(body.at).distance(me) > GOES } else { unseen(body.at) };
        // Not from before the eyes of a friend.
        let watched = Turf::friend_within(turf.as_deref(), flat(body.at), GOES);
        if owner.0 == US && gone && !watched && v.seats.iter().all(Option::is_none) && !yard.farm.lends(i) {
            commands.entity(e).try_despawn();
            ride.entity = None;
        }
    }
}

/// Whose the van and the tractor are. Core has every vehicle from the moment somebody opens its door; once it stands empty again
/// we take back what was borrowed or never left the farm, and forget what was stolen.
fn lend(clock: Res<Clock>, mut yard: ResMut<Yard>, mut cars: Query<(&Body, &mut Vehicle, &Owner)>, mut release: MessageWriter<Release>) {
    let Yard { rides, farm, .. } = &mut *yard;
    for (i, ride) in rides.iter_mut().enumerate() {
        // Just asked for, it is not there for a frame.
        let Some((entity, (body, mut v, owner))) = ride.entity.and_then(|e| Some((e, cars.get_mut(e).ok()?))) else { continue };
        let (lent, empty) = (farm.lends(i), v.seats.iter().all(Option::is_none));
        ride.borrowed |= lent;
        if owner.0 == US {
            ride.idle = 0.0;
            ride.borrowed &= lent || !empty;
        } else if owner.0 != CORE {
            // Sold, put into a garage, or towed.
            *ride = Ride::TAKEN;
            continue;
        } else {
            let stands = empty && flat(body.velocity).length() < 0.3;
            ride.idle = if stands { ride.idle + clock.dt } else { 0.0 };
            if ride.idle > LEFT_FOR {
                if !ride.borrowed && Farm::gap(flat(body.at)) > HOME {
                    *ride = Ride::TAKEN;
                    continue;
                }
                ride.idle = 0.0;
                release.write(Release { entity, to: US });
            }
        }
        // A stolen one is what the thief makes of it.
        let keeper = if ride.borrowed { Keeper::Player } else { KEEPERS[i] };
        if (ride.borrowed || owner.0 == US) && v.keeper != keeper && v.keeper != Keeper::Story {
            v.keeper = keeper;
        }
    }
}

type MeRow = (Entity, &'static Body, &'static Act, &'static Health, Has<Dead>, Has<Seated>);

#[derive(SystemParam)]
struct Around<'w, 's> {
    me: Query<'w, 's, MeRow, With<Player>>,
    people: Query<'w, 's, (&'static Body, &'static mut Walk, &'static Owner, &'static Act), (With<Person>, Without<Dead>, Without<Player>)>,
    cars: Query<'w, 's, (Entity, &'static Body, &'static Vehicle)>,
    alarms: MessageReader<'w, 's, Alarm>,
    whistles: MessageReader<'w, 's, Whistled>,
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
        near.whistles.clear();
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
            AlarmKind::Horn | AlarmKind::Siren => {
                farm.herds.alarm(flat(a.at), 13.0);
                farm.herds.heed(flat(a.at), a.reach.min(45.0), &mut news);
            }
            _ => {}
        }
    }
    for w in near.whistles.read().filter(|w| Farm::gap(flat(w.at)) < 60.0) {
        farm.herds.heed(flat(w.at), w.reach.min(30.0), &mut news);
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
        van: whole(yard.rides[0].entity),
        tractor: whole(yard.rides[1].entity),
    };
    let now = known.now(clock.dt, &cars[..n]);
    farm.news = news;
    farm.step(&now, &mut yard.words);
    for c in near.crashes.read().filter(|c| Some(c.car) == yard.rides[0].entity) {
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
    (view, clock, yard, filming): (Res<View>, Res<Clock>, Res<Yard>, Option<Res<Filming>>),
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
    // Never by the eye of a sequence: whoever stands beside the player stays solid.
    let still = filming.is_some_and(|f| f.on);
    if !still && (solid.len() != bulk.0.len() || solid.iter().zip(&bulk.0).any(|(a, b)| moved(a, b))) {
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
        (mut people, mut cars, mut released): (MessageReader<MakePerson>, MessageReader<MakeCar>, MessageReader<Release>),
        mut commands: Commands,
        mut prompt: ResMut<Prompt>,
    ) {
        clock.dt = 1.0 / 30.0;
        clock.seconds += 1.0 / 30.0;
        *prompt = Prompt::default();
        for r in released.read() {
            commands.entity(r.entity).insert(Owner(r.to));
        }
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
        app.add_message::<Saving>().add_message::<Restored>().add_message::<Release>();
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
    fn the_eye_of_a_sequence_takes_nothing_solid_away() {
        let mut app = game(Vec3::new(-640.0, 0.0, 420.0));
        runs(&mut app, 1);
        let solid = |app: &App| app.world().resource::<Bulk>().0.len();
        let there = solid(&app);
        assert!(there > 0);
        app.insert_resource(Filming { on: true, live: false });
        app.world_mut().resource_mut::<View>().eye = Vec3::ZERO;
        app.update();
        assert_eq!(solid(&app), there);
        app.insert_resource(Filming::default());
        app.update();
        assert_eq!(solid(&app), 0);
    }

    /// The van's entity, and what others see of it.
    fn van(app: &App) -> (Entity, Keeper, &'static str) {
        let e = app.world().resource::<Yard>().rides[0].entity.expect("there is a van");
        (e, app.world().get::<Vehicle>(e).unwrap().keeper, app.world().get::<Owner>(e).unwrap().0)
    }
    /// Core's part when somebody gets in or out.
    fn sits(app: &mut App, on: bool) {
        let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
        let e = van(app).0;
        app.world_mut().get_mut::<Owner>(e).unwrap().0 = CORE;
        app.world_mut().get_mut::<Vehicle>(e).unwrap().seats[0] = on.then_some(me);
    }
    fn there() -> App {
        let mut app = game(places_near_van());
        runs(&mut app, 2);
        assert_eq!((van(&app).1, van(&app).2), (Keeper::Civilian, US));
        app
    }
    fn places_near_van() -> Vec3 {
        VAN.0 + Vec3::new(6.0, 0.0, -14.0)
    }

    #[test]
    fn the_lent_van_is_no_theft_and_goes_back_where_it_is_left() {
        let mut app = there();
        app.world_mut().resource_mut::<Yard>().farm.work.take(Job::Milk);
        app.update();
        app.update();
        assert_eq!(van(&app).1, Keeper::Player);
        sits(&mut app, true);
        runs(&mut app, 5);
        assert_eq!((van(&app).1, van(&app).2), (Keeper::Player, CORE));
        // He gives the work up at the wheel: it is still no theft. Then he leaves it in town.
        app.world_mut().resource_mut::<Yard>().farm.forget();
        runs(&mut app, 1);
        assert_eq!(van(&app).1, Keeper::Player);
        let e = van(&app).0;
        app.world_mut().get_mut::<Body>(e).unwrap().at = Vec3::new(-400.0, 0.0, 420.0);
        to(&mut app, Vec3::new(-402.0, 0.0, 420.0));
        sits(&mut app, false);
        runs(&mut app, 4);
        // Ours again, and still there while somebody looks; then it goes, and another one waits at home.
        assert_eq!((van(&app).0, van(&app).1, van(&app).2), (e, Keeper::Civilian, US));
        to(&mut app, Vec3::new(-640.0, 0.0, 420.0));
        runs(&mut app, 3);
        assert!(app.world().get_entity(e).is_err() && van(&app).2 == US);
    }

    #[test]
    fn the_van_does_not_go_from_before_a_friend() {
        let mut app = there();
        sits(&mut app, true);
        runs(&mut app, 1);
        let e = van(&app).0;
        let town = Vec3::new(-400.0, 0.0, 420.0);
        app.world_mut().get_mut::<Body>(e).unwrap().at = town;
        sits(&mut app, false);
        app.world_mut().get_mut::<Owner>(e).unwrap().0 = US;
        let friend = |at: Vec3| Turf { me: Vec3::ZERO, others: vec![(at, 0.0)] };
        app.insert_resource(friend(town));
        to(&mut app, Vec3::new(400.0, 0.0, 420.0));
        runs(&mut app, 3);
        assert!(app.world().get_entity(e).is_ok(), "the friend stands beside it");
        app.insert_resource(friend(Vec3::new(400.0, 0.0, 420.0)));
        runs(&mut app, 3);
        assert!(app.world().get_entity(e).is_err());
    }

    #[test]
    fn a_stolen_van_belongs_to_the_thief_and_no_second_one_comes_at_once() {
        let mut app = there();
        sits(&mut app, true);
        let e = van(&app).0;
        // Core makes it the thief's; the farm does not make it a theft again and again.
        app.world_mut().get_mut::<Vehicle>(e).unwrap().keeper = Keeper::Player;
        app.world_mut().get_mut::<Body>(e).unwrap().at = Vec3::new(-500.0, 0.0, 420.0);
        to(&mut app, Vec3::new(-502.0, 0.0, 420.0));
        runs(&mut app, 2);
        assert_eq!((van(&app).1, van(&app).2), (Keeper::Player, CORE));
        sits(&mut app, false);
        runs(&mut app, 4);
        let ride = |app: &App| app.world().resource::<Yard>().rides[0];
        assert!(ride(&app).taken && ride(&app).entity.is_none() && app.world().get_entity(e).is_ok());
        to(&mut app, Vec3::new(-640.0, 0.0, 420.0));
        runs(&mut app, 3);
        assert!(ride(&app).entity.is_none(), "not while he is near");
        to(&mut app, Vec3::new(0.0, 0.0, 0.0));
        runs(&mut app, 2);
        to(&mut app, Vec3::new(-640.0, 0.0, 420.0));
        runs(&mut app, 2);
        assert!(ride(&app).entity.is_some_and(|new| new != e));
    }

    #[test]
    fn after_a_load_everybody_is_there_and_no_mission_is_on() {
        let mut app = game(Vec3::ZERO);
        runs(&mut app, 2);
        app.world_mut().write_message(MissionStarted { id: "a".into() });
        app.update();
        app.world_mut().write_message(Restored);
        to(&mut app, AGDA.0 + Vec3::new(8.0, 0.0, 0.0));
        runs(&mut app, 2);
        let yard = app.world().resource::<Yard>();
        assert!(!yard.mission && yard.folk[0].is_some() && yard.rides[0].entity.is_some());
    }

    #[test]
    fn what_is_done_is_saved_and_nothing_else() {
        let mut app = game(Vec3::ZERO);
        app.world_mut().resource_mut::<Yard>().farm.work.count = [3, 0, 1, 0, 2];
        app.world_mut().resource_mut::<Yard>().farm.work.again[2] = 41.5;
        app.world_mut().write_message(Saving);
        app.update();
        let part = app.world().resource::<SaveParts>().0[US].to_string();
        assert!(part.len() < 80, "{part}");
        app.insert_resource(Yard::default());
        app.world_mut().write_message(Restored);
        app.update();
        let work = &app.world().resource::<Yard>().farm.work;
        assert_eq!((work.count, work.again[2]), ([3, 0, 1, 0, 2], 41.5));
    }
}
