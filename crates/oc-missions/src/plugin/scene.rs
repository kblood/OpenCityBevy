//! What the player does in a scene besides walking: hurry it along, or choose.

use super::{
    Desk,
    stage::{Hero, Stage},
};
use crate::mission::What;
use crate::run::Run;
use bevy::prelude::{Res, ResMut};
use oc_contract::*;

/// The [`Menu`] owner while there is something to choose.
pub const CHOICE: &str = Menu::MUST_CHOOSE;

/// While somebody talks to the player, E hurries them along and opens no boot, door or shop. Only what cannot wait comes first: an
/// arrest, a fire, a grenade.
const RANK: u8 = Prompt::SKIP;
const SKIP: &str = "E  SKIP";

/// Runs before everybody else asks for the key: many take it as soon as they have offered something, before we have.
pub fn hurry(mut desk: ResMut<Desk>, mut pressed: ResMut<Pressed>) {
    let desk = &mut *desk;
    desk.skipped = desk.can_skip && pressed.focus == Focus::Game && pressed.now(Action::Interact);
    if desk.skipped {
        pressed.just.retain(|a| *a != Action::Interact);
    }
}
/// What the player reads at the end of a frame is what the key does in the next one.
pub fn shown(mut desk: ResMut<Desk>, prompt: Res<Prompt>) {
    desk.can_skip = prompt.rank == RANK && prompt.text.starts_with(SKIP);
}

/// The player has heard enough. A talk that has to be overheard cannot be hurried.
pub fn skips(run: &Run, st: &mut Stage, hero: &Hero, pressed: bool) -> bool {
    let open = matches!(run.now().what, What::Talk { .. }) && !run.now().secret && run.in_scene(hero.at());
    open && (st.offer(RANK, "Skip") || pressed)
}

/// Shows the choice, and returns the number of the row that was taken.
pub fn choice(run: &Run, st: &mut Stage) -> Option<usize> {
    let What::Choice { ask, picks } = &run.now().what else {
        close(st);
        return None;
    };
    if st.menu.owner != CHOICE {
        if st.menu.owner.is_empty() && st.pressed.focus == Focus::Game {
            let row = |text: &String| MenuRow { text: text.clone(), ..Default::default() };
            let rows = picks.iter().map(|p| row(&p.text)).collect();
            *st.menu = Menu { owner: CHOICE.into(), title: ask.clone(), rows, chosen: 0, note: picks[0].note.clone() };
            st.pressed.focus = Focus::Menu;
            // The press that ended the talk chooses nothing.
            st.pressed.just.clear();
        }
        return None;
    }
    if st.pressed.focus != Focus::Menu {
        return None;
    }
    let all = picks.len();
    // The HUD moves it too, for the mouse.
    let mut at = st.menu.chosen.min(all - 1);
    if st.pressed.now(Action::Down) {
        at = (at + 1) % all;
    } else if st.pressed.now(Action::Up) {
        at = (at + all - 1) % all;
    }
    if at != st.menu.chosen {
        st.play("click");
    }
    (st.menu.chosen, st.menu.note) = (at, picks[at].note.clone());
    if !st.pressed.now(Action::Accept) {
        return None;
    }
    st.pressed.just.clear();
    st.play("click");
    close(st);
    Some(at)
}

pub fn close(st: &mut Stage) {
    if st.menu.owner == CHOICE {
        *st.menu = Menu::default();
        if st.pressed.focus == Focus::Menu {
            st.pressed.focus = Focus::Game;
        }
    }
}
