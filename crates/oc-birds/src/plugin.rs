//! Joins the rules to the game: tells the birds who is near and what is loud, passes on what they do, and draws them. The
//! birdwatcher stands at the lake, and the bird book opens on the phone.

use crate::{
    aviary::{Aviary, LEVELS, STEP},
    batch::{Batch, Eye, Shapes},
    book::{PAGES, page_of, page_of_kind},
    frame::{flat, yaw_of},
    places::{POND, Places, SEA, ring},
    story::{Birding, Offer},
    wants::{
        BirdMesh, BookShut, Din, Flyers, Hero, InView, InWater, Mover, News, OnPhone, OpenBook, Others, Senses, Snap, Solids, Swell, Told,
        hidden, jumped,
    },
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on},
};
use oc_city::collide::{QUAY, World};
use oc_contract::*;

/// The owner of the birdwatcher and of the open book, and our key in a save.
const US: &str = "birds";
/// More than a word with a stranger or a stroked cat, less than a door or a vehicle.
const RANK: u8 = 6;
/// The lost parrot sits on street lamps, and cars are parked under them: it comes before every door and boot.
const ARM_RANK: u8 = 27;
/// People and vehicles farther from the camera than this mean nothing to any bird.
const PEOPLE_NEAR: f32 = 65.0;
const CARS_NEAR: f32 = 110.0;
const HEARD: f32 = 320.0;
/// Horns and sirens go on and on; birds start at the first one only.
const AGAIN: f64 = 1.5;
/// Most steps of one frame; what is owed beyond that is forgotten.
const STEPS: u32 = 4;
/// The birdwatcher comes and goes this far from the player, and in the middle of the view only from `UNSEEN` on; and is afraid
/// for so long.
const COMES: f32 = 105.0;
const UNSEEN: f32 = 90.0;
const LEAVES: f32 = 130.0;
const SCARED: f64 = 12.0;
/// After their death nobody stands there for so long.
const MOURNING: f64 = 300.0;
/// Marks on the map, and what the phone's camera is told, are looked at this often.
const SELDOM: f64 = 0.5;

// The vertex format of core's material, by the same ids.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
/// Takes the baked shadow of the ground.
const TAG: u32 = 0x1000_0000 | 0xffffff;

pub struct BirdsPlugin;
impl Plugin for BirdsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Snap>().add_message::<OpenBook>().add_message::<BookShut>();
        app.init_resource::<Swell>().init_resource::<InWater>().init_resource::<Others>().init_resource::<Flyers>();
        app.init_resource::<OnPhone>().init_resource::<InView>().init_resource::<Solids>().init_resource::<Birds>();
        app.add_systems(Startup, make_mesh);
        let there = resource_exists::<Town>;
        // The title and the pause stop `Think`; the places are looked for meanwhile, and games are saved and loaded.
        app.add_systems(Update, (look_up.run_if(there), missions, saves).before(Phase::Think));
        app.add_systems(Update, (settle, watcher, think, page).chain().in_set(Phase::Think).run_if(there));
        app.add_systems(Update, (key, open).chain().in_set(Phase::React).run_if(there));
        app.add_systems(Update, show.in_set(Phase::Show).run_if(there));
    }
}

/// The birdwatcher, while there.
#[derive(Default)]
struct Marten {
    id: Option<Entity>,
    at: Option<Vec3>,
    scared: Option<f64>,
    talks: Option<f64>,
    died: Option<f64>,
    /// Where the camera was in the last frame, and the hour; and when it last was somewhere else all of a sudden.
    seen_from: Option<(Vec3, f32)>,
    fresh: Option<f64>,
}

