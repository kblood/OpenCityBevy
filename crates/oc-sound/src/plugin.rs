//! Joins the rules to the game through `oc-contract`: reads the facts of the frame and turns them into voices.

mod bank;
mod voices;

use crate::ambience::{self, Around, Character, Districts};
use crate::desk::{self, BLOCK, Clip, Command, Desk, OPEN};
use crate::drive::{self, Engine, Make};
use crate::guitar;
use crate::guns::{self, Gun};
use crate::mix::{self, Duck, Ear, Place};
use crate::radio::{self, News, Station};
use crate::stage::{Scene, Spec, Stage};
use crate::steps::{self, Foot, Ground, Walker};
use crate::synth::{self, Chance};
use crate::table::{self, Sound, Takes};
use crate::wants::{Group, Hum, Inside, Lightning, Muted, OwnHorn, RadioNews, RadioNow, Room, Score, Tank, Volumes, Wields};
use bank::Bank;
use bevy::audio::{AddAudioSource, AudioPlayer, AudioPlugin, AudioSink, AudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use oc_contract::*;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Add it after `DefaultPlugins`, from which core must take out Bevy's `AudioPlugin`: that one opens the sound device as soon
/// as it is added, and here it is added only when something may be heard.
pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        let quiet = quiet(app.world());
        if !quiet {
            if !app.is_plugin_added::<AudioPlugin>() {
                app.add_plugins(AudioPlugin::default());
            }
            app.add_audio_source::<CityMix>().add_systems(Startup, open);
        } else if app.is_plugin_added::<AudioPlugin>() {
            error!("sound is muted, but Bevy's AudioPlugin has already opened the sound device; leave it out of DefaultPlugins");
        }
        app.init_resource::<Volumes>()
            .init_resource::<RadioNow>()
            .init_resource::<Inside>()
            .init_resource::<Tank>()
            .init_resource::<Score>()
            .add_message::<Lightning>()
            .add_message::<RadioNews>()
            .add_message::<Utter>()
            .insert_resource(Studio::new(quiet))
            .init_resource::<voices::Talk>()
            .add_systems(
                Update,
                (listen, answer, cars, steps, pastimes, voices::overhear, voices::speak, city, car_radio, score, send)
                    .chain()
                    .in_set(Phase::Show),
            );
    }
}

/// Whether this run may not make a sound: tests, smokes, or when asked.
fn quiet(world: &World) -> bool {
    world.contains_resource::<Muted>()
        || std::env::var_os("OPENCITY_MUTE").is_some_and(|v| !v.is_empty() && v != "0")
        || std::env::args().any(|a| plays_by_itself(&a))
}

/// The arguments of runs without a person at the keys.
fn plays_by_itself(argument: &str) -> bool {
    ["--smoke", "--window-check", "--headless", "--bot"].contains(&argument)
}

// ---- the way to the sound device ----------------------------------------------------------------------------------------

type Queue = Arc<Mutex<Vec<Command>>>;

/// The whole game is one endless sound to Bevy.
#[derive(Asset, TypePath, Clone, Default)]
struct CityMix(Queue);

#[derive(Resource)]
struct Output(Queue);

struct MixSource {
    queue: Queue,
    desk: Desk,
    block: [f32; BLOCK * 2],
    at: usize,
}
impl Decodable for CityMix {
    type Decoder = MixSource;
    fn decoder(&self) -> MixSource {
        MixSource { queue: self.0.clone(), desk: Desk::default(), block: [0.0; BLOCK * 2], at: BLOCK * 2 }
    }
}
impl Iterator for MixSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.at == self.block.len() {
            // Never waits for the game: what is not there now comes with the next block.
            if let Ok(mut queue) = self.queue.try_lock() {
                queue.drain(..).for_each(|c| self.desk.obey(c));
            }
            self.desk.render(&mut self.block);
            self.at = 0;
        }
        self.at += 1;
        Some(self.block[self.at - 1])
    }
}
impl Source for MixSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).expect("not 0")
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(desk::RATE).expect("not 0")
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

fn open(mut commands: Commands, mut studio: ResMut<Studio>, mut mixes: ResMut<Assets<CityMix>>, server: Res<AssetServer>) {
    let mix = CityMix::default();
    commands.insert_resource(Output(mix.0.clone()));
    commands.spawn(AudioPlayer(mixes.add(mix)));
    studio.bank.open(&server);
}

// ---- the studio ---------------------------------------------------------------------------------------------------------

/// Holders of lasting sounds that are not entities.
const CITY: u64 = u64::MAX;
const RADIO: u64 = u64::MAX - 100;
/// Of `CITY`, after its layers.
const UNDER: u8 = 100;
const BREATH: u8 = 101;
const SCORE: u8 = 102;
/// The first of the rooms.
const ROOM: u8 = 110;

#[derive(Resource)]
struct Studio {
    stage: Stage,
    bank: Bank,
    ear: Ear,
    duck: Duck,
    dice: Chance,
    /// Real seconds since the start, and this frame's.
    now: f64,
    dt: f32,
    paused: bool,
    player: Option<Entity>,
    /// The car the player sits in.
    ride: Option<(Entity, Make)>,
    /// Whether that car has a radio.
    radio: bool,
    /// The player's head is under water.
    under: bool,
    /// The room the player is or was in, and how much of its tone is heard.
    room: (Room, f32),
    /// Until when somebody's words are on the screen.
    talk: f64,
    /// How much the engines near by drown one's own steps, 0 to 1.
    roar: f32,
    /// The radio's clock, seconds since 1970; `None` for the real one.
    wall: Option<f64>,
    /// The last take of each sound.
    takes: HashMap<&'static str, usize>,
    /// What was played a moment ago, so that two systems telling of one event are heard once.
    recent: Vec<(&'static str, Vec3, f64)>,
    unknown: HashSet<String>,
}

impl Studio {
    fn new(quiet: bool) -> Studio {
        Studio {
            stage: Stage::default(),
            bank: Bank::new(quiet),
            ear: Ear::default(),
            duck: Duck::default(),
            dice: Chance(1704),
            now: 0.0,
            dt: 0.0,
            paused: false,
            player: None,
            ride: None,
            radio: false,
            under: false,
            room: (Room::Shop, 0.0),
            talk: 0.0,
            roar: 0.0,
            wall: None,
            takes: HashMap::new(),
            recent: vec![],
            unknown: HashSet::new(),
        }
    }

    /// A voice for a sound; `None` while its clip is still loading. `at` is `None` for what is all around the player.
    fn spec(&mut self, sound: &'static Sound, at: Option<Vec3>, gain: f32, pitch: f32) -> Option<Spec> {
        let clip = match sound.takes {
            Takes::Files(path, 1) => self.bank.clip(path),
            Takes::Files(path, takes) => {
                let take = guns::pick_take(takes, self.takes.get(sound.name).copied(), self.dice.unit());
                self.takes.insert(sound.name, take);
                self.bank.clip(&path.replace('#', &(take + 1).to_string()))
            }
            Takes::Made(_) => self.bank.clip(sound.name),
        }?;
        let mut vary = || 1.0 + sound.jitter * (self.dice.unit() * 2.0 - 1.0);
        Some(Spec {
            rank: if at.is_none() { sound.rank.max(3) } else { sound.rank },
            gain: sound.gain * gain * vary(),
            pitch: pitch * vary(),
            place: at.filter(|_| sound.reach > 0.0).map(|at| Place {
                carry: sound.carry,
                end: sound.end,
                ..Place::new(at, sound.near, sound.reach)
            }),
            looped: sound.looped,
            always: !sound.looped && sound.reach == 0.0,
            ..Spec::new(sound.name, clip, sound.group)
        })
    }

