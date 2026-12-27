//! How many frames a second the game in a window draws: as many as the player allows, fewer while nobody looks at it. The frame
//! waits at its end, so nothing the player presses is read earlier than it has to be. The rules' steps do not change.
//!
//! And how fine and full the picture is, when the player leaves that to the game ([`oc_hud::auto`]). Runs that play by themselves
//! keep the quality their script says.

use crate::{
    game::Loader,
    smoke::{Pace, PacePlugin, PaceWait},
};
use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{
        RenderApp,
        diagnostic::{DiagnosticsRecorder, RenderDiagnosticsPlugin, resolve_encoder},
        renderer::{RenderGraph, RenderGraphSystems},
    },
    window::{PrimaryWindow, Window},
};
use oc_contract::{Clock, Filming, Focus, Goal, Pressed};
use oc_hud::{
    auto::{Auto, Look, May, SMOOTH, Sample},
    bindings::Bindings,
    settings::{self, LIMITS},
    wants::{AtTitle, Loading, MapSeldom, Settings, SettingsFile},
};
use oc_missions::plugin::Desk;
use oc_platform::time::Instant;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

mod steady;
pub use steady::Offers;

/// Frames a second behind another window, and as a button in the task bar. Not below ten: a step is a tenth of a second at most,
/// and with longer frames the sound's time would fall behind.
const BEHIND: u32 = 30;
const AWAY: u32 = 15;

/// How long a frame lasts at least; `limit` is in frames a second, 0 for none.
fn frame(limit: u32, focused: bool, away: bool) -> Option<Duration> {
    let most = match () {
        () if away => AWAY,
        () if !focused => BEHIND,
        () => u32::MAX,
    };
    let limit = if limit == 0 { most } else { limit.min(most) };
    (limit != u32::MAX).then(|| Duration::from_secs(1) / limit)
}

fn set_pace(
    settings: Res<Settings>,
    loader: Option<Res<Loader>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut pace: ResMut<Pace>,
) {
    let Some(window) = window else { return };
    // The city comes in a few pieces a frame: whoever looks elsewhere meanwhile should not wait longer for it.
    if loader.is_some_and(|l| !l.done) {
        pace.frame = None;
        return;
    }
    let limit = LIMITS.get(settings.limit).copied().unwrap_or(0);
    // Windows gives a window in the task bar no size at all.
    let away = window.physical_size().min_element() == 0;
    pace.frame = frame(limit, window.focused, away);
}

/// Time spent in the main schedule, ending before the frame limiter or the renderer can wait.
#[derive(Resource, Default)]
struct FrameWork {
    began: Option<Instant>,
    elapsed: f32,
}

fn begin_work(mut frame: ResMut<FrameWork>) {
    let now = Instant::now();
    if let Some(before) = frame.began.replace(now) {
        frame.elapsed = (now - before).as_secs_f32() * 1000.0;
    }
}

/// Bevy's timers cost each frame in which they run, so they run in a few frames of each second, and only while somebody asks.
const TIMED: u32 = 8;
const EVERY: f32 = 1000.0;
/// What was timed counts until the next few frames have been, and a little longer.
const KEEPS: Duration = Duration::from_millis(2500);
/// Frames timed one after the other are not further apart than this.
const TOGETHER: Duration = Duration::from_millis(500);

/// Whether the frame that is drawn next is timed. Both worlds have it.
#[derive(Resource, Clone, Default)]
struct Timers(Arc<AtomicBool>);

/// Bevy's passes time themselves whenever they find this recorder, so it is put aside while they draw.
#[derive(Resource)]
struct Aside(DiagnosticsRecorder);

fn put_aside(world: &mut World) {
    if !world.resource::<Timers>().0.load(Ordering::Relaxed)
        && let Some(recorder) = world.remove_resource::<DiagnosticsRecorder>()
    {
        world.insert_resource(Aside(recorder));
    }
}

/// Bevy closes each frame of the recorder, also one in which nothing was timed.
fn put_back(world: &mut World) {
    if let Some(Aside(recorder)) = world.remove_resource::<Aside>() {
        world.insert_resource(recorder);
    }
}

/// Which frames are timed: the first few, and then the first few of each second.
#[derive(Default)]
struct Burst {
    frames: u32,
    since: f32,
}
impl Burst {
    fn next(&mut self, elapsed: f32) -> bool {
        self.since += elapsed;
        if self.since >= EVERY {
            *self = Self::default();
        }
        self.frames = self.frames.saturating_add(1);
        self.frames <= TIMED
    }
}

