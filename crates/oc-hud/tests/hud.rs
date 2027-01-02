//! The rules, the layout at every picture size, and the screens as pictures.
//!
//! Every screen is also written as a PNG to `test-results/smoke/hud`, over the real city when its export has been fetched, with
//! the measured times beside them.

use glam::Vec2;
use oc_city::export::{Bounds, BoxRow, City, Rect, Tile};
use oc_hud::{
    bindings::{
        AIR, Bindings, Brand, CAR, Capture, Caught, Chord, Controls, DOINGS, Did, FOOT, MENU, NONE, RIDE, SIDES, SWIM, Side, WAYS, works_in,
    },
    canvas::{AMBER, Area, BLUE, Canvas, GREEN, LINE, Manner, PANEL, RED, WHITE, cut, letter, width, wrap},
    city_map::{Chart, CityMap, District, Flat, Ground, NORTH, PAD_INK, Patch},
    feed::{Feed, Rank},
    finder::FinderShown,
    gps::{Gps, Roads},
    latch::{Latches, Way},
    pages::{
        Desk, Do, Kind, Look, MapShown, MapView, Nav, Page, Pages, Pictured, Row, SECTIONS, SaveSlot, Section, Sheet, Track, draw_down,
        draw_loading, kind_at, map_places,
    },
    party::{PartyOrder, PartyState},
    settings::{self, Settings},
    tips::{HINT, Moment, TIPS, Tips},
    view::*,
};
use std::{path::Path, time::Instant};

const SIZES: [(i32, i32); 3] = [(320, 180), (480, 270), (640, 360)];

/// 480 m of open ground.
fn bare() -> Tile {
    Tile {
        key: "0,0".into(),
        bounds: Bounds { min_x: -240.0, min_z: -240.0, max_x: 240.0, max_z: 240.0 },
        roads: Vec::new(),
        slabs: Vec::new(),
        flats: Vec::new(),
        boxes: Vec::new(),
        trees: Vec::new(),
        facades: Vec::new(),
        sites: 0,
        props: Vec::new(),
        lamps: Vec::new(),
        signal_poles: Vec::new(),
    }
}

/// Six blocks by six, 80 m each, with houses and four kinds of streets.
fn small_city() -> CityMap {
    let mut tile = bare();
    for i in -3..3i32 {
        let at = i as f32 * 80.0;
        let half = [7.0, 4.0, 5.0][i.unsigned_abs() as usize % 3];
        let kind = [0, 3, 2][i.unsigned_abs() as usize % 3];
        tile.roads.push(Rect { x0: at - half, z0: -240.0, x1: at + half, z1: 240.0, kind });
        tile.roads.push(Rect { x0: -240.0, z0: at - half, x1: 240.0, z1: at + half, kind });
        for j in -3..3 {
            let (x, z) = (at + 40.0, j as f32 * 80.0 + 40.0);
            tile.slabs.push(Rect { x0: x - 32.0, z0: z - 32.0, x1: x + 32.0, z1: z + 32.0, kind: 0 });
            for (dx, w) in [(-14.0, 22.0), (14.0, 18.0)] {
                let size = [w, 20.0, 30.0];
                tile.boxes.push(BoxRow { centre: [x + dx, 10.0, z], size, yaw: 0.0, pitch: 0.0, colour: 0, flags: 0, facade: -1 });
            }
        }
    }
    let mut map = CityMap::of(&City { tiles: vec![tile], parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 }, &Chart::default());
    map.districts = vec![District {
        id: "downtown".into(),
        name: None,
        polygon: vec![[-240.0, -240.0], [240.0, -240.0], [240.0, 240.0], [-240.0, 240.0]],
    }];
    map
}