    /// True the first time something happens, false when the same is told again at once.
    fn first(&mut self, name: &'static str, at: Vec3) -> bool {
        let now = self.now;
        self.recent.retain(|(.., t)| now - t < 0.13);
        let first = !self.recent.iter().any(|(n, p, _)| *n == name && p.distance(at) < 3.0);
        self.recent.push((name, at, now));
        first
    }

    fn play(&mut self, name: &str, at: Option<Vec3>, gain: f32, pitch: f32) {
        self.play_late(name, at, gain, pitch, 0.0);
    }

    fn play_late(&mut self, name: &str, at: Option<Vec3>, gain: f32, pitch: f32, delay: f32) {
        let Some(sound) = table::sound(name) else { return };
        // What has no place in the world is in the ear, wherever it was asked for.
        let place = at.filter(|_| sound.reach > 0.0).unwrap_or(self.ear.at);
        let far = sound.reach > 0.0 && place.distance(self.ear.at) > sound.end;
        if far || !self.first(sound.name, place) || !self.stage.has_room(sound.name, None, sound.most) {
            return;
        }
        if let Some(spec) = self.spec(sound, at, gain, pitch) {
            self.stage.play(spec, delay);
        }
    }

    /// Keeps a lasting sound going for this frame.
    fn hold(&mut self, key: (u64, u8), name: &str, at: Option<Vec3>, gain: f32, pitch: f32, fade: f32) {
        self.hold_through(key, name, at, gain, pitch, fade, OPEN);
    }

    fn hold_through(&mut self, key: (u64, u8), name: &str, at: Option<Vec3>, gain: f32, pitch: f32, fade: f32, cutoff: f32) {
        let sound = table::sound(name).filter(|s| self.stage.has_room(s.name, Some(key), s.most));
        if let Some(mut spec) = sound.and_then(|s| self.spec(s, at, gain, pitch)) {
            // Two cars with the same loop must not run in step.
            spec.from = Chance(key.0 ^ key.1 as u64).unit() * spec.clip.seconds();
            spec.cutoff = cutoff;
            self.stage.hold(key, spec, fade);
        }
    }

    /// As `hold`, but it begins at a moment of its clip.
    fn hold_from(&mut self, key: (u64, u8), name: &str, at: Option<Vec3>, gain: f32, pitch: f32, from: f32, fade: f32) {
        if let Some(spec) = table::sound(name).and_then(|s| self.spec(s, at, gain, pitch)) {
            // It does not begin anew when the game's clock is a little behind.
            let looped = spec.looped && from == 0.0;
            self.stage.hold(key, Spec { from, looped, ..spec }, fade);
        }
    }

    fn shoot(&mut self, gun: &'static Gun, from: Vec3, own: bool, town: Option<&Town>) {
        self.first("shot", from);
        // Walls round about give the echo.
        let street = town.map_or(0.5, |town| {
            let walls = (0..6).filter(|i| {
                let way = Quat::from_rotation_y(*i as f32 * std::f32::consts::FRAC_PI_3) * Vec3::X;
                town.solids.sweep(from.with_y(from.y.max(1.5)), way, 45.0, 0.1) < 45.0
            });
            walls.count() as f32 / 6.0
        });
        let distance = from.distance(self.ear.at);
        let Some(shot) = guns::shot(gun, distance, own, street) else { return };
        for (i, name) in [gun.crack, gun.body, gun.mechanism, "echo"].into_iter().enumerate() {
            if shot.gains[i] < 0.004 {
                continue;
            }
            let at = (!own).then_some(from);
            let Some(mut spec) = table::sound(name).and_then(|s| self.spec(s, at, shot.gains[i], 1.0)) else { continue };
            // The gains already know the distance.
            spec.place = at.map(|at| Place::new(at, 1e5, 2e5));
            if name == "echo" {
                spec.cutoff = shot.echo_cutoff;
                spec.pitch *= shot.echo_pitch;
                spec.blocked = guns::ECHO_WALL;
            } else {
                spec.cutoff = shot.cutoff;
            }
            self.stage.play(spec, shot.delay + if i == 2 { 0.03 } else { 0.0 });
        }
        if distance < 60.0 {
            self.duck.press(0.7, 0.25);
        }
    }

