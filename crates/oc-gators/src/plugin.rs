//! Joins the rules to the game: tells them who is near and what is loud, passes on what comes of it, and draws everything.

mod people;
#[cfg(test)]
mod tests;

use crate::{
    draw::{self, Light},
    mind::{PRESSES, REACH},
    pack::{Models, Pack},
    places::MAUD,
    tasks::{Deed, Done, Tasks},
    wants::{Gripped, Hero, InWater, Mover, News, Senses, Snapped, Swell, Told},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_beasts::{
    Batch, Eye, STEP, Steps,
    luck::{ahead, flat, lift},
    mesh::{self, Backs},
};
use oc_city::{
    collide::LAKE,
    outland::{SEA, marsh},
};
use oc_contract::*;
use people::{Boat, Post};

const US: &str = "gators";
const SEED: u64 = 0x0A17_6A70;
const CARS_NEAR: f32 = 90.0;
/// How far they mind a shot, a blast and a horn.
const SHOT: f32 = 34.0;
const BLAST: f32 = 90.0;
const HORN: f32 = 14.0;
/// Where a blow lands, as `oc-animals` has it.
const ARM: f32 = 0.95;
/// While one holds the player hardly anything else matters: over a mission that could begin (28, 30), a call (60) and the police
/// dog (80), under an arrest (90, 91) and a grenade in the hand (95).
const HELD_RANK: u8 = 85;
/// Below 4 is core's.
const BOARD_RANK: u8 = 4;
/// The bites one is warned by leave this much health.
const SPARED: f32 = 10.0;
/// A flare is told of several times a second, and forgotten so soon after.
const BURNS: f32 = 0.5;
/// Enough for all that live round the hummock, and the birds.
const POINTS: usize = 30_000;

pub struct GatorsPlugin;
impl Plugin for GatorsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Swell>().init_resource::<InWater>().init_resource::<Gripped>().init_resource::<Season>();
        app.init_resource::<Backs>().add_message::<Snapped>().add_message::<Quarry>().add_message::<DeadGame>();
        app.init_resource::<Gators>();
        let there = resource_exists::<Town>;
        app.add_systems(Startup, make_mesh);
        app.add_systems(Update, (settle.run_if(there), missions).before(Phase::Think));
        app.add_systems(Update, (think, people::keep).chain().in_set(Phase::Think).run_if(there));
        app.add_systems(Update, (answer.run_if(there), hunted, saves, marks_on_the_map.run_if(there)).chain().in_set(Phase::React));
        app.add_systems(Update, show.in_set(Phase::Show).run_if(there));
    }
}

/// What the prompt offers now.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    BreakFree,
    Do(Deed),
}

#[derive(Resource)]
pub struct Gators {
    pub pack: Pack,
    pub tasks: Tasks,
    models: Models,
    steps: Steps,
    batch: Batch,
    mesh: Handle<Mesh>,
    told: Told,
    // What was noticed last.
    hero: Option<Hero>,
    movers: Vec<Mover>,
    flames: Vec<Vec3>,
    burning: Vec<(Vec3, f32)>,
    /// The roof or the deck under the player, and its yaw.
    ride: Option<(Vec3, f32)>,
    offered: Option<(String, Ask)>,
    /// The arm was out in the last frame.
    swings: bool,
    mission: bool,
    maud: Post,
    boat: Option<Boat>,
    map: f32,
}
impl Default for Gators {
    fn default() -> Gators {
        Gators {
            pack: Pack::new(SEED),
            tasks: Tasks::default(),
            models: Models::default(),
            steps: Steps::default(),
            batch: Batch::new(POINTS),
            mesh: Handle::default(),
            told: Told::default(),
            hero: None,
            movers: Vec::new(),
            flames: Vec::new(),
            burning: Vec::new(),
            ride: None,
            offered: None,
            swings: false,
            mission: false,
            maud: Post::default(),
            boat: None,
            map: 0.0,
        }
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
}
impl World<'_> {
    fn sensed<T>(&self, hero: Option<Hero>, movers: &[Mover], flames: &[Vec3], then: impl FnOnce(&Senses) -> T) -> T {
        let water = |p: Vec2| self.swell.0.as_ref().map_or_else(|| still(p), |s| s(p));
        let sky = self.weather.as_ref();
        then(&Senses {
            solids: &self.town.solids,
            water: &water,
            eye: self.view.eye,
            hero,
            movers,
            flames,
            day: self.clock.day,
            hour: self.clock.hour,
            rain: sky.map_or(0.0, |w| w.rain),
            cloud: sky.map_or(0.0, |w| w.cloud),
        })
    }
}
/// Without the game's own water it is flat.
fn still(p: Vec2) -> f32 {
    if marsh(p) || p.x > 700.0 {
        SEA
    } else if ((p - LAKE.0) / LAKE.1).length() < 1.0 {
        -0.25
    } else {
        -100.0
    }
}

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut gators: ResMut<Gators>) {
    gators.mesh = mesh::spawn(&mut commands, &mut meshes).1;
}

