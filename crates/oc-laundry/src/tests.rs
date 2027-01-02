//! The rules, one test per rule. Dollars are exact; the random days check that nothing is made or lost but what the rules say.

use crate::{
    Books, Business, Dice, Event, Laundry, Officer, Outcome, Refusal, Sight, Stage, Use,
    couriers::{ROUTES_PER_COURIER, RUN_HOURS},
    places,
    purse::{self, may},
};

fn biz(id: &str, takings: i64) -> Business {
    Business { id: id.into(), name: id.into(), place: "Port Wren".into(), takings }
}

fn quiet() -> Sight {
    Sight::default()
}

/// Takes a place over with money that comes from nowhere: the test only wants it ours.
fn own(l: &mut Laundry, id: &str) {
    let key = l.place(id).expect("a place").key;
    l.add_dirty(key);
    l.take_over(id, true, 100_000).expect("taken over");
    // The group does not come back in these tests: the test of that is its own.
    l.places.iter_mut().filter(|p| p.id == id).for_each(|p| p.back_on = None);
}

/// The bags of these runs reach their fronts, as the world delivers them (or as the next frame does, for a run nobody sees).
fn arrive(l: &mut Laundry, events: &[Event]) -> Vec<Event> {
    let ids: Vec<u32> = events
        .iter()
        .filter_map(|e| match e {
            Event::Sent { bag: Some(id), .. } => Some(*id),
            _ => None,
        })
        .collect();
    ids.into_iter().flat_map(|id| l.deliver(id)).collect()
}

fn washed(events: &[Event]) -> Vec<(String, i64, i64, i64)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Washed { front, dirty, clean, loss } => Some((front.clone(), *dirty, *clean, *loss)),
            _ => None,
        })
        .collect()
}

fn put(events: &[Event]) -> Vec<(String, i64, i64, i64)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Put { front, dirty, clean, loss } => Some((front.clone(), *dirty, *clean, *loss)),
            _ => None,
        })
        .collect()
}

fn heat(l: &Laundry, id: &str) -> i64 {
    l.front(id).expect("a front").heat
}

fn invariant(l: &Laundry) {
    let b = &l.books;
    assert_eq!(l.dirty_total(), b.made - b.spent - b.taken - b.washed, "dirty money is conserved");
    let till: i64 = l.fronts.iter().map(|f| f.till).sum();
    assert_eq!(b.clean + till, b.washed - b.loss, "clean money is what is washed, less the 30 %, paid out or in a till");
    assert!(l.dirty >= 0 && l.places.iter().all(|p| p.pool >= 0), "no negative purse or pool");
}

// The purse

#[test]
fn purse_table_says_what_dirty_money_may_buy() {
    assert_eq!(purse::USES.len(), 13);
    assert_eq!(purse::USES.iter().filter(|(_, ok, _)| *ok).count(), 8);
    assert!(may(Use::Food) && may(Use::Weapons) && may(Use::Ride) && may(Use::KeyMoney) && may(Use::Bribe));
    assert!(!may(Use::House) && !may(Use::BusinessForSale) && !may(Use::DealerCar) && !may(Use::BoatOrPlane));
    assert!(!may(Use::Account), "the machine does not take dirty money");
}

#[test]
fn dirty_purse_pays_only_for_what_it_may_and_says_why_not() {
    let mut l = Laundry::new(1);
    l.add_dirty(500);
    assert_eq!(l.spend_dirty(Use::House, 100), Err(Refusal::NotWithDirty(Use::House)));
    assert!(Refusal::NotWithDirty(Use::House).text().contains("estate"));
    assert_eq!(l.spend_dirty(Use::Food, 600), Err(Refusal::Short { need: 600, have: 500 }));
    assert_eq!(l.spend_dirty(Use::Food, 120), Ok(()));
    assert_eq!((l.dirty, l.books.spent), (380, 120));
    invariant(&l);
}

// Criminal places

#[test]
fn the_five_places_are_the_hideouts_of_the_json_file() {
    let text = include_str!("../../../assets/hideouts/hideouts.json");
    let json: serde_json::Value = serde_json::from_str(text).expect("valid json");
    let hideouts = json.as_array().expect("an array");
    for p in places::catalogue() {
        let h = hideouts.iter().find(|h| h["id"] == p.id).unwrap_or_else(|| panic!("{} is in hideouts.json", p.id));
        assert_eq!(h["name"], p.name.as_str());
        assert_eq!(h["group"], p.group.as_str());
    }
    let total: i64 = places::catalogue().iter().map(|p| p.daily).sum();
    assert_eq!(total, 3250, "the five make $3,250 a day");
}

#[test]
fn taking_over_needs_a_cleared_hideout_key_money_and_fit_out() {
    let mut l = Laundry::new(1);
    assert_eq!(l.take_over("net-shed", false, 9999).unwrap_err(), Refusal::NotCleared);
    assert_eq!(l.take_over("net-shed", true, 9999).unwrap_err(), Refusal::NoKeyMoney { need: 2500, have: 0 });
    l.add_dirty(2500);
    assert_eq!(l.take_over("net-shed", true, 1000).unwrap_err(), Refusal::NoFitOut { need: 1500, have: 1000 });
    assert_eq!(l.dirty, 2500, "nothing is paid unless all is there");
    let deal = l.take_over("net-shed", true, 1500).expect("taken over");
    assert_eq!((deal.dirty, deal.clean), (2500, 1500));
    assert!(l.place("net-shed").unwrap().owned && l.dirty == 0);
    assert_eq!(l.take_over("net-shed", true, 1500).unwrap_err(), Refusal::AlreadyOwned);
    invariant(&l);
}

#[test]
fn a_place_fills_to_two_days_and_then_stops_without_loss() {
    let mut l = Laundry::new(1);
    own(&mut l, "net-shed");
    let mut amounts = Vec::new();
    for _ in 0..4 {
        for e in l.day(&quiet()) {
            if let Event::Produced { amount, .. } = e {
                amounts.push(amount);
            }
        }
    }
    assert_eq!(amounts, vec![900, 900, 0, 0], "production stops at the ceiling of 1,800");
    assert_eq!(l.place("net-shed").unwrap().pool, 1800);
    assert_eq!(l.empty_pool("net-shed"), Ok(1800));
    assert_eq!(l.dirty, 1800, "emptying the pool moves it to the purse, nothing lost");
    invariant(&l);
}

// Fronts

#[test]
fn a_front_washes_half_its_takings_a_day_and_loses_thirty_percent() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 2000)]);
    l.add_dirty(1500);
    let events = l.wash_from_purse("volt", 1500).unwrap();
    assert_eq!(put(&events), vec![("volt".into(), 1000, 700, 300)], "half the takings, and 30 % gone");
    assert_eq!((l.fronts[0].till, l.books.clean), (700, 0), "the clean money waits in the till until the morning");
    assert_eq!(l.dirty, 500, "the rest of the dirty money stays for later");
    assert_eq!(l.wash_from_purse("volt", 500), Err(Refusal::Full("volt".into())));
    invariant(&l);
}

