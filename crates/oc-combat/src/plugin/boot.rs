//! The page at the open boot of an own car, and at the cabinet at home: weapons, rounds and vests in and out.

use super::*;
use crate::boot::{Boot, Line, Row};
use crate::wants::{BootRoom, ClothesFromBoot, OpenBoot, OpenCabinet, Stow};

/// The owner of our menu, and our key in a save.
const US: &str = "boot";
/// The key of the cabinet in a save.
const CABINET: &str = "cabinet";

#[derive(Resource, Default)]
pub struct Trunk {
    pub boot: Boot,
    /// What lies at home.
    pub cabinet: Boot,
    /// Where the player stood when they opened the page, and the row they are at.
    open: Option<(Vec3, usize)>,
    /// It is the page of the cabinet.
    home: bool,
    /// Of the locker of a boat.
    afloat: bool,
}
const CARS: &str = "The boot · the same in all your cars";
const BOATS: &str = "The locker · the same as in your cars";
const HOMES: &str = "The cabinet · the same in all your homes";
impl Trunk {
    fn title(&self) -> &'static str {
        match (self.home, self.afloat) {
            (true, _) => HOMES,
            (_, true) => BOATS,
            _ => CARS,
        }
    }
}
/// The cabinet has no clothes: the wardrobe is beside it.
fn list(store: &Boot, home: bool, p: (&Arms, f32), no_clothes: Option<&'static str>) -> Vec<Line> {
    let mut lines = store.lines(p.0, p.1, no_clothes);
    lines.retain(|l| !(home && l.row == Row::Clothes));
    lines
}

fn click(name: &str) -> PlaySound {
    PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 }
}
fn draw(lines: &[Line], row: usize, title: &str, menu: &mut Menu) {
    menu.owner = US.into();
    menu.title = title.into();
    menu.rows = lines.iter().map(|l| MenuRow { text: l.text.clone(), right: l.right.clone(), greyed: l.no.is_some() }).collect();
    menu.chosen = row;
    menu.note = lines.get(row).and_then(|l| l.no).unwrap_or("What lies here is not lost when you are arrested").into();
}

pub fn page(
    mut trunk: ResMut<Trunk>,
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    wanted: Option<Res<Wanted>>,
    (mut asked, mut at_home): (MessageReader<OpenBoot>, MessageReader<OpenCabinet>),
    mut folk: Folk,
    (mut clothes, mut sound): (MessageWriter<ClothesFromBoot>, MessageWriter<PlaySound>),
) {
    let trunk = &mut *trunk;
    let home = at_home.read().count() > 0;
    let page = asked.read().last().copied();
    let asked = page.is_some() || home;
    let Some(mut p) = folk.iter_mut().find(|p| p.player) else { return };
    let fit = p.seated.is_none() && p.dead.is_none() && !matches!(*p.act, Act::HandsUp | Act::Cuffed | Act::Limp);
    let seen = wanted.is_some_and(|w| w.stars > 0 && w.seen);
    let no_clothes = seen.then_some("The police see you: no time to change clothes");
    if trunk.open.is_none() {
        if asked && fit && menu.owner.is_empty() && pressed.focus == Focus::Game {
            (trunk.open, trunk.home) = (Some((p.body.at, 0)), home);
            trunk.afloat = page == Some(OpenBoot::Boat);
            let title = trunk.title();
            pressed.focus = Focus::Menu;
            // The press that opened it chooses nothing.
            pressed.just.clear();
            let store = if home { &trunk.cabinet } else { &trunk.boot };
            draw(&list(store, home, (&p.fight.arms, p.health.armour), no_clothes), 0, title, &mut menu);
            sound.write(click("pickup"));
        }
        return;
    }
    let (home, title) = (trunk.home, trunk.title());
    let store = if home { &mut trunk.cabinet } else { &mut trunk.boot };
    let Some((at, row)) = &mut trunk.open else { return };
    let ours = menu.owner == US;
    let mut leave = !ours || !fit || at.distance(p.body.at) > 1.5;
    let mut change = false;
    if !leave {
        let lines = list(store, home, (&p.fight.arms, p.health.armour), no_clothes);
        *row = menu.chosen.min(lines.len() - 1);
        let step = if pressed.now(Action::Up) { lines.len() - 1 } else { usize::from(pressed.now(Action::Down)) };
        *row = (*row + step) % lines.len();
        if pressed.now(Action::Back) {
            leave = true;
        } else if pressed.now(Action::Accept) {
            let line = &lines[*row];
            match (&line.row, line.no) {
                (_, Some(_)) => _ = sound.write(click("deny")),
                (Row::Shut, _) => leave = true,
                (Row::Clothes, _) => (leave, change) = (true, true),
                (what, _) => {
                    let mut armour = p.health.armour;
                    store.act(what, &mut p.fight.arms, &mut armour);
                    p.health.armour = armour;
                    sound.write(click("pickup"));
                }
            }
        }
        let lines = list(store, home, (&p.fight.arms, p.health.armour), no_clothes);
        *row = (*row).min(lines.len() - 1);
        if !leave {
            draw(&lines, *row, title, &mut menu);
        }
    }
    if leave {
        trunk.open = None;
        if ours {
            *menu = Menu::default();
            pressed.focus = Focus::Game;
            pressed.just.clear();
        }
        if change {
            clothes.write(ClothesFromBoot);
        }
    }
}

/// What a shop puts straight into the boot, and how much more it may.
pub fn stow(mut asked: MessageReader<Stow>, mut trunk: ResMut<Trunk>, mut room: ResMut<BootRoom>) {
    for s in asked.read() {
        let done = if s.loose { trunk.boot.stow_rounds(&s.what, s.rounds) } else { trunk.boot.stow(&s.what, s.rounds) };
        if !done {
            warn!("no room in the boot for {}", s.what);
        }
    }
    if trunk.is_changed() {
        let b = &trunk.boot;
        let rounds = crate::weapons::WEAPONS.iter().filter(|w| w.gun().is_some()).map(|w| (w.id, b.room(w.id))).collect();
        let thrown = |w: &crate::weapons::Weapon, most: u32| {
            let some = b.weapons.iter().filter(|s| s.weapon == w.id).map(|s| most.saturating_sub(s.rounds)).max();
            some.unwrap_or(0)
        };
        let thrown = crate::weapons::WEAPONS.iter().filter_map(|w| Some((w.id, thrown(w, w.thrown()?.most)))).collect();
        room.set_if_neq(BootRoom {
            weapons: crate::boot::WEAPONS.saturating_sub(b.weapons.len()),
            vests: crate::boot::VESTS.saturating_sub(b.vests.len()),
            rounds,
            thrown,
        });
    }
}

pub fn save(
    mut saving: MessageReader<Saving>,
    mut restored: MessageReader<Restored>,
    mut parts: ResMut<SaveParts>,
    mut trunk: ResMut<Trunk>,
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
) {
    if saving.read().count() > 0 {
        for (key, store) in [(US, &trunk.boot), (CABINET, &trunk.cabinet)] {
            if let Ok(part) = serde_json::to_value(store) {
                parts.0.insert(key.into(), part);
            }
        }
    }
    if restored.read().count() > 0 {
        if trunk.open.take().is_some() && menu.owner == US {
            *menu = Menu::default();
            pressed.focus = Focus::Game;
        }
        let read = |key: &str| parts.0.get(key).and_then(|v| serde_json::from_value::<Boot>(v.clone()).ok()).unwrap_or_default().sound();
        (trunk.boot, trunk.cabinet) = (read(US), read(CABINET));
    }
}