/// What the renderer's passes took on average in the last few timed frames, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RenderWork {
    at: Instant,
    cpu: f32,
    gpu: Option<f32>,
}

/// When the last frame was timed.
fn last_timed(store: &DiagnosticsStore) -> Option<Instant> {
    store.iter().filter(|row| row.path().as_str().starts_with("render/")).filter_map(|row| row.measurement().map(|m| m.time)).max()
}

/// Sum the top-level passes of the frames timed together with the one of `at`. Nested spans overlap them, and split views can report
/// the same pass twice.
fn render_work(store: &DiagnosticsStore, at: Instant) -> RenderWork {
    let (mut cpu, mut gpu, mut frames) = (0.0f32, 0.0f32, vec![]);
    for row in store.iter() {
        let Some((pass, kind)) = row.path().as_str().strip_prefix("render/").and_then(|path| path.split_once('/')) else { continue };
        if pass.is_empty() || !matches!(kind, "elapsed_cpu" | "elapsed_gpu") {
            continue;
        }
        for m in row.measurements().filter(|m| m.time <= at && at.saturating_duration_since(m.time) < TOGETHER) {
            *(if kind == "elapsed_gpu" { &mut gpu } else { &mut cpu }) += m.value as f32;
            if !frames.contains(&m.time) {
                frames.push(m.time);
            }
        }
    }
    let each = 1.0 / frames.len().max(1) as f32;
    RenderWork { at, cpu: cpu * each, gpu: (gpu > 0.0).then_some(gpu * each) }
}

/// What is remembered between two frames of [`find_quality`].
#[derive(Default)]
struct Watch {
    limit: Option<usize>,
    streets: usize,
    burst: Burst,
    timed: Option<RenderWork>,
    told: Option<Instant>,
}

/// Where measurements can be taken and when the picture is allowed to get more expensive.
#[derive(bevy::ecs::system::SystemParam)]
struct Playing<'w, 's> {
    loader: Option<Res<'w, Loader>>,
    loading: Option<Res<'w, Loading>>,
    clock: Option<Res<'w, Clock>>,
    title: Option<Res<'w, AtTitle>>,
    film: Option<Res<'w, Filming>>,
    pressed: Option<Res<'w, Pressed>>,
    desk: Option<Res<'w, Desk>>,
    goal: Option<Res<'w, Goal>>,
    window: Option<Single<'w, 's, &'static Window, With<PrimaryWindow>>>,
}

impl Playing<'_, '_> {
    fn allows_measurement(&self, alone: bool) -> bool {
        self.loader.as_ref().is_none_or(|l| l.done)
            && self.loading.as_ref().is_none_or(|l| l.0 >= 1.0)
            && self.clock.as_ref().is_some_and(|c| c.dt > 0.0)
            && !self.title.as_ref().is_some_and(|t| t.0)
            && !self.film.as_ref().is_some_and(|f| f.on)
            && self.pressed.as_ref().is_none_or(|p| p.focus == Focus::Game)
            && self.window.as_ref().map_or(alone, |w| w.focused && w.physical_size().min_element() > 0)
    }

    fn allows_promotion(&self) -> bool {
        !self.desk.as_ref().is_some_and(|d| d.is_busy())
            && !self.goal.as_ref().is_some_and(|g| !g.text.is_empty() || g.seconds_left.is_some())
    }
}

/// Who the quality is found for.
#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub enum Finds {
    /// A player with a window, who may have left it to the game.
    Player,
    /// A script that tries it out, without a window (`quality 1 auto`). What is measured is told.
    Script,
    /// A script with a quality of its own: the same is measured and told, and nothing changes.
    Nothing,
}

