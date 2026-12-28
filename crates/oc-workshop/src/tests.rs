use crate::{
    book::Book,
    page::{Did, Key, Page, View},
    shape::{Corner, Face, Frame, board, coat, deck, fittings, kit, plate_place},
    tune::*,
};
use glam::{Vec2, Vec3};
use serde_json::json;

const CAR: Subject = Subject { kind: Kind::Car, livery: false, convertible: false, winged: false, sides: false };

// ---- what is for sale, and what it does

#[test]
fn everything_has_a_price_and_the_whole_car_costs_three_thousand() {
    let dearest = |s: Slot| s.choices().iter().map(|c| c.price).max().unwrap();
    for slot in SLOTS {
        let choices = slot.choices();
        assert!(!slot.name().is_empty() && !slot.note().is_empty());
        assert!(choices.iter().all(|c| !c.name.is_empty() && !c.note.is_empty()));
        assert!(choices.iter().all(|c| (0..=480).contains(&c.price)), "{slot:?}");
        assert!(dearest(slot) >= 30, "{slot:?} is not given away");
        // What the works fitted costs nothing, so that everything can be taken off again.
        if !matches!(slot, Slot::Paint | Slot::Plate | Slot::Name) {
            assert_eq!(choices[0].price, 0, "{slot:?}");
        }
    }
    let all: i64 = SLOTS.into_iter().map(dearest).sum();
    assert!((2900..3500).contains(&all), "everything of the best: ${all}");
}

#[test]
fn each_part_changes_the_driving_its_own_way() {
    let with = |f: fn(&mut Tune)| {
        let mut t = Tune::default();
        f(&mut t);
        t
    };
    assert_eq!(Tune::default().drive(0.4, 30.0), Drive::default(), "a car without tuning drives as before");
    for n in 1..4u8 {
        let (less, more) = (Tune { engine: n - 1, ..Tune::default() }, Tune { engine: n, ..Tune::default() });
        assert!(more.drive(0.0, 0.0).power > less.drive(0.0, 0.0).power);
        let (less, more) = (Tune { brakes: n - 1, ..Tune::default() }, Tune { brakes: n, ..Tune::default() });
        assert!(more.drive(0.0, 0.0).bite > less.drive(0.0, 0.0).bite);
        let (less, more) = (Tune { suspension: n - 1, ..Tune::default() }, Tune { suspension: n, ..Tune::default() });
        let (a, b) = (less.drive(0.0, 0.0), more.drive(0.0, 0.0));
        assert!(b.stiff > a.stiff && b.lean < a.lean && more.drop() > less.drop());
        let (less, more) = (Tune { armour: n - 1, ..Tune::default() }, Tune { armour: n, ..Tune::default() });
        assert!(more.plating() < less.plating() && more.drive(0.0, 0.0).power < less.drive(0.0, 0.0).power);
    }
    let (sport, slick, rain) = (with(|t| t.tyres = 1), with(|t| t.tyres = 2), with(|t| t.tyres = 3));
    let grip = |t: &Tune, wet: f32| t.drive(wet, 0.0).grip;
    assert!(grip(&slick, 0.0) > grip(&sport, 0.0) && grip(&sport, 0.0) > grip(&rain, 0.0));
    assert!(grip(&slick, 1.0) < 0.85 && grip(&sport, 1.0) > 1.0 && grip(&rain, 1.0) > 1.2);
    let wing = with(|t| t.spoiler = 3);
    assert!((grip(&wing, 0.0) - 1.0).abs() < 1e-6 && wing.drive(0.0, 50.0).grip > 1.04, "a wing works only at speed");
}

#[test]
fn a_dearer_boost_gives_more_of_it() {
    let boost = |boost: u8| Tune { boost, ..Tune::default() }.boost();
    assert_eq!(boost(0), None);
    let [a, b, c] = [1, 2, 3].map(|n| boost(n).unwrap());
    assert!(a.0 < b.0 && b.0 < c.0 && a.1 <= b.1 && b.1 < c.1, "{a:?} {b:?} {c:?}");
    assert_eq!(Tune { boost: 9, ..Tune::default() }.boost(), None, "a number nobody sells");
}