fn settle(town: Res<Town>, mut gators: ResMut<Gators>) {
    if town.is_changed() {
        gators.pack.settle(&town.solids);
    }
}

/// Also while the game stands still: a mission may end in the menu, when another game is loaded.
fn missions(mut started: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>, mut gators: ResMut<Gators>) {
    let (over, new) = (ended.read().count() > 0, started.read().count() > 0);
    if over || new {
        gators.mission = new;
    }
}

type MeRow = (Entity, &'static Body, &'static Act, Has<Dead>, Option<&'static Seated>);

#[derive(SystemParam)]
struct Around<'w, 's> {
    me: Query<'w, 's, MeRow, With<Player>>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle, Option<&'static OffRoad>), Without<Person>>,
    shots: MessageReader<'w, 's, Fired>,
    alarms: MessageReader<'w, 's, Alarm>,
    fires: MessageReader<'w, 's, Effect>,
}

fn notice(near: &mut Around, eye: Vec3, wet: bool, busy: bool, dt: f32, g: &mut Gators) {
    (g.hero, g.ride) = (None, None);
    g.movers.clear();
    let mut me = None;
    if let Ok((entity, body, act, dead, seated)) = near.me.single() {
        me = Some(entity);
        if !dead {
            let held = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::GetIn | Act::GetOut);
            let on_foot = seated.is_none();
            let cuffed = matches!(act, Act::Cuffed);
            g.hero = Some(Hero { at: body.at, yaw: body.yaw, on_foot, swims: wet && on_foot, busy: busy || held, cuffed });
        }
        // A blow counts once, when the arm goes out.
        let swings = matches!(act, Act::Punch(_) | Act::Swing(_)) && seated.is_none();
        if swings && !g.swings {
            let at = body.at + lift(ahead(body.yaw) * ARM, 0.4);
            g.pack.blow(at, matches!(act, Act::Swing(_)), &mut g.told);
        }
        g.swings = swings;
    }
    for (body, car, kind) in &near.cars {
        if flat(body.at).distance_squared(flat(eye)) > CARS_NEAR * CARS_NEAR {
            continue;
        }
        let player = me.is_some() && car.seats.contains(&me);
        let boat = kind == Some(&OffRoad::Boat);
        if kind != Some(&OffRoad::Aircraft) {
            let velocity = flat(body.velocity);
            g.movers.push(Mover { at: body.at, yaw: body.yaw, velocity, half: body.half, boat, lamps: car.lights, player });
        }
        if player && g.hero.is_some_and(|h| !h.on_foot) {
            // On the roof of a car, on the foredeck of a boat.
            let up = if boat { 0.55 } else { (2.0 * body.half.y).min(2.6) };
            g.ride = Some((body.at + lift(ahead(body.yaw) * if boat { 0.62 * body.half.z } else { 0.0 }, up), body.yaw));
        }
    }
    for e in near.fires.read().filter(|e| e.kind == Fx::Flame && e.at.distance_squared(eye) < 60.0 * 60.0).take(8) {
        match g.burning.iter_mut().find(|b| b.0.distance_squared(e.at) < 1.0) {
            Some(b) => *b = (e.at, BURNS),
            None => g.burning.push((e.at, BURNS)),
        }
    }
    g.burning.retain_mut(|b| {
        b.1 -= dt;
        b.1 > 0.0
    });
    g.flames.clear();
    g.flames.extend(g.burning.iter().map(|b| b.0));
}

