//! Says how far the program has come, on the console and in `steps.txt` beside it. While the game
//! loads, the file is closed after every line, so it still tells the last step if the machine stops. While it is played, all
//! lines wait until the program ends, by a panic too: on a slow or shared disk one write holds the picture for a second.

use crate::draw::Picture;
use bevy::{ecs::schedule::slow, measure::held, prelude::*};
use oc_contract::{Act, Body, Clock, Crash, Fired, GotIn, GotOut, Hurt, Player, Seated, Struck, Vehicle};
use opencity_bevy::game::{Game, Loader};
use std::{
    io::Write,
    mem::take,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

/// A round longer than this many seconds is noted, and at most so many of them.
const LONG: f32 = 0.5;
const NOTED: usize = 60;
/// So many bytes of lines wait while the game is played: that is some two hours.
const MOST: usize = 200_000;

/// Lines that are not written yet.
static WAITING: Mutex<String> = Mutex::new(String::new());

fn write(file: bool, lines: &str) {
    eprint!("{lines}");
    if file && let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(beside("steps.txt")) {
        let _ = f.write_all(lines.as_bytes());
    }
}

/// Where the program's files lie.
pub fn beside(name: &str) -> PathBuf {
    if cfg!(target_os = "amigaos") { format!("PROGDIR:{name}").into() } else { name.into() }
}

#[derive(Resource)]
pub struct Progress {
    began: Instant,
    file: bool,
    /// `--at-once`: nothing waits, somebody reads along.
    at_once: bool,
    /// `--times`: every system is timed from the third picture on.
    times: bool,
    turns: u32,
    ready: bool,
    /// Pictures at the last word, and when that was.
    last: (usize, Instant),
    /// When the last round ended, and what is known of the long ones: written when the program ends.
    round: Instant,
    long: Vec<String>,
}

impl Progress {
    pub fn new(file: bool, at_once: bool, times: bool) -> Progress {
        let now = Instant::now();
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            before(panic);
            // Held by the thread that panics if it did so in `say`: then the lines are lost rather than the end.
            if let Ok(mut waiting) = WAITING.try_lock() {
                write(file, &format!("{}{panic}\n", take(&mut *waiting)));
            }
        }));
        Progress { began: now, file, at_once, times, turns: 0, ready: false, last: (0, now), round: now, long: Vec::new() }
    }
    pub fn say(&self, text: &str) {
        let (held, most) = held();
        let line = format!("{:7.1} s {:4} {:4} MB  {text}\n", self.began.elapsed().as_secs_f32(), held >> 20, most >> 20);
        let Ok(mut waiting) = WAITING.lock() else { return };
        *waiting += &line;
        let playing = self.last.0 > 0 && !self.at_once;
        // A very long game does not fill the memory with it.
        if !playing || waiting.len() > MOST {
            slow::file("steps.txt");
            write(self.file, &take(&mut *waiting));
        }
    }
}

impl Progress {
    /// Notes the round that ends now if it took long: which systems took the time, and what files were opened.
    fn round(&mut self) {
        let (now, round) = (Instant::now(), slow::round());
        let took = (now - std::mem::replace(&mut self.round, now)).as_secs_f32();
        if took < LONG || self.last.0 == 0 || self.long.len() >= NOTED {
            return;
        }
        let mut text = format!(
            "{:.1} s, after picture {}: {:.0} ms; {} of {} stretches took 20 ms and more",
            self.began.elapsed().as_secs_f32(),
            self.last.0,
            took * 1000.0,
            round.long,
            round.all
        );
        for (took, first, before) in &round.longest {
            text += &format!("; {} ms from {first} to before {before}", took.as_millis());
        }
        text += &if round.files.is_empty() { "; no file".into() } else { format!("; files: {}", round.files.join(", ")) };
        self.long.push(text);
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        let long = take(&mut self.long);
        self.say(&format!(
            "{} rounds took over {LONG} s each{}",
            long.len(),
            if long.len() < NOTED { "" } else { ", the rest is not noted" }
        ));
        long.iter().for_each(|l| self.say(&format!("long: {l}")));
        if let Some(lines) = samples() {
            self.say(&lines);
        }
        if let Some(lines) = slow::times() {
            self.say(&lines);
        }
        if let Ok(mut waiting) = WAITING.lock() {
            write(self.file, &take(&mut *waiting));
        }
    }
}

/// `--memory`: twice a second what the program holds, and on an Amiga what is free on the machine. Written when the program ends.
static MEMORY: Mutex<Vec<[u32; 3]>> = Mutex::new(Vec::new());
pub fn sample() {
    if let Ok(mut all) = MEMORY.lock() {
        all.reserve(4000);
    }
    let began = Instant::now();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            #[cfg(target_os = "amigaos")]
            let free = oc_minigl::minigl::free();
            #[cfg(not(target_os = "amigaos"))]
            let free = 0;
            let Ok(mut all) = MEMORY.lock() else { return };
            if all.len() >= 4000 {
                return;
            }
            all.push([began.elapsed().as_millis() as u32, held().0 as u32, free]);
        }
    });
}
fn samples() -> Option<String> {
    let all = take(&mut *MEMORY.lock().ok()?);
    let one = |s: &[u32; 3]| format!("{:.1} {:.1} {:.1}", s[0] as f32 / 1000.0, s[1] as f32 / 1e6, s[2] as f32 / 1e6);
    let lines = all.chunks(8).map(|c| c.iter().map(one).collect::<Vec<_>>().join(" | ") + "\n").collect::<String>();
    (!lines.is_empty()).then(|| format!("memory: seconds, held and free in 10^6 bytes\n{lines}"))
}