/// A one-way ring, 200 m a side, driven east, south, west and north again.
fn ring() -> Roads {
    let lane = |from: &str, to: &str, a: [i32; 2], b: [i32; 2]| {
        format!(
            r#"{{"kind":"lane","from":"{from}","to":"{to}","path":[{{"x":{},"z":{}}},{{"x":{},"z":{}}}],"speedLimit":10}}"#,
            a[0], a[1], b[0], b[1]
        )
    };
    let lanes = [
        lane("a", "b", [0, 0], [200, 0]),
        lane("b", "c", [200, 0], [200, 200]),
        lane("c", "d", [200, 200], [0, 200]),
        lane("d", "a", [0, 200], [0, 0]),
    ];
    Roads::parse(format!(r#"{{"lanes":[{}]}}"#, lanes.join(",")).as_bytes()).unwrap()
}

const LONG: &str =
    "Køb blåbærgrød på Ærø Street, then follow the señora to the niño's garage without being seen by anybody at all, ¿de acuerdo?";

/// Every part at its fullest.
fn full(w: i32, h: i32, city_at: Vec2, route: &[Vec2]) -> Shown {
    let bindings = Bindings::default();
    let marks = [
        (Icon::Goal, 60.0, -40.0),
        (Icon::Shop, -25.0, 12.0),
        (Icon::Police, 30.0, 25.0),
        (Icon::Enemy, -12.0, -30.0),
        (Icon::Garage, 300.0, 40.0),
        (Icon::Car, 10.0, 44.0),
    ]
    .map(|(icon, x, z)| Mark { at: city_at + Vec2::new(x, z), icon, far: true });
    let search = Search { at: city_at + Vec2::new(20.0, 10.0), radius: 30.0, wide: 48.0, ink: BLUE };
    Shown {
        map: Some(SmallMap::new(
            Places::of(w, h).map,
            SmallMapInput {
                at: city_at,
                look: Vec2::new(0.4, -0.9),
                face: Vec2::new(1.0, -0.2),
                radius: map_radius(12.0, city_at, Some(search)),
                round: true,
                turning: true,
                contrast: false,
                marks: &marks,
                route: &mut route.iter().copied(),
                route_ink: ROUTE_GOAL,
                search: Some(search),
                grounds: &[],
            },
        )),
        vitals: Some(Vitals { health: 64, armour: 45, flash: false }),
        stars: Stars { lit: 3, dark: false, grey: false, eye: Some(7), seen: false },
        money: Money { cash: dollars(1_234_567), dirty: String::new(), change: "+$250".into(), gain: true },
        gun: Gun { name: "Halberd pump shotgun".into(), count: "8 / 120".into(), warn: false },
        sought: SoughtShown {
            signs: vec![("Red Mote Hatch".into(), true), ("Orange top".into(), false), ("Blue trousers".into(), true)],
            known: true,
            call: None,
        },
        goal: GoalShown {
            text: "Lose the police and bring the van to the harbour garage".into(),
            time: "1:05".into(),
            hurry: false,
            count: "2 / 5".into(),
        },
        notice: NoticeShown { text: "Mission passed".into(), big: true },
        aim: Aim { gap: Some(6), hit: true, kill: false, hurt: vec![(3, 2), (9, 3)], scope: false },
        tip: TipShown {
            title: "Shops".into(),
            text: bindings.say(TIPS[3].text, Side::Keys),
            hint: bindings.say(HINT, Side::Keys),
            tall: false,
            board: Vec::new(),
            page: 0,
        },
        bar: Some(BarShown { text: "A witness calls the police".into(), fill: 60, good: false }),
        ring: None,
        prompt: "F  STEAL THE MOTE HATCH".into(),
        line: LineShown {
            who: "Mrs. Østergård".into(),
            text: "You are late. The car is round the corner, and the keys are in it. Drive carefully!".into(),
        },
        dials: false,
        dash: Some(Dash {
            speed: 128,
            gear: '3',
            shape: 55,
            fuel: Some(40),
            boost: Some(70),
            arrows: (true, false),
            radio: "Sol y Asfalto".into(),
        }),
        flight: Some(FlightShown { height: 1234, climb: -125, heading: 45, power: Some(58), word: "ENGINE OFF", alarm: true }),
        wheel: None,
        veil: 0,
        party: Default::default(),
    }
}

// ---- the layout ---------------------------------------------------------------------------------------------------------

#[test]
fn places_stay_apart_at_every_size() {
    for (w, h) in SIZES {
        let all = Places::of(w, h).all();
        for (i, (name, a)) in all.iter().enumerate() {
            assert!(a.inside(&Area::new(0, 0, w, h)) && a.w > 0 && a.h > 0, "{name} at {w}x{h}: {a:?}");
            for (other, b) in &all[i + 1..] {
                assert!(!a.meets(b), "{name} {a:?} and {other} {b:?} meet at {w}x{h}");
            }
        }
    }
}

#[test]
fn no_part_draws_outside_its_place() {
    let city = small_city();
    let long = || LONG.to_owned();
    for (w, h) in SIZES {
        let base = full(w, h, Vec2::ZERO, &[Vec2::ZERO, Vec2::new(0.0, -80.0), Vec2::new(900.0, -80.0)]);
        let wide = Shown {
            goal: GoalShown { text: long(), ..base.goal.clone() },
            notice: NoticeShown { text: long(), big: true },
            gun: Gun { name: long(), ..base.gun.clone() },
            tip: TipShown { text: long(), ..base.tip.clone() },
            bar: base.bar.clone().map(|b| BarShown { text: long(), ..b }),
            prompt: long(),
            line: LineShown { who: "Somebody with a name".into(), text: long() },
            aim: Aim { gap: Some(40), ..base.aim.clone() },
            ..base.clone()
        };
        let p = Places::of(w, h);
        macro_rules! alone {
            ($($field:ident $place:ident),*) => { $(
                for shown in [&base, &wide] {
                    let one = Shown { $field: shown.$field.clone(), ..Default::default() };
                    let mut c = Canvas::new(w as usize, h as usize);
                    draw(&mut c, &city, &one, None);
                    let dots: Vec<(i32, i32)> = (0..w * h).filter(|i| c.dots[*i as usize * 4 + 3] > 0).map(|i| (i % w, i / w)).collect();
                    assert!(!dots.is_empty(), "{} is not drawn", stringify!($field));
                    // A long hint has a second row.
                    let place = match stringify!($field) {
                        "prompt" => p.words(&one)[1],
                        "sought" => p.sought_at(&one).unwrap(),
                        _ => p.$place,
                    };
                    if let Some((x, y)) = dots.iter().find(|d| !place.holds(d.0, d.1)) {
                        panic!("{} draws at {x}, {y} outside {place:?} at {w}x{h}", stringify!($field));
                    }
                }
            )* };
        }
        alone!(map map, vitals vitals, stars stars, money money, gun gun, sought sought, goal goal, notice notice, aim aim, tip tip, bar bar, prompt prompt, line lines, dash dash, flight flight);
    }
}

/// The HUD in dots on 1280x720, 1920x1080, 2560x1080 and 3440x1440 with each size of the letters.
const SCREENS: [(i32, i32); 9] =
    [(320, 180), (427, 180), (430, 180), (427, 240), (480, 270), (640, 270), (688, 288), (640, 360), (853, 360)];

/// Dials begin at two thirds of the height, or lower: `cab::tests` in the game has where they are in every vehicle.
#[test]
fn before_dials_the_words_stand_over_them_and_leave_nothing_behind() {
    let city = small_city();
    let said = ["", "Over here!", "You are late. The car is round the corner, and the keys are in it. Drive carefully!", LONG];
    let lines = said.map(|t| LineShown { who: "Ann".into(), text: if t == LONG { LONG.repeat(3) } else { t.into() } });
    let bar = |fill| Some(BarShown { text: "WATER IN THE BOAT".into(), fill, good: false });
    let mut all = Vec::new();
    for dials in [true, false] {
        for line in &lines {
            for prompt in ["", "F  GET OFF", LONG] {
                for bar in [None, bar(40)] {
                    all.push(Shown { dials, line: line.clone(), prompt: prompt.into(), bar, ..Default::default() });
                }
            }
        }
    }
    for (w, h) in SCREENS {
        let p = Places::of(w, h);
        let flight = full(w, h, Vec2::ZERO, &[]).flight;
        for (s, flight) in all.iter().flat_map(|s| [(s, None), (s, flight.clone())]) {
            let flies = flight.is_some();
            let places = p.words(&Shown { flight: flight.clone(), ..s.clone() });
            if !s.dials && p.hint(s).len() < 2 {
                assert_eq!(places, [p.bar, p.prompt, p.lines]);
                continue;
            }
            let there = [s.bar.is_some(), !s.prompt.is_empty(), !s.line.text.is_empty()];
            for (i, a) in places.iter().enumerate() {
                if !s.dials && i == 2 {
                    assert_eq!(*a, p.lines, "the words never move for a second row");
                    continue;
                }
                assert_eq!(a.w > 0 && a.h > 0, there[i], "{places:?} at {w}x{h}: {s:?}");
                if !there[i] {
                    continue;
                }
                let deep = if s.dials { h * 5 / 8 - 4 } else { h - 8 };
                assert!(a.inside(&Area::new(4, 4, w - 8, deep)), "{a:?} is over dials or outside at {w}x{h}: {s:?}");
                assert!(places[i + 1..].iter().all(|b| !a.meets(b)), "{places:?} at {w}x{h}");
                for (name, b) in p.all() {
                    // The tip waits for the words, and for a bar under them, but not for the others.
                    let over = i == 2 || i == 0 && a.x < p.aim.x;
                    let gone = ["bar", "prompt", "lines"].contains(&name)
                        || name == "tip" && over
                        || name == "flight" && !flies
                        || name == "sought" && p.sought_at(s).is_none();
                    assert!(gone || !a.meets(&b), "{a:?} on the {name} {b:?} at {w}x{h}: {s:?}");
                }
            }
            // Nothing of a usual hint is lost, whatever else is said.
            for hint in ["F  GET OFF", "F  JUMP OUT WITH THE PARACHUTE"] {
                let s = Shown { prompt: hint.into(), flight: flight.clone(), ..s.clone() };
                let (rows, [_, a, _]) = (p.hint(&s), p.words(&s));
                assert_eq!(rows.join(" ").replace("  ", " "), hint.replace("  ", " "), "{w}x{h}");
                assert!(rows.iter().all(|r| width(r) + 8 <= a.w) && (rows.len() as i32 - 1) * LINE + 12 <= a.h, "{a:?} for {rows:?}");
            }
        }
    }
    // From each to each other: never anything else than what is drawn on an empty picture.
    for (w, h) in [(320, 180), (640, 360)] {
        let fresh: Vec<Canvas> = all
            .iter()
            .map(|s| {
                let mut c = Canvas::new(w, h);
                draw(&mut c, &city, s, None);
                c
            })
            .collect();
        for (i, from) in all.iter().enumerate() {
            // Among those at the dials, among those away from them, and from one to the other with the same words.
            for (j, to) in all.iter().enumerate().filter(|(j, to)| from.dials == to.dials || i % 24 == j % 24) {
                let mut c = fresh[i].clone();
                draw(&mut c, &city, to, Some(from));
                assert!(c.dots == fresh[j].dots, "{from:?} to {to:?} at {w}x{h}");
            }
        }
    }
    // Nothing is drawn again that stays as and where it is.
    let first = Shown { bar: bar(40), ..all[8].clone() };
    assert_eq!((first.dials, first.prompt.as_str(), first.line.text.as_str()), (true, "F  GET OFF", said[1]));
    let again = |to: Shown| draw(&mut Canvas::new(640, 360), &city, &to, Some(&first));
    assert_eq!(again(Shown { bar: bar(41), ..first.clone() }), 1);
    assert_eq!(again(Shown { line: LineShown { who: "Bo".into(), text: "No, here.".into() }, ..first.clone() }), 1);
    assert_eq!(again(Shown { money: Money { cash: "$5".into(), ..Default::default() }, ..first.clone() }), 1);
    assert_eq!(again(Shown { line: lines[2].clone(), ..first.clone() }), 3);
}

/// Words at the dials take the place of the tip, make room for an aircraft's figures and go from under the wheel.
#[test]
fn at_the_dials_the_tip_waits_for_the_words() {
    let city = small_city();
    let wheel = WheelShown { name: "Pistol".into(), ..Default::default() };
    for (w, h) in [(320, 180), (640, 360)] {
        let whole = full(w, h, Vec2::ZERO, &[]);
        let mut all = Vec::new();
        for i in 0..32 {
            let on = |bit: i32| i & bit > 0;
            let line = if on(1) { whole.line.clone() } else { LineShown::default() };
            let tip = if on(2) { whole.tip.clone() } else { TipShown::default() };
            let (flight, wheel) = (whole.flight.clone().filter(|_| on(4)), on(8).then(|| wheel.clone()));
            let (bar, prompt) = (whole.bar.clone().filter(|_| wheel.is_none()), "F  JUMP OUT WITH THE PARACHUTE".into());
            // Under the wheel no tip is shown.
            let tip = if wheel.is_some() { TipShown::default() } else { tip };
            all.push(Shown { line, tip, flight, wheel, bar, prompt, dials: on(16), ..Default::default() });
        }
        let fresh = |s: &Shown, manner: Manner| {
            let mut c = Canvas::new(w as usize, h as usize);
            c.manner = manner;
            draw(&mut c, &city, s, None);
            c
        };
        let plain: Vec<Canvas> = all.iter().map(|s| fresh(s, Manner::default())).collect();
        for (s, before) in all.iter().zip(&plain) {
            // The words, or a bar that a long hint sent under them. The wheel covers all.
            let p = Places::of(w, h);
            assert_eq!(s.over_the_tip(&p), s.wheel.is_none() && p.words(s).iter().any(|a| a.meets(&p.tip)), "{s:?}");
            for (to, after) in all.iter().zip(&plain) {
                let mut c = before.clone();
                draw(&mut c, &city, to, Some(s));
                assert!(c.dots == after.dots, "{s:?} to {to:?} at {w}x{h}");
            }
            if let Some(wheel) = s.wheel.as_ref().map(|_| Places::of(w, h).wheel) {
                assert!(Places::of(w, h).words(s)[1..].iter().all(|a| !wheel.meets(a)), "{s:?}");
            }
        }
        // With high contrast and a solid panel too nothing of the words is anywhere else.
        for (contrast, back) in [(false, 0), (true, 0), (true, 2)] {
            for line in [whole.line.clone(), LineShown { who: "Ann".into(), text: LONG.repeat(3) }] {
                let s = Shown { line, prompt: LONG.into(), bar: whole.bar.clone(), dials: true, ..Default::default() };
                let (c, places) = (fresh(&s, Manner { contrast, back, ..Default::default() }), Places::of(w, h).words(&s));
                for i in (0..w * h).filter(|i| c.dots[*i as usize * 4 + 3] > 0) {
                    assert!(places.iter().any(|a| a.holds(i % w, i / w)), "{}, {} is outside {places:?}", i % w, i / w);
                }
            }
        }
    }
}

/// A long hint takes more rows, sends the bar to the other side and loses whole parts from its end before anything is cut.
#[test]
fn at_the_dials_a_long_hint_is_read_to_its_end() {
    let p = Places::of(320, 180);
    let hint = "R  START THE GHOST OF NUMBER FOUR · F  GET OUT";
    let bar = Some(BarShown { text: "SOMEBODY CALLS THE POLICE".into(), fill: 40, good: false });
    let line = LineShown { who: "Ann".into(), text: LONG.repeat(3) };
    let car = Shown { prompt: hint.into(), dials: true, ..Default::default() };
    let craft = Shown { flight: Some(FlightShown::default()), ..car.clone() };
    let read = |s: &Shown| p.hint(s).join(" ").replace("  ", " ");
    assert_eq!((p.hint(&car).len(), read(&car).as_str()), (3, "R START THE GHOST OF NUMBER FOUR · F GET OUT"));
    assert_eq!((p.hint(&craft).len(), read(&craft).as_str()), (2, "R START THE GHOST OF NUMBER FOUR"));
    // Without parts it is cut.
    assert!(read(&Shown { prompt: LONG.into(), ..craft.clone() }).ends_with('…'));
    for s in [car, craft] {
        // No room for the bar under it: it goes under the words, which have two rows left of four.
        let with = Shown { bar: bar.clone(), line: line.clone(), ..s.clone() };
        let [bar, prompt, lines] = p.words(&with);
        assert_eq!((prompt, p.said(&with).h), (p.words(&s)[1], p.beside().h - p.bar.h - 1));
        assert!(bar.x == lines.x && bar.y > lines.y + lines.h && bar.y + bar.h <= p.aim.y + p.aim.h, "{bar:?} {lines:?}");
        assert!(with.over_the_tip(&p) && Shown { line: LineShown::default(), ..with.clone() }.over_the_tip(&p) && !s.over_the_tip(&p));
        // Under a short one it stands beside the aim.
        let short = Shown { prompt: "F  GET OFF".into(), ..with };
        assert!(p.words(&short)[0].x > p.aim.x && p.said(&short) == p.beside());
    }
}

/// On foot and from behind: a long hint has a second row, on the place of the bar, which goes beside the aim. A short one is as ever.
#[test]
fn away_from_the_dials_a_long_hint_has_a_second_row() {
    let p = Places::of(320, 180);
    let bar = Some(BarShown { text: "SOMEBODY CALLS THE POLICE".into(), fill: 40, good: false });
    let on_foot = |prompt: &str| Shown { prompt: prompt.into(), bar: bar.clone(), ..Default::default() };
    let read = |s: &Shown| p.hint(s).join(" ").replace("  ", " ");
    let short = on_foot("F  GET OFF");
    assert_eq!((p.hint(&short), p.words(&short)), (vec!["F  GET OFF".to_string()], [p.bar, p.prompt, p.lines]));
    let long = on_foot("R  START THE GHOST OF NUMBER FOUR · F  GET OUT");
    assert_eq!((p.hint(&long).len(), read(&long).as_str()), (2, "R START THE GHOST OF NUMBER FOUR · F GET OUT"));
    let [bar, prompt, lines] = p.words(&long);
    assert_eq!((prompt.y, prompt.y + prompt.h, lines), (p.prompt.y - LINE, p.prompt.y + p.prompt.h, p.lines));
    assert!(bar.x > p.aim.x + p.aim.w && bar.h == p.bar.h && bar.y + bar.h < prompt.y, "{bar:?} {prompt:?}");
    // A key stays with its word, at the dials too, and so does one of two words. What only looks like a key does not hold a row back.
    let dials = |prompt: &str| p.hint(&Shown { prompt: prompt.into(), dials: true, ..Default::default() });
    assert_eq!(dials("Bertrand Loom calls · T  PHONE"), ["Bertrand Loom calls ·", "T PHONE"]);
    assert_eq!(dials("Bertrand Loom calls · Pad up  PHONE"), ["Bertrand Loom calls ·", "Pad up PHONE"]);
    assert_eq!(p.hint(&on_foot("30 WEST CORAL GATE  8 MIN · E  WAIT")).join(" "), "30 WEST CORAL GATE 8 MIN · E WAIT");
    // The wheel lies over that place: one row while it is open, and only whole parts of it.
    let wheel = Some(WheelShown { name: "Pistol".into(), ..Default::default() });
    let open = Shown { wheel, bar: None, ..on_foot("F  GET OUT · R  START THE GHOST OF NUMBER FOUR") };
    assert_eq!((p.hint(&open), p.words(&open)), (vec!["F  GET OUT".to_string()], [p.bar, p.prompt, p.lines]));
    // What is too long even for two rows loses whole parts first, and is cut where it has none.
    let two = on_foot("F  GET OUT, IT IS BURNING · E  START THE LONG WAY HOME OVER THE HILLS · V  HIT");
    assert_eq!(read(&two), "F GET OUT, IT IS BURNING");
    let endless = p.hint(&on_foot(LONG));
    assert!(endless.len() == 2 && endless[1].ends_with('…'), "{endless:?}");
}

#[test]
fn the_wheel_fits_and_leaves_nothing_behind() {
    let city = small_city();
    let names = ["Hands", "Melee", "Handguns", "Automatics", "Shotguns", "Rifles", "Heavy", "Thrown"];
    for (w, h) in SIZES {
        let p = Places::of(w, h);
        // Of all that stays on the screen on foot, it touches nothing.
        for other in [p.map, p.vitals, p.stars, p.money, p.gun, p.goal, p.prompt, p.lines, p.dash] {
            assert!(!p.wheel.meets(&other), "{:?} and {other:?} at {w}x{h}", p.wheel);
        }
        let wheel = WheelShown {
            at: 4,
            fields: names.map(|n| (n, true)),
            name: LONG.into(),
            count: "30 / 120, silenced".into(),
            hint: "Wheel down: 2 of 3".into(),
            // The last two on keys with long names.
            keys: ["1", "2", "3", "4", "5", "6", "Mouse back", "Shift+PgDn"].map(String::from),
        };
        let open = Shown { wheel: Some(wheel), ..Default::default() };
        let mut c = Canvas::new(w as usize, h as usize);
        draw(&mut c, &city, &open, None);
        let dots = |c: &Canvas| (0..w * h).filter(|i| c.dots[*i as usize * 4 + 3] > 0).map(|i| (i % w, i / w)).collect::<Vec<_>>();
        let drawn = dots(&c);
        assert!(drawn.len() > 500 && drawn.iter().all(|d| p.wheel.holds(d.0, d.1)), "{w}x{h}");
        draw(&mut c, &city, &Shown::default(), Some(&open));
        assert!(dots(&c).is_empty(), "{w}x{h}");
    }
}

#[test]
fn the_sight_is_round_and_the_gas_lies_under_everything() {
    let city = small_city();
    for (w, h) in SIZES {
        let ink = |c: &Canvas, x: i32, y: i32| c.dots[(y * w + x) as usize * 4 + 3];
        let sight = Shown { aim: Aim { gap: Some(6), scope: true, ..Default::default() }, ..Default::default() };
        let mut c = Canvas::new(w as usize, h as usize);
        draw(&mut c, &city, &sight, None);
        assert_eq!([ink(&c, 0, 0), ink(&c, w - 1, h - 1), ink(&c, 2, h / 2)], [255; 3], "black round it at {w}x{h}");
        // Beside the cross one sees through, near the middle and far from it; the cross itself is open round the red dot.
        for (x, y) in [(h / 10, h / 14), (-h / 4, h / 5), (0, 3)] {
            assert_eq!(ink(&c, w / 2 + x, h / 2 + y), 0, "{x} {y} at {w}x{h}");
        }
        assert_eq!([ink(&c, w / 2, h / 2), ink(&c, w / 2 + h / 5, h / 2), ink(&c, w / 2, h / 2 - h * 2 / 5)], [255; 3]);
        draw(&mut c, &city, &Shown::default(), Some(&sight));
        assert!(c.dots.iter().all(|d| *d == 0), "nothing is left of it at {w}x{h}");
    }
    let (w, h) = (640, 360);
    let gas = |veil: u8, cash: &str| Shown { veil, money: Money { cash: cash.into(), ..Default::default() }, ..Default::default() };
    let mut c = Canvas::new(w, h);
    let thick = [1, 3, 5].map(|veil| {
        draw(&mut c, &city, &gas(veil, "$5"), None);
        let alpha = |x: usize, y: usize| c.dots[(y * w + x) * 4 + 3];
        assert!(alpha(0, h / 2) > alpha(w / 2, h / 2) && alpha(0, h / 2) < 235, "one still sees something");
        alpha(w / 2, h / 2)
    });
    assert!(thick[0] > 0 && thick[0] < thick[1] && thick[1] < thick[2], "{thick:?}");
    // A part that is drawn alone leaves no hole in it.
    assert_eq!(draw(&mut c, &city, &gas(5, "$9"), Some(&gas(5, "$5"))), 1);
    let mut whole = Canvas::new(w, h);
    draw(&mut whole, &city, &gas(5, "$9"), None);
    assert!(c.dots == whole.dots);
}

#[test]
fn with_high_contrast_no_mark_covers_the_player_the_goal_or_the_marker() {
    let at = Vec2::new(500.0, 300.0);
    let mark = |x: f32, z: f32, icon: Icon| Mark { at: at + Vec2::new(x, z), icon, far: icon.stays() };
    // A street full of shops, and the player stands on the goal with the marker beside it.
    let mut marks: Vec<Mark> = (0..121).map(|i| mark((i % 11 - 5) as f32 * 9.0, (i / 11 - 5) as f32 * 9.0, Icon::Shop)).collect();
    marks.extend([mark(1.0, -2.0, Icon::Marker), mark(0.0, 0.0, Icon::Goal)]);
    let clear = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() >= 9 || (a.1 - b.1).abs() >= 9;
    for ((w, h), round) in SIZES.into_iter().flat_map(|size| [(size, true), (size, false)]) {
        let place = Places::of(w, h).map;
        let me = (place.x + place.w / 2, place.y + place.h / 2);
        let shown = |contrast: bool| {
            let input = SmallMapInput {
                at,
                look: NORTH,
                face: NORTH,
                radius: 52.0,
                round,
                turning: false,
                contrast,
                marks: &marks,
                route: &mut std::iter::empty(),
                route_ink: ROUTE_GOAL,
                search: None,
                grounds: &[],
            };
            SmallMap::new(place, input).marks().to_vec()
        };
        let edged = shown(true);
        let first: Vec<Icon> = edged.iter().rev().map(|m| m.2).take(3).collect();
        assert_eq!(first, [Icon::Goal, Icon::Marker, Icon::Shop], "{w}x{h}");
        for (i, (x, y, icon)) in edged.iter().copied().enumerate() {
            assert!(clear((x, y), me), "{w}x{h}: {icon:?} is on the player");
            assert!(edged[..i].iter().all(|o| clear((x, y), (o.0, o.1))), "{w}x{h}: {icon:?} is on another");
            assert!(place.holds(x - 3, y - 3) && place.holds(x + 3, y + 3), "{w}x{h}: {icon:?} at {x}, {y}");
        }
        let goal = edged[edged.len() - 1];
        assert!((goal.0 - me.0).abs().max((goal.1 - me.1).abs()) <= 9, "no further off than it must be: {goal:?}");
        let plain = shown(false);
        let goal = plain[plain.len() - 1];
        assert!(goal.2 == Icon::Goal && !clear((goal.0, goal.1), me), "without the white edges it is where it is");
    }
}

#[test]
fn ground_that_belongs_to_somebody_is_tinted_on_the_small_map() {
    let city = small_city();
    let drawn = |grounds: &[Search]| {
        let map = SmallMapInput {
            at: Vec2::ZERO,
            look: Vec2::NEG_Y,
            face: Vec2::NEG_Y,
            radius: 60.0,
            round: true,
            turning: false,
            contrast: false,
            marks: &[],
            route: &mut std::iter::empty(),
            route_ink: ROUTE_GOAL,
            search: None,
            grounds,
        };
        let mut c = Canvas::new(640, 360);
        let map = Some(SmallMap::new(Places::of(640, 360).map, map));
        draw(&mut c, &city, &Shown { map, ..full(640, 360, Vec2::ZERO, &[]) }, None);
        c.dots
    };
    let bare = drawn(&[]);
    let ground = |x: f32| Search { at: Vec2::new(x, 0.0), radius: 40.0, wide: 0.0, ink: BLUE };
    let tinted = drawn(&[ground(20.0)]).iter().zip(&bare).filter(|(a, b)| a != b).count();
    assert!(tinted > 100, "{tinted}");
    assert!(drawn(&[ground(900.0)]) == bare, "far away");
}

#[test]
fn a_friend_off_the_map_is_at_its_edge_with_their_name() {
    let city = small_city();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-results/smoke/hud");
    std::fs::create_dir_all(&folder).unwrap();
    let friends = [(Vec2::new(900.0, -30.0), 1, "Ben"), (Vec2::new(-40.0, 900.0), 2, "Bartholomew"), (Vec2::new(-900.0, -900.0), 3, "Cy")];
    let inked = |c: &Canvas, number: u8, a: Area| {
        let mine =
            |(i, d): (usize, &[u8])| d == oc_hud::party::ink(number).as_slice() && a.holds((i % c.width) as i32, (i / c.width) as i32);
        c.dots.chunks(4).enumerate().filter(|&d| mine(d)).count()
    };
    for (w, h) in SIZES {
        for round in [true, false] {
            let place = Places::of(w, h).map;
            let input = SmallMapInput {
                at: Vec2::ZERO,
                look: Vec2::NEG_Y,
                face: Vec2::NEG_Y,
                radius: 60.0,
                round,
                turning: false,
                contrast: false,
                marks: &[],
                route: &mut std::iter::empty(),
                route_ink: ROUTE_GOAL,
                search: None,
                grounds: &[],
            };
            let mut c = Canvas::new(w as usize, h as usize);
            let map = Some(SmallMap::new(place, input).with_friends(place, &friends));
            draw(&mut c, &city, &Shown { map, ..Default::default() }, None);
            for (_, number, name) in friends {
                // More than the dot alone: the name is there too, and nothing of either outside the map.
                assert!(inked(&c, number, place) > 45, "{name} {w}x{h} round {round}: {}", inked(&c, number, place));
                assert_eq!(inked(&c, number, place), inked(&c, number, Area::new(0, 0, w, h)), "{name} {w}x{h} round {round}");
            }
            let shape = if round { "round" } else { "square" };
            std::fs::write(folder.join(format!("friends-{shape}-{h}.png")), png(&c)).unwrap();
        }
        let big = MapShown {
            view: MapView { centre: Vec2::ZERO, scale: 2.0 },
            player: Vec2::ZERO,
            face: Vec2::X,
            marks: Vec::new(),
            lines: Vec::new(),
            kinds: Vec::new(),
            focus: None,
            route: Vec::new(),
            route_ink: ROUTE_GOAL,
            search: None,
            grounds: Vec::new(),
            status: String::new(),
            hint: String::new(),
            contrast: false,
            friends: friends.iter().map(|f| (f.0, f.1, f.2.to_owned())).collect(),
        };
        let mut c = Canvas::new(w as usize, h as usize);
        big.draw(&mut c, &city);
        for (_, number, name) in friends {
            assert!(inked(&c, number, Area::new(0, 0, w, h)) > 45, "{name} on the big map {w}x{h}");
        }
        std::fs::write(folder.join(format!("friends-big-{h}.png")), png(&c)).unwrap();
    }
}

#[test]
fn what_no_longer_fits_is_struck_out_and_gives_way_to_the_wheel() {
    let city = small_city();
    let p = Places::of(640, 360);
    let drawn = |fits: bool, known: bool| {
        let sought = SoughtShown { signs: vec![("Orange top".into(), fits)], known, call: None };
        let mut c = Canvas::new(640, 360);
        draw(&mut c, &city, &Shown { sought, ..Default::default() }, None);
        c.dots
    };
    assert!(drawn(true, true) != drawn(false, true) && drawn(true, true) != drawn(true, false));
    let dials = Shown { dials: true, ..Default::default() };
    assert!(p.sought_at(&Shown::default()).is_some() && p.sought_at(&dials).is_none());
}

#[test]
fn the_keys_of_the_car_come_three_times_and_again_when_asked() {
    let mut tips = Tips::default();
    let shown = |t: &mut Tips, at_wheel| t.card(0.5, at_wheel, true, false);
    for _ in 0..3 {
        assert!(!shown(&mut tips, false) && shown(&mut tips, true));
    }
    // Out of the car they go at once, and what was seen is kept with the game.
    let mut tips = Tips::from_json(&tips.to_json());
    assert!(!shown(&mut tips, false) && !shown(&mut tips, true));
    tips.keys();
    assert!(shown(&mut tips, true));
    tips.hide();
    assert!(!shown(&mut tips, true));
    let mut off = Tips::default();
    assert!(!off.card(0.5, true, false, false), "tips are off");
}

#[test]
fn only_what_changed_is_drawn_again() {
    let city = small_city();
    let mut c = Canvas::new(640, 360);
    let first = full(640, 360, Vec2::ZERO, &[]);
    assert_eq!(draw(&mut c, &city, &first, None), 15);
    c.dirty = None;
    assert_eq!(draw(&mut c, &city, &first, Some(&first)), 0);
    assert_eq!(c.dirty, None);
    let next = Shown { money: Money { cash: "$5".into(), ..Default::default() }, ..first.clone() };
    assert_eq!(draw(&mut c, &city, &next, Some(&first)), 1);
    let place = Places::of(640, 360).money;
    assert_eq!(c.dirty, Some((place.y as usize, (place.y + place.h) as usize)));
}

#[test]
fn every_letter_in_use_has_a_shape() {
    let mut text: String = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 .,:;!?'\"-+*/\\()[]%$&#=<>_`…↑↓".into();
    text += "ÆØÅæøåÉéÁáÍíÓóÚúÜüÑñ¿¡";
    text += LONG;
    for t in &TIPS {
        text += &Bindings::default().say(t.text, Side::Keys);
    }
    for d in &DOINGS {
        text += d.name;
        SIDES.iter().for_each(|s| text += &d.first(*s).label());
    }
    let missing: String = text.chars().filter(|c| letter(*c) == letter('\u{1}')).collect();
    assert_eq!(missing, "");
    assert!(wrap(LONG, 100).iter().all(|l| width(l) <= 100));
    assert_eq!(wrap(LONG, 100).join(" "), LONG);
}

// ---- keys ---------------------------------------------------------------------------------------------------------------

fn held(down: &[&'static str], just: &[&'static str], up: &[&'static str]) -> Controls {
    Controls { down: down.to_vec(), just: just.to_vec(), up: up.to_vec() }
}

#[test]
fn the_first_keys_do_not_clash_and_can_be_read() {
    let b = Bindings::default();
    for d in &DOINGS {
        for side in SIDES {
            assert_eq!(b.clashes(d.id, side), Vec::<&str>::new(), "{} {side:?}", d.id);
            assert_eq!(Chord::parse(&d.first(side).to_string()), Ok(d.first(side)));
        }
    }
    let mut did = Did::default();
    let mut b = b;
    b.read(FOOT, [&held(&["W", "Shift", "F"], &["F"], &[]), &held(&["Pad.RT"], &["Pad.RT"], &[])], &mut did, 0.0);
    assert_eq!((did.down.len(), did.just.len()), (4, 2), "{did:?}");
    assert!(did.is("forward") && did.is("run") && did.now("enter") && did.now("fire"));
    b.read(CAR, [&held(&[], &[], &[]), &held(&["Pad.RT"], &["Pad.RT"], &[])], &mut did, 0.0);
    assert_eq!(did.just, ["gas"]);
    b.read(MENU, [&held(&["Escape"], &["Escape"], &[]), &Controls::default()], &mut did, 0.0);
    assert!(did.now("cancel") && did.now("pause") && !did.is("enter"));
    // Shift runs on foot, sprints on a bicycle, and burns the boost of a car that has one.
    let none = Controls::default();
    for (place, does) in [(FOOT, "run"), (SWIM, "run"), (RIDE, "sprint"), (CAR, "boost")] {
        b.read(place, [&held(&["Shift"], &["Shift"], &[]), &none], &mut did, 0.0);
        assert_eq!(did.down.join(" "), does);
    }
    b.read(RIDE, [&none, &held(&["Pad.LB", "Pad.South"], &["Pad.South"], &[])], &mut did, 0.0);
    assert!(did.is("sprint") && did.now("handbrake"), "it hops in a sprint: {did:?}");
    // Two at once: the lamp's button does not change the weapon, and Start with X does not pause.
    b.read(SWIM, [&none, &held(&["Pad.West", "Pad.Left"], &["Pad.Left"], &[])], &mut did, 0.0);
    assert_eq!(did.just, ["gun-lamp"]);
    b.read(CAR, [&none, &held(&["Pad.West", "Pad.Start"], &["Pad.Start"], &[])], &mut did, 0.0);
    assert_eq!(did.just, ["unstick"]);
}

/// What a pad has no button for, and how its player gets there all the same.
const NO_BUTTON: [(&str, &str); 18] = [
    ("forward", "stick"),
    ("back", "stick"),
    ("left", "stick"),
    ("right", "stick"),
    ("wheel", "the button for the next weapon, held"),
    ("ring", "the button for the next weapon in a vehicle, held"),
    ("weapon-1", "wheel"),
    ("weapon-2", "wheel"),
    ("weapon-3", "wheel"),
    ("weapon-4", "wheel"),
    ("weapon-5", "wheel"),
    ("weapon-6", "wheel"),
    ("weapon-7", "wheel"),
    ("weapon-8", "wheel"),
    ("weapon-9", "wheel"),
    ("car-last-weapon", "wheel"),
    ("save", "pause menu"),
    ("load", "pause menu"),
];
/// These are left to the keyboard: comfort, and nothing one needs.
const KEYS_ONLY: [&str; 4] = ["full-screen", "wheel-up", "wheel-down", "click"];

#[test]
fn everything_has_a_key_and_a_way_on_a_pad() {
    for d in &DOINGS {
        let pedal = ["gas", "brake"].contains(&d.id);
        assert_eq!(d.first(Side::Keys).is_none(), pedal, "{}: the pedals are the keys to go forward and back", d.id);
        let without = NO_BUTTON.iter().any(|n| n.0 == d.id) || KEYS_ONLY.contains(&d.id);
        assert_eq!(d.first(Side::Pad).is_none(), without, "{}", d.id);
    }
    assert!(NO_BUTTON.iter().map(|n| n.0).chain(KEYS_ONLY).all(|id| DOINGS.iter().any(|d| d.id == id)));
    // Whatever one does with the hands on foot can be done in all three places where they are free, or it is meant that way.
    let only_on_foot: Vec<_> = DOINGS.iter().filter(|d| d.place == FOOT).map(|d| d.id).collect();
    assert_eq!(only_on_foot, ["crouch", "cover", "eat", "block"]);
}

#[test]
fn a_way_of_moving_has_words() {
    let of = |id: &str| works_in(DOINGS.iter().find(|d| d.id == id).unwrap());
    assert_eq!(of("cover"), "On foot.");
    assert_eq!(of("horn"), "On a bicycle or horse, in a car or boat.");
    assert_eq!((of("phone"), of("map")), (String::new(), String::new()), "everywhere needs no words");
    // One bit each, and none of them the menus.
    assert_eq!(WAYS.iter().fold(MENU, |all, w| all + w.0), MENU | FOOT | CAR | AIR | RIDE | SWIM);
}

/// `docs/CONTROLS.md` lists every doing under the name of the controls page, with its first key and button.
#[test]
fn the_list_of_controls_is_whole() {
    let doc = include_str!("../../../docs/CONTROLS.md");
    let rows: Vec<Vec<&str>> = doc.lines().filter(|l| l.starts_with('|')).map(|l| l.split('|').map(str::trim).collect()).collect();
    let mut missing = Vec::new();
    for d in &DOINGS {
        let named = |label: String, cell: &str| label.is_empty() || cell.contains(&label);
        let [key, pad] = SIDES.map(|s| d.first(s).label());
        let told = |r: &Vec<&str>| r.len() > 4 && r[1] == d.name && named(key.clone(), r[2]) && named(pad.clone(), r[3]);
        if !rows.iter().any(told) {
            missing.push(format!("| {} | {key} | {pad} |", d.name));
        }
    }
    assert!(missing.is_empty(), "docs/CONTROLS.md lacks\n{}", missing.join("\n"));
}

#[test]
fn a_trigger_held_on_getting_out_does_not_shoot() {
    let mut b = Bindings::default();
    let held = ["Pad.RT", "Pad.LT", "Pad.LB", "W"];
    assert_eq!(b.surprises(&held, CAR, FOOT), ["Pad.RT", "Pad.LT"], "gas and brake would fire and aim");
    assert_eq!(b.surprises(&held, FOOT, CAR), ["Pad.LB"], "running would aim out of the window");
    assert_eq!(b.surprises(&held, FOOT, SWIM), Vec::<&str>::new(), "the same there");
    assert_eq!(b.surprises(&["Mouse.Left", "Mouse.Right"], CAR, AIR), Vec::<&str>::new(), "they fire everywhere");
    b.set("fire", Side::Keys, Chord::parse("W").unwrap());
    assert_eq!(b.surprises(&["W"], CAR, FOOT), ["W"], "by the player's own keys");
}

#[test]
fn a_switch_gives_way_to_the_players_key() {
    let of = |keys: serde_json::Value| Bindings::from_json(&serde_json::json!({ "keys": keys })).0;
    let b = of(serde_json::json!({ "phone": "N" }));
    assert_eq!((b.get("next-hour", Side::Keys), b.label("unstick", Side::Keys)), (NONE, "U".into()));
    // On foot only: up in the air the key is still free.
    let b = of(serde_json::json!({ "cover": "U" }));
    assert_eq!((b.get("unstick", Side::Keys), b.label("air-unstick", Side::Keys)), (NONE, "U".into()));
    let b = of(serde_json::json!({ "phone": "N", "next-hour": "T" }));
    assert_eq!(b.label("next-hour", Side::Keys), "T", "one that was put elsewhere stays there");
}

#[test]
fn own_keys_and_buttons_come_back_from_the_file() {
    let path = std::env::temp_dir().join(format!("oc-hud-{}", std::process::id())).join("settings.json");
    let mut own = Bindings::default();
    own.set("enter", Side::Keys, Chord::parse("G").unwrap());
    own.set("enter", Side::Pad, Chord::parse("Pad.West+Pad.South").unwrap());
    own.set("gas", Side::Pad, Chord::parse("Pad.RB").unwrap());
    own.set("horn", Side::Pad, NONE);
    settings::write(&path, &Settings::default(), &own).unwrap();
    let (_, back, problems) = settings::read(&path);
    _ = std::fs::remove_dir_all(path.parent().unwrap());
    assert_eq!((back, problems.len()), (own, 0), "{problems:?}");
}

#[test]
fn two_keys_together_win_over_one() {
    let mut b = Bindings::default();
    let none = Controls::default();
    let mut did = Did::default();
    assert!(b.set("phone", Side::Keys, Chord::parse("Ctrl+F").unwrap()));
    assert!(b.set("crouch", Side::Keys, Chord::parse("Ctrl").unwrap()));
    b.read(FOOT, [&held(&["Ctrl"], &["Ctrl"], &[]), &none], &mut did, 0.0);
    assert!(!did.now("crouch"), "it may still become Ctrl+F");
    b.read(FOOT, [&held(&["Ctrl", "F"], &["F"], &[]), &none], &mut did, 0.0);
    assert_eq!(did.just, ["phone"], "not enter, although F is its key");
    b.read(FOOT, [&held(&[], &[], &["Ctrl"]), &none], &mut did, 0.0);
    assert!(did.just.is_empty(), "letting go after a chord does nothing");
    b.read(FOOT, [&held(&["Ctrl"], &["Ctrl"], &[]), &none], &mut did, 0.0);
    b.read(FOOT, [&held(&[], &[], &["Ctrl"]), &none], &mut did, 0.0);
    assert_eq!(did.just, ["crouch"], "a tap alone counts");

    b.set("horn", Side::Keys, Chord::parse("L").unwrap());
    assert_eq!(b.clashes("horn", Side::Keys), ["Headlights"]);
    assert!(!b.set("up", Side::Keys, Chord::parse("L").unwrap()), "menu keys stay");
    let (again, problems) = Bindings::from_json(&b.to_json());
    assert_eq!(problems, Vec::<String>::new());
    assert!(DOINGS.iter().all(|d| SIDES.iter().all(|s| again.get(d.id, *s) == b.get(d.id, *s))));
}

#[test]
fn a_new_key_is_caught() {
    let none = Controls::default();
    let mut c = Capture::new("horn", Side::Keys);
    assert_eq!(c.step([&none, &held(&["Pad.South"], &["Pad.South"], &[])]), Caught::Waiting);
    assert_eq!(c.step([&held(&["Shift"], &["Shift"], &[]), &none]), Caught::Waiting);
    assert_eq!(c.step([&held(&["Shift", "G"], &["G"], &[]), &none]), Caught::Chord(Chord::parse("Shift+G").unwrap()));
    // Both at once, in whatever order the pad tells them.
    let both = held(&["Pad.South", "Pad.West"], &["Pad.South", "Pad.West"], &[]);
    let mut c = Capture::new("horn", Side::Pad);
    assert_eq!(c.step([&none, &both]), Caught::Chord(Chord::parse("Pad.West+Pad.South").unwrap()));
    // One of those that are held for others counts when it is let go alone.
    let mut c = Capture::new("horn", Side::Pad);
    assert_eq!(c.step([&none, &held(&["Pad.RB"], &["Pad.RB"], &[])]), Caught::Waiting);
    assert_eq!(c.step([&none, &held(&[], &[], &["Pad.RB"])]), Caught::Chord(Chord::parse("Pad.RB").unwrap()));
    let mut c = Capture::new("horn", Side::Pad);
    assert_eq!(c.step([&held(&["Escape"], &["Escape"], &[]), &none]), Caught::Cancelled);
}

/// Every footer and prompt, with the pad in use, names the pad's buttons, and the keys again once a key is pressed.
#[test]
fn every_footer_and_prompt_names_the_pad_while_it_is_in_use() {
    let b = Bindings::default();
    // The footers as the menus write them: placeholders, said for the side that is in use.
    let footers = [
        "{accept}: choose  {cancel}: back",
        "Left, right: change  {cancel}: back",
        "{accept}: change  {clear}: clear  {cancel}: back  {page-up}, {page-down}: page",
        "{accept}: yes  {cancel}: no",
    ];
    let keys_words = ["Enter", "Esc", "Space", "Shift", "Ctrl", "Mouse", "Wheel", "Arrows", "WASD", "Click", "PageUp", "PageDown"];
    for footer in footers {
        let pad = b.say(footer, Side::Pad);
        assert!(keys_words.iter().all(|w| !pad.contains(w)), "the pad footer names a key: {pad}");
        assert!(!pad.contains('{'), "every placeholder is named: {pad}");
    }
    assert_eq!(b.say(footers[0], Side::Pad), "A: choose  B: back");
    assert_eq!(b.say(footers[0], Side::Keys), "Enter: choose  Esc: back", "back again after a key press");
    // The footers of photo mode, the map and the rebinding note: the same placeholders, and the pad's names on a pad.
    let photo = "Sticks: move, look  {zoom-out}, {zoom-in}: down, up  Pad up, down: change  {accept}: picture  {clear}: hide  {legend}: reset  {cancel}: back";
    let map = "{accept}: mark  {legend}: list  {zoom-out} {zoom-in}: zoom  {mark-before} {mark-after}: next  {cancel}: back";
    let rebind = "Press a pad button for \"Jump\". {pause} stops.";
    for footer in [photo, map, rebind] {
        let pad = b.say(footer, Side::Pad);
        assert!(keys_words.iter().all(|w| !pad.contains(w)), "the pad names a key: {pad}");
        assert!(!pad.contains('{'), "every placeholder is named: {pad}");
    }
    assert_eq!(b.say(rebind, Side::Pad), "Press a pad button for \"Jump\". Start stops.");
    assert_eq!(b.say(map, Side::Pad), "A: mark  Y: list  LT RT: zoom  LB RB: next  B: back");
    assert!(b.say(photo, Side::Pad).starts_with("Sticks: move, look  LT, RT: down, up  Pad up, down: change  A: picture"));
    // The prompts other systems write with the first keys, as the player's own: E, F, Space.
    assert_eq!(b.rekey("E  TALK TO AGATHA", Side::Pad, FOOT), "B  TALK TO AGATHA");
    assert_eq!(b.rekey("Space  CLIMB", Side::Pad, FOOT), "A  CLIMB");
    assert_eq!(b.rekey("HOLD F  JACK THE VAN", Side::Pad, FOOT), "HOLD Y  JACK THE VAN");
    assert_eq!(b.rekey("E  TALK TO AGATHA", Side::Keys, FOOT), "E  TALK TO AGATHA", "the keys' own prompt stays as written");
}

#[test]
fn hints_name_the_players_own_keys() {
    let mut b = Bindings::default();
    assert_eq!(b.rekey("F  GET IN", Side::Keys, FOOT), "F  GET IN");
    assert_eq!(b.rekey("HOLD F  JACK THE VAN", Side::Pad, FOOT), "HOLD Y  JACK THE VAN");
    b.set("enter", Side::Keys, Chord::parse("G").unwrap());
    assert_eq!(b.rekey("F  GET IN", Side::Keys, FOOT), "G  GET IN");
    assert_eq!(b.rekey("A shop, closed", Side::Keys, FOOT), "A shop, closed");
    assert_eq!(b.rekey("F  STEAL · E  RIDE ALONG", Side::Keys, FOOT), "G  STEAL · E  RIDE ALONG");
    assert_eq!(b.rekey("E  ASK TO STOP · F  GET OUT", Side::Pad, CAR), "B  ASK TO STOP · Y  GET OUT");
    assert_eq!(b.rekey("Closed · E  LOOK", Side::Pad, FOOT), "Closed · B  LOOK");
    let dog = "PRESS E FAST TO SHAKE OFF THE DOG  30 %     R  GIVE UP";
    assert_eq!(b.rekey(dog, Side::Keys, FOOT), dog);
    assert_eq!(b.rekey(dog, Side::Pad, FOOT), "PRESS B FAST TO SHAKE OFF THE DOG  30 %     X  GIVE UP");
    assert_eq!((b.rekey("E  SKIP", Side::Keys, AIR), b.rekey("E  SKIP", Side::Pad, AIR)), ("R  SKIP".into(), "B  SKIP".into()));
    assert_eq!(b.rekey("{interact}  TALK · {enter}  GET OUT", Side::Pad, AIR), "B  TALK · Y  GET OUT");
    assert_eq!(b.rekey("E  TALK · {enter}  GET OUT", Side::Pad, CAR), "B  TALK · Y  GET OUT");
    assert_eq!(b.say("{enter} and {save}{", Side::Pad), "Y and F5{", "no pad button: the key is named");
    assert_eq!(b.say("Hold {wheel}", Side::Pad), "Hold Pad right", "held, the button for the next weapon opens the wheel");
}

#[test]
fn a_text_means_what_the_player_does_now() {
    let b = Bindings::default();
    let says = |text: &str, side: Side, place: u8| b.say_in(text, side, place);
    let on_a_pad = [
        ("{forward} and {back}", FOOT, "Stick up and Stick down"),
        ("{forward} and {back}", CAR, "RT and LT"),
        ("{forward} and {back}", RIDE, "Stick up and Stick down"),
        ("{crouch} dives", SWIM, "RB dives"),
        ("{crouch}", FOOT, "L3"),
        ("{run}, {aim}, {fire}", RIDE, "LB, LT, RT"),
        ("{aim}, {fire}, {interact}", AIR, "X, A, B"),
        ("Hold {wheel}", CAR, "Hold Pad left"),
        ("{look-behind}", CAR, "R3"),
    ];
    for (text, place, shown) in on_a_pad {
        assert_eq!(says(text, Side::Pad, place), shown, "{text} in {place}");
    }
    assert_eq!(says("{forward}, {crouch}", Side::Keys, SWIM), "W, C");
    assert_eq!(b.rekey("F  GET OFF · SPACE  JUMP", Side::Pad, RIDE), "Y  GET OFF · A  JUMP");
}

#[test]
fn hints_name_the_buttons_of_the_pad_in_use() {
    let mut b = Bindings::default();
    assert_eq!(b.say("{move} walks, {look} looks", Side::Keys), "WASD walks, Mouse looks");
    b.brand = Brand::of(Some(0x054c));
    assert_eq!(b.rekey("F  GET IN · E  TALK", Side::Pad, FOOT), "Triangle  GET IN · Circle  TALK");
    assert_eq!(b.say("{move} walks, {accept} chooses", Side::Pad), "Left stick walks, Cross chooses");
    assert_eq!((Brand::of(None), Brand::of(Some(0x057e))), (Brand::Xbox, Brand::Nintendo));
}

#[test]
fn an_aircraft_has_keys_of_its_own() {
    let mut b = Bindings::default();
    let mut did = Did::default();
    b.read(AIR, [&held(&["Space", "E"], &["E"], &[]), &held(&["Pad.West"], &["Pad.West"], &[])], &mut did, 0.0);
    assert!(did.is("fly-up") && did.now("fly-right") && did.is("air-aim"), "{did:?}");
    assert!(!did.is("jump") && !did.is("interact") && !did.is("handbrake"));
    // X with the left thumb is something else.
    b.read(CAR, [&Controls::default(), &held(&["Pad.West", "Pad.Left"], &["Pad.Left"], &[])], &mut did, 0.0);
    assert_eq!(did.just, ["signal-left"]);
}

#[test]
fn a_pad_hides_a_tip_and_shows_the_car_keys_with_x() {
    let mut b = Bindings::default();
    let mut did = Did::default();
    // X and B hide the tip on foot; X and Y show the car's keys in a car.
    b.read(FOOT, [&Controls::default(), &held(&["Pad.West", "Pad.East"], &["Pad.East"], &[])], &mut did, 0.0);
    assert_eq!(did.just, ["hide-tip"], "{did:?}");
    b.read(CAR, [&Controls::default(), &held(&["Pad.West", "Pad.North"], &["Pad.North"], &[])], &mut did, 0.0);
    assert_eq!(did.just, ["car-keys"], "{did:?}");
}

#[test]
fn one_press_runs_aims_and_crouches_until_the_next() {
    let mut l = Latches::default();
    let foot = Way { place: FOOT, moves: true, lets_go: false };
    let mut step = |ids: &[&'static str], way: Way, wants: [bool; 3]| {
        let mut did = Did { down: ids.to_vec(), just: ids.to_vec() };
        l.step(&mut did, way, wants);
        did
    };
    assert!(step(&["run"], foot, [true; 3]).is("run"));
    assert!(step(&[], foot, [true; 3]).is("run"), "let go, and still running");
    assert!(!step(&[], Way { moves: false, ..foot }, [true; 3]).is("run"), "standing still ends it");
    assert!(!step(&[], foot, [true; 3]).is("run"));
    assert!(step(&["crouch"], foot, [true; 3]).now("crouch"));
    assert!(step(&[], foot, [true; 3]).is("crouch"));
    assert!(!step(&["jump"], foot, [true; 3]).is("crouch"), "up to jump");
    step(&["aim"], foot, [true; 3]);
    assert!(step(&[], foot, [true; 3]).is("aim"));
    assert!(!step(&["aim"], foot, [true; 3]).is("aim"), "the second press ends it");
    let car = Way { place: CAR, ..foot };
    assert!(step(&["car-aim"], car, [true; 3]).is("car-aim"));
    let air = Way { place: AIR, ..foot };
    assert!(step(&["air-aim"], air, [true; 3]).is("air-aim") && step(&[], air, [true; 3]).is("air-aim"));
    assert!(!step(&["air-aim"], air, [true; 3]).is("air-aim"));
    assert!(!step(&[], foot, [true; 3]).is("aim"), "getting out ends it");
    let ride = Way { place: RIDE, ..foot };
    assert!(step(&["sprint"], ride, [true; 3]).is("sprint") && step(&[], ride, [true; 3]).is("sprint"), "on a bicycle too");
    assert!(!step(&[], foot, [true; 3]).is("run"), "but not on the feet after it");
    assert!(step(&["run"], foot, [false; 3]).is("run") && !step(&[], foot, [false; 3]).is("run"), "held as usual");
}

#[test]
fn comfort_settings_are_kept_and_put_right() {
    let (s, _, problems) = settings::parse(r#"{"settings":{"text":9,"dead":0,"colours":7,"hidden":["Shop","Goal","Dragons"]}}"#);
    assert_eq!((s.text, s.dead, s.colours, problems.len()), (2, 1, 2, 0), "{problems:?}");
    assert_eq!(s.hidden, ["Shop"], "a goal cannot be hidden");
    assert!(s.hides("Shop") && !s.hides("Bus stop"));
}

#[test]
fn a_bad_settings_file_costs_nothing_else() {
    let text = r#"{"settings":{"picture":99,"volume":200,"mouse":0,"limit":7,"invert":true},
        "controls":{"keys":{"horn":"G","enter":"Pad.A","nothing":"X","jump":7},"pad":{"horn":"Pad.LB+Pad.South"}}}"#;
    let (s, b, problems) = settings::parse(text);
    assert_eq!((s.picture, s.volume, s.mouse, s.limit, s.invert, s.subtitles), (2, 10, 1, 2, true, true));
    assert_eq!((b.label("horn", Side::Keys), b.label("horn", Side::Pad)), ("G".into(), "LB+A".into()));
    assert_eq!((b.label("enter", Side::Keys), problems.len()), ("F".into(), 3), "{problems:?}");
    let (s, ..) = settings::parse(r#"{"settings":{"quality":9,"outline":true}}"#);
    assert_eq!((s.quality, s.outline, s.picture), (2, true, 2));
    // A file from before there was Auto keeps its quality; a new one keeps both.
    assert!(!s.auto && Settings::default().auto);
    let (s, ..) = settings::parse(r#"{"settings":{"quality":0,"auto":true}}"#);
    assert_eq!((s.quality, s.auto), (0, true));
    let (s, ..) = settings::parse(r#"{"settings":{"foot_view":9,"car_view":9}}"#);
    assert_eq!((s.foot_view, s.car_view), (settings::VIEWS.0 - 1, settings::VIEWS.1 - 1));
    let odd = r#"{"settings":{"radio":300,"invert":true,"voices":"loud","subtitles":false,"mouse":4,"of tomorrow":1}}"#;
    let (s, _, problems) = settings::parse(odd);
    assert_eq!(s, Settings { invert: true, subtitles: false, mouse: 4, ..Settings::default() }, "one bad value costs only itself");
    assert_eq!(problems.len(), 2, "{problems:?}");
    let (s, _, problems) = settings::parse("{ broken");
    assert_eq!((s, problems.len()), (Settings::default(), 1));
}

// ---- the route ----------------------------------------------------------------------------------------------------------

#[test]
fn routes_keep_to_one_way_lanes() {
    let roads = ring();
    let ahead = roads.plan(Vec2::new(50.0, 2.0), None, Vec2::new(150.0, 0.0)).unwrap();
    assert!((ahead.length() - 100.0).abs() < 6.0, "{}", ahead.length());
    let round = roads.plan(Vec2::new(150.0, 2.0), None, Vec2::new(50.0, 0.0)).unwrap();
    assert!((round.length() - 700.0).abs() < 12.0, "{}", round.length());
    assert!(Roads::default().plan(Vec2::ZERO, None, Vec2::ONE).is_none());
}

#[test]
fn the_route_shrinks_is_planned_again_and_ends() {
    let roads = ring();
    let mut gps = Gps::default();
    let mission = Some(Vec2::new(200.0, 150.0));
    assert!(!gps.step(&roads, Vec2::new(10.0, 0.0), None, mission, 0.0));
    let whole = gps.route.as_ref().unwrap().left();
    gps.step(&roads, Vec2::new(110.0, 0.0), None, mission, 1.0);
    assert!((whole - gps.route.as_ref().unwrap().left() - 100.0).abs() < 2.0);
    // The player's own marker goes first, and is reached.
    gps.marker = Some(Vec2::new(150.0, 200.0));
    gps.step(&roads, Vec2::new(110.0, 0.0), None, mission, 2.0);
    assert!(gps.describe().starts_with("Marker, "), "{}", gps.describe());
    // Straight across the block: off the line, so there is a new one.
    gps.step(&roads, Vec2::new(195.0, 120.0), None, mission, 4.0);
    assert!((gps.route.as_ref().unwrap().left() - 130.0).abs() < 10.0);
    assert!(gps.step(&roads, Vec2::new(152.0, 199.0), None, mission, 5.0));
    assert_eq!(gps.marker, None);
    gps.step(&roads, Vec2::new(152.0, 199.0), None, None, 6.0);
    assert_eq!((gps.route.is_none(), gps.describe()), (true, String::new()));
}

#[test]
fn a_marker_beside_the_player_stays_while_the_map_is_open() {
    let (roads, here) = (ring(), Vec2::new(152.0, 199.0));
    let mut gps = Gps::default();
    (gps.marker, gps.on_map) = (Some(Vec2::new(150.0, 200.0)), true);
    for now in [0.0, 0.1, 5.0] {
        assert!(!gps.step(&roads, here, None, None, now));
        assert_eq!((gps.marker.is_some(), gps.describe().as_str()), (true, "Marker, here"));
    }
    gps.on_map = false;
    assert!(gps.step(&roads, here, None, None, 5.1), "told once the map is closed");
    assert_eq!((gps.marker, gps.describe()), (None, String::new()));
    assert!(!gps.step(&roads, here, None, None, 5.2), "and only once");
    // One further off is not reached by closing the map.
    (gps.marker, gps.on_map) = (Some(Vec2::new(50.0, 0.0)), true);
    gps.step(&roads, here, None, None, 7.0);
    gps.on_map = false;
    assert!(!gps.step(&roads, here, None, None, 7.1));
    assert!(gps.marker.is_some() && gps.route.is_some(), "{}", gps.describe());
}

#[test]
fn the_way_back_to_a_goal_is_shown_again() {
    let roads = ring();
    let mut gps = Gps::default();
    let mission = Some(Vec2::new(150.0, 0.0));
    gps.step(&roads, Vec2::new(50.0, 0.0), None, mission, 0.0);
    gps.step(&roads, Vec2::new(145.0, 0.0), None, mission, 5.0);
    assert_eq!((gps.route.is_none(), gps.describe().as_str()), (true, "Goal, here"));
    // Round the corner is still there; two streets on, with the police behind, is not.
    gps.step(&roads, Vec2::new(195.0, 0.0), None, mission, 10.0);
    assert!(gps.route.is_none());
    gps.step(&roads, Vec2::new(200.0, 120.0), None, mission, 15.0);
    assert!(gps.route.as_ref().is_some_and(|r| r.left() > 500.0), "{}", gps.describe());
}

// ---- pages --------------------------------------------------------------------------------------------------------------

fn saves() -> Vec<SaveSlot> {
    [("3", "Day 4, 16:20", "$12,480", true), ("2", "Day 3, 09:05", "$6,100", true), ("1", "Day 1, 11:00", "damaged", false)]
        .map(|(id, text, right, good)| SaveSlot { id: id.into(), text: text.into(), right: right.into(), good })
        .to_vec()
}

/// The hints as the help page has them.
fn hints() -> Vec<(String, String)> {
    TIPS.iter().map(|t| (t.title.to_owned(), Bindings::default().say(t.text, Side::Keys))).collect()
}

#[test]
fn pages_open_change_things_and_close() {
    let (mut settings, mut bindings, saves) = (Settings::default(), Bindings::default(), saves());
    let mut pages = Pages::default();
    macro_rules! press {
        ($nav:expr, $saves:expr) => {
            pages.press($nav, &mut Desk { settings: &mut settings, bindings: &mut bindings, saves: $saves, no_save: "" })
        };
    }
    pages.show(Page::Title);
    assert_eq!(press!(Nav::Accept, &[]), Some(Do::NewGame), "nothing to continue");
    assert_eq!(press!(Nav::Accept, &saves), Some(Do::Continue));
    assert_eq!(press!(Nav::Cancel, &saves), None, "the title stays");
    press!(Nav::Down, &saves);
    assert_eq!(press!(Nav::Accept, &saves), Some(Do::NewGame));
    press!(Nav::Down, &saves);
    press!(Nav::Accept, &saves);
    assert_eq!(pages.open(), Some(Page::Load));
    press!(Nav::Down, &saves);
    assert_eq!(press!(Nav::Accept, &saves), Some(Do::Load("2".into())));
    press!(Nav::Cancel, &saves);
    press!(Nav::Down, &saves);
    assert_eq!(press!(Nav::Accept, &saves), Some(Do::Intro));

    pages.close_all();
    pages.show(Page::Pause);
    pages.show(Page::Section(Section::Picture));
    assert_eq!(press!(Nav::Less, &saves), Some(Do::Changed));
    assert_eq!(settings.picture, 1);
    press!(Nav::Accept, &saves);
    press!(Nav::Accept, &saves);
    assert_eq!(settings.picture, 0, "round and round");
    assert_eq!(press!(Nav::Less, &saves), None, "already the smallest");
    assert_eq!(press!(Nav::Cancel, &saves), None);
    assert_eq!(press!(Nav::Cancel, &saves), Some(Do::Resume));
    assert_eq!(pages.open(), None);

    pages.show(Page::Controls);
    press!(Nav::Accept, &saves);
    assert!(pages.capture.is_some());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &saves, no_save: "" };
    assert_eq!(pages.caught(Caught::Chord(Chord::parse("I").unwrap()), &mut desk), Some(Do::Changed));
    assert_eq!((bindings.label("forward", Side::Keys), pages.capture.is_none()), ("I".into(), true));
}

/// Opens a page over the pause menu, or that menu itself, and points at the row with this text.
fn paused_at(page: Page, text: &str, desk: &Desk) -> Pages {
    let mut pages = Pages::default();
    pages.show(Page::Pause);
    if page != Page::Pause {
        pages.show(page);
    }
    let row = pages.sheet(desk).unwrap().rows.iter().position(|r| r.text == text).unwrap();
    pages.point(row, None);
    pages
}

#[test]
fn what_loses_the_game_is_asked_first() {
    let (mut settings, mut bindings, saves) = (Settings::default(), Bindings::default(), saves());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &saves, no_save: "" };
    let rows = [
        (Page::Pause, "Main menu", Do::ToTitle),
        (Page::Pause, "Quit", Do::Quit),
        (Page::Load, "Day 3, 09:05", Do::Load("2".into())),
        (Page::Settings, "All back to normal", Do::Changed),
    ];
    for (page, text, order) in rows {
        let mut pages = paused_at(page, text, &desk);
        assert_eq!(pages.press(Nav::Accept, &mut desk), None, "{text}");
        assert!(pages.sheet(&desk).unwrap().note.contains("Press again"), "{text}");
        assert_eq!(pages.press(Nav::Accept, &mut desk), Some(order), "{text}");
    }
}

#[test]
fn a_question_is_over_when_the_player_goes_elsewhere_or_back() {
    let (mut settings, mut bindings) = (Settings::default(), Bindings::default());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &[], no_save: "" };
    let mut pages = paused_at(Page::Pause, "Quit", &desk);
    let quit = pages.sheet(&desk).unwrap().chosen;
    // By the keys and back again.
    for nav in [Nav::Accept, Nav::Up, Nav::Down, Nav::Accept] {
        assert_eq!(pages.press(nav, &mut desk), None);
    }
    // Back is a no, and the menu stays.
    assert_eq!((pages.press(Nav::Cancel, &mut desk), pages.open()), (None, Some(Page::Pause)));
    assert_eq!(pages.sheet(&desk).unwrap().note, "");
    // By the mouse. Lying still on the row it changes nothing.
    pages.press(Nav::Accept, &mut desk);
    pages.point(quit, None);
    assert_ne!(pages.sheet(&desk).unwrap().note, "");
    pages.point(quit - 1, None);
    pages.point(quit, None);
    assert_eq!(pages.sheet(&desk).unwrap().note, "");
    assert_eq!(pages.press(Nav::Accept, &mut desk), None, "it asks anew");
    // Closed and opened again.
    pages.close_all();
    pages.show(Page::Pause);
    pages.point(quit, None);
    assert_eq!(pages.press(Nav::Accept, &mut desk), None);
    assert_eq!(pages.press(Nav::Cancel, &mut desk), None);
    assert_eq!(pages.press(Nav::Cancel, &mut desk), Some(Do::Resume), "the next one leaves");
}

#[test]
fn every_page_names_the_key_back_on_both_sides() {
    let (mut settings, mut bindings, saves) = (Settings::default(), Bindings::default(), saves());
    let desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &saves, no_save: "" };
    let pages = [Page::Load, Page::Pause, Page::Settings, Page::Controls, Page::Record, Page::Help];
    for page in pages.into_iter().chain(SECTIONS.map(Page::Section)) {
        for (side, back) in [(Side::Keys, "Esc: back"), (Side::Pad, "B: back")] {
            let mut pages = Pages::default();
            pages.side = side;
            pages.show(page);
            let sheet = pages.sheet(&desk).unwrap();
            assert!(sheet.hint.contains(back), "{page:?}: {}", sheet.hint);
            for (w, h) in SIZES {
                assert!(width(&sheet.hint) <= sheet.places(w, h).hint.w, "{page:?} at {w}x{h}: {}", sheet.hint);
            }
        }
    }
}

#[test]
fn the_list_beside_the_map_has_room_for_every_name() {
    for (w, h) in SIZES {
        let side = map_places(w, h).1;
        for (icon, name) in ICONS {
            assert_eq!(cut(name, side.w - 18), name, "{icon:?} at {w}x{h}");
        }
    }
}

#[test]
fn a_page_opens_at_the_first_row_that_can_be_chosen() {
    let (mut settings, mut bindings) = (Settings::default(), Bindings::default());
    let [good, bad] = [true, false].map(|good| saves().into_iter().find(|s| s.good == good).unwrap());
    let mut chosen = |saves: &[SaveSlot], page: Page, navs: &[Nav]| {
        let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves, no_save: "" };
        let mut pages = Pages::default();
        pages.show(page);
        navs.iter().for_each(|n| _ = pages.press(*n, &mut desk));
        let sheet = pages.sheet(&desk).unwrap();
        assert!(!sheet.rows[sheet.chosen].greyed, "{page:?}");
        sheet.rows[sheet.chosen].text.clone()
    };
    assert_eq!(chosen(&[], Page::Title, &[]), "New game");
    assert_eq!(chosen(std::slice::from_ref(&bad), Page::Title, &[]), "New game");
    assert_eq!(chosen(std::slice::from_ref(&good), Page::Title, &[]), "Continue");
    // From there on, past what is greyed and round.
    assert_eq!(chosen(&[], Page::Title, &[Nav::Down]), "Watch the intro");
    assert_eq!(chosen(&[], Page::Title, &[Nav::Up]), "Quit");
    assert_eq!(chosen(&[], Page::Title, &[Nav::Up, Nav::Down]), "New game");
    assert_eq!(chosen(&[], Page::Title, &[Nav::PageDown, Nav::PageUp]), "New game");
    // The newest save is damaged.
    assert_eq!(chosen(&[bad, good.clone()], Page::Load, &[]), good.text);
    for page in [Page::Pause, Page::Settings, Page::Controls, Page::Help].into_iter().chain(SECTIONS.map(Page::Section)) {
        chosen(&[], page, &[]);
    }
}

#[test]
fn automatic_quality_shows_the_active_tier_and_preserves_it_when_selected() {
    let (mut settings, mut bindings) = (Settings { quality: 0, ..Default::default() }, Bindings::default());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &[], no_save: "" };
    let mut pages = Pages::default();
    pages.show(Page::Pause);
    pages.show(Page::Section(Section::Picture));
    let row = pages.sheet(&desk).unwrap().rows.iter().position(|r| r.text == "Quality").unwrap();
    pages.point(row, None);
    let shows = |pages: &Pages, desk: &Desk| pages.sheet(desk).unwrap().rows[row].right.clone();
    assert_eq!(shows(&pages, &desk), "Automatic (Low)", "what the game has come to");
    assert_eq!(pages.press(Nav::Less, &mut desk), None, "nothing comes before it");
    let mut seen = vec![];
    for nav in [Nav::More, Nav::More, Nav::More, Nav::Accept] {
        assert_eq!(pages.press(nav, &mut desk), Some(Do::Changed));
        seen.push((shows(&pages, &desk), desk.settings.auto, desk.settings.quality));
    }
    let is = |text: &str, auto, quality| (text.to_string(), auto, quality);
    assert_eq!(seen, [is("Low", false, 0), is("Middle", false, 1), is("High", false, 2), is("Automatic (High)", true, 2)]);
}

