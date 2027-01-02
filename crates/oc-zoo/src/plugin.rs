//! Joins the rules to the game: tells the zoo who is near and what is loud, passes on what happens, moves its people and draws the
//! animals. While the player is far away it does nothing at all.

use crate::{
    batch::{Batch, Eye, Shapes},
    build, flat,
    kind::Kind,
    layout::{GATE, away},
    lift,
    people::{Does, Fate, Folk, Job},
    tasks::{Kept, Tasks},
    wants::*,
    zoo::Zoo,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use oc_city::collide::{Obb, World as Solids};
use oc_contract::*;

/// The owner of the people who work here or look at animals, and the key of what is saved.
const US: &str = "zoo";
/// Whom we release to it walks on in the crowd.
const CROWD: &str = "people";
const SEED: u64 = 0x0A17_2A00;
/// Farther away than this there is no zoo, only its walls.
const FAR: f32 = 250.0;
/// Vehicles farther from the camera than this mean nothing.
const CARS_NEAR: f32 = 70.0;
/// What a shot or a blast scares.
const LOUD: f32 = 60.0;
/// A hurt player keeps at least this much.
const LEFT: f32 = 10.0;
/// Prompts: what one can do, and what there is to read, which takes no key and so gives way to everything that does.
const RANK: u8 = 8;
const BOARD_RANK: u8 = 0;
/// Whom the wide gate lets through at any time, on foot and at the wheel, and how near they have to be to it.
const CALLED: [&str; 2] = ["police", "rescue"];
const CALLED_NEAR: (f32, f32) = (14.0, 24.0);
/// What is higher up does not drive past the animals but flies over them.
const FLIES: f32 = 3.0;
/// So many frames may pass before somebody we asked for is there.
const COMES: u32 = 40;
/// Animals so near are drawn anew in every frame, others in every third.
const CLOSE: f32 = 45.0;
/// Animals farther away are nothing for a camera.
const IN_PICTURE: f32 = 70.0;

// The vertex format of core's material, by the same ids.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
/// Takes the baked shadow of the ground.
/// The material tag of every animal's picture: the street's tortoise is drawn with it too.
pub const TAG: u32 = 0x1000_0000 | 0xffffff;

pub struct ZooPlugin;
impl Plugin for ZooPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bulk>().init_resource::<Sights>().init_resource::<Grounds>();
        app.add_message::<Snapped>().add_message::<OnAir>().add_message::<OpenGates>();
        app.add_systems(Startup, make_mesh);
        let there = resource_exists::<Town>;
        // A mission may end and a game may be loaded while the game stands still.
        app.add_systems(Update, (missions, saves).before(Phase::Think));
        app.add_systems(Update, think.in_set(Phase::Think).run_if(there));
        app.add_systems(Update, key.in_set(Phase::React).run_if(there));
        app.add_systems(Update, show.in_set(Phase::Show).run_if(there));
    }
}

/// Somebody of ours in the game.
struct Actor {
    id: u32,
    entity: Entity,
    /// Frames since we asked for them.
    age: u32,
}

/// The zoo as the game has it.
#[derive(Resource, Default)]
pub struct Grounds {
    /// `None` until the player comes near for the first time.
    pub zoo: Option<Zoo>,
    /// What stands there for good, for animals that got out.
    solids: Option<Solids>,
    /// The player is near.
    pub awake: bool,
    folk: Vec<Actor>,
    cars: Vec<Car>,
    news: Vec<News>,
    hero: Option<Hero>,
    /// Our own marks on the map.
    marks: Vec<String>,
    swings: bool,
    mission: bool,
    /// What was loaded, until there is a zoo.
    kept: Kept,
    /// Counts frames.
    frame: u32,
}

fn missions(mut started: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>, mut grounds: ResMut<Grounds>) {
    let (over, new) = (ended.read().count() > 0, started.read().count() > 0);
    if over || new {
        grounds.mission = new;
    }
}