#[test]
fn not_everything_fits_everywhere() {
    let count = |to: Subject| SLOTS.iter().filter(|s| s.fits(to)).count();
    assert_eq!(count(Subject { sides: true, ..CAR }), SLOTS.len());
    assert_eq!(count(CAR), SLOTS.len() - 1, "a name goes on a van");
    let bike = Subject { kind: Kind::Bike, ..CAR };
    assert!([Slot::Armour, Slot::Wheels, Slot::Windows, Slot::Spoiler, Slot::Pattern].iter().all(|s| !s.fits(bike)));
    assert!([Slot::Engine, Slot::Brakes, Slot::Paint, Slot::Plate, Slot::Horn].iter().all(|s| s.fits(bike)));
    assert!(!Slot::Spoiler.fits(Subject { kind: Kind::Lorry, ..CAR }) && !Slot::Spoiler.fits(Subject { winged: true, ..CAR }));
    let taxi = Subject { livery: true, ..CAR };
    assert!(!Slot::Paint.fits(taxi) && !Slot::Second.fits(taxi) && Slot::Wheels.fits(taxi));
}

#[test]
fn horns_and_smoke_are_there_for_every_choice() {
    for n in 0..Slot::Horn.choices().len() as u8 {
        let sound = Tune { horn: n, ..Tune::default() }.horn_sound();
        assert_eq!(sound.is_some(), n > 0);
        assert!(sound.is_none_or(|s| ["horn_high", "horn_dual", "horn_deep"].contains(&s.0) && s.1 > 0.4 && s.2 <= 1.2));
    }
    for n in 0..Slot::Smoke.choices().len() as u8 {
        assert_eq!(Tune { smoke: n, ..Tune::default() }.smoke_colour().is_some(), n > 0);
    }
    for n in 0..Slot::Second.choices().len() as u8 {
        assert_eq!(Tune { second: n, ..Tune::default() }.second_colour(), (n > 0).then(|| COLOURS[n as usize - 1].1));
    }
}

// ---- the page

fn open(page: &mut Page, slot: Slot) {
    let row = page.rows(0).iter().position(|r| r.text == slot.name()).expect("it is on the list");
    page.point(row);
    assert_eq!(page.press(Key::Accept, 0), Did::Opened);
}

#[test]
fn a_part_is_tried_at_once_and_bought_with_two_presses() {
    let mut p = Page::new(CAR, Tune::default(), 0x123456, "");
    assert_eq!((p.rows(0).len(), p.rows(0)[6].right.as_str()), (SLOTS.len(), "Own colour"));
    assert_eq!(p.press(Key::Accept, 500), Did::Opened);
    assert_eq!(p.view(), View::Choices(Slot::Engine));
    assert_eq!(p.press(Key::Down, 500), Did::Moved);
    assert_eq!((p.trying().0.engine, p.trying().2, p.tune.engine), (1, Some(Slot::Engine), 0));
    assert_eq!(p.press(Key::Accept, 500), Did::Asked);
    // Whoever looks at something else is asked again.
    p.press(Key::Down, 500);
    p.press(Key::Up, 500);
    assert_eq!(p.press(Key::Accept, 500), Did::Asked);
    assert_eq!(p.press(Key::Accept, 500), Did::Fitted { slot: Slot::Engine, price: 140 });
    assert_eq!((p.tune.engine, p.rows(500)[1].right.as_str()), (1, "Fitted"));
    assert_eq!(p.press(Key::Accept, 500), Did::Refused, "not twice");
    // Back to the works' own, for nothing and at once.
    p.press(Key::Up, 0);
    assert_eq!(p.press(Key::Accept, 0), Did::Fitted { slot: Slot::Engine, price: 0 });
    assert!(p.tune.is_standard());
    assert_eq!((p.press(Key::Back, 0), p.view(), p.index()), (Did::Back, View::Slots, 0));
    p.press(Key::Up, 0);
    assert_eq!(p.press(Key::Accept, 0), Did::Shut, "the last row drives on");
}

