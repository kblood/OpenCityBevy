//! Shop counters: opening, choosing, buying. The dealer, the tow lot and the respray bay use the same menu; `cars` does their deals.

use super::*;
use crate::{
    dealer, garage, places,
    robbery::State,
    shops::{self, Kind, REACH},
};

/// Prompts of ours are over "get in" and below anything urgent.
pub(super) const RANK: u8 = 5;

pub(super) fn keys(
    mut desk: ResMut<Desk>,
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    wallet: Res<Wallet>,
    player: Query<Hero, With<Player>>,
    bodies: Query<&Body>,
    mut out: Out,
) {
    (desk.just_shut, desk.bought) = (false, None);
    let Some((what, _)) = &desk.open else { return };
    let what = *what;
    if menu.owner != OWNER {
        // Somebody else has the menu now.
        desk.open = None;
        return;
    }
    if matches!(what, Counter::Slots { .. }) {
        return;
    }
    let here = player.single().ok().filter(|p| !p.5).is_some_and(|(_, body, .., seated, _)| match what {
        Counter::Shop(i) => seated.is_none() && flat(body.at).distance(SHOPS[i].counter) < REACH + 1.0,
        Counter::Respray(car) => seated.is_some_and(|s| s.car == car) && bodies.get(car).is_ok_and(|b| driven_in(&respray::BAY, b)),
        Counter::Sell(car) => seated.is_some_and(|s| s.car == car) && bodies.get(car).is_ok_and(|b| driven_in(&dealer::SELL_BAY, b)),
        Counter::Slots { .. } => true,
    });
    if !here {
        desk.shut(&mut menu, &mut pressed);
        return;
    }
    desk.drive(&mut menu, &mut pressed, wallet.cash, &mut out.sound);
}

/// Why this shop serves nobody now.
fn closed(shop: &shops::Shop, hour: f32, staff: &keepers::Staff, i: usize, now: f64, wanted: &Wanted) -> Option<String> {
    if !shop.open(hour) {
        return Some(format!("Closed · opens {}", shops::clock(shop.kind.hours().0)));
    }
    let post = &staff.posts[i];
    if post.keeper.is_none() || post.dead_since.is_some() {
        return Some("Nobody is here".into());
    }
    if post.stickup.state != State::Calm || post.scared_until > now {
        return Some("The keeper is too frightened".into());
    }
    (wanted.stars > 0).then(|| "Closed while you're wanted".into())
}

/// Offers the counter he stands at, and opens it.
pub(super) fn open(
    mut desk: ResMut<Desk>,
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    mut prompt: ResMut<Prompt>,
    (clock, wanted, staff, town): (Res<Clock>, Res<Wanted>, Res<keepers::Staff>, Res<Town>),
    (garaged, held): (Res<Garaged>, Res<Held>),
    player: Query<Hero, With<Player>>,
    cars: Query<&Body, With<Vehicle>>,
) {
    let Ok((_, body, person, health, None, false)) = player.single() else { return };
    if desk.open.is_some() || desk.just_shut || !menu.owner.is_empty() || pressed.focus != Focus::Game || held.aiming {
        return;
    }
    let at = flat(body.at);
    let near = SHOPS.iter().position(|s| s.counter.distance(at) < REACH && body.at.y < ground(&town, at) + 1.5);
    let Some((i, shop)) = near.map(|i| (i, &SHOPS[i])) else { return };
    if goods::sold_at(shop.kind).is_empty() && !matches!(shop.kind, Kind::Dealer | Kind::TowLot) {
        return;
    }
    if let Some(why) = closed(shop, clock.hour, &staff, i, clock.seconds, &wanted) {
        prompt.offer(RANK, format!("{} · {why}", shop.name));
        return;
    }
    prompt.offer(RANK, format!("E  {}", shop.name));
    if pressed.now(Action::Interact) {
        let rows = rows(i, &buyer(person, health, &held), &garaged, &wanted, &staff.sold, spot_free(cars));
        desk.show(Counter::Shop(i), Dialog::new(shop.name, rows), &mut menu, &mut pressed);
    }
}

fn buyer(person: &Person, health: &Health, held: &Held) -> goods::Buyer {
    goods::Buyer { health: health.now, full: health.full, armour: health.armour, holds: held.weapon.clone(), look: person.seed }
}
pub(super) fn spot_free<'a>(cars: impl IntoIterator<Item = &'a Body>) -> bool {
    cars.into_iter().all(|b| flat(b.at).distance(garage::TOW_SPOT.at) > 5.0)
}
fn rows(shop: usize, buyer: &goods::Buyer, garaged: &Garaged, wanted: &Wanted, sold: &[bool; 6], spot: bool) -> Vec<crate::dialog::Row> {
    match SHOPS[shop].kind {
        Kind::Dealer => dealer::stock(sold, wanted.stars > 0),
        Kind::TowLot => garage::tow_rows(&garaged.fleet, spot, dealer::name_of),
        kind => goods::rows(kind, buyer),
    }
}