#[derive(Resource, Default)]
pub struct Birds {
    /// `None` until the first step in a city.
    pub places: Option<Places>,
    pub aviary: Aviary,
    pub story: Birding,
    coming: Option<Task<Places>>,
    movers: Vec<Mover>,
    told: Told,
    /// Time that has not been made into steps yet.
    owed: f32,
    marten: Marten,
    offered: Option<(Offer, Hero)>,
    /// The open page of the book.
    page: Option<usize>,
    mission: bool,
    honked: Option<f64>,
    /// When somebody last said something about a shot bird.
    scolded: Option<f64>,
    seldom: Option<f64>,
}

/// Whether something was less than so many seconds ago. The clock goes back when a save is loaded.
fn lately(then: Option<f64>, now: f64, within: f64) -> bool {
    then.is_some_and(|t| (0.0..within).contains(&(now - t)))
}

/// Finds the places once for each city, beside the game. A new city gets the solids of others in its first frame, such as the
/// hills and the wetland outside it; so it is looked at in the second one.
fn look_up(town: Res<Town>, mut birds: ResMut<Birds>, mut new: Local<bool>) {
    if town.is_changed() {
        *new = true;
        (birds.coming, birds.places) = (None, None);
        birds.aviary.clear();
        return;
    }
    if !std::mem::take(&mut *new) {
        return;
    }
    let (city, solids) = (town.city.clone(), town.solids.clone());
    let work = async move { Places::find(&city, &solids) };
    birds.coming = Some(AsyncComputeTaskPool::get().spawn(work));
}

/// The birds are there from the first step on: how fast the computer finds the places must not decide who is seen where.
fn settle(mut birds: ResMut<Birds>, mut solids: ResMut<Solids>) {
    if let Some(new) = birds.coming.take() {
        let places = block_on(new);
        solids.0 = places.solids();
        birds.places = Some(places);
    }
}

fn missions(mut started: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>, mut birds: ResMut<Birds>) {
    let (over, new) = (ended.read().count() > 0, started.read().count() > 0);
    if over || new {
        birds.mission = new;
    }
}

fn saves(
    mut birds: ResMut<Birds>,
    mut parts: ResMut<SaveParts>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
) {
    if saving.read().count() > 0 {
        parts.0.insert(US.into(), birds.story.save());
    }
    if restored.read().count() > 0 {
        if birds.page.take().is_some() && menu.owner == US {
            *menu = Menu::default();
            pressed.focus = Focus::Game;
        }
        birds.story = Birding::load(parts.0.get(US));
        birds.aviary.clear();
        // Whatever was going on is not going on in the other game.
        birds.mission = false;
        (birds.marten.died, birds.marten.seen_from) = (None, None);
    }
}

// ---- the birdwatcher ----------------------------------------------------------------------------------------------------

type MartenRow = (&'static Body, &'static mut Act, &'static mut Walk, &'static Owner, Has<Dead>);