/// What of it matters after today, or later today.
fn part(k: &Kept, today: u32) -> Option<serde_json::Value> {
    let mut all = serde_json::Map::new();
    if k.season {
        all.insert("season".into(), true.into());
    } else if k.card != 0 {
        all.insert("card".into(), k.card.into());
    }
    for (name, day) in [("ticket", k.ticket), ("barred", k.barred), ("event", k.fled)] {
        if day == Some(today) {
            all.insert(name.into(), today.into());
        }
    }
    (!all.is_empty()).then(|| all.into())
}
fn read(part: &serde_json::Value) -> Kept {
    let number = |name: &str| part.get(name)?.as_u64().and_then(|n| u32::try_from(n).ok());
    Kept {
        season: part.get("season").and_then(|s| s.as_bool()).unwrap_or(false),
        card: number("card").unwrap_or(0),
        ticket: number("ticket"),
        barred: number("barred"),
        fled: number("event"),
    }
}

/// The tickets, the photo card, and the days on which something happened.
fn saves(
    clock: Res<Clock>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut parts: ResMut<SaveParts>,
    mut grounds: ResMut<Grounds>,
) {
    if saving.read().count() > 0 {
        let kept = grounds.zoo.as_ref().map_or(grounds.kept, |z| z.tasks.kept());
        match part(&kept, clock.day) {
            Some(part) => _ = parts.0.insert(US.into(), part),
            None => _ = parts.0.remove(US),
        }
    }
    if restored.read().count() > 0 {
        let kept = parts.0.get(US).map(read).unwrap_or_default();
        grounds.kept = kept;
        if let Some(zoo) = &mut grounds.zoo {
            // Another game: nothing of this one is told or paid. The people stay where they are.
            zoo.fauna.forget();
            zoo.tasks = Tasks::with(kept);
        }
    }
}

type PersonRow = (
    Entity,
    &'static Body,
    &'static mut Act,
    Option<&'static mut Walk>,
    Option<&'static Pastime>,
    &'static Owner,
    Has<Player>,
    Has<Dead>,
    Has<Seated>,
);