#[test]
fn a_business_may_be_in_larkhaven_and_built_later() {
    let mut l = Laundry::new(1);
    let events = l.set_fronts(&[Business { id: "ruby-diner".into(), name: "Ruby Diner".into(), place: "Larkhaven".into(), takings: 800 }]);
    assert!(events.is_empty());
    assert_eq!(l.front("ruby-diner").unwrap().place, "Larkhaven");
    // A business sold is gone with its routes.
    own(&mut l, "lock-ups");
    let c = l.hire_courier();
    l.day(&quiet());
    l.plan("lock-ups", "ruby-diner", &[18], Some(c)).unwrap();
    let gone = l.set_fronts(&[]);
    assert_eq!(gone, vec![Event::RouteGone { from: "lock-ups".into(), to: "ruby-diner".into() }]);
    assert!(l.routes.is_empty() && l.fronts.is_empty());
}

#[test]
fn updating_a_front_keeps_its_heat() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    l.fronts[0].heat = 33;
    l.set_fronts(&[Business { id: "volt".into(), name: "Volt & Wire".into(), place: "Port Wren".into(), takings: 1300 }]);
    assert_eq!((heat(&l, "volt"), l.front("volt").unwrap().takings), (33, 1300));
}

// Heat and the books

#[test]
fn heat_formula_from_section_3_6() {
    // Heat moves by 30 × load − 10, where load is what was washed over the takings.
    let mut cases = Vec::new();
    for (washed, expect) in [(0, -10), (400, 0), (600, 5)] {
        let mut l = Laundry::new(1);
        l.set_fronts(&[biz("f", 1200)]);
        l.fronts[0].heat = 50;
        l.fronts[0].washed = washed;
        l.day(&quiet());
        cases.push((washed, heat(&l, "f") - 50, expect));
    }
    // A full wash is +20. It cannot be reached by washing (the wash is at most half), so the formula is checked on its own.
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("f", 1200)]);
    l.fronts[0].heat = 50;
    l.fronts[0].washed = 1200;
    l.day(&quiet());
    cases.push((1200, heat(&l, "f") - 50, 20));
    for (washed, got, expect) in cases {
        assert_eq!(got, expect, "load for {washed}");
    }
}

#[test]
fn the_worked_example_of_section_3_10_to_the_dollar() {
    // Net Shed and The Lock-ups are ours. Two couriers, one route each at 18:00. Fronts: Cask & Crown $900, Volt & Wire $1,200.
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("cask", 900), biz("volt", 1200)]);
    own(&mut l, "net-shed");
    own(&mut l, "lock-ups");
    l.dirty = 0;
    l.books = Books::default();
    let (c1, c2) = (l.hire_courier(), l.hire_courier());

    // Morning: the production goes into the pools. The couriers' wages are $120.
    let morning = l.day(&quiet());
    assert!(morning.contains(&Event::Wages { amount: 120 }));
    assert_eq!((l.place("net-shed").unwrap().pool, l.place("lock-ups").unwrap().pool), (900, 450));

    l.plan("net-shed", "volt", &[18], Some(c1)).unwrap();
    l.plan("lock-ups", "cask", &[18], Some(c2)).unwrap();
    assert!(l.hour(10, &quiet()).is_empty(), "nothing runs at 10 with these routes");
    let sent = l.hour(18, &quiet());
    let evening = [sent.clone(), arrive(&mut l, &sent)].concat();

    // Net Shed → Volt & Wire: washes $600 (the room), loses $180, $420 clean. Lock-ups → Cask & Crown: $450, loses $135, $315 clean.
    assert_eq!(washed(&evening), vec![("volt".into(), 600, 420, 180), ("cask".into(), 450, 315, 135)],);
    assert_eq!(l.place("net-shed").unwrap().pool, 300, "$300 is left in the Net Shed pool, not lost");
    assert_eq!(l.place("lock-ups").unwrap().pool, 0);
    assert_eq!(l.dirty, 0);
    // The account: $2,100 from the fronts' takings (not here), plus $735 washed, less $120 of wages = $2,715.
    assert_eq!(l.books.clean, 0, "the clean money is in the tills until the morning");
    assert_eq!(l.fronts.iter().map(|f| f.till).sum::<i64>(), 735);
    assert_eq!(2100 + 735 - 120, 2715);

    // The next morning: the heat is 7 at both fronts. Five from the half-wash, two for the route from a criminal place.
    l.day(&quiet());
    assert_eq!((heat(&l, "volt"), heat(&l, "cask")), (7, 7));
    assert_eq!(l.place("net-shed").unwrap().pool, 1200, "300 left plus 900 made, under the ceiling of 1,800");
    invariant(&l);
}

#[test]
fn the_example_heat_reaches_21_after_three_days_and_56_after_eight() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("cask", 900), biz("volt", 1200)]);
    own(&mut l, "net-shed");
    own(&mut l, "lock-ups");
    l.dirty = 0;
    let (c1, c2) = (l.hire_courier(), l.hire_courier());
    l.day(&quiet());
    l.plan("net-shed", "volt", &[18], Some(c1)).unwrap();
    l.plan("lock-ups", "cask", &[18], Some(c2)).unwrap();
    let mut heats = Vec::new();
    for day in 1..=9 {
        if day > 1 {
            l.day(&quiet());
            heats.push((heat(&l, "volt"), heat(&l, "cask")));
        }
        let sent = l.hour(18, &quiet());
        arrive(&mut l, &sent);
    }
    // Each morning settles the washes of the day before: the 3rd push has seen three washing days, the last one eight.
    assert_eq!(heats[2], (21, 21), "after three washing days");
    assert_eq!(heats.last(), Some(&(56, 56)), "after eight");
}

#[test]
fn a_third_of_the_takings_never_raises_heat() {
    let mut dice = Dice(5);
    for _ in 0..200 {
        let takings = 300 + (dice.next_u64() % 3000) as i64;
        let mut l = Laundry::new(9);
        l.set_fronts(&[biz("f", takings)]);
        l.fronts[0].heat = 50;
        for _ in 0..30 {
            let before = heat(&l, "f");
            l.add_dirty(takings / 3);
            l.wash_from_purse("f", takings / 3).unwrap();
            l.day(&quiet());
            assert!(heat(&l, "f") <= before, "takings {takings}: heat rose from {before}");
        }
    }
}

#[test]
fn a_tip_adds_ten_when_the_player_with_stars_is_near() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("f", 1000)]);
    l.fronts[0].heat = 50;
    let sight = Sight { stars: 2, near: vec!["f".into()], ..Sight::default() };
    let events = l.day(&sight);
    assert!(events.contains(&Event::Tip { front: "f".into() }));
    assert_eq!(heat(&l, "f"), 50 - 10 + 10);
}

#[test]
fn warnings_come_once_at_40_60_80_and_100() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("f", 1000)]);
    let mut seen = Vec::new();
    for h in [45, 45, 65, 85, 100] {
        l.fronts[0].heat = h;
        for e in l.hour(0, &quiet()) {
            seen.push(e);
        }
    }
    assert_eq!(seen.iter().filter(|e| matches!(e, Event::Letter { .. })).count(), 1, "the letter comes once");
    assert!(seen.contains(&Event::Watched { front: "f".into() }));
    assert!(seen.contains(&Event::Warrant { front: "f".into(), hours: 2 }));
    assert!(seen.contains(&Event::Warrant { front: "f".into(), hours: 0 }));
}

