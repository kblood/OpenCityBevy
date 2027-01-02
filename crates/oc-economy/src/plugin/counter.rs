//! Shop counters: opening, choosing, buying. The dealer, the tow lot and the respray bay use the same menu; `cars` does their deals.

use super::*;
use crate::{
    craft, dealer, estate as rules, garage, goods, places,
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
        Counter::Respray(car) => seated.is_some_and(|s| s.car == car) && bodies.get(car).is_ok_and(|b| respray::at(flat(b.at)).is_some()),
        Counter::Sell(car) => seated.is_some_and(|s| s.car == car) && bodies.get(car).is_ok_and(|b| driven_in(&dealer::SELL_BAY, b)),
        Counter::Home(i) => seated.is_none() && flat(body.at).distance(rules::HOMES[i].door) < REACH + 1.0,
        Counter::Thing(i, _) => seated.is_none() && crate::house::HOUSES[i].has(body.at),
        Counter::Roof => estate::on_roof(body),
        Counter::Safe(id) => seated.is_none() && crate::strongbox::spot(id).is_some_and(|s| flat(body.at).distance(s.at) < REACH + 1.0),
        Counter::Slots { .. } => true,
    });
    if !here {
        desk.shut(&mut menu, &mut pressed);
        return;
    }
    desk.drive(&mut menu, &mut pressed, wallet.funds(), &mut out.sound);
}

/// Why this shop serves nobody now.
fn closed(i: usize, clock: &Clock, shelf: &Shelf) -> Option<String> {
    let (shop, now) = (&SHOPS[i], clock.seconds);
    if let Some(why) = shelf.end.0.shuts(shop.kind) {
        return Some(why.into());
    }
    if !shop.open(clock.hour) {
        return Some(format!("Closed · opens {}", shops::clock(shop.kind.hours().0)));
    }
    let post = &shelf.staff.posts[i];
    if post.keeper.is_none() || post.dead_since.is_some() {
        return Some("Nobody is here".into());
    }
    if post.stickup.state != State::Calm || post.scared_until > now {
        return Some("The keeper is too frightened".into());
    }
    (shelf.wanted.stars > 0).then(|| "Closed while you're wanted".into())
}