#[derive(SystemParam)]
struct Around<'w, 's> {
    people: Query<'w, 's, PersonRow, With<Person>>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle, &'static Owner, Option<&'static OffRoad>), Without<Person>>,
    health: Query<'w, 's, &'static mut Health, With<Player>>,
    alarms: MessageReader<'w, 's, Alarm>,
    shots: MessageReader<'w, 's, Fired>,
    snaps: MessageReader<'w, 's, Snapped>,
    orders: MessageReader<'w, 's, OpenGates>,
}
impl Around<'_, '_> {
    fn forget(&mut self) {
        self.alarms.clear();
        self.shots.clear();
        self.snaps.clear();
        self.orders.clear();
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    sounds: MessageWriter<'w, PlaySound>,
    effects: MessageWriter<'w, Effect>,
    notices: MessageWriter<'w, Notice>,
    says: MessageWriter<'w, Say>,
    hurts: MessageWriter<'w, Hurt>,
    pays: MessageWriter<'w, Pay>,
    moves: MessageWriter<'w, Teleport>,
    make: MessageWriter<'w, MakePerson>,
    release: MessageWriter<'w, Release>,
    radio: MessageWriter<'w, OnAir>,
}

/// Something one rides: neither has it wheels, nor does it swim or fly.
fn is_mount(off: Option<&OffRoad>) -> bool {
    off.is_some_and(|o| *o != OffRoad::Boat && *o != OffRoad::Aircraft)
}

/// The same time for the rules and the picture.
fn time(clock: &Clock) -> f32 {
    (clock.seconds % 3600.0) as f32
}

fn think(
    mut commands: Commands,
    (clock, view, pressed, wallet): (Res<Clock>, Res<View>, Res<Pressed>, Res<Wallet>),
    (weather, wanted, town): (Option<Res<Weather>>, Option<Res<Wanted>>, Option<Res<Town>>),
    mut grounds: ResMut<Grounds>,
    (mut prompt, mut blips, mut sights): (ResMut<Prompt>, ResMut<Blips>, ResMut<Sights>),
    mut near: Around,
    mut out: Out,
) {
    let g = &mut *grounds;
    if !blips.0.contains_key("zoo/gate") {
        blips.0.insert("zoo/gate".into(), Blip { at: lift(GATE, 0.0), icon: BlipIcon::Shop, far: false });
    }
    let me = near.people.iter().find(|p| p.6).map(|p| (p.0, *p.1, *p.2, p.7, p.8));
    let at = me.map_or(flat(view.eye), |m| flat(m.1.at));
    if away(at) > FAR {
        near.forget();
        if std::mem::take(&mut g.awake) {
            sleep(g, &mut commands, &near.people, &mut blips);
            sights.0.clear();
            tell(&mut g.news, me.map(|m| m.0), &mut near.health, &mut out);
        }
        return;
    }
    g.awake = true;
    g.frame = g.frame.wrapping_add(1);
    let solids = g.solids.get_or_insert_with(|| Solids::from_boxes(build::solids().collect()));
    let kept = g.kept;
    let zoo = g.zoo.get_or_insert_with(|| {
        let mut zoo = Zoo::new(SEED);
        zoo.tasks = Tasks::with(kept);
        zoo
    });

    // Who is near.
    let health = near.health.single().ok();
    let mine = me.filter(|m| m.4).and_then(|m| near.cars.iter().find(|c| c.1.seats.contains(&Some(m.0))));
    let mount = mine.filter(|c| is_mount(c.3));
    g.hero = me.filter(|m| !m.3).map(|(_, body, act, _, seated)| {
        let held = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::GetIn | Act::GetOut);
        Hero {
            // In the saddle one is as high as the horse stands.
            at: mount.map_or(body.at, |c| body.at.with_y(c.0.at.y)),
            velocity: body.velocity,
            yaw: body.yaw,
            on_foot: !seated || mount.is_some(),
            seated,
            bucket: zoo.tasks.bucket(),
            busy: held || g.mission || pressed.focus != Focus::Game,
            hunted: wanted.is_some_and(|w| w.stars > 0),
            cash: wallet.cash,
            funds: wallet.funds(),
            spare: health.map_or(0.0, |h| (h.now - LEFT).max(0.0)),
            whole: health.is_some_and(|h| h.now >= h.full),
        }
    });
    g.cars.clear();
    let mut rams = Vec::new();
    let gate = |at: Vec3, far: f32| flat(at).distance_squared(GATE) < far * far;
    let mut called =
        near.people.iter().any(|p| gate(p.1.at, CALLED_NEAR.0) && CALLED.contains(&p.5.0) && !p.6 && !p.7 && !p.8 && *p.2 != Act::Limp);
    for (body, car, owner, _) in near.cars.iter().filter(|c| c.0.at.y < FLIES && !is_mount(c.3)) {
        let mine = me.is_some_and(|m| car.seats[0] == Some(m.0));
        called |= gate(body.at, CALLED_NEAR.1) && CALLED.contains(&owner.0) && car.seats[0].is_some() && !mine;
        if flat(body.at).distance_squared(flat(view.eye)) > CARS_NEAR * CARS_NEAR {
            continue;
        }
        let speed = flat(body.velocity);
        g.cars.push(Car { at: flat(body.at), speed, half: body.half.z, mine });
        if speed.length_squared() > 16.0 && body.at.y < 2.0 {
            rams.push((flat(body.at), speed, body.half, mine));
        }
    }
    let s = Senses {
        hour: clock.hour,
        day: clock.day,
        rain: weather.map_or(0.0, |w| w.rain),
        time: time(&clock),
        hero: g.hero,
        look: flat(view.forward).normalize_or_zero(),
        cars: &g.cars,
        called,
        solids,
    };
    let news = &mut g.news;

    // What happened since the last frame.
    for a in near.alarms.read() {
        match a.kind {
            AlarmKind::Gunshot | AlarmKind::Blast => zoo.bang(flat(a.at), a.reach.min(LOUD)),
            AlarmKind::Fight => zoo.folks.bang(flat(a.at), a.reach.min(12.0)),
            AlarmKind::Horn => zoo.fauna.horn(flat(a.at), a.by.is_some() && a.by == me.map(|m| m.0)),
            _ => {}
        }
    }
    // The player's own horn is only a sound to everybody else.
    if let Some((m, car)) = me.zip(mine)
        && car.1.horn
        && car.1.seats[0] == Some(m.0)
    {
        zoo.fauna.horn(flat(car.0.at), true);
    }
    for f in near.shots.read() {
        zoo.shot(f.from, f.to, me.is_some_and(|m| m.0 == f.by), &s, news);
    }
    for (at, speed, half, by) in rams {
        zoo.rams(at, speed, half, by, &s, news);
    }
    let swings = me.is_some_and(|m| matches!(m.2, Act::Punch(_) | Act::Swing(_)) && !m.4);
    if let Some(h) = g.hero.filter(|_| swings && !g.swings) {
        zoo.blow(&h, &s, news);
    }
    g.swings = swings;
    let walls: &Solids = match &town {
        Some(town) => &town.solids,
        None => s.solids,
    };
    for shot in near.snaps.read() {
        zoo.snapped(shot, walls, &s, news);
    }
    if near.orders.read().count() > 0 {
        zoo.lets_out(clock.day, news);
    }