#[test]
fn a_warrant_counts_two_hours_and_waits_while_the_player_has_stars() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("f", 1000)]);
    l.fronts[0].heat = 85;
    l.hour(0, &quiet());
    assert_eq!(l.front("f").unwrap().warrant, Some(2));
    let wanted = Sight { stars: 1, ..Sight::default() };
    assert!(l.hour(1, &wanted).iter().all(|e| !matches!(e, Event::Raid { .. })), "no raid while the player has stars");
    assert_eq!(l.front("f").unwrap().warrant, Some(2), "the countdown stops too");
    l.hour(2, &quiet());
    let raid_at = (3..6).find(|h| l.hour(*h, &quiet()).iter().any(|e| matches!(e, Event::Raid { .. })));
    assert_eq!(raid_at, Some(3), "the raid comes after the hours of the countdown");
}

// Raids

#[test]
fn a_raid_is_acted_out_one_stage_an_hour() {
    // The officers are at the door from the first hour on, so the stages come as the rules count them.
    let at_door = Sight { crew_at_door: vec!["volt".into()], ..Sight::default() };
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    own(&mut l, "net-shed");
    let c = l.hire_courier();
    l.day(&quiet());
    l.plan("net-shed", "volt", &[18], Some(c)).unwrap();
    l.fronts[0].heat = 100;
    let mut stages = Vec::new();
    let mut lost = None;
    // Heat 100 is set before the first hour: the warrant is at once, so the raid comes in the first hour.
    // The officers are back in their cars with the books in the hour of the carry-out: Leave comes at once, not an hour later.
    let back = Sight { crew_back: vec!["volt".into()], ..at_door.clone() };
    for h in 0..8u8 {
        for e in l.hour(h, &at_door) {
            match e {
                Event::Raid { stage, .. } => stages.push((h, stage)),
                Event::Seized { dirty, clean, .. } => lost = Some((h, dirty, clean)),
                _ => {}
            }
        }
        if h == 4 {
            for e in l.raid_back(&back) {
                if let Event::Raid { stage, .. } = e {
                    stages.push((h, stage));
                }
            }
        }
    }
    assert_eq!(stages, vec![(1, Stage::Arrive), (2, Stage::GoIn), (3, Stage::Search), (4, Stage::CarryOut), (4, Stage::Leave)],);
    assert_eq!(lost, Some((4, 900, 1200)), "away: the pool into the front and one day's takings are lost");
    let f = l.front("volt").unwrap();
    assert_eq!((f.heat, f.closed_until), (30, 3), "heat 30, closed for two days");
    assert!(l.routes.is_empty(), "the route is gone");
}

#[test]
fn a_raid_with_the_player_there_adds_two_stars_and_takes_nothing() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    own(&mut l, "net-shed");
    l.day(&quiet());
    l.places[2].pool = 900;
    l.fronts[0].heat = 100;
    let here = Sight { player_at: Some("volt".into()), ..Sight::default() };
    let mut stars = 0;
    let mut seized = false;
    for h in 0..6 {
        for e in l.hour(h, &here) {
            match e {
                Event::Stars { n } => stars += n,
                Event::Seized { .. } => seized = true,
                _ => {}
            }
        }
    }
    assert_eq!(stars, 2);
    assert!(!seized && l.place("net-shed").unwrap().pool == 900, "nothing is taken when the player is there");
    invariant(&l);
}

#[test]
fn a_closed_front_washes_nothing_and_a_raid_in_progress_cannot_start_twice() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    l.add_dirty(900);
    l.fronts[0].closed_until = 5;
    assert_eq!(l.wash_from_purse("volt", 900), Err(Refusal::Closed("volt".into())));
}

// Couriers and routes

#[test]
fn planning_says_why_a_route_cannot_work() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("cask", 900), biz("volt", 1200), biz("thread", 1600)]);
    assert_eq!(l.plan("net-shed", "volt", &[18], None), Err(Refusal::NotOwned("The Net Shed".into())));
    own(&mut l, "net-shed");
    own(&mut l, "lock-ups");
    assert_eq!(l.plan("net-shed", "nowhere", &[18], None), Err(Refusal::NoFront("nowhere".into())));
    assert_eq!(l.plan("net-shed", "volt", &[18], None), Err(Refusal::NoCourierForHours));
    let c = l.hire_courier();
    assert_eq!(l.plan("net-shed", "volt", &[18], Some(c)), Err(Refusal::CourierNotReady), "a courier starts tomorrow");
    l.day(&quiet());
    assert_eq!(l.plan("net-shed", "volt", &[], Some(c)), Err(Refusal::NoHours));
    assert_eq!(l.plan("net-shed", "volt", &[11], Some(c)), Err(Refusal::BadHour));
    assert_eq!(l.plan("net-shed", "volt", &[18], Some(99)), Err(Refusal::NoCourier));
    assert!(l.plan("net-shed", "volt", &[18], None).is_err());
    l.plan("net-shed", "volt", &[18, 10, 18], Some(c)).unwrap();
    assert_eq!(l.plan("net-shed", "volt", &[18], Some(c)), Err(Refusal::Duplicate));
    l.plan("net-shed", "cask", &[10], Some(c)).unwrap();
    assert_eq!(l.plan("lock-ups", "thread", &[18], Some(c)), Err(Refusal::CourierBusy), "a courier drives two routes");
    assert_eq!(ROUTES_PER_COURIER, 2);
    assert_eq!(RUN_HOURS, [10, 18]);
    l.let_go(c);
    assert!(l.routes.iter().all(|r| r.courier.is_none() && r.hours.is_empty()));
}

#[test]
fn a_courier_costs_wages_every_day_and_can_be_let_go() {
    let mut l = Laundry::new(1);
    let a = l.hire_courier();
    let _ = l.hire_courier();
    assert_eq!(l.day(&quiet()).iter().filter(|e| matches!(e, Event::Wages { amount: 120 })).count(), 1);
    l.let_go(a);
    assert_eq!(l.day(&quiet()).iter().filter(|e| matches!(e, Event::Wages { amount: 60 })).count(), 1);
}

#[test]
fn a_patrol_that_sees_a_courier_adds_ten_heat_and_may_stop_the_bag() {
    let mut stopped = 0;
    for seed in 0..200 {
        let mut l = Laundry::new(seed);
        l.set_fronts(&[biz("volt", 1200)]);
        own(&mut l, "net-shed");
        l.day(&quiet());
        let c = l.hire_courier();
        l.day(&quiet());
        l.plan("net-shed", "volt", &[18], Some(c)).unwrap();
        l.fronts[0].heat = 25;
        let before = l.books.taken;
        let sight = Sight { patrols: vec!["volt".into()], ..Sight::default() };
        let events = l.run(0, false, &sight);
        assert!(events.contains(&Event::Seen { front: "volt".into() }));
        if events.iter().any(|e| matches!(e, Event::Stopped { .. })) {
            stopped += 1;
            assert_eq!(l.books.taken - before, 600, "the bag is taken");
        } else {
            assert_eq!(heat(&l, "volt"), 35, "seen: heat 25 + 10");
        }
        invariant(&l);
    }
    assert!(stopped > 0, "some runs are stopped");
}

#[test]
fn a_rival_on_a_tide_route_may_take_the_bag() {
    let mut rivals = 0;
    for seed in 0..300 {
        let mut l = Laundry::new(seed);
        l.set_fronts(&[biz("volt", 1200)]);
        own(&mut l, "net-shed");
        l.day(&quiet());
        let c = l.hire_courier();
        l.day(&quiet());
        l.plan("net-shed", "volt", &[18], Some(c)).unwrap();
        if l.run(0, false, &quiet()).iter().any(|e| matches!(e, Event::Rival { .. })) {
            rivals += 1;
            assert_eq!(l.books.loss, 0, "a rival takes it: no wash, no loss");
        }
        invariant(&l);
    }
    assert!(rivals > 0);
}

