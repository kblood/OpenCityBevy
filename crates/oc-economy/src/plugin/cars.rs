//! Cars that are bought, sold, painted, kept and fetched back.

use super::*;
use crate::{
    dealer,
    garage::{self, Arriving, Door, GARAGES, Place},
    places::Visit,
    respray::Papers,
    shops::{self, Kind},
};
use std::collections::HashSet;

/// His own cars get a body this near, and lose it beyond the second.
const APPEARS: f32 = 140.0;
const VANISHES: f32 = 190.0;
const LOT_NEAR: f32 = 150.0;
const LOT_FAR: f32 = 220.0;
const RESTOCK: f32 = 80.0;
/// So far from a car he has sold he may turn his back and it is driven off the lot.
const SOLD_FAR: f32 = 12.0;
/// So many lost ones are remembered.
const WRECKS: usize = 3;
/// Who has a car from the moment the player opens its door.
const CORE: &str = "core";

/// The cars on the dealer's stands.
#[derive(Resource, Default)]
pub struct Lot {
    pub(super) stands: [Option<Entity>; 6],
}
#[derive(Resource, Default)]
pub struct Shutters {
    doors: [Door; GARAGES.len()],
    /// A car was driven in, and he has not left the garage since.
    stored: [bool; GARAGES.len()],
}
#[cfg(test)]
impl Shutters {
    pub fn open(&self, garage: usize) -> f32 {
        self.doors[garage].open
    }
}
#[derive(Resource, Default)]
pub struct Bays {
    respray: Visit,
    sell: Visit,
    garages: [Visit; GARAGES.len()],
}
/// Just asked for: its wear is still to be set.
#[derive(Component)]
pub(super) struct Fresh;

fn police_car(v: &Vehicle) -> bool {
    v.keeper == Keeper::Police || v.model.contains("police") || v.model.contains("patrol")
}
pub(super) fn on_the_lift(v: &Vehicle, mine: Option<&Mine>, garaged: &Garaged, wanted: &Wanted) -> respray::Car {
    let papers = if mine.and_then(|m| garaged.fleet.get(m.0)).is_some_and(|c| c.yours()) {
        Papers::Yours
    } else if police_car(v) || v.keeper == Keeper::Story || !registers(&v.model) {
        Papers::Never
    } else {
        Papers::For(respray::fee(dealer::list_price(&v.model)))
    };
    respray::Car { shape: v.shape, paint: v.paint, stars: wanted.stars, seen: wanted.seen, papers }
}
/// What a workshop has to offer for it.
pub(super) fn lift_rows(car: &respray::Car, lift: &wants::Lift) -> Vec<crate::dialog::Row> {
    let mut rows = respray::rows(car);
    if lift.tracked
        && let Some(r) = rows.iter_mut().find(|r| r.id == respray::REGISTER)
        && r.refusal.is_none()
    {
        r.refusal = Some("Take the tracker out first".into());
    }
    rows.extend(lift.rows.iter().cloned());
    rows
}
/// What the dealer says to it.
pub(super) fn sale_row(offer: &dealer::Offer, lift: &wants::Lift) -> crate::dialog::Row {
    let row = dealer::sale(offer);
    if lift.tracked && row.refusal.is_none() { row.refused(Some("Its tracker tells where it is")) } else { row }
}
/// Whether a private person can have papers for such a one.
fn registers(model: &str) -> bool {
    !["ambulance_van", "fire_engine", "city_bus"].contains(&model) && !dealer::BICYCLES.iter().any(|b| b.0 == model)
}
/// Whether he can prove that this car is his: one that he stole and kept in a garage has no papers.
pub fn papers(mine: Option<&Mine>, garaged: &Garaged) -> bool {
    mine.and_then(|m| garaged.fleet.get(m.0)).is_some_and(|c| !c.stolen)
}
pub fn offer<'a>(v: &'a Vehicle, owned: bool, today: u32, wanted: &Wanted) -> dealer::Offer<'a> {
    dealer::Offer { model: &v.model, shape: v.shape, owned, police: police_car(v), wanted: wanted.stars > 0, today }
}

/// Takes a car out of the world: it becomes ours, everybody gets out, then it goes.
pub(super) fn doom(commands: &mut Commands, release: &mut MessageWriter<Release>, car: Entity) {
    release.write(Release { entity: car, to: OWNER });
    commands.entity(car).remove::<(Mine, OnStand, Loose)>().try_insert(Doomed);
}

