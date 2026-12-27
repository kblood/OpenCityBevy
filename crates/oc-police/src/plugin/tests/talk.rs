//! Giving up while somebody talks to the player.

use super::*;
use crate::wants::HandsOff;
use oc_contract::{Action, Wallet};
use std::f32::consts::PI;

/// As the missions do it: so many talks, one after the other, each with a line of four seconds that E ends.
#[derive(Resource, Default)]
struct Scene {
    talks: u32,
    said: u32,
    can_skip: bool,
    skipped: u32,
}

fn hurry(mut scene: ResMut<Scene>, mut pressed: ResMut<Pressed>, mut prompt: ResMut<Prompt>) {
    *prompt = Prompt::default();
    if scene.can_skip && pressed.now(Action::Interact) {
        pressed.just.clear();
        scene.skipped += 1;
    }
}
fn speak(mut scene: ResMut<Scene>, mut prompt: ResMut<Prompt>, mut say: MessageWriter<Say>) {
    if scene.skipped < scene.talks {
        prompt.offer(Prompt::SKIP, "E  SKIP");
        if scene.said == scene.skipped {
            scene.said += 1;
            say.write(line("Pell", 4.0, Spoken::Mission));
        }
    }
}
fn shown(mut scene: ResMut<Scene>, prompt: Res<Prompt>) {
    scene.can_skip = prompt.rank == Prompt::SKIP;
}
fn line(who: &str, seconds: f32, kind: Spoken) -> Say {
    Say { who: who.into(), text: "Listen.".into(), seconds, kind }
}

/// An officer stands before the player, who can give up, and does not lay hands on them.
fn before_an_officer() -> Game {
    let mut g = Game::new(vec![]);
    g.police().next_try = f64::INFINITY;
    g.app.insert_resource(HandsOff(true)).init_resource::<Scene>();
    g.app.add_systems(Update, hurry.after(Phase::Input).before(Phase::Think));
    g.app.add_systems(Update, (speak.in_set(Phase::Think), shown.in_set(Phase::React)));
    g.officer(Vec3::new(0.0, 0.0, -87.0), PI);
    g.send(SetStars { stars: 1 });
    g
}
impl Game {
    fn hint(&self) -> &str {
        &self.app.world().resource::<Prompt>().text
    }
    /// E goes down and up again.
    fn tap(&mut self) {
        for keys in [vec![Action::Interact], vec![]] {
            let mut pressed = self.app.world_mut().resource_mut::<Pressed>();
            (pressed.just, pressed.down) = (keys.clone(), keys);
            self.run(0.051);
        }
    }
}

#[test]
fn tapping_through_a_talk_beside_an_officer_gives_nothing_up_until_a_second_later() {
    // Also beside one who takes money, whose line is another.
    for pays in [false, true] {
        let mut g = before_an_officer();
        if pays {
            g.app.insert_resource(Wallet { cash: 1000, ..default() });
        }
        g.run(1.0);
        assert!(g.hint().starts_with("E  GIVE UP") && g.hint().contains("OFFER") == pays, "{}", g.hint());
        g.app.world_mut().resource_mut::<Scene>().talks = 4;
        g.run(0.21);
        for n in 1..=4 {
            assert_eq!(g.hint(), "E  SKIP");
            g.tap();
            assert_eq!((g.app.world().resource::<Scene>().skipped, g.police().surrender), (n, false));
            g.run(0.21);
        }
        // One tap too many.
        for _ in 0..2 {
            assert_eq!(g.hint(), "");
            g.tap();
            assert!(!g.police().surrender);
            g.run(0.21);
        }
        g.run(0.6);
        assert!(g.hint().starts_with("E  GIVE UP") && g.hint().contains("OFFER") == pays, "{}", g.hint());
        g.tap();
        assert!(g.police().surrender);
    }
}