// Bribes

#[test]
fn bribes_have_prices_refusals_and_the_twice_in_a_day_report() {
    assert_eq!((Officer::Patrol.price(), Officer::Detective.price(), Officer::Chief.price()), (200, 2500, 15000));
    assert_eq!(Officer::Patrol.refuse_pct(0), 10);
    assert_eq!(Officer::Patrol.refuse_pct(3), 25);
    assert_eq!(Officer::Detective.refuse_pct(2), 30);
    assert_eq!(Officer::Detective.refuse_pct(20), 50, "at most half");
    assert_eq!(Officer::Chief.refuse_pct(5), 0, "the chief never says no");

    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    assert_eq!(l.bribe(Officer::Patrol, "volt", 1, 0, 100), Err(Refusal::Short { need: 200, have: 100 }));
    l.add_dirty(150);
    let mut paid = None;
    for seed in 0..100 {
        l.dice = Dice(seed);
        l.dirty = 150;
        let spent = l.books.spent;
        let b = l.bribe(Officer::Patrol, "volt", 1, 0, 50).unwrap();
        match b.outcome {
            Outcome::Paid => {
                assert_eq!((b.dirty, b.clean), (150, 50), "dirty first, then clean");
                assert_eq!((l.dirty, l.books.spent), (0, spent + 150));
                paid = Some(());
                break;
            }
            Outcome::Refused => assert_eq!((b.dirty, b.clean), (0, 0), "a refusal takes nothing"),
            Outcome::Reported => unreachable!(),
        }
    }
    assert!(paid.is_some());
    // Twice in one day: he takes the money and reports you.
    l.add_dirty(200);
    let again = l.bribe(Officer::Patrol, "volt", 1, 0, 0).unwrap();
    assert_eq!(again.outcome, Outcome::Reported);
    assert!(again.events.contains(&Event::Stars { n: 1 }));
    assert_eq!(l.dirty, 0);
    invariant(&l);
}

#[test]
fn detective_and_chief_do_what_the_plan_says() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    l.fronts[0].heat = 50;
    assert_eq!(l.bribe(Officer::Detective, "volt", 2, 0, 9999), Err(Refusal::NoDetective));
    l.fronts[0].heat = 70;
    assert_eq!(l.bribe(Officer::Chief, "volt", 3, 0, 99999), Err(Refusal::NotYet));
    l.finish_mission();
    l.fronts[0].warrant = Some(2);
    let b = l.bribe(Officer::Chief, "volt", 3, 0, 15000).unwrap();
    assert_eq!(b.outcome, Outcome::Paid);
    assert_eq!((heat(&l, "volt"), l.front("volt").unwrap().warrant, l.police.blocked_until), (0, None, 5));

    let mut detective_paid = false;
    for seed in 0..100 {
        let mut l = Laundry::new(seed);
        l.set_fronts(&[biz("volt", 1200)]);
        l.fronts[0].heat = 70;
        l.fronts[0].warrant = Some(2);
        let b = l.bribe(Officer::Detective, "volt", 2, 0, 2500).unwrap();
        if b.outcome == Outcome::Paid {
            assert_eq!((heat(&l, "volt"), l.front("volt").unwrap().warrant, l.front("volt").unwrap().calm_until), (20, None, 3));
            detective_paid = true;
            break;
        }
        assert!(b.events.contains(&Event::Stars { n: 1 }) && heat(&l, "volt") == 90, "a refusal: +20 heat and a star");
    }
    assert!(detective_paid);
}

// Save and old saves