/// Lets the quality look after itself, and keeps what it came to for the next time.
fn find_quality(
    playing: Playing,
    (frame, diagnostics, finds, timers): (Res<FrameWork>, Option<Res<DiagnosticsStore>>, Res<Finds>, Option<Res<Timers>>),
    mut auto: ResMut<Auto>,
    mut watch: Local<Watch>,
    mut settings: ResMut<Settings>,
    (file, bindings): (Option<Res<SettingsFile>>, Option<Res<Bindings>>),
) {
    let watch = &mut *watch;
    let (nothing, alone) = (*finds == Finds::Nothing, *finds != Finds::Player);
    let time = |on: bool| {
        if let Some(timers) = &timers {
            timers.0.store(on, Ordering::Relaxed);
        }
    };
    if !settings.auto && !nothing {
        time(false);
        if watch.limit.is_some() {
            (*auto, *watch) = default();
        }
        if settings.thin {
            settings.thin = false;
        }
        return;
    }
    // The player has a word on people and cars: whatever is tried ends, and the rest begins anew.
    if watch.limit.is_some() && watch.streets != settings.streets {
        settings.quality = auto.trying().map_or(settings.quality, |before| before.quality);
        settings.thin = false;
        (*auto, *watch) = default();
    }
    watch.streets = settings.streets;
    if watch.limit.replace(settings.limit) != Some(settings.limit) {
        auto.suspend();
    }
    if !playing.allows_measurement(alone) {
        time(false);
        watch.burst = Burst::default();
        auto.suspend();
        return;
    }
    time(watch.burst.next(frame.elapsed));
    let Some(start) = frame.began else { return };
    let now = Instant::now();
    let main = (now - start).as_secs_f32() * 1000.0;
    if let Some(store) = diagnostics.as_deref()
        && let Some(at) = last_timed(store).filter(|at| watch.timed.is_none_or(|t| t.at != *at))
    {
        watch.timed = Some(render_work(store, at));
    }
    let timed = watch.timed.filter(|t| now.saturating_duration_since(t.at) < KEEPS);
    let (render, gpu) = timed.map_or((0.0, None), |t| (t.cpu, t.gpu));
    if alone && watch.told.is_none_or(|told| now.saturating_duration_since(told) > Duration::from_secs(8)) {
        watch.told = Some(now);
        info!("quality: the game takes {main:.2} ms, drawing {render:.2}, the graphics card {gpu:?}");
    }
    // Native rendering is pipelined. On the web the main and render schedules share a thread.
    let cpu = if cfg!(target_arch = "wasm32") { main + render } else { main.max(render) };
    let look = Look { quality: settings.quality, thin: settings.thin };
    let may = May { raise: playing.allows_promotion(), thin: settings.streets == 0 };
    let (after, next) = auto.frame(look, Sample { elapsed: frame.elapsed, cpu, gpu }, wanted(settings.limit), may);
    let tried = std::mem::replace(&mut *auto, after).trying();
    if nothing {
        return;
    }
    if let Some(next) = next {
        (settings.quality, settings.thin) = (next.quality, next.thin);
        let why = if auto.trying().is_some() { ", to see whether that helps" } else { "" };
        if next.quality != look.quality {
            info!("the quality is {} now{why}", settings::QUALITIES[next.quality]);
        }
        if next.thin != look.thin {
            info!("the streets have {} now{why}", if next.thin { "fewer people and cars" } else { "all their people and cars" });
        }
    } else if let Some(before) = tried.filter(|_| auto.trying().is_none()) {
        let quality = settings::QUALITIES[settings.quality];
        let what = if before.quality != look.quality { "" } else { ", with fewer people and cars," };
        info!("the quality is {quality}{what} for good reason: frames got clearly shorter");
    } else {
        return;
    }
    // The next session does not begin in the middle of a trial.
    if auto.trying().is_some() {
        return;
    }
    if let (Some(SettingsFile(Some(path))), Some(bindings)) = (file.as_deref(), bindings)
        && let Err(e) = settings::write(path, &settings, &bindings)
    {
        warn!("settings are not saved: {e}");
    }
}

/// Whether the processor is too slow, from what a frame and the game's side of it take, second by second. With the map drawn less often
/// that side is a little shorter, so the way back is further.
#[derive(Default)]
struct Slow {
    frames: f32,
    elapsed: f32,
    work: f32,
    /// Seconds in a row that speak against what it is now.
    against: u8,
    is: bool,
}
impl Slow {
    fn frame(&mut self, elapsed: f32, work: f32, budget: f32) -> bool {
        (self.frames, self.elapsed, self.work) = (self.frames + 1.0, self.elapsed + elapsed, self.work + work);
        if self.elapsed >= 1000.0 {
            let part = |ms: f32| ms / self.frames / budget;
            let against = if self.is { part(self.work) < 0.75 } else { part(self.work) >= 0.9 && part(self.elapsed) > 1.1 };
            self.against = if against { self.against + 1 } else { 0 };
            if self.against >= 5 {
                (self.against, self.is) = (0, !self.is);
            }
            (self.frames, self.elapsed, self.work) = (0.0, 0.0, 0.0);
        }
        self.is
    }
}

