use crate::{
    buildings::{self, Block},
    craft,
    dealer::{self, Offer},
    dialog::{Answer, Dialog, NO_CASH, Row},
    estate::{self, BUSINESSES, End, Estate, HOMES, Home},
    garage::{self, Arriving, Door, Fleet, GARAGES, OwnedCar, Place},
    goods::{self, Buyer, Gives},
    house::{self, HOUSES},
    money,
    parking::{self, District, Kind as SlotKind, SLOTS},
    places::{Visit, district, flat},
    respray,
    robbery::{Event, Sees, State, Stickup, Temper, temper},
    save::{Bad, Hero, SCHEMA, SaveFile, Store, Turn, VERSION, Writing, save_refusal},
    shops::{Kind, SHOPS, is_open},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind as Solid, Obb, World};
use std::{collections::HashSet, f32::consts::PI, fs};

#[test]
fn cash_never_goes_below_zero() {
    assert_eq!(money::pay(50, -75), 0);
    assert_eq!(money::pay(money::MOST, i64::MAX), money::MOST);
    assert_eq!(money::pay(10, i64::MIN), 0);
    assert_eq!([0, 999, 1000, 1_234_567].map(money::dollars), ["$0", "$999", "$1,000", "$1,234,567"]);
}

#[test]
fn a_purchase_needs_two_presses_of_its_own() {
    let rows = |price| vec![Row::new("a", "Apple", price), Row::new("b", "Bread", 3).refused(Some("Sold out"))];
    let mut d = Dialog::new("Shop", rows(5));
    assert_eq!(d.accept(4), Answer::Refused);
    assert_eq!(d.note(), NO_CASH);
    assert_eq!([d.accept(9), d.accept(9), d.accept(9)], [Answer::Confirm, Answer::Buy("a".into()), Answer::Confirm]);
    assert_eq!(d.note(), "Apple for $5? Press again");
    assert_eq!((d.step(1), d.step(-1), d.accept(9)), (Answer::Moved, Answer::Moved, Answer::Confirm), "moving is a no");
    // The price changes under his finger: it asks again.
    d.refresh(rows(6));
    assert_eq!(d.accept(9), Answer::Confirm);
    // The cash goes before the second press.
    assert_eq!(d.accept(2), Answer::Refused);
    d.step(1);
    assert_eq!((d.accept(9), d.note().as_str()), (Answer::Refused, "Sold out"));
    d.step(1);
    assert_eq!(d.accept(0), Answer::Closed, "the last row leaves");
    d.step(1);
    assert_eq!((d.index(), d.accept(9), d.back(), d.back()), (0, Answer::Confirm, Answer::Moved, Answer::Closed));
    // Money for him is not asked about.
    let mut d = Dialog::new("Till", vec![Row { payout: true, ..Row::new("till", "Collect", 50) }.easy()]);
    assert_eq!(d.accept(0), Answer::Buy("till".into()));
}

#[test]
fn shops_keep_their_hours() {
    for (hour, hours, open) in [
        (6.9, (7.0, 23.0), false),
        (7.0, (7.0, 23.0), true),
        (23.0, (7.0, 23.0), false),
        (23.9, (11.0, 24.0), true),
        (1.0, (18.0, 2.0), true),
        (12.0, (18.0, 2.0), false),
        (3.0, (0.0, 24.0), true),
        (3.0, (9.0, 9.0), true),
    ] {
        assert_eq!(is_open(hour, hours), open, "{hour} {hours:?}");
    }
}

#[test]
fn goods_cost_what_they_did_and_are_refused_when_useless() {
    let price = |kind, id: &str| goods::sold_at(kind).iter().find(|g| g.id == id).map(|g| g.price);
    assert_eq!(price(Kind::Market, "first_aid"), Some(25));
    assert_eq!(price(Kind::Market, "vest"), Some(60));
    assert_eq!([price(Kind::Guns, "pistol"), price(Kind::Guns, "shotgun"), price(Kind::Guns, "rifle")], [Some(95), Some(260), Some(420)]);
    assert!([Kind::Clothes, Kind::Barber].into_iter().all(|k| goods::rows(k, &Buyer::default(), false)[0].id == goods::FITTING));
    let fit = Buyer { health: 100.0, full: 100.0, armour: 100.0, holds: "pistol".into(), ..Buyer::default() };
    let hurt = Buyer { health: 40.0, armour: 0.0, holds: String::new(), ..fit.clone() };
    for gives in [Gives::Health(5.0), Gives::Vest, Gives::Rounds("rifle", 30)] {
        assert!(goods::refusal(gives, &fit).is_some(), "{gives:?}");
    }
    for gives in [Gives::Health(5.0), Gives::Vest, Gives::Weapon("bat", 0)] {
        assert_eq!(goods::refusal(gives, &hurt), None, "{gives:?}");
    }
}

#[test]
fn the_gun_shop_sells_parts_for_what_is_carried() {
    let ids = |b: &Buyer| goods::rows(Kind::Guns, b, false).into_iter().filter(|r| r.refusal.is_none()).map(|r| r.id).collect::<Vec<_>>();
    let mut b = Buyer { health: 100.0, full: 100.0, armour: 40.0, holds: "marksman".into(), ..Buyer::default() };
    let had = ids(&b);
    assert!(had.contains(&"plates".into()) && had.contains(&"marksman-rounds".into()) && had.contains(&"grenade".into()));
    assert!(!had.contains(&"vest".into()) && !had.contains(&"silencer".into()) && !had.contains(&"magazine".into()));
    b.fits = goods::Fits { silencer: Some("Heron Longsight"), magazine: None, ..goods::Fits::default() };
    b.fits.room[0] = Some(("grenade", 0));
    let has = ids(&b);
    assert!(has.contains(&"silencer".into()) && !has.contains(&"grenade".into()) && has.contains(&"smoke".into()));
    // A lamp for one gun, a sight for none.
    b.fits.lamp = Some("Kestrel Service");
    let rows = goods::rows(Kind::Guns, &b, false);
    let row = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
    assert!(row("lamp").refusal.is_none() && row("lamp").note.contains("Kestrel Service") && row("sight").refusal.is_some());
    // Only the rounds of the gun in hand are on the shelf; with bare hands all of them, each with its reason.
    let rounds = |b: &Buyer| goods::rows(Kind::Guns, b, false).iter().filter(|r| r.id.ends_with("-rounds")).count();
    assert_eq!((rounds(&b), rounds(&Buyer { holds: String::new(), ..b.clone() })), (1, 10));
    // Every id is there once, and the launcher is a large piece of the story's money.
    let all: Vec<&str> = goods::sold_at(Kind::Guns).iter().map(|g| g.id).collect();
    assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
    let dear = goods::sold_at(Kind::Guns).iter().max_by_key(|g| g.price).unwrap();
    assert_eq!((dear.id, (4_000..6_000).contains(&dear.price)), ("launcher", true));
}