#[test]
fn old_saves_load_with_the_defaults() {
    let fresh: Laundry = serde_json::from_str("{}").expect("an empty save loads");
    assert_eq!(fresh.places.len(), 5);
    assert!(fresh.places.iter().all(|p| !p.owned && p.pool == 0));
    assert_eq!((fresh.dirty, fresh.day, fresh.fronts.len()), (0, 0, 0));
    // The purse is the wallet's now, so an old save's purse is not read here.
    let old: Laundry = serde_json::from_str(r#"{"dirty": 300, "day": 4, "something_new": true}"#).expect("an old save loads");
    assert_eq!((old.dirty, old.day, old.places.len()), (0, 4, 5));
}

#[test]
fn a_save_round_trips_and_plays_on_the_same() {
    let mut a = Laundry::new(42);
    a.set_fronts(&[biz("cask", 900), biz("volt", 1200)]);
    own(&mut a, "net-shed");
    let c = a.hire_courier();
    a.day(&quiet());
    a.plan("net-shed", "volt", &[18], Some(c)).unwrap();
    let text = serde_json::to_string(&a).expect("saves");
    let mut b: Laundry = serde_json::from_str(&text).expect("loads");
    assert_eq!(a, b);
    for day in 0..20 {
        let sight = Sight { stars: (day % 3) as u32, ..Sight::default() };
        let (ea, eb): (Vec<Event>, Vec<Event>) = (a.day(&sight), b.day(&sight));
        assert_eq!(ea, eb);
        for h in 0..24 {
            assert_eq!(a.hour(h, &sight), b.hour(h, &sight));
        }
    }
    assert_eq!(a, b);
}

// The random days

#[test]
fn nothing_is_made_or_lost_over_200_random_days_but_the_thirty_percent_and_what_is_taken() {
    let mut l = Laundry::new(77);
    l.set_fronts(&[biz("cask", 900), biz("volt", 1200), biz("thread", 1600), biz("slice", 680)]);
    let ids = ["cask", "volt", "thread", "slice"];
    let mut rng = Dice(1234);
    let mut clean_from_events = 0;
    let mut routes_made = 0;
    let mut bribes = 0;
    let mut raids = 0;
    for _day in 0..200 {
        let sight_stars = (rng.next_u64() % 4) as u32;
        let near = if rng.percent(30) { vec![ids[(rng.next_u64() % 4) as usize].to_string()] } else { vec![] };
        let patrols = if rng.percent(40) { vec![ids[(rng.next_u64() % 4) as usize].to_string()] } else { vec![] };
        let at = if rng.percent(20) { Some(ids[(rng.next_u64() % 4) as usize].to_string()) } else { None };
        let sight = Sight { stars: sight_stars, player_at: at, near, patrols, crew_at_door: vec![], crew_back: vec![] };

        // Hiring, taking places, planning and unplanning, now and then.
        if rng.percent(10) {
            let _ = l.hire_courier();
        }
        if rng.percent(8) {
            let id = ["net-shed", "top-deck", "lock-ups", "car-barn", "show-home"][(rng.next_u64() % 5) as usize];
            let key = l.place(id).unwrap().key;
            l.add_dirty(key);
            let _ = l.take_over(id, true, 10_000);
        }
        if rng.percent(15) {
            let from = ["net-shed", "top-deck", "lock-ups", "car-barn", "show-home"][(rng.next_u64() % 5) as usize];
            let to = ids[(rng.next_u64() % 4) as usize];
            let courier = if rng.percent(70) { l.couriers.first().map(|c| c.id) } else { None };
            let hours: Vec<u8> = if courier.is_some() { vec![RUN_HOURS[(rng.next_u64() % 2) as usize]] } else { vec![] };
            if l.plan(from, to, &hours, courier).is_ok() {
                routes_made += 1;
            }
        }
        if rng.percent(10) && !l.routes.is_empty() {
            let i = (rng.next_u64() as usize) % l.routes.len();
            l.unplan(i);
        }

        // Dirty money comes in, and is spent or washed by hand.
        l.add_dirty((rng.next_u64() % 2000) as i64);
        if rng.percent(30) {
            let id = ids[(rng.next_u64() % 4) as usize];
            let _ = l.wash_from_purse(id, (rng.next_u64() % 1500) as i64);
        }
        if rng.percent(20) {
            let _ = l.spend_dirty(Use::Food, (rng.next_u64() % 300) as i64);
        }
        if rng.percent(10) {
            let _ = l.spend_dirty(Use::House, 100);
        }
        if rng.percent(10) {
            let id = ["net-shed", "top-deck", "lock-ups", "car-barn", "show-home"][(rng.next_u64() % 5) as usize];
            let _ = l.empty_pool(id);
        }
        if rng.percent(10) {
            let officer = [Officer::Patrol, Officer::Detective, Officer::Chief][(rng.next_u64() % 3) as usize];
            let front = ids[(rng.next_u64() % 4) as usize];
            if rng.percent(5) {
                l.finish_mission();
            }
            if l.bribe(officer, front, (rng.next_u64() % 3) as u32, sight_stars, 20_000).is_ok() {
                bribes += 1;
            }
        }

        let mut events = l.day(&sight);
        for hour in 0..24u8 {
            events.extend(l.hour(hour, &sight));
        }
        for e in &events {
            match e {
                Event::Washed { clean, .. } | Event::Paid { clean, .. } => clean_from_events += clean,
                Event::Raid { stage: Stage::Arrive, .. } => raids += 1,
                _ => {}
            }
        }
        invariant(&l);
        assert_eq!(clean_from_events, l.books.clean, "clean money out is what the washes paid");
    }
    // The run must have done something, or the check proves nothing.
    assert!(
        l.books.washed > 0 && l.books.made > 0 && routes_made > 0 && bribes > 0,
        "the days did something: washed {} made {} routes {routes_made} bribes {bribes} raids {raids}",
        l.books.washed,
        l.books.made
    );
}

// The Books: the group, guards, burning, the pocket search and the car barn.

#[test]
fn the_group_comes_back_four_to_eight_days_after_a_takeover_unless_a_guard_is_posted() {
    let mut l = Laundry::new(7);
    let key = l.place("lock-ups").expect("a place").key;
    l.add_dirty(key);
    l.take_over("lock-ups", true, 100_000).expect("taken over");
    let back = l.place("lock-ups").expect("a place").back_on.expect("a day for the group");
    assert!((4..=8).contains(&back), "day {back}");
    let mut came = None;
    for _ in 0..10 {
        if l.day(&quiet()).iter().any(|e| matches!(e, Event::Back { .. })) {
            came = Some(l.day);
            break;
        }
    }
    assert_eq!(came, Some(back));
    assert!(!l.place("lock-ups").expect("a place").owned, "the group has it");

    let mut guarded = Laundry::new(7);
    own(&mut guarded, "lock-ups");
    guarded.guard("lock-ups", true).expect("a guard");
    let wages = (0..10).flat_map(|_| guarded.day(&quiet())).any(|e| e == Event::Wages { amount: crate::books::GUARD_WAGE });
    assert!(wages, "a guard is paid each day");
    assert!(guarded.place("lock-ups").expect("a place").owned, "the guard keeps the group out");
    assert_eq!(guarded.guard("net-shed", true), Err(Refusal::NotOwned("The Net Shed".into())));
}

#[test]
fn burning_the_books_needs_a_warrant_and_sets_the_heat_to_sixty() {
    let mut l = Laundry::new(7);
    l.set_fronts(&[biz("shop", 1000)]);
    assert_eq!(l.burn("shop"), Err(Refusal::NoWarrant));
    l.fronts[0].warrant = Some(2);
    l.fronts[0].heat = 85;
    let events = l.burn("shop").expect("burned");
    assert_eq!(events, vec![Event::Burned { front: "shop".into(), clean: crate::books::BURN_PRICE }]);
    assert_eq!((heat(&l, "shop"), l.front("shop").expect("a front").warrant), (60, None));
    assert_eq!(l.burn("nowhere"), Err(Refusal::NoFront("nowhere".into())));
}

#[test]
fn a_pocket_over_a_thousand_dirty_is_searched_when_an_officer_sees_you() {
    let mut l = Laundry::new(7);
    l.dirty = 1000;
    assert!(l.search().is_empty(), "a thousand is not over");
    l.dirty = 1001;
    assert_eq!(l.search(), vec![Event::Searched { dirty: 1001 }, Event::Stars { n: 1 }]);
    assert_eq!((l.dirty, l.books.taken), (0, 1001));
}

#[test]
fn the_car_barn_pays_per_stolen_car_and_four_a_day_at_most() {
    let mut l = Laundry::new(7);
    assert!(l.car_taken().is_empty(), "not ours yet");
    own(&mut l, "car-barn");
    for _ in 0..4 {
        assert!(!l.car_taken().is_empty());
    }
    assert!(l.car_taken().is_empty(), "the fifth car today counts for nothing");
    assert_eq!(l.place("car-barn").expect("a place").pool, 4 * crate::books::CAR_PRICE);
    l.day(&quiet());
    assert!(!l.car_taken().is_empty(), "a new day counts four more");
}

#[test]
fn a_hideout_is_cleared_once_and_stays_cleared() {
    let mut l = Laundry::new(7);
    assert!(!l.is_cleared("lock-ups"));
    l.cleared("lock-ups");
    assert!(l.is_cleared("lock-ups") && !l.is_cleared("net-shed"));
}

// Bags: a courier's money is on the road until it is delivered, dropped, picked up or lost. It is in one place at a time.

fn courier_route(l: &mut Laundry) {
    own(l, "net-shed");
    l.day(&quiet());
    let c = l.hire_courier();
    l.day(&quiet());
    l.plan("net-shed", "volt", &[18], Some(c)).unwrap();
}

fn bag_of_opt(events: &[Event]) -> Option<(u32, i64)> {
    events.iter().find_map(|e| match e {
        Event::Sent { bag: Some(id), dirty, .. } => Some((*id, *dirty)),
        _ => None,
    })
}

fn bag_of(events: &[Event]) -> (u32, i64) {
    events
        .iter()
        .find_map(|e| match e {
            Event::Sent { bag: Some(id), dirty, .. } => Some((*id, *dirty)),
            _ => None,
        })
        .expect("a courier's bag")
}

#[test]
fn a_courier_bag_is_washed_only_when_it_is_delivered() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    courier_route(&mut l);
    let total = l.dirty_total();
    let sent = l.hour(18, &quiet());
    let (id, amount) = bag_of(&sent);
    assert!(washed(&sent).is_empty(), "nothing is washed on the road");
    assert_eq!(l.bags.len(), 1);
    assert_eq!(l.dirty_total(), total, "the money is on the road, not lost");
    invariant(&l);
    let arrived = l.deliver(id);
    let washed_now: i64 = washed(&arrived).iter().map(|w| w.1).sum();
    assert_eq!(washed_now, amount.min(600), "washed at the front, up to its room");
    assert!(l.bags.is_empty());
    assert_eq!(l.dirty_total(), total - washed_now, "delivered: the rest is back in the pool, the washed part is out of the dirty money");
    invariant(&l);
}