#[test]
fn it_refuses_the_poor_and_the_senseless() {
    let mut p = Page::new(CAR, Tune::default(), COLOURS[0].1, "a hint");
    assert_eq!(p.note(), "a hint");
    open(&mut p, Slot::Armour);
    p.point(3);
    assert!(p.rows(399)[3].greyed && !p.rows(400)[3].greyed);
    assert_eq!(p.press(Key::Accept, 399), Did::Refused);
    assert_eq!(p.note(), "Can't afford");
    p.press(Key::Back, 399);
    // Stripes of no colour.
    open(&mut p, Slot::Pattern);
    p.point(2);
    assert_eq!(p.press(Key::Accept, 1000), Did::Refused);
    assert_eq!(p.note(), "Choose a second colour first");
    p.press(Key::Back, 0);
    assert!(!p.point(99) && !p.point(p.index()), "the mouse beside the list, or where it was");
    assert!(matches!(p.press(Key::Left, 0), Did::Turned(by) if by > 0.0));
    // Paint: the first colour is on it already, the second is seen before it is bought.
    open(&mut p, Slot::Paint);
    assert_eq!(p.press(Key::Accept, 1000), Did::Refused);
    p.press(Key::Down, 1000);
    assert_eq!((p.trying().1, p.paint), (COLOURS[1].1, COLOURS[0].1));
}

#[test]
fn typing_a_plate_still_needs_confirmation() {
    let mut p = Page::new(CAR, Tune::default(), 0, "");
    open(&mut p, Slot::Plate);
    p.type_in("wasd 1");
    assert_eq!(p.press(Key::Accept, 50), Did::Opened);
    assert_eq!(p.trying().0.plate, "WASD 1");
    assert_eq!(p.press(Key::Accept, 50), Did::Asked);
    assert!(!p.writing());
    assert_eq!(p.press(Key::Accept, 50), Did::Fitted { slot: Slot::Plate, price: 50 });
}
#[test]
fn plates_are_written_letter_by_letter() {
    let mut p = Page::new(CAR, Tune::default(), 0, "");
    open(&mut p, Slot::Plate);
    assert_eq!((p.view(), p.text().as_str()), (View::Plate, "MINE 01"));
    p.press(Key::Left, 0);
    assert_eq!(p.trying().0.plate, "LINE 01");
    p.point(PLATE);
    assert_eq!(p.press(Key::Accept, 49), Did::Refused);
    assert_eq!(p.press(Key::Accept, 50), Did::Asked);
    assert_eq!(p.press(Key::Accept, 50), Did::Fitted { slot: Slot::Plate, price: PLATE_PRICE });
    assert_eq!(p.tune.plate, "LINE 01");
    // All gaps: the plates come off, for nothing.
    for i in 0..PLATE {
        p.point(i);
        for _ in 0..LETTERS.len() {
            if p.rows(0)[i].right != "< gap >" {
                p.press(Key::Left, 0);
            }
        }
    }
    p.point(PLATE);
    assert_eq!(p.press(Key::Accept, 0), Did::Fitted { slot: Slot::Plate, price: 0 });
    assert!(p.tune.is_standard());
    assert_eq!((plate(" ab-12 xyz99"), plate("øæå!")), ("AB12 X".to_string(), String::new()));
}

#[test]
fn a_van_bears_a_name_of_ones_own() {
    let van = Subject { kind: Kind::Lorry, sides: true, ..CAR };
    let mut p = Page::new(van, Tune::default(), 0, "");
    open(&mut p, Slot::Name);
    assert_eq!((p.view(), p.trying().0.name.as_str()), (View::Name, "AND SONS"));
    p.type_in("salt and sons co");
    assert_eq!(p.trying().0.name, "SALT AND SON");
    assert_eq!((p.press(Key::Accept, 60), p.press(Key::Accept, 60)), (Did::Asked, Did::Fitted { slot: Slot::Name, price: NAME_PRICE }));
    assert_eq!(p.press(Key::Accept, 60), Did::Refused);
    assert_eq!(p.tune.name, "SALT AND SON");
    let mut book = Book::default();
    book.note(1, &p.tune);
    assert_eq!(Book::read(Some(&book.write())), book);
    assert_eq!(Tune { name: "much too long a name".into(), ..Tune::default() }.tidy().name, "MUCH TOO LON");
    // All gaps: it is painted over, for nothing.
    p.point(0);
    p.type_in(" ");
    for i in 1..NAME {
        p.point(i);
        p.type_in(" ");
    }
    p.point(NAME);
    assert_eq!(p.press(Key::Accept, 0), Did::Fitted { slot: Slot::Name, price: 0 });
    assert!(p.tune.is_standard());
}

