//! What the game does when the engine reports a fault, such as something put on somebody who has just been taken away: it writes it
//! down and goes on. Bevy's own answer is to stop the whole program, and the tests, which do not use this, keep that answer.
//!
//! Every automatic run reports what was written down here and fails when there was anything.

use bevy::{
    ecs::error::{BevyError, ErrorContext, Severity, match_severity},
    log::error,
};
use serde_json::{Value, json};
use std::sync::{Mutex, PoisonError};

/// More different ones than this are only counted, all together.
const MOST: usize = 40;

/// The same fault, however often it came.
#[derive(Clone, Debug)]
pub struct Fault {
    pub text: String,
    pub times: u64,
}

static FAULTS: Mutex<Vec<Fault>> = Mutex::new(Vec::new());

/// Every different fault so far, in the order they first came.
pub fn all() -> Vec<Fault> {
    FAULTS.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The same for a report.
pub fn report() -> Vec<Value> {
    all().iter().map(|f| json!({ "text": f.text, "times": f.times })).collect()
}

/// For `App::set_error_handler`, which gives it to the drawing side too. Bevy sends errors of commands, systems, run conditions and
/// observers here, and those of systems that did not get what they ask for: such a system is left out that frame.
pub fn handle(mut error: BevyError, context: ErrorContext) {
    // A real panic comes this way too. What it left half done nobody knows, so it ends the game as it always did.
    if let Some(cause) = error.take_payload() {
        std::panic::resume_unwind(cause);
    }
    // Somebody has decided how bad this one is: only what would stop the game is ours.
    if error.severity() != Severity::Panic {
        return match_severity(error, context);
    }
    let words = error.to_string();
    let text = format!("{context}: {}", words.split_whitespace().collect::<Vec<_>>().join(" "));
    if note(&same(&text)) {
        error!("engine fault, the game goes on: {text}");
    }
}

/// Whether this is the first of its kind.
fn note(text: &str) -> bool {
    let mut faults = FAULTS.lock().unwrap_or_else(PoisonError::into_inner);
    let text = if faults.len() < MOST || faults.iter().any(|f| f.text == text) { text } else { "others" };
    if let Some(known) = faults.iter_mut().find(|f| f.text == text) {
        known.times += 1;
        return false;
    }
    faults.push(Fault { text: text.into(), times: 1 });
    true
}

/// The text without the numbers of entities (`123v4`, `generation 4`), which make every fault look new.
fn same(text: &str) -> String {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let n = digits(rest);
        let after = rest[n..].strip_prefix('v').map_or(0, digits);
        if n > 0 && after == 0 && out.ends_with("generation ") {
            out.push('#');
            rest = &rest[n..];
        } else if n > 0 && after > 0 {
            out.push('#');
            rest = &rest[n + 1 + after..];
        } else {
            let whole = n.max(c.len_utf8());
            out.push_str(&rest[..whole]);
            rest = &rest[whole..];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[derive(Component)]
    struct Hat;
    #[derive(Resource, Default)]
    struct Frames(u32);
    #[derive(Resource)]
    struct Nowhere;

    fn times(part: &str) -> u64 {
        all().iter().filter(|f| f.text.contains(part)).map(|f| f.times).sum()
    }
    fn hat_on_nobody(mut commands: Commands) {
        let gone = commands.spawn_empty().id();
        commands.entity(gone).despawn();
        commands.entity(gone).insert(Hat);
        // What was asked for after the fault still happens.
        commands.spawn(Hat);
    }
    fn asks_too_much(_: Res<Nowhere>, mut frames: ResMut<Frames>) {
        frames.0 += 100;
    }
    fn fails(frames: Res<Frames>) {
        assert!(frames.0 > 5, "on purpose");
    }
    fn app(handled: bool) -> App {
        let mut app = App::new();
        if handled {
            app.set_error_handler(handle);
        }
        app.init_resource::<Frames>().add_systems(Last, |mut f: ResMut<Frames>| f.0 += 1);
        app
    }

    #[test]
    fn a_hat_for_somebody_who_is_gone_does_not_stop_the_game() {
        let mut app = app(true);
        app.add_systems(Update, hat_on_nobody);
        let before = times("despawned");
        for _ in 0..3 {
            app.update();
        }
        let world = app.world_mut();
        assert_eq!((world.resource::<Frames>().0, world.query::<&Hat>().iter(world).count()), (3, 3));
        assert_eq!(times("despawned") - before, 3, "{:?}", all());
        assert_eq!(all().iter().filter(|f| f.text.contains("despawned")).count(), 1, "one kind of fault: {:?}", all());
    }

    #[test]
    fn a_system_without_its_resource_is_left_out() {
        let mut app = app(true);
        app.add_systems(Update, asks_too_much);
        app.update();
        app.update();
        assert_eq!((app.world().resource::<Frames>().0, times("esource does not exist")), (2, 2), "{:?}", all());
    }

    #[test]
    fn a_real_panic_still_ends_the_game_and_a_test_still_sees_faults() {
        let mut real = app(true);
        real.add_systems(Update, fails);
        let cause = catch_unwind(AssertUnwindSafe(|| real.update())).unwrap_err();
        assert_eq!(cause.downcast_ref::<&str>(), Some(&"on purpose"));
        let mut plain = app(false);
        plain.add_systems(Update, hat_on_nobody);
        assert!(catch_unwind(AssertUnwindSafe(|| plain.update())).is_err());
    }

    #[test]
    fn faults_differ_by_more_than_the_entity() {
        assert_eq!(same("Entity 12v3 in seat 4 at a.rs:12:3, 7v0"), "Entity # in seat 4 at a.rs:12:3, #");
        assert_eq!(same("v5 12v é 3; now has generation 12."), "v5 12v é 3; now has generation #.");
    }
}
