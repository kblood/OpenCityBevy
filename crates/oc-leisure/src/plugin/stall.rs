//! The fish buyer's menu: sell the catch, buy a rod, and look at the records.

use super::*;

const SELL: usize = 0;
const BUY: usize = 1;

fn rows(book: &Book, cash: i64) -> Vec<MenuRow> {
    let n = book.basket.len();
    let row = |text: String, right: String, greyed: bool| MenuRow { text, right, greyed };
    let mut rows = vec![
        row(format!("Sell the catch ({n} fish)"), format!("${}", book.worth()), n == 0),
        if book.rod {
            row("Your own rod".into(), "yours".into(), true)
        } else {
            row("A rod of your own, for boats too".into(), format!("${ROD}"), cash < ROD)
        },
    ];
    rows.extend(book.heaviest.iter().map(|(name, kg)| row(format!("Heaviest {}", name.to_lowercase()), format!("{kg:.1} kg"), true)));
    rows
}

pub(super) fn serve(
    mut l: ResMut<Leisure>,
    (mut pressed, mut menu, wallet): (ResMut<Pressed>, ResMut<Menu>, Res<Wallet>),
    player: Query<Hero, With<Player>>,
    mut out: Out,
) {
    let l = &mut *l;
    let Some(note) = &mut l.desk else { return };
    if menu.owner != OWNER {
        // Somebody else has the menu now.
        l.desk = None;
        return;
    }
    let here = player
        .single()
        .is_ok_and(|(_, body, act, seated, dead)| !dead && seated.is_none() && !caught(act) && flat(body.at).distance(places::STALL) < 3.0);
    if !here || !l.posts[2].works_now() || pressed.now(Action::Back) {
        l.desk = None;
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        pressed.just.clear();
        out.tell("menu-back", 0.6, 1.0);
        return;
    }
    let list = rows(&l.book, wallet.funds());
    let chosen = menu.chosen.min(list.len() - 1);
    let step = pressed.now(Action::Down) as usize + (list.len() - 1) * pressed.now(Action::Up) as usize;
    menu.chosen = (chosen + step) % list.len();
    if step > 0 {
        out.tell("menu-move", 0.6, 1.0);
        note.clear();
    }
    if pressed.now(Action::Accept) {
        match menu.chosen {
            SELL if !l.book.basket.is_empty() => {
                let worth = l.book.worth();
                *note = format!("{} fish · ${worth}", l.book.basket.len());
                l.book.basket.clear();
                out.pay(worth, "Fish");
                out.tell("till", 0.6, 1.0);
            }
            SELL => {
                *note = "Your box is empty. Try the mole or the pontoons.".into();
                out.tell("menu-denied", 0.6, 1.0);
            }
            BUY if l.book.rod => *note = "Fish from any boat that lies still.".into(),
            BUY if wallet.funds() < ROD => {
                *note = "Not enough cash".into();
                out.tell("menu-denied", 0.6, 1.0);
            }
            BUY => {
                l.book.rod = true;
                *note = "Yours. No more bait money, and you can fish from a boat.".into();
                out.pay(-ROD, "A fishing rod");
                out.tell("till", 0.6, 1.0);
            }
            _ => {}
        }
    }
    menu.title = "Fish buyer".into();
    menu.rows = rows(&l.book, wallet.funds());
    menu.note.clone_from(note);
}