    // Where our people are.
    for b in &mut g.folk {
        b.age += 1;
        match near.people.get(b.entity) {
            Ok(p) if p.5.0 == US => {
                let calm = matches!(*p.2, Act::Move | Act::Talk | Act::Sit | Act::Cower);
                zoo.folks.seen(b.id, Some((flat(p.1.at), p.1.yaw, calm && !p.7 && !p.8)));
            }
            // Somebody else has them now.
            Ok(_) => zoo.folks.seen(b.id, None),
            Err(_) if b.age > COMES => zoo.folks.seen(b.id, None),
            Err(_) => {}
        }
    }

    zoo.think(&s, clock.dt, news);

    // What they do.
    for f in &zoo.folks.list {
        let Some(b) = g.folk.iter().find(|b| b.id == f.id) else {
            if f.fate == Fate::Here {
                let entity = commands.spawn(dress(f.job, f.seed)).id();
                let role = if matches!(f.job, Job::Tickets | Job::Cafe) { Role::Shopkeeper } else { Role::Civilian };
                out.make.write(MakePerson { entity, owner: US, role, seed: f.seed, at: lift(f.at, 0.0), yaw: f.yaw });
                g.folk.push(Actor { id: f.id, entity, age: 0 });
            }
            continue;
        };
        match f.fate {
            Fate::Here if f.up => obey(f, s.rain, b.entity, &mut near.people, &mut commands),
            Fate::Here => {}
            Fate::Leaves => {
                commands.entity(b.entity).try_remove::<Pastime>();
                out.release.write(Release { entity: b.entity, to: CROWD });
            }
            Fate::Gone => remove(&mut commands, &near.people, b.entity),
        }
    }
    zoo.folks.list.retain(|f| f.fate == Fate::Here);
    g.folk.retain(|b| zoo.folks.list.iter().any(|f| f.id == b.id));

    // On the map.
    let old = std::mem::take(&mut g.marks);
    for (name, at) in zoo.marks() {
        blips.0.insert(name.clone(), Blip { at: lift(at, 0.0), icon: BlipIcon::Goal, far: true });
        g.marks.push(name);
    }
    old.iter().filter(|n| !g.marks.contains(n)).for_each(|n| _ = blips.0.remove(n));

    // For a camera: what can be in a picture. Twice a second is often enough.
    if g.frame % 30 == 1 {
        let seen = zoo.fauna.list.iter().filter(|b| b.look.at.distance_squared(view.eye) < IN_PICTURE * IN_PICTURE);
        sights.0 = seen.map(|b| (b.kind().one().to_string(), b.look.at + Vec3::Y * b.kind().build().back * 0.6)).collect();
    }

    if let Some((_, text)) = &zoo.offer {
        prompt.offer(RANK, text.clone());
    } else if let Some(text) = zoo.reads {
        prompt.offer(BOARD_RANK, text);
    }
    tell(&mut g.news, me.map(|m| m.0), &mut near.health, &mut out);
}

