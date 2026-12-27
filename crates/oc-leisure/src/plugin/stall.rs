//! The fish buyer's menu: sell the catch, bring what they look for today, buy rods and bait, and read the catch book.

use super::*;
use crate::{
    records::worth,
    sea::{HOLD, POT_PRICE, POTS},
};

/// What the buyer pays, once, to whoever has caught every fish there is.
pub(super) const WHOLE_BOOK: i64 = 2000;
/// So many in a tin, and its price.
const WORMS: (u32, i64) = (10, 12);
const SQUID: (u32, i64) = (5, 25);

/// The open menu.
#[derive(Default)]
pub(super) struct Desk {
    /// The last word.
    note: String,
    /// The catch book lies open.
    book: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Sell,
    /// What the net brought.
    Hold,
    Wanted,
    Rod(usize),
    Tin(Bait),
    Pot,
    Pages,
    /// A page of the book, one of [`SPECIES`].
    Page(usize),
}
use Item::*;

fn items(book: &Book, open: bool) -> Vec<Item> {
    if open {
        return (0..SPECIES.len()).map(Page).collect();
    }
    let mut all = vec![Sell];
    all.extend((!book.hold.is_empty()).then_some(Hold));
    all.push(Wanted);
    // Their own one, and those that are better.
    all.extend((if book.rod { book.gear } else { 0 }..RODS.len()).map(Rod));
    all.extend([Tin(Bait::Worms), Tin(Bait::Squid), Pot, Pages]);
    all
}

fn yours(book: &Book, rod: usize) -> bool {
    book.rod && rod <= book.gear
}
fn tin(bait: Bait) -> (u32, i64) {
    if bait == Bait::Squid { SQUID } else { WORMS }
}

fn row(item: Item, book: &Book, cash: i64, day: u32) -> MenuRow {
    let row = |text: String, right: String, greyed: bool| MenuRow { text, right, greyed };
    match item {
        Sell => {
            let n = book.basket.len();
            row(format!("Sell the catch ({n} fish)"), format!("${}", book.worth()), n == 0)
        }
        Wanted => {
            let order = Order::of(day);
            let name = SPECIES[order.kind].name.to_lowercase();
            let right = if book.paid.get(ORDER) == Some(&day) { "done".into() } else { format!("${}", order.pays) };
            row(format!("Wanted today: {name}, {:.1} kg or more", order.kg), right, book.ordered(day).is_none())
        }
        Rod(i) if yours(book, i) => row(if i == 0 { "Your own rod" } else { RODS[i].name }.into(), "yours".into(), true),
        Rod(i) => row(RODS[i].name.into(), format!("${}", RODS[i].price), cash < RODS[i].price),
        Tin(bait) => {
            let (count, price) = tin(bait);
            let left = book.left(bait).unwrap_or(0);
            row(
                format!("{count} {} · you have {left}", if bait == Bait::Squid { "strips of squid" } else { "worms" }),
                format!("${price}"),
                cash < price,
            )
        }
        Hold => {
            let kg: f32 = book.hold.iter().map(|c| c.kg).sum();
            row(format!("Sell the net's {} fish, {kg:.0} kg", book.hold.len()), format!("${}", worth(&book.hold)), false)
        }
        Pot => {
            let have = book.pots + book.set.len();
            row(format!("Lobster pot · you have {have} of {POTS}"), format!("${POT_PRICE}"), have >= POTS || cash < POT_PRICE)
        }
        Pages => row("Your catch book".into(), format!("{} of {}", book.kinds(), SPECIES.len()), false),
        Page(i) => page(i, book),
    }
}
/// A page of the catch book.
pub(super) fn page(i: usize, book: &Book) -> MenuRow {
    let s = &SPECIES[i];
    match book.heaviest.get(s.name) {
        Some(kg) => MenuRow { text: s.name.into(), right: format!("{kg:.1} kg"), greyed: false },
        None => MenuRow { text: "Not caught yet".into(), right: if s.rare { "rare" } else { "" }.into(), greyed: true },
    }
}

/// A line on the chosen row, while there is no other word.
fn about(item: Item, book: &Book) -> String {
    match item {
        Sell | Pages => String::new(),
        Hold => format!("Straight from the trawler. Its hold takes {HOLD} fish."),
        Pot => "Set it from a pier or a boat, and haul it hours later.".into(),
        Wanted => "One a day, and I pay well over the price.".into(),
        Rod(i) if yours(book, i) => "Fish from any boat that lies still.".into(),
        Rod(0) => "No more bait money, and you can fish from a boat.".into(),
        Rod(i) => format!("Throws {:.0} m, and holds a fish {:.0}% stronger.", RODS[i].reach, (RODS[i].strong - 1.0) * 100.0),
        Tin(Bait::Squid) => "The big and the rare ones like it.".into(),
        Tin(_) => "They bite in half the time.".into(),
        Page(i) => format!("Bites at {}", SPECIES[i].haunt()),
    }
}