fn think(
    world: World,
    (pressed, wet, season): (Res<Pressed>, Res<InWater>, Res<Season>),
    mut gators: ResMut<Gators>,
    (mut prompt, mut gripped, mut backs): (ResMut<Prompt>, ResMut<Gripped>, ResMut<Backs>),
    mut near: Around,
    mut quarry: MessageWriter<Quarry>,
) {
    let g = &mut *gators;
    let (dt, eye) = (world.clock.dt, world.view.eye);
    // The phone does not open its jaws.
    let busy = g.mission || pressed.focus != Focus::Game && g.pack.holder().is_none();
    notice(&mut near, eye, wet.0, busy, dt, g);

    // Shots, one by one, so that the hunt knows whose they were.
    let far = |p: Vec3| p.distance_squared(eye) > 250.0 * 250.0;
    for f in near.shots.read() {
        if g.pack.all.is_empty() || far(f.from) {
            continue;
        }
        if let Some(hit) = g.pack.shot(f.from, f.to, |kind| season.is_open(kind), world.clock.day, &mut g.told)
            && !hit.defence
        {
            let q = Quarry { kind: hit.name, id: hit.id, size: hit.length, at: hit.at, by: Some(f.by), state: Bag::Hit };
            quarry.write(q);
            if hit.dead {
                if let Some(g) = g.pack.get_mut(hit.id).filter(|_| near.me.single().is_ok_and(|m| m.0 == f.by)) {
                    g.prize = true;
                }
                quarry.write(Quarry { state: Bag::Dead, ..q });
            }
        }
    }
    for a in near.alarms.read() {
        let reach = match a.kind {
            AlarmKind::Gunshot => SHOT,
            AlarmKind::Blast => BLAST,
            AlarmKind::Horn | AlarmKind::Crash => HORN,
            _ => continue,
        };
        g.pack.hears(a.at, reach);
    }

    let n = g.steps.take(dt);
    let (pack, tasks, told, models) = (&mut g.pack, &mut g.tasks, &mut g.told, &g.models);
    let maud = g.maud.stands;
    g.offered = world.sensed(g.hero, &g.movers, &g.flames, |s| {
        for _ in 0..n {
            tasks.step(s, pack, g.ride, told);
            pack.step(models, s, told, STEP);
        }
        if pack.holder().is_some() {
            let text = format!("E  BREAK FREE · {} OF {PRESSES}", pack.presses);
            prompt.offer(HELD_RANK, text.clone());
            return Some((text, Ask::BreakFree));
        }
        if let Some((rank, text, deed)) = tasks.offer(s, pack, maud) {
            prompt.offer(rank, text);
            return Some((text.to_string(), Ask::Do(deed)));
        }
        if let Some(words) = s.hero.filter(|h| h.on_foot && !h.busy).and_then(|h| pack.reads(&h)) {
            prompt.offer(BOARD_RANK, words);
        }
        None
    });

    // It has a leg: where the player was then, they stay.
    let held = pack.holder().and(g.hero).map(|h| gripped.0.filter(|p| p.distance(h.at) < REACH).unwrap_or(h.at));
    gripped.set_if_neq(Gripped(held));
    if !pack.all.is_empty() || backs.all().iter().any(|b| b.0 == US) || pack.boards.iter().any(|b| b.at.distance(eye) < 60.0) {
        backs.set(US, pack.solids(models, eye));
    }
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
fn answer(
    world: World,
    (pressed, prompt, wet): (Res<Pressed>, Res<Prompt>, Res<InWater>),
    mut gators: ResMut<Gators>,
    mut snaps: MessageReader<Snapped>,
    me: Query<(Entity, Option<&Health>), With<Player>>,
    mut out: Out,
) {
    let g = &mut *gators;
    let key = pressed.focus == Focus::Game && pressed.now(Action::Interact);
    let ours = g.offered.take().filter(|(text, _)| key && prompt.text == *text).map(|o| o.1);
    match ours {
        Some(Ask::BreakFree) => g.pack.press(&mut g.told),
        Some(Ask::Do(deed)) => {
            let (tasks, pack, told) = (&mut g.tasks, &mut g.pack, &mut g.told);
            world.sensed(g.hero, &g.movers, &g.flames, |s| tasks.act(deed, s, pack, told));
        }
        None => {}
    }
    if snaps.read().count() > 0 {
        g.tasks.snapped(&world.town.solids, world.view.eye, world.view.forward, &g.pack, &mut g.told);
    }

    for news in g.told.0.drain(..) {
        match news {
            News::Sound { name, at, volume, pitch } => {
                out.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
            }
            News::Splash { at, size } => _ = out.effects.write(Effect { kind: Fx::Splash, at, way: Vec3::Y, size }),
            News::Dust { at, size } => _ = out.effects.write(Effect { kind: Fx::Dust, at, way: Vec3::Y, size }),
            News::Tell(text) => _ = out.notices.write(Notice { text, big: false, answer: false }),
            News::Reply(text) => _ = out.notices.write(Notice { text, big: false, answer: true }),
            News::Speak(text) => {
                let seconds = 2.5 + text.len() as f32 * 0.045;
                out.says.write(Say { who: "Maud Crickett".into(), text, seconds, kind: Spoken::Street });
            }
            News::Pay { amount, why } => _ = out.pay.write(Pay { amount, why: why.into() }),
            News::Bite { at, amount, push, last } => {
                let Ok((who, health)) = me.single() else { continue };
                // The first bites are a warning, however deep they go.
                let amount = health.map_or(0.0, |h| if last { amount } else { amount.min(h.now - SPARED) });
                // In the water nobody is knocked over.
                let (how, push) = if wet.0 || push == Vec3::ZERO { (Harm::Fall, Vec3::ZERO) } else { (Harm::Blunt, push) };
                if amount > 0.0 {
                    out.hurts.write(Hurt { who, by: None, amount, how, at, push });
                }
            }
        }
    }
}

/// The hunt says where a dead one is, and when it is gone.
fn hunted(mut hauls: MessageReader<DeadGame>, mut quarry: MessageReader<Quarry>, mut gators: ResMut<Gators>) {
    for h in hauls.read().filter(|h| h.kind == "alligator") {
        gators.pack.haul(h.id, h.at, h.yaw, h.hidden);
    }
    for q in quarry.read().filter(|q| q.state == Bag::Taken && q.kind == "alligator") {
        gators.pack.taken(q.id);
    }
}

/// Only what is done is saved. After loading, everybody is new.
fn saves(
    mut gators: ResMut<Gators>,
    mut parts: ResMut<SaveParts>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    owners: Query<&Owner>,
    mut commands: Commands,
) {
    if saving.read().count() > 0
        && let Ok(done) = serde_json::to_value(gators.tasks.done)
    {
        parts.0.insert(US.into(), done);
    }
    if restored.read().count() == 0 {
        return;
    }
    let done = parts.0.get(US).and_then(|v| serde_json::from_value::<Done>(v.clone()).ok()).unwrap_or_default();
    let g = &mut *gators;
    g.tasks = Tasks::new(done);
    g.pack.anew(SEED);
    // Whatever was going on is not going on in the other game.
    (g.mission, g.offered) = (false, None);
    g.told.0.clear();
    let ours = [g.maud.entity.take(), g.boat.take().map(|b| b.entity)];
    for e in ours.into_iter().flatten().filter(|e| owners.get(*e).is_ok_and(|o| o.0 == US)) {
        commands.entity(e).try_despawn();
    }
}

fn marks_on_the_map(clock: Res<Clock>, mut gators: ResMut<Gators>, mut blips: ResMut<Blips>) {
    let g = &mut *gators;
    g.map -= clock.dt;
    if g.map > 0.0 {
        return;
    }
    g.map = 0.5;
    let marks = [("gators/maud", Some(flat(MAUD)), BlipIcon::Shop, false), ("gators/stray", g.tasks.mark(&g.pack), BlipIcon::Goal, true)];
    for (key, at, icon, far) in marks {
        match at {
            Some(p) if !g.mission => _ = blips.0.insert(key.into(), Blip { at: lift(p, 0.0), icon, far }),
            _ => _ = blips.0.remove(key),
        }
    }
}

fn show((view, clock): (Res<View>, Res<Clock>), mut gators: ResMut<Gators>, mut meshes: ResMut<Assets<Mesh>>) {
    let g = &mut *gators;
    let near = !g.pack.all.is_empty() || g.pack.boards.iter().any(|b| b.at.distance_squared(view.eye) < 140.0 * 140.0);
    if near {
        let eye = Eye { at: view.eye, forward: view.forward, time: (clock.seconds % 3600.0) as f32 };
        let dark = !(5.5..20.5).contains(&clock.hour);
        let light = Light { dark, movers: &g.movers, on_foot: g.hero.filter(|h| h.on_foot).map(|h| h.at) };
        draw::all(&g.pack, &g.models, &eye, &light, g.steps.share(), &mut g.batch);
    }
    mesh::fill(&mut meshes, &g.mesh, &mut g.batch);
}
