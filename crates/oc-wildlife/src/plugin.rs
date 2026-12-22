//! Joins the rules to the game: tells the animals who is near and what is loud, passes on what they do, and draws them.

use crate::{
    batch::{Batch, Eye, Shapes},
    bugs::Air,
    creature::{Kind, ahead, flat, lift},
    life::{Life, Near, spare, weak},
    places::Places,
    rounds::Album,
    station::{self, Station},
    wants::{
        Backs, Brake, Bulk, Bump, Din, Folk, Hero, Hunted, InWater, Mover, News, Offer, Ranger, Senses, Swell, Told, Who, WildlifeMesh,
    },
    wild::LEVELS,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on},
};
use oc_city::{
    collide::{LAKE, QUAY, World as Solids},
    graph::read_anchors,
};
use oc_contract::*;

/// The owner of the ranger and the others, and our part of the save.
const US: &str = "wildlife";
/// Whom we release to it walks on in the crowd.
const CROWD: &str = "people";
const SEED: u64 = 0x0B0A_4B0A;
/// People and vehicles farther from the camera than this mean nothing to any animal.
const PEOPLE_NEAR: f32 = 95.0;
const CARS_NEAR: f32 = 150.0;
/// Noises and shots farther away are not passed on.
const HEARD: f32 = 320.0;
/// Horns and sirens go on and on; animals start at the first one only.
const AGAIN: f64 = 1.5;
/// Frames between two looks at the city's solids without the animals' own backs.
const FRESH: u32 = 16;
/// Frames between two looks at everybody and every car: some two hundred of them, all over the memory. Meanwhile each goes on as it
/// went. The player is looked at in every frame, and everybody when the camera is suddenly somewhere else, so many metres away.
const LOOKS: u32 = 4;
const ELSEWHERE: f32 = 10.0;
/// Frames of play in a new city until its rooms, fences and houses are solid too, and until the animals are there.
const BUILT: u32 = 4;
const COME: u32 = 15;
/// How far a fist or a bat reaches, and how wide it hits.
const ARM: f32 = 0.9;
const BLOW: f32 = 0.95;
/// Somebody of ours who is dead is taken away when the camera is so far off.
const OUT_OF_SIGHT: f32 = 90.0;
/// No animal is farther from the camera than this: loose things beyond it need not be looked through.
const BEYOND: f32 = 260.0;

// The vertex format of core's material, by the same ids.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
/// Takes the baked shadow of the ground.
const TAG: u32 = 0x1000_0000 | 0xffffff;

pub struct WildlifePlugin;
impl Plugin for WildlifePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Swell>().init_resource::<InWater>().init_resource::<Bulk>().init_resource::<Backs>();
        app.init_resource::<Season>().init_resource::<Hunt>().init_resource::<Drawn>();
        app.add_message::<Quarry>().add_message::<DeadGame>().add_message::<Trod>();
        app.init_resource::<Wildlife>().add_message::<Brake>().add_message::<Bump>().add_systems(Startup, make_mesh);
        let there = resource_exists::<Town>;
        // The title and the pause stop `Think`; saves and missions come then, too.
        app.add_systems(Update, (look_up.run_if(there), turns, saves).chain().before(Phase::Think));
        app.add_systems(Update, (settle, think).chain().in_set(Phase::Think).run_if(there));
        app.add_systems(Update, press.in_set(Phase::React).run_if(there));
        app.add_systems(Update, (carcasses, firm, show, hand_over).chain().in_set(Phase::Show).run_if(there));
    }
}

/// Somebody of ours, and where they wait.
#[derive(Clone, Copy)]
struct One {
    who: Who,
    entity: Entity,
    post: Vec3,
    yaw: f32,
}