fn keeper(wanted: Temper) -> u32 {
    (0..10_000).find(|s| temper(*s) == wanted).unwrap()
}
/// Runs a robbery and returns what happened, with the time.
fn robbery(s: &mut Stickup, seed: u32, seconds: f32, sees: Sees) -> Vec<(f32, Event)> {
    let till = Kind::Market.till();
    (0..(seconds / sees.dt) as i32).flat_map(|i| s.tick(sees, till, seed).into_iter().map(move |e| (i as f32 * sees.dt, e))).collect()
}
const AT_COUNTER: Sees = Sees { aimed: true, distance: 1.0, alive: true, grab: false, hushed: false, kept: false, dt: 0.05 };
/// With somebody else's gun on them they phone only once that is gone too.
#[test]
fn a_keeper_who_is_covered_waits_with_the_call() {
    let (mut s, seed) = (Stickup::default(), keeper(Temper::Meek));
    robbery(&mut s, seed, 8.0, AT_COUNTER);
    assert!(robbery(&mut s, seed, 90.0, Sees { kept: true, ..GONE }).is_empty());
    assert!(robbery(&mut s, seed, 12.0, GONE).iter().any(|e| e.1 == Event::Call));
    // And nobody reaches for a shotgun between two guns.
    let events = robbery(&mut Stickup::default(), keeper(Temper::Bold), 8.0, Sees { kept: true, ..AT_COUNTER });
    assert!(events.iter().all(|e| !matches!(e.1, Event::Draws)));
}
const GONE: Sees = Sees { aimed: false, distance: 30.0, ..AT_COUNTER };

#[test]
fn a_meek_keeper_pays_once_and_phones_when_the_robber_has_gone() {
    let (mut s, seed) = (Stickup::default(), keeper(Temper::Meek));
    assert!(robbery(&mut s, seed, 0.3, AT_COUNTER).is_empty(), "a glance is no robbery");
    let events = robbery(&mut s, seed, 20.0, AT_COUNTER);
    let [(_, Event::Started), (paid_at, Event::Paid(cash))] = events[..] else { panic!("{events:?}") };
    assert!((4.9..5.6).contains(&paid_at) && (55..=240).contains(&cash));
    let calls = robbery(&mut s, seed, 15.0, GONE);
    let [(at, Event::Call)] = calls[..] else { panic!("{calls:?}") };
    assert!((3.9..9.1).contains(&at));
    // The keeper gets over it in a minute, but the till fills slowly: at once there is next to nothing, later all of it.
    robbery(&mut s, seed, 60.0, GONE);
    assert_eq!(s.state, State::Calm);
    let paid = |events: Vec<(f32, Event)>| events.iter().find_map(|e| if let Event::Paid(c) = e.1 { Some(c) } else { None });
    let little = paid(robbery(&mut s, seed, 10.0, AT_COUNTER)).unwrap();
    assert!(little > 0 && little * 8 < cash, "{little} of {cash}");
    s.wait(1600.0, Kind::Market.till());
    assert_eq!(paid(robbery(&mut s, seed, 10.0, AT_COUNTER)), Some(cash));
}

#[test]
fn a_rushed_bag_holds_less_and_running_off_pays_nothing() {
    let seed = keeper(Temper::Meek);
    let paid = |events: Vec<(f32, Event)>| events.iter().find_map(|e| if let Event::Paid(c) = e.1 { Some(c) } else { None });
    let (mut full, mut rushed, mut ran) = (Stickup::default(), Stickup::default(), Stickup::default());
    let all = paid(robbery(&mut full, seed, 10.0, AT_COUNTER)).unwrap();
    robbery(&mut rushed, seed, 2.0, AT_COUNTER);
    let some = paid(robbery(&mut rushed, seed, 1.0, Sees { grab: true, ..AT_COUNTER })).unwrap();
    assert!(some > 0 && some * 2 < all, "{some} of {all}");
    robbery(&mut ran, seed, 2.0, AT_COUNTER);
    assert_eq!(paid(robbery(&mut ran, seed, 2.0, GONE)), None);
    assert_eq!(paid(robbery(&mut ran, seed, 10.0, AT_COUNTER)), None, "and the till stays shut for a while");
}

#[test]
fn some_keepers_ring_and_some_shoot_and_the_dead_do_neither() {
    let events = robbery(&mut Stickup::default(), keeper(Temper::Sly), 4.5, AT_COUNTER);
    assert!(events.iter().any(|e| e.1 == Event::Call));
    let bold = keeper(Temper::Bold);
    let events = robbery(&mut Stickup::default(), bold, 8.0, AT_COUNTER);
    assert!(events.iter().any(|e| e.1 == Event::Draws) && events.iter().filter(|e| e.1 == Event::Shoots).count() >= 3);
    assert!(!events.iter().any(|e| matches!(e.1, Event::Paid(_))));
    let mut s = Stickup::default();
    robbery(&mut s, bold, 4.0, AT_COUNTER);
    let events = robbery(&mut s, bold, 30.0, Sees { alive: false, grab: true, ..AT_COUNTER });
    assert!(matches!(events[..], [(_, Event::Paid(_))]), "{events:?}");
}

