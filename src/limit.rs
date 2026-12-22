//! How many frames a second the game in a window draws: as many as the player allows, fewer while nobody looks at it. The frame
//! waits at its end, so nothing the player presses is read earlier than it has to be. The rules' steps do not change.

use crate::{
    game::Loader,
    smoke::{Pace, PacePlugin},
};
use bevy::{
    prelude::*,
    window::{PrimaryWindow, Window},
};
use oc_hud::{settings::LIMITS, wants::Settings};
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

/// Only for a player with a window; runs that play by themselves have a pace of their own.
pub struct LimitPlugin;
impl Plugin for LimitPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PacePlugin).add_systems(PostUpdate, set_pace);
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
}