    /// An explosion, and later its echo.
    fn blast(&mut self, at: Vec3, size: f32) {
        let distance = at.distance(self.ear.at);
        let delay = distance / mix::SPEED_OF_SOUND;
        self.play_late("blast", Some(at), size.clamp(0.4, 1.0), 1.15 - 0.15 * size.clamp(0.0, 1.5), delay);
        if distance < 90.0 {
            self.duck.press(0.35, 1.2);
        }
    }
}

// ---- systems, in their order --------------------------------------------------------------------------------------------

/// Where the player hears from.
fn listen(
    mut studio: ResMut<Studio>,
    time: Res<Time<Real>>,
    clock: Res<Clock>,
    view: Res<View>,
    sources: Option<Res<Assets<AudioSource>>>,
    player: Query<(Entity, &Body, Option<&Seated>), With<Player>>,
    cars: Query<(&Body, &Vehicle)>,
    (inside, tank, filming): (Res<Inside>, Res<Tank>, Option<Res<Filming>>),
) {
    let studio = &mut *studio;
    studio.dt = time.delta_secs().min(0.1);
    studio.now += studio.dt as f64;
    studio.paused = clock.dt == 0.0;
    studio.duck.step(studio.dt);
    studio.bank.step(sources.as_deref());

    let me = player.iter().next();
    studio.player = me.map(|(e, ..)| e);
    // A sequence is heard from its camera.
    let filming = filming.is_some_and(|f| f.on);
    let me = me.filter(|_| !filming);
    let ride = me.and_then(|(_, _, seated)| seated).and_then(|s| Some((s.car, cars.get(s.car).ok()?)));
    studio.ride = ride.map(|(e, (_, v))| (e, Make::of(&v.model)));
    studio.radio = ride.is_some_and(|(_, (_, v))| drive::has_radio(&v.model));
    let body = ride.map(|(_, (b, _))| b).or(me.map(|(_, b, _)| b));
    let ear = &mut studio.ear;
    // The player's place and the camera's direction: what is near the figure is near the ear, and left on the screen is left.
    (ear.at, ear.velocity) = body.map_or((view.eye, Vec3::ZERO), |b| (b.at + Vec3::Y * 1.6, b.velocity));
    let right = view.forward.cross(Vec3::Y).normalize_or_zero();
    if right != Vec3::ZERO {
        ear.right = right;
    }
    // Under water everything is as dull as in a closed car. Waves do not count, so there is some room to the still water.
    let under = studio.ride.is_none() && steps::depth(ear.at) > if studio.under { 0.0 } else { 0.25 };
    let closed = under || matches!(studio.ride, Some((_, Make::Car)));
    let room = (inside.low, inside.high);
    ear.room = Some(room).filter(|room| !closed && mix::within(ear.at, *room));
    let shelter = if closed {
        1.0
    } else if ear.room.is_some() {
        WALLS
    } else {
        0.0
    };
    ear.shelter = ambience::approach(ear.shelter, shelter, studio.dt, 0.25);
    ear.under = ambience::approach(ear.under, under as u8 as f32, studio.dt, 0.15);
    // The tone of the room comes and goes at its door.
    let (kind, tone) = &mut studio.room;
    let here = ear.room.is_some();
    if here && *kind != inside.kind {
        (*kind, *tone) = (inside.kind, 0.0);
    }
    *tone = ambience::approach(*tone, here as u8 as f32, studio.dt, 0.5);
    let (kind, tone) = studio.room;
    studio.ear.house = tone;
    if tone > 0.01 {
        let name = match kind {
            Room::Diner => "room_diner",
            Room::Bank => "room_bank",
            Room::Barber => "room_barber",
            Room::Garage => "room_garage",
            Room::Shop => "room_shop",
        };
        studio.hold((CITY, ROOM + kind as u8), name, None, tone, 1.0, 0.5);
    }
    if under != studio.under {
        studio.under = under;
        studio.play(if under { "dive" } else { "stroke" }, None, 1.0, 1.0);
    }
    if under {
        studio.hold((CITY, UNDER), "underwater", None, 1.0, 1.0, 0.3);
        if tank.0 {
            // Whoever swims hard breathes a little faster.
            let pitch = 1.0 + 0.08 * (studio.ear.velocity.length() / 2.0).min(1.0);
            studio.hold_from((CITY, BREATH), "breath_tank", None, 1.0, pitch, 0.0, 0.3);
        }
    }
}

/// How much of the street a room keeps out; a closed car is 1.
const WALLS: f32 = 0.85;

#[derive(SystemParam)]
struct Facts<'w, 's> {
    play: MessageReader<'w, 's, PlaySound>,
    effect: MessageReader<'w, 's, Effect>,
    struck: MessageReader<'w, 's, Struck>,
    fired: MessageReader<'w, 's, Fired>,
    alarm: MessageReader<'w, 's, Alarm>,
    pay: MessageReader<'w, 's, Pay>,
    notice: MessageReader<'w, 's, Notice>,
    say: MessageReader<'w, 's, Say>,
    started: MessageReader<'w, 's, MissionStarted>,
    ended: MessageReader<'w, 's, MissionEnded>,
    setback: MessageReader<'w, 's, Setback>,
}

/// What `answer` remembers from the last frame.
#[derive(Default)]
struct Before {
    stars: u8,
    menu: (String, usize),
    shots: HashMap<Entity, f64>,
    /// The last splash: where, how big and when.
    splash: (Vec3, f32, f64),
}

/// The sound of water thrown up, by its size.
fn splash(size: f32) -> (&'static str, f32) {
    match size {
        ..0.2 => ("drip", 1.0),
        ..0.42 => ("stroke", 1.0),
        ..1.1 => ("splash", size),
        _ => ("plunge", (size / 2.0).clamp(0.6, 1.0)),
    }
}

/// Turns the facts of the frame into short sounds. Blows, falls and reloads are not among them: combat asks for those by name.
fn answer(
    mut studio: ResMut<Studio>,
    mut facts: Facts,
    mut before: Local<Before>,
    town: Option<Res<Town>>,
    held: Res<Held>,
    menu: Res<Menu>,
    wanted: Res<Wanted>,
    armed: Query<(Option<&Wields>, Option<&Seated>, Has<Muffled>)>,
    vehicles: Query<(&Body, &Vehicle)>,
) {
    let studio = &mut *studio;
    let town = town.as_deref();

    // Facts first, wishes last: a wish for a sound that a fact has already made is then left out.
    for shot in facts.fired.read() {
        let now = studio.now;
        // A shotgun sends one of these for each pellet.
        let pellet = before.shots.insert(shot.by, now).is_some_and(|t| now - t < 0.03);
        let own = studio.player == Some(shot.by);
        if !pellet {
            let (hand, seat, quiet) = armed.get(shot.by).unwrap_or_default();
            // Whoever shoots from an army vehicle stands at its gun; the player has their own in hand.
            let mounted = seat.and_then(|s| vehicles.get(s.car).ok()).map(|(_, v)| v.model.as_str()).filter(|m| m.starts_with("army_"));
            let weapon = if own { held.weapon.as_str() } else { mounted.or(hand.map(|w| w.0)).unwrap_or_default() };
            studio.shoot(guns::in_hand(weapon, quiet), shot.from, own, town);
        }
        let (name, gain) = match shot.hit {
            Some(e) if !vehicles.contains(e) => ("body", 0.6),
            _ if vehicles.iter().any(|(car, _)| car.at.distance(shot.to) < 2.8) => ("metal_light", 0.8),
            _ => ("stone", 0.8),
        };
        studio.play_late(name, Some(shot.to), gain, 1.2, shot.from.distance(shot.to) / 400.0);
    }
    let now = studio.now;
    before.shots.retain(|_, t| now - *t < 1.0);
    for e in facts.effect.read() {
        match e.kind {
            Fx::Blast => studio.blast(e.at, e.size),
            Fx::Glass => studio.play(if e.size > 0.6 { "glass_large" } else { "glass_small" }, Some(e.at), 1.0, 1.0),
            Fx::Splash => {
                // The wind of a rotor and a fire hose send a stream of them.
                let (at, size, then) = before.splash;
                if at.distance(e.at) > 15.0 || studio.now - then > 0.4 || e.size > size * 1.5 {
                    before.splash = (e.at, e.size, studio.now);
                    let (name, gain) = splash(e.size);
                    studio.play(name, Some(e.at), gain, 1.0);
                }
            }
            _ => {}
        }
    }
    for a in facts.alarm.read() {
        match a.kind {
            AlarmKind::Blast => studio.blast(a.at, 1.0),
            // A vehicle's siren sounds for as long as it is on; this is a guarded place.
            AlarmKind::Siren if a.by.is_none() && studio.stage.count("alarm") == 0 => studio.play("alarm", Some(a.at), 1.0, 1.0),
            _ => {}
        }
    }
    for s in facts.struck.read().filter(|s| s.speed > 1.0) {
        let gain = (s.speed / 12.0).clamp(0.3, 1.0);
        studio.play("body", Some(s.at), gain, 0.8);
        if s.speed > 5.0 {
            studio.play("metal_light", Some(s.at), gain * 0.6, 0.6);
        }
    }

    // Messages and menus.
    for m in facts.ended.read() {
        studio.play(if m.won { "won" } else { "lost" }, None, 1.0, 1.0);
        studio.duck.press(0.5, 1.5);
    }
    for _ in facts.setback.read() {
        studio.play("lost", None, 1.0, 0.9);
    }
    for _ in facts.started.read() {
        studio.play("chime", None, 1.0, 1.0);
    }
    for _ in facts.notice.read().filter(|n| n.big) {
        studio.play("chime", None, 0.7, 1.0);
    }
    for p in facts.pay.read().filter(|p| p.amount != 0) {
        // Under water it is something from the sea floor.
        let name = if studio.under && p.amount > 0 { "treasure" } else { "cash" };
        studio.play(name, None, if p.amount > 0 { 1.0 } else { 0.6 }, if p.amount > 0 { 1.0 } else { 0.8 });
    }
    if wanted.stars > before.stars {
        studio.play("scanner", None, 1.0, 1.0);
    }
    before.stars = wanted.stars;
    if menu.is_changed() {
        let (owner, chosen) = &before.menu;
        if *owner != menu.owner {
            studio.play(if menu.owner.is_empty() { "back" } else { "accept" }, None, 0.8, 1.0);
        } else if *chosen != menu.chosen && !menu.owner.is_empty() {
            studio.play("click", None, 1.0, 1.0);
        }
        before.menu = (menu.owner.clone(), menu.chosen);
    }
    for s in facts.say.read() {
        // The radio does not make way for itself.
        if studio.stage.count("radio") == 0 || radio_names().iter().all(|n| *n != s.who) {
            // Lines of a mission are all shown, one after the other; others are shown at once or not at all.
            let from = if s.kind == Spoken::Mission { studio.talk.max(studio.now) } else { studio.now };
            studio.talk = studio.talk.max(from + s.seconds as f64);
            let left = (studio.talk - studio.now) as f32;
            studio.duck.press(0.5, if s.kind == Spoken::Mission { left } else { s.seconds });
        }
    }

    for wish in facts.play.read() {
        let Some(sound) = table::find(&wish.name) else {
            if studio.unknown.insert(wish.name.clone()) {
                warn!("no sound is called {:?}", wish.name);
            }
            continue;
        };
        if let Some(gun) = sound.name.strip_prefix("crack_") {
            let from = wish.at.unwrap_or(studio.ear.at);
            if studio.first("shot", from) {
                studio.shoot(guns::gun(gun), from, wish.at.is_none(), town);
            }
        } else if sound.looped {
            warn_once!("{:?} lasts: put a Hum on the entity that makes it", sound.name);
        } else {
            // What carries across the city takes its time: the flash of a cannon comes first.
            let way = wish.at.filter(|_| sound.carry > 0.0).map_or(0.0, |at| at.distance(studio.ear.at));
            studio.play_late(sound.name, wish.at, wish.volume, wish.pitch, way / mix::SPEED_OF_SOUND);
        }
    }
}

fn radio_names() -> &'static [String] {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| radio::stations().into_iter().map(|s| s.name).collect())
}

