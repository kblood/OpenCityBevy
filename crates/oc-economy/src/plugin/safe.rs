//! The money boxes of the homes and garages he owns (see `crate::strongbox`). E at a box opens a small choice: put dirty money in,
//! put in all that fits, take it all out. The money itself is the laundry's: it asks with [`Ask`], and answers with [`Said`].

use super::*;
use crate::{
    dialog::Row,
    shops::REACH,
    strongbox::{self, Spot},
};
use std::collections::BTreeMap;

/// The boxes, as the laundry has them. The laundry writes `boxes` each frame; `owned` is written here, from what he owns.
#[derive(Resource, Default)]
pub struct Safes {
    /// Whether the boxes are in the game at all: off until the laundry is on (`early()`).
    pub on: bool,
    /// The home ids of the boxes he owns.
    pub owned: Vec<&'static str>,
    /// What each box holds, by home id.
    pub boxes: BTreeMap<&'static str, Held>,
}

/// What one box holds, and what the purse holds for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub pool: i64,
    pub room: i64,
    pub purse: i64,
}

/// What he asks the laundry to do with a box.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub id: &'static str,
    pub what: What,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// Up to this much from the purse.
    Put(i64),
    /// As much as fits.
    PutAll,
    /// All of it, back into the purse.
    TakeAll,
}

/// What the laundry answers: said on the choice.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub id: &'static str,
    pub text: String,
}

const PUT: i64 = 500;
const TITLE: &str = "Money box";

/// Opens the choice of a box he is at. Owned homes only; the prompt is the box's own.
pub(super) fn doors(
    (mut desk, mut menu, mut pressed, mut prompt): (ResMut<Desk>, ResMut<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    (holdings, end, mut safes): (Res<Holdings>, Res<wants::StoryEnd>, ResMut<Safes>),
    player: Query<Hero, With<Player>>,
    town: Res<Town>,
) {
    safes.owned = strongbox::owned(&holdings.0, end.0);
    if !safes.on {
        return;
    }
    let Ok((_, body, .., None, false)) = player.single() else { return };
    if desk.open.is_some() || desk.just_shut || !menu.owner.is_empty() || pressed.focus != Focus::Game {
        return;
    }
    let at = flat(body.at);
    let near = safes
        .owned
        .iter()
        .copied()
        .find(|id| strongbox::spot(id).is_some_and(|s: Spot| s.at.distance(at) < REACH && body.at.y < ground(&town, at) + 1.5));
    let Some(id) = near else { return };
    let text = "E  MONEY BOX";
    prompt.offer(counter::RANK, text);
    if pressed.takes(Action::Interact, &prompt, text) {
        let held = safes.boxes.get(id).copied().unwrap_or_default();
        desk.show(Counter::Safe(id), Dialog::new(TITLE, rows(&held)), &mut menu, &mut pressed);
    }
}

/// The three choices, each with what the box holds and why it cannot be done now.
fn rows(held: &Held) -> Vec<Row> {
    let note = format!(
        "The box holds {} of {}. The purse has {}.",
        money::dollars(held.pool),
        money::dollars(strongbox::CAPACITY),
        money::dollars(held.purse)
    );
    let nothing = if held.purse <= 0 {
        Some("There is no dirty money in the purse.".to_string())
    } else if held.room <= 0 {
        Some("The box is full.".to_string())
    } else {
        None
    };
    vec![
        Row::new("put", format!("Put in {}", money::dollars(PUT)), 0).easy().note(note.clone()).refused(nothing.clone()),
        Row::new("putall", "Put in all that fits", 0).easy().note(note.clone()).refused(nothing),
        Row::new("takeall", "Take out all", 0).easy().note(note).refused((held.pool <= 0).then(|| "The box is empty.".to_string())),
    ]
}

/// A choice on a box is sent to the laundry.
pub(super) fn deals(desk: Res<Desk>, mut ask: MessageWriter<Ask>) {
    let Some((Counter::Safe(id), row)) = desk.bought.clone() else { return };
    let what = match row.as_str() {
        "put" => What::Put(PUT),
        "putall" => What::PutAll,
        "takeall" => What::TakeAll,
        _ => return,
    };
    ask.write(Ask { id, what });
}

/// The laundry's answer goes on the choice, as the line under the rows.
pub(super) fn said(mut said: MessageReader<Said>, mut desk: ResMut<Desk>) {
    for s in said.read() {
        if let Some((Counter::Safe(id), dialog)) = &mut desk.open
            && *id == s.id
        {
            dialog.say(s.text.clone());
        }
    }
}

/// The choice on a box shows what the box holds now: the amounts change as he puts in and takes out.
pub(super) fn refresh(safes: Res<Safes>, mut desk: ResMut<Desk>, mut menu: ResMut<Menu>, wallet: Res<Wallet>) {
    let Some((Counter::Safe(id), dialog)) = &mut desk.open else { return };
    let held = safes.boxes.get(id).copied().unwrap_or_default();
    dialog.refresh(rows(&held));
    draw(dialog, wallet.funds(), &mut menu);
}
