//! What the player takes from the sea floor, the diving tank, and their part of the save.

use super::*;
use crate::deep::{FINDS, TANK};

/// Over what the boats offer: this is nearer.
const FIRST: u8 = RANK + 2;
/// So long it takes to put the gear on or off.
const DRESSES: f32 = 1.8;

type Diver<'w, 's> =
    Query<'w, 's, (Entity, &'static Body, &'static Act, Has<Swimmer>), (With<Player>, With<Person>, Without<Dead>, Without<Seated>)>;

pub(super) fn hands(
    (mut pressed, clock): (ResMut<Pressed>, Res<Clock>),
    me: Diver,
    mut dive: ResMut<Dive>,
    mut prompt: ResMut<Prompt>,
    (mut pay, mut notice, mut give, mut sound): (
        MessageWriter<Pay>,
        MessageWriter<Notice>,
        MessageWriter<GiveWeapon>,
        MessageWriter<PlaySound>,
    ),
) {
    let Ok((who, body, act, swims)) = me.single() else { return };
    if pressed.focus != Focus::Game || matches!(act, Act::HandsUp | Act::Cuffed) {
        return;
    }
    if swims {
        let Some(k) = dive.near(body.at, clock.day) else { return };
        let find = &FINDS[k];
        let line = format!("E  TAKE THE {}", find.name.to_uppercase());
        prompt.offer(FIRST, line.as_str());
        // Nobody else has the key while the line about the air hides this one.
        if [line.as_str(), AIR_HINT].iter().any(|l| pressed.takes(Action::Interact, &prompt, l)) {
            dive.take(k, clock.day);
            // The economy says what it brought.
            if find.pays > 0 {
                pay.write(Pay { amount: find.pays, why: find.name.into() });
            } else {
                notice.write(Notice { text: find.name.to_uppercase(), big: false, answer: true });
            }
            if !find.says.is_empty() {
                notice.write(Notice { text: find.says.into(), big: false, answer: false });
            }
            if let Some((weapon, rounds)) = find.gives {
                give.write(GiveWeapon { who, weapon: weapon.into(), rounds });
            }
        }
    } else if !dive.tank && body.at.distance(TANK) < 1.6 {
        let line = "E  TAKE THE DIVING TANK";
        prompt.offer(FIRST, line);
        if pressed.takes(Action::Interact, &prompt, line) {
            (dive.tank, dive.off) = (true, false);
            notice.write(Notice { text: "DIVING TANK · AIR FOR TWO MINUTES".into(), big: false, answer: true });
            sound.write(PlaySound { name: "metal_light".into(), at: Some(TANK), volume: 0.7, pitch: 1.0 });
        }
    }
}

/// What the player is at with the gear: how long still, and how long they have stood still at the water.
#[derive(Default)]
pub(super) struct Dresses {
    left: f32,
    still: f32,
}

/// The board on the pontoon, where each piece is bought, and putting the gear on and off at the water's edge.
#[allow(clippy::type_complexity)]
pub(super) fn gear(
    (mut pressed, clock, wallet): (ResMut<Pressed>, Res<Clock>, Option<Res<Wallet>>),
    me: Query<(Entity, &Body, &Act, Has<Swimmer>, Has<Seated>), (With<Player>, With<Person>, Without<Dead>)>,
    (mut dive, mut prompt, mut commands): (ResMut<Dive>, ResMut<Prompt>, Commands),
    (mut pay, mut notice, mut sound): (MessageWriter<Pay>, MessageWriter<Notice>, MessageWriter<PlaySound>),
    mut dresses: Local<Dresses>,
) {
    let Ok((who, body, act, swims, seated)) = me.single() else { return };
    if dresses.left > 0.0 {
        let whole = matches!(act, Act::Move) && !swims && !seated && flat(body.velocity).length() < 0.6;
        dresses.left -= clock.dt;
        if whole && dresses.left > 0.0 {
            return;
        }
        if whole {
            dive.off = !dive.off;
            sound.write(PlaySound { name: "metal_light".into(), at: Some(body.at), volume: 0.4, pitch: 0.8 });
        }
        (dresses.left, dresses.still) = (0.0, 0.0);
        commands.entity(who).try_remove::<Pastime>();
        return;
    }
    if swims || seated || pressed.focus != Focus::Game || !matches!(act, Act::Move) {
        dresses.still = 0.0;
        return;
    }
    let near = |g: &Gear| body.at.distance(g.at() - Vec3::Z * 0.5) < 0.75 && !dive.has(*g);
    let gap = |g: &Gear| body.at.distance(g.at());
    if let Some(g) = Gear::ALL.into_iter().filter(near).min_by(|a, b| gap(a).total_cmp(&gap(b))) {
        let line = format!("E  {} · ${}", g.name().to_uppercase(), g.price());
        prompt.offer(FIRST, line.as_str());
        if pressed.takes(Action::Interact, &prompt, &line) {
            if wallet.is_some_and(|w| w.funds() >= g.price()) {
                dive.gets(g);
                dive.off = false;
                pay.write(Pay { amount: -g.price(), why: g.name().into() });
                notice.write(Notice { text: format!("{} · {}", g.name().to_uppercase(), g.does()), big: false, answer: true });
                sound.write(PlaySound { name: "metal_light".into(), at: Some(g.at()), volume: 0.7, pitch: 1.0 });
            } else {
                notice.write(Notice { text: "NOT ENOUGH MONEY".into(), big: false, answer: true });
            }
        }
        return;
    }
    if !dive.owns() {
        return;
    }
    let calm = flat(body.velocity).length() < 0.2;
    dresses.still = if calm { dresses.still + clock.dt } else { 0.0 };
    if dresses.still > 0.8 && by_the_water(body.at) {
        let line = if dive.off { "E  PUT ON THE DIVING GEAR" } else { "E  TAKE OFF THE DIVING GEAR" };
        prompt.offer(1, line);
        if pressed.takes(Action::Interact, &prompt, line) {
            dresses.left = DRESSES;
            commands.entity(who).try_insert(Pastime::Bandage);
        }
    }
}

/// Whether there is water to dive in within two steps.
fn by_the_water(at: Vec3) -> bool {
    let deep = |p: Vec2| still(p).is_some_and(|level| level - bottom(p) > 1.6 && at.y - level < 3.0);
    (0..8).any(|i| deep(flat(at) + Vec2::from_angle(i as f32 * PI / 4.0) * 2.2))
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