/// What sound remembers of a vehicle.
#[derive(Default)]
struct Heard {
    /// Its model and what that is: some twenty words are looked for in the name, too much for every car in every frame.
    model: String,
    make: Make,
    engine: Engine,
    /// Seconds the engine stays on without a sign of a driver.
    on: f32,
    /// Seconds the horn still sounds.
    horn: f32,
    /// Seconds its alarm still howls.
    alarm: f32,
    speed: f32,
    crash: Option<(f64, f32)>,
    blink: f32,
}
impl Heard {
    fn make(&mut self, model: &str) -> Make {
        if self.model != model {
            (self.model, self.make) = (model.into(), Make::of(model));
        }
        self.make
    }
}

/// The parts of a vehicle that sound; engine loops take 0 to 6.
mod part {
    pub const ROLL: u8 = 10;
    pub const BRAKE: u8 = 11;
    pub const SKID: u8 = 12;
    pub const HORN: u8 = 13;
    pub const SIREN: u8 = 14;
    pub const FIRE: u8 = 15;
    pub const RUSH: u8 = 16;
    pub const HUM: u8 = 17;
    /// A helicopter from afar, or a second engine.
    pub const HUM2: u8 = 18;
    pub const SWIM: u8 = 19;
    pub const PATTER: u8 = 20;
    /// The first of a musician's pieces.
    pub const GUITAR: u8 = 21;
    pub const MEAL: u8 = 30;
    pub const VOICE: u8 = 31;
}

/// An engine without a driver in sight goes on this long: a car waiting at a light.
const IDLES: f32 = 20.0;