#[test]
fn the_dealer_pays_a_share_and_half_without_papers() {
    let car = Offer { model: "linden_saloon", shape: 1.0, owned: true, police: false, wanted: false, today: 0 };
    assert_eq!(dealer::worth(&car), 380);
    assert_eq!(dealer::worth(&Offer { owned: false, ..car.clone() }), 190);
    assert_eq!(dealer::worth(&Offer { shape: 0.01, ..car.clone() }), 55);
    assert_eq!(dealer::worth(&Offer { shape: 0.0, owned: false, model: "nobody_knows", ..car.clone() }), 15);
    // No circle of buying and selling earns anything.
    assert!(dealer::STANDS.iter().all(|s| dealer::worth(&Offer { model: s.0, ..car.clone() }) < s.2));
    assert!(dealer::STANDS.is_sorted_by_key(|s| s.2));
    let refusal = |o: Offer| dealer::sale(&o).refusal;
    assert_eq!(refusal(car.clone()), None);
    assert_eq!(refusal(Offer { police: true, wanted: true, ..car.clone() }).unwrap(), "Not touching a police car");
    assert_eq!(refusal(Offer { shape: 0.0, ..car.clone() }).unwrap(), "Scrap, not a sale");
    assert_eq!(refusal(Offer { wanted: true, ..car.clone() }).unwrap(), "Not while the police want you");
    // The fourth stolen car of a day is hardly worth the drive, and there is no fifth. His own always sells.
    let stolen = |today| Offer { owned: false, today, ..car.clone() };
    assert_eq!([0, 1, 2, 3].map(|n| dealer::worth(&stolen(n))), [190, 140, 95, 45]);
    assert_eq!(refusal(stolen(4)).unwrap(), "No more without papers today");
    assert_eq!((refusal(Offer { today: 9, ..car.clone() }), dealer::worth(&Offer { today: 9, ..car.clone() })), (None, 380));
    assert_eq!(dealer::name_of("some_new-car"), "Some New Car");
    assert_eq!(refusal(Offer { model: "tallow_city", ..car.clone() }).unwrap(), "No bicycles, only what has an engine");
    assert_eq!((dealer::name_of("tallow_sprint").as_str(), dealer::list_price("tallow_sprint")), ("Tallow Racer", 160));
}

/// No car is so cheap that a workshop and he would pay more for it together, and each reason for a price is on the card.
#[test]
fn a_used_car_costs_what_it_has_been_through() {
    for (i, s) in dealer::STANDS.iter().enumerate() {
        for sold in 0..6 {
            let (past, asks) = (dealer::past(i, sold), dealer::asks(i, sold));
            let mended = |shape| dealer::worth(&Offer { model: s.0, shape, owned: true, police: false, wanted: false, today: 0 });
            assert!(mended(past.shape) < asks && mended(1.0) < asks + 90, "{} {sold}: {asks}", s.1);
            assert_eq!(past.bent != 0.0, past.card.contains("bent"));
            assert_eq!(past.shape < 0.95 || past.bent != 0.0, asks < s.2, "{} {sold}", s.1);
            assert_ne!(past, dealer::past((i + 1) % 6, sold), "two alike side by side");
        }
    }
    // Known to those who have bought here before: the first one costs what the list says.
    assert_eq!(dealer::asks(0, 0), 240);
    assert_eq!([dealer::scratched(0, 0.9, 0.9), dealer::scratched(0, 0.9, 0.8), dealer::scratched(5, 1.0, 0.5)], [0, 15, 345]);
    assert!(dealer::on_lot(dealer::stand(0).0) && dealer::on_lot(dealer::stand(5).0) && !dealer::on_lot(Vec2::new(214.0, 250.0)));
}

#[test]
fn a_new_car_is_never_put_into_another() {
    let at = |x, z| dealer::yard_free(&[dealer::DELIVERY.at + Vec2::new(x, z)]);
    assert!(dealer::yard_free(&[]));
    // Two vans of 5.6 m, nose to tail; and one that stands across, beside it.
    assert!(!at(0.0, 0.0) && !at(0.0, 5.7) && !at(0.0, -5.7) && !at(3.7, 0.0));
    assert!(at(0.0, 6.5) && at(0.0, -6.5) && at(4.5, 0.0));
    // What stands for sale, or to be sold, is not in its way.
    let others: Vec<Vec2> = (0..6).map(|i| dealer::stand(i).0).chain([dealer::SELL_BAY.at]).collect();
    assert!(dealer::yard_free(&others));
}

#[test]
fn a_respray_loses_only_police_who_do_not_look() {
    let car = respray::Car { shape: 0.6, paint: respray::PAINTS[2].1, stars: 2, seen: false, papers: respray::Papers::Yours };
    assert!(respray::loses_police(&car));
    let rows = respray::rows(&car);
    assert_eq!((rows[0].price, rows[1].price), (90, 120));
    assert!(rows[0].refusal.is_none() && rows[1].refusal.is_none());
    assert_eq!(rows[3].refusal.as_deref(), Some("Current colour"));
    let seen = respray::Car { seen: true, ..car };
    assert!(!respray::loses_police(&seen) && respray::rows(&seen).iter().all(|r| r.refusal.is_some()));
    assert!(!respray::loses_police(&respray::Car { stars: 0, ..car }));
    assert_eq!(respray::rows(&respray::Car { shape: 1.0, ..car })[0].refusal.as_deref(), Some("Nothing to fix"));
    assert_eq!(respray::rows(&respray::Car { shape: 0.0, ..car })[1].refusal.as_deref(), Some("Past repair"));
}

#[test]
fn a_strange_car_is_registered_for_a_fee_but_not_while_the_police_want_you() {
    let car = respray::Car { shape: 0.6, paint: 1, stars: 0, seen: false, papers: respray::Papers::For(respray::fee(9_000)) };
    let row = |car: &respray::Car| respray::rows(car).into_iter().find(|r| r.id == respray::REGISTER);
    let free = row(&car).unwrap();
    assert!(free.price == 3_600 && free.refusal.is_none());
    assert_eq!([640, 641, 100].map(respray::fee), [260, 260, 80]);
    assert_eq!(row(&respray::Car { stars: 1, ..car }).unwrap().refusal.as_deref(), Some("Lose the police first"));
    assert!(row(&respray::Car { papers: respray::Papers::Yours, ..car }).unwrap().refusal.is_some());
    assert!(row(&respray::Car { papers: respray::Papers::Never, ..car }).is_none());
}

