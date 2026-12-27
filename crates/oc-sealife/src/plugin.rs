//! Joins the rules to the game: tells the sea who is near and what is loud, passes on what comes of it, keeps the two people on the
//! pontoons and their boat, and draws everything.

mod people;
#[cfg(test)]
mod tests;

use crate::{
    batch::{Batch, Eye},
    body::Shapes,
    geo::{flat, lift},
    kinds::Kind,
    life::{Bulk, Life},
    marks,
    places::{BUOY, REEF, by_the_water, level, waters},
    reef::Reef,
    senses::{Guest, Hero, Hull, News, Senses, Told, open},
    tasks::{Deed, Done, Leg, Tasks, net_mark},
    wants::{Bulks, Feeding, InWater, SeaMesh, Stones, Swell},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{primitives::Aabb, visibility::NoFrustumCulling},
    ecs::system::SystemParam,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use oc_contract::*;
use people::{Boat, Post};
use std::sync::Arc;

const US: &str = "sealife";
const SEED: u64 = 0x0A17_5EA5;
/// Whoever is farther from the camera means nothing to anybody in the water.
const NEAR: f32 = 60.0;
const BOATS_NEAR: f32 = 480.0;
/// Shots are felt in the water up to so many metres from where they hit, and blasts.
const SHOT: f32 = 14.0;
const BLAST: f32 = 45.0;
const READS: u8 = 0;
/// The reef is drawn from here on; the water hides it long before.
const DRAWN_REEF: f32 = 135.0;

// The vertex format of core's material, by the same ids.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
const TAG: u32 = 0x1000_0000 | 0xffffff;

pub struct SealifePlugin;
impl Plugin for SealifePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Swell>().init_resource::<InWater>().init_resource::<Feeding>().init_resource::<Bulks>();
        app.init_resource::<Stones>().init_resource::<Sealife>();
        let there = resource_exists::<Town>;
        app.add_systems(Startup, make_mesh);
        app.add_systems(Update, (settle.run_if(resource_exists_and_changed::<Town>), missions).before(Phase::Think));
        app.add_systems(Update, (think, people::keep).chain().in_set(Phase::Think).run_if(there));
        app.add_systems(Update, (strike.run_if(there), saves, marks_on_the_map.run_if(there)).chain().in_set(Phase::React));
        app.add_systems(Update, (show, reef_shows).in_set(Phase::Show).run_if(there));
    }
}

/// White or dark, and gone soon: a whale's breath, an octopus' ink.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub at: Vec3,
    pub size: f32,
    pub since: f32,
    pub ink: bool,
}

/// What was noticed last.
#[derive(Default)]
struct Kept {
    reef: Arc<Reef>,
    guests: Vec<Guest>,
    hulls: Vec<Hull>,
    hero: Option<Hero>,
    loud: Vec<(Vec3, f32)>,
}

#[derive(Resource)]
pub struct Sealife {
    pub life: Life,
    pub tasks: Tasks,
    kept: Kept,
    told: Told,
    /// What the prompt offers now.
    offered: Option<(String, Deed)>,
    puffs: Vec<Puff>,
    mission: bool,
    falk: Post,
    halm: Post,
    boat: Option<Boat>,
    /// Somebody took it: no new one before the player has been elsewhere.
    boat_gone: bool,
    /// Until the radio may complain about shots again.
    complained: f32,
    /// Until the map is looked at again.
    map: f32,
}
impl Default for Sealife {
    fn default() -> Sealife {
        Sealife {
            life: Life::new(SEED),
            tasks: Tasks::default(),
            kept: Kept::default(),
            told: Told::default(),
            offered: None,
            puffs: Vec::new(),
            mission: false,
            falk: Post::falk(),
            halm: Post::halm(),
            boat: None,
            boat_gone: false,
            complained: 0.0,
            map: 0.0,
        }
    }
}
impl Sealife {
    /// The nearest animal with that name, for scripts and tests.
    pub fn nearest(&self, name: &str, to: Vec3) -> Option<Vec3> {
        let kind = Kind::all().find(|k| k.name() == name)?;
        self.life.nearest(kind, to)
    }
    /// How fast a kind goes on its way, if that never changes: only the whales do so. For scripts, to be there before them.
    pub fn drift(&self, name: &str) -> Vec2 {
        if name == Kind::Whale.name() { self.life.pod.drift() } else { Vec2::ZERO }
    }
    /// From where to look at it, for scripts: see [`Reef::view`].
    pub fn view(&self, at: Vec3, from: Vec2, gap: f32, bed: &dyn Fn(Vec2) -> f32) -> Option<Vec3> {
        self.kept.reef.view(at, from, gap, bed)
    }
}

