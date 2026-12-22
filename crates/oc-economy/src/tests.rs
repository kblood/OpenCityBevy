use crate::{
    buildings::{self, Block},
    dealer::{self, Offer},
    dialog::{Answer, Dialog, NO_CASH, Row},
    garage::{self, Arriving, Door, Fleet, GARAGES, OwnedCar, Place},
    goods::{self, Buyer, Gives},
    money,
    parking::{self, District, Kind as SlotKind, SLOTS},
    places::{Visit, flat},
    respray,
    robbery::{Event, Sees, State, Stickup, Temper, temper},
    save::{Bad, Hero, SCHEMA, SaveFile, Store, VERSION, save_refusal},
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
    let mut cash = 100;
    assert!(!money::spend(&mut cash, 101) && !money::spend(&mut cash, -5) && cash == 100);
    assert!(money::spend(&mut cash, 100) && cash == 0);
    assert_eq!([0, 999, 1000, 1_234_567].map(money::dollars), ["$0", "$999", "$1,000", "$1,234,567"]);
}

#[test]
fn a_purchase_needs_two_presses_of_its_own() {
    let rows = |price| vec![Row::new("a", "Apple", price), Row::new("b", "Bread", 3).refused(Some("Sold out"))];
    let mut d = Dialog::new("Shop", rows(5));
    assert_eq!(d.accept(4), Answer::Refused);
    assert_eq!(d.note(), NO_CASH);
    assert_eq!([d.accept(9), d.accept(9), d.accept(9)], [Answer::Confirm, Answer::Buy("a".into()), Answer::Confirm]);
    assert_eq!(d.note(), "Apple for $5?");
    assert_eq!((d.step(1), d.index()), (Answer::Nothing, 0), "no moving while it asks");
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
    assert!(goods::sold_at(Kind::Clothes).iter().all(|g| g.price == 40));
    let fit = Buyer { health: 100.0, full: 100.0, armour: 100.0, holds: "pistol".into(), look: 7 };
    let hurt = Buyer { health: 40.0, armour: 0.0, holds: String::new(), look: 8, ..fit.clone() };
    for gives in [Gives::Health(5.0), Gives::Vest, Gives::Look(7), Gives::Rounds("rifle", 30)] {
        assert!(goods::refusal(gives, &fit).is_some(), "{gives:?}");
    }
    for gives in [Gives::Health(5.0), Gives::Vest, Gives::Look(7), Gives::Weapon("bat", 0)] {
        assert_eq!(goods::refusal(gives, &hurt), None, "{gives:?}");
    }
}

fn keeper(wanted: Temper) -> u32 {
    (0..10_000).find(|s| temper(*s) == wanted).unwrap()
}
/// Runs a robbery and returns what happened, with the time.
fn robbery(s: &mut Stickup, seed: u32, seconds: f32, sees: Sees) -> Vec<(f32, Event)> {
    let till = Kind::Market.till();
    (0..(seconds / sees.dt) as i32).flat_map(|i| s.tick(sees, till, seed).into_iter().map(move |e| (i as f32 * sees.dt, e))).collect()
}
const AT_COUNTER: Sees = Sees { aimed: true, distance: 1.0, alive: true, grab: false, dt: 0.05 };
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
    // Later there is money again.
    robbery(&mut s, seed, 60.0, GONE);
    assert_eq!(s.state, State::Calm);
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
    let car = Offer { model: "linden_saloon", shape: 1.0, owned: true, police: false, wanted: false };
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
    assert_eq!(refusal(Offer { wanted: true, ..car }).unwrap(), "Not while the police want you");
    assert_eq!(dealer::name_of("some_new-car"), "Some New Car");
}

#[test]
fn a_respray_loses_only_police_who_do_not_look() {
    let car = respray::Car { shape: 0.6, paint: respray::PAINTS[2].1, stars: 2, seen: false };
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
    let car = |id, place| OwnedCar { id, model: "mote_hatch".into(), paint: 0, shape: 1.0, place };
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
    assert!(garage::tow_rows(&fleet, true, dealer::name_of)[0].refusal.is_some());
    let id = fleet.add("skarv_gt", 0, 0.5, Place::Towed);
    let rows = garage::tow_rows(&fleet, false, dealer::name_of);
    assert_eq!([rows[0].price, rows[1].price], [garage::FEE; 2]);
    assert_eq!((rows[0].id.clone(), rows[0].refusal.is_some(), rows[1].refusal.is_some()), (format!("here/{id}"), true, false));
    // A road of ten metres with a kerb line at its edge, as the city has them.
    let road = [(Vec2::new(0.0, 0.0), Vec2::new(100.0, 10.0))];
    let kerb = [(Vec2::new(10.0, 1.2), Vec2::new(90.0, 1.2))];
    for (x, z, in_lane) in [(50.0, 5.0, true), (50.0, 1.4, false), (5.0, 1.2, true), (50.0, 12.0, false)] {
        assert_eq!(garage::left_in_lane(Vec2::new(x, z), road, kerb), in_lane, "{x} {z}");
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
    assert_eq!(SLOTS.len(), 5469);
    assert_eq!(SLOTS.iter().filter(|s| s.kind == SlotKind::Lot).count(), 1662);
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
        assert!(g.driven_in(at) && !g.in_doorway(at) && !g.driven_in(g.outside().0));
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
    for shop in SHOPS.iter().filter(|s| matches!(s.kind, Kind::Dealer | Kind::TowLot)) {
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
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/imported/city-export");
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
    spots.extend([garage::TOW_SPOT, dealer::SELL_BAY, respray::BAY].map(|b| (b.at, b.yaw)));
    spots.extend(GARAGES.iter().map(|g| (g.point(0.0, -4.0), g.yaw)));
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
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn sample() -> SaveFile {
    let car = |id, place| OwnedCar { id, model: "mote_hatch".into(), paint: 0x34776d, shape: 0.75, place };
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