#[test]
fn garages_fill_up_and_keep_each_car_once() {
    let g = &GARAGES[0];
    let ok = Arriving { shape: 1.0, ..Default::default() };
    let mut fleet = Fleet::default();
    let kept = |bay| Place::Garage { id: g.id.into(), bay };
    let left = fleet.free_bay(g, -3.0, None).unwrap();
    let first = fleet.add("mote_hatch", 1, 1.0, kept(left));
    assert_ne!(fleet.free_bay(g, -3.0, None).unwrap(), left, "the nearest bay is taken");
    fleet.add("halden_suv", 2, 1.0, kept(1 - left));
    assert_eq!(fleet.refusal(g, &ok), Some("This garage is full"));
    assert_eq!(fleet.refusal(g, &Arriving { id: Some(first), ..ok }), None, "a car of this garage always fits");
    assert_eq!(fleet.refusal(&GARAGES[1], &Arriving { wanted: true, ..ok }), Some("Lose the police first"));
    assert_eq!(fleet.refusal(&GARAGES[1], &Arriving { police: true, ..ok }), Some("They'd find it here"));
    assert_eq!(fleet.refusal(&GARAGES[1], &Arriving { shape: 0.0, ..ok }), Some("Too wrecked to keep"));

    // A list from a file with the same number twice, one bay taken twice and a garage that is no more.
    let car =
        |id, place| OwnedCar { id, model: "mote_hatch".into(), paint: 0, shape: 1.0, place, stolen: false, registered: false, bent: 0.0 };
    let lost = Place::Garage { id: "pulled-down".into(), bay: 0 };
    let fleet = Fleet::tidy(vec![car(1, kept(0)), car(1, kept(0)), car(0, kept(0)), car(4, lost)]);
    let ids: HashSet<u32> = fleet.cars.iter().map(|c| c.id).collect();
    assert_eq!((fleet.cars.len(), ids.len()), (4, 4));
    let places: Vec<_> = fleet.cars.iter().map(|c| c.place.clone()).collect();
    assert_eq!(places, [kept(0), kept(1), Place::Towed, Place::Towed]);
}

#[test]
fn a_garage_door_opens_for_him_and_never_shuts_on_a_car() {
    let mut door = Door::default();
    let run = |door: &mut Door, away, blocked| (0..40).for_each(|_| _ = door.tick(away, blocked, 0.05));
    run(&mut door, 20.0, false);
    assert_eq!(door.open, 0.0);
    run(&mut door, 8.0, false);
    assert_eq!(door.open, 1.0);
    run(&mut door, 12.0, false);
    assert_eq!(door.open, 1.0, "not before he is well away");
    run(&mut door, 14.0, true);
    assert_eq!(door.open, 1.0);
    door.hold_shut();
    run(&mut door, 4.6, false);
    assert_eq!(door.open, 0.0, "shut behind the stored car though he stands before it");
    run(&mut door, 2.0, false);
    assert_eq!(door.open, 1.0);
}

#[test]
fn a_lost_car_costs_the_same_fee_wherever_it_goes() {
    let mut fleet = Fleet::default();
    assert!(garage::tow_rows(&fleet, true, |_| true, dealer::name_of)[0].refusal.is_some());
    let id = fleet.add("skarv_gt", 0, 0.5, Place::Towed);
    assert!(garage::tow_rows(&fleet, true, |_| false, dealer::name_of)[1].refusal.is_some(), "no garage opens for him");
    let rows = garage::tow_rows(&fleet, false, |_| true, dealer::name_of);
    assert_eq!([rows[0].price, rows[1].price], [garage::FEE; 2]);
    assert_eq!((rows[0].id.clone(), rows[0].refusal.is_some(), rows[1].refusal.is_some()), (format!("here/{id}"), true, false));
    // A road of ten metres with a kerb line at its edge, as the city has them.
    let road = [(Vec2::new(0.0, 0.0), Vec2::new(100.0, 10.0))];
    let kerb = [(Vec2::new(10.0, 1.2), Vec2::new(90.0, 1.2))];
    for (x, z, in_lane) in [(50.0, 5.0, true), (50.0, 1.4, false), (5.0, 1.2, true), (50.0, 12.0, false)] {
        assert_eq!(garage::left_in_lane(Vec2::new(x, z), road, kerb, |_| false), in_lane, "{x} {z}");
    }
}

#[test]
fn one_stop_in_a_bay_counts_once() {
    let mut v = Visit::default();
    let stops = |v: &mut Visit, inside, speed| (0..20).filter(|_| v.tick(inside, speed, 0.05)).count();
    assert_eq!(stops(&mut v, true, 5.0), 0, "driving through");
    assert_eq!((stops(&mut v, true, 0.1), stops(&mut v, true, 3.0), stops(&mut v, true, 0.1)), (1, 0, 0));
    stops(&mut v, false, 3.0);
    assert_eq!(stops(&mut v, true, 0.1), 1);
}

#[test]
fn parked_cars_follow_the_hour_and_the_district() {
    assert_eq!(SLOTS.len(), 5926 + 1432);
    assert!(SLOTS.iter().enumerate().all(|(i, s)| (i < 5926) == oc_city::outland::larkhaven(s.at).is_none()));
    assert_eq!(SLOTS.iter().filter(|s| s.kind == SlotKind::Lot).count(), 2119);
    let share = |kind, district, hour| {
        let of: Vec<_> = SLOTS.iter().enumerate().filter(|(_, s)| s.kind == kind && s.district == district).collect();
        of.iter().filter(|(i, s)| parking::plan(s, *i, 3, hour).is_some()).count() as f32 / of.len() as f32
    };
    let (kerb, town, suburb) = (SlotKind::Kerb, District::Downtown, District::Suburb);
    assert!((share(kerb, town, 11.0) - 0.72).abs() < 0.05);
    assert!(share(kerb, town, 2.0) < 0.4 && share(kerb, suburb, 2.0) > share(kerb, suburb, 12.0) + 0.08);
    let noon: HashSet<usize> = (0..SLOTS.len()).filter(|i| parking::plan(&SLOTS[*i], *i, 3, 12.0).is_some()).collect();
    for (i, slot) in SLOTS.iter().enumerate() {
        let (a, b) = (parking::plan(slot, i, 3, 12.0), parking::plan(slot, i, 3, 11.0));
        assert_eq!(a, parking::plan(slot, i, 3, 12.0));
        // The same car an hour earlier, or none.
        if let (Some(a), Some(b)) = (a, b) {
            assert_eq!(a, b);
        }
        assert_ne!(a.map(|c| c.model), Some("tolvan_box"));
    }
    let other = (0..SLOTS.len()).filter(|i| parking::plan(&SLOTS[*i], *i, 4, 12.0).is_some() != noon.contains(i)).count();
    assert!(other > 1000, "another day, other cars");
    assert!(parking::read("1 2 three 0 0\n1 2 3 9 0\n\n5 5 5 0").is_empty());
    // A low quality uses about half of them, the others all.
    let [low, usual, high] = parking::LEVELS;
    let used = |share| (0..SLOTS.len()).filter(|i| parking::used(*i, share)).count();
    assert!((3600..4500).contains(&used(low.1)) && used(usual.1) == SLOTS.len() && used(high.1) == SLOTS.len());
    assert!(low.0 < usual.0 && usual.0 < high.0);
}

