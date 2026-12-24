//! While somebody talks to the player, E only hurries the talk along: nobody gives up by accident.

use super::Police;
use bevy::prelude::*;
use oc_contract::{Action, Clock, Focus, Pressed, Prompt, Say, Spoken};

/// Seconds after a skip or the end of a talk in which E still gives nothing up.
const PAUSE: f64 = 1.0;
/// The same after a line begins, or several at once: a tap may still be meant for whatever was before it, and a skip shows by then. No
/// longer, for a chase begins with lines that nobody can skip, and under fire one must be able to give up.
const BEGINS: f64 = 2.0;
/// What the missions offer during a talk.
const SKIP: &str = "E  SKIP";
/// The ranks at which E gives up, alone and beside a bribe.
pub const GIVE_UP: u8 = Prompt::GIVE_UP;
pub const OR_PAY: u8 = GIVE_UP + 1;

#[derive(Default)]
pub struct Talk {
    until: f64,
    /// At the end of the last frame the player read that E skips, or that it gives up.
    skips: bool,
    gives_up: bool,
    held: bool,
}
impl Talk {
    /// Neither the hint nor the key.
    pub fn goes_on(&self, now: f64) -> bool {
        now < self.until
    }
    /// What the player reads at the end of a frame is what the key does in the next one.
    pub fn gives_up(&self, now: f64) -> bool {
        self.gives_up && !self.goes_on(now)
    }
}

/// Lines of a mission or a job are spoken to the player. What officers shout is of another kind, or nobody could ever give up.
pub fn talk(
    clock: Res<Clock>,
    pressed: Option<Res<Pressed>>,
    prompt: Option<Res<Prompt>>,
    mut says: MessageReader<Say>,
    mut police: ResMut<Police>,
) {
    let (talk, now) = (&mut police.talk, clock.seconds);
    // The missions take a skip out of `just`.
    let held = pressed.is_some_and(|k| k.focus == Focus::Game && k.is(Action::Interact));
    if talk.skips && held && !talk.held {
        talk.until = now + PAUSE;
    }
    talk.held = held;
    let best = prompt.as_ref().and_then(|p| p.best[0].as_ref());
    talk.skips = best.is_some_and(|b| b.1 == SKIP);
    talk.gives_up = best.is_some_and(|b| [GIVE_UP, OR_PAY].contains(&b.0) && b.1.contains("GIVE UP"));
    if talk.skips {
        talk.until = talk.until.max(now + PAUSE);
    }
    if says.read().filter(|s| s.kind == Spoken::Mission).count() > 0 {
        talk.until = talk.until.max(now + BEGINS);
    }
}
