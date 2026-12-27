//! A computer that is too slow for 60 pictures a second but fast enough for 30 at even intervals: there the game offers that limit,
//! once, when nothing else goes on. The player decides. Whatever they say, or if they just close the question, it does not come again;
//! the setting is "Frame limit".

use super::*;
use oc_contract::{Action, Body, Dead, Menu, MenuRow, Player, Seated, Wanted};
use oc_hud::wants::{Suspicion, Swims};

/// The owner of the question's menu.
const US: &str = "steady";
/// Milliseconds a frame: faster ones are good enough, and with slower ones 30 a second would not be even either.
const UNEVEN: (f32, f32) = (SMOOTH * 1.3, 30.0);
/// Seconds of such frames with the same settings, so that Automatic has had its chance to repair it.
const LONG: u8 = 60;
/// Seconds for which the player has stood still with nothing going on.
const QUIET: f32 = 2.0;
/// Where 30 stands in [`LIMITS`].
const THIRTY: usize = 2;

/// Whether the question may come at all: to a player it may, and in a script only after the step `offers on`.
#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub struct Offers(pub bool);

/// How long frames have been as described at [`UNEVEN`], second by second.
#[derive(Clone, Copy, Debug, Default)]
struct Uneven {
    frames: f32,
    elapsed: f32,
    seconds: u8,
}
impl Uneven {
    fn frame(&mut self, elapsed: f32) {
        (self.frames, self.elapsed) = (self.frames + 1.0, self.elapsed + elapsed);
        if self.elapsed >= 1000.0 {
            let mean = self.elapsed / self.frames;
            // A few seconds of a heavy street do not count against it, and a few fast ones do.
            self.seconds = if mean < UNEVEN.0 {
                self.seconds.saturating_sub(5)
            } else if mean > UNEVEN.1 {
                self.seconds.saturating_sub(2)
            } else {
                self.seconds.saturating_add(1)
            };
            (self.frames, self.elapsed) = (0.0, 0.0);
        }
    }
}

#[derive(Default)]
pub(super) struct Asking {
    uneven: Uneven,
    /// What the player and Automatic have set. With something else it is counted anew.
    with: Option<(usize, bool, usize, usize)>,
    quiet: f32,
    open: bool,
}

type Hero<'a> = (&'a Body, Has<Dead>, Has<Seated>);

pub(super) fn ask(
    // `Playing` reads the keys, and the question takes them.
    mut keys: ParamSet<(Playing, Option<ResMut<Pressed>>)>,
    (frame, finds, offers): (Res<FrameWork>, Res<Finds>, Res<Offers>),
    (wanted, suspicion, swims): (Option<Res<Wanted>>, Option<Res<Suspicion>>, Option<Res<Swims>>),
    hero: Query<Hero, With<Player>>,
    menu: Option<ResMut<Menu>>,
    (mut settings, file, bindings): (ResMut<Settings>, Option<Res<SettingsFile>>, Option<Res<Bindings>>),
    mut asking: Local<Asking>,
) {
    let plays = keys.p0().allows_measurement(*finds != Finds::Player);
    let is_free = keys.p0().allows_promotion();
    let (Some(mut menu), Some(mut pressed)) = (menu, keys.p1()) else { return };
    let asking = &mut *asking;
    let dead = hero.single().map_or(true, |h| h.1);
    if asking.open {
        if menu.owner != US {
            asking.open = false;
            return;
        }
        let answer = if dead || pressed.now(Action::Back) { Some(false) } else { pressed.now(Action::Accept).then_some(menu.chosen == 0) };
        if pressed.now(Action::Up) || pressed.now(Action::Down) {
            menu.chosen = 1 - menu.chosen.min(1);
        }
        let Some(yes) = answer else { return };
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        pressed.just.clear();
        asking.open = false;
        if yes {
            settings.limit = THIRTY;
            keep(&settings, file.as_deref(), bindings.as_deref());
        }
        info!("30 pictures a second were offered: {}", if yes { "yes" } else { "no" });
        return;
    }
    if !offers.0 || settings.asked_steady || settings.limit == THIRTY || !plays {
        asking.quiet = 0.0;
        return;
    }
    let with = (settings.quality, settings.thin, settings.picture, settings.limit);
    if asking.with.replace(with) != Some(with) {
        asking.uneven = Uneven::default();
    }
    asking.uneven.frame(frame.elapsed.min(100.0));
    let stands = hero.single().is_ok_and(|(body, dead, seated)| !dead && !seated && body.velocity.length() < 0.5);
    let calm = stands
        && is_free
        && menu.owner.is_empty()
        && wanted.is_none_or(|w| w.stars == 0)
        && suspicion.is_none_or(|s| s.notice < 0.05)
        && !swims.is_some_and(|s| s.0)
        && pressed.down.is_empty();
    asking.quiet = if calm { asking.quiet + frame.elapsed.min(100.0) / 1000.0 } else { 0.0 };
    if asking.uneven.seconds < LONG || asking.quiet < QUIET {
        return;
    }
    // Whatever becomes of the question, it was asked.
    settings.asked_steady = true;
    keep(&settings, file.as_deref(), bindings.as_deref());
    asking.open = true;
    let row = |text: &str| MenuRow { text: text.into(), ..default() };
    *menu = Menu {
        owner: US.into(),
        title: "Calmer picture?".into(),
        rows: vec![row("Yes, 30 a second"), row("No, leave it as it is")],
        chosen: 1,
        note: "This computer draws pictures at uneven intervals. 30 a second look calmer. See Settings, Picture, Frame limit.".into(),
        beside: false,
    };
    pressed.focus = Focus::Menu;
    pressed.just.clear();
}