#[test]
fn lines_that_cannot_be_skipped_put_off_giving_up_for_two_seconds_on_foot_or_at_the_wheel() {
    for (drives, gives_up) in [(false, "E  GIVE UP"), (true, "E  GET OUT AND GIVE UP")] {
        let mut g = before_an_officer();
        if drives {
            let car = g.make_car(Vec3::new(0.0, 0.0, -94.0), 0.0, 1);
            g.send(GetIn { who: g.me, car, seat: 0, force: true });
        }
        g.run(1.0);
        assert_eq!(g.hint(), gives_up);
        // As a chase begins: twelve seconds of words at once.
        (0..3).for_each(|_| g.send(line("Pell", 4.0, Spoken::Mission)));
        g.run(0.11);
        for _ in 0..3 {
            assert_eq!(g.hint(), "");
            g.tap();
            g.run(0.41);
        }
        assert!(!g.police().surrender && g.app.world().get::<Seated>(g.me).is_some() == drives);
        g.run(0.61);
        assert_eq!(g.hint(), gives_up);
        g.tap();
        g.run(0.21);
        assert!(g.police().surrender && g.app.world().get::<Seated>(g.me).is_none());
    }
}

#[test]
fn a_tap_too_many_at_the_end_of_a_talk_gives_nothing_up_when_a_chase_begins() {
    let mut g = before_an_officer();
    g.run(1.0);
    g.app.world_mut().resource_mut::<Scene>().talks = 1;
    g.run(0.21);
    g.tap();
    assert_eq!(g.app.world().resource::<Scene>().skipped, 1);
    (0..2).for_each(|_| g.send(line("Pell", 4.0, Spoken::Mission)));
    g.run(0.21);
    for _ in 0..3 {
        assert_eq!(g.hint(), "");
        g.tap();
        assert!(!g.police().surrender);
        g.run(0.41);
    }
    g.run(0.61);
    assert_eq!(g.hint(), "E  GIVE UP");
    // The next talk begins while they still speak: its skip comes first again.
    g.app.world_mut().resource_mut::<Scene>().talks = 2;
    g.run(0.21);
    assert_eq!(g.hint(), "E  SKIP");
    g.tap();
    assert!(!g.police().surrender);
    g.run(1.21);
    assert_eq!(g.hint(), "E  GIVE UP");
    g.tap();
    assert!(g.police().surrender);
}

/// The rivals of a mission keep off only while the hands are up, so that must be over in the same frame.
#[test]
fn whoever_walks_off_aims_or_fires_has_not_given_up_any_more() {
    let mut g = before_an_officer();
    g.run(1.0);
    let hands_up = |g: &Game| g.app.world().resource::<PlayerHeld>().hands_up;
    for (step, down) in [(Vec2::Y, vec![]), (Vec2::ZERO, vec![Action::Aim]), (Vec2::ZERO, vec![Action::Fire])] {
        g.police().surrender = true;
        g.run(0.051);
        assert!(hands_up(&g));
        let what = format!("{step} {down:?}");
        let mut pressed = g.app.world_mut().resource_mut::<Pressed>();
        (pressed.step, pressed.down) = (step, down);
        g.run(0.051);
        assert!(!hands_up(&g), "{what}");
        let mut pressed = g.app.world_mut().resource_mut::<Pressed>();
        (pressed.step, pressed.down) = (Vec2::ZERO, vec![]);
        g.run(0.21);
        assert!(!hands_up(&g), "{what}: they do not go up again by themselves");
    }
}

#[test]
fn the_orders_of_officers_keep_nobody_from_giving_up() {
    for kind in [Spoken::Street, Spoken::Warning, Spoken::Force] {
        let mut g = before_an_officer();
        g.run(1.0);
        g.send(line("Officer", 10.0, kind));
        g.run(0.11);
        assert_eq!(g.hint(), "E  GIVE UP", "{kind:?}");
        g.tap();
        assert!(g.police().surrender, "{kind:?}");
    }
}