/// The game's numbers in one frame, as the rules want them.
#[derive(SystemParam)]
struct World<'w> {
    town: Res<'w, Town>,
    clock: Res<'w, Clock>,
    view: Res<'w, View>,
    weather: Option<Res<'w, Weather>>,
    swell: Res<'w, Swell>,
    feeding: Res<'w, Feeding>,
    plenty: Option<Res<'w, Plenty>>,
}
impl World<'_> {
    fn sensed<T>(&self, kept: &Kept, then: impl FnOnce(&Senses) -> T) -> T {
        let bed = |p: Vec2| self.town.solids.shore.map_or(0.0, |s| (s.bed)(p));
        let swell = |p: Vec2| self.swell.0.as_ref().map_or_else(|| level(p), |s| s(p));
        let clear = |from: Vec3, to: Vec3| open(&self.town.solids, from, to);
        then(&Senses {
            eye: Eye { at: self.view.eye, forward: self.view.forward },
            day: self.clock.day,
            hour: self.clock.hour,
            rain: self.weather.as_ref().map_or(0.0, |w| w.rain),
            guests: &kept.guests,
            hulls: &kept.hulls,
            hero: kept.hero,
            bed: &bed,
            swell: &swell,
            feeding: &self.feeding.0,
            loud: &kept.loud,
            reef: &kept.reef,
            open: &clear,
        })
    }
}