/// Hands over food, armour, weapons and clothes. The row is looked up again: the price and the reason are of this moment.
pub(super) fn trade(
    mut desk: ResMut<Desk>,
    mut wallet: ResMut<Wallet>,
    held: Res<Held>,
    mut player: Query<(Entity, &Body, &mut Person, &mut Health), With<Player>>,
    mut give: MessageWriter<GiveWeapon>,
    mut out: Out,
) {
    let Some((Counter::Shop(i), id)) = desk.bought.clone() else { return };
    let Some(item) = goods::sold_at(SHOPS[i].kind).iter().find(|g| g.id == id) else { return };
    let Ok((me, body, mut person, mut health)) = player.single_mut() else { return };
    let Some((_, dialog)) = &mut desk.open else { return };
    if let Some(why) = goods::refusal(item.gives, &buyer(&person, &health, &held)) {
        dialog.say(why);
        return;
    }
    if !money::spend(&mut wallet.cash, item.price) {
        dialog.say(crate::dialog::NO_CASH);
        return;
    }
    match item.gives {
        goods::Gives::Health(h) => health.now = (health.now + h).min(health.full),
        goods::Gives::Vest => health.armour = goods::FULL_VEST,
        goods::Gives::Weapon(weapon, rounds) | goods::Gives::Rounds(weapon, rounds) => {
            give.write(GiveWeapon { who: me, weapon: weapon.into(), rounds });
        }
        goods::Gives::Look(seed) => person.seed = seed,
    }
    dialog.say(format!("{} · {}", item.name, money::dollars(item.price)));
    out.play("till", body.at);
}

/// Puts the open menu on the screen, with the prices and refusals of this moment.
pub(super) fn show(
    mut desk: ResMut<Desk>,
    mut menu: ResMut<Menu>,
    (wallet, garaged, wanted): (Res<Wallet>, Res<Garaged>, Res<Wanted>),
    (staff, held): (Res<keepers::Staff>, Res<Held>),
    player: Query<Hero, With<Player>>,
    cars: Query<(&Body, &Vehicle, Option<&Mine>)>,
) {
    let Some((what, dialog)) = &mut desk.open else { return };
    let Ok((_, _, person, health, ..)) = player.single() else { return };
    let rows = match *what {
        Counter::Shop(i) => {
            let free = spot_free(cars.iter().map(|c| c.0));
            rows(i, &buyer(person, health, &held), &garaged, &wanted, &staff.sold, free)
        }
        Counter::Respray(car) => match cars.get(car) {
            Ok((_, v, _)) => respray::rows(&cars::on_the_lift(v, &wanted)),
            Err(_) => return,
        },
        Counter::Sell(car) => match cars.get(car) {
            Ok((_, v, mine)) => vec![dealer::sale(&cars::offer(v, mine.is_some(), &wanted))],
            Err(_) => return,
        },
        Counter::Slots { .. } => return,
    };
    dialog.refresh(rows);
    draw(dialog, wallet.cash, &mut menu);
}

/// The save slots. Works while the game is paused; the choice itself is carried out in the next running frame.
pub(super) fn slots(
    mut desk: ResMut<Desk>,
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    mut disk: ResMut<saving::Disk>,
    mut out: Out,
) {
    let Some((Counter::Slots { load }, _)) = desk.open else { return };
    if menu.owner != OWNER {
        desk.open = None;
        return;
    }
    desk.bought = None;
    desk.drive(&mut menu, &mut pressed, 0, &mut out.sound);
    if let Some((_, id)) = desk.bought.take() {
        disk.choose(id.parse().unwrap_or(0), load);
        desk.shut(&mut menu, &mut pressed);
    } else if let Some((_, dialog)) = &desk.open {
        draw(dialog, 0, &mut menu);
    }
}

/// Somewhere a person can stand beside a car.
pub(super) fn beside(town: &Town, car: &Body) -> Vec3 {
    let side = places::turned(Vec3::X * (car.half.x + 0.7), car.yaw);
    let y = car.at.y;
    let (p, _) = town.solids.slide(flat(car.at + side), 0.35, y + 0.4, y + 1.7);
    grounded(town, p)
}