#[test]
fn people_and_cars_have_a_setting_that_says_what_the_game_has_come_to() {
    let (mut settings, mut bindings) = (Settings { thin: true, ..Default::default() }, Bindings::default());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &[], no_save: "" };
    let mut pages = Pages::default();
    pages.show(Page::Section(Section::Picture));
    let row = pages.sheet(&desk).unwrap().rows.iter().position(|r| r.text == "People and cars").unwrap();
    pages.point(row, None);
    let mut seen = vec![];
    for nav in [Nav::More, Nav::More, Nav::Accept] {
        seen.push((pages.sheet(&desk).unwrap().rows[row].right.clone(), desk.settings.fullness()));
        assert_eq!(pages.press(nav, &mut desk), Some(Do::Changed));
    }
    assert_eq!(seen, [("Automatic (Fewer)".into(), 0), ("Full".into(), 2), ("Fewer".into(), 0)]);
    desk.settings.auto = false;
    assert_eq!(
        (pages.sheet(&desk).unwrap().rows[row].right.as_str(), desk.settings.fullness()),
        ("Automatic", 1),
        "a quality chosen by hand"
    );
    let (s, ..) = settings::parse(r#"{"settings":{"streets":9,"thin":true}}"#);
    assert_eq!((s.streets, s.thin), (2, true));
}