/// Offers the counter he stands at, and opens it.
pub(super) fn open(
    mut desk: ResMut<Desk>,
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    mut prompt: ResMut<Prompt>,
    (clock, town): (Res<Clock>, Res<Town>),
    (mut shelf, mut wallet): (Shelf, ResMut<Wallet>),
    player: Query<Hero, With<Player>>,
    cars: Query<&Body, With<Vehicle>>,
    (mut say, mut dress): (MessageWriter<Say>, MessageWriter<wants::Dress>),
    mut met: Local<bool>,
    mut out: Out,
) {
    let Ok((_, body, _, health, None, false)) = player.single() else { return };
    if desk.open.is_some() || desk.just_shut || !menu.owner.is_empty() || pressed.focus != Focus::Game || shelf.held.aiming {
        return;
    }
    let at = flat(body.at);
    let near = SHOPS.iter().position(|s| s.counter.distance(at) < REACH && body.at.y < ground(&town, at) + 1.5);
    let Some((i, shop)) = near.map(|i| (i, &SHOPS[i])) else { return };
    if !rules::serves(shop) && shelf.end.0.shuts(shop.kind).is_none() {
        return;
    }
    if shop.kind.is_stall() && !shelf.stalls.0.contains(&shop.id) {
        return;
    }
    if let Some(why) = closed(i, &clock, &shelf) {
        prompt.offer(RANK, format!("{} · {why}", shop.name));
        return;
    }
    let due = shelf.pockets.0.due(shop.id);
    if due > 0 {
        let what = shelf.pockets.0.names(shop.id);
        let what = if what.is_empty() { "WHAT YOU OWE HERE".into() } else { what };
        let pays = wallet.funds() >= due;
        if !pays && shelf.pockets.0.unpaid() != Some(shop.id) {
            prompt.offer(RANK, format!("{} · You owe {} here", shop.name, money::dollars(due)));
            return;
        }
        let line = if pays { format!("E  PAY {} · {what}", money::dollars(due)) } else { format!("E  PUT IT BACK · {what}") };
        prompt.offer(RANK, line.as_str());
        if pressed.takes(Action::Interact, &prompt, &line) {
            if pays && wallet.spend(due) {
                shelf.pockets.0.pay(shop.id);
                out.answer(format!("PAID {} · {what}", money::dollars(due)), false);
                out.play("till", body.at);
            } else {
                shelf.pockets.0.give_back(shop.id);
            }
        }
        return;
    }
    if shelf.masked.0 {
        let line = format!("E  Take the mask off · no masks at {}", shop.name);
        prompt.offer(RANK, line.as_str());
        if pressed.takes(Action::Interact, &prompt, &line) {
            dress.write(wants::Dress::Unmask);
        }
        return;
    }
    let line = format!("E  {}{}", shop.name, shelf.holdings.0.hint(shop.id));
    prompt.offer(RANK, line.as_str());
    if pressed.takes(Action::Interact, &prompt, &line) {
        let parked: Vec<Vec2> = cars.iter().map(|b| flat(b.at)).collect();
        let rows = shelf.rows(i, health, &parked, desk.to_car);
        desk.show(Counter::Shop(i), Dialog::new(shop.name, rows), &mut menu, &mut pressed);
        if let Some(text) = shelf.end.0.greeting(shop.kind) {
            say.write(Say { who: shop.name.into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
        } else if shop.kind == Kind::Guns && !std::mem::replace(&mut *met, true) {
            let text = "Silencers, sights, lamps, and under the counter a thing or two that flies.";
            say.write(Say { who: shop.name.into(), text: text.into(), seconds: 4.0, kind: Spoken::Street });
        }
    }
}

fn buyer(health: &Health, held: &Held, parts: &wants::GunParts, larder: Option<u32>, laden: bool, table: wants::Table) -> goods::Buyer {
    let holds = held.weapon.clone();
    goods::Buyer { health: health.now, full: health.full, armour: health.armour, holds, fits: parts.0, larder, laden, company: table.0 }
}
/// Whether a car can be put down before the tow hut, with these standing about.
pub(super) fn spot_free(cars: &[Vec2]) -> bool {
    cars.iter().all(|p| p.distance(garage::TOW_SPOT.at) > 5.0)
}

/// All that the lists of the counters depend on.
#[derive(SystemParam)]
pub(super) struct Shelf<'w> {
    garaged: Res<'w, Garaged>,
    wanted: Res<'w, Wanted>,
    staff: Res<'w, keepers::Staff>,
    held: Res<'w, Held>,
    holdings: Res<'w, Holdings>,
    end: Res<'w, wants::StoryEnd>,
    stalls: Res<'w, wants::Stalls>,
    parts: Res<'w, wants::GunParts>,
    masked: Res<'w, wants::Masked>,
    boot: Res<'w, wants::Boot>,
    lift: Res<'w, wants::Lift>,
    fence: Res<'w, wants::Fence>,
    table: Res<'w, wants::Table>,
    pub(super) pockets: ResMut<'w, Pockets>,
}
impl Shelf<'_> {
    fn rows(&self, i: usize, health: &Health, cars: &[Vec2], to_car: bool) -> Vec<crate::dialog::Row> {
        let (shop, estate, end) = (&SHOPS[i], &self.holdings.0, self.end.0);
        match shop.kind {
            Kind::Dealer => dealer::list(&self.staff.sold, &self.staff.gone, cars, self.wanted.stars > 0),
            Kind::TowLot => garage::tow_rows(&self.garaged.fleet, spot_free(cars), |g| estate.opens(g), dealer::name_of),
            Kind::Broker => craft::rows(estate, craft::free_berth(cars).is_some()),
            Kind::Guns if to_car && self.boot.near => goods::rows_to_car(&self.boot.room, end.treats(shop.kind)),
            kind => {
                let mut goods = goods::rows(
                    kind,
                    &buyer(health, &self.held, &self.parts, estate.larder(end), self.pockets.0.full(), *self.table),
                    end.treats(kind),
                );
                if kind == Kind::Guns && self.boot.near {
                    goods.insert(0, goods::where_to(false));
                }
                if kind == Kind::Pawn {
                    goods.splice(0..0, self.fence.0.iter().cloned());
                }
                estate.with_business(shop.id, end, goods)
            }
        }
    }
}