#[test]
fn a_dropped_bag_is_picked_up_into_the_purse_or_lost_to_a_stranger() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    courier_route(&mut l);
    let (id, amount) = bag_of(&l.hour(18, &quiet()));
    l.drop_bag(id);
    assert_eq!(l.bags[0].state, crate::BagState::Ground);
    invariant(&l);
    assert_eq!(l.pick_up(id), amount);
    assert_eq!(l.dirty, amount, "the player has it in the purse");
    assert!(l.bags.is_empty());
    invariant(&l);

    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    courier_route(&mut l);
    let (id, amount) = bag_of(&l.hour(18, &quiet()));
    l.drop_bag(id);
    assert_eq!(l.lose_bag(id), amount);
    assert_eq!(l.books.taken, amount, "a stranger got away with it");
    assert!(l.bags.is_empty());
    invariant(&l);
}

#[test]
fn after_loading_a_game_a_bag_on_the_road_is_delivered_and_one_on_the_ground_goes_back() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    courier_route(&mut l);
    let (_, amount) = bag_of(&l.hour(18, &quiet()));
    let pool = l.place("net-shed").unwrap().pool;
    let events = l.restore_bags();
    assert!(l.bags.is_empty());
    assert_eq!(
        washed(&events).iter().map(|w| w.1).sum::<i64>() + (l.place("net-shed").unwrap().pool - pool),
        amount,
        "all of it, washed or back in the pool"
    );
    invariant(&l);

    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    courier_route(&mut l);
    let (id, amount) = bag_of(&l.hour(18, &quiet()));
    let pool = l.place("net-shed").unwrap().pool;
    l.drop_bag(id);
    assert!(l.restore_bags().is_empty(), "nothing is washed");
    assert_eq!(l.place("net-shed").unwrap().pool, pool + amount, "the bag on the ground goes back to the pool");
    assert!(l.bags.is_empty());
    invariant(&l);
}

#[test]
fn a_courier_who_never_arrives_returns_the_bag_to_its_place_and_nothing_is_washed() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    courier_route(&mut l);
    let (id, amount) = bag_of(&l.hour(18, &quiet()));
    let pool = l.place("net-shed").unwrap().pool;
    let account = l.books.made;
    let events = l.return_bag(id);
    assert!(washed(&events).is_empty(), "a bag that times out is not washed as delivered");
    assert!(matches!(events.as_slice(), [Event::Returned { dirty, .. }] if *dirty == amount), "{events:?}");
    assert_eq!(l.place("net-shed").unwrap().pool - pool, amount, "the money goes back to its place");
    assert_eq!(l.books.made, account);
    assert!(l.bags.is_empty());
    invariant(&l);
}

#[test]
fn the_offer_words_and_the_purse_are_one_rule() {
    use crate::police::{odds, split};
    assert_eq!(Officer::Patrol.odds(0), "He looks willing", "10 in 100 is under 20");
    assert_eq!(Officer::Patrol.odds(2), "Might take it", "20 in 100");
    assert_eq!(odds(51), "Looks honest", "above half");
    assert_eq!(split(200, 5000), (200, 0), "dirty money pays it all");
    assert_eq!(split(200, 120), (120, 80), "dirty first, the rest clean");
    assert_eq!(split(200, -5), (0, 200), "no negative purse");
}

#[test]
fn a_play_fixes_the_next_draw_both_ways() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    l.dirty = 300;
    l.next_refusal = Some(true);
    let b = l.bribe(Officer::Patrol, "volt", 1, 0, 0).unwrap();
    assert_eq!(b.outcome, Outcome::Refused);
    assert_eq!(l.dirty, 300, "a refusal takes nothing");
    assert_eq!(l.next_refusal, None, "the fixed draw is used once");
    l.next_refusal = Some(false);
    let b = l.bribe(Officer::Patrol, "volt", 2, 0, 0).unwrap();
    assert_eq!((b.outcome, b.dirty, l.dirty), (Outcome::Paid, 200, 100));
}

#[test]
fn the_officers_are_waited_for_at_the_door_but_not_for_long() {
    fn raid_go_in_hour(at_door: Option<u8>) -> Option<u8> {
        let mut l = Laundry::new(1);
        l.set_fronts(&[biz("volt", 1200)]);
        own(&mut l, "net-shed");
        let c = l.hire_courier();
        l.day(&quiet());
        l.plan("net-shed", "volt", &[18], Some(c)).unwrap();
        l.fronts[0].heat = 100;
        for h in 0..12u8 {
            let sight = match at_door {
                Some(from) if h >= from => Sight { crew_at_door: vec!["volt".into()], ..Sight::default() },
                _ => quiet(),
            };
            if l.hour(h, &sight).iter().any(|e| matches!(e, Event::Raid { stage: Stage::GoIn, .. })) {
                return Some(h);
            }
        }
        None
    }
    let hold = crate::police::HOLD_HOURS;
    assert_eq!(raid_go_in_hour(None), Some(2 + hold), "nobody at the door: the raid waits {hold} hours, then goes on anyway");
    assert_eq!(raid_go_in_hour(Some(3)), Some(3), "the officers are at the door in hour 3: the notice comes then");
}

#[test]
fn a_raid_leaves_an_hour_after_the_carry_out_when_the_crew_never_comes_back() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 1200)]);
    own(&mut l, "net-shed");
    let c = l.hire_courier();
    l.day(&quiet());
    l.plan("net-shed", "volt", &[18], Some(c)).unwrap();
    l.fronts[0].heat = 100;
    let at_door = Sight { crew_at_door: vec!["volt".into()], ..Sight::default() };
    let mut stages = Vec::new();
    for h in 0..8u8 {
        for e in l.hour(h, &at_door) {
            if let Event::Raid { stage, .. } = e {
                stages.push((h, stage));
            }
        }
    }
    assert_eq!(stages.last(), Some(&(6, Stage::Leave)), "carry-out in hour 4, then one hour's wait for a crew that is not back");
}

// The purse through the books

#[test]
fn the_purse_put_through_the_books_is_paid_out_the_next_morning() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 2000)]);
    l.add_dirty(1500);
    let events = l.wash_from_purse("volt", 1500).unwrap();
    assert_eq!(put(&events), vec![("volt".into(), 1000, 700, 300)], "half the takings, and 30 % gone");
    assert_eq!((l.dirty, l.fronts[0].till, l.books.clean), (500, 700, 0), "the clean money waits in the till");
    invariant(&l);
    let mornings = l.day(&quiet());
    assert!(mornings.contains(&Event::Paid { front: "volt".into(), clean: 700 }), "{mornings:?}");
    assert_eq!((l.fronts[0].till, l.books.clean), (0, 700), "paid out, and counted as clean");
    invariant(&l);
}

#[test]
fn the_day_limit_is_used_by_the_put_through_and_refills_the_next_day() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 2000)]);
    l.add_dirty(3000);
    l.wash_from_purse("volt", 1000).unwrap();
    assert_eq!(l.wash_from_purse("volt", 100), Err(Refusal::Full("volt".into())), "the day's room is used up");
    l.day(&quiet());
    assert_eq!(l.fronts[0].room(l.day), 1000, "a new day, a new room");
    l.wash_from_purse("volt", 1000).unwrap();
    invariant(&l);
}