fn world(blocks: &[Block]) -> World {
    World::from_boxes(blocks.iter().filter(|b| b.solid).map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Solid::Solid)).collect())
}

#[test]
fn cars_and_keepers_fit_the_buildings() {
    let mut all: Vec<Block> = buildings::all(|_| 0.0).into_iter().flat_map(|b| b.1).collect();
    let open = world(&all);
    let car = Vec2::new(0.95, 2.4);
    let mut spots: Vec<(Vec2, f32)> = GARAGES.iter().flat_map(|g| (0..g.bays).map(|b| g.stored(b))).collect();
    spots.extend((0..6).map(dealer::stand));
    spots.push((garage::TOW_SPOT.at, garage::TOW_SPOT.yaw));
    for (at, yaw) in spots {
        assert!(open.rect_contact(at, crate::places::heading(yaw), car, 0.2, 2.0).is_none(), "{at}");
    }
    for g in &GARAGES {
        let (at, _) = g.stored(0);
        assert!(g.driven_in(at) && !g.in_doorway(at) && !g.driven_in(g.point(0.0, -4.6)));
        assert!(g.within(at) && !g.within(g.point(0.0, -1.0)));
        // Straight in through the open door, and not through the shut one.
        let way = |inwards| (g.point(g.bay_across(0), inwards), crate::places::heading(g.yaw));
        for step in -20..15 {
            let (p, f) = way(step as f32 * 0.25);
            assert!(open.rect_contact(p, f, car, 0.2, 2.0).is_none(), "{} at {p}", g.id);
        }
        all.extend(buildings::shutter(g, 0.0, 0.0));
        assert!(buildings::shutter(g, 0.0, 1.0).is_empty());
    }
    let shut = world(&all);
    for g in &GARAGES {
        assert!(shut.rect_contact(g.point(g.bay_across(0), 0.0), crate::places::heading(g.yaw), car, 0.2, 2.0).is_some());
    }
    for shop in SHOPS.iter().filter(|s| matches!(s.kind, Kind::Dealer | Kind::TowLot | Kind::Broker)) {
        for p in [shop.keeper, shop.counter] {
            assert_eq!(shut.slide(p, 0.3, 0.3, 1.8).0, p, "{}", shop.id);
        }
        // The customer and the keeper see each other over the counter, but cannot walk through it.
        let (a, b) = (shop.counter, shop.keeper);
        let way = Vec3::new(b.x - a.x, 0.0, b.y - a.y);
        let see = |y: f32| shut.sweep(Vec3::new(a.x, y, a.y), way.normalize(), way.length(), 0.05);
        assert!(see(1.45) > way.length() - 0.01 && see(0.8) < 1.5, "{}", shop.id);
    }
    assert!(buildings::kept_clear().iter().all(|c| c.1 > 0.0));
}