pub(super) fn serve(
    mut l: ResMut<Leisure>,
    (mut pressed, mut menu, wallet, clock): (ResMut<Pressed>, ResMut<Menu>, Res<Wallet>, Res<Clock>),
    player: Query<Hero, With<Player>>,
    mut out: Out,
) {
    let l = &mut *l;
    let Some(desk) = &mut l.desk else { return };
    if menu.owner != OWNER {
        // Somebody else has the menu now.
        l.desk = None;
        return;
    }
    let here = player
        .single()
        .is_ok_and(|(_, body, act, seated, dead)| !dead && seated.is_none() && !caught(act) && flat(body.at).distance(places::STALL) < 3.0);
    let back = pressed.now(Action::Back);
    if !here || !l.posts[2].works_now() || (back && !desk.book) {
        l.desk = None;
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        pressed.just.clear();
        out.tell("menu-back", 0.6, 1.0);
        return;
    }
    let book = &mut l.book;
    if back {
        *desk = Desk::default();
        menu.chosen = items(book, false).len() - 1;
        out.tell("menu-back", 0.6, 1.0);
    }
    let day = clock.day;
    let list = items(book, desk.book);
    let chosen = menu.chosen.min(list.len() - 1);
    let step = pressed.now(Action::Down) as usize + (list.len() - 1) * pressed.now(Action::Up) as usize;
    menu.chosen = (chosen + step) % list.len();
    if step > 0 {
        out.tell("menu-move", 0.6, 1.0);
        desk.note.clear();
    }
    if pressed.now(Action::Accept) {
        let mut poor = false;
        let done = match list[menu.chosen] {
            Sell if !book.basket.is_empty() => {
                let worth = book.worth();
                desk.note = format!("{} fish · ${worth}", book.basket.len());
                book.basket.clear();
                out.pay(worth, "Fish");
                true
            }
            Sell => {
                desk.note = "Your box is empty. Try the mole or the pontoons.".into();
                false
            }
            Hold => {
                let money = worth(&book.hold);
                desk.note = format!("{} fish · ${money}", book.hold.len());
                book.hold.clear();
                menu.chosen = 0;
                out.pay(money, "Fish from the net");
                true
            }
            Pot if book.pots + book.set.len() >= POTS => {
                desk.note = "Four are all I can let you have.".into();
                false
            }
            Pot if wallet.funds() >= POT_PRICE => {
                book.pots += 1;
                desk.note = "With a line and a buoy. Remember where you leave it.".into();
                out.pay(-POT_PRICE, "A lobster pot");
                true
            }
            Wanted => match book.ordered(day) {
                Some(i) => {
                    book.basket.remove(i);
                    book.pays(ORDER, day);
                    out.pay(Order::of(day).pays, "The fish that was wanted");
                    desk.note = "Just what I looked for. Come again tomorrow.".into();
                    true
                }
                None if book.paid.get(ORDER) == Some(&day) => {
                    desk.note = "You brought it already. Come again tomorrow.".into();
                    false
                }
                None => {
                    desk.note = format!("Look for it at {}", SPECIES[Order::of(day).kind].haunt());
                    false
                }
            },
            Rod(i) if yours(book, i) => {
                desk.note = "It is yours already.".into();
                false
            }
            Rod(i) if wallet.funds() >= RODS[i].price => {
                (book.rod, book.gear) = (true, i);
                desk.note = "Yours. No more bait money, and you can fish from a boat.".into();
                out.pay(-RODS[i].price, "A fishing rod");
                // The list is shorter now, and what they bought is still the chosen one.
                menu.chosen = items(book, false).iter().position(|x| *x == Rod(i)).unwrap_or(0);
                true
            }
            Tin(bait) if wallet.funds() >= tin(bait).1 => {
                let (count, price) = tin(bait);
                *(if bait == Bait::Squid { &mut book.squid } else { &mut book.worms }) += count;
                book.bait = bait;
                desk.note = "It is on the hook. Change it before a throw, if you like.".into();
                out.pay(-price, "Bait");
                true
            }
            Rod(_) | Tin(_) | Pot => {
                poor = true;
                false
            }
            Pages => {
                (desk.book, menu.chosen) = (true, 0);
                desk.note.clear();
                false
            }
            Page(_) => false,
        };
        if poor {
            desk.note = "Not enough cash".into();
        }
        match done {
            true => out.tell("till", 0.6, 1.0),
            false if desk.book => out.tell("menu-move", 0.6, 1.0),
            false => out.tell("menu-denied", 0.6, 1.0),
        }
    }
    let list = items(book, desk.book);
    let cash = wallet.funds();
    menu.title = if desk.book { "Catch book" } else { "Fish buyer" }.into();
    menu.rows = list.iter().map(|i| row(*i, book, cash, day)).collect();
    menu.note = if desk.note.is_empty() { about(list[menu.chosen.min(list.len() - 1)], book) } else { desk.note.clone() };
}