#[test]
fn the_controls_page_tells_of_clashes_on_both_sides() {
    let (mut settings, mut bindings) = (Settings::default(), Bindings::default());
    bindings.set("horn", Side::Keys, Chord::parse("L").unwrap());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &[], no_save: "" };
    let mut pages = Pages::default();
    pages.side = Side::Pad;
    pages.show(Page::Controls);
    let sheet = pages.sheet(&desk).unwrap();
    assert_eq!(sheet.column, Some(1), "a pad player starts at the pad's buttons");
    assert!(sheet.hint.starts_with("A: change"), "{}", sheet.hint);
    let at = sheet.rows.iter().position(|r| r.text == "Horn").unwrap();
    assert_eq!((sheet.rows[at].right.as_str(), sheet.rows[at].third.as_str(), sheet.rows[at].warn), ("! L", "L3", true));
    pages.point(at, Some(1));
    assert_eq!(pages.sheet(&desk).unwrap().note, "On the keys also: Headlights.");
    pages.point(at, Some(0));
    assert_eq!(pages.sheet(&desk).unwrap().note, "Also used for: Headlights.");
    pages.point(at + 1, Some(0));
    let sheet = pages.sheet(&desk).unwrap();
    assert_eq!((sheet.rows[at + 1].text.as_str(), sheet.note.as_str()), ("Headlights", "Also used for: Horn."));
    // The line at the end sets it all back, and is grey once there is nothing to set back.
    let back = sheet.rows.iter().position(|r| r.text == "All back to normal").unwrap();
    pages.point(back, None);
    assert_eq!(pages.press(Nav::Accept, &mut desk), None, "it asks first");
    assert!(desk.bindings.changed() && pages.sheet(&desk).unwrap().note.ends_with("Press again."));
    assert_eq!(pages.press(Nav::Accept, &mut desk), Some(Do::Changed));
    let sheet = pages.sheet(&desk).unwrap();
    assert!(sheet.rows[back].greyed && !sheet.rows.iter().any(|r| r.warn) && !desk.bindings.changed());
    pages.point(at, Some(0));
    assert_eq!(pages.sheet(&desk).unwrap().note, "On a bicycle or horse, in a car or boat.");
    pages.point(0, None);
    pages.press(Nav::PageDown, &mut desk);
    assert_eq!(pages.sheet(&desk).unwrap().chosen, 8);
    pages.press(Nav::PageUp, &mut desk);
    assert_eq!(pages.sheet(&desk).unwrap().chosen, 0);
}