/// Comes to work, looks at the lake, turns to whoever comes near, and takes cover from shots.
fn watcher(
    mut commands: Commands,
    (clock, view): (Res<Clock>, Res<View>),
    mut birds: ResMut<Birds>,
    mut people: Query<MartenRow, Without<Player>>,
    player: Query<&Body, With<Player>>,
    mut alarms: MessageReader<Alarm>,
    mut make: MessageWriter<MakePerson>,
) {
    let b = &mut *birds;
    let Some(post) = b.places.as_ref().and_then(|p| p.watcher) else {
        alarms.clear();
        return;
    };
    let m = &mut b.marten;
    let loud = |a: &Alarm| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast) && a.at.distance(post.at) < 45.0;
    if alarms.read().filter(|a| loud(a)).count() > 0 {
        m.scared = Some(clock.seconds);
    }
    let far = flat(view.eye).distance(flat(post.at));
    let open = Birding::at_work(clock.hour);
    if jumped(m.seen_from.replace((view.eye, clock.hour)), view.eye, clock.hour) {
        m.fresh = Some(clock.seconds);
    }
    // Nobody appears or vanishes before one's eyes.
    let unseen = lately(m.fresh, clock.seconds, 1.5) || hidden(view.eye, view.forward, post.at, UNSEEN);
    m.at = None;
    let Some(id) = m.id else {
        if lately(m.died, clock.seconds, MOURNING) {
            return;
        }
        if open && far < COMES && unseen {
            let entity = commands.spawn_empty().id();
            make.write(MakePerson { entity, owner: US, role: Role::Civilian, seed: 40_417, at: post.at, yaw: post.yaw });
            m.id = Some(entity);
        }
        return;
    };
    let Ok((body, mut act, mut walk, owner, dead)) = people.get_mut(id) else {
        // Only just asked for, or gone without us.
        if commands.get_entity(id).is_err() {
            m.id = None;
        }
        return;
    };
    let ours = owner.0 == US;
    if dead {
        m.died = m.died.or(Some(clock.seconds));
    }
    if far > LEAVES || !open && unseen || !ours {
        if ours {
            commands.entity(id).try_despawn();
        }
        m.id = None;
        return;
    }
    if dead {
        return;
    }
    let me = player.single().ok().map(|p| p.at).filter(|at| at.distance(body.at) < 6.0);
    let (scared, talks) = (lately(m.scared, clock.seconds, SCARED), lately(m.talks, clock.seconds, 4.5));
    let pose = if scared {
        Act::Cower
    } else if talks && me.is_some() {
        Act::Talk
    } else {
        Act::Move
    };
    if *act != pose && !matches!(*act, Act::Flinch | Act::Limp | Act::HandsUp | Act::Cuffed) {
        *act = pose;
    }
    // Back to the telescope after a push.
    let off = flat(post.at - body.at);
    let way = if off.length() > 0.5 && pose == Act::Move { off.normalize() } else { Vec2::ZERO };
    let face = me.map_or(post.yaw, |at| yaw_of(flat(at - body.at)));
    *walk = Walk { way, speed: if way == Vec2::ZERO { 0.0 } else { 1.2 }, face: (way == Vec2::ZERO).then_some(face), jump: false };
    m.at = (!scared).then_some(body.at);
}

// ---- each frame ---------------------------------------------------------------------------------------------------------

type PersonRow = (Entity, &'static Body, &'static Act, Has<Player>, Has<Dead>, Has<Seated>);

#[derive(SystemParam)]
struct Around<'w, 's> {
    people: Query<'w, 's, PersonRow, With<Person>>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle, Option<&'static OffRoad>)>,
    alarms: MessageReader<'w, 's, Alarm>,
    shots: MessageReader<'w, 's, Fired>,
    snaps: MessageReader<'w, 's, Snap>,
    others: Res<'w, Others>,
    flyers: Res<'w, Flyers>,
}