/// Watches the bay he has driven into: the respray shop, the dealer's, or a garage.
pub(super) fn bays(
    mut commands: Commands,
    (mut desk, mut menu, mut pressed, mut prompt): (ResMut<Desk>, ResMut<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    (mut visits, mut garaged, mut shutters): (ResMut<Bays>, ResMut<Garaged>, ResMut<Shutters>),
    (ferry, mut disk): (Res<Ferry>, ResMut<saving::Disk>),
    (clock, wanted, staff, holdings, lift): (Res<Clock>, Res<Wanted>, Res<keepers::Staff>, Res<Holdings>, Res<wants::Lift>),
    player: Query<Hero, With<Player>>,
    mut cars: Query<(Entity, &Body, &mut Vehicle, Option<&Mine>, Has<Sold>), (Without<Doomed>, OnRoad)>,
    mut out: Out,
) {
    let driving = player.single().ok().and_then(|p| p.4).filter(|s| s.seat == 0 && !ferry.busy()).and_then(|s| cars.get(s.car).ok());
    let Some((car, body, vehicle, mine, sold)) = driving else {
        *visits = Bays::default();
        return;
    };
    let (at, speed, dt) = (flat(body.at), flat(body.velocity).length(), clock.dt);
    let free = desk.open.is_none() && !desk.just_shut && menu.owner.is_empty() && pressed.focus == Focus::Game;

    let works = respray::at(at);
    let arrived = visits.respray.tick(works.is_some(), speed, dt);
    if let Some(works) = works.filter(|_| visits.respray.at_rest() && free) {
        let line = format!("E  {}", works.name);
        prompt.offer(counter::RANK, line.as_str());
        if arrived || pressed.takes(Action::Interact, &prompt, &line) {
            let rows = lift_rows(&on_the_lift(vehicle, mine, &garaged, &wanted), &lift);
            desk.show(Counter::Respray(car), Dialog::new(works.name, rows), &mut menu, &mut pressed);
            return;
        }
    }

    let arrived = visits.sell.tick(driven_in(&dealer::SELL_BAY, body), speed, dt);
    if visits.sell.at_rest() && free && !sold {
        let (i, shop) = SHOPS.iter().enumerate().find(|(_, s)| s.kind == Kind::Dealer).expect("there is a dealer");
        let here = staff.posts[i].keeper.is_some() && staff.posts[i].dead_since.is_none();
        if !shop.open(clock.hour) {
            prompt.offer(counter::RANK, format!("{} · Closed · opens {}", shop.name, shops::clock(shop.kind.hours().0)));
        } else if here {
            let line = format!("E  SELL · {}", shop.name);
            prompt.offer(counter::RANK, line.as_str());
            if arrived || pressed.takes(Action::Interact, &prompt, &line) {
                let rows = vec![sale_row(&offer(vehicle, papers(mine, &garaged), holdings.0.fenced, &wanted), &lift)];
                desk.show(Counter::Sell(car), Dialog::new(shop.name, rows), &mut menu, &mut pressed);
                return;
            }
        }
    }

    for (i, g) in GARAGES.iter().enumerate() {
        if !visits.garages[i].tick(g.driven_in(at), speed, dt) || !holdings.0.opens(g) {
            continue;
        }
        let id = mine.map(|m| m.0);
        // He has just sat down in a car that is kept here.
        let kept_here = |p: &Place| matches!(p, Place::Garage { id, .. } if id == g.id);
        if id.and_then(|id| garaged.fleet.get(id)).is_some_and(|c| kept_here(&c.place)) {
            continue;
        }
        let arriving =
            Arriving { id, police: police_car(vehicle), no_car: body.half.x < 0.6, shape: vehicle.shape, wanted: wanted.stars > 0 };
        let bay = garaged.fleet.free_bay(g, g.local(at).x, id);
        let in_the_way = |bay: u8| cars.iter().any(|(e, b, ..)| e != car && flat(b.at).distance(g.stored(bay).0) < 2.5);
        let no = garaged.fleet.refusal(g, &arriving).or(bay.is_some_and(in_the_way).then_some("Another car is in the way"));
        let (None, Some(bay)) = (no, bay) else {
            out.answer(format!("{} · {}", g.name, no.unwrap_or("This garage is full")), false);
            continue;
        };
        let place = Place::Garage { id: g.id.into(), bay };
        match id.and_then(|id| garaged.fleet.get_mut(id)) {
            Some(c) => (c.place, c.shape, c.paint) = (place, vehicle.shape, vehicle.paint),
            None => {
                let id = garaged.fleet.add(&vehicle.model, vehicle.paint, vehicle.shape, place);
                garaged.fleet.get_mut(id).expect("just added").stolen = true;
                garaged.out.insert(id);
                commands.entity(car).remove::<(OnStand, Loose)>().try_insert(Mine(id));
            }
        }
        // It stays as he has parked it, and he gets out and walks out himself. The door shuts behind him.
        shutters.stored[i] = true;
        disk.autosave();
        out.answer(format!("Stored · {}", g.name), true);
        if let Ok((_, _, mut vehicle, ..)) = cars.get_mut(car) {
            vehicle.keeper = Keeper::Player;
        }
        return;
    }
}

/// Carries out what was chosen at the respray shop, the dealer's and the tow lot.
pub(super) fn deal(
    mut commands: Commands,
    (mut desk, mut menu, mut pressed): (ResMut<Desk>, ResMut<Menu>, ResMut<Pressed>),
    (mut wallet, mut garaged, mut holdings): (ResMut<Wallet>, ResMut<Garaged>, ResMut<Holdings>),
    (mut staff, mut lot): (ResMut<keepers::Staff>, ResMut<Lot>),
    (mut disk, wanted, town, lift): (ResMut<saving::Disk>, Res<Wanted>, Res<Town>, Res<wants::Lift>),
    mut cars: Query<(&Body, &mut Vehicle, Option<&Mine>)>,
    (mut fix, mut clear): (MessageWriter<wants::Fix>, MessageWriter<wants::ClearWanted>),
    (mut release, mut get_out): (MessageWriter<Release>, MessageWriter<GetOut>),
    (mut tuning, mut registered, mut lift_sold): (
        MessageWriter<wants::Workshop>,
        MessageWriter<wants::Registered>,
        MessageWriter<wants::LiftSold>,
    ),
    mut out: Out,
) {
    let Some((what, id)) = desk.bought.clone() else { return };
    let Some((_, dialog)) = &mut desk.open else { return };
    let cash = wallet.funds();
    // The row as it is now, or the reason why not.
    let check = |rows: Vec<crate::dialog::Row>| match rows.into_iter().find(|r| r.id == id) {
        Some(row) => row.why(cash).map_or(Ok(row), Err),
        None => Err("Not any more".into()),
    };
    match what {
        Counter::Respray(car) => {
            let Ok((body, mut v, mine)) = cars.get_mut(car) else { return };
            let facts = on_the_lift(&v, mine, &garaged, &wanted);
            let name = respray::at(flat(body.at)).map_or(respray::NAME, |w| w.name);
            match check(lift_rows(&facts, &lift)) {
                Err(why) => dialog.say(why),
                Ok(row) if lift.rows.iter().any(|r| r.id == row.id) => {
                    if wallet.spend(row.price) {
                        dialog.say(format!("{} · {}", row.label, money::dollars(row.price)));
                        out.play("till", body.at);
                        lift_sold.write(wants::LiftSold { id: row.id, car });
                    }
                }
                Ok(row) if row.id == respray::TUNING => {
                    desk.shut(&mut menu, &mut pressed);
                    tuning.write(wants::Workshop { car, place: name });
                }
                Ok(row) if row.id == respray::REGISTER => {
                    if !wallet.spend(row.price) {
                        return;
                    }
                    let id = mine.map(|m| m.0).unwrap_or_else(|| {
                        let id = garaged.fleet.add(&v.model, v.paint, v.shape, Place::Street { at: body.at, yaw: body.yaw });
                        garaged.out.insert(id);
                        commands.entity(car).try_insert(Mine(id));
                        id
                    });
                    if let Some(c) = garaged.fleet.get_mut(id) {
                        (c.stolen, c.registered) = (true, true);
                    }
                    v.keeper = Keeper::Player;
                    registered.write(wants::Registered(car));
                    out.answer(format!("REGISTERED · The {} is yours", dealer::name_of(&v.model)), true);
                    out.play("till", body.at);
                    desk.shut(&mut menu, &mut pressed);
                    disk.autosave();
                }
                Ok(row) if wallet.spend(row.price) => {
                    let paint = respray::PAINTS.iter().find(|p| p.0 == row.id).map(|p| p.1);
                    (v.shape, v.on_fire, v.paint) = (1.0, false, paint.unwrap_or(v.paint));
                    fix.write(wants::Fix { car, paint });
                    let lost = paint.is_some() && respray::loses_police(&facts);
                    if lost {
                        clear.write(wants::ClearWanted);
                    }
                    let text = match (paint, lost) {
                        (_, true) => "RESPRAYED · Police lost you".into(),
                        (Some(_), _) => format!("RESPRAYED · {name}"),
                        (None, _) => format!("REPAIRED · {name}"),
                    };
                    out.answer(text, true);
                    out.play(if paint.is_some() { "spray" } else { "wrench" }, body.at);
                    desk.shut(&mut menu, &mut pressed);
                }
                Ok(_) => {}
            }
        }
        Counter::Sell(car) => {
            let Ok((body, v, mine)) = cars.get(car) else { return };
            let owned = papers(mine, &garaged);
            match check(vec![sale_row(&offer(v, owned, holdings.0.fenced, &wanted), &lift)]) {
                Err(why) => dialog.say(why),
                Ok(row) => {
                    wallet.cash = money::pay(wallet.cash, row.price);
                    holdings.0.fenced += u32::from(!owned);
                    if let Some(Mine(id)) = mine {
                        garaged.fleet.remove(*id);
                        garaged.out.remove(id);
                        disk.autosave();
                    }
                    // Everybody gets out by the doors. The car stays where it is until he looks elsewhere.
                    release.write(Release { entity: car, to: OWNER });
                    commands.entity(car).remove::<(Mine, OnStand)>().try_insert((Loose, Sold));
                    for who in v.seats.iter().flatten() {
                        get_out.write(GetOut { who: *who, dive: false });
                    }
                    out.answer(format!("SOLD · {} · +{}", dealer::name_of(&v.model), money::dollars(row.price)), true);
                    out.play("till", body.at);
                    desk.shut(&mut menu, &mut pressed);
                }
            }
        }
        Counter::Shop(i) if SHOPS[i].kind == Kind::Dealer => {
            let standing: Vec<Vec2> = cars.iter().map(|c| flat(c.0.at)).collect();
            let row = match check(dealer::list(&staff.sold, &staff.gone, &standing, wanted.stars > 0)) {
                Ok(row) => row,
                Err(why) => return dialog.say(why),
            };
            if let Some((model, paint)) = dealer::ordered(&row.id) {
                if wallet.spend(row.price) {
                    let (yard, body) = (dealer::DELIVERY, grounded(&town, dealer::DELIVERY.at));
                    // The fleet gives it a body this very frame.
                    garaged.fleet.add(model, paint, 1.0, Place::Street { at: body, yaw: yard.yaw });
                    dialog.say(format!("Your {} stands in the yard", dealer::name_of(model)));
                    out.play("till", body);
                    disk.autosave();
                }
                return;
            }
            let Some(n) = dealer::STANDS.iter().position(|s| s.0 == row.id) else { return };
            let Some((car, (body, mut v, _))) = lot.stands[n].and_then(|e| Some((e, cars.get_mut(e).ok()?))) else {
                return dialog.say("Not on its stand yet");
            };
            if wallet.spend(row.price) {
                hand_over((car, n), body, &mut v, &mut garaged, (&mut *lot, &mut *staff), &mut commands);
                dialog.say(format!("The {} on stand {} is yours", dealer::name_of(&v.model), n + 1));
                out.play("till", body.at);
                disk.autosave();
            }
        }
        Counter::Shop(i) if SHOPS[i].kind == Kind::TowLot => {
            let parked: Vec<Vec2> = cars.iter().map(|c| flat(c.0.at)).collect();
            let opens = |g: &garage::Garage| holdings.0.opens(g);
            let row = match check(garage::tow_rows(&garaged.fleet, counter::spot_free(&parked), opens, dealer::name_of)) {
                Ok(row) => row,
                Err(why) => return dialog.say(why),
            };
            let Some((how, n)) = row.id.split_once('/').and_then(|(how, n)| Some((how, n.parse::<u32>().ok()?))) else { return };
            let to = GARAGES.iter().filter(|g| opens(g)).find_map(|g| Some((g, garaged.fleet.free_bay(g, 0.0, None)?)));
            let (place, text) = match to {
                _ if how == "here" => {
                    let spot = garage::TOW_SPOT;
                    (Place::Street { at: grounded(&town, spot.at), yaw: spot.yaw }, "It stands outside".to_string())
                }
                Some((g, bay)) => (Place::Garage { id: g.id.into(), bay }, format!("Delivered to {}", g.name)),
                None => return,
            };
            if let Some(car) = garaged.fleet.get_mut(n)
                && wallet.spend(row.price)
            {
                car.place = place;
                dialog.say(text);
                disk.autosave();
            }
        }
        _ => {}
    }
}

/// The car on stand `n` is paid for: from now on it is his, with all that it has been through.
pub(super) fn hand_over(
    (car, n): (Entity, usize),
    body: &Body,
    v: &mut Vehicle,
    garaged: &mut Garaged,
    (lot, staff): (&mut Lot, &mut keepers::Staff),
    commands: &mut Commands,
) {
    let id = garaged.fleet.add(&v.model, v.paint, v.shape, Place::Street { at: body.at, yaw: body.yaw });
    garaged.fleet.get_mut(id).expect("just added").bent = dealer::past(n, staff.gone[n]).bent;
    garaged.out.insert(id);
    v.keeper = Keeper::Player;
    commands.entity(car).remove::<(OnStand, trial::Trial)>().try_insert(Mine(id));
    (lot.stands[n], staff.sold[n]) = (None, true);
}

/// A workshop has had it: its frame is straight again.
pub(super) fn straight(
    mut commands: Commands,
    mut fixed: MessageReader<wants::Fix>,
    cars: Query<Option<&Mine>, With<wants::Bent>>,
    mut garaged: ResMut<Garaged>,
) {
    for f in fixed.read() {
        let Ok(mine) = cars.get(f.car) else { continue };
        commands.entity(f.car).try_remove::<wants::Bent>();
        if let Some(car) = mine.and_then(|m| garaged.fleet.get_mut(m.0)) {
            car.bent = 0.0;
        }
    }
}

/// A new one on a stand is as used as its card says.
pub(super) fn wear(mut commands: Commands, staff: Res<keepers::Staff>, mut cars: Query<(Entity, &OnStand, &mut Vehicle), With<Fresh>>) {
    for (car, &OnStand(n), mut v) in &mut cars {
        let past = dealer::past(n, staff.gone[n]);
        v.shape = past.shape;
        let mut car = commands.entity(car);
        car.try_remove::<Fresh>();
        if past.bent != 0.0 {
            car.try_insert(wants::Bent(past.bent));
        }
    }
}

type Known =
    (Entity, &'static Body, &'static mut Vehicle, Option<&'static Mine>, Option<&'static Owner>, Option<&'static Motion>, Has<Fresh>);

/// Keeps the list of his cars and their bodies in step.
pub(super) fn fleet(
    mut commands: Commands,
    mut garaged: ResMut<Garaged>,
    (town, wanted, mut blips): (Res<Town>, Res<Wanted>, ResMut<Blips>),
    player: Query<(Entity, &Body), With<Player>>,
    mut cars: Query<Known>,
    all: Query<&Mine>,
    (mut got_in, mut got_out): (MessageReader<GotIn>, MessageReader<GotOut>),
    (mut make, mut release): (MessageWriter<MakeCar>, MessageWriter<Release>),
    mut left_wanted: Local<HashSet<u32>>,
    cleared: Option<Res<oc_contract::Cleared>>,
    mut out: Out,
) {
    let Ok((hero, me)) = player.single() else { return };
    let me = flat(me.at);
    let Garaged { fleet, out: bodies, brought, wrecks } = &mut *garaged;
    for e in got_in.read() {
        if let Ok(Mine(id)) = all.get(e.car) {
            left_wanted.remove(id);
            if e.who == hero {
                brought.remove(id);
            }
        }
    }
    for e in got_out.read().filter(|e| e.who == hero && wanted.stars > 0) {
        if let Ok(Mine(id)) = all.get(e.car) {
            left_wanted.insert(*id);
        }
    }

    // A body that went without us was taken away by somebody else.
    let there: HashSet<u32> = all.iter().map(|m| m.0).collect();
    bodies.retain(|id| {
        if there.contains(id) {
            return true;
        }
        if let Some(car) = fleet.get_mut(*id) {
            car.place = Place::Towed;
            out.note(format!("Your {} was towed", dealer::name_of(&car.model)), false);
        }
        false
    });

    let mut standing = Vec::new();
    for (entity, body, mut v, mine, owner, motion, fresh) in &mut cars {
        let at = flat(body.at);
        standing.push(at);
        let Some(&Mine(id)) = mine else { continue };
        let Some(car) = fleet.get_mut(id) else {
            commands.entity(entity).remove::<Mine>().try_insert(Loose);
            continue;
        };
        if fresh {
            (v.shape, v.paint) = (car.shape, car.paint);
            commands.entity(entity).remove::<Fresh>();
            if car.bent != 0.0 {
                commands.entity(entity).try_insert(wants::Bent(car.bent));
            }
        }
        (car.shape, car.paint) = (v.shape.clamp(0.0, 1.0), v.paint);
        let still_kept = matches!(&car.place, Place::Garage { id, .. } if garage::find(id).is_some_and(|g| g.within(at)));
        if !still_kept {
            car.place = Place::Street { at: body.at, yaw: body.yaw };
        }
        if v.shape <= 0.0 {
            let name = dealer::name_of(&v.model);
            out.note(format!("Your {name} is wrecked"), false);
            if wrecks.len() == WRECKS {
                wrecks.remove(0);
            }
            wrecks.push(name);
            brought.remove(&id);
            fleet.remove(id);
            bodies.remove(&id);
            commands.entity(entity).remove::<Mine>().try_insert(Loose);
            continue;
        }
        let empty = v.seats.iter().all(Option::is_none);
        // Core has had it since he took the wheel, and would clear it away like any car that was left. Not while it still rolls:
        // only core's own cars brake without a driver.
        if empty && motion == Some(&Motion::Still) && owner.is_some_and(|o| o.0 == CORE) {
            release.write(Release { entity, to: OWNER });
        }
        if at.distance(me) > VANISHES && empty && owner.is_some_and(|o| o.0 == OWNER) {
            let roads = town.city.tiles.iter().flat_map(|t| &t.roads).map(|r| (Vec2::new(r.x0, r.z0), Vec2::new(r.x1, r.z1)));
            let kerbs = town.city.parking.iter().map(|p| (Vec2::from(p.from), Vec2::from(p.to)));
            let left = left_wanted.remove(&id);
            let held = |p: Vec2| cleared.as_deref().is_some_and(|c| c.holds(p));
            let towed = !brought.contains(&id) && (left || garage::left_in_lane(at, roads, kerbs, held));
            if !still_kept && towed {
                car.place = Place::Towed;
                out.note(format!("Your {} was towed", dealer::name_of(&car.model)), false);
            }
            bodies.remove(&id);
            commands.entity(entity).despawn();
        }
    }

    for car in &fleet.cars {
        let key = format!("{OWNER}/car/{}", car.id);
        let Some((at, yaw)) = car.stands() else {
            blips.0.remove(&key);
            continue;
        };
        blips.0.insert(key, Blip { at: Vec3::new(at.x, 0.0, at.y), icon: BlipIcon::Car, far: false });
        if bodies.contains(&car.id) || at.distance(me) > APPEARS || standing.iter().any(|p| p.distance(at) < 2.5) {
            continue;
        }
        let entity = commands.spawn((Mine(car.id), Fresh)).id();
        let (model, paint, at) = (car.model.clone(), car.paint, grounded(&town, at));
        make.write(MakeCar { entity, owner: OWNER, model, paint, keeper: Keeper::Player, at, yaw, motion: Motion::Still });
        bodies.insert(car.id);
    }
    // Marks of cars that are gone for good.
    let prefix = format!("{OWNER}/car/");
    blips.0.retain(|k, _| k.strip_prefix(&prefix).is_none_or(|n| n.parse().is_ok_and(|n| fleet.get(n).is_some())));
}

/// Somebody brings him one of his cars, or it is set down for him. Its body is made there, or moved if it has one.
pub(super) fn fetch(
    mut commands: Commands,
    mut garaged: ResMut<Garaged>,
    mut asked: MessageReader<wants::FetchCar>,
    mut cars: Query<(Entity, &Mine, &Vehicle, &mut Motion)>,
    (mut make, mut release, mut teleport): (MessageWriter<MakeCar>, MessageWriter<Release>, MessageWriter<Teleport>),
    mut fetched: MessageWriter<wants::CarFetched>,
) {
    for &wants::FetchCar { id, at, yaw, to } in asked.read() {
        let Garaged { fleet, out: bodies, brought, .. } = &mut *garaged;
        // In the world, but not ready, or not alone: then it stays where it is.
        let body = cars.iter_mut().find(|c| c.1.0 == id && c.2.shape > 0.0 && c.2.seats.iter().all(Option::is_none));
        let car = fleet.get_mut(id).filter(|c| c.place != Place::Towed && (body.is_some() || !bodies.contains(&id)));
        let Some(car) = car else {
            fetched.write(wants::CarFetched { id, body: None });
            continue;
        };
        // Whoever drives it needs it awake.
        let how = if to.is_some() { Motion::Free } else { Motion::Still };
        let entity = if let Some((entity, _, _, mut motion)) = body {
            teleport.write(Teleport { who: entity, at, yaw });
            *motion = how;
            release.write(Release { entity, to: to.unwrap_or(OWNER) });
            entity
        } else {
            let entity = commands.spawn((Mine(id), Fresh)).id();
            let (model, paint, owner) = (car.model.clone(), car.paint, to.unwrap_or(OWNER));
            make.write(MakeCar { entity, owner, model, paint, keeper: Keeper::Player, at, yaw, motion: how });
            entity
        };
        car.place = Place::Street { at, yaw };
        bodies.insert(id);
        brought.insert(id);
        fetched.write(wants::CarFetched { id, body: Some(entity) });
    }
}

/// The cars on the dealer's stands, and old cars of ours that nobody needs.
pub(super) fn lot(
    mut commands: Commands,
    (mut lot, mut staff, garaged, town, view): (ResMut<Lot>, ResMut<keepers::Staff>, Res<Garaged>, Res<Town>, Res<View>),
    (player, turf): (Query<&Body, With<Player>>, Option<Res<Turf>>),
    cars: Query<(Entity, &Body, &Vehicle, &Owner, (Has<Loose>, Has<Spared>), Has<Sold>)>,
    mut make: MessageWriter<MakeCar>,
) {
    let Ok(me) = player.single() else { return };
    let me = flat(me.at);
    let idle = |v: &Vehicle, o: &Owner| o.0 == OWNER && v.seats.iter().all(Option::is_none);
    let friend = |at: Vec2| Turf::friend_within(turf.as_deref(), at, LOT_FAR);
    for (entity, body, v, owner, (loose, kept), sold) in &cars {
        let (at, away) = (flat(body.at), flat(body.at).distance(me));
        let driven_off = sold && away > SOLD_FAR && keepers::unseen(&view, at);
        if loose && !kept && idle(v, owner) && (away > LOT_FAR || driven_off) && !friend(at) {
            commands.entity(entity).despawn();
        }
    }
    let away = dealer::stand(2).0.distance(me);
    for (i, &(model, _, _, paint)) in dealer::STANDS.iter().enumerate() {
        if let Some(entity) = lot.stands[i] {
            if commands.get_entity(entity).is_err() {
                (lot.stands[i], staff.sold[i]) = (None, true);
            } else if away > LOT_FAR && !friend(dealer::stand(i).0) && cars.get(entity).is_ok_and(|(_, _, v, o, ..)| idle(v, o)) {
                commands.entity(entity).despawn();
                lot.stands[i] = None;
            }
            continue;
        }
        let (at, yaw) = dealer::stand(i);
        let near = |p: Vec2| p.distance(at) < 2.5;
        let taken = cars.iter().any(|c| near(flat(c.1.at))) || garaged.fleet.cars.iter().filter_map(|c| c.stands()).any(|(p, _)| near(p));
        if staff.sold[i] && away >= RESTOCK && !taken {
            staff.sold[i] = false;
            staff.gone[i] += 1;
        }
        if staff.sold[i] || taken || away > LOT_NEAR {
            continue;
        }
        let entity = commands.spawn((OnStand(i), Fresh)).id();
        let (model, at) = (model.to_string(), grounded(&town, at));
        make.write(MakeCar { entity, owner: OWNER, model, paint, keeper: Keeper::Civilian, at, yaw, motion: Motion::Still });
        lot.stands[i] = Some(entity);
    }
}

/// Marks those that are his by right.
pub(super) fn yours(
    mut commands: Commands,
    garaged: Res<Garaged>,
    cars: Query<(Entity, Option<&Mine>, Has<Yours>), Or<(With<Mine>, With<Yours>)>>,
) {
    for (car, mine, had) in &cars {
        let now = mine.and_then(|m| garaged.fleet.get(m.0)).is_some_and(|c| c.yours());
        if now && !had {
            commands.entity(car).try_insert(Yours);
        } else if had && !now {
            commands.entity(car).try_remove::<Yours>();
        }
    }
}

/// Somebody got into a car on a stand without paying.
pub(super) fn taken(
    mut commands: Commands,
    mut got_in: MessageReader<GotIn>,
    stands: Query<&OnStand, Without<trial::Trial>>,
    mut lot: ResMut<Lot>,
    mut staff: ResMut<keepers::Staff>,
) {
    for e in got_in.read() {
        if let Ok(&OnStand(i)) = stands.get(e.car) {
            (lot.stands[i], staff.sold[i]) = (None, true);
            commands.entity(e.car).remove::<OnStand>().try_insert(Loose);
        }
    }
}

pub(super) fn shutters(
    mut shutters: ResMut<Shutters>,
    (clock, town, holdings): (Res<Clock>, Res<Town>, Res<Holdings>),
    player: Query<(&Body, Has<Seated>), With<Player>>,
    cars: Query<&Body, With<Vehicle>>,
    mut blocks: MessageWriter<wants::Blocks>,
    mut out: Out,
) {
    let Ok((me, seated)) = player.single() else { return };
    let me = flat(me.at);
    let Shutters { doors, stored } = &mut *shutters;
    for ((g, door), stored) in GARAGES.iter().zip(doors).zip(stored) {
        if *stored && !g.within(me) && !g.in_doorway(me) {
            *stored = false;
            if !seated {
                door.hold_shut();
            }
        }
        // One that is not his stays shut.
        let away = if holdings.0.opens(g) { g.door.distance(me) } else { f32::INFINITY };
        if away > 60.0 && door.open == 0.0 {
            continue;
        }
        let blocked = cars.iter().map(|b| flat(b.at)).chain([me]).any(|p| g.in_doorway(p));
        let was_shut = door.open == 0.0;
        if door.tick(away, blocked, clock.dt) {
            let ground = ground(&town, g.point(0.0, 1.0));
            if was_shut {
                out.play("garage-door", Vec3::new(g.door.x, ground, g.door.y));
            }
            blocks.write(wants::Blocks { key: format!("{OWNER}/shutter/{}", g.id), blocks: buildings::shutter(g, ground, door.open) });
        }
    }
}

/// Lets people out of a car that is to go, puts the player where he belongs, and removes the car.
pub(super) fn leave(
    mut commands: Commands,
    mut ferry: ResMut<Ferry>,
    player: Query<(Entity, Has<Seated>), With<Player>>,
    doomed: Query<(Entity, &Owner, &Vehicle), With<Doomed>>,
    fresh: Query<&Vehicle, Added<Doomed>>,
    mut get_out: MessageWriter<GetOut>,
    mut teleport: MessageWriter<Teleport>,
) {
    let Ok((hero, seated)) = player.single() else { return };
    for who in fresh.iter().flat_map(|v| v.seats.iter().flatten()).filter(|w| **w != hero) {
        get_out.write(GetOut { who: *who, dive: false });
    }
    if let Some((at, yaw)) = ferry.to {
        // The door does not open in a car that drives fast, or with a wall on both sides. Then he is taken out as he sits.
        if !seated || ferry.asked.is_some_and(|frames| frames >= 5) {
            teleport.write(Teleport { who: hero, at, yaw });
            ferry.to = None;
        } else if let Some(frames) = &mut ferry.asked {
            *frames += 1;
        } else {
            get_out.write(GetOut { who: hero, dive: false });
            ferry.asked = Some(0);
        }
    }
    for (entity, owner, v) in &doomed {
        if owner.0 == OWNER && v.seats.iter().all(Option::is_none) {
            commands.entity(entity).despawn();
        }
    }
}