#[test]
fn the_pause_page_says_what_became_of_saving() {
    let (mut settings, mut bindings) = (Settings { tips: false, ..Default::default() }, Bindings::default());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &[], no_save: "" };
    let mut pages = Pages::default();
    pages.help = hints();
    pages.show(Page::Pause);
    assert!(!pages.tell("Bought"), "nobody asked to save");
    let row = |pages: &Pages, desk: &Desk, text: &str| pages.sheet(desk).unwrap().rows.iter().position(|r| r.text == text).unwrap();
    pages.point(row(&pages, &desk, "Save game"), None);
    assert_eq!(pages.press(Nav::Accept, &mut desk), Some(Do::Save));
    assert_eq!(pages.sheet(&desk).unwrap().note, "Saving...");
    assert!(pages.tell("Save failed"));
    assert_eq!(pages.sheet(&desk).unwrap().note, "Save failed");
    assert!(!pages.tell("Save failed"), "told once");
    // The hints are read again and brought back from the same menu.
    pages.point(row(&pages, &desk, "Help"), None);
    pages.press(Nav::Accept, &mut desk);
    pages.point(row(&pages, &desk, "Swimming"), None);
    assert!(pages.sheet(&desk).unwrap().note.starts_with("C dives"));
    pages.point(row(&pages, &desk, "Show all hints again"), None);
    assert_eq!(pages.press(Nav::Accept, &mut desk), Some(Do::Relearn));
    assert!(desk.settings.tips);
}

