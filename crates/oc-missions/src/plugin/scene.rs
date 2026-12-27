//! What the player does in a scene besides walking: hurry it along, or choose.

use super::{
    Desk,
    stage::{Hero, Stage},
};
use crate::mission::{Pick, What};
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

/// What a pick that costs something leaves of the pay, in words, and whether the player can cover what is missing.
fn price(run: &Run, pay: i64, pick: &Pick, cash: i64) -> (String, bool) {
    if pick.pays >= 0 {
        return (pick.note.clone(), true);
    }
    let net = pay + run.bonus() + pick.pays;
    let rest = match net {
        0.. => format!("${} comes out of your pay. ${net} is left.", -pick.pays),
        _ if -net > cash => format!("It costs ${} more than your pay. You have ${cash}.", -net),
        _ => format!("It costs ${} more than your pay. You pay that yourself.", -net),
    };
    let note = pick.note.trim();
    (if note.is_empty() { rest } else { format!("{note} {rest}") }, -net <= cash)
}

/// Shows the choice, and returns the number of the row that was taken. `pay` is what the mission pays without it.
pub fn choice(run: &Run, pay: i64, st: &mut Stage) -> Option<usize> {
    let What::Choice { ask, picks } = &run.now().what else {
        close(st);
        return None;
    };
    if st.menu.owner != CHOICE {
        if st.menu.owner.is_empty() && st.pressed.focus == Focus::Game {
            let cash = st.wallet.cash;
            let right = |p: &Pick| if p.pays < 0 { format!("-${}", -p.pays) } else { String::new() };
            let row = |p: &Pick| MenuRow { text: p.text.clone(), right: right(p), greyed: !price(run, pay, p, cash).1 };
            let rows = picks.iter().map(row).collect();
            let note = price(run, pay, &picks[0], cash).0;
            *st.menu = Menu { owner: CHOICE.into(), title: ask.clone(), rows, chosen: 0, note, beside: false };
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
    let (note, covered) = price(run, pay, &picks[at], st.wallet.cash);
    (st.menu.chosen, st.menu.note) = (at, note);
    if !st.pressed.now(Action::Accept) {
        return None;
    }
    st.pressed.just.clear();
    if !covered {
        st.play("denied");
        return None;
    }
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