#[test]
fn decals_preview_independently_and_charge_once_per_place() {
    use crate::decal::{Decal, Design, PRICE};
    let mut p = Page::new(CAR, Tune::default(), 0, "");
    open(&mut p, Slot::Decals);
    for place in 0..4 {
        p.point(place);
        assert_eq!(p.press(Key::Accept, PRICE), Did::Opened);
        assert_eq!(p.view(), View::Decal(place));
        let design = match place {
            0 | 3 => {
                p.point(1);
                p.press(Key::Left, 0);
                assert_eq!(p.rows(0)[1].right, "< 99 >");
                if place == 3 {
                    p.press(Key::Right, 0);
                }
                Design::Number(if place == 0 { 99 } else { 0 })
            }
            1 => {
                p.press(Key::Right, 0);
                p.point(1);
                p.press(Key::Left, 0);
                Design::Drawing(11)
            }
            _ => {
                p.press(Key::Left, 0);
                p.point(1);
                p.press(Key::Accept, 0);
                assert!(p.writing());
                p.type_in("SWELL 7");
                assert_eq!(p.trying().0.decals[2].unwrap().design.label(), "SWELL 7");
                p.press(Key::Accept, 0);
                p.press(Key::Accept, 0);
                assert!(!p.writing());
                Design::Text(*b"SWELL 7     ")
            }
        };
        for i in 2..5 {
            p.point(i);
            p.press(Key::Right, 0);
        }
        let d = Decal { design, colour: 1, size: 2, shift: 2 };
        assert_eq!(p.trying().0.decals[place], Some(d));
        assert_eq!(p.tune.decals[place], None);
        p.point(5);
        assert_eq!(p.press(Key::Accept, PRICE - 1), Did::Refused);
        assert_eq!(p.press(Key::Accept, PRICE), Did::Asked);
        assert_eq!(p.press(Key::Accept, PRICE), Did::Fitted { slot: Slot::Decals, price: PRICE });
        assert_eq!(p.view(), View::Panels);
        assert_eq!(p.tune.decals[place], Some(d));
    }
    let mut book = Book::default();
    book.note(12, &p.tune);
    let mut saved = book.write();
    assert_eq!(Book::read(Some(&saved)), book);
    saved["12"]["finish"] = json!("newer");
    saved["12"]["decals"][1]["design"] = json!({"Drawing":82});
    let loaded = Book::read(Some(&saved));
    let decals = loaded.0[&12].decals;
    assert_eq!(decals[1], None);
    assert_eq!(decals.iter().flatten().count(), 3);
    p.point(1);
    p.press(Key::Accept, 0);
    p.point(6);
    assert_eq!(p.press(Key::Accept, 0), Did::Fitted { slot: Slot::Decals, price: 0 });
    assert_eq!(p.tune.decals, decals);
    assert!(!Slot::Decals.fits(Subject { livery: true, ..CAR }));
    let mut open_car = Page::new(Subject { convertible: true, ..CAR }, Tune::default(), 0, "");
    open(&mut open_car, Slot::Decals);
    open_car.point(1);
    assert_eq!(open_car.press(Key::Accept, PRICE), Did::Refused);
}

// ---- the save

#[test]
fn his_cars_keep_what_is_fitted_and_a_bad_line_harms_nothing() {
    let mut book = Book::default();
    let tune = Tune { engine: 2, second: 4, pattern: 2, plate: "RUST 7".into(), ..Tune::default() };
    book.note(3, &tune);
    book.note(4, &tune);
    book.note(4, &Tune::default());
    assert_eq!((book.0.len(), Book::read(Some(&book.write()))), (1, book.clone()));
    book.keep(|id| id != 3);
    assert!(book.0.is_empty() && Book::read(None).0.is_empty() && Book::read(Some(&json!("?"))).0.is_empty());
    let odd = json!({ "3": { "engine": 9, "plate": "toolongplate" }, "x": { "horn": 1 }, "4": { "engine": "no" }, "5": {} });
    let book = Book::read(Some(&odd));
    assert_eq!(book.0.keys().copied().collect::<Vec<_>>(), [3]);
    assert_eq!((book.0[&3].engine, book.0[&3].plate.as_str()), (3, "TOOLONG"));
}

// ---- shapes, on a body of two boxes