/// Hands over food, armour and weapons, and shows to the mirror. The row is looked up again: the price and the reason are of this moment.
pub(super) fn trade(
    mut desk: ResMut<Desk>,
    (mut wallet, mut holdings, mut pockets, mut living): (ResMut<Wallet>, ResMut<Holdings>, ResMut<Pockets>, ResMut<Living>),
    (held, end, parts, rebate, boot): (Res<Held>, Res<wants::StoryEnd>, Res<wants::GunParts>, Res<wants::Rebate>, Res<wants::Boot>),
    mut player: Query<(Entity, &Body, &mut Health), With<Player>>,
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    (mut give, mut dress, mut sold, mut eats): (
        MessageWriter<GiveWeapon>,
        MessageWriter<wants::Dress>,
        MessageWriter<wants::Sold>,
        MessageWriter<wants::Eats>,
    ),
    (fence, table, mut fenced): (Res<wants::Fence>, Res<wants::Table>, MessageWriter<wants::Fenced>),
    mut out: Out,
) {
    let Some((Counter::Shop(i), id)) = desk.bought.clone() else { return };
    if id == goods::FITTING {
        dress.write(if SHOPS[i].kind == Kind::Barber { wants::Dress::Barber } else { wants::Dress::Clothes });
        return desk.shut(&mut menu, &mut pressed);
    }
    if id == goods::TO_CAR {
        desk.to_car = !desk.to_car;
        return;
    }
    if SHOPS[i].kind == Kind::Pawn
        && let Some(row) = fence.0.iter().find(|r| r.id == id)
    {
        if let Some((_, dialog)) = &mut desk.open {
            dialog.say(format!("{} · {}", row.label, row.price_text()));
        }
        fenced.write(wants::Fenced(id));
        return;
    }
    let to_car = desk.to_car && boot.near && SHOPS[i].kind == Kind::Guns;
    let Some(item) = goods::sold_at(SHOPS[i].kind).iter().find(|g| g.id == id) else { return };
    let Ok((me, body, mut health)) = player.single_mut() else { return };
    let Some((_, dialog)) = &mut desk.open else { return };
    let refused = if to_car {
        boot.room.refusal(item.gives)
    } else {
        goods::refusal(item.gives, &buyer(&health, &held, &parts, holdings.0.larder(end.0), pockets.0.full(), *table))
    };
    if let Some(why) = refused {
        dialog.say(why);
        return;
    }
    let free = end.0.treats(SHOPS[i].kind);
    if !free && !wallet.spend(item.price) {
        dialog.say(crate::dialog::NO_CASH);
        return;
    }
    let fight = match item.gives {
        goods::Gives::Weapon(id, n) | goods::Gives::Thrown(id, n) => Some((id, n, false)),
        goods::Gives::Rounds(id, n) => Some((id, n, true)),
        goods::Gives::Vest => Some(("vest", 0, false)),
        goods::Gives::Plates => Some(("plates", 0, false)),
        _ => None,
    };
    if let Some((what, rounds, loose)) = fight {
        sold.write(wants::Sold { what: what.into(), rounds, loose, to_car });
    }
    match item.gives {
        _ if to_car => {}
        goods::Gives::Groceries(n) => holdings.0.meals += n,
        // The list is shut below, and they eat it here.
        goods::Gives::Health(health) => {
            living.eat(living::Bite { good: item.id, health, pocket: false });
            eats.write(wants::Eats(item.id));
        }
        goods::Gives::Packed(_) => pockets.0.put(item.id),
        goods::Gives::Vest => health.armour = goods::FULL_VEST.max(health.armour),
        goods::Gives::Plates => health.armour = goods::FULL_PLATES,
        goods::Gives::Silencer => _ = give.write(GiveWeapon { who: me, weapon: "silencer".into(), rounds: 0 }),
        goods::Gives::Magazine => _ = give.write(GiveWeapon { who: me, weapon: "magazine".into(), rounds: 0 }),
        goods::Gives::Sight => _ = give.write(GiveWeapon { who: me, weapon: "sight".into(), rounds: 0 }),
        goods::Gives::Lamp => _ = give.write(GiveWeapon { who: me, weapon: "lamp".into(), rounds: 0 }),
        goods::Gives::Weapon(weapon, rounds) | goods::Gives::Rounds(weapon, rounds) | goods::Gives::Thrown(weapon, rounds) => {
            give.write(GiveWeapon { who: me, weapon: weapon.into(), rounds });
        }
    }
    // The shelf shows the full price; a friend's part comes back out of the till.
    let back = if free { 0 } else { item.price * rebate.0.clamp(0, 50) / 100 };
    wallet.cash += back;
    let paid = match (free, back) {
        (true, _) => "on the house".into(),
        (_, 0) => money::dollars(item.price),
        _ => format!("{}, and {} back for a friend", money::dollars(item.price), money::dollars(back)),
    };
    let place = if to_car { " · in the boot" } else { "" };
    dialog.say(format!("{} · {paid}{place}", item.name));
    out.play("till", body.at);
    if living.busy() {
        out.answer(format!("{} · {paid}", item.name), false);
        desk.shut(&mut menu, &mut pressed);
    }
}

