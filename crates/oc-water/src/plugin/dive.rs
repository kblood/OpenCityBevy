//! What the player takes from the sea floor, the diving tank, and their part of the save.

use super::*;
use crate::deep::{FINDS, TANK};

type Diver<'w, 's> =
    Query<'w, 's, (&'static Body, &'static Act, Has<Swimmer>), (With<Player>, With<Person>, Without<Dead>, Without<Seated>)>;

pub(super) fn hands(
    (mut pressed, clock): (ResMut<Pressed>, Res<Clock>),
    me: Diver,
    mut dive: ResMut<Dive>,
    mut prompt: ResMut<Prompt>,
    (mut pay, mut notice, mut sound): (MessageWriter<Pay>, MessageWriter<Notice>, MessageWriter<PlaySound>),
) {
    let Ok((body, act, swims)) = me.single() else { return };
    if pressed.focus != Focus::Game || matches!(act, Act::HandsUp | Act::Cuffed) {
        return;
    }
    // Over what the boats offer: this is nearer.
    const FIRST: u8 = RANK + 2;
    if swims {
        let Some(k) = dive.near(body.at, clock.day) else { return };
        let find = &FINDS[k];
        let line = format!("E  TAKE THE {}", find.name.to_uppercase());
        prompt.offer(FIRST, line.as_str());
        // Nobody else has the key while the line about the air hides this one.
        if [line.as_str(), AIR_HINT].iter().any(|l| pressed.takes(Action::Interact, &prompt, l)) {
            dive.take(k, clock.day);
            // The economy says what it brought.
            pay.write(Pay { amount: find.pays, why: find.name.into() });
        }
    } else if !dive.tank && body.at.distance(TANK) < 1.6 {
        let line = "E  TAKE THE DIVING TANK";
        prompt.offer(FIRST, line);
        if pressed.takes(Action::Interact, &prompt, line) {
            dive.tank = true;
            notice.write(Notice { text: "DIVING TANK · AIR FOR TWO MINUTES".into(), big: false, answer: true });
            sound.write(PlaySound { name: "metal_light".into(), at: Some(TANK), volume: 0.7, pitch: 1.0 });
        }
    }
}

const KEY: &str = "dive";

/// Nothing is written for a player who has never taken anything.
pub(super) fn save(mut asked: MessageReader<Saving>, dive: Res<Dive>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() == 0 {
        return;
    }
    if *dive == Dive::default() {
        parts.0.remove(KEY);
        return;
    }
    match serde_json::to_value(&*dive) {
        Ok(v) => drop(parts.0.insert(KEY.into(), v)),
        Err(e) => error!("dive: not saved: {e}"),
    }
}

pub(super) fn restore(mut told: MessageReader<Restored>, parts: Res<SaveParts>, mut dive: ResMut<Dive>) {
    if told.read().count() == 0 {
        return;
    }
    *dive = parts.0.get(KEY).map_or(Ok(Dive::default()), Dive::deserialize).unwrap_or_else(|e| {
        warn!("dive: its part of the save is not readable: {e}");
        Dive::default()
    });
}