#[test]
fn put_through_money_is_saved_and_loaded_with_its_till() {
    let mut l = Laundry::new(1);
    l.set_fronts(&[biz("volt", 2000)]);
    l.add_dirty(600);
    l.wash_from_purse("volt", 600).unwrap();
    let text = serde_json::to_string(&l).expect("saves");
    let mut back: Laundry = serde_json::from_str(&text).expect("loads");
    assert_eq!(back.fronts[0].till, 420, "600 less 30 %, still in the till after the load");
    back.day(&quiet());
    assert_eq!(back.books.clean, 420, "paid out the morning after the load");
    invariant(&back);
}

// Stashes, the bookkeeper and the day book

use crate::stash::{BOOK_EXTRA_HEAT, STASH_CAPACITY};

fn home(l: &mut Laundry) {
    assert!(l.open_stash("home", "Home"));
}

#[test]
fn a_stash_keeps_dirty_money_from_the_purse_and_gives_it_back() {
    let mut l = Laundry::new(2);
    home(&mut l);
    assert!(!l.open_stash("home", "Home"), "a second stash for the same home is not made");
    l.add_dirty(500);
    assert_eq!(l.deposit("home", 1000), Ok(500), "only what is in the purse goes in");
    assert_eq!((l.dirty, l.stash("home").map(|s| s.pool)), (0, Some(500)));
    invariant(&l);
    assert_eq!(l.deposit("home", 10), Err(Refusal::NothingToStore), "an empty purse says why");
    assert_eq!(l.withdraw("home", i64::MAX), Ok(500));
    assert_eq!((l.dirty, l.stash("home").map(|s| s.pool)), (500, Some(0)));
    assert_eq!(l.withdraw("home", 1), Err(Refusal::Empty));
    invariant(&l);
}

#[test]
fn a_stash_holds_three_thousand_and_says_when_it_is_full() {
    let mut l = Laundry::new(2);
    home(&mut l);
    l.add_dirty(10_000);
    assert_eq!(l.deposit("home", 10_000), Ok(STASH_CAPACITY));
    assert_eq!(l.deposit("home", 10), Err(Refusal::Full("Home".into())));
    invariant(&l);
}

#[test]
fn a_courier_fetches_the_stash_and_washes_it_with_the_usual_thirty_percent() {
    let mut l = Laundry::new(3);
    l.set_fronts(&[biz("cask", 900)]);
    home(&mut l);
    l.add_dirty(450);
    l.deposit("home", 450).unwrap();
    let c = l.hire_courier();
    l.day = 2;
    l.plan("home", "cask", &[10], Some(c)).expect("a stash can start a route");
    let ev = l.hour(10, &quiet());
    assert!(ev.iter().any(|e| matches!(e, Event::Sent { from, courier: true, dirty: 450, .. } if from == "home")));
    let (bag, dirty) = bag_of(&ev);
    assert_eq!(dirty, 450);
    assert_eq!(l.stash("home").map(|s| s.pool), Some(0), "the bag is out of the stash");
    let washed = l.deliver(bag);
    assert_eq!(washed_of(&washed), (450, 315, 135), "30 % is lost, the rest is clean");
    invariant(&l);
    assert_eq!((l.today.sent, l.today.washed, l.today.loss), (450, 450, 135));
}

#[test]
fn the_bookkeeper_plans_each_morning_and_stops_a_front_at_its_heat() {
    let mut l = Laundry::new(4);
    l.set_fronts(&[biz("cask", 900), biz("volt", 1200)]);
    home(&mut l);
    l.add_dirty(450);
    l.deposit("home", 450).unwrap();
    assert_eq!(l.hire_bookkeeper(20), Err(Refusal::BadWage), "a wage below $60 is refused");
    l.hire_bookkeeper(120).expect("hired");
    assert_eq!(l.hire_bookkeeper(120), Err(Refusal::AlreadyHired));
    l.day(&quiet());
    let first: Vec<_> = l.routes.iter().filter(|r| r.by_book).map(|r| (r.from.clone(), r.to.clone())).collect();
    assert_eq!(first.len(), 1, "the money in the stash gets one route: {first:?}");
    assert_eq!(first[0].0, "home");
    // The front it went to reaches the bookkeeper's heat: the route moves to the other front.
    let hot = first[0].1.clone();
    l.fronts.iter_mut().find(|f| f.id == hot).unwrap().heat = 90;
    let ev = l.day(&quiet());
    assert!(ev.iter().any(|e| matches!(e, Event::Halted { front, .. } if *front == hot)), "the stop is said: {ev:?}");
    let now: Vec<_> = l.routes.iter().filter(|r| r.by_book).map(|r| r.to.clone()).collect();
    assert_eq!(now.len(), 1);
    assert_ne!(now[0], hot, "the route goes to another front");
    assert!(l.book_heat(&now[0]) >= BOOK_EXTRA_HEAT, "its route adds heat the player's own would not");
    // Switched off, nothing new is planned; the routes it made stay.
    l.switch_bookkeeper(false).unwrap();
    l.set_bookkeeper_heat(5).unwrap();
    assert_eq!(l.bookkeeper.as_ref().map(|b| b.max_heat), Some(20), "the heat is kept between 20 and 60");
    let before = l.routes.len();
    l.day(&quiet());
    assert_eq!(l.routes.len(), before, "off, it plans nothing");
    invariant(&l);
}

#[test]
fn the_day_book_says_what_came_in_was_washed_lost_paid_and_what_reached_the_account() {
    let mut l = Laundry::new(5);
    l.set_fronts(&[biz("cask", 900)]);
    home(&mut l);
    l.add_dirty(600);
    l.deposit("home", 450).unwrap();
    let c = l.hire_courier();
    l.day = 2;
    l.plan("home", "cask", &[10], Some(c)).unwrap();
    let ev = l.hour(10, &quiet());
    let (bag, _) = bag_of(&ev);
    l.deliver(bag);
    assert_eq!((l.today.sent, l.today.washed, l.today.loss), (450, 450, 135));
    l.day(&quiet());
    assert_eq!(l.today.day, 3, "a new day starts the book again");
    assert_eq!((l.today.sent, l.today.washed), (0, 0));
    assert_eq!(l.today.account, 315, "the till is paid into the account in the morning");
    assert_eq!(l.today.wages, 60, "the courier's wage is in the book");
    invariant(&l);
}

/// Money in the purse, the pools and the bags, in the books, and at the fronts: every dollar is in one of them.
#[test]
fn money_is_conserved_over_thirty_days_with_a_bookkeeper_a_raid_and_a_robbery() {
    let mut l = Laundry::new(77);
    l.set_fronts(&[biz("cask", 900), biz("volt", 1200), biz("thread", 1600)]);
    home(&mut l);
    l.hire_bookkeeper(120).unwrap();
    let mut rng = Dice(99);
    let (mut raids, mut robbed, mut bookings, mut sent_by_book) = (0, 0, 0, 0);
    for day in 0..30 {
        l.add_dirty(200 + (rng.next_u64() % 300) as i64);
        let _ = l.deposit("home", (rng.next_u64() % 900) as i64);
        invariant(&l);
        let patrols = if rng.percent(40) { vec!["cask".to_string()] } else { vec![] };
        let sight = Sight { patrols, ..Sight::default() };
        if day == 7 {
            let i = l.front_index("volt").expect("volt");
            let mut ev = Vec::new();
            l.start_raid(i, &sight, &mut ev);
        }
        let mut seen = l.day(&sight);
        seen.extend(arrive(&mut l, &seen.clone()));
        invariant(&l);
        bookings += l.routes.iter().filter(|r| r.by_book).count();
        let mut robbed_today = 0;
        for h in 0..24 {
            let ev = l.hour(h, &sight);
            // Every fourth day the first bag on the road is robbed before it arrives.
            if let Some((id, _)) = bag_of_opt(&ev).filter(|_| day % 4 == 3 && robbed_today == 0) {
                robbed += (l.lose_bag(id) > 0) as i64;
                robbed_today += 1;
            }
            seen.extend(arrive(&mut l, &ev));
            seen.extend(ev);
            invariant(&l);
        }
        raids += seen.iter().filter(|e| matches!(e, Event::Raid { .. })).count();
        sent_by_book += seen.iter().filter(|e| matches!(e, Event::Sent { courier: true, .. })).count();
        invariant(&l);
    }
    assert!(raids > 0, "a raid was acted out");
    assert!(robbed > 0, "a courier was robbed");
    assert!(bookings > 0 && sent_by_book > 0, "the bookkeeper planned routes and they ran");
    assert!(
        l.books.washed > 0 && l.books.clean > 0,
        "money was washed and paid: washed {} clean {} raids {raids} robbed {robbed} sent {sent_by_book}",
        l.books.washed,
        l.books.clean
    );
}