type PersonRow = (Entity, &'static Body, &'static Act, Has<Player>, Has<Dead>, Option<&'static Seated>);

#[derive(SystemParam)]
struct Around<'w, 's> {
    people: Query<'w, 's, PersonRow, With<Person>>,
    boats: Query<'w, 's, (&'static Body, &'static Vehicle, &'static OffRoad)>,
    shots: MessageReader<'w, 's, Fired>,
    alarms: MessageReader<'w, 's, Alarm>,
}

/// The reef grows once for each city.
fn settle(
    world: World,
    mut sea: ResMut<Sealife>,
    mut stones: ResMut<Stones>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<ReefMesh>>,
    mut commands: Commands,
) {
    for e in &old {
        commands.entity(e).despawn();
    }
    let reef = Arc::new(world.town.solids.shore.map_or_else(Reef::default, |s| Reef::new(&s.bed)));
    if !reef.faces.is_empty() {
        let (low, high) = reef.bounds();
        let mut batch = Batch::with_room(reef.faces.len() * 4);
        batch.faces(&reef.faces);
        let mesh = Mesh3d(meshes.add(mesh_of(batch)));
        let place = (Aabb::from_min_max(low, high), Transform::IDENTITY, Visibility::Hidden);
        commands.spawn((SeaMesh, ReefMesh, mesh, MeshTag::new(TAG), place));
    }
    sea.kept.reef = reef.clone();
    sea.life = Life::new(SEED);
    stones.0 = reef;
}

/// Also while the game stands still: a mission may end in the menu, when another game is loaded.
fn missions(mut started: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>, mut sea: ResMut<Sealife>) {
    let (over, new) = (ended.read().count() > 0, started.read().count() > 0);
    if over || new {
        sea.mission = new;
    }
}

fn notice(near: &mut Around, eye: Vec3, wet: bool, busy: bool, kept: &mut Kept) {
    kept.guests.clear();
    kept.hulls.clear();
    kept.loud.clear();
    kept.hero = None;
    // Shots are read in any case, or they would be heard later.
    let hits = near.shots.read().map(|f| f.to).filter(|to| to.y < level(flat(*to)) + 1.0 && to.distance(eye) < 160.0);
    kept.loud.extend(hits.map(|to| (to, SHOT)).take(4));
    let blasts = near.alarms.read().filter(|a| a.kind == AlarmKind::Blast && a.at.distance(eye) < 200.0);
    kept.loud.extend(blasts.map(|a| (a.at, BLAST)).take(2));
    if !by_the_water(eye) {
        return;
    }
    let mut me = None;
    for (entity, body, act, player, dead, seated) in &near.people {
        let swims = if player { wet } else { body.at.y < -1.7 && waters(flat(body.at)).is_some() } && seated.is_none();
        if player {
            me = Some(entity);
            if !dead {
                let held = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::GetIn | Act::GetOut);
                kept.hero = Some(Hero { at: body.at, swims, on_foot: seated.is_none(), busy: busy || held });
            }
        }
        if seated.is_none() && body.at.distance_squared(eye) < NEAR * NEAR && kept.guests.len() < 12 {
            // A swimmer's body floats over the point where the feet would be.
            let at = body.at + Vec3::Y * if swims { 1.2 } else { 0.2 };
            kept.guests.push(Guest { at, velocity: body.velocity, player, swims });
        }
    }
    for (body, car, kind) in &near.boats {
        if *kind == OffRoad::Boat && body.at.distance_squared(eye) < BOATS_NEAR * BOATS_NEAR {
            let player = me.is_some() && car.seats.contains(&me);
            kept.hulls.push(Hull { at: body.at, yaw: body.yaw, velocity: flat(body.velocity), half: body.half, player });
        }
    }
}

fn think(
    world: World,
    (pressed, wet): (Res<Pressed>, Res<InWater>),
    mut sea: ResMut<Sealife>,
    mut bulks: ResMut<Bulks>,
    mut prompt: ResMut<Prompt>,
    mut near: Around,
    bodies: Query<&Body, Without<Dead>>,
) {
    let sea = &mut *sea;
    let dt = world.clock.dt;
    notice(&mut near, world.view.eye, wet.0, sea.mission || pressed.focus != Focus::Game, &mut sea.kept);
    let (life, tasks, told) = (&mut sea.life, &mut sea.tasks, &mut sea.told);
    let stands = |p: &Post| p.entity.and_then(|e| bodies.get(e).ok()).filter(|_| !p.away).map(|b| b.at);
    let (falk, halm) = (stands(&sea.falk), stands(&sea.halm));
    life.roam.most = world.plenty.as_deref().copied().unwrap_or_default().of(crate::roam::LEVELS);
    sea.offered = world.sensed(&sea.kept, |s| {
        tasks.step(s, life, dt, told);
        life.advance(s, dt, told);
        if !bulks.0.is_empty() {
            bulks.0.clear();
        }
        if let Some(h) = s.hero {
            bulks.0.extend(life.bulk(h.at).take(12));
            let buoy = marks::buoy(s);
            if buoy.distance(h.at) < 20.0 {
                bulks.0.push(Bulk { from: buoy - Vec3::Y * 0.4, to: buoy + Vec3::Y * 1.7, round: 0.5, heavy: false });
            }
            if h.on_foot && !h.swims && !h.busy && marks::reads(h.at) {
                prompt.offer(READS, marks::BOARD_TEXT);
            }
        }
        // Whoever shoots at fish hears of it. Nothing dies of it, but everybody is gone.
        sea.complained -= dt;
        if !s.loud.is_empty() && sea.complained < 0.0 && s.hero.is_some_and(|h| !h.busy) && waters(flat(s.loud[0].0)).is_some() {
            sea.complained = 120.0;
            told.speak(
                crate::tasks::RADIO,
                "Somebody is shooting at the water. The fish have left. They ask me to say that you are no better at it than the others.",
                6.0,
            );
        }
        let (rank, text, deed) = tasks.offer(s, life, falk, halm)?;
        prompt.offer(rank, text.clone());
        Some((text, deed))
    });
    for p in &mut sea.puffs {
        p.since += dt;
    }
    sea.puffs.retain(|p| p.since < 3.0);
    sea.puffs.truncate(8);
}

#[derive(SystemParam)]
struct Out<'w> {
    sounds: MessageWriter<'w, PlaySound>,
    effects: MessageWriter<'w, Effect>,
    notices: MessageWriter<'w, Notice>,
    says: MessageWriter<'w, Say>,
    hurts: MessageWriter<'w, Hurt>,
    pay: MessageWriter<'w, Pay>,
}