/// Passes on what happened.
fn tell(news: &mut Vec<News>, me: Option<Entity>, health: &mut Query<&mut Health, With<Player>>, out: &mut Out) {
    for news in news.drain(..) {
        match news {
            News::Sound { name, at, volume, pitch } => {
                out.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
            }
            News::Splash { at, size } => _ = out.effects.write(Effect { kind: Fx::Splash, at, way: Vec3::Y, size }),
            News::Dust { at, size } => _ = out.effects.write(Effect { kind: Fx::Dust, at, way: Vec3::Y, size }),
            News::Tell(text) => _ = out.notices.write(Notice { text, big: false, answer: false }),
            News::Reply(text) => _ = out.notices.write(Notice { text, big: false, answer: true }),
            News::Big(text) => _ = out.notices.write(Notice { text, big: true, answer: false }),
            News::Say { who, text } => _ = out.says.write(Say { who: who.into(), text, seconds: 4.5, kind: Spoken::Street }),
            News::Pay { amount, why } => _ = out.pays.write(Pay { amount, why: why.into() }),
            News::Radio(text) => _ = out.radio.write(OnAir(text)),
            News::Knock { at, push, harm, .. } => {
                if let Some(who) = me {
                    // Whoever is at the end of their strength falls all the same.
                    out.hurts.write(Hurt { who, by: None, amount: harm.max(0.1), how: Harm::Blunt, at, push });
                }
            }
            News::Lead(to, yaw) => {
                if let Some(who) = me {
                    out.moves.write(Teleport { who, at: lift(to, 0.0), yaw });
                }
            }
            News::Heal(much) => {
                if let Ok(mut h) = health.single_mut() {
                    h.now = (h.now + much).min(h.full.max(h.now));
                }
            }
            // The zoo's own business.
            News::Stole | News::Returned | News::Home(..) => {}
        }
    }
}

/// Nobody is near any more: our people go, the marks go, and whatever the player was doing here is over.
fn sleep(g: &mut Grounds, commands: &mut Commands, people: &Query<PersonRow, With<Person>>, blips: &mut Blips) {
    for b in g.folk.drain(..) {
        remove(commands, people, b.entity);
    }
    for n in g.marks.drain(..) {
        blips.0.remove(&n);
    }
    // What nobody has heard yet is of no use now; that it is over is.
    g.news.clear();
    if let Some(zoo) = &mut g.zoo {
        zoo.leave(&mut g.news);
    }
    (g.hero, g.swings) = (None, false);
}

/// Takes one of ours away; whoever belongs to somebody else by now is left alone.
fn remove(commands: &mut Commands, people: &Query<PersonRow, With<Person>>, entity: Entity) {
    let theirs = people.get(entity).is_ok_and(|p| p.5.0 != US);
    if !theirs && let Ok(mut e) = commands.get_entity(entity) {
        e.try_despawn();
    }
}

fn dress(job: Job, seed: u32) -> Dress {
    let (top, legs, hat) = match job {
        // Visitors wear their own things: a few summer colours.
        Job::Visitor => {
            let tops = [0xd86a4a, 0x4a8ac0, 0xe2c25a, 0x7aa86a, 0xe8e2d2, 0x9a6ab0];
            let legs = [0x4a5668, 0xb09a72, 0x3a3e46, 0x7a6a58];
            (tops[seed as usize % 6], legs[seed as usize / 7 % 4], seed.is_multiple_of(3).then_some(0xe6d8b0))
        }
        Job::Tickets => (0xa8483a, 0x3e4248, None),
        Job::Cafe => (0xe8e2d2, 0x3e4248, Some(0xb8402e)),
        Job::Head | Job::Feeder => (0x5c7442, 0x6b5a40, Some(0x4a5c34)),
        Job::Night => (0x4a4238, 0x35322c, Some(0x4a4238)),
    };
    Dress { top, legs, hat }
}

/// Tells a body of ours what to do.
fn obey(f: &Folk, rain: f32, entity: Entity, people: &mut Query<PersonRow, With<Person>>, commands: &mut Commands) {
    let Ok((_, _, mut act, walk, pastime, owner, ..)) = people.get_mut(entity) else { return };
    if owner.0 != US {
        return;
    }
    let o = f.order;
    if let Some(mut walk) = walk {
        *walk = Walk { way: o.way, speed: o.speed, face: o.face, jump: false };
    }
    let want = match o.does {
        Does::Stand | Does::Film => Act::Move,
        Does::Talk => Act::Talk,
        Does::Sit => Act::Sit,
        Does::Cower => Act::Cower,
    };
    // A fall or a fight is not ours to end.
    if matches!(*act, Act::Move | Act::Talk | Act::Sit | Act::Cower) && *act != want {
        *act = want;
    }
    let with = match o.does {
        Does::Film => Some(Pastime::Film { both: f.seed.is_multiple_of(2) }),
        Does::Sit => Some(Pastime::Meal { table: true }),
        Does::Cower => None,
        // Keepers do not mind the rain.
        _ => (rain > 0.35 && f.job == Job::Visitor).then_some(Pastime::Umbrella { colour: (f.seed % 4) as u8 }),
    };
    if with != pastime.copied() {
        match with {
            Some(p) => _ = commands.entity(entity).try_insert(p),
            None => _ = commands.entity(entity).try_remove::<Pastime>(),
        }
    }
}

