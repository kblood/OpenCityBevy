//! `--smoke`: plays a fixed route without a window, through the same key and mouse messages a player's hands make, and writes
//! pictures and a report. The exit code says whether everything on the way worked.

use crate::{
    faults,
    game::{Game, HOURS, Loader},
    long,
    stage::{Output, Stage},
    stream::Stream,
    warm::Shaders,
};
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::MouseMotion,
    },
    log::tracing,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        renderer::{RenderAdapterInfo, RenderDevice},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    time::TimeUpdateStrategy,
};
use oc_hud::settings::Settings;
use oc_sky::wants::SkyOrder;
use oc_traffic::wants::{Approach, Lamp, Signals};
use oc_vehicles::bike::Bike;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

/// Automatic runs draw 30 frames a second, to spare the PC they run on. The game's ticks are the same at any rate.
pub const FRAME: Duration = Duration::from_nanos(33_333_333);

/// Sleeps at the end of a frame until the next one is due.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Pace {
    /// `None` lets the frames run free.
    pub frame: Option<Duration>,
    #[cfg_attr(target_arch = "wasm32", expect(dead_code))]
    due: Option<Instant>,
    /// How long the last frame had to wait for its turn.
    pub waited: Duration,
}
impl Default for Pace {
    fn default() -> Self {
        Pace::of(Some(FRAME))
    }
}
impl Pace {
    pub fn of(frame: Option<Duration>) -> Pace {
        Pace { frame, due: None, waited: Duration::ZERO }
    }
    /// When to go on, at `now`. A late frame is not made up for by hurrying the next ones.
    #[cfg_attr(target_arch = "wasm32", expect(dead_code))]
    fn next(&mut self, now: Instant) -> Option<Instant> {
        let Some(frame) = self.frame else {
            self.due = None;
            return None;
        };
        let due = self.due.map_or(now + frame, |d| d + frame).max(now);
        self.due = Some(due);
        Some(due)
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn keep_pace(mut pace: ResMut<Pace>) {
    let now = Instant::now();
    let due = pace.next(now);
    pace.waited = due.map_or(Duration::ZERO, |due| due - now);
    if due.is_some() {
        std::thread::sleep(pace.waited);
    }
}

/// A browser must not be kept waiting: it is told when it should ask for the next frame.
#[cfg(target_arch = "wasm32")]
use crate::web::keep_pace;

/// Stop measuring the main schedule before the optional wait in a windowed game.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PaceWait;

/// For every run that draws and can have a frame limit.
pub struct PacePlugin;
impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pace>().add_systems(Last, keep_pace.in_set(PaceWait));
    }
}

static ERRORS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// What was logged as an error so far.
pub fn errors() -> Vec<String> {
    ERRORS.lock().unwrap().clone()
}

/// Collects everything logged as an error.
pub struct ErrorCounter;

impl<S: tracing::Subscriber> bevy::log::tracing_subscriber::Layer<S> for ErrorCounter {
    fn on_event(&self, event: &tracing::Event<'_>, _: bevy::log::tracing_subscriber::layer::Context<'_, S>) {
        long::told();
        if *event.metadata().level() != tracing::Level::ERROR {
            return;
        }
        struct Text(String);
        impl tracing::field::Visit for Text {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if field.name() == "message" {
                    self.0 = format!("{value:?}");
                }
            }
        }
        let mut text = Text(String::new());
        event.record(&mut text);
        let mut errors = ERRORS.lock().unwrap();
        if errors.len() < 40 {
            errors.push(format!("{}: {}", event.metadata().target(), text.0));
        }
    }
}