fn keep(settings: &Settings, file: Option<&SettingsFile>, bindings: Option<&Bindings>) {
    if let (Some(SettingsFile(Some(path))), Some(bindings)) = (file, bindings)
        && let Err(e) = settings::write(path, settings, bindings)
    {
        warn!("settings are not saved: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player who stands in the street, with a computer that takes so long for a picture.
    fn game(ms: f32) -> App {
        let mut app = App::new();
        app.insert_resource(FrameWork { began: None, elapsed: ms })
            .insert_resource(Finds::Script)
            .insert_resource(Offers(true))
            .insert_resource(Clock { dt: 1.0 / 30.0, ..default() })
            .init_resource::<Menu>()
            .init_resource::<Pressed>()
            .init_resource::<Wanted>()
            .init_resource::<Settings>()
            .add_systems(Last, ask);
        app.world_mut().spawn((Player, Body::default()));
        app
    }

    /// Lets so many seconds of the clock pass, and tells whether the question is there.
    fn asks(app: &mut App, seconds: f32) -> bool {
        let frames = seconds * 1000.0 / app.world().resource::<FrameWork>().elapsed;
        for _ in 0..frames as usize {
            app.update();
        }
        app.world().resource::<Menu>().owner == US
    }

    fn press(app: &mut App, action: Action) {
        app.world_mut().resource_mut::<Pressed>().just = vec![action];
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
    }

    #[test]
    fn a_weak_computer_is_offered_30_once_and_the_player_decides() {
        for (keys, limit) in [(vec![Action::Up, Action::Accept], THIRTY), (vec![Action::Accept], 0), (vec![Action::Back], 0)] {
            let mut app = game(25.0);
            assert_eq!([asks(&mut app, 55.0), asks(&mut app, 10.0)], [false, true]);
            assert_eq!(app.world().resource::<Settings>().limit, 0, "never by itself");
            assert_eq!(app.world().resource::<Pressed>().focus, Focus::Menu);
            for key in keys {
                press(&mut app, key);
            }
            assert_eq!((app.world().resource::<Settings>().limit, asks(&mut app, 90.0)), (limit, false));
            assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
            assert!(app.world().resource::<Settings>().asked_steady);
        }
    }

    #[test]
    fn nobody_else_is_asked() {
        for ms in [16.7, 20.0, 34.0] {
            assert!(!asks(&mut game(ms), 90.0), "{ms} ms: fast enough, or too slow for 30 as well");
        }
        let with = |change: fn(&mut Settings)| {
            let mut app = game(25.0);
            change(&mut app.world_mut().resource_mut::<Settings>());
            asks(&mut app, 70.0)
        };
        assert!([with(|s| s.asked_steady = true), with(|s| s.limit = THIRTY)] == [false; 2] && with(|s| s.limit = 1));
        let mut app = game(25.0);
        app.insert_resource(Offers(false));
        assert!(!asks(&mut app, 70.0));
    }

    #[test]
    fn it_waits_for_a_quiet_moment_and_for_automatic() {
        let mut app = game(25.0);
        app.world_mut().resource_mut::<Wanted>().stars = 1;
        assert!(!asks(&mut app, 100.0), "in a chase");
        app.world_mut().resource_mut::<Wanted>().stars = 0;
        app.insert_resource(Goal { text: "Follow the van".into(), ..default() });
        assert!(!asks(&mut app, 10.0), "in a mission");
        app.insert_resource(Goal::default());
        app.insert_resource(Filming { on: true, live: true });
        assert!(!asks(&mut app, 10.0), "in a film");
        app.insert_resource(Filming::default());
        app.world_mut().query::<&mut Body>().single_mut(app.world_mut()).unwrap().velocity.x = 5.0;
        assert!(!asks(&mut app, 10.0), "running");
        app.world_mut().query::<&mut Body>().single_mut(app.world_mut()).unwrap().velocity.x = 0.0;
        assert_eq!([asks(&mut app, 1.0), asks(&mut app, 3.0)], [false, true]);

        // Automatic has just made something plainer: perhaps that is enough.
        let mut app = game(25.0);
        assert!(!asks(&mut app, 50.0));
        app.world_mut().resource_mut::<Settings>().thin = true;
        assert_eq!([asks(&mut app, 50.0), asks(&mut app, 15.0)], [false, true]);
    }
}