/// Where the processor is too slow the small map is drawn less often. A script that only measures keeps it as it is.
fn rest_map(
    playing: Playing,
    frame: Res<FrameWork>,
    finds: Res<Finds>,
    settings: Res<Settings>,
    map: Option<ResMut<MapSeldom>>,
    mut slow: Local<Slow>,
) {
    let (Some(mut map), Some(start)) = (map, frame.began) else { return };
    if *finds != Finds::Nothing && playing.allows_measurement(*finds == Finds::Script) {
        let work = (Instant::now() - start).as_secs_f32() * 1000.0;
        let before = slow.is;
        if slow.frame(frame.elapsed.min(100.0), work.min(100.0), wanted(settings.limit)) != before {
            info!("the small map is drawn {} now", if slow.is { "20 times a second at most" } else { "in every frame" });
            map.0 = slow.is;
        }
    }
}

/// Milliseconds a frame should take with this limit.
fn wanted(limit: usize) -> f32 {
    match LIMITS.get(limit) {
        Some(&limit) if limit > 0 => 1000.0 / limit as f32,
        _ => SMOOTH,
    }
}

/// Only for a player with a window; runs that play by themselves have a pace of their own.
pub struct LimitPlugin;
impl Plugin for LimitPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PacePlugin).add_systems(PostUpdate, set_pace);
    }
}