#[derive(Clone, Debug)]
enum Do {
    /// Let some game time pass with no keys down.
    Wait(f32),
    Walk {
        to: Vec2,
        run: bool,
    },
    Jump,
    /// Walk into whatever is in this direction for a while; it must hold.
    Push {
        yaw: f32,
        seconds: f32,
    },
    /// Walk to a car and get in with the key.
    GetIn(usize),
    Drive {
        through: Vec<Vec2>,
        speed: f32,
    },
    /// Brake to a stop from at least this speed.
    Brake(f32),
    /// Drive at something until it stops the car.
    Crash {
        at: Vec2,
    },
    Reverse(f32),
    GetOut,
    /// A camera position for a picture; the only step that is not played by hand.
    Stand {
        at: Vec2,
        yaw: f32,
        pitch: f32,
    },
    /// Hangs a police helicopter without a crew here, only for its picture.
    Copter {
        at: Vec3,
        yaw: f32,
    },
    /// Takes it away again, or it hangs in every later picture of that street.
    CopterAway,
    /// A camera position behind and beside a car.
    Beside(usize),
    Tap(KeyCode),
    /// One of the [`HOURS`], in clear weather.
    Hour(usize),
    Weather(&'static str),
    Picture(usize),
    Shot(&'static str),
    /// Four real seconds without the frame limit, turning once round at a place. Only these frames count as speed.
    Speed {
        name: &'static str,
        at: Vec2,
    },
}
const SPEED_SECONDS: f32 = 4.0;
/// One drive, and standing in it for a light or a car.
const DRIVE_SECONDS: f32 = 70.0;
const WAIT_SECONDS: f32 = 40.0;
/// A driver's patience with a car that stands before no light: then it goes round, as a player would.
const PATIENCE: f32 = 12.0;
/// The same in a queue before a crossing: who turns left there waits for a gap, and beside the queue comes the oncoming traffic.
const QUEUE_PATIENCE: f32 = 34.0;
/// Real seconds for getting out and measuring the speed at the end of the route.
const LAST_SECONDS: f32 = 50.0;

/// Drops everything before the last time the player gets out of a car; how many steps that were.
fn skip_to_the_end(steps: &mut VecDeque<Do>) -> usize {
    let last = steps.iter().rposition(|s| matches!(s, Do::GetOut)).unwrap_or(0);
    steps.drain(..last).count()
}

fn route() -> Vec<Do> {
    use Do::*;
    let v = Vec2::new;
    let stand = |x: f32, z: f32, degrees: f32, pitch: f32| Stand { at: v(x, z), yaw: degrees.to_radians(), pitch };
    vec![
        Picture(0),
        Hour(0),
        Wait(1.0),
        Shot("01-spawn-day-180"),
        Walk { to: v(238.0, 260.6), run: false },
        Shot("02-walk-street-180"),
        Walk { to: v(262.0, 260.6), run: true },
        Jump,
        GetIn(4),
        Wait(0.6),
        Shot("03-in-the-car-180"),
        Drive { through: vec![v(268.0, 254.2), v(300.0, 254.2), v(322.0, 254.2)], speed: 17.0 },
        Shot("04-driving-180"),
        Drive { through: vec![v(342.0, 254.2)], speed: 17.0 },
        Brake(7.0),
        Drive { through: vec![v(368.0, 257.0)], speed: 6.0 },
        Crash { at: v(380.0, 290.0) },
        Shot("05-crash-180"),
        Reverse(1.6),
        Brake(0.0),
        GetOut,
        Wait(0.4),
        Shot("06-got-out-180"),
        stand(366.0, 262.0, 0.0, 0.05),
        Wait(0.3),
        Push { yaw: 0.0, seconds: 2.5 },
        // Pictures of the districts by day.
        stand(302.0, 326.0, 180.0, 0.02),
        Wait(1.0),
        Shot("07-downtown-180"),
        Picture(1),
        Shot("08-downtown-270"),
        Picture(2),
        Shot("09-downtown-360"),
        stand(73.0, 70.0, 0.0, 0.05),
        Wait(1.0),
        Shot("10-plaza-360"),
        Picture(0),
        Shot("11-plaza-180"),
        stand(-304.0, 308.0, 90.0, 0.05),
        Wait(1.0),
        Shot("12-midrise-180"),
        stand(266.0, -277.0, 90.0, 0.08),
        Wait(1.0),
        Shot("13-suburb-180"),
        stand(-112.0, -140.0, 60.0, 0.08),
        Wait(1.0),
        Shot("14-corridor-180"),
        stand(606.0, 40.0, 110.0, 0.05),
        Wait(1.0),
        Shot("15-quay-180"),
        stand(-190.0, 560.0, 0.0, 0.1),
        Wait(1.0),
        Shot("16-lake-180"),
        Picture(2),
        Beside(0),
        Wait(0.5),
        Shot("22-car-0-360"),
        Beside(1),
        Wait(0.5),
        Shot("23-car-1-360"),
        Beside(2),
        Wait(0.5),
        Shot("24-car-2-360"),
        Beside(5),
        Wait(0.5),
        Shot("25-car-5-360"),
        Beside(6),
        Wait(0.5),
        Shot("27-bike-360"),
        GetIn(6),
        Wait(0.6),
        Shot("28-on-the-bike-360"),
        Drive { through: vec![v(262.0, 254.2), v(290.0, 254.2)], speed: 13.0 },
        Shot("29-riding-360"),
        Drive { through: vec![v(312.0, 254.2)], speed: 13.0 },
        Brake(7.0),
        GetOut,
        Wait(0.4),
        Shot("30-off-the-bike-360"),
        // Over the middle of the street, its tail in the gap between two trees.
        Copter { at: Vec3::new(248.0, 6.8, 252.7), yaw: 0.48 },
        stand(234.0, 252.7, 90.0, -0.12),
        Wait(0.5),
        Shot("31-helicopter-360"),
        CopterAway,
        // Between two trees of the pavement, with the entrance and the blue board in front.
        stand(226.0, 136.6, 0.0, -0.14),
        Wait(1.0),
        Shot("32-police-station-360"),
        stand(157.0, 62.5, 90.0, -0.03),
        Wait(3.0),
        Shot("33-hideout-360"),
        stand(238.0, 260.6, 90.0, 0.02),
        Weather("rain"),
        Wait(2.0),
        Shot("26-rain-360"),
        Weather("clear"),
        Picture(0),
        Hour(1),
        stand(231.0, 0.0, 200.0, 0.02),
        Wait(1.2),
        Shot("17-dusk-180"),
        Hour(2),
        stand(302.0, 326.0, 180.0, 0.02),
        Wait(1.2),
        Shot("18-night-downtown-180"),
        Picture(1),
        Shot("19-night-downtown-270"),
        Picture(2),
        stand(157.0, 62.5, 90.0, -0.03),
        Wait(3.0),
        Shot("34-hideout-night-360"),
        Picture(0),
        GetIn(0),
        Drive { through: vec![v(262.0, 254.2), v(285.0, 254.2)], speed: 12.0 },
        Shot("20-night-drive-180"),
        Brake(7.0),
        GetOut,
        Tap(KeyCode::Escape),
        Wait(0.2),
        Shot("21-paused-180"),
        Tap(KeyCode::Escape),
        Hour(0),
        Speed { name: "spawn", at: v(238.0, 260.6) },
        Speed { name: "downtown", at: v(302.0, 326.0) },
        Speed { name: "midrise", at: v(-304.0, 308.0) },
        Speed { name: "suburb", at: v(266.0, -277.0) },
        Speed { name: "quay", at: v(606.0, 40.0) },
    ]
}

#[derive(Resource)]
pub struct Smoke {
    dir: PathBuf,
    limit: f32,
    steps: VecDeque<Do>,
    /// Game seconds and frames in this step.
    t: f32,
    frames: usize,
    held: Vec<KeyCode>,
    mark: Vec3,
    peak: f32,
    waypoint: usize,
    stuck: f32,
    /// Seconds behind a light or a car.
    waited: f32,
    /// Who or what the driver first had to slow down for on this stretch.
    slowed: Option<String>,
    /// Brake tries on the current brake step; at most three.
    tries: usize,
    /// The drive now running only clears the road for the next brake try and makes no check.
    clearing: bool,
    /// Cars that stood too long with somebody at the wheel, and count as parked.
    parked: Vec<Entity>,
    round: Round,
    checks: Vec<Value>,
    failed: bool,
    /// Place and milliseconds of the frames without a limit.
    times: Vec<(&'static str, f32)>,
    /// Frames over 33 ms, and what was going on.
    slow: Vec<Value>,
    /// What came and went of the city.
    streamed: Option<String>,
    last: Option<Instant>,
    started: Instant,
    shots: Arc<Mutex<Vec<Value>>>,
    /// Pictures whose files are not written yet; the end waits for them.
    pending: Arc<AtomicUsize>,
    /// Pictures that have not come from the card yet; the step waits for its own. How long the disk takes must not move the route.
    coming: Arc<AtomicUsize>,
    shot_sent: bool,
    settled: usize,
    finished: bool,
    /// The cars parked round the first place; the route counts them.
    cars: Vec<Entity>,
    /// Which of the [`HOURS`] it is.
    hour: usize,
    copter: Option<Entity>,
}

impl Smoke {
    fn check(&mut self, name: impl Into<String>, ok: bool, detail: impl Into<String>) {
        let (name, detail) = (name.into(), detail.into());
        info!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
        self.failed |= !ok;
        self.checks.push(json!({ "name": name, "ok": ok, "detail": detail }));
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

fn angle(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// What the hands do this frame.
#[derive(Default)]
struct Hands {
    keys: Vec<KeyCode>,
    /// Turn of the view, in radians.
    turn: f32,
}

pub(crate) fn logical(key: KeyCode) -> Key {
    match key {
        KeyCode::Space => Key::Space,
        KeyCode::Escape => Key::Escape,
        KeyCode::ShiftLeft => Key::Shift,
        other => Key::Character(format!("{other:?}").trim_start_matches("Key").to_lowercase().into()),
    }
}

/// A car on the street, as the driver of the smoke sees it.
#[derive(Clone, Copy, Debug)]
struct Stand {
    id: Entity,
    at: Vec2,
    yaw: f32,
    /// Half the width and half the length.
    half: Vec2,
    velocity: Vec2,
    /// Somebody drives it, so it goes on by itself.
    manned: bool,
}
impl Stand {
    /// How far a place is ahead of the nose along `way`, and how far beside the middle.
    fn ahead(&self, way: Vec2, other: &Stand) -> (f32, f32) {
        let d = other.at - self.at;
        (d.dot(way) - self.half.y - other.half.y, d.perp_dot(way).abs())
    }
}

/// Free metres the driver needs before the nose at this speed.
fn room(me: &Stand) -> f32 {
    let speed = me.velocity.dot(crate::car::forward(me.yaw)).max(0.0);
    speed * speed / 12.0 + 1.5
}

/// The driven car we must not run into.
fn in_front<'a>(me: &Stand, others: &'a [Stand]) -> Option<&'a Stand> {
    let face = crate::car::forward(me.yaw);
    let (speed, room) = (me.velocity.dot(face).max(0.0), room(me));
    others.iter().find(|o| {
        let (d, moves) = (o.at - me.at, o.velocity.length() > 0.5);
        let far = d.dot(face);
        (o.manned || moves) && far > 0.0 && far < room + 6.0 && d.perp_dot(face).abs() < 1.9 && o.velocity.dot(face) < speed.max(1.0)
    })
}

/// The city has traffic of its own: why the driver must stop, for a light or for somebody in front.
fn must_wait(me: &Stand, others: &[Stand], signals: &Signals) -> Option<String> {
    let room = room(me);
    if let Some(o) = in_front(me, others) {
        return Some(format!("car {} at {:.1}", o.id, o.at));
    }
    // The stop line is some 13 m before the middle.
    light_ahead(me, signals, 14.0 + room + 1.0).map(|at| format!("the light at {at:.1}"))
}

/// The lights within `reach` metres: where, and whether it is green for the driver.
fn lights<'a>(me: &Stand, signals: &'a Signals, reach: f32) -> impl Iterator<Item = (Vec2, bool)> + 'a {
    let (face, from) = (crate::car::forward(me.yaw), me.at);
    signals.junctions.iter().filter_map(move |j| {
        let d = j.at - from;
        let far = d.dot(face);
        let ahead = d.perp_dot(face).abs() < 8.0 && far > 14.0 && far < reach;
        ahead.then(|| (j.at, j.lamps[Approach::of(face).index()] == Lamp::Green))
    })
}

/// The next junction within `reach` metres whose light is not green.
fn light_ahead(me: &Stand, signals: &Signals, reach: f32) -> Option<Vec2> {
    lights(me, signals, reach).find(|l| !l.1).map(|l| l.0)
}

/// Who has stood before us for too long: a queue at a light goes on, this one does not.
fn stands_for_good(me: &Stand, others: &[Stand], signals: &Signals, waited: f32) -> Option<Entity> {
    let patience = if lights(me, signals, 70.0).next().is_some() { QUEUE_PATIENCE } else { PATIENCE };
    if waited < patience || light_ahead(me, signals, 70.0).is_some() {
        return None;
    }
    in_front(me, others).filter(|o| o.velocity.length() < 0.5).map(|o| o.id)
}

/// Round cars that nobody drives. Those wait for ever, so the driver backs a little when too close and pulls out to the left.
#[derive(Default)]
struct Round {
    /// For how long to back from it.
    back: Option<f32>,
}
impl Round {
    const BACK: f32 = 1.6;
    /// Free metres needed to pull out in one go.
    const PULL_OUT: f32 = 4.5;

    /// Where to steer, how fast at most, and whether to back instead.
    fn step(&mut self, me: &Stand, to: Vec2, others: &[Stand], stuck: f32, dt: f32) -> (Vec2, f32, bool) {
        let (way, rest) = ((to - me.at).normalize_or_zero(), to.distance(me.at));
        let face = crate::car::forward(me.yaw);
        let in_way = |o: &&Stand| {
            let (gap, side) = me.ahead(way, o);
            let past = -(me.half.y + o.half.y) * 1.5;
            !o.manned && o.velocity.length() < 0.5 && gap > past && gap < 14.0_f32.min(rest) && side < me.half.x + o.half.x + 0.3
        };
        let Some(o) = others.iter().filter(in_way).min_by(|a, b| a.at.distance(me.at).total_cmp(&b.at.distance(me.at))) else {
            self.back = None;
            return (to, f32::INFINITY, false);
        };
        let (gap, side) = me.ahead(face, o);
        let clear = side > me.half.x + o.half.x + 0.2;
        // Backs once for a whole row: the nearest one changes all the time.
        if self.back.is_none() || stuck > 2.0 && self.back.is_some_and(|b| b <= 0.0) {
            let close = stuck > 2.0 || !clear && gap < Round::PULL_OUT && (o.at - me.at).dot(face) > 0.0;
            self.back = Some(if close { Round::BACK } else { 0.0 });
        }
        let behind = others.iter().any(|b| {
            let (gap, side) = me.ahead(-face, b);
            gap > -1.0 && gap < 0.9 && side < me.half.x + b.half.x
        });
        if let Some(back) = &mut self.back
            && *back > 0.0
        {
            *back = if behind { 0.0 } else { *back - dt };
            return (to, 2.0, true);
        }
        let pace = match (clear, gap > 9.0) {
            (true, _) => 9.0,
            (_, true) => 7.0,
            _ => 4.0,
        };
        // First past its near corner, then along its side.
        let left = Vec2::new(way.y, -way.x);
        let along = ((me.at - o.at).dot(way) + 4.0).max(-o.half.y);
        (o.at + left * (me.half.x + o.half.x + 0.9) + way * along, pace, false)
    }
}

/// The wheel towards a place: 1 is right, 0 when it points there well enough.
///
/// `lean` is that of a bike, positive to the left.
fn wheel(car: &crate::car::Car, lean: Option<f32>, to: Vec2) -> f32 {
    let d = to - flat(car.position);
    let way = d.x.atan2(d.y);
    let tap = |off: f32, enough: f32| if off.abs() > enough { -off.signum() } else { 0.0 };
    if let Some(lean) = lean {
        // A bike turns as long as it leans: lean it only as far as the way asks, and stand it up in time.
        let (off, speed) = (angle(car.yaw, way), car.speed());
        return if speed < 2.4 { tap(off, 0.05) } else { tap((off * speed / 9.81).atan().clamp(-0.7, 0.7) - lean, 0.03) };
    }
    // Steer at where it will be pointing, so it does not weave.
    tap(angle(car.yaw + car.yaw_rate * 0.22, way), 0.035)
}

/// Runs the route: looks at the game, decides which keys are down, and sends the changes as input messages.
#[allow(clippy::too_many_arguments)]
fn hands(
    mut smoke: ResMut<Smoke>,
    game: Option<ResMut<Game>>,
    (loader, shaders, streamed): (Option<Res<Loader>>, Option<Res<Shaders>>, Option<Res<Stream>>),
    stage: Option<Res<Stage>>,
    output: Res<Output>,
    adapter: Option<Res<RenderAdapterInfo>>,
    mut keys: MessageWriter<KeyboardInput>,
    mut mouse: MessageWriter<MouseMotion>,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
    mut pace: ResMut<Pace>,
    mut clock: ResMut<TimeUpdateStrategy>,
    mut sky: MessageWriter<SkyOrder>,
    mut settings: ResMut<Settings>,
    signals: Res<Signals>,
    seats: Query<(&oc_contract::Vehicle, &oc_contract::Motion, Option<&Bike>)>,
) {
    let smoke = &mut *smoke;
    if smoke.finished {
        return;
    }
    smoke.streamed = streamed.map(|s| s.count.tell());
    let now = Instant::now();
    let real = smoke.last.replace(now).map(|t| now - t);
    let spent = smoke.started.elapsed().as_secs_f32();
    let late = spent > smoke.limit;
    let (Some(mut game), Some(loader), Some(stage)) = (game, loader, stage) else {
        if late {
            finish(smoke, None, shaders.as_deref(), adapter.as_deref(), None, &mut exit);
        }
        return;
    };
    if late || loader.error.is_some() {
        let step = format!("{:?}", smoke.steps.front());
        smoke.check("time limit", false, format!("stopped at {step} after {:.0} s and {} frames", smoke.limit, smoke.settled));
        finish(smoke, Some(&loader), shaders.as_deref(), adapter.as_deref(), Some(&game), &mut exit);
        return;
    }
    if !game.ready {
        return;
    }
    if smoke.cars.is_empty() {
        smoke.cars = game.vehicles.iter().take(8).map(|v| v.entity).collect();
    }
    // The first frames after loading compile pipelines and upload meshes.
    smoke.settled += 1;
    if smoke.settled < 45 {
        return;
    }

    // Whatever took too long: the speed is always measured.
    if smoke.frames == 0 && spent > smoke.limit - LAST_SECONDS {
        let skipped = skip_to_the_end(&mut smoke.steps);
        if skipped > 0 {
            if game.driving.is_none() {
                smoke.steps.pop_front();
            }
            smoke.check("time", false, format!("{skipped} steps left out after {spent:.0} s"));
        }
    }

    let dt = FRAME.as_secs_f32();
    let Some(step) = smoke.steps.front().cloned() else {
        if smoke.pending.load(Ordering::SeqCst) == 0 {
            finish(smoke, Some(&loader), shaders.as_deref(), adapter.as_deref(), Some(&game), &mut exit);
        }
        return;
    };
    let first = smoke.frames == 0;
    if first {
        smoke.mark = game.focus();
        (smoke.peak, smoke.waypoint, smoke.stuck, smoke.shot_sent) = (0.0, 0, 0.0, false);
    }
    let free = matches!(step, Do::Speed { .. });
    let real = real.map_or(0.0, |r| r.as_secs_f32());
    if let Do::Speed { name, .. } = step
        && smoke.t > 0.5
    {
        // The first half second is spent on the jump to the place.
        let ms = real * 1000.0;
        smoke.times.push((name, ms));
        if ms > 33.0 {
            smoke.slow.push(json!({ "ms": ms.round(), "place": name, "frame": smoke.frames }));
        }
    }
    // Without the limit the game runs on the real clock, so its load per second is what a player has.
    pace.frame = (!free).then_some(FRAME);
    *clock = if free { TimeUpdateStrategy::Automatic } else { TimeUpdateStrategy::ManualDuration(FRAME) };
    let dt = if free { real } else { dt };
    smoke.t += dt;
    smoke.frames += 1;
    let t = smoke.t;
    let p = game.focus();
    let speed = game.driving.map_or(game.walker.velocity.length(), |i| game.vehicles[i].car.speed());
    let mut out = Hands::default();
    let mut done = false;
    let aim = |out: &mut Hands, yaw: f32| {
        // A hand turns the view at most this fast.
        out.turn = angle(game.eye.yaw, yaw).clamp(-6.0 * dt, 6.0 * dt);
        angle(game.eye.yaw, yaw).abs() < 0.25
    };
    let steer = |out: &mut Hands, to: Vec2| {
        let Some(i) = game.driving else { return };
        let v = &game.vehicles[i];
        let way = wheel(&v.car, seats.get(v.entity).ok().and_then(|(.., bike)| bike).map(|b| b.lean), to);
        if way != 0.0 {
            out.keys.push(if way > 0.0 { KeyCode::KeyD } else { KeyCode::KeyA });
        }
    };

    match &step {
        Do::Wait(seconds) => done = t >= *seconds,
        Do::Walk { to, run } => {
            let d = *to - flat(p);
            if aim(&mut out, d.x.atan2(d.y)) {
                out.keys.push(KeyCode::KeyW);
                if *run {
                    out.keys.push(KeyCode::ShiftLeft);
                }
            }
            smoke.peak = smoke.peak.max(speed);
            if d.length() < 0.6 {
                let (peak, want) = (smoke.peak, if *run { 4.3 } else { 1.8 });
                smoke.check(if *run { "run" } else { "walk" }, peak > want && peak < 4.7, format!("{peak:.2} m/s to {to}"));
                done = true;
            } else if t > 25.0 {
                smoke.check("walk", false, format!("stuck at {p} on the way to {to}"));
                done = true;
            }
        }
        Do::Jump => {
            if t < 0.1 {
                out.keys.push(KeyCode::Space);
            }
            smoke.peak = smoke.peak.max(p.y - smoke.mark.y);
            if t > 0.4 && game.walker.grounded || t > 3.0 {
                let peak = smoke.peak;
                smoke.check("jump", peak > 0.6 && peak < 1.2 && game.walker.grounded, format!("{peak:.2} m high"));
                done = true;
            }
        }
        Do::Push { yaw, seconds } => {
            if aim(&mut out, *yaw) {
                out.keys.push(KeyCode::KeyW);
            }
            if t > *seconds {
                let inside = game.solids.slide(flat(p), 0.3, p.y + 0.4, p.y + 1.7).1.is_some();
                // Between the camera and the player's head there must be nothing.
                let head = p + Vec3::Y * 1.5;
                let to = game.eye.place - head;
                let clear = game.solids.sweep(head, to.normalize(), to.length(), 0.02) > to.length() - 0.05;
                let ok = game.walker.blocked && !inside && clear;
                smoke.check("wall", ok, format!("blocked {}, inside {inside}, camera clear {clear}, at {p}", game.walker.blocked));
                done = true;
            }
        }
        Do::GetIn(i) => {
            let Some(i) = game.vehicles.iter().position(|v| smoke.cars.get(*i) == Some(&v.entity)) else {
                smoke.check("get in", false, format!("car {i} is gone"));
                smoke.steps.pop_front();
                (smoke.t, smoke.frames) = (0.0, 0);
                return;
            };
            let i = &i;
            if first && p.distance(game.vehicles[*i].car.position) > 40.0 {
                // Too far to walk in a smoke run: start on the pavement beside it.
                let car = &game.vehicles[*i].car;
                let (at, yaw) = (flat(car.position) - crate::car::left(car.yaw) * 2.6, car.yaw);
                game.place(at, yaw);
                return;
            }
            if game.driving == Some(*i) {
                smoke.check("get in", true, game.models[game.vehicles[*i].model].name.clone());
                done = true;
            } else if game.car_in_reach() == Some(*i) && speed < 0.4 {
                if t % 0.4 < 0.1 {
                    out.keys.push(KeyCode::KeyF);
                }
            } else if game.car_in_reach() != Some(*i) {
                let d = flat(game.vehicles[*i].car.position) - flat(p);
                if aim(&mut out, d.x.atan2(d.y)) {
                    out.keys.push(KeyCode::KeyW);
                }
            }
            if t > 25.0 {
                smoke.check("get in", false, format!("not in car {i}; at {p}"));
                done = true;
            }
        }
        Do::Drive { through, speed: limit } => {
            let to = through[smoke.waypoint];
            let stand = |v: &crate::game::Vehicle| Stand {
                id: v.entity,
                at: flat(v.car.position),
                yaw: v.car.yaw,
                half: game.models[v.model].half(),
                velocity: v.car.velocity,
                manned: !smoke.parked.contains(&v.entity)
                    && seats.get(v.entity).is_ok_and(|(v, motion, _)| v.seats[0].is_some() || *motion == oc_contract::Motion::Guided),
            };
            if first {
                (smoke.round, smoke.waited, smoke.slowed) = (Round::default(), 0.0, None);
            }
            let (mut waits, mut backs) = (None, false);
            if let Some(i) = game.driving {
                let me = stand(&game.vehicles[i]);
                let near = |v: &&crate::game::Vehicle| v.entity != me.id && flat(v.car.position).distance(me.at) < 40.0;
                let mut others: Vec<Stand> = game.vehicles.iter().filter(near).map(stand).collect();
                if let Some(id) = stands_for_good(&me, &others, &signals, smoke.waited) {
                    let what = seats.get(id).map(|(v, motion, _)| format!("{motion:?}, driver {:?}, blinker {}", v.seats[0], v.blinker));
                    info!("goes round car {id}, which stood for {:.0} s: {}", smoke.waited, what.unwrap_or_default());
                    smoke.parked.push(id);
                    others.iter_mut().filter(|o| o.id == id).for_each(|o| o.manned = false);
                }
                let (aim, pace, back) = smoke.round.step(&me, to, &others, smoke.stuck, dt);
                backs = back;
                waits = must_wait(&me, &others, &signals).filter(|_| !back);
                if smoke.slowed.is_none() {
                    smoke.slowed.clone_from(&waits);
                }
                if !back {
                    steer(&mut out, aim);
                }
                if back && speed > -pace || !back && (waits.is_some() && speed > 0.4 || speed > pace + 1.0) {
                    out.keys.push(KeyCode::KeyS);
                } else if !back && waits.is_none() && speed < limit.min(pace) {
                    out.keys.push(KeyCode::KeyW);
                }
            }
            smoke.peak = smoke.peak.max(speed);
            smoke.stuck = if speed.abs() < 0.3 && waits.is_none() && !backs { smoke.stuck + dt } else { 0.0 };
            smoke.waited = if speed.abs() < 0.3 && waits.is_some() { smoke.waited + dt } else { 0.0 };
            if flat(p).distance(to) < 4.5 + speed.abs() * 0.12 {
                smoke.waypoint += 1;
                if smoke.waypoint == through.len() {
                    // Behind somebody who drives slowly, or before a light, nobody gets up to speed.
                    let (peak, slowed) = (smoke.peak, smoke.slowed.take());
                    if smoke.clearing {
                        smoke.clearing = false;
                    } else {
                        let enough = limit * if slowed.is_some() { 0.25 } else { 0.55 };
                        let why = slowed.map_or(String::new(), |w| format!(", slowed down by {w}"));
                        smoke.check("drive", game.driving.is_some() && peak > enough, format!("top {peak:.1} m/s to {to}{why}"));
                    }
                    done = true;
                }
            } else if t > DRIVE_SECONDS || smoke.stuck > 4.0 || smoke.waited > WAIT_SECONDS {
                if smoke.clearing {
                    smoke.clearing = false;
                } else {
                    let why = waits.map_or(String::new(), |w| format!(", {:.0} s behind {w}", smoke.waited));
                    smoke.check("drive", false, format!("at {p}, {speed:.1} m/s, on the way to {to}{why}"));
                }
                done = true;
            }
        }
        Do::Brake(least) => {
            if first {
                smoke.peak = speed;
                smoke.tries += 1;
                // A brake only counts from the minimum speed; a car ahead that slowed the run is driven past first.
                let ahead = game.driving.is_some_and(|i| {
                    let me = &game.vehicles[i];
                    let (at, fwd) = (flat(me.car.position), crate::car::forward(me.car.yaw));
                    game.vehicles.iter().any(|o| {
                        let d = flat(o.car.position) - at;
                        o.entity != me.entity && d.length() < 40.0 && d.dot(fwd) > 0.0
                    })
                });
                if speed.abs() < *least && ahead && smoke.tries < 3 {
                    if let Some(i) = game.driving {
                        let me = &game.vehicles[i];
                        let to = flat(me.car.position) + crate::car::forward(me.car.yaw) * 60.0;
                        smoke.steps.pop_front();
                        smoke.steps.push_front(Do::Brake(*least));
                        smoke.steps.push_front(Do::Drive { through: vec![to], speed: *least + 3.0 });
                        smoke.clearing = true;
                        (smoke.t, smoke.frames) = (0.0, 0);
                        return;
                    }
                }
            }
            if speed > 0.65 {
                out.keys.push(KeyCode::KeyS);
            } else if speed < -0.65 {
                out.keys.push(KeyCode::KeyW);
            }
            out.keys.push(KeyCode::Space);
            if speed.abs() < 0.1 && t > 0.1 || t > 12.0 {
                let (from, way) = (smoke.peak.abs(), p.distance(smoke.mark));
                let ok = speed.abs() < 0.1 && from >= *least && (from < 5.0 || way < from * from / 8.0);
                let tries = smoke.tries;
                smoke.tries = 0;
                smoke.check("brake", ok, format!("from {from:.1} m/s in {way:.1} m, try {tries}"));
                done = true;
            }
        }
        Do::Crash { at } => {
            steer(&mut out, *at);
            if speed < 9.0 {
                out.keys.push(KeyCode::KeyW);
            }
            if first {
                smoke.waypoint = game.hits;
            }
            smoke.stuck = if speed.abs() < 0.5 && t > 1.0 { smoke.stuck + dt } else { 0.0 };
            if smoke.stuck > 0.5 || t > 15.0 {
                let ok = game.hits > smoke.waypoint && smoke.stuck > 0.5;
                smoke.check("crash", ok, format!("{} hits, stopped at {p}", game.hits - smoke.waypoint));
                done = true;
            }
        }
        Do::Reverse(seconds) => {
            out.keys.push(KeyCode::KeyS);
            if t > *seconds {
                smoke.check("reverse", speed < -1.0, format!("{speed:.1} m/s"));
                done = true;
            }
        }
        Do::GetOut => {
            if t < 0.1 {
                out.keys.push(KeyCode::KeyF);
            }
            if t > 0.3 {
                let out_of = game.driving.is_none();
                let free = game.solids.slide(flat(p), 0.3, p.y + 0.4, p.y + 1.7).1.is_none();
                smoke.check("get out", out_of && free, format!("at {p}"));
                done = true;
            }
        }
        Do::Stand { at, yaw, pitch } => {
            game.place(*at, *yaw);
            game.eye.pitch = *pitch;
            done = true;
        }
        Do::Copter { at, yaw } => {
            if first {
                let body = oc_contract::Body { at: *at, yaw: *yaw, ..default() };
                let shown = oc_police::wants::Helicopter { roll: 0.12, turns: true, ..default() };
                smoke.copter = Some(commands.spawn((body, shown)).id());
            }
            done = t > 0.3;
        }
        Do::CopterAway => {
            if let Some(it) = smoke.copter.take() {
                commands.entity(it).try_despawn();
            }
            done = true;
        }
        Do::Beside(i) => {
            done = true;
            let Some(v) = game.vehicles.iter().find(|v| smoke.cars.get(*i) == Some(&v.entity)) else {
                smoke.check("beside", false, format!("car {i} is gone"));
                smoke.steps.pop_front();
                (smoke.t, smoke.frames) = (0.0, 0);
                return;
            };
            let car = &v.car;
            let at = flat(car.position) + crate::car::left(car.yaw) * 3.0 - crate::car::forward(car.yaw) * 4.0;
            let d = flat(car.position) - at;
            game.place(at, d.x.atan2(d.y) + 0.3);
            game.eye.pitch = 0.05;
        }
        Do::Speed { at, .. } => {
            if first {
                game.place(*at, 0.0);
            }
            out.turn = std::f32::consts::TAU / SPEED_SECONDS * dt;
            done = t > SPEED_SECONDS + 0.5;
        }
        Do::Tap(key) => {
            if t < 0.1 {
                out.keys.push(*key);
            }
            done = t > 0.2;
        }
        Do::Hour(want) => {
            if first {
                smoke.hour = *want;
                sky.write(SkyOrder { hour: Some(HOURS[*want].0), weather: Some("clear".into()), seconds: 0.0 });
            }
            done = t > 0.3;
        }
        Do::Weather(name) => {
            if first {
                sky.write(SkyOrder { hour: None, weather: Some((*name).into()), seconds: 0.0 });
            }
            done = t > 0.3;
        }
        Do::Picture(want) => {
            settings.picture = *want;
            done = t > 0.3;
        }
        Do::Shot(name) => {
            // A few frames so the picture shows this very place.
            if smoke.frames == 6 && !smoke.shot_sent {
                smoke.shot_sent = true;
                let image = output.image.clone().expect("the smoke draws into an image");
                let (path, name) = (smoke.dir.join(format!("{name}.png")), name.to_string());
                let (shots, pending, coming) = (smoke.shots.clone(), smoke.pending.clone(), smoke.coming.clone());
                pending.fetch_add(1, Ordering::SeqCst);
                coming.fetch_add(1, Ordering::SeqCst);
                let (scene, hour) = (stage.picture, HOURS[smoke.hour].1);
                commands.spawn(Screenshot::image(image)).observe(move |shot: On<ScreenshotCaptured>| {
                    let (shots, name) = (shots.clone(), name.clone());
                    save_apart(&shot.image, path.clone(), pending.clone(), move |result| {
                        let (ok, detail) = match result {
                            Ok(colours) => (colours > 24, format!("{colours} colours")),
                            Err(e) => (false, e),
                        };
                        shots.lock().unwrap().push(json!({
                            "file": format!("{name}.png"), "scene": [scene.x, scene.y], "hour": hour, "ok": ok, "detail": detail
                        }));
                    });
                    coming.fetch_sub(1, Ordering::SeqCst);
                });
            }
            done = smoke.frames > 8 && smoke.coming.load(Ordering::SeqCst) == 0;
        }
    }

    // Only changes are sent, like a keyboard does.
    let send = |keys: &mut MessageWriter<KeyboardInput>, key: KeyCode, state: ButtonState| {
        keys.write(KeyboardInput {
            key_code: key,
            logical_key: logical(key),
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
    };
    if done {
        out.keys.clear();
        smoke.steps.pop_front();
        (smoke.t, smoke.frames) = (0.0, 0);
    }
    for key in smoke.held.iter().filter(|k| !out.keys.contains(k)) {
        send(&mut keys, *key, ButtonState::Released);
    }
    for key in out.keys.iter().filter(|k| !smoke.held.contains(k)) {
        send(&mut keys, *key, ButtonState::Pressed);
    }
    smoke.held = out.keys;
    if out.turn != 0.0 {
        mouse.write(MouseMotion { delta: Vec2::new(-out.turn / 0.0025, 0.0) });
    }
}

/// Writes a captured picture beside the game, tells `then` how it went, and takes one from `pending`. Packing takes some 40 ms and a
/// busy disk up to a second: in the frame itself that is a stop which no player has, and it hides those that they do have.
pub(crate) fn save_apart(
    image: &Image,
    path: PathBuf,
    pending: Arc<AtomicUsize>,
    then: impl FnOnce(Result<usize, String>) + Send + 'static,
) {
    let image = image.clone();
    let write = move || {
        then(save(&image, &path));
        pending.fetch_sub(1, Ordering::SeqCst);
    };
    // A browser has no threads.
    if cfg!(target_arch = "wasm32") {
        write();
    } else {
        std::thread::spawn(write);
    }
}

/// Writes a captured picture and returns how many different colours it has.
fn save(image: &Image, path: &Path) -> Result<usize, String> {
    let data = image.data.as_ref().ok_or("the picture is empty")?;
    let size = image.size();
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), size.x, size.y);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().and_then(|mut w| w.write_image_data(data)).map_err(|e| e.to_string())?;
    let colours: std::collections::HashSet<&[u8]> = data.chunks_exact(4).step_by(7).collect();
    Ok(colours.len())
}

pub(crate) fn statistics(times: &[f32]) -> Value {
    if times.is_empty() {
        return Value::Null;
    }
    let mut sorted = times.to_vec();
    sorted.sort_by(f32::total_cmp);
    let at = |q: f32| sorted[((sorted.len() - 1) as f32 * q) as usize];
    let round = |v: f32| (v as f64 * 100.0).round() / 100.0;
    json!({
        "frames": sorted.len(), "averageMs": round(sorted.iter().sum::<f32>() / sorted.len() as f32), "p50Ms": round(at(0.5)),
        "p95Ms": round(at(0.95)), "p99Ms": round(at(0.99)), "maxMs": round(at(1.0)), "over16Ms": sorted.iter().filter(|t| **t > 16.7).count(),
    })
}

fn finish(
    smoke: &mut Smoke,
    loader: Option<&Loader>,
    shaders: Option<&Shaders>,
    adapter: Option<&RenderAdapterInfo>,
    game: Option<&Game>,
    exit: &mut MessageWriter<AppExit>,
) {
    smoke.finished = true;
    let shots = smoke.shots.lock().unwrap().clone();
    let bad: Vec<String> = shots.iter().filter(|s| s["ok"] != true).map(|s| s["file"].to_string()).collect();
    smoke.check("pictures", bad.is_empty() && !shots.is_empty(), format!("{} taken, bad: {bad:?}", shots.len()));
    if let Some(shaders) = shaders {
        let faults = shaders.faults();
        smoke.check("shaders", faults.is_empty(), format!("built before the first picture, but for {faults:?}"));
    }
    let errors = errors();
    smoke.check("errors", errors.is_empty(), format!("{} logged", errors.len()));
    let faults = faults::all();
    let times: u64 = faults.iter().map(|f| f.times).sum();
    let texts: Vec<&str> = faults.iter().map(|f| f.text.as_str()).collect();
    smoke.check("engine faults", faults.is_empty(), format!("{times} in all, {} different {texts:?}", faults.len()));
    let all: Vec<f32> = smoke.times.iter().map(|t| t.1).collect();
    let mut places: Vec<&str> = smoke.times.iter().map(|t| t.0).collect();
    places.dedup();
    let by_place: serde_json::Map<String, Value> = places
        .iter()
        .map(|p| (p.to_string(), statistics(&smoke.times.iter().filter(|t| t.0 == *p).map(|t| t.1).collect::<Vec<_>>())))
        .collect();
    let slow = statistics(&all);
    smoke.check("frame time", slow["p95Ms"].as_f64().is_some_and(|t| t < 16.7), format!("{slow}"));
    let mut slowest = std::mem::take(&mut smoke.slow);
    slowest.sort_by(|a, b| b["ms"].as_f64().unwrap_or(0.0).total_cmp(&a["ms"].as_f64().unwrap_or(0.0)));
    let report = json!({
        "framesOver33Ms": slowest.len(),
        "slowestFrames": &slowest[..slowest.len().min(10)],
        "schema": "opencity-bevy.smoke.v1",
        "version": env!("CARGO_PKG_VERSION"),
        "pass": !smoke.failed,
        "seconds": smoke.started.elapsed().as_secs_f32(),
        "gpu": adapter.map(|a| json!({ "name": a.name, "backend": format!("{:?}", a.backend), "driver": a.driver_info })),
        "playedAtFps": (1.0 / FRAME.as_secs_f32()).round(),
        "frameTimeNote": "main loop and a finished GPU, no vsync and no frame limit, only the speed part at the end of the route",
        "frameTimes": slow,
        "frameTimesByPlace": by_place,
        "load": loader.map(|l| json!({ "seconds": l.seconds, "chunks": l.chunks, "triangles": l.triangles })),
        "streamed": smoke.streamed,
        "shaders": shaders.map(Shaders::report),
        "solids": game.map(|g| g.solids.len()),
        "cars": game.map(|g| g.vehicles.len()),
        "checks": smoke.checks,
        "errors": errors,
        "engineFaults": faults::report(),
        "shots": shots,
    });
    let path = smoke.dir.join("smoke.json");
    if let Err(e) = std::fs::write(&path, format!("{report:#}\n")) {
        eprintln!("{}: {e}", path.display());
        smoke.failed = true;
    }
    println!("smoke: {} ({} checks), {}", if smoke.failed { "FAIL" } else { "PASS" }, smoke.checks.len(), path.display());
    exit.write(if smoke.failed { AppExit::error() } else { AppExit::Success });
}

/// Waits until the GPU has finished the frame, so a frame's time holds all of its work.
pub fn wait_for_gpu(device: Res<RenderDevice>) {
    let _ = device.poll(bevy::render::render_resource::PollType::wait_indefinitely());
}

pub struct SmokePlugin {
    pub dir: PathBuf,
    /// Real seconds before it gives up.
    pub limit: f32,
}

impl Plugin for SmokePlugin {
    fn build(&self, app: &mut App) {
        std::fs::create_dir_all(&self.dir).expect("cannot make the output folder");
        // If the renderer itself hangs, nothing above can end the run.
        let hard = Duration::from_secs_f32(self.limit + 20.0);
        std::thread::spawn(move || {
            std::thread::sleep(hard);
            eprintln!("smoke: hung, giving up after {hard:?}");
            std::process::exit(3);
        });
        app.insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
            .insert_resource(Smoke {
                dir: self.dir.clone(),
                limit: self.limit,
                steps: route().into(),
                t: 0.0,
                frames: 0,
                held: Vec::new(),
                mark: Vec3::ZERO,
                peak: 0.0,
                waypoint: 0,
                stuck: 0.0,
                waited: 0.0,
                slowed: None,
                tries: 0,
                clearing: false,
                parked: Vec::new(),
                round: Round::default(),
                checks: Vec::new(),
                failed: false,
                times: Vec::new(),
                slow: Vec::new(),
                streamed: None,
                last: None,
                started: Instant::now(),
                shots: default(),
                pending: default(),
                coming: default(),
                shot_sent: false,
                settled: 0,
                finished: false,
                cars: Vec::new(),
                hour: 0,
                copter: None,
            })
            .add_plugins(PacePlugin)
            .add_systems(First, hands);
        app.sub_app_mut(RenderApp).add_systems(Render, wait_for_gpu.after(RenderSystems::Render));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::{Car, Model, Pedals, STEP};

    /// The picture is whole in its file when nothing is pending any more, and a file that cannot be is told.
    #[test]
    fn a_picture_is_written_apart_from_the_frame() {
        use bevy::{asset::RenderAssetUsages, render::render_resource::*};
        let size = Extent3d { width: 64, height: 32, depth_or_array_layers: 1 };
        let dots: Vec<u8> = (0..64 * 32u32).flat_map(|i| [i as u8, (i >> 3) as u8, 7, 255]).collect();
        let image = Image::new(size, TextureDimension::D2, dots.clone(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        let folder = std::env::temp_dir().join(format!("oc-shots-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let pending = Arc::new(AtomicUsize::new(2));
        let told = Arc::new(Mutex::new(Vec::new()));
        for path in [folder.join("a.png"), folder.join("no such folder/b.png")] {
            let told = told.clone();
            save_apart(&image, path, pending.clone(), move |r| told.lock().unwrap().push(r.is_ok()));
        }
        let began = Instant::now();
        while pending.load(Ordering::SeqCst) > 0 {
            assert!(began.elapsed() < Duration::from_secs(20), "never written");
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut told = told.lock().unwrap().clone();
        told.sort();
        assert_eq!(told, [false, true]);
        let file = std::io::BufReader::new(std::fs::File::open(folder.join("a.png")).unwrap());
        let mut reader = png::Decoder::new(file).read_info().unwrap();
        let mut back = vec![0; dots.len()];
        reader.next_frame(&mut back).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(back == dots, "another picture came back");
    }

    /// The start of the route when the kerb is full: a parked car close ahead, one behind, and the lane to the left.
    #[test]
    fn the_driver_gets_out_from_between_parked_cars_and_never_waits_for_them() {
        let read = |id: &str| Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cars/{id}.json"))).unwrap();
        let model = read("mote_hatch");
        let long = model.half().y * 2.0;
        let world = crate::collide::World::default();
        for (ahead, behind) in [(2.0, 2.5), (1.2, 6.0), (7.0, 1.5), (3.0, 1.5)] {
            let parked = |x: f32| Car::new(Vec3::new(x, 0.0, 256.9), std::f32::consts::FRAC_PI_2);
            let mut car = parked(250.0);
            let kerb = [parked(250.0 + long + ahead), parked(250.0 - long - behind), parked(250.0 + 2.0 * long + ahead + 1.5)];
            let stand = |n: u32, c: &Car| Stand {
                id: Entity::from_raw_u32(n).unwrap(),
                at: flat(c.position),
                yaw: c.yaw,
                half: model.half(),
                velocity: c.velocity,
                manned: false,
            };
            let others: Vec<Stand> = kerb.iter().zip(2..).map(|(c, n)| stand(n, c)).collect();
            let (to, mut round, mut stuck, mut t) = (Vec2::new(300.0, 254.2), Round::default(), 0.0, 0.0);
            let dt = FRAME.as_secs_f32();
            while flat(car.position).distance(to) > 5.0 {
                let me = stand(1, &car);
                assert_eq!(must_wait(&me, &others, &Signals::default()), None);
                let (aim, pace, back) = round.step(&me, to, &others, stuck, dt);
                let drive = match back {
                    true => -f32::from(car.speed() > -pace),
                    false if car.speed() > pace + 1.0 => -1.0,
                    false => f32::from(car.speed() < pace.min(12.0)),
                };
                let pedals = Pedals { drive, steer: if back { 0.0 } else { wheel(&car, None, aim) }, ..default() };
                for _ in 0..(dt / STEP).round() as u32 {
                    car.drive(&model, pedals, STEP);
                    car.collide(&model, &world);
                }
                for other in &kerb {
                    let hit = car.closing(&model, other, &model);
                    assert!(hit.is_none(), "{ahead} {behind}: touched {hit:?} at {} after {t:.1} s", car.position);
                }
                stuck = if car.speed().abs() < 0.3 && !back { stuck + dt } else { 0.0 };
                t += dt;
                assert!(t < 20.0, "{ahead} {behind}: still at {}", car.position);
            }
        }
    }

    /// A bike by the kerb, with another and a car close ahead: the nearest of them changes, and it must not back for ever. In the
    /// lane it picks up speed.
    #[test]
    fn the_driver_rides_a_bike_out_past_a_row() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let car = Model::read(&root.join("assets/cars/mote_hatch.json")).unwrap();
        let model = crate::ride::read(&root.join("assets/vehicles/basalt_roadster.json")).unwrap();
        let spec = model.bike.as_ref().unwrap().spec;
        let world = crate::collide::World::default();
        let parked = |x: f32, z: f32| Car::new(Vec3::new(x, 0.0, z), std::f32::consts::FRAC_PI_2);
        let mut me = parked(250.0, 256.9);
        let mut bike = Bike::new(me.position, me.yaw);
        let row = [(253.0, 257.4, &model), (257.5, 256.9, &car), (264.0, 256.9, &car), (271.0, 256.9, &car), (290.0, 256.9, &car)];
        let row = row.map(|(x, z, m)| (parked(x, z), m));
        let stand = |n: u32, c: &Car, m: &Model| Stand {
            id: Entity::from_raw_u32(n).unwrap(),
            at: flat(c.position),
            yaw: c.yaw,
            half: m.half(),
            velocity: c.velocity,
            manned: false,
        };
        let others: Vec<Stand> = row.iter().zip(2..).map(|((c, m), n)| stand(n, c, m)).collect();
        let (to, mut round, mut stuck, mut t, mut top) = (Vec2::new(300.0, 254.2), Round::default(), 0.0, 0.0, 0.0f32);
        let dt = FRAME.as_secs_f32();
        while flat(me.position).distance(to) > 5.0 {
            let (aim, pace, back) = round.step(&stand(1, &me, &model), to, &others, stuck, dt);
            let drive = match back {
                true => -f32::from(me.speed() > -pace),
                false if me.speed() > pace + 1.0 => -1.0,
                false => f32::from(me.speed() < pace.min(13.0)),
            };
            let pedals = Pedals { drive, steer: if back { 0.0 } else { wheel(&me, Some(bike.lean), aim) }, ..default() };
            crate::ride::step(&mut me, &mut bike, spec, pedals, true, false, &world, dt);
            for (other, m) in &row {
                let hit = me.closing(&model, other, m);
                assert!(hit.is_none(), "touched {hit:?} at {} after {t:.1} s", me.position);
            }
            stuck = if me.speed().abs() < 0.3 && !back { stuck + dt } else { 0.0 };
            (t, top) = (t + dt, top.max(me.speed()));
            assert!(t < 20.0 && bike.fall.is_none(), "{:?} at {}, top {top:.1}", bike.fall, me.position);
        }
        assert!(top > 8.0, "{top}");
    }

    #[test]
    fn a_driven_car_and_nothing_else_makes_the_driver_wait() {
        let car = |n: u32, z: f32, manned: bool| Stand {
            id: Entity::from_raw_u32(n).unwrap(),
            at: Vec2::new(0.0, z),
            yaw: 0.0,
            half: Vec2::new(0.9, 2.1),
            velocity: Vec2::ZERO,
            manned,
        };
        let me = car(1, 0.0, true);
        assert!(must_wait(&me, &[car(2, 6.0, false)], &Signals::default()).is_none());
        assert!(must_wait(&me, &[car(2, 6.0, true)], &Signals::default()).is_some_and(|w| w.contains("car")));
    }

    /// As in the runs of 22 December: a car stood askew between a parked one and the lane, somebody at the wheel, for good.
    #[test]
    fn the_driver_goes_round_a_car_that_never_drives_on_but_not_round_a_queue() {
        let car = |n: u32, x: f32, z: f32, manned: bool| Stand {
            id: Entity::from_raw_u32(n).unwrap(),
            at: Vec2::new(x, z),
            yaw: std::f32::consts::FRAC_PI_2,
            half: Vec2::new(0.95, 2.2),
            velocity: Vec2::ZERO,
            manned,
        };
        let me = car(1, 252.15, 255.93, true);
        let mut others = [car(2, 257.6, 255.1, true), car(3, 257.5, 256.9, false)];
        let none = Signals::default();
        assert!(must_wait(&me, &others, &none).is_some());
        assert_eq!(stands_for_good(&me, &others, &none, PATIENCE - 1.0), None);
        assert_eq!(stands_for_good(&me, &others, &none, PATIENCE + 0.1), Some(others[0].id));
        let face = crate::car::forward(me.yaw);
        let mut red = Signals::default();
        let (at, lamps) = (me.at + face * 40.0, [Lamp::Red; 4]);
        red.junctions.push(oc_traffic::wants::Junction { id: "j".into(), at, lamps, walk: default() });
        assert_eq!(stands_for_good(&me, &others, &red, QUEUE_PATIENCE + 0.1), None);
        let mut green = red;
        green.junctions[0].lamps = [Lamp::Green; 4];
        assert_eq!(stands_for_good(&me, &others, &green, PATIENCE + 0.1), None, "the first of the queue waits for a gap");
        assert_eq!(stands_for_good(&me, &others, &green, QUEUE_PATIENCE + 0.1), Some(others[0].id));
        others[0].manned = false;
        assert!(must_wait(&me, &others, &none).is_none());
        let (.., back) = Round::default().step(&me, Vec2::new(268.0, 254.2), &others, 0.0, 0.03);
        assert!(back, "it makes room first");
    }

    #[test]
    fn the_helicopter_of_the_picture_is_gone_before_the_next_one() {
        let steps = route();
        let hangs = steps.iter().position(|s| matches!(s, Do::Copter { .. })).unwrap();
        let away = steps.iter().position(|s| matches!(s, Do::CopterAway)).unwrap();
        assert_eq!(steps[hangs..away].iter().filter(|s| matches!(s, Do::Shot(_))).count(), 1);
    }

    #[test]
    fn a_late_run_still_measures_the_speed() {
        let mut steps: VecDeque<Do> = route().into();
        assert!(skip_to_the_end(&mut steps) > 90);
        assert_eq!(steps.iter().filter(|s| matches!(s, Do::Speed { .. })).count(), 5);
        assert!(!steps.iter().any(|s| matches!(s, Do::Drive { .. })));
        assert_eq!(skip_to_the_end(&mut steps), 0);
    }

    #[test]
    fn the_pace_is_thirty_frames_a_second_and_never_hurries_after_a_slow_one() {
        let start = Instant::now();
        let mut pace = Pace::default();
        // Work of 5 ms a frame: the frames still start 33.3 ms apart.
        let mut now = start;
        for _ in 0..30 {
            now = pace.next(now + Duration::from_millis(5)).unwrap();
        }
        let second = (now - start).as_secs_f32();
        assert!((second - 1.0).abs() < 0.02, "{second}");
        let late = now + Duration::from_millis(400);
        assert_eq!(pace.next(late), Some(late));
        assert_eq!(pace.next(late), Some(late + FRAME));
        pace.frame = None;
        assert_eq!(pace.next(late), None);
    }
}