/// Against the real city, when `tools/fetch-assets.mjs` has fetched it.
#[test]
fn everything_stands_on_free_ground_in_the_real_city() {
    let folder = oc_city::export::folder();
    if !folder.join("layout.json").exists() {
        return println!("SKIPPED: no city export in {}", folder.display());
    }
    let world = World::from_city(&oc_city::export::City::read(&folder).unwrap());
    assert!(world.len() > 100_000, "the whole city");
    let ground = |p| world.ground(p, 1.0, 0.0);
    let mut wrong = Vec::new();
    for shop in &SHOPS {
        for (who, p) in [("keeper", shop.keeper), ("customer", shop.counter)] {
            let y = ground(p);
            let moved = world.slide(p, 0.28, y + 0.35, y + 1.7).0.distance(p);
            if moved > 0.12 {
                wrong.push(format!("{} {who} stands in something: {moved}", shop.id));
            }
        }
    }
    for home in &HOMES {
        let y = ground(home.door);
        if world.slide(home.door, 0.3, y + 0.35, y + 1.7).0.distance(home.door) > 0.1 {
            wrong.push(format!("nobody can stand at {}", home.name));
        }
    }
    let (roof, _) = estate::ROOF;
    let floor = world.ground(flat(roof), roof.y + 0.5, 0.0);
    if (floor - roof.y).abs() > 0.2 {
        wrong.push(format!("the lift ends at {}, the roof is at {floor}", roof.y));
    }
    for (key, blocks) in buildings::all(ground) {
        for b in blocks.iter().filter(|b| b.solid) {
            let half = Vec2::new(b.size.x, b.size.z) / 2.0;
            let y = b.centre.y - b.size.y / 2.0;
            if world.rect_contact(flat(b.centre), crate::places::heading(b.yaw), half, y + 0.05, y + b.size.y).is_some() {
                wrong.push(format!("{key}: a box at {} meets the city", b.centre));
            }
        }
    }
    let mut spots: Vec<(Vec2, f32)> = (0..6).map(dealer::stand).collect();
    spots.extend([garage::TOW_SPOT, dealer::SELL_BAY, dealer::DELIVERY].map(|b| (b.at, b.yaw)));
    spots.extend(respray::all().map(|w| (w.bay.at, w.bay.yaw)));
    // A lamp stands before the right half of the one the city has built.
    spots.extend(GARAGES.iter().map(|g| (g.point(if g.front.is_some() { -0.8 } else { 0.0 }, -4.0), g.yaw)));
    for (at, yaw) in spots {
        let y = ground(at);
        if world.rect_contact(at, crate::places::heading(yaw), Vec2::new(0.95, 2.4), y + 0.25, y + 1.8).is_some() {
            wrong.push(format!("no car fits at {at}"));
        }
    }
    let blocked = SLOTS.iter().filter(|s| {
        let y = ground(s.at);
        world.rect_contact(s.at, crate::places::heading(s.yaw), Vec2::new(0.95, 2.4), y + 0.25, y + 1.8).is_some()
    });
    let blocked = blocked.count();
    if blocked > 0 {
        wrong.push(format!("{blocked} parking places are blocked"));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn takings_go_into_the_account_each_morning() {
    let mut e = Estate { fenced: 3, ..Estate::default() };
    assert_eq!((e.morning(End::Open), e.fenced), (estate::Banked::default(), 0));
    let b = estate::business("barber").unwrap();
    // Bought today: the takings start now, and the morning pays them in.
    e.tills.insert("barber".into(), b.daily(End::Open));
    assert_eq!([(); 4].map(|()| e.morning(End::Open).total()), [300, 300, 300, 300]);
    assert_eq!(e.paid_in["barber"], 300);
    // After the fire a day brings a quarter more, and nobody pays rent.
    assert_eq!(
        (b.daily(End::Burnt), e.morning(End::Burnt).total(), e.morning(End::Burnt).total(), e.morning(End::Open).total()),
        (375, 300, 375, 375)
    );
    // The rent of the signed ending waits a day, and is paid in the morning after.
    assert_eq!(e.morning(End::Signed).total(), 300);
    assert_eq!(e.morning(End::Signed), estate::Banked { businesses: 300, rent: estate::RENT });
    assert_eq!((e.rent, e.rent_paid_in), (estate::RENT, estate::RENT));
    // Robbers take part of what waits in the till, before the morning pays it in.
    e.tills.insert("barber".into(), 1000);
    let taken = e.robbed(b, 7);
    assert!((250..=600).contains(&taken) && e.tills["barber"] == 1000 - taken);
    assert_eq!(e.morning(End::Signed).businesses, 1000 - taken);
    assert_eq!(e.robbed(&BUSINESSES[3], 7), 0, "that one is not his");
    // Somebody comes on about every eighth day, while the shop is open.
    for b in &BUSINESSES {
        let hours: Vec<f32> = (0..1000).filter_map(|day| b.raid_hour(day)).collect();
        assert!((90..175).contains(&hours.len()), "{}: {}", b.shop, hours.len());
        assert!(hours.iter().all(|h| b.place().open(*h)), "{}", b.shop);
    }
}

/// `docs/ECONOMY.md` has the whole table; this keeps its shape.
#[test]
fn prices_fit_what_he_earns() {
    assert!(BUSINESSES.is_sorted_by_key(|b| b.price) && craft::BOATS.is_sorted_by_key(|b| b.price));
    for b in &BUSINESSES {
        let days = b.price as f32 / b.takings as f32;
        assert!((2.9..7.0).contains(&days), "{} pays for itself in {days} days", b.shop);
    }
    // The whole story pays about $38,000: enough for a few shops and a flat, not for everything.
    let shops: i64 = BUSINESSES.iter().map(|b| b.price).sum();
    let homes: i64 = HOMES.iter().map(|h| h.price).sum();
    assert!(shops > 38_000 && homes > 38_000 && craft::AIRCRAFT.iter().all(|a| a.price > 1_150));
    // One round over all the tills of a town is worth less than half a day of all the shops one can own.
    for across in [false, true] {
        let here = SHOPS.iter().filter(|s| oc_city::outland::larkhaven(s.counter).is_some() == across);
        let tills: f32 = here.map(|s| s.kind.till().payout).map(|(low, high)| (low + high) / 2.0).sum();
        assert!((tills as i64) < BUSINESSES.iter().map(|b| b.takings).sum::<i64>() / 2, "{tills}");
    }
    assert!(SHOPS.iter().all(|s| s.kind.till().refill >= 20.0 * 60.0));
}

#[test]
fn homes_have_garages_that_open_for_their_owner_only() {
    let mut e = Estate::default();
    for g in GARAGES.iter().filter(|g| g.with_home) {
        let home = HOMES.iter().find(|h| h.id == g.id).expect("a home for every such garage");
        assert!(!e.opens(g) && e.home_rows(home, End::Open)[0].id == "buy");
        e.homes.insert(home.id.into());
        assert!(e.opens(g) && e.home_rows(home, End::Open)[0].id == "rest");
    }
    assert_eq!((e.homes.len(), GARAGES.iter().filter(|g| !g.with_home).count()), (6, 3));
    // Every house belongs to a home, whose door is the house's own.
    for h in HOUSES.iter().filter(|h| h.built.is_some() && h.id != house::STRANGER) {
        let home = HOMES.iter().find(|m| m.id == h.id).expect("a home for every house");
        assert!(home.door.distance(h.at(0.0, 0.0)) < 1.5, "{}", h.id);
    }
    // Room for cars is no kitchen.
    let only = |id: &str| Estate { homes: [id.to_string()].into(), meals: 5, ..Estate::default() };
    assert_eq!((only(estate::HALL).larder(End::Open), only("gull-cabin").larder(End::Open)), (None, Some(house::MEALS - 5)));
    e.homes.extend(HOMES.iter().filter(|h| h.price > 0).map(|h| h.id.to_string()));
    let tower = HOMES.iter().find(|h| h.id == estate::TOWER).unwrap();
    assert!(!tower.there(End::Burnt) && tower.there(End::Signed) && e.has(tower, End::Signed) && !e.has(tower, End::Open));
    // All there is to own fits a small part of a save, and comes back without what does not exist.
    e.tills = BUSINESSES.iter().map(|b| (b.shop.to_string(), b.takings)).collect();
    e.paid_in = e.tills.clone();
    e.aircraft = craft::AIRCRAFT.iter().map(|a| a.model.to_string()).collect();
    let text = serde_json::to_string(&e).unwrap();
    assert!(text.len() < 1200, "{}", text.len());
    assert_eq!(serde_json::from_str::<Estate>(&text).unwrap().tidy(), e);
    let odd = r#"{"homes":["moon","alder"],"tills":{"barber":-5,"moon":9},"aircraft":["ufo"],"rent":999999}"#;
    let odd = serde_json::from_str::<Estate>(odd).unwrap().tidy();
    assert_eq!((odd.homes.len(), odd.tills["barber"], odd.tills.len(), odd.aircraft.len()), (1, 0, 1, 0));
    assert_eq!(odd.rent, estate::RENT);
}

/// A save from before the takings went to the account has its tills paid in once; a save from now is not.
#[test]
fn an_old_save_pays_its_tills_into_the_account_once() {
    let old = r#"{"tills":{"barber":700,"corner-1":100},"rent":4120}"#;
    let mut e = serde_json::from_str::<Estate>(old).unwrap().tidy();
    let mut account = 50;
    estate::bank_income(&mut account, e.take_old_takings());
    assert_eq!((account, e.tills["barber"], e.rent, e.version), (4970, 0, 0, estate::VERSION));
    assert_eq!(e.take_old_takings(), 0, "once");
    // Something from now on: its money is in the account already, and nothing is paid in twice.
    let mut now = Estate { tills: [("barber".to_string(), 300)].into(), version: estate::VERSION, ..Estate::default() };
    assert_eq!(now.take_old_takings(), 0);
    assert_eq!(now.tills["barber"], 300);
    // Nothing goes into the account but through `bank_income`, and never less than nothing.
    estate::bank_income(&mut account, -5);
    assert_eq!(account, 4970);
}

/// Larkhaven has three shops of ours to buy and three flats for sale, each with its own door and lift.
#[test]
fn larkhaven_sells_three_shops_and_three_flats() {
    let across = |p: Vec2| oc_city::outland::larkhaven(p).is_some();
    let shops: Vec<&str> = BUSINESSES.iter().filter(|b| across(b.place().counter)).map(|b| b.shop).collect();
    assert_eq!(shops, ["saltmarsh", "pizza-2", "liquor-2"]);
    assert!(BUSINESSES.iter().all(|b| (900..=25_000).contains(&b.price)));
    let flats: Vec<&Home> = HOMES.iter().filter(|h| across(h.door)).collect();
    assert_eq!(flats.len(), 3);
    for home in flats {
        let inside = house::find(home.id).expect("a house for every flat");
        assert!(house::for_sale(home.id) && inside.upstairs() && home.price > 0, "{}", home.id);
        assert!(inside.front.distance(home.door) < 14.0, "{} is far from its door", home.id);
    }
}

#[test]
fn boats_and_aircraft_have_room() {
    let mut there: Vec<Vec2> = Vec::new();
    for _ in craft::BERTHS {
        there.push(craft::free_berth(&there).expect("a free berth").place(1.7));
    }
    assert!(craft::free_berth(&there).is_none() && craft::rows(&Estate::default(), false)[0].refusal.is_some());
    let mut e = Estate { aircraft: craft::AIRCRAFT.iter().map(|a| a.model.to_string()).collect(), ..Estate::default() };
    let stands = craft::stands(&e, End::Signed);
    assert_eq!(stands.len(), craft::AIRCRAFT.len() + 1);
    let near = |a: &craft::Stand| stands.iter().filter(|b| a.at.distance(b.at) < 9.0).count();
    assert!(stands.iter().all(|s| near(s) == 1), "each has its own place");
    e.aircraft.clear();
    assert!(craft::stands(&e, End::Burnt).is_empty());
}

/// A folder of its own for each test, gone afterwards.
pub(crate) struct Folder(pub std::path::PathBuf);
impl Folder {
    pub fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("oc-economy-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Folder(path)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        // A file still on its way would make the folder again.
        Store::new(&self.0).wait();
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn sample() -> SaveFile {
    let car = |id, place| OwnedCar {
        id,
        model: "mote_hatch".into(),
        paint: 0x34776d,
        shape: 0.75,
        place,
        stolen: false,
        registered: false,
        bent: 0.0,
    };
    SaveFile {
        schema: SCHEMA.into(),
        version: VERSION,
        saved: 1000,
        played: 3900.5,
        day: 3,
        hour: 21.25,
        place: "Downtown".into(),
        player: Hero { at: Vec3::new(1.5, 0.16, -20.25), yaw: PI, health: 62.5, armour: 10.0, look: 7 },
        cash: 1250,
        cars: vec![
            car(1, Place::Garage { id: "cinder-row".into(), bay: 0 }),
            car(2, Place::Street { at: Vec3::new(4.0, 0.0, 5.0), yaw: 0.5 }),
            car(3, Place::Towed),
        ],
        missions: vec!["first-night".into()],
        parts: [("weapons".to_string(), serde_json::json!({"pistol": [15, 30]}))].into(),
    }
}

#[test]
fn a_save_comes_back_as_it_was() {
    let folder = Folder::new("round");
    let store = Store::new(folder.0.join("deep/er"));
    assert_eq!(store.read(1), Err(Bad::Missing));
    assert!(store.newest().is_none());
    let file = sample();
    store.write(1, &file).unwrap();
    assert_eq!(store.read(1).unwrap(), file);
    let newer = SaveFile { saved: 2000, cash: 5, ..file.clone() };
    store.write(0, &newer).unwrap();
    store.write(0, &newer).unwrap();
    assert_eq!(store.newest(), Some((0, newer.clone())));
    // A save that could not be loaded again is not written, and the old one stays.
    assert!(store.write(0, &SaveFile { cash: -1, ..file.clone() }).is_err());
    assert!(store.write(0, &SaveFile { hour: f32::NAN, ..file.clone() }).is_err());
    assert_eq!(store.read(0).unwrap(), newer);
    assert_eq!(fs::read_dir(folder.0.join("deep/er")).unwrap().count(), 2, "nothing is left lying about");
    assert_eq!(file.summary(), "Downtown · $1,250 · 1 mission · 1 h 05 m");
}

#[test]
fn one_can_save_everywhere_on_the_land_and_park_there() {
    use oc_city::outland::{COAST, ISLES, LARKHAVEN};
    let folder = Folder::new("far");
    let store = Store::new(&folder.0);
    let isles = ISLES.iter().flat_map(|i| [i.at - i.radii, i.at + i.radii]);
    for p in [COAST.low, COAST.high, LARKHAVEN, Vec2::splat(-1400.0)].into_iter().chain(isles) {
        let mut file = sample();
        file.player.at = Vec3::new(p.x, 0.16, p.y);
        file.cars[1].place = Place::Street { at: file.player.at, yaw: 0.0 };
        store.write(0, &file).unwrap_or_else(|why| panic!("no save at {p}: {why:?}"));
        assert_eq!(store.read(0).unwrap(), file);
    }
}

#[test]
fn files_written_aside_keep_their_order_and_every_store_waits_for_them() {
    let folder = Folder::new("aside-store");
    let (store, menu) = (Store::new(&folder.0), Store::new(&folder.0));
    let of = |cash| SaveFile { cash, ..sample() };
    // Somebody is at the disk already.
    let busy = Turn::take(&folder.0);
    let files = [1, 2, -1].map(|cash| store.write_aside(1, of(cash)));
    assert!(menu.is_writing() && files.iter().all(|w| !w.is_done()) && !store.path(1).exists());
    assert!(!Store::new(folder.0.join("other")).is_writing(), "only this folder waits");
    drop(busy);
    // The last one could not be loaded again, so the one before it stays.
    assert_eq!(menu.read(1).map(|f| f.cash), Ok(2));
    assert!(!menu.is_writing() && files.iter().all(Writing::is_done));
    assert_eq!(files.map(|w| w.wait().is_ok()), [true, true, false]);
    assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1, "nothing is left lying about");
}

#[test]
fn a_broken_file_is_refused_and_never_a_crash() {
    let folder = Folder::new("broken");
    let store = Store::new(&folder.0);
    store.write(1, &sample()).unwrap();
    let good = fs::read_to_string(store.path(1)).unwrap();
    // Cut off anywhere.
    for cut in (0..good.trim_end().len()).step_by(7).filter(|c| good.is_char_boundary(*c)) {
        assert!(matches!(SaveFile::parse(&good[..cut]), Err(Bad::Broken(_))), "cut at {cut}");
    }
    let change = |from: &str, to: &str| {
        assert!(good.contains(from), "{from}");
        SaveFile::parse(&good.replacen(from, to, 1))
    };
    for (from, to) in [
        ("1250", "-1250"),
        ("1250", "\"rich\""),
        ("62.5", "0"),
        ("62.5", "1e300"),
        ("21.25", "24"),
        ("-20.25", "1e30"),
        ("0.75", "7"),
        ("mote_hatch", "é"),
        ("opencity-bevy.save", "something else"),
        ("\"player\"", "\"nobody\""),
        ("\"towed\"", "\"stolen\""),
    ] {
        assert!(matches!(change(from, to), Err(Bad::Broken(_))), "{from} -> {to}");
    }
    assert_eq!(change("\"version\": 1", "\"version\": 2"), Err(Bad::OtherVersion));
    fs::write(store.path(2), [0xff, 0xfe, 0x00]).unwrap();
    fs::create_dir(store.path(3)).unwrap();
    assert!(matches!((store.read(2), store.read(3)), (Err(Bad::Broken(_)), Err(Bad::Broken(_)))));
    assert_eq!(store.newest().unwrap().0, 1);
    assert_eq!(save_refusal(true, 1, true), Some("Can't save now"));
    assert_eq!(save_refusal(false, 1, true), Some("Can't save while wanted"));
    assert_eq!((save_refusal(false, 0, true), save_refusal(false, 0, false)), (Some("Can't save during a mission"), None));
}

#[test]
fn nobody_pays_for_what_the_pockets_have_no_room_for() {
    let mut b = Buyer { health: 100.0, full: 100.0, holds: "launcher".into(), ..Buyer::default() };
    let why = |b: &Buyer, kind, id: &str| goods::rows(kind, b, false).into_iter().find(|r| r.id == id).unwrap().refusal;
    // The launcher comes with two shells, the flares are two in a packet.
    for (room, weapon, shell, flares) in [(2, true, true, true), (1, false, true, false), (0, false, false, false)] {
        b.fits.room[..3].copy_from_slice(&[Some(("bat", 0)), Some(("launcher", room)), Some(("flare", room))]);
        let sold = |id| why(&b, Kind::Guns, id).is_none();
        assert_eq!((sold("launcher"), sold("launcher-rounds"), sold("flare")), (weapon, shell, flares), "room for {room}");
        assert!(sold("shotgun") && sold("grenade"), "he carries none yet");
    }
    assert!(why(&b, Kind::Pawn, "bat").is_some() && why(&b, Kind::Pawn, "knife").is_none());
}

#[test]
fn a_save_from_outside_the_city_says_where_it_was_made() {
    use oc_city::outland::{ISLES, LANDING};
    assert_eq!(district(LANDING.at), "Heron Flats");
    // Ashore, and at anchor off the beach.
    for (i, name) in ISLES.iter().zip(["Gannet Light", "Merrow Key", "Rust Bank"]) {
        assert_eq!([0.0, 0.9, 1.2].map(|ring| district(i.at_ring(i.at, ring))), [name; 3]);
    }
    assert_eq!(district(Vec2::new(900.0, 0.0)), "The bay");
    assert_eq!(
        [(2450.0, 200.0), (2100.0, 200.0), (2100.0, -200.0), (2450.0, -200.0)].map(|(x, z)| district(Vec2::new(x, z))),
        ["Harrow Point", "Saltmarket", "Gannet Road", "Larkfield"]
    );
    let city = [(100.0, 100.0), (100.0, 600.0), (-100.0, 100.0), (-100.0, -100.0), (100.0, -100.0)];
    assert_eq!(city.map(|(x, z)| district(Vec2::new(x, z))), ["Downtown", "Lakeside", "Midrise", "Corridor", "Suburbs"]);
}
