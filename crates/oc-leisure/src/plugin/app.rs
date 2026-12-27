//! "Fishing" on the phone: what the buyer looks for, what bites now and where, the pots in the water, and the catch book.

use super::*;
use crate::{
    sea::{POT_ROOM, hours},
    wants::{AppShut, MarkMap, OnPhone, OpenApp},
};

/// Our menu's owner. The buyer's own is another one.
const APP: &str = "leisure/app";
/// Where the map leads whoever wants to fish out of a boat: open water before the north pontoon.
const BAY: Vec2 = Vec2::new(760.0, 30.0);

#[derive(Default)]
pub(super) struct App {
    book: bool,
    note: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    Wanted,
    /// One of [`PIERS`], or the bay behind them.
    Place(usize),
    Pot(usize),
    Pages,
    Page(usize),
}

fn lines(book: &Book, open: bool) -> Vec<Line> {
    if open {
        return (0..SPECIES.len()).map(Line::Page).collect();
    }
    let mut all = vec![Line::Wanted];
    all.extend((0..=PIERS.len()).map(Line::Place));
    all.extend((0..book.set.len()).map(Line::Pot));
    all.push(Line::Pages);
    all
}

fn spot(place: usize) -> Spot {
    PIERS.get(place).map_or(Spot { waters: Waters::Bay, pier: None }, |p| Spot { waters: p.waters, pier: Some(place) })
}
/// What bites there at that hour: the rare ones first, then the most common ones.
pub(super) fn bites(place: usize, hour: f32) -> Vec<&'static str> {
    let weight = |s: &fish::Species| s.weight(spot(place), hour, Bait::Bread);
    let mut all: Vec<_> = SPECIES.iter().filter(|s| weight(s) > 0.3).collect();
    all.sort_by(|a, b| b.rare.cmp(&a.rare).then(weight(b).total_cmp(&weight(a))));
    all.into_iter().map(|s| s.name).collect()
}
fn listed(names: &[&str]) -> String {
    let mut all = names.join(", ").to_lowercase();
    if let Some(first) = all.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    all
}

fn row(line: Line, book: &Book, clock: &Clock) -> MenuRow {
    let row = |text: String, right: String, greyed: bool| MenuRow { text, right, greyed };
    match line {
        Line::Wanted => {
            let order = Order::of(clock.day);
            let right = if book.paid.get(ORDER) == Some(&clock.day) { "done".into() } else { format!("${}", order.pays) };
            row(format!("Wanted today: {}, {:.1} kg", SPECIES[order.kind].name.to_lowercase(), order.kg), right, false)
        }
        Line::Place(i) => {
            let name = PIERS.get(i).map_or("the bay, by boat", |p| p.name);
            let names = bites(i, clock.hour);
            row(listed(&[name]), listed(&names[..names.len().min(2)]), false)
        }
        Line::Pot(i) => {
            let n = book.set[i].holds(hours(clock.day, clock.hour));
            row(format!("Your pot {}", i + 1), if n >= POT_ROOM { "full".into() } else { format!("{n} in it") }, false)
        }
        Line::Pages => row("Catch book".into(), format!("{} of {}", book.kinds(), SPECIES.len()), false),
        Line::Page(i) => stall::page(i, book),
    }
}

fn about(line: Line, clock: &Clock) -> String {
    match line {
        Line::Wanted => format!("Bites at {}", SPECIES[Order::of(clock.day).kind].haunt()),
        Line::Place(i) => {
            let names = bites(i, clock.hour);
            format!("Now: {}. Accept to mark it on the map", listed(&names[..names.len().min(5)]).to_lowercase())
        }
        Line::Pot(_) => "Accept to mark it on the map".into(),
        Line::Pages => String::new(),
        Line::Page(i) => format!("Bites at {}", SPECIES[i].haunt()),
    }
}

/// It stands on the phone as soon as they have a rod, or have caught something.
pub(super) fn on_phone(l: Res<Leisure>, mut on: ResMut<OnPhone>) {
    let book = &l.book;
    let begun = book.rod || !book.heaviest.is_empty() || !book.set.is_empty();
    if begun != on.0.is_some() || on.0.as_ref().is_some_and(|(n, _)| *n != book.kinds()) {
        on.0 = begun.then(|| (book.kinds(), SPECIES.len()));
    }
}

pub(super) fn serve(
    mut l: ResMut<Leisure>,
    mut open: MessageReader<OpenApp>,
    (mut pressed, mut menu, clock): (ResMut<Pressed>, ResMut<Menu>, Res<Clock>),
    player: Query<Has<Dead>, With<Player>>,
    (mut shut, mut mark, mut out): (MessageWriter<AppShut>, MessageWriter<MarkMap>, Out),
) {
    let asked = open.read().count() > 0;
    let dead = player.single().unwrap_or(true);
    if asked && !dead && l.app.is_none() && l.session.is_none() && menu.owner.is_empty() && pressed.focus == Focus::Game {
        l.app = Some(App::default());
        *menu = Menu { owner: APP.into(), ..default() };
        pressed.focus = Focus::Menu;
        pressed.just.clear();
    }
    let l = &mut *l;
    let Some(app) = &mut l.app else { return };
    if menu.owner != APP {
        l.app = None;
        return;
    }
    let back = pressed.now(Action::Back);
    if dead || back && !app.book {
        l.app = None;
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        pressed.just.clear();
        if back {
            shut.write(AppShut);
        }
        return;
    }
    let mut list = lines(&l.book, app.book);
    if back {
        *app = App::default();
        list = lines(&l.book, false);
        menu.chosen = list.len() - 1;
        out.tell("menu-back", 0.6, 1.0);
    }
    let step = pressed.now(Action::Down) as usize + (list.len() - 1) * pressed.now(Action::Up) as usize;
    menu.chosen = (menu.chosen.min(list.len() - 1) + step) % list.len();
    if step > 0 {
        out.tell("menu-move", 0.6, 1.0);
        app.note.clear();
    }
    if pressed.now(Action::Accept) {
        let place = match list[menu.chosen] {
            Line::Place(i) => Some(PIERS.get(i).map_or(BAY, |p| flat(p.at))),
            Line::Pot(i) => Some(l.book.set[i].at),
            Line::Pages => {
                (app.book, menu.chosen) = (true, 0);
                list = lines(&l.book, true);
                None
            }
            Line::Wanted | Line::Page(_) => None,
        };
        if let Some(place) = place {
            mark.write(MarkMap(place));
            app.note = "Marked on your map".into();
        }
        out.tell(if place.is_some() { "menu-yes" } else { "menu-move" }, 0.6, 1.0);
    }
    menu.title = if app.book { "Catch book" } else { "Fishing" }.into();
    menu.rows = list.iter().map(|i| row(*i, &l.book, &clock)).collect();
    menu.note = if app.note.is_empty() { about(list[menu.chosen], &clock) } else { app.note.clone() };
}
