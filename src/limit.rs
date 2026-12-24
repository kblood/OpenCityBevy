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
    render::{RenderApp, diagnostic::RenderDiagnosticsPlugin},
    window::{PrimaryWindow, Window},
};
use oc_contract::{Clock, Filming, Focus, Goal, Pressed};
use oc_hud::{
    auto::{Auto, SMOOTH, Sample},
    bindings::Bindings,
    settings::{self, LIMITS},
    wants::{AtTitle, Loading, Settings, SettingsFile},
};
use oc_missions::plugin::Desk;
use oc_platform::time::Instant;
use std::time::Duration;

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

/// Sum the top-level passes of the latest render frame. Nested spans overlap them, and split views can report the same pass twice.
fn render_work(store: &DiagnosticsStore, now: Instant) -> (f32, Option<f32>) {
    let first =
        store.iter().filter(|row| row.path().as_str().starts_with("render/")).filter_map(|row| row.measurement().map(|m| m.time)).max();
    let Some(at) = first.filter(|at| now.saturating_duration_since(*at) < Duration::from_millis(250)) else {
        return (0.0, None);
    };
    let (mut cpu, mut gpu) = (0.0, 0.0);
    for row in store.iter() {
        let Some((pass, kind)) = row.path().as_str().strip_prefix("render/").and_then(|path| path.split_once('/')) else { continue };
        if pass.is_empty() || !matches!(kind, "elapsed_cpu" | "elapsed_gpu") {
            continue;
        }
        let total: f64 = row.measurements().filter(|m| m.time == at).map(|m| m.value).sum();
        if kind == "elapsed_gpu" {
            gpu += total as f32;
        } else {
            cpu += total as f32;
        }
    }
    (cpu, (gpu > 0.0).then_some(gpu))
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
    fn allows_measurement(&self, measure_only: bool) -> bool {
        self.loader.as_ref().is_none_or(|l| l.done)
            && self.loading.as_ref().is_none_or(|l| l.0 >= 1.0)
            && self.clock.as_ref().is_some_and(|c| c.dt > 0.0)
            && !self.title.as_ref().is_some_and(|t| t.0)
            && !self.film.as_ref().is_some_and(|f| f.on)
            && self.pressed.as_ref().is_none_or(|p| p.focus == Focus::Game)
            && self.window.as_ref().map_or(measure_only, |w| w.focused && w.physical_size().min_element() > 0)
    }

    fn allows_promotion(&self) -> bool {
        !self.desk.as_ref().is_some_and(|d| d.is_busy())
            && !self.goal.as_ref().is_some_and(|g| !g.text.is_empty() || g.seconds_left.is_some())
    }
}

/// A fixed-quality run can opt into the same sampling for a timing comparison.
#[derive(Resource)]
struct MeasureOnly(bool);

/// Lets the quality look after itself, and keeps what it came to for the next time.
fn find_quality(
    playing: Playing,
    (frame, diagnostics, mode): (Res<FrameWork>, Option<Res<DiagnosticsStore>>, Res<MeasureOnly>),
    mut auto: ResMut<Auto>,
    mut last_limit: Local<Option<usize>>,
    mut settings: ResMut<Settings>,
    (file, bindings): (Option<Res<SettingsFile>>, Option<Res<Bindings>>),
) {
    if !settings.auto && !mode.0 {
        if last_limit.take().is_some() {
            *auto = Auto::default();
        }
        return;
    }
    if last_limit.replace(settings.limit) != Some(settings.limit) {
        auto.suspend();
    }
    if !playing.allows_measurement(mode.0) {
        auto.suspend();
        return;
    }
    let Some(start) = frame.began else { return };
    let now = Instant::now();
    let main = (now - start).as_secs_f32() * 1000.0;
    let (render, gpu) = diagnostics.as_deref().map_or((0.0, None), |store| render_work(store, now));
    // Native rendering is pipelined. On the web the main and render schedules share a thread.
    let cpu = if cfg!(target_arch = "wasm32") { main + render } else { main.max(render) };
    let (after, level) =
        auto.frame(settings.quality, Sample { elapsed: frame.elapsed, cpu, gpu }, wanted(settings.limit), playing.allows_promotion());
    *auto = after;
    let Some(level) = level.filter(|_| !mode.0) else { return };
    settings.quality = level;
    info!("the quality is {} now", settings::QUALITIES[level]);
    if let (Some(SettingsFile(Some(path))), Some(bindings)) = (file.as_deref(), bindings)
        && let Err(e) = settings::write(path, &settings, &bindings)
    {
        warn!("settings are not saved: {e}");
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
    pub measure_only: bool,
}
impl Plugin for AutoQualityPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_some() && !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
        app.insert_resource(MeasureOnly(self.measure_only))
            .init_resource::<Auto>()
            .init_resource::<FrameWork>()
            .add_systems(First, begin_work)
            .add_systems(Last, find_quality.before(PaceWait));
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
        let run = |measure_only, automatic| {
            let mut app = App::new();
            app.init_resource::<Auto>()
                .insert_resource(MeasureOnly(measure_only))
                .insert_resource(Clock { dt: 1.0 / 30.0, ..default() })
                .insert_resource(Settings { quality: 2, auto: automatic, ..default() })
                .add_systems(Last, find_quality);
            if !measure_only {
                app.world_mut().spawn((Window { focused: true, ..default() }, PrimaryWindow));
            }
            for _ in 0..500 {
                let began = Some(Instant::now() - Duration::from_millis(26));
                app.insert_resource(FrameWork { began, elapsed: 33.3 });
                app.update();
            }
            app.world().resource::<Settings>().quality
        };
        assert_eq!(run(false, true), 1, "Automatic applies the downgrade");
        assert_eq!(run(false, false), 2, "manual quality stays fixed");
        assert_eq!(run(true, true), 2, "measurement leaves Automatic at the starting tier");
        assert_eq!(run(true, false), 2, "measurement leaves a script's manual choice alone");
    }

    #[test]
    fn the_render_sample_uses_work_from_the_current_frame_once_per_view() {
        use bevy::diagnostic::{Diagnostic, DiagnosticMeasurement, DiagnosticPath};

        let mut store = DiagnosticsStore::default();
        let now = Instant::now();
        let then = now - Duration::from_millis(35);
        for (path, values) in [
            ("render/opaque/elapsed_cpu", vec![(now, 2.0)]),
            ("render/opaque/elapsed_gpu", vec![(then, 10.0), (now, 3.0), (now, 4.0)]),
            ("render/opaque/mesh/elapsed_gpu", vec![(now, 50.0)]),
            ("render/old_pass/elapsed_gpu", vec![(then, 20.0)]),
        ] {
            let mut row = Diagnostic::new(DiagnosticPath::new(path));
            for (time, value) in values {
                row.add_measurement(DiagnosticMeasurement { time, value });
            }
            store.add(row);
        }
        assert_eq!(render_work(&store, now), (2.0, Some(7.0)));
        assert_eq!(render_work(&store, now + Duration::from_secs(1)), (0.0, None));
    }
}