/// The key does what the prompt says, if that is still ours. Then everything that has happened is told.
fn strike(
    world: World,
    (pressed, prompt): (Res<Pressed>, Res<Prompt>),
    wallet: Option<Res<Wallet>>,
    mut sea: ResMut<Sealife>,
    me: Query<(Entity, Option<&Health>), With<Player>>,
    mut out: Out,
) {
    let sea = &mut *sea;
    let (life, tasks, told) = (&mut sea.life, &mut sea.tasks, &mut sea.told);
    let ours = sea.offered.take().filter(|(text, _)| pressed.focus == Focus::Game && prompt.text == *text).map(|o| o.1);
    let cash = wallet.map_or(0, |w| w.funds());
    world.sensed(&sea.kept, |s| {
        if let Some(deed) = ours.filter(|_| pressed.now(Action::Interact)) {
            tasks.act(deed, s, cash, told);
        }
        let cuts = match ours {
            Some(Deed::Cut(kind)) if pressed.is(Action::Interact) => Some(kind),
            _ => None,
        };
        tasks.hold(cuts, s, life, world.clock.dt, told);
    });

    for news in told.0.drain(..) {
        match news {
            News::Sound { name, at, volume, pitch } => {
                out.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
            }
            News::Splash { at, size } => _ = out.effects.write(Effect { kind: Fx::Splash, at, way: Vec3::Y, size }),
            News::Dust { at, size } => _ = out.effects.write(Effect { kind: Fx::Dust, at, way: Vec3::Y, size }),
            News::Mist { at, size } => sea.puffs.push(Puff { at, size, since: 0.0, ink: false }),
            News::Ink { at, size } => sea.puffs.push(Puff { at, size, since: 0.0, ink: true }),
            News::Tell(text) => _ = out.notices.write(Notice { text, big: false, answer: false }),
            News::Reply(text) => _ = out.notices.write(Notice { text, big: false, answer: true }),
            News::Speak { who, text, seconds } => {
                out.says.write(Say { who: who.into(), text, seconds, kind: Spoken::Street });
            }
            News::Pay { amount, why } => _ = out.pay.write(Pay { amount, why: why.into() }),
            News::Photo { .. } => {
                out.sounds.write(PlaySound { name: "click".into(), at: None, volume: 1.0, pitch: 0.8 });
            }
            News::Sting { at, amount } => {
                let Ok((who, health)) = me.single() else { continue };
                // It burns, but nobody dies of it.
                let amount = health.map_or(0.0, |h| amount.min(h.now - 12.0));
                if amount > 0.0 {
                    out.hurts.write(Hurt { who, by: None, amount, how: Harm::Fall, at, push: Vec3::ZERO });
                }
                out.notices.write(Notice { text: "Stung by a jellyfish. It did not even notice you.".into(), big: false, answer: false });
            }
        }
    }
}

/// Only what is done is saved. After loading, both people and the boat are new.
fn saves(
    mut sea: ResMut<Sealife>,
    mut parts: ResMut<SaveParts>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    owners: Query<&Owner>,
    mut commands: Commands,
) {
    if saving.read().count() > 0
        && let Ok(done) = serde_json::to_value(sea.tasks.done)
    {
        parts.0.insert(US.into(), done);
    }
    if restored.read().count() == 0 {
        return;
    }
    let done = parts.0.get(US).and_then(|v| serde_json::from_value::<Done>(v.clone()).ok()).unwrap_or_default();
    let sea = &mut *sea;
    sea.tasks = Tasks::new(done);
    let ours = [sea.falk.entity.take(), sea.halm.entity.take(), sea.boat.take().map(|b| b.entity)];
    for e in ours.into_iter().flatten().filter(|e| owners.get(*e).is_ok_and(|o| o.0 == US)) {
        commands.entity(e).try_despawn();
    }
    (sea.falk, sea.halm, sea.boat_gone) = (Post::falk(), Post::halm(), false);
}