/// Puts the open menu on the screen, with the prices and refusals of this moment.
pub(super) fn show(
    mut desk: ResMut<Desk>,
    mut menu: ResMut<Menu>,
    wallet: Res<Wallet>,
    shelf: Shelf,
    player: Query<Hero, With<Player>>,
    cars: Query<(&Body, &Vehicle, Option<&Mine>)>,
) {
    let to_car = desk.to_car;
    let Some((what, dialog)) = &mut desk.open else { return };
    let Ok((_, _, _, health, ..)) = player.single() else { return };
    let rows = match *what {
        Counter::Shop(i) => {
            let parked: Vec<Vec2> = cars.iter().map(|c| flat(c.0.at)).collect();
            shelf.rows(i, health, &parked, to_car)
        }
        Counter::Respray(car) => match cars.get(car) {
            Ok((_, v, mine)) => cars::lift_rows(&cars::on_the_lift(v, mine, &shelf.garaged, &shelf.wanted), &shelf.lift),
            Err(_) => return,
        },
        Counter::Sell(car) => match cars.get(car) {
            Ok((_, v, mine)) => {
                let owned = cars::papers(mine, &shelf.garaged);
                vec![cars::sale_row(&cars::offer(v, owned, shelf.holdings.0.fenced, &shelf.wanted), &shelf.lift)]
            }
            Err(_) => return,
        },
        Counter::Home(_) | Counter::Thing(..) | Counter::Roof => estate::door_rows(*what, &shelf.holdings.0, shelf.end.0),
        Counter::Slots { .. } | Counter::Safe(_) => return,
    };
    dialog.refresh(rows);
    draw(dialog, wallet.funds(), &mut menu);
}

/// What the player points at in a gun shop lies before them on the counter.
pub(super) fn lays_out(desk: Res<Desk>, town: Res<Town>, mut menu: ResMut<Menu>, mut looked: ResMut<wants::Looked>) {
    /// From where the customer stands to the middle of the counter.
    const AHEAD: f32 = 0.95;
    let now = match &desk.open {
        Some((Counter::Shop(i), dialog)) if SHOPS[*i].kind == Kind::Guns => {
            let shop = &SHOPS[*i];
            let good = dialog.rows().get(dialog.index()).and_then(|r| goods::sold_at(shop.kind).iter().find(|g| g.id == r.id));
            good.and_then(|g| match g.gives {
                goods::Gives::Weapon(weapon, _) | goods::Gives::Thrown(weapon, _) => {
                    let way = (shop.keeper - shop.counter).normalize_or(Vec2::Y);
                    let at = shop.counter + way * AHEAD;
                    let up = ground(&town, shop.counter) + shop.counter_height() + 0.05;
                    Some(wants::OnCounter { weapon, at: Vec3::new(at.x, up, at.y), yaw: way.y.atan2(-way.x) })
                }
                _ => None,
            })
        }
        _ => None,
    };
    if looked.0 != now {
        looked.0 = now;
    }
    // The list leaves room for it.
    if menu.owner == OWNER {
        menu.beside = now.is_some();
    }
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