#[derive(SystemParam)]
struct Out<'w> {
    sounds: MessageWriter<'w, PlaySound>,
    effects: MessageWriter<'w, Effect>,
    notices: MessageWriter<'w, Notice>,
    says: MessageWriter<'w, Say>,
    pays: MessageWriter<'w, Pay>,
}
impl Out<'_> {
    /// Passes on what has happened.
    fn tell(&mut self, told: &mut Told) {
        for news in told.0.drain(..) {
            match news {
                News::Sound { name, at, volume, pitch } => {
                    self.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
                }
                News::Splash { at, size } => _ = self.effects.write(Effect { kind: Fx::Splash, at, way: Vec3::Y, size }),
                // A few feathers and nothing else.
                News::Struck(at) => _ = self.effects.write(Effect { kind: Fx::Dust, at, way: Vec3::Y, size: 0.4 }),
                News::Dust { at, size } => _ = self.effects.write(Effect { kind: Fx::Dust, at, way: Vec3::Y, size }),
                News::Tell { text, answer } => _ = self.notices.write(Notice { text, big: false, answer }),
                News::Speak { who, text, seconds } => {
                    self.says.write(Say { who: who.into(), text, seconds, kind: Spoken::Street });
                }
                News::Pay { amount, why } => _ = self.pays.write(Pay { amount, why: why.into() }),
            }
        }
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

/// Whether an aircraft is in the air. One that is parked on a roof, on a field or on the water scares nobody.
fn aloft(solids: &World, body: &Body) -> bool {
    let at = flat(body.at);
    body.velocity.length() > 3.0 || body.at.y > solids.ground(at, body.at.y + 0.5, 0.0).max(still(at)) + 1.0
}

/// Without the game's own water it is flat.
fn still(p: Vec2) -> f32 {
    if p.x > QUAY + 1.0 {
        SEA
    } else if ring(p) < 1.0 {
        POND
    } else {
        -100.0
    }
}

fn think(
    (town, clock, view, pressed): (Res<Town>, Res<Clock>, Res<View>, Res<Pressed>),
    (weather, swell, wet, plenty): (Option<Res<Weather>>, Res<Swell>, Res<InWater>, Option<Res<Plenty>>),
    mut birds: ResMut<Birds>,
    mut prompt: ResMut<Prompt>,
    (mut blips, mut phone, mut in_view): (ResMut<Blips>, ResMut<OnPhone>, ResMut<InView>),
    mut near: Around,
    mut out: Out,
) {
    let b = &mut *birds;
    b.offered = None;
    let Some(places) = &b.places else {
        near.alarms.clear();
        near.shots.clear();
        near.snaps.clear();
        return;
    };
    let (aviary, story, told, movers) = (&mut b.aviary, &mut b.story, &mut b.told, &mut b.movers);

    // Who is near.
    movers.clear();
    let (mut hero, mut me) = (None, None);
    let mut stranger: Option<(f32, Vec3)> = None;
    for (entity, body, act, player, dead, seated) in &near.people {
        if player && !dead {
            let held = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::GetIn | Act::GetOut);
            let busy = held || b.mission || pressed.focus != Focus::Game;
            hero = Some(Hero { at: body.at, yaw: body.yaw, velocity: body.velocity, on_foot: !seated, swims: wet.0 && !seated, busy });
            me = Some(entity);
        }
        let far = flat(body.at).distance_squared(flat(view.eye));
        if dead || seated || far > PEOPLE_NEAR * PEOPLE_NEAR {
            continue;
        }
        if !player && stranger.is_none_or(|s| far < s.0) {
            stranger = Some((far, body.at));
        }
        let low = player && pressed.is(Action::Crouch);
        movers.push(Mover { at: body.at, velocity: body.velocity, yaw: body.yaw, half: Vec3::ZERO, low, flies: false });
    }
    for (body, _, off) in &near.cars {
        if flat(body.at).distance_squared(flat(view.eye)) < CARS_NEAR * CARS_NEAR {
            let flies = off == Some(&OffRoad::Aircraft) && aloft(&town.solids, body);
            movers.push(Mover { at: body.at, velocity: body.velocity, yaw: body.yaw, half: body.half, low: false, flies });
        }
    }
    let flyers = near.flyers.0.iter().filter(|f| flat(f.0).distance(flat(view.eye)) < CARS_NEAR);
    movers.extend(flyers.map(|(at, velocity)| Mover {
        at: *at,
        velocity: *velocity,
        half: Vec3::new(1.2, 1.4, 3.0),
        flies: true,
        ..default()
    }));

    let water = |p: Vec2| swell.0.as_ref().map_or_else(|| still(p), |s| s(p));
    let s = Senses {
        solids: &town.solids,
        movers,
        hero,
        eye: view.eye,
        forward: view.forward,
        hour: clock.hour,
        day: clock.day,
        rain: weather.map_or(0.0, |w| w.rain.max(w.snow)),
        swell: &water,
    };

    // What is loud.
    for a in near.alarms.read().filter(|a| a.at.distance(view.eye) < HEARD) {
        let Some(kind) = din(a.kind) else { continue };
        if matches!(kind, Din::Horn | Din::Siren) {
            if lately(b.honked, clock.seconds, AGAIN) {
                continue;
            }
            b.honked = Some(clock.seconds);
        }
        aviary.hear(a.at, kind);
        if matches!(kind, Din::Shot | Din::Blast) {
            story.bang(a.at, &s, places, told);
        }
    }
    for f in near.shots.read().filter(|f| f.from.distance(view.eye) < HEARD) {
        let Some((_, at)) = aviary.shot(f.from, f.to, told).filter(|_| Some(f.by) == me) else { continue };
        story.shot_a_bird(at, places, &s, told);
        // Whoever stands near does not like it.
        if stranger.is_some_and(|x| x.0 < 25.0 * 25.0) && !lately(b.scolded, clock.seconds, 12.0) {
            b.scolded = Some(clock.seconds);
            told.speak("Passer-by", "Hey! What did that bird ever do to you?");
        }
    }

    // The birds, in steps of the same length.
    aviary.flocks = plenty.as_deref().copied().unwrap_or_default().of(LEVELS);
    b.owed = (b.owed + clock.dt).min(STEP * STEPS as f32);
    while b.owed >= STEP {
        b.owed -= STEP;
        aviary.step(&s, places, told);
        story.step(&s, places, told);
    }

    // The book. Those that fell down do not count, or it would pay to shoot at them.
    let pet = story.pet.filter(|p| !p.hidden).and_then(|p| Some((page_of_kind(p.kind)?, p.middle())));
    let ours = aviary.all().filter(|b| !b.hidden && b.stun <= 0.0).filter_map(|b| Some((page_of_kind(b.kind)?, b.middle())));
    let theirs = near.others.0.iter().filter_map(|(id, at)| Some((page_of(id)?, *at)));
    let all = ours.chain(theirs).chain(pet);
    for snap in near.snaps.read() {
        story.picture(snap.eye, snap.forward, snap.fov, &s, all.clone(), told);
    }
    if hero.is_some() && pressed.focus == Focus::Game {
        story.watch(&s, all, clock.dt, told);
    }

    // What the key does here.
    b.offered = hero.and_then(|h| Some((story.offer(&h, b.marten.at, places, aviary)?, h)));
    if let Some((offer, _)) = b.offered {
        prompt.offer(if offer == Offer::Arm { ARM_RANK } else { RANK }, offer.text());
    }

    // Seldom: the map, the phone, and what stands before its camera.
    if lately(b.seldom, clock.seconds, SELDOM) {
        out.tell(told);
        return;
    }
    b.seldom = Some(clock.seconds);
    let marks = [("birds.watcher", places.watcher.map(|w| w.at), BlipIcon::Shop), ("birds.parrot", story.wanted(places), BlipIcon::Goal)];
    for (key, at, icon) in marks {
        match at {
            Some(at) if blips.0.get(key).is_none_or(|b| b.at != at) => {
                blips.0.insert(key.into(), Blip { at, icon, far: icon == BlipIcon::Goal });
            }
            None if blips.0.contains_key(key) => _ = blips.0.remove(key),
            _ => {}
        }
    }
    phone.set_if_neq(OnPhone(story.has_book.then(|| format!("{} of {}", story.book.seen.count(), PAGES.len()))));
    let shown = aviary.all().filter(|b| !b.hidden && b.at.distance(view.eye) < b.kind.facts().known);
    let shown: Vec<_> = shown.map(|b| (b.kind.name(), b.at)).collect();
    if !(shown.is_empty() && in_view.0.is_empty()) {
        in_view.0 = shown;
    }
    out.tell(told);
}