fn cars(
    mut studio: ResMut<Studio>,
    clock: Res<Clock>,
    weather: Res<Weather>,
    town: Option<Res<Town>>,
    mut got_in: MessageReader<GotIn>,
    mut got_out: MessageReader<GotOut>,
    mut crashes: MessageReader<Crash>,
    vehicles: Query<(Entity, &Body, &Vehicle, Option<&Pedals>)>,
    hums: Query<(Entity, Option<&Body>, Option<(&Transform, &GlobalTransform, Has<ChildOf>)>, &Hum, Option<&Vehicle>)>,
    (horns, cast, filming): (Query<&OwnHorn>, Query<(), With<Cast>>, Option<Res<Filming>>),
    mut known: Local<HashMap<Entity, Heard>>,
) {
    let studio = &mut *studio;
    let ride = studio.ride.map(|(e, _)| e);
    let place = |car: Entity, at: Vec3| (ride != Some(car)).then_some(at + Vec3::Y * 0.8);

    for m in got_in.read() {
        let Ok((_, body, vehicle, _)) = vehicles.get(m.car) else { continue };
        let (make, at) = (Make::of(&vehicle.model), place(m.car, body.at));
        if make == Make::Car {
            studio.play("door", at, 1.0, drive::door(&vehicle.model));
        }
        let heard = known.entry(m.car).or_default();
        if m.seat == 0 && drive::starts(&vehicle.model) {
            if heard.on <= 0.0 && m.pulled_out.is_none() {
                heard.engine.start();
                studio.play_late("starter", at, 1.0, if make == Make::Car { 1.0 } else { 1.25 }, 0.15);
            }
            heard.on = IDLES;
        }
    }
    for m in got_out.read() {
        let Ok((_, body, vehicle, _)) = vehicles.get(m.car) else { continue };
        let (make, at) = (Make::of(&vehicle.model), place(m.car, body.at));
        if make == Make::Car {
            studio.play_late("door", at, 1.0, 0.95 * drive::door(&vehicle.model), 0.35);
        }
        if let Some(heard) = known.get_mut(&m.car).filter(|h| vehicle.seats[0].is_none() && h.on > 0.0) {
            heard.on = 0.0;
            if drive::starts(&vehicle.model) {
                studio.play("shutdown", at, 1.0, if make == Make::Car { 1.0 } else { 1.25 });
            }
        }
    }
    for m in crashes.read() {
        let Ok((_, _, vehicle, _)) = vehicles.get(m.car) else { continue };
        let heard = known.entry(m.car).or_default();
        // Scraping along a wall sends one after another; only a much harder one breaks through.
        if heard.crash.is_some_and(|(t, speed)| studio.now - t < 0.35 && m.speed < speed * 1.5) {
            continue;
        }
        heard.crash = Some((studio.now, m.speed));
        let at = (ride != Some(m.car) && (m.other.is_none() || ride != m.other)).then_some(m.at);
        for (name, gain, pitch) in drive::crash(m.speed, Make::of(&vehicle.model)) {
            studio.play(name, at, gain, pitch);
        }
        if m.speed > 11.0 && m.at.distance(studio.ear.at) < 25.0 {
            studio.duck.press(0.6, 0.5);
        }
    }

    let filming = filming.map_or_else(default, |f| *f);
    let heard = |e: Entity| !filming.on || !filming.hides(cast.contains(e));
    // A siren is heard from much further away than an engine.
    let howl = table::sound("siren").map_or(0.0, |s| s.end);
    let flames = table::sound("fire").map_or(0.0, |s| s.end);
    let ear = studio.ear.at;
    let mut near: Vec<_> = vehicles
        .iter()
        .filter(|v| heard(v.0))
        .map(|v| (v.1.at.distance(ear), v))
        .filter(|(d, v)| *d < if v.2.siren { howl } else { 170.0 })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut engines, mut sirens, mut fires, mut skids) = (0, [0; 3], 0, 0);
    let mut roar = 0.0f32;
    for (distance, (car, body, vehicle, pedals)) in near {
        let own = ride == Some(car);
        let heard = known.entry(car).or_default();
        let (make, at) = (heard.make(&vehicle.model), place(car, body.at));
        let holder = car.to_bits();
        let speed = body.velocity.dot(Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()));
        let pitch = if own { 1.0 } else { mix::passing(&studio.ear, body.at, body.velocity) };

        // Traffic may drive without a person in the seat.
        let driven =
            vehicle.seats[0].is_some() || speed.abs() > 0.5 && matches!(vehicle.keeper, Keeper::Civilian | Keeper::Police | Keeper::Story);
        heard.on = if vehicle.shape <= 0.0 && vehicle.on_fire {
            0.0
        } else if driven {
            IDLES
        } else {
            (heard.on - clock.dt).max(0.0)
        };
        let pedals = pedals.copied().unwrap_or_default();
        let wheels = !matches!(make, Make::Boat | Make::Aircraft | Make::Horse);
        if !wheels && distance < 70.0 && speed.abs() > 0.5 {
            // The hull of a boat, the floats of a seaplane, or the wheels of an aircraft on the ground.
            let along = match ambience::water_level(body.at.xz()) {
                Some(level) if make == Make::Boat || (body.at.y - level).abs() < 0.8 => Some(drive::wash(speed)),
                None if body.at.y < 0.3 => Some(drive::roll(&vehicle.model, speed)),
                _ => None,
            };
            if let Some(l) = along {
                studio.hold((holder, part::ROLL), l.name, at, l.gain, l.pitch * pitch, 0.2);
            }
        }
        if wheels && engines < 6 && distance < 120.0 && (heard.on > 0.0 || make == Make::Bicycle) {
            engines += 1;
            if !own && make != Make::Bicycle {
                roar = roar.max(mix::falloff(distance, 5.0, 35.0));
            }
            let throttle = if pedals.drive != 0.0 || own {
                // Backwards is throttle too, once the car has stopped.
                if speed > 0.5 { pedals.drive.max(0.0) } else { pedals.drive.abs() }
            } else {
                let gained = if clock.dt > 0.0 { (speed - heard.speed) / clock.dt } else { 0.0 };
                (0.2 * (speed.abs() / 8.0).min(1.0) + gained.clamp(0.0, 3.0) * 0.25).min(1.0)
            };
            let mut layers: Vec<drive::Layer> = if make == Make::Bicycle {
                drive::bicycle_layers(speed, throttle).to_vec()
            } else {
                heard.engine.step(make, speed, throttle, clock.dt);
                let gain = heard.engine.gain();
                let (rpm, load) = (heard.engine.rpm, heard.engine.load);
                let mut layers = if let Some(heavy) = drive::heavy_layer(&vehicle.model, rpm) {
                    vec![heavy]
                } else if make == Make::Car {
                    drive::car_layers(&vehicle.model, rpm, load).to_vec()
                } else {
                    drive::motorcycle_layers(rpm, load).to_vec()
                };
                layers.iter_mut().for_each(|l| l.gain *= gain);
                layers
            };
            if !own && layers.len() > 2 {
                // Two loops are enough for a car that passes.
                let mut gains: Vec<f32> = layers.iter().map(|l| l.gain).collect();
                gains.sort_by(|a, b| b.total_cmp(a));
                layers.iter_mut().filter(|l| l.gain < gains[1]).for_each(|l| l.gain = 0.0);
            }
            for (i, l) in layers.iter().enumerate().filter(|(_, l)| l.gain > 0.01) {
                studio.hold((holder, i as u8), l.name, at, l.gain, l.pitch * pitch, 0.12);
            }
            if speed.abs() > 0.5 {
                let roll = drive::roll(&vehicle.model, speed);
                let gain = roll.gain * (1.0 + 0.5 * weather.wet) * if own && make == Make::Car { 0.6 } else { 1.0 };
                studio.hold((holder, part::ROLL), roll.name, at, gain, roll.pitch * pitch, 0.15);
            }
            let lever = (-pedals.drive).max(pedals.handbrake as u8 as f32);
            if make != Make::Car && speed > 0.3 && lever > if make == Make::Motorcycle { 0.8 } else { 0.05 } {
                let v = speed.min(10.0);
                studio.hold((holder, part::BRAKE), "brake_rub", at, lever * (v / 2.0).min(1.0), 0.8 + 0.04 * v, 0.12);
            }
        }
        heard.speed = speed;

        if skids < 3 && distance < 90.0 && matches!(make, Make::Car | Make::Motorcycle) && vehicle.model != "army_tracked" {
            let slide = drive::skid(body.velocity, body.yaw, pedals.drive, pedals.handbrake, weather.wet);
            if slide > 0.08 && town.as_ref().is_none_or(|t| matches!(steps::ground(&t.city, body.at), Ground::Road | Ground::Pavement)) {
                skids += 1;
                studio.hold((holder, part::SKID), "skid", at, slide, (0.85 + 0.3 * slide) * pitch, 0.12);
            }
        }
        let horn = horns.get(car).ok();
        if vehicle.horn || horn.is_some_and(|h| h.sounding) {
            heard.horn = heard.horn.max(drive::SHORTEST_HORN);
        }
        // A car that calls for its owner blinks, sounds its horn and has nobody at the wheel. Every other one has a real alarm.
        let calls = vehicle.horn && vehicle.blinker == 2 && vehicle.shape > 0.0 && (heard.alarm > 0.0 || vehicle.seats[0].is_none());
        if calls && Chance(holder).unit() < 0.5 {
            // Longer than the horn is quiet between two beats.
            heard.alarm = 0.8;
        }
        if heard.alarm > 0.0 {
            heard.alarm -= clock.dt;
            heard.horn = 0.0;
            studio.hold((holder, part::HORN), "car_alarm", at, 1.0, pitch, 0.09);
        } else if heard.horn > 0.0 {
            heard.horn -= clock.dt;
            let (name, own_pitch, gain) = horn.map_or_else(|| drive::horn(&vehicle.model), |h| (h.sound, h.pitch, h.volume));
            studio.hold((holder, part::HORN), name, at, gain, own_pitch * pitch, 0.09);
        }
        // A wreck is silent, whoever still switches its lights.
        if vehicle.siren && vehicle.shape > 0.0 {
            // Two police cars do not howl together.
            let apart = Chance(holder).unit() as f64 * 15.0;
            let (name, sweep) = drive::siren(&vehicle.model, clock.seconds + apart);
            // The police are heard whoever else is on the way, so each kind has two places of its own.
            let kind = match name {
                "siren" => 0,
                drive::BEEPER => 1,
                _ => 2,
            };
            if sirens[kind] < 2 {
                sirens[kind] += 1;
                studio.hold((holder, part::SIREN), name, at, 1.0, sweep * pitch, 0.1);
            }
        }
        if vehicle.on_fire && fires < 2 && distance < flames {
            fires += 1;
            studio.hold((holder, part::FIRE), "fire", at, 1.0, 1.0, 0.4);
        }
        if own {
            let rush = (speed / 45.0).powi(2).min(1.0);
            if rush > 0.02 {
                studio.hold((holder, part::RUSH), "wind", None, rush * if make == Make::Car { 0.6 } else { 1.2 }, 1.3, 0.3);
            }
            if vehicle.blinker != 0 {
                heard.blink -= clock.dt;
                if heard.blink <= 0.0 {
                    heard.blink = 0.38;
                    studio.play("click", None, 0.35, 0.7);
                }
            }
        }
    }
    known.retain(|car, _| vehicles.contains(*car));
    studio.roar = ambience::approach(studio.roar, roar, studio.dt, 0.4);

    let mut few = vec![];
    for (e, body, drawn, hum, vehicle) in hums.iter().filter(|h| heard(h.0)) {
        // What flies or only stands there, like a flare or a tram's cabin, has no body. A part of something else knows its place in the
        // world only from the last frame.
        let stands = drawn.map(|(own, world, part)| (if part { world.translation() } else { own.translation }, Vec3::ZERO));
        let Some((from, velocity)) = body.map(|b| (b.at, b.velocity)).or(stands) else { continue };
        let model = vehicle.map_or("", |v| v.model.as_str());
        let (name, factor) = drive::voice(model, hum.sound);
        let Some(sound) = table::sound(name).filter(|s| s.looped) else {
            if studio.unknown.insert(name.into()) {
                warn!("no lasting sound is called {name:?}");
            }
            continue;
        };
        let pitch = hum.pitch * factor * mix::passing(&studio.ear, from, velocity);
        if sound.most < u8::MAX {
            // Out of earshot it does not take one of the few places.
            let distance = from.distance(studio.ear.at);
            if distance <= sound.end {
                few.push((distance, e, sound, from, hum.volume, pitch));
            }
            continue;
        }
        let (key, at) = (e.to_bits(), Some(from + Vec3::Y));
        if name == "rotor" {
            // From afar only the thumps are left.
            let far = drive::far_share(from.distance(studio.ear.at));
            studio.hold((key, part::HUM2), "rotor_far", at, hum.volume * far, pitch, 0.3);
        } else if model.contains("twin") {
            // Two engines never run quite alike.
            studio.hold((key, part::HUM2), name, at, hum.volume * 0.7, pitch * 1.017, 0.3);
        }
        studio.hold((key, part::HUM), name, at, hum.volume, pitch, 0.3);
    }
    // The few places go to the nearest, not to whoever came first; cars that burn have theirs already.
    few.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (i, (_, e, sound, from, volume, pitch)) in few.iter().enumerate() {
        let nearer = few[..i].iter().filter(|n| n.2.name == sound.name).count() + if sound.name == "fire" { fires } else { 0 };
        if nearer < sound.most as usize {
            studio.hold((e.to_bits(), part::HUM), sound.name, Some(*from + Vec3::Y), *volume, *pitch, 0.3);
        }
    }
}