/// The key does what the prompt says, if that is still ours.
fn key(
    (pressed, prompt, clock): (Res<Pressed>, Res<Prompt>, Res<Clock>),
    mut grounds: ResMut<Grounds>,
    mut health: Query<&mut Health, With<Player>>,
    mut out: Out,
) {
    if !grounds.awake || pressed.focus != Focus::Game || !pressed.now(Action::Interact) {
        return;
    }
    let g = &mut *grounds;
    let (Some(zoo), Some(solids)) = (&mut g.zoo, &g.solids) else { return };
    if zoo.offer.as_ref().is_none_or(|o| o.1 != prompt.text) {
        return;
    }
    let s = Senses {
        hour: clock.hour,
        day: clock.day,
        rain: 0.0,
        time: time(&clock),
        hero: g.hero,
        look: Vec2::ZERO,
        cars: &[],
        called: false,
        solids,
    };
    zoo.does(&s, &mut g.news);
    // The player is not needed: nothing here pushes or moves them.
    tell(&mut g.news, None, &mut health, &mut out);
}

// ---- the picture --------------------------------------------------------------------------------------------------------

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
    commands.spawn((ZooMesh, mesh, MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible));
}

/// The picture of a batch as one mesh.
pub fn mesh_of(mut b: Batch) -> Mesh {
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
struct Shown {
    shapes: Option<Shapes>,
    /// Vertices of the last picture.
    room: usize,
    /// How the camera looked then.
    forward: Vec3,
}

fn show(
    (view, clock, grounds): (Res<View>, Res<Clock>, Res<Grounds>),
    mut bulk: ResMut<Bulk>,
    mut meshes: ResMut<Assets<Mesh>>,
    (drawn_on, player): (Query<&Mesh3d, With<ZooMesh>>, Query<&Body, With<Player>>),
    mut kept: Local<Shown>,
) {
    let kept = &mut *kept;
    let zoo = grounds.zoo.as_ref().filter(|_| grounds.awake);
    let Some(zoo) = zoo else {
        if !bulk.0.is_empty() {
            bulk.0.clear();
        }
        if std::mem::take(&mut kept.room) > 0
            && let Ok(on) = drawn_on.single()
        {
            _ = meshes.insert(&on.0, mesh_of(Batch::default()));
        }
        return;
    };
    let hero = player.single().ok().and_then(|b| grounds.hero.map(|h| Hero { at: b.at, yaw: b.yaw, ..h }));
    let solid = zoo.solids(hero.map_or(flat(view.eye), |h| flat(h.at)));
    let moved = |a: &(u32, Obb), b: &(u32, Obb)| {
        a.0 != b.0 || a.1.centre.distance_squared(b.1.centre) > 0.0025 || a.1.axes.z_axis.dot(b.1.axes.z_axis) < 0.999
    };
    if solid.len() != bulk.0.len() || solid.iter().zip(&bulk.0).any(|(a, b)| moved(a, b)) {
        bulk.0 = solid;
    }

    // From afar every third frame is enough, unless the camera turns.
    let close = zoo.fauna.list.iter().any(|b| b.look.at.distance_squared(view.eye) < CLOSE * CLOSE);
    let turns = kept.forward.distance_squared(view.forward) > 1e-4;
    if !close && !turns && !grounds.frame.is_multiple_of(3) {
        return;
    }
    kept.forward = view.forward;
    let shapes = kept.shapes.get_or_insert_with(Shapes::default);
    let eye = Eye { at: view.eye, forward: view.forward, time: time(&clock) };
    let mut batch = Batch::with_room(kept.room);
    zoo.draw(shapes, &eye, hero.as_ref(), &mut batch);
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

/// The names our animals have for a camera.
pub fn is_ours(name: &str) -> bool {
    Kind::ALL.iter().any(|k| k.one() == name)
}

#[cfg(test)]
#[path = "plugin_tests.rs"]
mod tests;