#[derive(Resource, Default)]
pub struct Wildlife {
    /// `None` in the first moments in a city.
    pub life: Option<Life>,
    /// Frames of play since the city is new, until the animals are there.
    new: Option<u32>,
    /// Is being made, away from the game's own thread.
    coming: Option<Task<Life>>,
    /// The album of a save that was read before the animals were there.
    album: Option<Album>,
    folk: Vec<One>,
    /// Dead, and still in sight.
    left: Vec<Entity>,
    /// The player on foot is the last of them.
    movers: Vec<Mover>,
    /// Frames until the next look at them, and where the camera was at the last one.
    looks: u32,
    looked: Vec3,
    /// The marks on the map as they were left.
    marks: [(&'static str, Option<Vec3>); 2],
    told: Told,
    /// The city without our own backs, and how old it is in frames.
    walls: Solids,
    age: u32,
    /// What the prompt offers now, and to whom.
    offered: Option<(Offer, Hero)>,
    /// When a horn or a siren was last heard.
    honked: f64,
    swings: bool,
    /// The player is on a mission.
    mission: bool,
    /// Too cold for insects.
    cold: bool,
    hunt: Hunted,
}

/// Begins anew in another city.
fn look_up(town: Res<Town>, mut wild: ResMut<Wildlife>) {
    if !town.is_changed() {
        return;
    }
    let old = std::mem::take(&mut *wild);
    let album = old.life.as_ref().map(|l| l.round.album).or(old.album);
    let mut told = old.told;
    // Whoever waited for something in the old city need not any more.
    told.0.clear();
    told.0.extend(old.folk.iter().map(|o| News::Go(o.who)));
    *wild = Wildlife { new: Some(0), album, folk: old.folk, left: old.left, told, mission: old.mission, hunt: old.hunt, ..default() };
}

/// Finds the places once for each city, beside the game, as soon as everything in it stands: the others put up their rooms, houses
/// and fences in its first frames. The animals come at a set frame: how fast the computer is must not decide who is seen where.
fn settle(town: Res<Town>, mut wild: ResMut<Wildlife>) {
    let Some(frames) = wild.new.map(|n| n + 1) else { return };
    wild.new = (frames < COME).then_some(frames);
    if frames == BUILT {
        let (city, solids, folder) = (town.city.clone(), town.solids.clone(), town.folder.clone());
        let work = async move {
            // Without the list of places in the city there are no shops to visit, and all the rest.
            let anchors = read_anchors(&folder).unwrap_or_default();
            Life::new(SEED, Places::find(&city, &solids, &anchors), station::stands(&solids))
        };
        wild.coming = Some(AsyncComputeTaskPool::get().spawn(work));
    }
    if frames == COME
        && let Some(work) = wild.coming.take()
    {
        let mut life = block_on(work);
        life.round.album = wild.album.take().unwrap_or_default();
        wild.life = Some(life);
        wild.age = 0;
    }
}

/// Also while the game stands still: a mission may end in the menu, when another game is loaded.
fn turns(
    (mut started, mut ended): (MessageReader<MissionStarted>, MessageReader<MissionEnded>),
    mut setbacks: MessageReader<Setback>,
    mut wild: ResMut<Wildlife>,
) {
    let (over, new) = (ended.read().count() > 0, started.read().count() > 0);
    let wild = &mut *wild;
    if over || new {
        wild.mission = new;
    }
    if (new || setbacks.read().count() > 0)
        && let Some(life) = &mut wild.life
    {
        life.jobs.cancel(&mut wild.told);
    }
}

fn saves(
    mut wild: ResMut<Wildlife>,
    mut parts: ResMut<SaveParts>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
) {
    let wild = wild.bypass_change_detection();
    if saving.read().count() > 0 {
        let a = wild.life.as_ref().map(|l| l.round.album).or(wild.album).unwrap_or_default();
        parts.0.insert(US.into(), serde_json::json!({ "lent": a.lent, "roll": a.roll, "paid": a.paid, "full": a.full }));
    }
    if restored.read().count() > 0 {
        let album = parts.0.get(US).map_or_else(Album::default, read);
        if let Some(life) = &mut wild.life {
            life.jobs.cancel(&mut wild.told);
            life.round.load(album, &mut wild.told);
        } else {
            wild.album = Some(album);
        }
    }
}

/// Whatever is missing in a save, or makes no sense, is as in a new game.
fn read(part: &serde_json::Value) -> Album {
    let is = |key: &str| part[key].as_bool().unwrap_or(false);
    let bits = |key: &str| part[key].as_u64().unwrap_or(0) as u16 & 0xfff;
    Album { lent: is("lent"), roll: bits("roll"), paid: bits("paid"), full: is("full") }
}

type PersonRow = (Entity, &'static Body, &'static Act, &'static Owner, Has<Player>, Has<Dead>, Has<Seated>);

#[derive(SystemParam)]
struct Around<'w, 's> {
    player: Query<'w, 's, (Entity, &'static Body, &'static Act, Has<Seated>), (With<Player>, With<Person>, Without<Dead>)>,
    people: Query<'w, 's, PersonRow, With<Person>>,
    cars: Query<'w, 's, (Entity, &'static Body, &'static Vehicle)>,
    alarms: MessageReader<'w, 's, Alarm>,
    shots: MessageReader<'w, 's, Fired>,
    health: Query<'w, 's, &'static Health>,
    walks: Query<'w, 's, &'static mut Walk>,
}

#[derive(SystemParam)]
struct Out<'w> {
    sounds: MessageWriter<'w, PlaySound>,
    effects: MessageWriter<'w, Effect>,
    notices: MessageWriter<'w, Notice>,
    says: MessageWriter<'w, Say>,
    hurts: MessageWriter<'w, Hurt>,
    pays: MessageWriter<'w, Pay>,
    make: MessageWriter<'w, MakePerson>,
    release: MessageWriter<'w, Release>,
    brakes: MessageWriter<'w, Brake>,
    bumps: MessageWriter<'w, Bump>,
    blips: ResMut<'w, Blips>,
    prompt: ResMut<'w, Prompt>,
    quarry: MessageWriter<'w, Quarry>,
    trod: MessageWriter<'w, Trod>,
}

/// The contract's words about the hunt in ours.
fn hunted(season: &Season, hunt: &Hunt) -> Hunted {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let lures = hunt.lures.iter().flat_map(|l| l.kinds.iter().filter_map(move |k| Some((Kind::of(k)?, flat(l.at), l.reach))));
    Hunted {
        open: season.0.iter().filter_map(|k| Kind::of(k)).collect(),
        scent: hunt.scent,
        shown: hunt.shown,
        lures: lures.collect(),
        special: hunt.special.iter().filter_map(|s| Some((Kind::of(s.kind)?, s.id, s.scale, flat(s.at)))).collect(),
    }
}

/// Dead game goes where the hunt has it, after everybody and every car has moved.
fn carcasses(mut wild: ResMut<Wildlife>, mut hauls: MessageReader<DeadGame>, mut quarry: MessageReader<Quarry>) {
    if hauls.is_empty() && quarry.is_empty() {
        return;
    }
    let Some(life) = &mut wild.life else { return };
    for h in hauls.read().filter(|h| Kind::of(h.kind).is_some()) {
        life.wild.haul(h.id, h.at, h.yaw, h.hidden);
    }
    for q in quarry.read().filter(|q| q.state == Bag::Taken && Kind::of(q.kind).is_some()) {
        life.wild.take(q.id);
    }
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

/// Without the game's own water it is flat.
fn still(p: Vec2) -> f32 {
    if ((p - LAKE.0) / LAKE.1).length() < 1.0 {
        -0.25
    } else if p.x > QUAY + 1.0 || p.y < -690.0 {
        -2.0
    } else {
        -100.0
    }
}

fn think(
    mut commands: Commands,
    (town, clock, view, pressed): (Res<Town>, Res<Clock>, Res<View>, Res<Pressed>),
    (weather, swell, wet, wanted, backs): (Option<Res<Weather>>, Res<Swell>, Res<InWater>, Option<Res<Wanted>>, Res<Backs>),
    (season, hunt, plenty): (Res<Season>, Res<Hunt>, Option<Res<Plenty>>),
    mut wild: ResMut<Wildlife>,
    mut near: Around,
    mut out: Out,
) {
    let wild = &mut *wild;
    let (Some(life), told) = (&mut wild.life, &mut wild.told) else {
        near.alarms.clear();
        near.shots.clear();
        return;
    };
    let elsewhere = wild.looked.distance_squared(view.eye) > ELSEWHERE * ELSEWHERE;
    // An animal must not stumble over itself.
    if wild.age == 0 || elsewhere {
        wild.age = FRESH;
        wild.walls = (*town.solids).clone();
        wild.walls.forget_beyond(flat(view.eye), BEYOND);
        backs.0.iter().for_each(|key| wild.walls.remove(*key));
    }
    wild.age -= 1;

    if season.is_changed() || hunt.is_changed() {
        wild.hunt = hunted(&season, &hunt);
    }

    // Who is near.
    let movers = &mut wild.movers;
    let (mut hero, mut me, mut blow) = (None, None, None);
    let eye = flat(view.eye);
    let mission = wild.mission || wanted.is_some_and(|w| w.stars > 0);
    let player = near.player.single().ok();
    let look = wild.looks == 0 || elsewhere;
    if look {
        (wild.looks, wild.looked) = (LOOKS, view.eye);
        movers.clear();
        for (entity, body, _, _, player, dead, seated) in &near.people {
            if !player && !dead && !seated && flat(body.at).distance_squared(eye) < PEOPLE_NEAR * PEOPLE_NEAR {
                let (at, velocity, yaw) = (body.at, body.velocity, body.yaw);
                movers.push(Mover { id: entity.to_bits(), at, velocity, yaw, ..Mover::default() });
            }
        }
        for (entity, body, car) in &near.cars {
            if flat(body.at).distance_squared(eye) < CARS_NEAR * CARS_NEAR {
                let player = player.is_some_and(|p| car.seats.contains(&Some(p.0)));
                let (at, velocity, yaw) = (body.at, body.velocity, body.yaw);
                movers.push(Mover { id: entity.to_bits(), at, velocity, yaw, half: body.half, player, low: false });
            }
        }
    } else {
        movers.pop_if(|m| m.player && !m.is_vehicle());
        movers.iter_mut().for_each(|m| m.at += m.velocity * clock.dt);
    }
    wild.looks -= 1;
    if let Some((entity, body, act, seated)) = player {
        let low = pressed.is(Action::Crouch);
        let held = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::GetIn | Act::GetOut);
        let busy = held || mission || pressed.focus != Focus::Game;
        let swims = wet.0 && !seated;
        let weak = near.health.get(entity).is_ok_and(|h| weak(h.now));
        let (at, velocity, yaw) = (body.at, body.velocity, body.yaw);
        hero = Some(Hero { at, velocity, yaw, on_foot: !seated, swims, low, busy, weak });
        me = Some(entity);
        // A blow counts once, when the arm goes out.
        let swings = matches!(act, Act::Punch(_) | Act::Swing(_)) && !seated;
        if swings && !wild.swings {
            blow = Some(at + lift(ahead(yaw) * ARM, 0.5));
        }
        wild.swings = swings;
        if !seated && flat(at).distance_squared(eye) < PEOPLE_NEAR * PEOPLE_NEAR {
            movers.push(Mover { id: entity.to_bits(), at, velocity, yaw, half: Vec3::ZERO, player: true, low });
        }
    }

    let water = |p: Vec2| swell.0.as_ref().map_or_else(|| still(p), |s| s(p));
    let air = weather.map_or_else(Weather::default, |w| *w);
    let senses = Senses {
        solids: &wild.walls,
        movers,
        hero,
        eye: view.eye,
        forward: view.forward,
        hour: clock.hour,
        day: clock.day,
        rain: air.rain,
        fog: air.fog,
        wet: air.wet,
        swell: &water,
        hunt: &wild.hunt,
    };

    // What is loud, and what is done to them.
    if let Some(at) = blow {
        life.blow(at, BLOW, &senses, told);
    }
    for a in near.alarms.read().filter(|a| a.at.distance(view.eye) < HEARD) {
        let Some(kind) = din(a.kind) else { continue };
        if matches!(kind, Din::Horn | Din::Siren) {
            if clock.seconds - wild.honked < AGAIN && clock.seconds >= wild.honked {
                continue;
            }
            wild.honked = clock.seconds;
        }
        life.hear(a.at, kind, &senses);
    }
    for f in near.shots.read().filter(|f| f.from.distance(view.eye) < HEARD) {
        life.shot(f.from, f.to, Some(f.by) == me, &senses, told);
    }

    // How our people are.
    life.folk = Folk::default();
    for one in &wild.folk {
        if let Ok((_, body, act, owner, _, false, false)) = near.people.get(one.entity) {
            let hurt = matches!(act, Act::Limp | Act::Flinch | Act::Cower | Act::HandsUp | Act::Cuffed);
            if !hurt && owner.0 == US {
                life.folk.0[one.who as usize] = Some(body.at);
            }
        }
    }
    life.wild.most = plenty.as_deref().copied().unwrap_or_default().of(LEVELS);
    life.advance(&senses, clock.dt, told);
    wild.cold = senses.cold();

    for news in told.0.drain(..) {
        match news {
            News::Sound { name, at, volume, pitch } => {
                out.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
            }
            News::Splash { at, size } => _ = out.effects.write(Effect { kind: Fx::Splash, at, way: Vec3::Y, size }),
            News::Dust { at, size } => _ = out.effects.write(Effect { kind: Fx::Dust, at, way: Vec3::Y, size }),
            News::Tell(text) => _ = out.notices.write(Notice { text, big: false, answer: false }),
            News::Reply(text) => _ = out.notices.write(Notice { text, big: false, answer: true }),
            News::Speak { who, text } => {
                // Whoever only passes by need not be heard.
                let kind = if who == "Passer-by" { Spoken::Street } else { Spoken::Mission };
                out.says.write(Say { who: who.into(), text: text.into(), seconds: 5.0, kind });
            }
            News::Knock { at, amount, push } => {
                let Some(who) = me else { continue };
                let amount = near.health.get(who).map_or(0.0, |h| spare(h.now, amount));
                if amount > 0.0 {
                    out.hurts.write(Hurt { who, by: None, amount, how: Harm::Blunt, at, push });
                }
            }
            News::Brake { car, seconds } => {
                if let Some(car) = Entity::try_from_bits(car) {
                    out.brakes.write(Brake { car, seconds });
                }
            }
            News::Bump { car, change } => {
                if let Some(car) = Entity::try_from_bits(car) {
                    out.bumps.write(Bump { car, change });
                }
            }
            News::Shot { kind, id, size, at, dead } => {
                let state = if dead { Bag::Dead } else { Bag::Hit };
                out.quarry.write(Quarry { kind: kind.name(), id, size, at, by: me, state });
            }
            News::Trod { kind, at, yaw, hurt, age } => _ = out.trod.write(Trod { kind: kind.name(), at, yaw, hurt, age }),
            News::Pay { amount, why } => _ = out.pays.write(Pay { amount, why: why.into() }),
            News::Come { who, seed, at, yaw } => {
                let entity = if who == Who::Ranger { commands.spawn(Ranger).id() } else { commands.spawn_empty().id() };
                // Core counts on a story person being left alone by everybody else.
                out.make.write(MakePerson { entity, owner: US, role: Role::Civilian, seed, at, yaw });
                wild.folk.push(One { who, entity, post: at, yaw });
            }
            News::Go(who) => {
                let goes = |o: &One| o.who == who;
                for one in wild.folk.iter().filter(|o| goes(o)) {
                    let row = near.people.get(one.entity).ok();
                    match row {
                        // Whom somebody else has taken stays with them.
                        Some(p) if p.3.0 != US => {}
                        Some(p) if p.5 => wild.left.push(one.entity),
                        // Nobody sees the ranger go.
                        Some(_) if who != Who::Ranger => _ = out.release.write(Release { entity: one.entity, to: CROWD }),
                        _ => {
                            if let Ok(mut e) = commands.get_entity(one.entity) {
                                e.try_despawn();
                            }
                        }
                    }
                }
                wild.folk.retain(|o| !goes(o));
            }
        }
    }
    wild.left.retain(|e| {
        let Ok(row) = near.people.get(*e) else { return false };
        let away = row.1.at.distance(view.eye) > OUT_OF_SIGHT;
        if away
            && row.3.0 == US
            && let Ok(mut e) = commands.get_entity(*e)
        {
            e.try_despawn();
        }
        !away
    });

    // They wait where they are to wait, and look at whoever comes.
    for one in &wild.folk {
        let Some(at) = life.folk.at(one.who) else { continue };
        if let Ok(mut walk) = near.walks.get_mut(one.entity) {
            let to = flat(one.post - at);
            let away = to.length() > 0.7;
            let face = life.looks(one.who, at, hero).unwrap_or(one.yaw);
            let (way, speed) = if away { (to.normalize(), 1.4) } else { (Vec2::ZERO, 0.0) };
            *walk = Walk { way, speed, face: (!away).then_some(face), jump: false };
        }
    }
    // Somebody else may have wiped the map.
    let marks = life.marks();
    let new = look || marks != wild.marks;
    wild.marks = marks;
    for (key, at) in marks.into_iter().filter(|_| new) {
        let now = out.blips.0.get(key).map(|b| b.at);
        if now == at {
            continue;
        }
        if let Some(at) = at {
            let job = key.ends_with("job");
            let icon = if job { BlipIcon::Goal } else { BlipIcon::Shop };
            out.blips.0.insert(key.into(), Blip { at, icon, far: job });
        } else {
            out.blips.0.remove(key);
        }
    }

    // What was offered is looked at again between two looks at the others, and when the key is pressed. For a picture it takes a
    // ray through the city.
    let again = wild.looks == LOOKS / 2 || wild.offered.is_none() || pressed.now(Action::Interact);
    wild.offered = match hero.filter(Hero::free) {
        Some(hero) if again => life.offer(&senses).map(|offer| (offer, hero)),
        Some(_) => wild.offered,
        None => None,
    };
    if let Some(((rank, text, _), _)) = wild.offered {
        out.prompt.offer(rank, text);
    }
}

/// The key does what the prompt says, if that is still ours.
fn press(pressed: Res<Pressed>, prompt: Res<Prompt>, mut wild: ResMut<Wildlife>) {
    if pressed.focus != Focus::Game || !pressed.now(Action::Interact) {
        return;
    }
    let wild = &mut *wild;
    if let (Some(((_, text, deed), hero)), Some(life)) = (wild.offered.take(), &mut wild.life)
        && prompt.text == text
    {
        life.act(deed, &hero, &wild.walls, &mut wild.told);
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

/// The mesh of what stands still, which is made anew only now and then.
#[derive(Component)]
struct Still;

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut mesh = || {
        let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
        (WildlifeMesh, mesh, MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible)
    };
    commands.spawn(mesh());
    commands.spawn((Still, mesh()));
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
    station: Station,
    /// Vertices of the last picture.
    room: usize,
    /// Where the picture of what stands still was made and what had been put there by then, and whether there is anything in it.
    still: Option<(Vec3, u32)>,
    stands: bool,
    near: Near,
}

/// The new picture of what moves, on its way from [`show`] to [`hand_over`].
#[derive(Resource, Default)]
struct Drawn(Option<Batch>);

/// What of them is solid now.
fn firm(
    (view, wild, filming): (Res<View>, Res<Wildlife>, Option<Res<Filming>>),
    mut bulk: ResMut<Bulk>,
    mut solid: Local<Vec<(u32, oc_city::collide::Obb)>>,
) {
    let Some(life) = &wild.life else {
        if !bulk.0.is_empty() {
            bulk.0.clear();
        }
        return;
    };
    // Few and seldom: the list of solids is only touched when something has moved, and never by the eye of a sequence: whoever
    // stands beside the player stays solid.
    let moved = |a: &(u32, oc_city::collide::Obb), b: &(u32, oc_city::collide::Obb)| {
        a.0 != b.0 || a.1.centre.distance_squared(b.1.centre) > 0.0025 || a.1.axes.z_axis.dot(b.1.axes.z_axis) < 0.999
    };
    if !filming.is_some_and(|f| f.on) {
        solid.clear();
        solid.extend(life.bulk(view.eye, &wild.movers));
        if solid.len() != bulk.0.len() || solid.iter().zip(&bulk.0).any(|(b, a)| moved(a, b)) {
            bulk.0.clone_from(&solid);
        }
    }
}

fn show(
    (view, clock, weather, wild): (Res<View>, Res<Clock>, Option<Res<Weather>>, Res<Wildlife>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: ResMut<Drawn>,
    still_on: Query<&Mesh3d, With<Still>>,
    mut kept: Local<Kept>,
) {
    let kept = &mut *kept;
    let Some(life) = &wild.life else {
        kept.still = None;
        return;
    };

    // What stands still is only made anew when the camera has come some way, or something was put there.
    if !kept.still.is_some_and(|(from, grown)| grown == life.grown && from.distance(view.eye) < station::STRAYS) {
        let mut batch = Batch::default();
        life.still(&kept.station, view.eye, &mut batch);
        let stands = !batch.indices.is_empty();
        if (stands || kept.stands)
            && let Ok(on) = still_on.single()
        {
            _ = meshes.insert(&on.0, mesh_of(batch));
        }
        (kept.stands, kept.still, kept.near) = (stands, Some((view.eye, life.grown)), life.near(view.eye));
    }

    let eye = Eye { at: view.eye, forward: view.forward, time: (clock.seconds % 3600.0) as f32 };
    let sky = weather.map_or_else(Weather::default, |w| *w);
    let air = Air { hour: clock.hour, rain: sky.rain, wind: sky.wind.length() / 14.0, cold: wild.cold };
    let mut batch = Batch { seen_from: Some(view.eye), ..Batch::with_room(kept.room) };
    life.draw(&kept.shapes, &kept.station, &kept.near, &air, &eye, &mut batch);
    let empty = batch.indices.is_empty();
    if empty && kept.room == 0 {
        return;
    }
    // A little more than now, so that the next frame need not grow it.
    kept.room = if empty { 0 } else { batch.positions.len() * 9 / 8 + 64 };
    drawn.0 = Some(batch);
}

/// The renderer gets the new picture. A system by itself, so that the timetable tells it from the drawing.
fn hand_over(mut drawn: ResMut<Drawn>, mut meshes: ResMut<Assets<Mesh>>, on: Query<&Mesh3d, (With<WildlifeMesh>, Without<Still>)>) {
    if let (Some(batch), Ok(on)) = (drawn.0.take(), on.single()) {
        _ = meshes.insert(&on.0, mesh_of(batch));
    }
}

#[cfg(test)]
mod tests;