#[test]
fn the_field_of_view_stays_in_its_range() {
    let read = |text: &str| settings::parse(text).0;
    assert_eq!((read("{}").fov, read(r#"{"settings": {"mouse": 9}}"#).rumble), (settings::FOV, true));
    assert_eq!((read(r#"{"settings": {"fov": 200}}"#).fov, read(r#"{"settings": {"fov": 3}}"#).fov), (85, 45));
}

#[test]
fn the_statistics_can_be_read_from_the_pause_menu() {
    let (mut settings, mut bindings) = (Settings::default(), Bindings::default());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &[], no_save: "" };
    let mut pages = Pages::default();
    pages.show(Page::Pause);
    pages.record = vec![("On foot".into(), "3.1 km".into()), ("Arrests".into(), "2".into())];
    let at = pages.sheet(&desk).unwrap().rows.iter().position(|r| r.text == "Statistics").unwrap();
    pages.point(at, None);
    assert_eq!((pages.press(Nav::Accept, &mut desk), pages.open()), (None, Some(Page::Record)));
    let rows = pages.sheet(&desk).unwrap().rows;
    assert_eq!((rows.len(), rows[1].text.as_str(), rows[1].right.as_str()), (3, "Arrests", "2"));
    assert_eq!((pages.press(Nav::Accept, &mut desk), pages.open()), (None, Some(Page::Record)), "only to be read");
    pages.press(Nav::Up, &mut desk);
    pages.press(Nav::Accept, &mut desk);
    assert_eq!(pages.open(), Some(Page::Pause), "the last row goes back");
}

#[test]
fn lists_fit_and_can_be_clicked_at_every_size() {
    let (mut settings, mut bindings) = (Settings::default(), Bindings::default());
    let saves = saves();
    let desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &saves, no_save: "" };
    for (w, h) in SIZES {
        for page in [Page::Title, Page::Pause, Page::Settings, Page::Controls, Page::Help].into_iter().chain(SECTIONS.map(Page::Section)) {
            let mut pages = Pages::default();
            pages.help = hints();
            pages.show(page);
            let count = pages.sheet(&desk).unwrap().rows.len();
            for row in 0..count {
                pages.point(row, None);
                let sheet = pages.sheet(&desk).unwrap();
                let p = sheet.places(w, h);
                assert!(p.panel.inside(&Area::new(0, 0, w, h)), "{page:?} at {w}x{h}: {:?}", p.panel);
                assert!(p.rows.iter().all(|a| a.inside(&p.panel)));
                let a = p.rows[row - p.first];
                if !sheet.rows[row].greyed {
                    assert_eq!(sheet.click(w, h, (a.x + 5, a.y + 5)).map(|c| c.0), Some(row));
                }
            }
        }
    }
}

#[test]
fn a_mirror_stands_beside_the_list_and_both_fit() {
    for (w, h) in SIZES {
        let high = (h - 16).min(216) as usize;
        let picture = oc_hud::pages::Picture { wide: high * 9 / 16, high, dots: vec![200; high * 9 / 16 * high * 4] };
        let rows = (0..20).map(|i| Row { text: format!("Piece {i}"), ..Default::default() }).collect();
        let sheet = Sheet { title: "Mirror".into(), rows, mirror: Some(picture.into()), ..Default::default() };
        let p = sheet.places(w, h);
        let (all, glass) = (Area::new(0, 0, w, h), p.mirror.unwrap());
        assert!(p.panel.inside(&all) && glass.inside(&all) && glass.x + glass.w <= p.panel.x && p.panel.w >= 200, "{w}x{h}: {p:?}");
        let mut c = Canvas::new(w as usize, h as usize);
        sheet.draw(&mut c);
        let at = ((glass.y + 3) * w + glass.x + 3) as usize * 4;
        assert_eq!(c.dots[at..at + 4], [200; 4]);
    }
}

#[test]
fn a_picture_in_a_menu_leaves_room_for_the_rows() {
    let rgb: Vec<u8> = (0..320 * 180).flat_map(|i| if i % 320 < 160 { [200, 0, 0] } else { [0, 0, 200] }).collect();
    let picture = Pictured { stamp: 1, width: 320, height: 180, rgb: rgb.into(), large: false };
    let row = Row { text: "A row".into(), ..Default::default() };
    let small = Sheet { title: "Pictures".into(), rows: vec![row; 14], note: "Coral Gate Blvd".into(), ..Default::default() };
    for (w, h) in SIZES {
        let mut widths = Vec::new();
        for (large, rows) in [(false, 14), (true, 0)] {
            let mut sheet = small.clone();
            sheet.rows.truncate(rows);
            sheet.picture = Some(Pictured { large, ..picture.clone() });
            let p = sheet.places(w, h);
            assert!(p.panel.inside(&Area::new(0, 0, w, h)) && p.picture.inside(&p.panel), "{w}x{h}: {p:?}");
            assert!(p.rows.iter().chain([&p.note, &p.title]).all(|a| !a.meets(&p.picture) && a.inside(&p.panel)), "{w}x{h}: {p:?}");
            assert!(large || p.rows.len() >= 3);
            let mut c = Canvas::new(w as usize, h as usize);
            sheet.draw(&mut c);
            let dot = |x: i32| c.dots[((p.picture.y + 9) * w + x) as usize * 4..][..3].to_vec();
            assert_eq!((dot(p.picture.x), dot(p.picture.x + p.picture.w - 1)), (vec![200, 0, 0], vec![0, 0, 200]));
            widths.push(p.picture.w);
        }
        assert!(widths[1] > widths[0] * 3 / 2, "{w}x{h}: {widths:?}");
    }
}

#[test]
fn what_stands_round_a_camera_fits_at_every_size() {
    let dials = [
        ("Hour", "23:30"),
        ("Tilt", "45\u{b0} right"),
        ("Zoom", "5.5x"),
        ("Blur", "medium"),
        ("Sharp", "in the middle"),
        ("Colours", "Black and white"),
    ];
    let shown = FinderShown {
        title: "Photo mode".into(),
        rows: dials.map(|(a, b)| (a.into(), b.into())).to_vec(),
        hint: "WASD, Q, E: move  Mouse: look  Wheel: zoom  Arrows: change  Space: picture  H: hide  R: reset  Esc: back".into(),
        note: "Saved.".into(),
        ..Default::default()
    };
    for (w, h) in SIZES {
        let p = shown.places(w, h);
        for a in p.rows.iter().chain([&p.note]) {
            assert!(a.inside(&Area::new(0, p.top.h, w, h - p.top.h - p.bottom.h)), "{w}x{h}: {a:?}");
        }
        for (a, (name, value)) in p.rows.iter().zip(&shown.rows) {
            assert!(width(name) + width(&format!("< {value} >")) + 12 <= a.w, "{name}");
        }
        assert!(p.rows.iter().all(|a| !a.meets(&p.note)));
        let (mut c, mut bare) = (Canvas::new(w as usize, h as usize), Canvas::new(w as usize, h as usize));
        shown.draw(&mut c);
        assert!(c.dots.iter().any(|d| *d > 0));
        FinderShown { bare: true, ..shown.clone() }.draw(&mut bare);
        assert!(bare.dots.iter().all(|d| *d == 0), "nothing at all");
    }
}

#[test]
fn the_big_map_zooms_at_the_mouse_and_keeps_a_marker() {
    let city = small_city();
    let (w, h) = (480, 270);
    let mut map = MapView { centre: Vec2::new(20.0, 10.0), scale: 1.0 };
    let at = (100, 90);
    let under = map.world(at, w, h);
    map.zoom(2.0, Some(at), w, h);
    assert!(map.world(at, w, h).distance(under) < 1e-3);
    let mut marker = None;
    map.mark(&mut marker, at, w, h);
    assert!(marker.unwrap().distance(under) < 1e-3);
    map.mark(&mut marker, (103, 91), w, h);
    assert_eq!(marker, None, "a second click takes it away");
    map.zoom(0.001, None, w, h);
    map.pan(Vec2::new(1e6, 0.0));
    map.settle(&city, w, h);
    assert_eq!(map.centre.x, 240.0);
    assert!((map.scale - map_places(w, h).0.h as f32 / 480.0).abs() < 1e-4, "the whole city fits");
}

#[test]
fn marks_give_way_and_can_be_pointed_at() {
    let marks = vec![
        (10, 10, Icon::Shop, false, 1.0),
        (12, 11, Icon::Goal, false, 9.0),
        (11, 10, Icon::Mission, false, 5.0),
        (40, 40, Icon::Bus, true, 1.0),
        (60, 40, Icon::Shop, true, 2.0),
    ];
    assert_eq!(thin(marks, 5, 14, 1), [(60, 40, Icon::Shop), (12, 11, Icon::Goal)], "the goal is drawn last");
    let crowd = (0..40).map(|i| (i * 9, 0, Icon::Bus, false, i as f32)).collect();
    assert_eq!(thin(crowd, 5, 14, 5).len(), 14);

    let (w, h) = (480, 270);
    let map = MapView { centre: Vec2::ZERO, scale: 1.0 };
    let (x, y) = MapView::middle(w, h);
    let marks = [10.0, 13.0].map(|x| Mark { at: Vec2::new(x, 0.0), icon: Icon::Shop, far: false });
    assert_eq!(map.mark_at(&marks, (x + 13, y), w, h), Some(&marks[1]));
    assert_eq!(map.mark_at(&marks, (x - 20, y), w, h), None);
    let lines = [Track { name: "Line 2".into(), ink: BLUE, path: vec![Vec2::new(-90.0, 30.0), Vec2::new(90.0, 30.0)] }];
    assert_eq!(map.line_at(&lines, (x + 40, y + 31), w, h).map(|l| l.name.as_str()), Some("Line 2"));
    assert!(map.line_at(&lines, (x + 40, y + 40), w, h).is_none());
    let side = map_places(w, h).1;
    let rows = [6, 19, 32, 45].map(|down| kind_at(2, (side.x + 20, side.y + down), w, h));
    assert_eq!(rows, [None, Some(0), Some(1), None], "the first row is the player");
}

#[test]
fn the_mark_under_the_cross_is_always_drawn() {
    let city = small_city();
    let (w, h) = (480, 270);
    let marks = [0.0, 3.0].map(|x| Mark { at: Vec2::new(x, 0.0), icon: Icon::Shop, far: false }).to_vec();
    let (x, y) = MapView::middle(w, h);
    // The colour in the right half of the second shop, which the first one does not reach.
    let ink = |centre: f32, right: i32| {
        let view = MapView { centre: Vec2::new(centre, 0.0), scale: 1.0 };
        let mut c = Canvas::new(w as usize, h as usize);
        MapShown { view, player: Vec2::new(-100.0, 0.0), marks: marks.clone(), ..Default::default() }.draw(&mut c, &city);
        let i = ((y * w + x + right) * 4) as usize;
        [c.dots[i], c.dots[i + 1], c.dots[i + 2], c.dots[i + 3]]
    };
    let shop = [143, 209, 106, 255];
    assert_eq!(ink(3.0, 2), shop, "the cross is on it");
    assert_ne!(ink(-20.0, 25), shop, "elsewhere it gives way to the shop that is nearer to the player");
    assert_eq!(ink(-20.0, 20), shop);
}

/// What is drawn of a mark is seven dots wide, and nine with high contrast. The dark rims of two may be one, white ones may not.
#[test]
fn marks_on_the_big_map_do_not_cross() {
    let city = small_city();
    let kinds = [Icon::Shop, Icon::Police, Icon::Bus, Icon::Home, Icon::Work, Icon::Car, Icon::Mission];
    // Close together, each a little farther from the next.
    let marks: Vec<Mark> = (0..60i32)
        .map(|i| Mark {
            at: Vec2::new((i % 10) as f32 * 7.3 - 33.0, (i / 10) as f32 * 8.6 - 21.0),
            icon: kinds[i as usize % 7],
            far: false,
        })
        .collect();
    for (w, h) in SCREENS {
        for (contrast, apart) in [(false, 6), (true, 9)] {
            for scale in [0.5, 1.0, 1.7] {
                let view = MapView { centre: Vec2::new(3.0, 2.0), scale };
                let map = MapShown { view, marks: marks.clone(), contrast, player: Vec2::new(-60.0, 0.0), ..Default::default() };
                let drawn = map.drawn(&city, w, h);
                assert!(drawn.len() > 3, "{} at {w}x{h}", drawn.len());
                for (i, a) in drawn.iter().enumerate() {
                    for b in &drawn[i + 1..] {
                        assert!(
                            (a.0 - b.0).abs() >= apart || (a.1 - b.1).abs() >= apart,
                            "{a:?} and {b:?}, {contrast}, {scale} at {w}x{h}"
                        );
                    }
                }
                let under = view.mark_at(&marks, MapView::middle(w, h), w, h).map(|m| m.icon);
                assert!(under.is_none_or(|icon| drawn.last().unwrap().2 == icon), "the one under the cross is there");
            }
        }
    }
    // Where the player has to go is always there, whatever the cross is on.
    let at = |x: f32, icon| Mark { at: Vec2::new(x, 0.0), icon, far: false };
    let marks = vec![at(0.0, Icon::Shop), at(4.0, Icon::Goal), at(-20.0, Icon::Bus)];
    let map = MapShown { view: MapView { centre: Vec2::ZERO, scale: 1.0 }, marks, contrast: true, ..Default::default() };
    let icons: Vec<Icon> = map.drawn(&city, 480, 270).iter().map(|i| i.2).collect();
    assert_eq!(icons, [Icon::Bus, Icon::Goal, Icon::Shop]);
}

#[test]
fn contrast_and_colours_change_what_is_drawn() {
    let ink = |manner: Manner, ink| {
        let mut c = Canvas::new(1, 1);
        c.manner = manner;
        c.dot(0, 0, ink);
        [c.dots[0], c.dots[1], c.dots[2], c.dots[3]]
    };
    let strong = Manner { contrast: true, ..Default::default() };
    assert_eq!((ink(strong, PANEL), ink(strong, WHITE), ink(Manner::default(), PANEL)), ([0, 0, 0, 255], WHITE, PANEL));
    // Good and bad stay apart in lightness, whatever becomes of the colour.
    let light = |i: [u8; 4]| 0.3 * i[0] as f32 + 0.59 * i[1] as f32 + 0.11 * i[2] as f32;
    for colours in [1, 2] {
        let [red, green, amber, blue] = [RED, GREEN, AMBER, BLUE].map(|i| light(ink(Manner { colours, ..Default::default() }, i)));
        assert!(green - red > 40.0 && amber - blue > 40.0 && amber - red > 40.0, "{colours}: {red} {green} {amber} {blue}");
    }
    // Spoken lines without a panel, with half of one and with a solid one.
    let city = small_city();
    let shown = Shown { line: LineShown { who: "Ann".into(), text: "Over here!".into() }, ..Default::default() };
    let solid = |back: usize| {
        let mut c = Canvas::new(320, 180);
        c.manner.back = back;
        draw(&mut c, &city, &shown, None);
        let cover = |least: u8| c.dots.chunks_exact(4).filter(|d| d[3] >= least).count();
        (cover(1), cover(255))
    };
    let (none, half, full) = (solid(0), solid(1), solid(2));
    assert!(none.0 < half.0 && half.0 == full.0 && half.1 < full.1 && full.0 == full.1, "{none:?} {half:?} {full:?}");
}

#[test]
fn the_map_goes_on_past_the_city() {
    let v = Vec2::new;
    let chart = Chart {
        patches: vec![
            Patch::new(Ground::Water, v(300.0, -900.0), v(900.0, 900.0)),
            Patch::new(Ground::Country, v(-900.0, -900.0), v(300.0, 900.0)),
            Patch::new(Ground::Paved, v(-400.0, -20.0), v(-300.0, 20.0)),
            Patch::oval(Ground::Water, v(0.0, 60.0), v(40.0, 20.0)),
            Patch::new(Ground::Pad, v(310.0, 0.0), v(320.0, 10.0)),
        ],
        ..Default::default()
    };
    let map = CityMap::of(&City { tiles: vec![bare()], parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 }, &chart);
    // Near and from far away.
    for scale in [1.0, 0.0625] {
        let ink = |x: f32, z: f32| {
            let mut c = Canvas::new(3, 3);
            let view = Flat { centre: v(x, z), mid: (1.5, 1.5), scale, up: NORTH };
            map.draw(&mut c, Area::new(0, 0, 3, 3), &view, |_, _| true);
            c.dots[16..20].to_vec()
        };
        let (sea, land) = (ink(5000.0, 3000.0), ink(-5000.0, -3000.0));
        assert_ne!(sea, land);
        assert_eq!((ink(700.0, 0.0), ink(-600.0, 0.0)), (sea.clone(), land.clone()), "at {scale}");
        for own in [ink(-350.0, 0.0), ink(315.0, 5.0)] {
            assert!(own != sea && own != land, "at {scale}");
        }
        assert_eq!(ink(-150.0, -150.0), land, "open ground in the city's tiles looks like the country, at {scale}");
        if scale == 1.0 {
            assert_eq!((ink(0.0, 60.0), ink(37.0, 76.0)), (sea, land), "the lake is round and lies on the land");
        }
    }
    let mut view = MapView { centre: v(9999.0, 0.0), scale: 1.0 };
    view.settle(&map, 480, 270);
    assert_eq!(view.centre.x, 900.0, "one can look out over the sea");
}

#[test]
fn names_on_the_big_map_keep_clear() {
    let v = Vec2::new;
    let mut city = small_city();
    city.pads = vec![v(-60.0, 20.0)];
    city.names = vec![("Depot", v(0.0, 0.0)), ("Harbour", v(4.0, 6.0)), ("Far away", v(5000.0, 0.0))];
    for (w, h) in SIZES {
        let map = MapShown {
            view: MapView { centre: Vec2::ZERO, scale: 0.5 },
            player: Vec2::ZERO,
            face: NORTH,
            marks: [-24.0, 0.0, 24.0].map(|x| Mark { at: v(x, 30.0), icon: Icon::Shop, far: false }).to_vec(),
            kinds: vec![Kind { icon: Icon::Shop, shown: true }, Kind { icon: Icon::Pad, shown: true }],
            ..Default::default()
        };
        let names = map.names(&city, w, h);
        assert_eq!(names.iter().map(|n| n.0).collect::<Vec<_>>(), ["Depot", "Harbour", "Downtown"], "{w}x{h}");
        let (x, y) = MapView::middle(w, h);
        let icons = [(0, 0), (-12, 15), (0, 15), (12, 15), (-30, 10)].map(|(dx, dy)| Area::new(x + dx - 3, y + dy - 3, 7, 7));
        for (i, (name, place)) in names.iter().enumerate() {
            assert!(!icons.iter().chain(names[..i].iter().map(|n| &n.1)).any(|o| place.meets(o)), "{w}x{h}: {name} at {place:?}");
            assert!((place.x + place.w / 2 - x).abs() < 60 && (place.y - y).abs() < 50, "{w}x{h}: {name} is far off at {place:?}");
        }
        // The list beside the map has what it is given, and a hidden kind has no picture there.
        let listed = |map: &MapShown| {
            let mut c = Canvas::new(w as usize, h as usize);
            map.draw(&mut c, &city);
            let side = map_places(w, h).1;
            let dot = |i: usize| (i as i32 % w, i as i32 / w);
            c.dots.chunks_exact(4).enumerate().filter(|(i, d)| **d == PAD_INK && side.holds(dot(*i).0, dot(*i).1)).count()
        };
        let hidden = MapShown { kinds: vec![Kind { icon: Icon::Pad, shown: false }], ..map.clone() };
        assert!(listed(&map) > 20 && listed(&hidden) == 0, "{w}x{h}");
    }
}

// ---- what waits its turn ------------------------------------------------------------------------------------------------

#[test]
fn notices_and_lines_take_turns() {
    let mut f = Feed::default();
    for (text, big) in [("one", false), ("two", false), ("one", false), ("passed", true)] {
        f.notice(text, big);
    }
    let mut order = vec![f.first_notice().text];
    for _ in 0..200 {
        f.step(0.05);
        if order.last() != Some(&f.first_notice().text) {
            order.push(f.first_notice().text);
        }
    }
    assert_eq!(order, ["one", "passed", "two", ""]);
    f.say("Ann", "Hello there", 1.0, Rank::Street);
    f.say("", "Go", 0.0, Rank::Street);
    assert_eq!(f.first_line().who, "Ann");
    f.step(1.1);
    assert_eq!(f.first_line().text, "Go");
    f.step(9.0);
    let long =
        "Take the van to the yard behind the market before the shift changes. Leave the keys on the wheel, and do not talk to anybody.";
    f.say("Ann", long, 6.0, Rank::Mission);
    let (mut said, mut time) = (Vec::new(), 0.0);
    while !f.first_line().text.is_empty() {
        let line = f.first_line();
        assert!(line.who == "Ann" && line.text.len() <= 84, "{line:?}");
        if said.last() != Some(&line.text) {
            said.push(line.text);
        }
        f.step(0.05);
        time += 0.05;
    }
    assert_eq!((said.len(), said.join(" ").as_str()), (2, long));
    assert!((time - 6.0f32).abs() < 0.3, "{time}");
    f.cash(100);
    assert_eq!(f.money().change, "");
    f.cash(1300);
    f.cash(1250);
    assert_eq!(f.money(), Money { cash: "$1,250".into(), dirty: String::new(), change: "+$1,150".into(), gain: true });
    assert_eq!((dollars(-1234567), clock(64.2)), ("-$1,234,567".into(), "1:05".into()));
}

#[test]
fn an_answer_takes_the_place_of_the_notice_that_is_up() {
    let mut f = Feed::default();
    for text in ["+$1,000", "Autosaved", "Game saved", "Your takings are waiting"] {
        f.notice(text, false);
    }
    f.step(0.3);
    f.answer("Game saved", false);
    assert_eq!(f.first_notice().text, "Game saved", "at once");
    let mut order = vec!["Game saved".to_string()];
    for _ in 0..200 {
        f.step(0.05);
        if order.last() != Some(&f.first_notice().text) {
            order.push(f.first_notice().text);
        }
    }
    assert_eq!(order, ["Game saved", "Autosaved", "Your takings are waiting", ""], "the others keep their turn");
}

#[test]
fn an_answer_loses_neither_a_big_notice_nor_another_answer() {
    let shown = |f: &mut Feed| {
        let mut order = vec![f.first_notice().text];
        for _ in 0..300 {
            f.step(0.05);
            if order.last() != Some(&f.first_notice().text) {
                order.push(f.first_notice().text);
            }
        }
        order
    };
    let mut f = Feed::default();
    f.notice("MISSION PASSED", true);
    f.step(0.3);
    for text in ["Rounds", "Armour", "Rounds"] {
        f.answer(text, false);
    }
    assert_eq!(shown(&mut f), ["Rounds", "Armour", "MISSION PASSED", ""]);
    f.notice("MISSION PASSED", true);
    f.step(2.0);
    f.answer("Lights on", false);
    assert_eq!(shown(&mut f), ["Lights on", ""], "that one was read");
    // From one moment to the next the newer one takes the place, also behind a shop's menu.
    f.answer("Sold", false);
    f.hidden(0.05);
    f.answer("Not enough money", false);
    assert_eq!(shown(&mut f), ["Not enough money", ""]);
}

/// Steps until nothing is said any more: what was shown, and when it came.
fn told(f: &mut Feed) -> Vec<(String, f32)> {
    let (mut said, mut time) = (Vec::<(String, f32)>::new(), 0.0);
    while !f.first_line().text.is_empty() {
        let text = f.first_line().text;
        if said.last().is_none_or(|l| l.0 != text) {
            said.push((text, time));
        }
        f.step(0.05);
        time += 0.05;
        assert!(time < 120.0, "{said:?}");
    }
    said
}
fn texts(said: &[(String, f32)]) -> Vec<&str> {
    said.iter().map(|l| l.0.as_str()).collect()
}

#[test]
fn late_lines_of_the_street_are_dropped() {
    let mut f = Feed::default();
    for text in ["one", "two", "three", "four"] {
        f.say("Radio", text, 1.9, Rank::Street);
    }
    let said = told(&mut f);
    assert_eq!(texts(&said), ["one", "two", "three"], "the fourth would come after more than 5 s");
    assert!(said[2].1 <= 4.0, "{said:?}");
    // A menu hides them, and the time goes on.
    f.say("Radio", "shown", 2.5, Rank::Street);
    f.say("Ann", "Meet me at the pier.", 2.0, Rank::Mission);
    f.say("Radio", "waits", 2.5, Rank::Street);
    (0..90).for_each(|_| f.hidden(0.05));
    assert_eq!(told(&mut f), [("Meet me at the pier.".to_string(), 0.0)]);
}

#[test]
fn a_warning_does_not_wait_for_the_street() {
    let mut f = Feed::default();
    f.say("City Radio", "Army trucks have left the depot.", 5.0, Rank::Street);
    f.say("Driver", "Look at my car!", 2.5, Rank::Street);
    f.say("Officer", "Police! Stop!", 2.0, Rank::Warning);
    f.say("Soldier", "Halt! Drop it or we open fire!", 2.5, Rank::Warning);
    // The last order of the same man takes the place of the one before.
    f.say("Officer", "Drop the weapon!", 2.0, Rank::Warning);
    let said = told(&mut f);
    assert_eq!(texts(&said), ["Army trucks have left the depot.", "Drop the weapon!", "Halt! Drop it or we open fire!"]);
    assert!((said[1].1 - 1.0).abs() < 0.11 && said[2].1 < 3.2, "{said:?}");
}

#[test]
fn the_last_word_before_force_can_be_read_and_no_everyday_order_takes_its_place() {
    let mut f = Feed::default();
    f.say("Officer", "Get down from there!", 2.0, Rank::Warning);
    f.step(0.9);
    f.say("Officer", "Come down! Stunner!", 2.4, Rank::Force);
    f.say("Officer", "Get on the ground!", 2.0, Rank::Warning);
    let said = told(&mut f);
    assert_eq!(texts(&said), ["Get down from there!", "Come down! Stunner!"]);
    assert!(said[1].1 < 0.11, "at once: {said:?}");
    // Up for its whole time, whatever is shouted meanwhile, and before what others want.
    f.say("Radio", "Clear skies today.", 5.0, Rank::Street);
    f.say("Soldier", "Halt!", 2.0, Rank::Warning);
    f.say("Officer", "Get on the ground!", 2.0, Rank::Warning);
    f.say("Officer", "Stop running! Stunner!", 2.4, Rank::Force);
    let (mut up, mut time) = (vec![], 0.0f32);
    while time < 6.0 {
        if time > 1.0 {
            f.say("Officer", "Get on the ground!", 2.0, Rank::Warning);
        }
        if f.first_line().text == "Stop running! Stunner!" {
            up.push(time);
        }
        f.step(0.05);
        time += 0.05;
    }
    assert!(up[0] < 0.5 && up[up.len() - 1] - up[0] > 1.9, "{} to {}", up[0], up[up.len() - 1]);
}

#[test]
fn mission_lines_are_all_shown_in_order_and_whole() {
    let long = "Take the van to the yard behind the market before the shift changes. Leave the keys on the wheel, and talk to nobody.";
    let mut f = Feed::default();
    let mission: Vec<String> = (0..9).map(|i| format!("Mission line {i}")).collect();
    f.say("Ann", long, 6.0, Rank::Mission);
    for (i, line) in mission.iter().enumerate() {
        f.say("Officer", "Police! Stop!", 2.0, Rank::Warning);
        f.say("Driver", &format!("Street line {i}"), 2.5, Rank::Street);
        f.say("Ann", line, 3.0, Rank::Mission);
    }
    let mut shown = Vec::<String>::new();
    for i in 0..1000 {
        // The street goes on talking all the while.
        if i % 30 == 0 {
            f.say("Officer", "Drop the weapon!", 2.0, Rank::Warning);
        }
        let line = f.first_line();
        if line.who == "Ann" && shown.last() != Some(&line.text) {
            shown.push(line.text);
        }
        f.step(0.05);
        assert!(shown.len() == 11 || line.who == "Ann", "{} comes between {shown:?}", line.who);
    }
    assert_eq!(shown[..2].join(" "), long);
    assert_eq!(shown[2..], mission);
}

#[test]
fn a_full_queue_drops_the_oldest_of_the_street() {
    let mut f = Feed::default();
    f.say("Radio", "shown", 0.5, Rank::Street);
    f.say("Ann", "mission", 0.5, Rank::Mission);
    f.say("Officer", "Stop!", 0.5, Rank::Warning);
    for i in 0..9 {
        f.say("Driver", &format!("street {i}"), 0.5, Rank::Street);
        f.step(0.01);
    }
    assert_eq!(texts(&told(&mut f)), ["shown", "mission", "Stop!", "street 6", "street 7", "street 8"]);
}

#[test]
fn a_late_line_of_the_radio_ends_with_its_voice() {
    let mut f = Feed::default();
    f.say("Driver", "You pay for that!", 3.0, Rank::Street);
    f.say("Low Tide", "Good evening, city.", 9.0, Rank::Street);
    let (mut time, mut last) = (0.0, String::new());
    while !f.first_line().text.is_empty() {
        last = f.first_line().text;
        f.step(0.05);
        time += 0.05;
    }
    assert!(last == "Good evening, city." && (time - 9.0f32).abs() < 0.2, "{time}");
}

#[test]
fn tips_come_once_when_they_help_and_fit() {
    let mut tips = Tips::default();
    let calm = Moment::default();
    assert_eq!(tips.step(1.0, &calm), None);
    assert_eq!(tips.step(2.5, &calm).map(|t| t.id), Some("controls"));
    assert_eq!(tips.step(0.1, &Moment { quiet: true, ..calm }), None);
    assert_eq!(tips.step(9.0, &calm), None);
    assert_eq!(tips.step(13.0, &Moment { by_car: true, wanted: true, ..calm }).map(|t| t.id), Some("wanted"));
    tips.done("wanted");
    tips.done("cars");
    assert_eq!(tips.step(13.0, &Moment { by_car: true, wanted: true, ..calm }), None);
    let mut again = Tips::from_json(&tips.to_json());
    assert_eq!(again.step(4.0, &Moment { by_shop: true, ..calm }).map(|t| t.id), Some("shops"));

    let place = Places::of(320, 180).tip;
    for t in &TIPS {
        for side in SIDES {
            let lines = wrap(&Bindings::default().say(t.text, side), place.w - 7);
            assert!(lines.len() as i32 <= (place.h - 13) / 10, "{} {side:?}: {lines:?}", t.id);
        }
    }
}

#[test]
fn a_tip_goes_when_what_it_is_about_is_over() {
    let calm = Moment::default();
    let known =
        |but: &str| Tips::from_json(&TIPS.iter().filter(|t| t.id != but).map(|t| t.id.into()).collect::<Vec<serde_json::Value>>().into());
    let id = |t: Option<oc_hud::tips::Tip>| t.map(|t| t.id.to_owned());
    // Into a boat, out of the aircraft, the stars gone, the glass down, the last one thrown: it goes at once, and once read for good.
    let boat = Moment { driving: true, ..calm };
    for (tip, during, after) in [
        ("water", Moment { swims: true, ..calm }, boat),
        ("water", Moment { swims: true, ..calm }, calm),
        ("flying", Moment { flies: true, driving: true, ..calm }, calm),
        ("wanted", Moment { wanted: true, ..calm }, calm),
        ("scope", Moment { scope: true, ..calm }, calm),
        ("throw", Moment { throws: true, ..calm }, calm),
        ("throw", Moment { throws: true, ..calm }, Moment { throws: true, ..boat }),
        ("wheel", Moment { armed: true, ..calm }, Moment { armed: true, ..boat }),
        ("stealth", Moment { sneaks: true, ..calm }, Moment { swims: true, ..calm }),
    ] {
        let mut tips = known(tip);
        assert_eq!(id(tips.step(4.0, &during)).as_deref(), Some(tip));
        assert_eq!(id(tips.step(4.0, &during)).as_deref(), Some(tip));
        assert_eq!(id(tips.step(0.02, &after)), None, "{tip}");
        assert_eq!(id(tips.step(13.0, &during)), None, "{tip} was read");
        // Hardly seen it comes once more, but not at once.
        let mut tips = known(tip);
        assert_eq!(id(tips.step(4.0, &during)).as_deref(), Some(tip));
        assert_eq!(id(tips.step(1.0, &after)), None, "{tip}");
        assert_eq!(id(tips.step(1.0, &during)), None, "{tip}");
        assert_eq!(id(tips.step(12.0, &during)).as_deref(), Some(tip));
    }
    // Who only walks by a car or a counter, or is seen for a moment, can read it.
    for (tip, during) in [
        ("cars", Moment { by_car: true, ..calm }),
        ("shops", Moment { by_shop: true, ..calm }),
        ("stealth", Moment { sneaks: true, ..calm }),
    ] {
        let mut tips = known(tip);
        assert_eq!(id(tips.step(4.0, &during)).as_deref(), Some(tip));
        assert_eq!(id(tips.step(4.5, &calm)).as_deref(), Some(tip));
        assert_eq!(id(tips.step(1.0, &calm)), None, "{tip}");
    }
    // What is there at all times stays as long as ever, and so does what others send.
    for tip in ["controls", "map", "saving", "phone"] {
        let during = Moment { saved: tip == "saving", rings: tip == "phone", ..calm };
        let mut tips = known(tip);
        // The map has its hint after a while.
        for _ in 0..if tip == "map" { 30 } else { 0 } {
            tips.step(3.0, &Moment { wanted: true, ..calm });
        }
        assert_eq!(id(tips.step(12.0, &during)).as_deref(), Some(tip));
        assert_eq!(id(tips.step(8.5, &boat)).as_deref(), Some(tip));
        assert_eq!(id(tips.step(1.0, &boat)), None);
    }
}

#[test]
fn hints_of_other_systems_come_once_and_can_be_read_again() {
    let fair = |t: &mut Tips, show| t.send("fair", "The fair", "Rides are free today.", show);
    let calm = Moment::default();
    let mut tips = Tips::default();
    fair(&mut tips, true);
    fair(&mut tips, true);
    assert_eq!(tips.step(3.5, &calm).map(|t| t.title), Some("The fair"));
    let mut later = Tips::from_json(&tips.to_json());
    fair(&mut later, true);
    assert_eq!(later.step(3.5, &calm).map(|t| t.id), Some("controls"), "not the fair again");
    assert_eq!(later.learnt().map(|t| t.id).collect::<Vec<_>>(), ["controls", "fair"]);
    later.again();
    assert_eq!(later.learnt().count(), 0);
    // Turned off they are only written down.
    fair(&mut later, false);
    assert_eq!(later.learnt().map(|t| t.text).collect::<Vec<_>>(), ["Rides are free today."]);
}

// ---- pictures -----------------------------------------------------------------------------------------------------------

/// A PNG with stored, not packed, data: no outside crate needed for it.
fn png(c: &Canvas) -> Vec<u8> {
    let table: Vec<u32> = (0..256u32).map(|n| (0..8).fold(n, |r, _| (r >> 1) ^ (0xEDB8_8320 & (r & 1).wrapping_neg()))).collect();
    let crc = |data: &[u8]| !data.iter().fold(!0u32, |r, b| table[((r ^ *b as u32) & 255) as usize] ^ (r >> 8));
    let mut raw = Vec::new();
    for row in c.dots.chunks_exact(c.width * 4) {
        raw.push(0);
        // Over a street scene's middle grey-green, as the game would be behind it.
        for d in row.chunks_exact(4) {
            for (k, under) in [84u32, 96, 88].into_iter().enumerate() {
                raw.push(((d[k] as u32 * d[3] as u32 + under * (255 - d[3] as u32)) / 255) as u8);
            }
        }
    }
    let mut packed = vec![0x78, 1];
    let mut blocks = raw.chunks(65535).peekable();
    while let Some(b) = blocks.next() {
        packed.push(blocks.peek().is_none() as u8);
        packed.extend((b.len() as u16).to_le_bytes());
        packed.extend((!(b.len() as u16)).to_le_bytes());
        packed.extend(b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for d in &raw {
        a = (a + *d as u32) % 65521;
        b = (b + a) % 65521;
    }
    packed.extend((b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let body = [name, data].concat();
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    };
    let mut head = [(c.width as u32).to_be_bytes(), (c.height as u32).to_be_bytes()].concat();
    head.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &packed);
    chunk(b"IEND", &[]);
    out
}

#[test]
fn every_screen_is_drawn_quickly_enough() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let export = oc_city::export::folder();
    let mut times = String::new();
    let mut note = |what: String, t: Instant, parts: u32| {
        times += &format!("{what}: {:.3} ms\n", t.elapsed().as_secs_f32() * 1000.0 / parts as f32);
    };
    let (city, roads, at, goal) = if export.join("layout.json").exists() {
        let data = City::read(&export).unwrap();
        let t = Instant::now();
        let mut map = CityMap::of(&data, &Chart::default());
        map.read_districts(&export);
        note("map of the real city".into(), t, 1);
        let t = Instant::now();
        let roads = Roads::read(&export).unwrap();
        note("its roads".into(), t, 1);
        (map, roads, Vec2::new(data.spawn[0], data.spawn[2]), Vec2::new(420.0, -520.0))
    } else {
        (small_city(), ring(), Vec2::new(10.0, 0.0), Vec2::new(150.0, 200.0))
    };
    let t = Instant::now();
    let route = roads.plan(at, None, goal).unwrap();
    note(format!("route of {:.0} m planned", route.length()), t, 1);

    let folder = root.join("test-results/smoke/hud");
    std::fs::create_dir_all(&folder).unwrap();
    let save = |c: &Canvas, name: &str| {
        assert!(c.dots.iter().any(|d| *d > 0), "{name} is empty");
        std::fs::write(folder.join(format!("{name}-{}.png", c.height)), png(c)).unwrap();
    };
    let (mut settings, mut bindings, saves) = (Settings::default(), Bindings::default(), saves());
    bindings.set("horn", Side::Keys, Chord::parse("L").unwrap());
    for (w, h) in SIZES {
        let mut c = Canvas::new(w as usize, h as usize);
        let line: Vec<Vec2> = route.ahead().collect();
        let mut shown = full(w, h, route.path[0], &line);
        draw(&mut c, &city, &shown, None);
        save(&c, "play-full");

        // A usual moment on foot: no stars, no speed, nothing said.
        let calm = Shown {
            stars: Stars::default(),
            goal: GoalShown { text: "Go to the harbour".into(), ..Default::default() },
            notice: NoticeShown { text: "Kite FM - Slow Lane".into(), big: false },
            aim: Aim::default(),
            tip: TipShown::default(),
            bar: None,
            line: LineShown::default(),
            dash: None,
            flight: None,
            ..shown.clone()
        };
        draw(&mut c, &city, &calm, None);
        save(&c, "play-calm");

        // The dearest usual frame: the turning map, speed and stars every time.
        let frames = 200;
        let t = Instant::now();
        for i in 0..frames as i32 {
            let next = Shown {
                map: Some(SmallMap::new(
                    Places::of(w, h).map,
                    SmallMapInput {
                        at: route.path[0] + Vec2::new(i as f32 * 0.4, 0.0),
                        look: Vec2::from_angle(i as f32 * 0.03),
                        face: NORTH,
                        radius: 70.0,
                        round: true,
                        turning: true,
                        contrast: false,
                        marks: &[],
                        route: &mut line.iter().copied(),
                        route_ink: ROUTE_MARKER,
                        search: Some(Search { at: route.path[0], radius: 50.0, wide: 80.0, ink: BLUE }),
                        grounds: &[],
                    },
                )),
                dash: Some(Dash {
                    speed: i as u32,
                    gear: '2',
                    shape: 80,
                    fuel: Some(90),
                    boost: None,
                    arrows: (false, false),
                    radio: String::new(),
                }),
                stars: Stars { lit: 2, dark: i % 2 == 0, ..Default::default() },
                ..shown.clone()
            };
            draw(&mut c, &city, &next, Some(&shown));
            shown = next;
        }
        note(format!("{w}x{h}: a frame with a turning map"), t, frames);

        for (page, row, name) in [
            (Page::Title, 0, "title"),
            (Page::Load, 1, "load"),
            (Page::Pause, 0, "pause"),
            (Page::Settings, 3, "settings"),
            (Page::Section(Section::Picture), 0, "settings-picture"),
            (Page::Section(Section::Hands), 2, "settings-hands"),
            (Page::Section(Section::Comfort), 5, "settings-comfort"),
            (Page::Controls, 20, "controls"),
            (Page::Help, 3, "help"),
        ] {
            let mut pages = Pages::default();
            pages.help = hints();
            pages.show(page);
            pages.point(row, Some(0));
            let desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &saves, no_save: "" };
            pages.sheet(&desk).unwrap().draw(&mut c);
            save(&c, name);
        }
        let goods = [("First aid", "$60"), ("Vest", "$400"), ("Pistol rounds, box of 50", "$45"), ("Halberd pump shotgun", "$1,900")];
        let shop = Sheet {
            title: "Corner market".into(),
            cash: "$1,250".into(),
            rows: goods.map(|(t, r)| Row { text: t.into(), right: r.into(), greyed: r.len() > 5, ..Default::default() }).to_vec(),
            chosen: 1,
            note: "Stops most of what a bullet does, until it is worn out.".into(),
            look: Look::Panel,
            ..Default::default()
        };
        shop.draw(&mut c);
        save(&c, "shop");
        for (sheet, name) in phone_pages() {
            sheet.draw(&mut c);
            save(&c, name);
        }

        let mut view = MapView { centre: city.from + city.size / 2.0, scale: 0.0 };
        for (scale, name) in [(0.0, "map-whole"), (0.9, "map-near")] {
            view.scale = scale;
            if scale > 0.0 {
                view.centre = route.path[0];
            }
            view.settle(&city, w, h);
            let marks = ICONS.iter().enumerate().map(|(i, (icon, _))| Mark {
                at: route.path[0] + Vec2::new(i as f32 * 26.0 - 80.0, (i * i % 7) as f32 * 14.0 - 40.0),
                icon: *icon,
                far: true,
            });
            let map = MapShown {
                view,
                player: route.path[0],
                face: Vec2::new(1.0, 0.3),
                marks: marks.collect(),
                lines: vec![Track {
                    name: "Line 1".into(),
                    ink: [255, 224, 96, 255],
                    path: vec![Vec2::new(-400.0, -300.0), route.path[0]],
                }],
                kinds: ICONS.map(|(icon, _)| Kind { icon, shown: icon != Icon::Shop }).to_vec(),
                focus: Some(4),
                route: line.clone(),
                route_ink: ROUTE_MARKER,
                search: Some(Search { at: route.path[0] + 50.0, radius: 80.0, wide: 128.0, ink: BLUE }),
                grounds: Vec::new(),
                status: "Downtown  -  Marker, 640 m".into(),
                hint: Bindings::default().say("Click: mark  Wheel: zoom  {legend}: list  {mark-after}: next  {cancel}: back", Side::Keys),
                contrast: false,
                friends: Vec::new(),
            };
            let t = Instant::now();
            map.draw(&mut c, &city);
            note(format!("{w}x{h}: {name}"), t, 1);
            save(&c, name);
        }
        // The same for a player who asked for strong contrast, other colours and solid subtitles.
        c.manner = Manner { contrast: true, colours: 1, back: 2 };
        draw(&mut c, &city, &full(w, h, route.path[0], &line), None);
        save(&c, "play-contrast");
        c.manner = Manner { contrast: false, colours: 2, back: 0 };
        draw(&mut c, &city, &full(w, h, route.path[0], &line), None);
        save(&c, "play-blue-yellow");
        c.manner = Manner::default();
        draw_loading(&mut c, 0.6);
        save(&c, "loading");
        draw_down(&mut c, false, 8);
        save(&c, "down");
        draw_down(&mut c, true, 4);
        save(&c, "arrested");
    }
    std::fs::write(folder.join("times.txt"), times).unwrap();
}

/// The phone's first page with every app there is, its contacts and a job.
fn phone_pages() -> [(Sheet, &'static str); 3] {
    let row = |(t, r, greyed): (&str, &str, bool)| Row { text: t.into(), right: r.into(), greyed, ..Default::default() };
    let apps = [
        ("Abandon mission", "The Long Way Round", false),
        ("Contacts", "2 missions", false),
        ("Jobs", "", false),
        ("Messages", "3 new", false),
        ("Call a taxi", "", false),
        ("Play again", "14", false),
        ("Camera", "", false),
        ("Pictures", "7", false),
        ("Windowsill", "", false),
        ("People", "5 of 31", false),
        ("Bird book", "3 of 40", false),
        ("Car scanner", "", false),
        ("Bus driver", "", false),
        ("Quick save", "", true),
    ];
    let hint = "Enter: choose  Esc: back".to_owned();
    let home = Sheet {
        title: "Phone".into(),
        cash: "$8,659".into(),
        corner: "14:20".into(),
        rows: apps.map(row).to_vec(),
        chosen: 1,
        note: "People who have something for you to do.".into(),
        hint: hint.clone(),
        look: Look::PhoneHome,
        ..Default::default()
    };
    let people = [("Dolores Finch", "The Long Way Round", false), ("Ada Bell", "Cold Coffee", false), ("Barnaby", "", true)];
    let contacts = Sheet {
        title: "Contacts".into(),
        rows: people.map(row).to_vec(),
        note: "Somebody took the wrong suitcase from the motel, and she would like it back before breakfast.".into(),
        look: Look::Phone,
        ..home.clone()
    };
    let job = Sheet { title: "Ada - Cold Coffee".into(), rows: vec![row(("Take the job", "$400", false))], chosen: 0, ..contacts.clone() };
    [(home, "phone-home"), (contacts, "phone-contacts"), (job, "phone-job")]
}

#[test]
fn the_phone_fits_every_screen_and_its_icons_have_their_whole_names() {
    for (w, h) in SIZES {
        for (sheet, name) in phone_pages() {
            let p = sheet.places(w, h);
            let inside = |a: &Area| a.x >= p.panel.x && a.y >= p.panel.y && a.x + a.w <= p.panel.x + p.panel.w && a.y + a.h <= p.note.y;
            assert!(p.panel.x >= 0 && p.panel.y >= 0 && p.panel.y + p.panel.h <= h, "{name} at {w} x {h}");
            assert!(p.rows.iter().all(inside) && !p.rows.is_empty(), "{name} at {w} x {h}: {:?}", p.rows);
            // Whatever is chosen is on the screen, and a click finds it.
            for chosen in 0..sheet.rows.len() {
                let sheet = Sheet { chosen, ..sheet.clone() };
                let p = sheet.places(w, h);
                let a = p.rows[chosen - p.first];
                assert!(sheet.rows[chosen].greyed || sheet.at(w, h, (a.x + a.w / 2, a.y + a.h / 2)) == Some((chosen, None)));
            }
        }
    }
    let (home, _) = &phone_pages()[0];
    let tile = home.places(640, 360).rows[0].w - 3;
    // In two lines at most, without a word broken in the middle.
    let fits = |t: &str| wrap(t, tile).len() <= 2 && t.split(' ').all(|w| width(w) <= tile);
    let long: Vec<_> = home.rows.iter().filter(|r| !fits(&r.text)).map(|r| r.text.as_str()).collect();
    assert!(long.is_empty(), "{long:?} in {tile} dots");
}

#[test]
fn a_contact_is_heard_out_on_the_phone() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions");
    let mut jobs = 0;
    for file in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
        if file.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let mission: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let Some(about) = mission["about"].as_str() else { continue };
        jobs += 1;
        let row = Row { text: "Take the job".into(), ..Default::default() };
        let sheet = Sheet {
            title: "Phone".into(),
            rows: vec![row; 12],
            note: about.into(),
            hint: "back".into(),
            look: Look::Phone,
            ..Default::default()
        };
        for (w, h) in SIZES {
            let p = sheet.places(w, h);
            assert!(wrap(about, p.note.w).len() as i32 * LINE <= p.note.h, "{} is cut at {w} x {h}", file.display());
            assert!(p.panel.y >= 0 && p.panel.y + p.panel.h <= h && !p.rows.is_empty());
        }
    }
    assert!(jobs > 30, "{jobs} jobs");
}

#[test]
fn every_answer_in_the_stories_fits_the_menu() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions");
    // Rich players see as much as the others.
    let cash = "$9,999,999";
    let (mut answers, mut cut_off) = (0, Vec::new());
    for file in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
        if file.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let mission: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        for goal in mission["goals"].as_array().into_iter().flatten().filter(|g| g["goal"] == "choice") {
            let title = goal["ask"].as_str().unwrap().to_owned();
            let picks = goal["picks"].as_array().unwrap();
            let rows: Vec<Row> = picks.iter().map(|p| Row { text: p["text"].as_str().unwrap().into(), ..Default::default() }).collect();
            for pick in picks {
                answers += 1;
                let (text, note) = (pick["text"].as_str().unwrap(), pick["note"].as_str().unwrap_or(""));
                let sheet = Sheet { title: title.clone(), cash: cash.into(), rows: rows.clone(), note: note.into(), ..Default::default() };
                for (w, h) in SIZES {
                    let p = sheet.places(w, h);
                    let fits = [
                        (text, width(text) <= p.text_room()),
                        (title.as_str(), width(&title) <= p.title.w - width(cash) - 10),
                        (note, wrap(note, p.note.w).len() as i32 * LINE <= p.note.h),
                        ("a row", p.rows.len() == rows.len()),
                    ];
                    let short = fits.into_iter().filter(|f| !f.1);
                    cut_off.extend(short.map(|(what, _)| format!("{} at {w} x {h}: {what}", mission["id"])));
                }
            }
        }
    }
    assert!(cut_off.is_empty(), "cut off:\n{}", cut_off.join("\n"));
    assert!(answers > 60, "{answers} answers");
}

#[test]
fn a_line_that_is_walked_in_part_has_the_same_dots() {
    // Kept inside a small area, once walked whole and once only there.
    let area = Area::new(20, 30, 50, 40);
    let mut seed = 7u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 8) % 14_400) as f32 / 16.0 - 400.0
    };
    for n in 0..3000 {
        let (from, to) = ((next(), next()), (next(), next()));
        let to = match n % 10 {
            0 => (from.0, to.1),
            1 => (to.0, from.1),
            2 => from,
            _ => to,
        };
        let thick = 1 + n % 6;
        let [a, b] = [Area::new(-9000, -9000, 18_000, 18_000), area].map(|walked| {
            let mut c = Canvas::new(100, 100);
            c.line_in(walked, from, to, thick, [200, 100, 50, 90], |x, y| area.holds(x, y));
            c.dots
        });
        assert!(a == b, "{from:?} to {to:?}, {thick} thick");
    }
}