fn cuboid(out: &mut Vec<Corner>, low: Vec3, high: Vec3) {
    let (c, h) = ((low + high) / 2.0, (high - low) / 2.0);
    for axis in 0..3 {
        for end in [-1.0, 1.0] {
            let n = Vec3::AXES[axis] * end;
            let (u, v) = (Vec3::AXES[(axis + 1) % 3] * end, Vec3::AXES[(axis + 2) % 3]);
            let corner = |a: f32, b: f32| {
                let p = c + (n + u * a + v * b) * h;
                [p.x, p.y, p.z, n.x, n.y, n.z, 0.0, 0.0]
            };
            let q = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
            out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
    }
}
fn body() -> (Vec<Corner>, Frame) {
    let mut out = Vec::new();
    cuboid(&mut out, Vec3::new(-0.9, 0.3, -2.1), Vec3::new(0.9, 0.9, 2.1));
    cuboid(&mut out, Vec3::new(-0.7, 0.9, -0.8), Vec3::new(0.7, 1.4, 0.8));
    (out, Frame { size: Vec3::new(1.8, 1.4, 4.2), z: [-2.1, 2.1], belly: 0.3, belt: 0.9, bike: false, open: false, plates: [None; 2] })
}
fn at(c: &Corner) -> Vec3 {
    Vec3::new(c[0], c[1], c[2])
}
fn facing(t: &[Corner]) -> Vec3 {
    (at(&t[1]) - at(&t[0])).cross(at(&t[2]) - at(&t[0]))
}

#[test]
fn the_second_colour_covers_its_part_and_loses_nothing() {
    let (body, frame) = body();
    let whole: f32 = body.chunks_exact(3).map(|t| facing(t).length() / 2.0).sum();
    // The cabin above the belt; the flanks below 42 % of it, with the belly; two stripes over all but the flanks.
    let low = 0.6 * 0.42;
    let wanted = [(4.0 + 2.0) * 0.47 + 1.4 * 1.6, 1.8 * 4.2 + (3.6 + 8.4) * low, 6.624];
    for (pattern, wanted) in wanted.into_iter().enumerate() {
        let parts = coat(&body, &frame, pattern as u8);
        let area = |second: Option<bool>| -> f32 {
            parts.iter().filter(|p| second.is_none_or(|s| s == p.1)).map(|p| facing(&p.0).length() / 2.0).sum()
        };
        assert!((area(None) - whole).abs() < 0.01, "{pattern}: nothing is lost");
        assert!((area(Some(true)) - wanted).abs() < 0.02, "{pattern}: {} and not {wanted}", area(Some(true)));
        for (t, _) in &parts {
            let n = facing(t);
            assert!(n.length() < 1e-6 || n.normalize().dot(Vec3::new(t[0][3], t[0][4], t[0][5])) > 0.99, "turned inside out");
        }
    }
}

#[test]
fn patterns_conserve_the_skin_and_use_both_colours() {
    let (body, frame) = body();
    let area = |t: &[Corner]| facing(t).length() * 0.5;
    let whole: f32 = body.chunks_exact(3).map(area).sum();
    for pattern in 3..FADE {
        let pieces = coat(&body, &frame, pattern);
        let all: f32 = pieces.iter().map(|(t, _)| area(t)).sum();
        let other: f32 = pieces.iter().filter(|(_, second)| *second).map(|(t, _)| area(t)).sum();
        assert!((all - whole).abs() < 0.01 && other > 0.1 && other < whole - 0.1, "{pattern}: {all} / {other}");
        assert!(pieces.len() < 1500);
    }
    let taxi = Subject { livery: true, ..CAR };
    assert!(!Slot::Finish.fits(taxi) && !Slot::Pattern.fits(taxi));
    assert_eq!(Tune { finish: 99, pattern: 99, ..Tune::default() }.tidy(), Tune::default());
}

#[test]
fn plates_and_spoilers_sit_on_the_body() {
    let (body, frame) = body();
    for end in [-1.0, 1.0] {
        let p = plate_place(&body, &frame, end).expect("there is room");
        assert!((p.z - 2.1 * end).abs() < 1e-3 && p.y > 0.4 && p.y < 0.82, "{p}");
    }
    let place = deck(&body, &frame).expect("a boot");
    assert!((place - Vec2::new(0.9, -2.06)).length() < 0.01, "{place}");
    let lip = kit(&body, &frame, &Tune { spoiler: 1, ..Tune::default() }, 0x111111);
    assert!(lip.len() == 6 && lip.iter().all(|f| f.colour == 0x111111), "in the colour of the car");
    let centre = lip.iter().flat_map(|f| f.corners).sum::<Vec3>() / 24.0;
    for f in &lip {
        let n = (f.corners[1] - f.corners[0]).cross(f.corners[3] - f.corners[0]);
        assert!(n.dot(f.corners[0] - centre) > 0.0, "it looks outwards");
    }
    // One that is drawn there already is covered; where the body has no such place, it is as without one.
    let known = Frame { plates: [Some(0.42), Some(3.0)], ..frame };
    assert!(plate_place(&body, &known, 1.0).is_some_and(|p| p.abs_diff_eq(Vec3::new(0.0, 0.42, 2.1), 1e-3)));
    assert_eq!(plate_place(&body, &known, -1.0), plate_place(&body, &frame, -1.0));
    let bike = Frame { bike: true, ..frame };
    assert!(deck(&body, &bike).is_none() && plate_place(&body, &bike, 1.0).is_none() && plate_place(&body, &bike, -1.0).is_some());
}

#[test]
fn the_longest_text_stays_on_its_plate() {
    let (body, frame) = body();
    for text in ["WWWWWWW", "I", "MINE 01"] {
        let faces = kit(&body, &frame, &Tune { plate: text.into(), ..Tune::default() }, 0);
        // Two boards of six sides; the rest is ink.
        let ink: Vec<_> = faces.iter().filter(|f| (f.corners[0] - f.corners[2]).z == 0.0 && f.corners[0].z.abs() > 2.128).collect();
        assert!(ink.len() >= 2 * 5, "{text}: {}", ink.len());
        let half = board(&frame);
        let y = plate_place(&body, &frame, 1.0).unwrap().y;
        for c in ink.iter().flat_map(|f| f.corners) {
            assert!(c.x.abs() < half.x && (c.y - y).abs() < half.y, "{text}: {c}");
        }
        for f in &ink {
            let n = (f.corners[1] - f.corners[0]).cross(f.corners[3] - f.corners[0]);
            assert!(n.z * f.corners[0].z > 0.0, "read from outside");
        }
    }
}

#[test]
fn the_new_parts_sit_on_the_body_and_look_outwards() {
    let (body, frame) = body();
    let faces = |tune: Tune| kit(&body, &frame, &tune, 0x111111);
    let span = |faces: &[Face], axis: usize| {
        let all = faces.iter().flat_map(|f| f.corners).map(|c| c[axis]);
        [all.clone().fold(f32::MAX, f32::min), all.fold(f32::MIN, f32::max)]
    };
    // In front and behind, but no deeper than a foot and never on the road.
    for bumpers in 1..=3 {
        let all = faces(Tune { bumpers, ..Tune::default() });
        let ([low, high], [rear, front]) = (span(&all, 1), span(&all, 2));
        assert!(low > 0.04 && high < frame.belt && front > 2.1 && front < 2.4, "{bumpers}: {low} {high} {front}");
        assert_eq!(rear < -2.1, bumpers == 2, "{bumpers}: behind too");
    }
    for bonnet in 1..=3 {
        let all = faces(Tune { bonnet, ..Tune::default() });
        let ([_, high], [rear, front]) = (span(&all, 1), span(&all, 2));
        assert!(high > 0.9 && high < 1.1 && rear > 0.8 && front < 2.1, "{bonnet}: {high} {rear} {front}");
    }
    for skirts in 1..=2 {
        let all = faces(Tune { skirts, ..Tune::default() });
        let ([right, left], [rear, front]) = (span(&all, 0), span(&all, 2));
        assert!(left > 0.9 && left < 1.05 && right < -0.9, "{skirts}: {right} {left}");
        // Between the wheels.
        assert!(rear > -1.2 && front < 1.2, "{skirts}: {rear} {front}");
    }
    for (exhaust, pipes) in [(1, 2), (2, 4), (3, 2)] {
        assert_eq!(fittings(&body, &frame, &Tune { exhaust, ..Tune::default() }, 0).len(), pipes, "{exhaust}");
    }
    // A strip that is turned inside out would not be drawn.
    let nose = faces(Tune { bumpers: 2, ..Tune::default() });
    for f in nose.iter().filter(|f| f.corners.iter().all(|c| c.z > 2.15)) {
        assert!((f.corners[1] - f.corners[0]).cross(f.corners[2] - f.corners[0]).z >= -1e-6, "{f:?}");
    }
    let all = Tune { bumpers: 2, bonnet: 3, skirts: 2, exhaust: 2, ..Tune::default() };
    assert!(faces(all.clone()).len() < 400);
    assert!(kit(&body, &Frame { bike: true, ..frame }, &all, 0).is_empty(), "none of it fits a bike");
}
