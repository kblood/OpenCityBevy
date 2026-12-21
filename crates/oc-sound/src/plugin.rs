//! Joins the rules to the game through `oc-contract`: reads the facts of the frame and turns them into voices.

mod bank;

use crate::ambience::{self, Around, Character, Districts};
use crate::desk::{self, BLOCK, Clip, Command, Desk, OPEN};
use crate::drive::{self, Engine, Make};
use crate::guns::{self, Gun};
use crate::mix::{self, Duck, Ear, Place};
use crate::radio::{self, Station};
use crate::stage::{Scene, Spec, Stage};
use crate::steps::{self, Foot, Ground, Walker};
use crate::synth::{self, Chance};
use crate::table::{self, Sound, Takes};
use crate::wants::{Group, Hum, Lightning, Muted, RadioNow, Volumes};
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
            .add_message::<Lightning>()
            .insert_resource(Studio::new(quiet))
            .add_systems(Update, (listen, answer, cars, steps, city, car_radio, send).chain().in_set(Phase::Show));
    }
}

/// Whether this run may not make a sound: tests, smokes, or when asked.
fn quiet(world: &World) -> bool {
    world.contains_resource::<Muted>()
        || std::env::var_os("OPENCITY_MUTE").is_some_and(|v| !v.is_empty() && v != "0")
        || std::env::args().any(|a| a == "--smoke" || a == "--window-check")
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
            place: at.filter(|_| sound.reach > 0.0).map(|at| Place { at, near: sound.near, reach: sound.reach }),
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
        let place = at.unwrap_or(self.ear.at);
        let far = sound.reach > 0.0 && place.distance(self.ear.at) > sound.reach;
        if far || !self.first(sound.name, place) {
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
        if let Some(mut spec) = table::sound(name).and_then(|s| self.spec(s, at, gain, pitch)) {
            // Two cars with the same loop must not run in step.
            spec.from = Chance(key.0 ^ key.1 as u64).unit() * spec.clip.seconds();
            spec.cutoff = cutoff;
            self.stage.hold(key, spec, fade);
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
            spec.place = at.map(|at| Place { at, near: 1e5, reach: 2e5 });
            if name == "echo" {
                spec.cutoff = shot.echo_cutoff;
                spec.pitch *= shot.echo_pitch;
            } else {
                spec.cutoff = shot.cutoff;
                spec.thin = shot.thin;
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
        let delay = (distance / mix::SPEED_OF_SOUND).min(1.5);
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
) {
    let studio = &mut *studio;
    studio.dt = time.delta_secs().min(0.1);
    studio.now += studio.dt as f64;
    studio.paused = clock.dt == 0.0;
    studio.duck.step(studio.dt);
    studio.bank.step(sources.as_deref());

    let me = player.iter().next();
    studio.player = me.map(|(e, ..)| e);
    let ride = me.and_then(|(_, _, seated)| seated).and_then(|s| Some((s.car, cars.get(s.car).ok()?)));
    studio.ride = ride.map(|(e, (_, v))| (e, Make::of(&v.model)));
    let body = ride.map(|(_, (b, _))| b).or(me.map(|(_, b, _)| b));
    let ear = &mut studio.ear;
    // The player's place and the camera's direction: what is near the figure is near the ear, and left on the screen is left.
    (ear.at, ear.velocity) = body.map_or((view.eye, Vec3::ZERO), |b| (b.at + Vec3::Y * 1.6, b.velocity));
    let right = view.forward.cross(Vec3::Y).normalize_or_zero();
    if right != Vec3::ZERO {
        ear.right = right;
    }
    let closed = matches!(studio.ride, Some((_, Make::Car))) as u8 as f32;
    ear.shelter = ambience::approach(ear.shelter, closed, studio.dt, 0.25);
}

#[derive(SystemParam)]
struct Facts<'w, 's> {
    play: MessageReader<'w, 's, PlaySound>,
    effect: MessageReader<'w, 's, Effect>,
    struck: MessageReader<'w, 's, Struck>,
    fired: MessageReader<'w, 's, Fired>,
    hurt: MessageReader<'w, 's, Hurt>,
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
    acts: HashMap<Entity, Act>,
    shots: HashMap<Entity, f64>,
}

/// Turns the facts of the frame into short sounds.
fn answer(
    mut studio: ResMut<Studio>,
    mut facts: Facts,
    mut before: Local<Before>,
    town: Option<Res<Town>>,
    held: Res<Held>,
    menu: Res<Menu>,
    wanted: Res<Wanted>,
    pressed: Res<Pressed>,
    acts: Query<(Entity, &Act, &Body), Changed<Act>>,
    fallen: Query<&Body, Added<Dead>>,
    vehicles: Query<(), With<Vehicle>>,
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
            studio.shoot(guns::gun(if own { &held.weapon } else { "" }), shot.from, own, town);
        }
        let (name, gain) = match shot.hit {
            Some(e) if vehicles.contains(e) => ("metal_light", 0.8),
            Some(_) => ("body", 0.6),
            None => ("stone", 0.8),
        };
        studio.play_late(name, Some(shot.to), gain, 1.2, shot.from.distance(shot.to) / 400.0);
    }
    let now = studio.now;
    before.shots.retain(|_, t| now - *t < 1.0);
    for e in facts.effect.read() {
        match e.kind {
            Fx::Blast => studio.blast(e.at, e.size),
            Fx::Glass => studio.play(if e.size > 0.6 { "glass_large" } else { "glass_small" }, Some(e.at), 1.0, 1.0),
            Fx::Splash => studio.play("splash", Some(e.at), e.size.clamp(0.3, 1.0), 1.0),
            _ => {}
        }
    }
    for a in facts.alarm.read().filter(|a| a.kind == AlarmKind::Blast) {
        studio.blast(a.at, 1.0);
    }
    for s in facts.struck.read().filter(|s| s.speed > 1.0) {
        let gain = (s.speed / 12.0).clamp(0.3, 1.0);
        studio.play("body", Some(s.at), gain, 0.8);
        if s.speed > 5.0 {
            studio.play("metal_light", Some(s.at), gain * 0.6, 0.6);
        }
    }
    for h in facts.hurt.read() {
        match h.how {
            Harm::Fist | Harm::Blunt => studio.play("body", Some(h.at), (h.amount / 25.0).clamp(0.4, 1.0), 1.0),
            Harm::Blade => studio.play("whoosh", Some(h.at), 0.9, 1.3),
            Harm::Fall => studio.play("body", Some(h.at), 0.9, 0.7),
            Harm::Shot | Harm::Car | Harm::Fire | Harm::Blast => {}
        }
    }
    for body in &fallen {
        studio.play_late("body", Some(body.at), 0.6, 0.7, 0.45);
    }
    for (who, act, body) in &acts {
        let old = before.acts.insert(who, *act);
        if old == Some(*act) {
            continue;
        }
        let own = studio.player == Some(who);
        let at = (!own).then_some(body.at + Vec3::Y);
        match act {
            Act::Punch(_) => studio.play("whoosh", at, 0.7, 1.15),
            Act::Swing(_) => studio.play("whoosh", at, 1.0, 0.9),
            Act::Reload => {
                let part = guns::gun(if own { &held.weapon } else { "" }).mechanism;
                studio.play_late(part, at, 0.6, 0.92, 0.2);
                // Another moment, so not told twice: go round `first`.
                if let Some(spec) = table::sound(part).and_then(|s| studio.spec(s, at, 0.8, 1.05)) {
                    studio.stage.play(spec, 0.95);
                }
            }
            _ => {}
        }
    }
    before.acts.retain(|_, act| matches!(act, Act::Punch(_) | Act::Swing(_) | Act::Reload));
    if pressed.focus == Focus::Game && pressed.now(Action::Fire) && !held.weapon.is_empty() && held.loaded == 0 && studio.ride.is_none() {
        studio.play("dry_fire", None, 1.0, 1.0);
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
        studio.play("cash", None, if p.amount > 0 { 1.0 } else { 0.6 }, if p.amount > 0 { 1.0 } else { 0.8 });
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
            studio.duck.press(0.5, s.seconds);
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
            studio.play(sound.name, wish.at, wish.volume, wish.pitch);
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
    engine: Engine,
    /// Seconds the engine stays on without a sign of a driver.
    on: f32,
    /// Seconds the horn still sounds.
    horn: f32,
    speed: f32,
    crash: Option<(f64, f32)>,
    blink: f32,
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
    hums: Query<(Entity, &Body, &Hum)>,
    mut known: Local<HashMap<Entity, Heard>>,
) {
    let studio = &mut *studio;
    let ride = studio.ride.map(|(e, _)| e);
    let place = |car: Entity, at: Vec3| (ride != Some(car)).then_some(at + Vec3::Y * 0.8);

    for m in got_in.read() {
        let Ok((_, body, vehicle, _)) = vehicles.get(m.car) else { continue };
        let (make, at) = (Make::of(&vehicle.model), place(m.car, body.at));
        if make == Make::Car {
            studio.play("door", at, 1.0, 1.0);
        }
        let heard = known.entry(m.car).or_default();
        if m.seat == 0 && make != Make::Bicycle {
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
            studio.play_late("door", at, 1.0, 0.95, 0.35);
        }
        if let Some(heard) = known.get_mut(&m.car).filter(|h| vehicle.seats[0].is_none() && h.on > 0.0) {
            heard.on = 0.0;
            studio.play("shutdown", at, 1.0, if make == Make::Car { 1.0 } else { 1.25 });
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

    let mut near: Vec<_> = vehicles.iter().map(|v| (v.1.at.distance(studio.ear.at), v)).filter(|(d, _)| *d < 170.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut engines, mut sirens, mut fires, mut skids) = (0, 0, 0, 0);
    for (distance, (car, body, vehicle, pedals)) in near {
        let own = ride == Some(car);
        let heard = known.entry(car).or_default();
        let (make, at) = (Make::of(&vehicle.model), place(car, body.at));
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
        if engines < 6 && distance < 120.0 && (heard.on > 0.0 || make == Make::Bicycle) {
            engines += 1;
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
                let mut layers = if make == Make::Car {
                    drive::car_layers(&vehicle.model, rpm, load).to_vec()
                } else {
                    drive::motorcycle_layers(rpm, load).to_vec()
                };
                layers.iter_mut().for_each(|l| l.gain *= gain);
                layers
            };
            if !own {
                // Two loops are enough for a car that passes.
                let mut gains: Vec<f32> = layers.iter().map(|l| l.gain).collect();
                gains.sort_by(|a, b| b.total_cmp(a));
                layers.iter_mut().filter(|l| l.gain < gains[1]).for_each(|l| l.gain = 0.0);
            }
            for (i, l) in layers.iter().enumerate().filter(|(_, l)| l.gain > 0.01) {
                studio.hold((holder, i as u8), l.name, at, l.gain, l.pitch * pitch, 0.12);
            }
            if speed.abs() > 0.5 {
                let roll = drive::tyre_roll(speed);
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

        if skids < 3 && distance < 90.0 && make != Make::Bicycle {
            let slide = drive::skid(body.velocity, body.yaw, pedals.drive, pedals.handbrake, weather.wet);
            if slide > 0.08 && town.as_ref().is_none_or(|t| steps::ground(&t.city, body.at) != Ground::Grass) {
                skids += 1;
                studio.hold((holder, part::SKID), "skid", at, slide, (0.85 + 0.3 * slide) * pitch, 0.12);
            }
        }
        if vehicle.horn {
            heard.horn = heard.horn.max(drive::SHORTEST_HORN);
        }
        if heard.horn > 0.0 {
            heard.horn -= clock.dt;
            let (name, own_pitch, gain) = drive::horn(&vehicle.model);
            studio.hold((holder, part::HORN), name, at, gain, own_pitch * pitch, 0.09);
        }
        if vehicle.siren && sirens < 2 {
            sirens += 1;
            // Two police cars do not howl together.
            let apart = Chance(holder).unit() as f64 * 15.0;
            studio.hold((holder, part::SIREN), "siren", at, 1.0, drive::siren_sweep(clock.seconds + apart) * pitch, 0.1);
        }
        if vehicle.on_fire && fires < 2 {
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

    for (e, body, hum) in &hums {
        let pitch = hum.pitch * mix::passing(&studio.ear, body.at, body.velocity);
        studio.hold((e.to_bits(), part::HUM), hum.sound, Some(body.at + Vec3::Y), hum.volume, pitch, 0.3);
    }
}

fn steps(
    mut studio: ResMut<Studio>,
    clock: Res<Clock>,
    weather: Res<Weather>,
    pressed: Res<Pressed>,
    town: Option<Res<Town>>,
    people: Query<(Entity, &Body, Option<&Act>), (With<Person>, Without<Seated>, Without<Dead>)>,
    mut walkers: Local<HashMap<Entity, Walker>>,
) {
    if clock.dt == 0.0 {
        return;
    }
    let ear = studio.ear.at;
    let mut near: Vec<_> = people.iter().map(|p| (p.1.at.distance(ear), p)).filter(|(d, _)| *d < 22.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(8);
    walkers.retain(|e, _| near.iter().any(|(_, (n, ..))| n == e));
    for (_, (who, body, act)) in near {
        if matches!(act, Some(Act::Limp | Act::Sit)) {
            continue;
        }
        let Some(foot) = walkers.entry(who).or_default().step(body.velocity, clock.dt) else { continue };
        let own = studio.player == Some(who);
        let at = (!own).then_some(body.at + Vec3::Y * 0.1);
        let (gain, pitch) = match foot {
            Foot::Step(gain) => (gain * if own && pressed.is(Action::Crouch) { 0.35 } else { 1.0 }, 1.0),
            Foot::Land(gain) => (gain.max(0.5) * 1.3, 0.8),
        };
        let ground = town.as_ref().map_or(Ground::Pavement, |t| steps::ground(&t.city, body.at));
        studio.play(if ground == Ground::Grass { "step_grass" } else { "step_stone" }, at, gain, pitch);
        if ground != Ground::Grass && weather.wet > 0.4 {
            studio.play("step_wet", at, gain * weather.wet, pitch);
        }
        if matches!(foot, Foot::Land(gain) if gain > 0.6) {
            studio.play("body", at, 0.5, 0.75);
        }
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
    let shelter = studio.ear.shelter;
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
            studio.hold_through((CITY, i as u8), name, None, air.levels[i], 1.0, 0.5, ambience::cutoff(name, shelter));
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
    mut set: Local<Receiver>,
) {
    let (studio, set) = (&mut *studio, &mut *set);
    if set.stations.is_empty() {
        set.stations = radio::stations();
    }
    let car = studio.ride.filter(|(_, make)| *make == Make::Car).map(|(car, _)| car);
    let entered = car.is_some() && car != set.car;
    set.car = car;
    let Some(car) = car else {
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
    let turned = pressed.focus == Focus::Game && pressed.now(Action::RadioNext);
    if turned {
        *dial = radio::turn(*dial, count);
        studio.play("static", None, 1.0, 1.0);
    }
    let dial = *dial;
    if turned || entered {
        set.since = studio.now;
        let text = dial.map(|i| format!("{} {}", set.stations[i].frequency, set.stations[i].name));
        if let Some(text) = text.or_else(|| turned.then(|| "Radio off".into())) {
            notices.write(Notice { text, big: false });
        }
    }
    let Some(index) = dial else {
        shown.set_if_neq(RadioNow::default());
        studio.bank.forget(&["radio/", "talk/"], &[]);
        return;
    };

    let station = &set.stations[index];
    let wall = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64();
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

    let title = if now.line.is_none() { station.tracks[now.track].title.clone() } else { String::new() };
    shown.set_if_neq(RadioNow { station: station.name.clone(), frequency: station.frequency.clone(), title, colour: station.colour() });
    // The words come after the station's four notes.
    if now.line.is_some() && set.words.0 == keys[0] && set.said != keys[0] && (1.2..4.0).contains(&now.at) && !studio.paused {
        set.said.clone_from(&keys[0]);
        says.write(Say { who: station.name.clone(), text: set.words.1.clone(), seconds: (radio::TALK - now.at) as f32 * 0.8 });
    }
    // The hiss of tuning covers the first quarter of a second.
    let come = ((studio.now - set.since) as f32 - 0.25) / 0.35;
    if come > 0.0
        && let Some(clip) = studio.bank.clip(&keys[0])
    {
        let spec = Spec {
            rank: 4,
            gain: station.gain * 0.8 * come.min(1.0) * if studio.paused { 0.3 } else { 1.0 },
            cutoff: if studio.paused { 900.0 } else { OPEN },
            from: now.at as f32,
            always: true,
            ..Spec::new("radio", clip, Group::Music)
        };
        studio.stage.hold((RADIO + index as u64, now.part as u8), spec, 0.5);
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
    if output.is_some() && sinks.is_empty() {
        // There is no sound device, or not yet.
        studio.stage = Stage::default();
        return;
    }
    let (ear, duck) = (studio.ear, studio.duck);
    let level = |group: Group| if muted.is_some() { 0.0 } else { volumes.of(group) * duck.of(group) };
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