/// Samples rendered frames and optionally applies the automatic quality decision.
pub struct AutoQualityPlugin {
    pub finds: Finds,
}
impl Plugin for AutoQualityPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_some() && !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            let timers = Timers::default();
            app.add_plugins(RenderDiagnosticsPlugin).insert_resource(timers.clone());
            app.sub_app_mut(RenderApp).insert_resource(timers).add_systems(
                RenderGraph,
                (
                    put_aside.before(RenderGraphSystems::Render),
                    put_back.after(RenderGraphSystems::Render).before(resolve_encoder).before(RenderGraphSystems::Submit),
                ),
            );
        }
        app.insert_resource(self.finds)
            .insert_resource(Offers(self.finds == Finds::Player))
            .init_resource::<Auto>()
            .init_resource::<FrameWork>()
            .add_systems(First, begin_work)
            .add_systems(Last, (rest_map, find_quality, steady::ask).chain().before(PaceWait));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_waits_unless_asked_and_a_game_nobody_sees_draws_little() {
        let fps = |limit, focused, away| frame(limit, focused, away).map(|f| (1.0 / f.as_secs_f64()).round() as u32);
        assert_eq!([0, 60, 30].map(|l| fps(l, true, false)), [None, Some(60), Some(30)]);
        assert_eq!([0, 60, 30].map(|l| fps(l, false, false)), [Some(BEHIND); 3]);
        assert_eq!([0, 60, 30].map(|l| fps(l, false, true)), [Some(AWAY); 3]);
    }

    #[test]
    fn the_setting_reaches_the_pace() {
        let mut app = App::new();
        app.init_resource::<Pace>().init_resource::<Settings>().add_systems(PostUpdate, set_pace);
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        app.update();
        assert_eq!(app.world().resource::<Pace>().frame, None);
        app.world_mut().resource_mut::<Settings>().limit = 1;
        app.update();
        assert_eq!(app.world().resource::<Pace>().frame, frame(60, true, false));
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        app.update();
        assert_eq!(app.world().resource::<Pace>().frame, frame(30, true, false));
    }

    #[test]
    fn only_uninterrupted_gameplay_allows_an_automatic_step() {
        use bevy::ecs::system::RunSystemOnce;

        let mut world = World::new();
        let allows = |world: &mut World| world.run_system_once(|playing: Playing| playing.allows_measurement(false)).unwrap();
        world.insert_resource(Clock { dt: 0.016, ..default() });
        let window = world.spawn((Window { focused: true, ..default() }, PrimaryWindow)).id();
        assert!(allows(&mut world));
        world.get_mut::<Window>(window).unwrap().focused = false;
        assert!(!allows(&mut world));
        world.get_mut::<Window>(window).unwrap().focused = true;
        world.insert_resource(AtTitle(true));
        assert!(!allows(&mut world));
        world.insert_resource(AtTitle(false));
        world.insert_resource(Loading(0.99));
        assert!(!allows(&mut world));
        world.insert_resource(Loading(1.0));
        world.insert_resource(Filming { on: true, live: true });
        assert!(!allows(&mut world));
        world.insert_resource(Filming::default());
        world.insert_resource(Pressed { focus: Focus::Menu, ..default() });
        assert!(!allows(&mut world));
        world.insert_resource(Pressed::default());
        world.insert_resource(Goal { text: "Land the plane".into(), ..default() });
        assert!(allows(&mut world), "a goal still allows measurement and relief");
        let promotes = |world: &mut World| world.run_system_once(|playing: Playing| playing.allows_promotion()).unwrap();
        assert!(!promotes(&mut world));
        world.insert_resource(Goal::default());
        assert!(promotes(&mut world));
        assert!(allows(&mut world));
        assert_eq!([0, 1, 2].map(|l| wanted(l).round()), [17.0, 17.0, 33.0]);
    }

    #[test]
    fn measuring_for_a_fixed_quality_run_never_applies_a_step() {
        use bevy::diagnostic::{Diagnostic, DiagnosticMeasurement, DiagnosticPath};

        let run = |finds, automatic, card: f64| {
            let mut store = DiagnosticsStore::default();
            let mut row = Diagnostic::new(DiagnosticPath::new("render/opaque/elapsed_gpu"));
            row.add_measurement(DiagnosticMeasurement { time: Instant::now(), value: card });
            store.add(row);
            let mut app = App::new();
            app.init_resource::<Auto>()
                .insert_resource(finds)
                .insert_resource(store)
                .insert_resource(Clock { dt: 1.0 / 30.0, ..default() })
                .insert_resource(Settings { quality: 2, auto: automatic, ..default() })
                .add_systems(Last, find_quality);
            if finds == Finds::Player {
                app.world_mut().spawn((Window { focused: true, ..default() }, PrimaryWindow));
            }
            for _ in 0..500 {
                let began = Some(Instant::now() - Duration::from_millis(26));
                app.insert_resource(FrameWork { began, elapsed: 33.3 });
                app.update();
            }
            app.world().resource::<Settings>().quality
        };
        assert_eq!(run(Finds::Player, true, 32.0), 1, "Automatic applies the downgrade");
        assert_eq!(run(Finds::Player, true, 5.0), 2, "a slow processor is not taken for a slow card");
        assert_eq!(run(Finds::Player, false, 32.0), 2, "manual quality stays fixed");
        assert_eq!([run(Finds::Script, true, 32.0), run(Finds::Script, false, 32.0)], [1, 2], "a script without a window can try it");
        assert_eq!(run(Finds::Nothing, true, 32.0), 2, "measurement leaves Automatic at the starting tier");
        assert_eq!(run(Finds::Nothing, false, 32.0), 2, "measurement leaves a script's manual choice alone");
    }

    #[test]
    fn what_is_only_tried_is_not_kept_for_the_next_session() {
        // Automatic streets are thinned; full ones are the player's wish, and Low is tried.
        assert_eq!(tried(0), [(2, false, false), (2, true, false), (2, true, true)]);
        assert_eq!(tried(1), [(2, false, false), (0, false, false), (0, false, true)]);
    }

    /// The quality, whether the streets are thin and whether it is saved: before a trial, in it and after it.
    fn tried(streets: usize) -> [(usize, bool, bool); 3] {
        let path = std::env::temp_dir().join(format!("opencity-tried-{}-{streets}.txt", std::process::id()));
        _ = std::fs::remove_file(&path);
        let mut app = App::new();
        app.init_resource::<Auto>()
            .insert_resource(Finds::Script)
            .insert_resource(Clock { dt: 1.0 / 30.0, ..default() })
            .insert_resource(Settings { quality: 2, auto: true, streets, ..default() })
            .insert_resource(SettingsFile(Some(path.clone())))
            .init_resource::<Bindings>()
            .add_systems(Last, find_quality);
        let mut run = |frames: usize, ms: f32| {
            for _ in 0..frames {
                let began = Some(Instant::now() - Duration::from_secs_f32(ms / 1000.0));
                app.insert_resource(FrameWork { began, elapsed: ms });
                app.update();
            }
            let settings = app.world().resource::<Settings>();
            (settings.quality, settings.thin, path.exists())
        };
        // The trial begins after 23 seconds, and it helps.
        let all = [run(500, 40.0), run(200, 40.0), run(2600, 17.0)];
        _ = std::fs::remove_file(&path);
        all
    }

    #[test]
    fn the_players_word_on_the_streets_ends_a_trial() {
        let mut app = App::new();
        app.init_resource::<Auto>()
            .insert_resource(Finds::Script)
            .insert_resource(Clock { dt: 1.0 / 30.0, ..default() })
            .insert_resource(Settings { quality: 1, auto: true, ..default() })
            .add_systems(Last, find_quality);
        let mut run = |frames: usize, streets: usize, auto: bool| {
            (app.world_mut().resource_mut::<Settings>().streets, app.world_mut().resource_mut::<Settings>().auto) = (streets, auto);
            for _ in 0..frames {
                app.insert_resource(FrameWork { began: Some(Instant::now() - Duration::from_millis(40)), elapsed: 40.0 });
                app.update();
            }
            let settings = app.world().resource::<Settings>();
            (settings.quality, settings.thin)
        };
        assert_eq!([run(700, 0, true), run(1, 1, true)], [(1, true), (1, false)]);
        assert_eq!([run(700, 1, true), run(1, 2, true)], [(0, false), (1, false)], "the old quality comes back too");
        assert_eq!([run(700, 0, true), run(1, 0, false)], [(1, true), (1, false)], "a quality chosen by hand has all its people");
    }

    #[test]
    fn the_small_map_rests_only_where_the_processor_is_the_limit() {
        let mut slow = Slow::default();
        let mut run = |frames: usize, elapsed: f32, work: f32| (0..frames).filter(|_| slow.frame(elapsed, work, SMOOTH)).count();
        assert_eq!([run(3000, 16.7, 15.9), run(1500, 30.0, 9.0)], [0, 0], "a fast computer, and a slow graphics card");
        assert_eq!(run(200, 24.0, 23.0), 0, "a few seconds");
        assert!(run(100, 24.0, 23.0) > 0);
        assert_eq!(run(1000, 18.0, 13.5), 1000, "a little better");
        assert!(run(1000, 17.0, 8.0) < 400);
    }

    #[test]
    fn the_render_sample_is_the_mean_of_frames_timed_together() {
        use bevy::diagnostic::{Diagnostic, DiagnosticMeasurement, DiagnosticPath};

        let mut store = DiagnosticsStore::default();
        assert_eq!(last_timed(&store), None);
        let now = Instant::now();
        let (then, before) = (now - Duration::from_millis(35), now - Duration::from_secs(1));
        for (path, values) in [
            ("render/opaque/elapsed_cpu", vec![(then, 1.0), (now, 2.0)]),
            ("render/opaque/elapsed_gpu", vec![(before, 90.0), (then, 10.0), (now, 3.0), (now, 4.0)]),
            ("render/opaque/mesh/elapsed_gpu", vec![(now, 50.0)]),
            ("render/old_pass/elapsed_gpu", vec![(before, 20.0)]),
        ] {
            let mut row = Diagnostic::new(DiagnosticPath::new(path));
            for (time, value) in values {
                row.add_measurement(DiagnosticMeasurement { time, value });
            }
            store.add(row);
        }
        assert_eq!(last_timed(&store), Some(now));
        assert_eq!(render_work(&store, now), RenderWork { at: now, cpu: 1.5, gpu: Some(8.5) });
    }

    #[test]
    fn a_few_frames_of_each_second_are_timed() {
        let timed = |ms: f32, frames: usize| {
            let mut burst = Burst::default();
            (0..frames).filter(|_| burst.next(ms)).count()
        };
        assert_eq!((timed(10.0, 99), timed(10.0, 999)), (TIMED as usize, 10 * TIMED as usize));
        assert_eq!(timed(200.0, 50), 50, "a very slow computer times them all");
    }

    #[test]
    fn nothing_is_timed_with_a_quality_chosen_by_hand_or_in_a_menu() {
        let mut app = App::new();
        let timers = Timers::default();
        app.init_resource::<Auto>().init_resource::<FrameWork>().insert_resource(Finds::Player).insert_resource(timers.clone());
        app.insert_resource(Clock { dt: 0.016, ..default() }).insert_resource(Settings { auto: false, ..default() });
        app.world_mut().spawn((Window { focused: true, ..default() }, PrimaryWindow));
        app.add_systems(Last, find_quality);
        let mut on = |auto: bool, dt: f32| {
            app.world_mut().resource_mut::<Settings>().auto = auto;
            app.world_mut().resource_mut::<Clock>().dt = dt;
            app.update();
            timers.0.load(Ordering::Relaxed)
        };
        assert_eq!(
            [on(false, 0.016), on(true, 0.016), on(true, 0.0), on(true, 0.016), on(false, 0.016)],
            [false, true, false, true, false]
        );
    }
}
