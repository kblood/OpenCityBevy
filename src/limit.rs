//! How many frames a second the game in a window draws: as many as the player allows, fewer while nobody looks at it. The frame
//! waits at its end, so nothing the player presses is read earlier than it has to be. The rules' steps do not change.
//!
//! And how fine and full the picture is, when the player leaves that to the game ([`oc_hud::auto`]). Runs that play by themselves
//! keep the quality their script says.

use crate::{
    game::Loader,
    smoke::{Pace, PacePlugin},
};
use bevy::{
    prelude::*,
    window::{PrimaryWindow, Window},
};
use oc_contract::{Clock, Filming};
use oc_hud::{
    auto::{Auto, SMOOTH},
    bindings::Bindings,
    settings::{self, LIMITS},
    wants::{AtTitle, Settings, SettingsFile},
};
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

/// Only somebody who plays in a window in front of them counts: no menu, no film, no loading.
type Playing<'w, 's> = (
    Option<Res<'w, Loader>>,
    Option<Res<'w, Clock>>,
    Option<Res<'w, AtTitle>>,
    Option<Res<'w, Filming>>,
    Option<Single<'w, 's, &'static Window, With<PrimaryWindow>>>,
);

/// Lets the quality look after itself, and keeps what it came to for the next time.
fn find_quality(
    (loader, clock, title, film, window): Playing,
    mut auto: ResMut<Auto>,
    mut last: Local<Option<Instant>>,
    mut settings: ResMut<Settings>,
    (file, bindings): (Option<Res<SettingsFile>>, Option<Res<Bindings>>),
) {
    if !settings.auto {
        // Chosen by hand: it stays, and Auto begins anew when it is asked again.
        if last.take().is_some() {
            *auto = Auto::default();
        }
        return;
    }
    let plays = loader.is_none_or(|l| l.done)
        && clock.is_some_and(|c| c.dt > 0.0)
        && !title.is_some_and(|t| t.0)
        && !film.is_some_and(|f| f.on)
        && window.is_some_and(|w| w.focused && w.physical_size().min_element() > 0);
    if !plays {
        *last = None;
        return;
    }
    let now = Instant::now();
    let Some(before) = last.replace(now) else { return };
    let took = (now - before).as_secs_f32() * 1000.0;
    let Some(level) = auto.frame(settings.quality, took, wanted(settings.limit)) else { return };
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
        app.add_plugins(PacePlugin).init_resource::<Auto>().add_systems(PostUpdate, (set_pace, find_quality));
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
    fn only_a_player_who_left_it_to_the_game_gets_another_quality() {
        // On the verge of a step: the next slow frame of play is one too many.
        let verge = || {
            let mut auto = Auto::default();
            while auto.clone().frame(1, 100.0, SMOOTH).is_none() {
                assert_eq!(auto.frame(1, 100.0, SMOOTH), None);
            }
            auto
        };
        let run = |by_hand: bool, dt: f32, title: bool| {
            let mut app = App::new();
            app.insert_resource(verge()).insert_resource(Clock { dt, ..default() }).insert_resource(AtTitle(title));
            app.insert_resource(Settings { auto: !by_hand, ..default() }).add_systems(PostUpdate, find_quality);
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            app.update();
            std::thread::sleep(Duration::from_millis(120));
            app.update();
            let settings = app.world().resource::<Settings>();
            (settings.quality, settings.auto)
        };
        assert_eq!(run(false, 0.05, false), (0, true));
        assert_eq!(run(true, 0.05, false), (1, false), "chosen by hand");
        assert_eq!(run(false, 0.0, false), (1, true), "a menu is open");
        assert_eq!(run(false, 0.05, true), (1, true), "the title is up");
        assert_eq!([0, 1, 2].map(|l| wanted(l).round()), [17.0, 17.0, 33.0]);
    }
}