/// The two on the pontoons, the reef once somebody has asked for it, today's net, and the whales for those who are out there.
fn marks_on_the_map(clock: Res<Clock>, mut sea: ResMut<Sealife>, mut blips: ResMut<Blips>) {
    let sea = &mut *sea;
    sea.map -= clock.dt;
    if sea.map > 0.0 {
        return;
    }
    sea.map = 0.5;
    let afloat = sea.kept.hulls.iter().any(|h| h.player) || sea.kept.hero.is_some_and(|h| h.swims);
    let whales = matches!(sea.tasks.trip.leg, Leg::Out | Leg::Watch(_)) || afloat && sea.life.pod.netted().is_none();
    let done = &sea.tasks.done;
    let all = crate::tasks::list().count() as u32;
    let marks = [
        ("sealife/falk", Some(flat(crate::places::FALK)), BlipIcon::Shop, false),
        ("sealife/halm", Some(crate::places::BERTH), BlipIcon::Shop, false),
        ("sealife/reef", (done.asked && done.count() < all).then_some(BUOY), BlipIcon::Shop, afloat),
        ("sealife/net", net_mark(&sea.tasks, &sea.life, clock.day), BlipIcon::Mission, afloat),
        ("sealife/whales", whales.then(|| sea.life.pod.middle()), BlipIcon::Shop, true),
    ];
    for (key, at, icon, far) in marks {
        match at {
            Some(p) if !sea.mission => _ = blips.0.insert(key.into(), Blip { at: lift(p, 0.0), icon, far }),
            _ => _ = blips.0.remove(key),
        }
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

#[derive(Component)]
struct ReefMesh;

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
    commands.spawn((SeaMesh, mesh, MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible));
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

fn reef_shows(view: Res<View>, mut reef: Query<&mut Visibility, With<ReefMesh>>) {
    let near = flat(view.eye).distance(REEF) < DRAWN_REEF && view.eye.y < 60.0;
    for mut v in &mut reef {
        v.set_if_neq(if near { Visibility::Visible } else { Visibility::Hidden });
    }
}

/// What [`show`] keeps from frame to frame.
#[derive(Default)]
struct Drawn {
    shapes: Shapes,
    /// Points of the last picture, and what it showed: the step, from where, and which way.
    room: usize,
    seen: Option<(u32, Vec3, Vec3)>,
}
/// The picture is made anew when the camera has moved or turned so far since; the shapes keep in sight what is a little beside it.
const MOVED: f32 = 0.4;
const TURNED: f32 = 0.998;

fn show(
    world: World,
    sea: Res<Sealife>,
    mut meshes: ResMut<Assets<Mesh>>,
    drawn_on: Query<&Mesh3d, (With<SeaMesh>, Without<ReefMesh>)>,
    mut drawn: Local<Drawn>,
) {
    // The whales are out of everybody's sight as well.
    let near = by_the_water(world.view.eye);
    if !near && drawn.room == 0 {
        return;
    }
    let (steps, eye, forward) = (sea.life.steps, world.view.eye, world.view.forward);
    if near && drawn.seen.is_some_and(|s| s.0 == steps && s.1.distance(eye) < MOVED && s.2.dot(forward) > TURNED) {
        return;
    }
    drawn.seen = near.then_some((steps, eye, forward));
    let mut batch = Batch::with_room(drawn.room);
    if near {
        world.sensed(&sea.kept, |s| {
            sea.life.draw(&drawn.shapes, s, &mut batch);
            marks::draw(s, (world.clock.seconds % 3600.0) as f32, &mut batch);
            for p in &sea.puffs {
                marks::puff(s, p.at, p.size, p.since, p.ink, &mut batch);
            }
        });
    }
    let empty = batch.indices.is_empty();
    if empty && drawn.room == 0 {
        return;
    }
    // A little more than now, so that the next frame need not grow it.
    drawn.room = if empty { 0 } else { batch.positions.len() * 9 / 8 + 64 };
    if let Ok(on) = drawn_on.single() {
        _ = meshes.insert(&on.0, mesh_of(batch));
    }
}