/// The key does what the prompt says, if that is still ours.
fn key(
    town: Res<Town>,
    (clock, view, pressed, prompt): (Res<Clock>, Res<View>, Res<Pressed>, Res<Prompt>),
    mut birds: ResMut<Birds>,
    mut out: Out,
) {
    if pressed.focus != Focus::Game || !pressed.now(Action::Interact) {
        return;
    }
    let b = &mut *birds;
    let (Some((offer, hero)), Some(places)) = (b.offered.take(), &b.places) else { return };
    if prompt.text != offer.text() {
        return;
    }
    let (hour, day) = (clock.hour, clock.day);
    let (solids, eye, forward) = (&*town.solids, view.eye, view.forward);
    let s = Senses { solids, movers: &[], hero: Some(hero), eye, forward, hour, day, rain: 0.0, swell: &still };
    b.story.takes(offer, &hero, &s, places, &mut b.aviary, &mut b.told);
    if offer == Offer::Talk {
        b.marten.talks = Some(clock.seconds);
    }
    out.tell(&mut b.told);
}

// ---- the book on the phone ----------------------------------------------------------------------------------------------

/// Writes the page as it is now.
fn write(story: &Birding, page: usize, menu: &mut Menu) {
    let book = &story.book;
    let row = |(i, p): (usize, &crate::book::Page)| {
        let (seen, picture) = (book.seen.has(i), book.pictures.has(i));
        let right = if picture {
            "picture"
        } else if seen {
            "seen"
        } else {
            "-"
        };
        MenuRow { text: p.id.to_uppercase(), right: right.into(), greyed: !seen }
    };
    menu.owner = US.into();
    menu.title = book.title();
    menu.rows = PAGES.iter().enumerate().map(row).collect();
    menu.chosen = page;
    menu.note = if book.seen.has(page) { PAGES[page].note } else { PAGES[page].place }.into();
}