/// The first turn sets up the whole game, which takes an Amiga many seconds: says where in it the program is.
pub fn mark(app: &mut App) {
    fn say<const N: usize>(p: Res<Progress>) {
        if p.turns == 0 {
            p.say(["the systems that run once are done", "first turn: the rules", "first turn: the picture is gathered"][N]);
        }
    }
    app.add_systems(PostStartup, say::<0>).add_systems(PreUpdate, say::<1>).add_systems(PostUpdate, say::<2>);
}

/// Runs at the end of every turn of the game's loop.
pub fn watch(
    mut p: ResMut<Progress>,
    loader: Option<Res<Loader>>,
    game: Option<Res<Game>>,
    picture: Res<Picture>,
    mut exit: MessageWriter<AppExit>,
) {
    p.turns += 1;
    p.round();
    if p.turns == 1 {
        p.say("first turn done; the city is being read");
    }
    // Until the city is read there is nothing to play, and an Amiga shares its one processor evenly between this loop and the
    // thread that reads: left alone, thousands of empty turns take half of it.
    if p.last.0 == 0 && loader.as_ref().is_some_and(|l| !l.done && l.error.is_none()) {
        std::thread::sleep(Duration::from_millis(if cfg!(target_os = "amigaos") { 200 } else { 20 }));
    }
    if let Some(error) = loader.and_then(|l| l.error.clone()) {
        p.say(&format!("the city cannot be read: {error}"));
        exit.write(AppExit::error());
    }
    if !p.ready && game.is_some_and(|g| g.ready) {
        p.ready = true;
        p.say(&format!("loaded after {} turns, {} MB held; everybody is placed", p.turns, held().0 >> 20));
    }
    if p.last.0 == 0 {
        if picture.frames() > 0 {
            p.say("the first picture; the game begins");
            p.last = (picture.frames(), Instant::now());
        }
        return;
    }
    let (frames, since) = (picture.frames(), p.last.1.elapsed().as_secs_f32());
    let new = frames - p.last.0;
    if p.times && frames >= 3 {
        p.times = false;
        slow::count();
    }
    if new > 0 && since > 5.0 {
        let each = since * 1000.0 / new as f32;
        p.say(&format!("{frames} pictures, {each:.0} ms each, {}; {:.1} MB", picture.lately(new), held().0 as f32 / 1048576.0));
        #[cfg(feature = "spans")]
        p.say(&bevy::heap::tell());
        p.last = (frames, Instant::now());
    }
}

/// `--tell`: what the player does, for whoever tries the keys and the joystick from afar. A line a second of the game, and one for
/// everything that happens by the player's hand.
pub fn tell(
    (p, clock, keys, buttons): (Res<Progress>, Res<Clock>, Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    player: Query<(Entity, &Body, Option<&Seated>, Option<&Act>), With<Player>>,
    cars: Query<&Body, With<Vehicle>>,
    (mut shots, mut hurts, mut struck): (MessageReader<Fired>, MessageReader<Hurt>, MessageReader<Struck>),
    (mut entered, mut left, mut crashes): (MessageReader<GotIn>, MessageReader<GotOut>, MessageReader<Crash>),
    (mut told, mut struck_out, mut arrested, mut last): (Local<i64>, Local<bool>, Local<bool>, Local<Option<Vec3>>),
) {
    let Ok((me, body, seat, act)) = player.single() else { return };
    let car = seat.map(|s| s.car);
    let say = |text: String| p.say(&format!("tell {:.1}: {text}", clock.seconds));
    shots.read().filter(|s| s.by == me).for_each(|_| say("the player fires".into()));
    let strikes = matches!(act, Some(Act::Punch(_) | Act::Swing(_)));
    if strikes && !*struck_out {
        say("the player strikes a blow".into());
    }
    *struck_out = strikes;
    let cuffed = matches!(act, Some(Act::Cuffed));
    if cuffed && !*arrested {
        say("the player is arrested".into());
    }
    *arrested = cuffed;
    // Nobody goes that far in one step: let out at the station, found at the hospital, or set down there.
    if last.replace(body.at).is_some_and(|l| l.distance(body.at) > 40.0) {
        say(format!("the player is somewhere else at once: {:.0} {:.0}", body.at.x, body.at.z));
    }
    for h in hurts.read().filter(|h| h.by == Some(me) || h.who == me) {
        say(format!("{} is hurt by {:.0} ({:?})", if h.who == me { "the player" } else { "somebody" }, h.amount, h.how));
    }
    struck.read().filter(|s| Some(s.car) == car).for_each(|s| say(format!("the car hits somebody at {:.0} km/h", s.speed * 3.6)));
    crashes.read().filter(|c| Some(c.car) == car).for_each(|c| say(format!("the car hits something at {:.0} km/h", c.speed * 3.6)));
    entered.read().filter(|g| g.who == me).for_each(|_| say("the player got into a car".into()));
    left.read().filter(|g| g.who == me).for_each(|_| say("the player got out".into()));
    if clock.seconds as i64 != *told {
        *told = clock.seconds as i64;
        let body = car.and_then(|c| cars.get(c).ok()).unwrap_or(body);
        let (how, speed) = (if car.is_some() { "drives" } else { "on foot" }, body.velocity.length() * 3.6);
        let mut held: Vec<String> = keys.get_pressed().map(|k| format!("{k:?}")).collect();
        held.extend(buttons.get_pressed().map(|b| format!("{b:?} button")));
        held.sort();
        let turned = body.yaw.to_degrees().rem_euclid(360.0);
        say(format!("{how}, {speed:.0} km/h, at {:.0} {:.0}, turned {turned:.0}; held: {}", body.at.x, body.at.z, held.join(" ")));
    }
}
