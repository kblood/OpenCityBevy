//! Puts the machines on the walls and the map, and serves whoever stands before one. Twelve places are looked at once a frame, and
//! only while the player walks about. Saved is the account and nothing else.

#[cfg(test)]
mod tests;

use crate::{
    account::{CHOICES, Choice, dollars},
    places::{self, GROUND, LEAVES, MACHINES, REACH},
    wants::Blocks,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

const KEY: &str = "cash";
const RANK: u8 = 5;
const LINE: &str = "E  CASH MACHINE";
const NOTE: &str = "What is in the account stays yours after an arrest or a night in hospital.";

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct CashPlugin;
impl Plugin for CashPlugin {
    fn build(&self, app: &mut App) {
        let town = resource_exists::<Town>;
        app.add_message::<Blocks>().init_resource::<Savings>().init_resource::<Cash>();
        app.add_systems(Update, build.in_set(Phase::Think).run_if(town));
        // When everybody has offered something for the use key.
        app.add_systems(Update, serve.after(Phase::Think).before(Phase::Move).run_if(town));
        app.add_systems(Update, saves.in_set(Phase::React).run_if(town));
    }
}

#[derive(Resource, Default)]
pub struct Cash {
    built: bool,
    /// The machine whose menu is open, and the row.
    open: Option<(usize, usize)>,
}

fn build(mut cash: ResMut<Cash>, mut blips: ResMut<Blips>, mut build: MessageWriter<Blocks>) {
    if std::mem::replace(&mut cash.built, true) {
        return;
    }
    for m in &MACHINES {
        let key = format!("cash/{}", m.id);
        let p = m.stand();
        blips.0.insert(key.clone(), Blip { at: Vec3::new(p.x, GROUND, p.y), icon: BlipIcon::Cash, far: false });
        build.write(Blocks { key, blocks: places::blocks(m) });
    }
}

#[derive(SystemParam)]
struct Desk<'w> {
    menu: ResMut<'w, Menu>,
    pressed: ResMut<'w, Pressed>,
    prompt: ResMut<'w, Prompt>,
    held: Res<'w, Held>,
    wallet: ResMut<'w, Wallet>,
    savings: ResMut<'w, Savings>,
    play: MessageWriter<'w, PlaySound>,
}
impl Desk<'_> {
    fn click(&mut self, name: &str) {
        self.play.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 });
    }
    fn draw(&mut self, chosen: usize) {
        let (cash, savings) = (self.wallet.cash, self.savings.0);
        let row = |c: &Choice| {
            let moves = c.moves(cash, savings);
            let right = match c {
                Choice::TakeAll => dollars(savings),
                Choice::PayAll => dollars(cash.max(0)),
                _ => String::new(),
            };
            MenuRow { text: c.text(), right, greyed: moves.is_none() }
        };
        *self.menu = Menu {
            owner: KEY.into(),
            title: format!("Account · {}", dollars(savings)),
            rows: CHOICES.iter().map(row).collect(),
            chosen,
            note: NOTE.into(),
        };
    }
    fn close(&mut self) {
        if self.menu.owner == KEY {
            *self.menu = Menu::default();
            self.pressed.focus = Focus::Game;
        }
        // The same press opens nothing else.
        self.pressed.just.clear();
    }
}

fn serve(
    mut cash: ResMut<Cash>,
    player: Query<(&Body, &Act, Has<Seated>, Has<Dead>), With<Player>>,
    mut desk: Desk,
    mut notice: MessageWriter<Notice>,
) {
    let Ok((body, act, seated, dead)) = player.single() else { return };
    let here = Vec2::new(body.at.x, body.at.z);
    let able = !seated && !dead && !matches!(act, Act::Cuffed | Act::HandsUp | Act::Limp) && (body.at.y - GROUND).abs() < 1.0;
    let Some((machine, mut chosen)) = cash.open else {
        if !able || desk.pressed.focus != Focus::Game || !desk.menu.owner.is_empty() || desk.held.aiming {
            return;
        }
        let Some(machine) = places::near(here, REACH) else { return };
        desk.prompt.offer(RANK, LINE);
        if desk.prompt.text == LINE && desk.pressed.now(Action::Interact) {
            cash.open = Some((machine, 0));
            desk.pressed.focus = Focus::Menu;
            desk.pressed.just.clear();
            desk.click("menu-choose");
            desk.draw(0);
        }
        return;
    };
    // Somebody else has closed or replaced it, or the player is gone from there.
    if !able || desk.menu.owner != KEY || places::near(here, LEAVES) != Some(machine) {
        cash.open = None;
        desk.close();
        return;
    }
    let n = CHOICES.len();
    if desk.pressed.now(Action::Down) || desk.pressed.now(Action::Up) {
        chosen = (chosen + if desk.pressed.now(Action::Down) { 1 } else { n - 1 }) % n;
        cash.open = Some((machine, chosen));
        desk.click("menu-move");
        desk.menu.chosen = chosen;
    } else if desk.pressed.now(Action::Back) || desk.pressed.now(Action::Accept) && CHOICES[chosen] == Choice::Leave {
        cash.open = None;
        desk.click("menu-back");
        desk.close();
    } else if desk.pressed.now(Action::Accept) {
        let Some(out) = CHOICES[chosen].moves(desk.wallet.cash, desk.savings.0) else {
            desk.click("menu-denied");
            return;
        };
        // Both at once: no frame in which the money is nowhere.
        desk.wallet.cash += out;
        desk.savings.0 -= out;
        desk.click("cash");
        let done = if out > 0 { "Taken out" } else { "Paid in" };
        let text = format!("{done}: {} · {} in the account", dollars(out.abs()), dollars(desk.savings.0));
        notice.write(Notice { text, big: false, answer: true });
        desk.draw(chosen);
    }
}

fn saves(
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut parts: ResMut<SaveParts>,
    mut savings: ResMut<Savings>,
) {
    if saving.read().count() > 0 {
        if savings.0 > 0 {
            parts.0.insert(KEY.into(), serde_json::json!({ "account": savings.0 }));
        } else {
            parts.0.remove(KEY);
        }
    }
    if restored.read().count() > 0 {
        savings.0 = parts.0.get(KEY).and_then(|p| p["account"].as_i64()).unwrap_or(0).max(0);
    }
}