fn open(
    mut asked: MessageReader<OpenBook>,
    mut birds: ResMut<Birds>,
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    mut sounds: MessageWriter<PlaySound>,
) {
    if asked.read().count() == 0 || !birds.story.has_book || !menu.owner.is_empty() || pressed.focus != Focus::Game {
        return;
    }
    birds.page = Some(0);
    pressed.focus = Focus::Menu;
    // The press that opened it chooses nothing.
    pressed.just.clear();
    write(&birds.story, 0, &mut menu);
    sounds.write(PlaySound { name: "click".into(), at: None, volume: 0.6, pitch: 1.0 });
}

/// The open book and the keys of this frame.
fn page(
    mut birds: ResMut<Birds>,
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    player: Query<Has<Dead>, With<Player>>,
    mut shut: MessageWriter<BookShut>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let Some(page) = birds.page else { return };
    if menu.owner != US {
        birds.page = None;
        return;
    }
    let back = pressed.now(Action::Back);
    if back || player.single().unwrap_or(true) {
        birds.page = None;
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        pressed.just.clear();
        if back {
            sounds.write(PlaySound { name: "back".into(), at: None, volume: 0.6, pitch: 1.0 });
            shut.write(BookShut);
        }
        return;
    }
    // The mouse chooses rows, too.
    let mut to = menu.chosen.min(PAGES.len() - 1);
    if pressed.now(Action::Down) {
        to = (to + 1) % PAGES.len();
    }
    if pressed.now(Action::Up) {
        to = (to + PAGES.len() - 1) % PAGES.len();
    }
    if to != page {
        birds.page = Some(to);
        write(&birds.story, to, &mut menu);
        sounds.write(PlaySound { name: "click".into(), at: None, volume: 0.4, pitch: 1.0 });
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
    commands.spawn((BirdMesh, mesh, MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible));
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
    (view, clock, birds): (Res<View>, Res<Clock>, Res<Birds>),
    mut meshes: ResMut<Assets<Mesh>>,
    drawn_on: Query<&Mesh3d, With<BirdMesh>>,
    player: Query<(&Body, Has<Seated>), (With<Player>, Without<Dead>)>,
    mut kept: Local<Kept>,
) {
    let Some(places) = &birds.places else { return };
    let eye = Eye { at: view.eye, forward: view.forward, time: (clock.seconds % 3600.0) as f32 };
    let share = birds.owed / STEP;
    let mut batch = Batch::with_room(kept.room);
    birds.aviary.draw(&kept.shapes, places, &eye, share, &mut batch);
    let player = player.single().ok().map(|(body, seated)| (body.at, body.yaw, !seated));
    if let Some(pet) = birds.story.drawn(share, player) {
        kept.shapes.draw(&pet, &eye, &mut batch);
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
    use crate::{frame::lift, tests::lake};
    use oc_city::{
        collide::{Kind as Solid, Obb},
        export::City,
    };
    use std::sync::Arc;

    /// Stands in for core: makes people.
    fn core(mut clock: ResMut<Clock>, mut make: MessageReader<MakePerson>, mut commands: Commands, mut prompt: ResMut<Prompt>) {
        clock.dt = STEP;
        clock.seconds += f64::from(STEP);
        *prompt = Prompt::default();
        for p in make.read() {
            let (body, person) = (Body { at: p.at, yaw: p.yaw, ..default() }, Person { role: p.role, seed: p.seed });
            commands.entity(p.entity).insert((body, person, Owner(p.owner), Walk::default(), Act::Move));
        }
    }

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.configure_sets(Update, (Phase::Think, Phase::React, Phase::Show).chain());
        app.add_message::<MakePerson>().add_message::<PlaySound>().add_message::<Effect>().add_message::<Notice>();
        app.add_message::<Say>().add_message::<Pay>().add_message::<Alarm>().add_message::<Fired>();
        app.add_message::<MissionStarted>().add_message::<MissionEnded>().add_message::<Saving>().add_message::<Restored>();
        app.init_resource::<Clock>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Assets<Mesh>>();
        app.init_resource::<Menu>().init_resource::<Blips>().init_resource::<SaveParts>();
        app.world_mut().resource_mut::<Clock>().hour = 12.0;
        let at = Vec3::new(-206.0, 0.0, 556.0);
        app.insert_resource(View { eye: at + Vec3::Y * 2.0, forward: Vec3::Z });
        app.add_plugins(BirdsPlugin).add_systems(Update, core.before(Phase::Think));
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(lake()), folder: "nowhere".into() });
        app.world_mut().spawn((Player, Body { at, ..default() }, Person { role: Role::Player, seed: 0 }, Act::Move, Owner("core")));
        (0..4).for_each(|_| app.update());
        app
    }
    fn press(app: &mut App, what: Action) {
        app.world_mut().resource_mut::<Pressed>().just.push(what);
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
    }

    #[test]
    fn an_aircraft_that_stands_scares_nobody() {
        let roof = Obb::new(Vec3::new(0.0, 5.0, 0.0), Vec3::new(20.0, 10.0, 20.0), 0.0, 0.0, Solid::Solid);
        let mut world = lake();
        world.add([roof]);
        let stands = |at: Vec3, speed: f32| Body { at, velocity: Vec3::X * speed, ..default() };
        assert!(!aloft(&world, &stands(Vec3::Y * 10.0, 0.0)) && !aloft(&world, &stands(Vec3::X * 50.0, 1.0)));
        // At anchor, with deep water under it.
        assert!(!aloft(&world, &stands(Vec3::new(QUAY + 80.0, SEA, 0.0), 0.5)));
        // It hovers, or it is about to start.
        assert!(aloft(&world, &stands(Vec3::Y * 14.0, 0.0)) && aloft(&world, &stands(Vec3::X * 50.0, 9.0)));
    }

    #[test]
    fn marten_does_not_appear_before_ones_eyes() {
        let mut app = game();
        let there = |app: &mut App| app.world_mut().query::<&Owner>().iter(app.world()).filter(|o| o.0 == US).count();
        let look = |app: &mut App, far: f32| {
            app.insert_resource(View { eye: Vec3::new(-206.0, 2.0, 562.5 - far), forward: Vec3::Z });
            app.update();
        };
        assert_eq!(there(&mut app), 1);
        look(&mut app, 300.0);
        // As long as it takes to forget the jump.
        (0..60).for_each(|_| app.update());
        assert_eq!(there(&mut app), 0);
        let mut far = 300.0;
        while there(&mut app) == 0 && far > 20.0 {
            far -= 4.0;
            look(&mut app, far);
        }
        assert!((UNSEEN - 9.0..COMES).contains(&far), "Marten comes at {far} m");
        // In the evening the day is over, but nobody vanishes while somebody looks.
        look(&mut app, 80.0);
        for hour in [21.3, 21.45, 21.6] {
            app.world_mut().resource_mut::<Clock>().hour = hour;
            (0..60).for_each(|_| app.update());
        }
        assert_eq!(there(&mut app), 1);
        app.insert_resource(View { eye: Vec3::new(-206.0, 2.0, 482.5), forward: Vec3::NEG_Z });
        (0..2).for_each(|_| app.update());
        assert_eq!(there(&mut app), 0);
    }

    #[test]
    fn a_parked_car_does_not_stand_between_the_player_and_the_parrot() {
        let mut app = game();
        // The door of a car close by, as the core offers it.
        app.add_systems(Update, (|mut prompt: ResMut<Prompt>| prompt.offer(20, "F  STEAL THE CAR")).in_set(Phase::Think));
        app.update();
        assert_eq!(app.world().resource::<Prompt>().text, "F  STEAL THE CAR");
        let lamp = |x: f32| crate::places::Perch { at: Vec3::new(x, 5.5, 556.5), yaw: None };
        let mut birds = app.world_mut().resource_mut::<Birds>();
        birds.places.as_mut().unwrap().lost = vec![lamp(-206.0), lamp(-100.0), lamp(0.0)];
        (0..4).for_each(|_| app.update());
        assert_eq!(app.world().resource::<Prompt>().text, Offer::Arm.text());
        press(&mut app, Action::Interact);
        (0..4).for_each(|_| app.update());
        assert_eq!(app.world().resource::<Prompt>().text, "F  STEAL THE CAR", "it has not flown on");
    }

    #[test]
    fn marten_gives_a_book_that_opens_on_the_phone_and_is_saved() {
        let mut app = game();
        let post = app.world().resource::<Birds>().places.as_ref().unwrap().watcher.expect("somebody stands at the lake").at;
        assert!(app.world().resource::<Blips>().0.contains_key("birds.watcher"));
        assert!(!app.world().resource::<Solids>().0.is_empty());
        let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
        app.world_mut().get_mut::<Body>(me).unwrap().at = post + lift(Vec2::NEG_Y, 0.0);
        app.update();
        assert_eq!(app.world().resource::<Prompt>().text, Offer::Talk.text());
        // Without a book there is nothing to open.
        app.world_mut().write_message(OpenBook);
        app.update();
        assert!(app.world().resource::<Menu>().owner.is_empty());
        press(&mut app, Action::Interact);
        (0..20).for_each(|_| app.update());
        assert_eq!(app.world().resource::<OnPhone>().0.as_deref().map(|t| t.ends_with("of 23")), Some(true));

        app.world_mut().write_message(OpenBook);
        app.update();
        assert_eq!((app.world().resource::<Menu>().rows.len(), app.world().resource::<Pressed>().focus), (PAGES.len(), Focus::Menu));
        press(&mut app, Action::Down);
        assert_eq!(app.world().resource::<Menu>().chosen, 1);
        press(&mut app, Action::Back);
        assert!(app.world().resource::<Menu>().owner.is_empty() && app.world().resource::<Pressed>().focus == Focus::Game);

        app.world_mut().write_message(Saving);
        app.update();
        app.world_mut().resource_mut::<Birds>().story = Birding::default();
        app.world_mut().write_message(Restored);
        app.update();
        assert!(app.world().resource::<Birds>().story.has_book);
    }
}