type Walking = (With<Person>, Without<Seated>, Without<Dead>);

fn steps(
    mut studio: ResMut<Studio>,
    clock: Res<Clock>,
    weather: Res<Weather>,
    pressed: Res<Pressed>,
    town: Option<Res<Town>>,
    people: Query<(Entity, &Body, Option<&Act>, Has<Cast>), Walking>,
    vehicles: Query<(&Body, &Vehicle)>,
    filming: Option<Res<Filming>>,
    mut walkers: Local<HashMap<Entity, Walker>>,
) {
    if clock.dt == 0.0 {
        return;
    }
    let ear = studio.ear.at;
    let filming = filming.map_or_else(default, |f| *f);
    let heard = people.iter().filter(|p| !filming.hides(p.3)).map(|p| (p.1.at.distance(ear), p));
    let mut near: Vec<_> = heard.filter(|(d, _)| *d < 22.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(8);
    walkers.retain(|e, _| near.iter().any(|(_, (n, ..))| n == e));
    for (_, (who, body, act, _)) in near {
        if matches!(act, Some(Act::Limp | Act::Sit)) {
            continue;
        }
        let own = studio.player == Some(who);
        if steps::depth(body.at) > steps::SWIMS {
            // Hard strokes splash by themselves; this is the water round everybody who swims.
            if !(own && studio.under) {
                let gain = 0.4 + 0.6 * (body.velocity.length() / 1.5).min(1.0);
                let at = (!own).then_some(body.at + Vec3::Y * 1.4);
                studio.hold((who.to_bits(), part::SWIM), "swim", at, gain, 1.0, 0.4);
            }
            continue;
        }
        let Some(foot) = walkers.entry(who).or_default().step(body.velocity, clock.dt) else { continue };
        let at = (!own).then_some(body.at + Vec3::Y * 0.1);
        let (gain, pitch) = match foot {
            // One's own walk is just heard in a quiet street and drowns in traffic.
            Foot::Step(gain) if own => {
                let sneaks = if pressed.is(Action::Crouch) { 0.3 } else { 1.0 };
                (steps::own(gain) * sneaks * (1.0 - 0.7 * studio.roar), 1.0)
            }
            Foot::Step(gain) => (gain, 1.0),
            Foot::Land(gain) => (gain.max(0.5) * 1.3, 0.8),
        };
        let ground = town.as_ref().map_or(Ground::Pavement, |t| steps::ground(&t.city, body.at));
        let on_car = |(car, v): (&Body, &Vehicle)| steps::on_car(body.at, car.at, car.yaw) && Make::of(&v.model) == Make::Car;
        let name = match ground {
            _ if body.at.y > 0.5 && vehicles.iter().any(on_car) => "step_metal",
            Ground::Grass => "step_grass",
            Ground::Wood => "step_wood",
            Ground::Water => "stroke",
            Ground::Road | Ground::Pavement => "step_stone",
        };
        studio.play(name, at, gain, pitch);
        if !matches!(ground, Ground::Grass | Ground::Water) && weather.wet > 0.4 {
            studio.play("step_wet", at, gain * weather.wet, pitch);
        }
        if matches!(foot, Foot::Land(gain) if gain > 0.6) {
            studio.play("body", at, 0.5, 0.75);
        }
    }
}

/// Where a musician is in their pieces.
struct Concert {
    piece: usize,
    /// Seconds since it began.
    at: f32,
}

/// From the end of a piece to the next.
const BETWEEN: f32 = 6.0;

/// Guitars in the street, their listeners, rain on umbrellas, and plates and cups.
fn pastimes(
    mut studio: ResMut<Studio>,
    clock: Res<Clock>,
    weather: Res<Weather>,
    people: Query<(Entity, &Body, &Person, Option<&Act>, Option<&Pastime>, Has<Cast>), Walking>,
    filming: Option<Res<Filming>>,
    mut concerts: Local<HashMap<Entity, Concert>>,
) {
    let filming = filming.map_or_else(default, |f| *f);
    let studio = &mut *studio;
    let ear = studio.ear.at;
    let (mut players, mut umbrellas, mut eaters) = (vec![], vec![], 0);
    for (who, body, person, act, pastime, _) in people.iter().filter(|p| !filming.hides(p.5)) {
        if matches!((act, pastime), (Some(Act::Sit), Some(Pastime::Meal { .. }))) && eaters < 2 && body.at.distance(ear) < 9.0 {
            eaters += 1;
            let pitch = 0.94 + 0.12 * Chance(who.to_bits()).unit();
            studio.hold((who.to_bits(), part::MEAL), "meal", Some(body.at + Vec3::Y * 0.8), 1.0, pitch, 0.3);
        }
        // Any other act hides the guitar and the umbrella.
        let shows = matches!(act, None | Some(Act::Move | Act::Talk | Act::CallPhone));
        match pastime.filter(|_| shows) {
            Some(Pastime::Guitar) if body.velocity.length() < 0.5 => players.push((who, body, person.seed)),
            Some(Pastime::Umbrella { .. }) if weather.rain > 0.05 && body.at.distance(ear) < 9.0 => umbrellas.push((who, body.at)),
            _ => {}
        }
    }

    concerts.retain(|who, _| players.iter().any(|p| p.0 == *who));
    for (who, body, seed) in players {
        let concert = concerts.entry(who).or_insert(Concert { piece: seed as usize % guitar::COUNT, at: 0.0 });
        let (before, length) = (concert.at, guitar::seconds(concert.piece));
        concert.at += clock.dt;
        if concert.at < length {
            let key = (who.to_bits(), part::GUITAR + concert.piece as u8);
            let at = Some(body.at + Vec3::Y * 1.1);
            // It is heard in the right place by somebody who comes in the middle.
            studio.hold_from(key, guitar::NAMES[concert.piece], at, 1.0, 1.0, concert.at, 0.15);
        } else if before < length {
            let listens = |(other, b, _, act, _, cast): &(Entity, &Body, &Person, Option<&Act>, Option<&Pastime>, bool)| {
                let way = body.at - b.at;
                let looks = way.normalize_or_zero().dot(Vec3::new(b.yaw.sin(), 0.0, b.yaw.cos())) > 0.7;
                let free = *other != who && studio.player != Some(*other) && matches!(act, None | Some(Act::Move));
                !filming.hides(*cast) && free && looks && way.length() < 7.0 && b.velocity.length() < 0.3
            };
            let listeners: Vec<Vec3> = people.iter().filter(listens).map(|p| p.1.at).take(3).collect();
            applaud(studio, body.at, &listeners);
        } else if concert.at > length + BETWEEN {
            *concert = Concert { piece: (concert.piece + 1) % guitar::COUNT, at: 0.0 };
        }
    }

    umbrellas.sort_by(|a, b| a.1.distance(ear).total_cmp(&b.1.distance(ear)));
    for (who, at) in umbrellas.into_iter().take(2) {
        let pitch = 0.92 + 0.16 * Chance(who.to_bits()).unit();
        studio.hold((who.to_bits(), part::PATTER), "patter", Some(at + Vec3::Y * 2.0), weather.rain.sqrt(), pitch, 0.3);
    }
}

/// A few claps from those who listened, and now and then some coins.
fn applaud(studio: &mut Studio, musician: Vec3, listeners: &[Vec3]) {
    let mut one = |name: &str, at: Vec3, delay: f32| {
        if at.distance(studio.ear.at) < 25.0
            && let Some(spec) = table::sound(name).and_then(|s| studio.spec(s, Some(at), 1.0, 1.0))
        {
            // Not through `play`: people who stand side by side all clap.
            studio.stage.play(spec, delay);
        }
    };
    for (i, at) in listeners.iter().enumerate() {
        one("clapping", *at + Vec3::Y * 1.3, 0.35 + 0.23 * i as f32);
    }
    if !listeners.is_empty() {
        one("coins", musician + Vec3::Y * 0.2, 2.6);
    }
}

#[derive(Default)]
struct Air {
    districts: Option<Districts>,
    levels: ambience::Layers,
    goal: ambience::Layers,
    look: f32,
    /// The sky tells when it flashes.
    sky: bool,
    /// Seconds to our own next thunder.
    strike: f32,
}

fn city(
    mut studio: ResMut<Studio>,
    clock: Res<Clock>,
    weather: Res<Weather>,
    town: Option<Res<Town>>,
    mut flashes: MessageReader<Lightning>,
    mut air: Local<Air>,
) {
    let (studio, air) = (&mut *studio, &mut *air);
    let Some(town) = town else { return };
    let (shelter, under) = (studio.ear.shelter, studio.ear.under);
    let kept = mix::walls(studio.ear.house) * (1.0 - 0.6 * under);
    let districts = &*air.districts.get_or_insert_with(|| {
        let file = town.folder.join("layout.json");
        let read = std::fs::read(&file).map_err(|e| e.to_string()).and_then(|t| Districts::read(&t).map_err(|e| e.to_string()));
        read.unwrap_or_else(|e| {
            warn!("no districts, the whole city sounds like downtown: {e}");
            Districts::default()
        })
    });
    let here = studio.ear.at.xz();
    let look = air.look - studio.dt;
    if look <= 0.0 {
        let place = Character::of(districts.at(here));
        let (wind, water) = (weather.wind.length(), ambience::water_near(here));
        air.goal = ambience::layers(place, &Around { hour: clock.hour, rain: weather.rain, wind, water, shelter });
        air.look = 0.5;
    } else {
        air.look = look;
    }
    for (i, name) in ambience::LAYERS.into_iter().enumerate() {
        air.levels[i] = ambience::approach(air.levels[i], air.goal[i], studio.dt, 1.5);
        if air.levels[i] > 0.004 {
            let gain = air.levels[i] * kept;
            studio.hold_through((CITY, i as u8), name, None, gain, 1.0, 0.5, ambience::cutoff(name, shelter) * (1.0 - 0.6 * under));
        }
    }

    let mut strikes: Vec<Lightning> = flashes.read().copied().collect();
    air.sky |= !strikes.is_empty();
    if !air.sky && weather.rain > 0.6 && weather.cloud > 0.7 {
        air.strike -= clock.dt;
        if air.strike <= 0.0 {
            air.strike = 14.0 + 30.0 * studio.dice.unit();
            strikes.push(Lightning { distance: 1500.0 + 6500.0 * studio.dice.unit(), strength: 0.5 + 0.5 * studio.dice.unit() });
        }
    }
    for flash in strikes {
        if studio.stage.count("thunder") >= 5 {
            break;
        }
        let t = ambience::thunder(flash.distance, flash.strength);
        let gain = t.gain * (1.0 - 0.3 * shelter);
        if let Some(mut spec) = table::sound("thunder").and_then(|s| studio.spec(s, None, gain, t.pitch)) {
            spec.cutoff = t.cutoff * (1.0 - 0.5 * shelter);
            studio.stage.play(spec, t.delay);
        }
    }
}

#[derive(Default)]
struct Receiver {
    stations: Vec<Station>,
    /// Each car keeps its station.
    dials: HashMap<Entity, Option<usize>>,
    car: Option<Entity>,
    /// When the present station was tuned in.
    since: f64,
    /// The spoken break that is prepared, and its words.
    words: (String, String),
    /// The break whose words are on the screen.
    said: String,
    news: News,
}

fn car_radio(
    mut studio: ResMut<Studio>,
    clock: Res<Clock>,
    weather: Res<Weather>,
    pressed: Res<Pressed>,
    server: Option<Res<AssetServer>>,
    mut shown: ResMut<RadioNow>,
    mut notices: MessageWriter<Notice>,
    mut says: MessageWriter<Say>,
    mut told: MessageReader<RadioNews>,
    mut set: Local<Receiver>,
) {
    let (studio, set) = (&mut *studio, &mut *set);
    told.read().for_each(|n| set.news.add(n.clone()));
    if set.stations.is_empty() {
        set.stations = radio::stations();
    }
    let car = studio.ride.filter(|_| studio.radio).map(|(car, _)| car);
    let entered = car.is_some() && car != set.car;
    set.car = car;
    let Some(car) = car else {
        set.news.cut();
        shown.set_if_neq(RadioNow::default());
        studio.bank.forget(&["radio/", "talk/"], &[]);
        return;
    };
    if set.dials.len() > 64 {
        set.dials.retain(|e, _| *e == car);
    }
    let count = set.stations.len();
    let first = (Chance(car.to_bits()).roll() as usize) % count;
    let dial = set.dials.entry(car).or_insert(Some(first));
    let (next, last) = (pressed.now(Action::RadioNext), pressed.now(Action::RadioLast));
    let turned = pressed.focus == Focus::Game && (next || last);
    if turned {
        *dial = if next { radio::turn(*dial, count) } else { radio::turn_back(*dial, count) };
        studio.play("static", None, 1.0, 1.0);
    }
    let dial = *dial;
    if turned || entered {
        set.since = studio.now;
        set.news.tuned();
        let text = dial.map(|i| format!("{} {}", set.stations[i].frequency, set.stations[i].name));
        if let Some(text) = text.or_else(|| turned.then(|| "Radio off".into())) {
            notices.write(Notice { text, big: false, answer: turned });
        }
    }
    let Some(index) = dial else {
        set.news.cut();
        shown.set_if_neq(RadioNow::default());
        studio.bank.forget(&["radio/", "talk/"], &[]);
        return;
    };

    let station = &set.stations[index];
    let wall = studio.wall.unwrap_or_else(|| SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64());
    let now = station.on_air(wall);
    let next = station.on_air(wall + now.left + 0.05);
    let key = |air: &radio::OnAir| match air.line {
        None => format!("radio/{}", station.tracks[air.track].file),
        Some(_) => format!("talk/{}/{}", station.id, air.part),
    };
    let keys = [key(&now), key(&next)];
    // A track takes a moment to decode, so the next part is made ready in time.
    for (air, key) in [&now, &next].into_iter().zip(&keys).take(if now.left < 12.0 { 2 } else { 1 }) {
        if air.line.is_none() {
            if let Some(server) = &server {
                studio.bank.load(key, server);
            }
        } else if set.words.0 != *key {
            let words = station.words(air, clock.hour, radio::sky(weather.rain, weather.fog, weather.cloud));
            set.words = (key.clone(), words.clone());
            let voice = radio::hash(&station.id);
            studio.bank.make(key, move || Clip::new(synth::talk(&words, voice), 1, synth::RATE));
        }
    }
    studio.bank.forget(&["radio/", "talk/"], &[&keys[0], &keys[1]]);

    let music = if now.line.is_none() { now.left as f32 } else { 0.0 };
    let quiet = studio.now > studio.talk + 1.0;
    let mut words = set.news.step(&station.id, music, quiet, if studio.paused { 0.0 } else { studio.dt });
    if words.is_some() {
        studio.play("jingle", None, 1.0, 1.0);
    }
    let title = if set.news.on() {
        "News".into()
    } else if now.line.is_none() {
        station.tracks[now.track].title.clone()
    } else {
        String::new()
    };
    shown.set_if_neq(RadioNow { station: station.name.clone(), frequency: station.frequency.clone(), title, colour: station.colour() });
    // The words come after the station's four notes, and stay until they can have been read.
    if now.line.is_some() && set.words.0 == keys[0] && set.said != keys[0] && (1.2..4.0).contains(&now.at) && !studio.paused {
        set.said.clone_from(&keys[0]);
        words = Some((set.words.1.clone(), radio::reading(&set.words.1).max(now.left as f32)));
    }
    if let Some((text, seconds)) = words {
        studio.talk = studio.talk.max(studio.now + seconds as f64);
        says.write(Say { who: station.name.clone(), text, seconds, kind: Spoken::Street });
    }
    // The hiss of tuning covers the first quarter of a second.
    let come = ((studio.now - set.since) as f32 - 0.25) / 0.35;
    if come > 0.0
        && let Some(clip) = studio.bank.clip(&keys[0])
    {
        let spec = Spec {
            rank: 4,
            gain: station.gain * 0.8 * come.min(1.0) * set.news.level() * if studio.paused { 0.3 } else { 1.0 },
            cutoff: if studio.paused { 900.0 } else { OPEN },
            from: now.at as f32,
            always: true,
            ..Spec::new("radio", clip, Group::Music)
        };
        studio.stage.hold((RADIO + index as u64, now.part as u8), spec, 0.5);
    }
}

/// The music of a sequence comes in at the right place, and goes round until the sequence is over.
fn score(mut studio: ResMut<Studio>, score: Res<Score>) {
    let Some((name, at)) = score.0 else {
        if score.is_changed() {
            studio.bank.forget(&[crate::score::KIND], &[]);
        }
        return;
    };
    let Some(sound) = table::sound(name) else { return };
    if let Takes::Made(make) = sound.takes {
        studio.bank.make(name, move || Clip::new(make(), 1, synth::RATE));
    }
    if let Some(mut spec) = studio.spec(sound, None, 1.0, 1.0) {
        spec.from = at % spec.clip.seconds().max(1.0);
        studio.stage.hold((CITY, SCORE), spec, 1.4);
    }
}

/// Settles which voices are heard and hands them to the desk.
fn send(
    mut studio: ResMut<Studio>,
    volumes: Res<Volumes>,
    muted: Option<Res<Muted>>,
    town: Option<Res<Town>>,
    output: Option<Res<Output>>,
    sinks: Query<(), With<AudioSink>>,
    mut batch: Local<Vec<Command>>,
) {
    let studio = &mut *studio;
    if output.is_some() && sinks.is_empty() && !cfg!(test) {
        // There is no sound device, or not yet. Tests have a queue of their own, without a device.
        studio.stage = Stage::default();
        return;
    }
    let (ear, duck) = (studio.ear, studio.duck);
    // Without a device the voices are still chosen as if they were heard.
    let silent = output.is_some() && muted.is_some();
    let level = |group: Group| if silent { 0.0 } else { volumes.of(group) * duck.of(group) };
    let hidden = |at: Vec3| {
        let way = at.with_y(at.y.max(1.0)) - ear.at;
        let distance = way.length();
        // What stands right at a wall is not behind it.
        distance > 1.5 && town.as_ref().is_some_and(|t| t.solids.sweep(ear.at, way / distance, distance, 0.05) < distance - 0.8)
    };
    let scene = Scene { ear, dt: studio.dt, paused: studio.paused, level: &level, hidden: &hidden };
    studio.stage.finish(&scene, &mut batch);
    if let Some(output) = output
        && let Ok(mut queue) = output.0.lock()
    {
        if queue.len() > 20_000 {
            // Nobody has listened for a long time, for example a device that was pulled out: begin anew.
            queue.clear();
            queue.push(Command::Quiet);
            studio.stage = Stage::default();
        } else {
            queue.append(&mut batch);
        }
    }
    batch.clear();
}

#[cfg(test)]
mod tests;