#[test]
fn play_together_is_offered_only_when_the_game_can_and_the_host_alone_chooses() {
    let (mut settings, mut bindings, saves) = (Settings::default(), Bindings::default(), saves());
    let mut desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &saves, no_save: "" };
    let mut pages = Pages::default();
    pages.show(Page::Pause);
    let rows = |pages: &Pages, desk: &Desk| pages.sheet(desk).unwrap().rows.iter().map(|r| r.text.clone()).collect::<Vec<_>>();
    assert!(!rows(&pages, &desk).contains(&"Play together".to_string()));
    pages.party.available = true;
    assert!(rows(&pages, &desk).contains(&"Play together".to_string()));

    pages.show(Page::Together);
    let sheet = pages.sheet(&desk).unwrap();
    let row = |text: &str| sheet.rows.iter().position(|r| r.text == text).unwrap_or_else(|| panic!("no row {text}"));
    assert_eq!((sheet.rows[row("Money")].right.as_str(), sheet.rows[row("Game")].right.as_str()), ("Each their own", "Free"));
    // A pad alone writes an address.
    pages.point(row("Friend's address"), None);
    pages.press(Nav::Accept, &mut desk);
    for nav in [Nav::More, Nav::Up, Nav::More, Nav::Down, Nav::More, Nav::Less] {
        pages.press(nav, &mut desk);
    }
    assert_eq!(pages.press(Nav::Accept, &mut desk), Some(Do::Changed));
    assert_eq!(desk.settings.join_address, "b-");
    pages.point(row("Join"), None);
    assert_eq!(pages.press(Nav::Accept, &mut desk), Some(Do::Party(PartyOrder::Join)));

    pages.party.state = PartyState::Joined;
    let sheet = pages.sheet(&desk).unwrap();
    assert!(sheet.rows.iter().filter(|r| ["Money", "Friends can hurt each other", "Game"].contains(&r.text.as_str())).all(|r| r.greyed));
}