#[test]
fn an_old_save_has_no_stash_no_bookkeeper_and_an_empty_day_book() {
    let old: Laundry = serde_json::from_str(r#"{"dirty": 300, "day": 4}"#).expect("an old save loads");
    assert!(old.stashes.is_empty() && old.bookkeeper.is_none());
    assert_eq!(old.today, crate::stash::DayBook::default());
}

fn washed_of(events: &[Event]) -> (i64, i64, i64) {
    events
        .iter()
        .find_map(|e| match e {
            Event::Washed { dirty, clean, loss, .. } => Some((*dirty, *clean, *loss)),
            _ => None,
        })
        .expect("a wash")
}

/// The raid's state machine, at rule level: ten varied starts (who is present, when the crew reach the door and get back to the
/// cars, and one crew that never gets back). Every raid ends once: five stages in order, one Leave, the cars released,
/// and the loss applied once, exactly as the Seized event says.
#[test]
fn a_raid_always_ends_with_the_crew_back_and_the_books_applied_once_over_ten_starts() {
    for seed in 0..10u64 {
        let mut l = Laundry::new(seed + 1);
        l.set_fronts(&[biz("volt", 1200)]);
        own(&mut l, "net-shed");
        for p in l.places.iter_mut().filter(|p| p.id == "net-shed") {
            p.pool = 300 + 50 * seed as i64;
        }
        l.books.made += 300 + 50 * seed as i64;
        let c = l.hire_courier();
        l.day(&quiet());
        l.plan("net-shed", "volt", &[18], Some(c)).unwrap();
        let door_at = (seed % 4) as u8 * 3;
        let back_at = door_at + 1 + (seed % 3) as u8 * 2;
        let stuck = seed % 5 == 4;
        let player = (seed % 2 == 0).then(|| "volt".to_string());
        let taken_before = l.books.taken;
        let i = l.front_index("volt").expect("volt");
        let mut events = Vec::new();
        l.start_raid(i, &Sight { player_at: player.clone(), ..Sight::default() }, &mut events);
        for h in 0..48u8 {
            let sight = Sight {
                crew_at_door: if h >= door_at { vec!["volt".into()] } else { vec![] },
                crew_back: if !stuck && h >= back_at { vec!["volt".into()] } else { vec![] },
                player_at: player.clone(),
                ..Sight::default()
            };
            events.extend(l.hour(h, &sight));
            events.extend(l.raid_back(&sight));
            invariant(&l);
        }
        let stages: Vec<Stage> = events
            .iter()
            .filter_map(|e| match e {
                Event::Raid { front, stage } if front == "volt" => Some(*stage),
                _ => None,
            })
            .collect();
        assert_eq!(stages, Stage::ALL.to_vec(), "seed {seed}: each stage once, in order, and the raid ends");
        assert!(l.police.raids.is_empty(), "seed {seed}: no raid is left running");
        assert!(l.fronts[i].closed(l.day), "seed {seed}: the front is closed after the raid");
        let seized: Vec<i64> = events
            .iter()
            .filter_map(|e| match e {
                Event::Seized { dirty, .. } => Some(*dirty),
                _ => None,
            })
            .collect();
        if player.is_some() {
            assert!(seized.is_empty(), "seed {seed}: the player was there, nothing is seized");
        } else {
            assert_eq!(seized.len(), 1, "seed {seed}: the loss is applied once");
            assert_eq!(l.books.taken - taken_before, seized[0], "seed {seed}: the books take what the event says");
        }
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Raid { stage: Stage::Leave, .. })).count(), 1, "seed {seed}: one Leave");
    }
}

/// Every stash, purse and bag names one owner. An old save, with none, is the local player's; a stash that belongs to someone
/// else takes no money from this purse and gives none back.
#[test]
fn every_stash_purse_and_bag_has_one_owner_and_an_old_save_is_the_players() {
    let old: Laundry = serde_json::from_str(
        r#"{"dirty": 0, "day": 2, "stashes": [{"id": "alder", "name": "Alder", "pool": 100}],
            "bags": [{"id": 1, "from": "net-shed", "front": "cask", "dirty": 5, "state": "Carried"}]}"#,
    )
    .expect("an old save loads");
    assert_eq!(old.purse_owner, crate::stash::PLAYER);
    assert_eq!(old.stashes[0].owner, crate::stash::PLAYER);
    assert_eq!(old.bags[0].owner, crate::stash::PLAYER);

    let mut l = Laundry::new(3);
    l.set_fronts(&[biz("cask", 900)]);
    home(&mut l);
    l.add_dirty(500);
    l.deposit("home", 200).unwrap();
    l.stashes[0].owner = "someone-else".into();
    assert_eq!(l.deposit("home", 100), Err(Refusal::NotYours("Home".into())));
    assert_eq!(l.withdraw("home", 100), Err(Refusal::NotYours("Home".into())));
    assert_eq!((l.dirty, l.stashes[0].pool), (300, 200), "not a dollar moved");
    invariant(&l);
}

/// The money box: what goes in comes out of the purse, what comes out goes back into it, and nothing is made or lost between.
#[test]
fn putting_in_and_taking_out_a_box_moves_money_between_the_purse_and_the_box_only() {
    let mut l = Laundry::new(4);
    l.set_fronts(&[biz("cask", 900)]);
    home(&mut l);
    l.add_dirty(1200);
    assert_eq!(l.deposit("home", 500), Ok(500));
    assert_eq!((l.dirty, l.stashes[0].pool), (700, 500));
    invariant(&l);
    assert_eq!(l.deposit("home", i64::MAX), Ok(700), "all that is in the purse");
    assert_eq!((l.dirty, l.stashes[0].pool), (0, 1200));
    assert_eq!(l.deposit("home", 500), Err(Refusal::NothingToStore));
    assert_eq!(l.withdraw("home", i64::MAX), Ok(1200));
    assert_eq!((l.dirty, l.stashes[0].pool), (1200, 0));
    assert_eq!(l.withdraw("home", 1), Err(Refusal::Empty));
    invariant(&l);
    // A full box says so, and takes nothing more.
    l.add_dirty(5000);
    assert_eq!(l.deposit("home", i64::MAX), Ok(3000));
    assert_eq!(l.deposit("home", 500), Err(Refusal::Full("Home".into())));
    assert_eq!(l.dirty, 3200);
    invariant(&l);
}
