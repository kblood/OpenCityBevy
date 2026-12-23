use crate::{
    closet::*,
    codes::*,
    page::*,
    pieces::{PIECES, Place, Sewn, find},
};
use serde_json::json;
use std::collections::HashSet;

fn on(id: &str, colour: usize) -> On {
    On { piece: find(id).unwrap(), colour }
}
fn dressed(pieces: &[(&str, usize)]) -> Style {
    let mut s = Style::default();
    s.take_off(Place::Jacket);
    pieces.iter().for_each(|(id, colour)| s.wear(on(id, *colour)));
    s
}
fn press(page: &mut Page, closet: &mut Closet, cash: i64, keys: &[Key]) -> Deed {
    keys.iter().fold(Deed::default(), |_, k| page.press(*k, closet, cash))
}
use Key::*;

#[test]
fn the_catalogue_is_sound() {
    let ids: HashSet<&str> = PIECES.iter().map(|p| p.id).collect();
    assert_eq!(ids.len(), PIECES.len());
    for p in &PIECES {
        assert!(!p.colours.is_empty() && p.name.is_ascii(), "{}", p.id);
        assert_eq!(p.legs.is_some(), p.place == Place::Set, "{}", p.id);
        assert!(!p.for_sale() || (8..=160).contains(&p.price), "{}", p.id);
        let names: HashSet<&str> = p.colours.iter().map(|c| c.name).collect();
        assert_eq!(names.len(), p.colours.len(), "{}", p.id);
    }
    assert_eq!(PIECES.iter().filter(|p| p.for_sale()).count(), 61);
}

#[test]
fn a_set_covers_the_clothes_and_gives_them_back() {
    let mut s = Style::default();
    let before = s.shown();
    s.wear(on("swim-suit", 1));
    assert_eq!((s.shown().top.sewn, s.shown().legs.sewn, s.shown().over), (Sewn::Swim, Sewn::Trousers, None));
    assert_eq!(s.shown().shoes.sewn, Sewn::Sandals);
    s.take_off(Place::Set);
    assert_eq!(s.shown(), before);
    // Ordinary clothes take a set off.
    s.wear(on("stewards", 0));
    assert_eq!(s.shown().hat.unwrap().main, 0x4f8a57);
    s.wear(on("chinos", 0));
    assert_eq!((s.at(Place::Set), s.shown().hat), (None, None));
}

#[test]
fn nobody_goes_without_top_legs_and_shoes() {
    let mut s = Style::default();
    Place::ALL.into_iter().for_each(|p| s.take_off(p));
    assert!(s.at(Place::Top).is_some() && s.at(Place::Legs).is_some() && s.at(Place::Shoes).is_some());
    assert!(s.at(Place::Jacket).is_none());
}

#[test]
fn a_dress_is_its_own_skirt_and_braces_go_under_a_jacket() {
    let s = dressed(&[("long-dress", 1), ("coat", 0)]).shown();
    assert_eq!((s.legs.sewn, s.legs.main), (Sewn::LongSkirt, s.top.main));
    assert_eq!(dressed(&[("dungarees", 0)]).shown().legs.sewn, Sewn::Bib);
    assert_eq!(dressed(&[("dungarees", 0), ("zip", 0)]).shown().legs.sewn, Sewn::Trousers);
}

#[test]
fn a_save_brings_everything_back() {
    let mut c = Closet::default();
    for id in ["swim-suit", "felt", "scarf", "polo"] {
        assert!(c.gain(find(id).unwrap()));
    }
    c.style.take_off(Place::Jacket);
    for (id, colour) in [("polo", 3), ("felt", 1), ("scarf", 2), ("swim-suit", 1)] {
        c.style.wear(on(id, colour));
    }
    (c.style.cut, c.style.dye, c.style.beard, c.style.arms) = (9, 8, 3, [0, 4]);
    let part = c.save();
    assert_eq!(Closet::load(Some(&part)), c);
    // The polo is still there under the swimsuit.
    let mut c = Closet::load(Some(&part));
    c.style.take_off(Place::Set);
    assert_eq!(c.style.at(Place::Top), Some(on("polo", 3)));
}

#[test]
fn a_spoilt_save_does_no_harm() {
    assert_eq!(Closet::load(None), Closet::default());
    assert_eq!(Closet::load(Some(&json!("nonsense"))), Closet::default());
    let part =
        json!({ "own": ["cap", "crown", 7], "worn": [["cap", 99], ["felt", 0], ["crown", 0], 3], "hair": ["Beehive"], "arms": "both" });
    let c = Closet::load(Some(&part));
    assert_eq!(c.style.at(Place::Hat), Some(on("cap", 0)));
    // Not owned, so not worn; and what must be worn is.
    assert!(!c.owns(find("felt").unwrap()));
    assert_eq!((c.style.at(Place::Top), c.style.at(Place::Jacket)), (Some(on("tee", 0)), None));
    assert_eq!((c.style.cut, c.style.arms), (0, [0, 0]));
}

#[test]
fn trying_on_is_free_and_buying_takes_two_presses() {
    let (mut c, mut p) = (Closet::default(), Page::new(Room::Shop));
    press(&mut p, &mut c, 100, &[Accept]);
    // It begins at what is worn: the tee.
    assert_eq!((p.row(), p.lines(&c)[0].right.as_str()), (0, "On"));
    press(&mut p, &mut c, 100, &[Down, Right]);
    assert_eq!(p.lines(&c)[1].right, "$15");
    let (tried, near) = p.tried(&c);
    assert_eq!((tried.at(Place::Top), near), (Some(on("stripe-tee", 1)), false));
    assert_eq!(c, Closet::default());
    assert_eq!(press(&mut p, &mut c, 14, &[Accept, Accept]).pay, None);
    assert_eq!(p.note(&c), "Can't afford");
    assert_eq!(press(&mut p, &mut c, 15, &[Accept]).pay, None);
    assert_eq!(p.note(&c), "Striped tee for $15? Press again");
    assert_eq!(press(&mut p, &mut c, 15, &[Accept]).pay, Some((15, "Striped tee")));
    assert_eq!(c.style.at(Place::Top), Some(on("stripe-tee", 1)));
    // Now it is owned: another colour costs nothing and one press.
    assert_eq!(press(&mut p, &mut c, 0, &[Right, Accept]).pay, None);
    assert_eq!(c.style.at(Place::Top), Some(on("stripe-tee", 2)));
    assert!(!press(&mut p, &mut c, 0, &[Back]).leave);
    assert!(press(&mut p, &mut c, 0, &[Back]).leave);
}

#[test]
fn a_question_is_forgotten_when_another_row_is_chosen() {
    let (mut c, mut p) = (Closet::default(), Page::new(Room::Shop));
    press(&mut p, &mut c, 500, &[Accept, Down, Accept]);
    // The mouse goes to the next row and clicks.
    p.choose(2, &c);
    assert_eq!(press(&mut p, &mut c, 500, &[Accept]).pay, None);
    assert_eq!(c, Closet::default());
}

#[test]
fn at_home_there_is_only_what_is_owned() {
    let (mut c, mut p) = (Closet::default(), Page::new(Room::Home));
    assert_eq!(p.things(Shelf::Pieces(Place::Legs), &c), [Thing::Piece(find("jeans").unwrap())]);
    let hats = p.shelves().iter().position(|s| *s == Shelf::Pieces(Place::Hat)).unwrap();
    p.choose(hats, &c);
    assert!(p.lines(&c)[hats].greyed);
    assert_eq!(press(&mut p, &mut c, 0, &[Accept]).sound, Some("menu-denied"));
    c.gain(find("cap").unwrap());
    // "Nothing" is chosen first, as no hat is worn.
    press(&mut p, &mut c, 0, &[Accept, Down, Accept]);
    assert_eq!(c.style.at(Place::Hat), Some(on("cap", 0)));
    press(&mut p, &mut c, 0, &[Up, Accept]);
    assert_eq!(c.style.at(Place::Hat), None);
}

#[test]
fn the_barber_takes_money_for_what_is_new_only() {
    let (mut c, mut p) = (Closet::default(), Page::new(Room::Barber));
    assert!(p.tried(&c).1);
    p.choose(4, &c);
    press(&mut p, &mut c, 100, &[Accept, Down]);
    let (tried, near) = p.tried(&c);
    assert!(!near, "an arm is not on the head");
    assert_eq!((tried.at(Place::Top), tried.at(Place::Jacket)), (Some(on("vest-top", 0)), None), "the arm is bare in the mirror");
    assert!(c.style.at(Place::Jacket).is_some(), "and the jacket stays on in the shop");
    assert_eq!(press(&mut p, &mut c, 100, &[Accept, Accept]).pay, Some((TATTOO, "Bands")));
    assert_eq!(c.style.arms, [0, 1]);
    assert_eq!(press(&mut p, &mut c, 100, &[Accept]).pay, None);
    assert_eq!(press(&mut p, &mut c, 100, &[Up, Accept, Accept]).pay, Some((BARE, "Bare arm")));
}

#[test]
fn a_mask_from_the_shop_goes_into_the_bag() {
    let (mut c, mut p) = (Closet::default(), Page::new(Room::Shop));
    p.choose(7, &c);
    assert_eq!(press(&mut p, &mut c, 50, &[Accept, Down, Accept, Accept]).pay, Some((8, "Folded scarf")));
    press(&mut p, &mut c, 50, &[Accept]);
    assert!(c.owns(find("scarf").unwrap()) && c.style.at(Place::Mask).is_none());
    let mut p = Page::new(Room::Home);
    p.choose(7, &c);
    press(&mut p, &mut c, 0, &[Accept, Down, Accept]);
    assert!(Marks::of(&c.style.shown()).masked);
}

#[test]
fn new_clothes_are_new_marks() {
    let old = Marks::of(&Style::default().shown());
    assert_eq!((old.top.0, old.legs.0, old.head.0), (0xd98a2b, 0x35496b, 0x3a2a22));
    let hoodie = Marks::of(&dressed(&[("hoodie", 1)]).shown());
    assert_eq!(hoodie.changes(&old), 1);
    assert_eq!(Marks::of(&dressed(&[("hoodie", 1), ("cap", 0)]).shown()).changes(&old), 2);
    // Under a knitted hood the hat does not count.
    let hood = Marks::of(&dressed(&[("cap", 1), ("ski-mask", 1)]).shown());
    assert_eq!((hood.head.0, hood.masked), (0x26282e, true));
}

const GROUPS: [Livery; 3] = [
    Livery { id: "courtesy", name: "The Courtesy", top: 0xc9b78f, legs: 0x5b4c3c, hat: None },
    Livery { id: "tide", name: "The Tide", top: 0x2c3e5a, legs: 0x30343a, hat: Some(0x1f2a3c) },
    Livery { id: "stewards", name: "The Civic Stewards", top: 0xe8e8e2, legs: 0x2f4a38, hat: Some(0x4f8a57) },
];

#[test]
fn every_group_can_be_dressed_as() {
    let who = |s: &Style| guise(&s.shown(), &GROUPS).map(|(l, k)| (l.id, k));
    assert_eq!(who(&Style::default()), None);
    let full = |id| Some((id, 1.0));
    assert_eq!(who(&dressed(&[("suit-jacket", 3), ("chinos", 1)])), full("courtesy"));
    let tide = [("hoodie", 1), ("work-trousers", 0), ("beanie", 0)];
    assert_eq!(who(&dressed(&tide)), full("tide"));
    assert_eq!(who(&dressed(&[("stewards", 0)])), full("stewards"));
    assert!(who(&dressed(&tide[..2])).is_some_and(|w| w.0 == "tide" && w.1 < 0.9));
    assert_eq!(who(&dressed(&tide[..1])), None);
    // Nobody trusts a mask.
    assert_eq!(who(&dressed(&[tide[0], tide[1], tide[2], ("scarf", 0)])), None);
}

#[test]
fn dress_codes_can_be_met_and_the_first_clothes_meet_none() {
    let first = Style::default();
    let evening = dressed(&[("white-shirt", 0), ("evening", 0), ("suit-trousers", 0)]);
    let neat = dressed(&[("polo", 0), ("chinos", 0)]);
    let dull = dressed(&[("sweater", 0), ("jeans", 0)]);
    for (code, yes, no) in [(Code::Evening, evening, neat), (Code::Neat, neat, dull), (Code::Plain, dull, first)] {
        assert!(code.met(&yes) && !code.met(&no) && !code.met(&first), "{code:?}");
    }
    assert!(Code::Evening.met(&dressed(&[("long-dress", 1)])));
    let mut masked = evening;
    masked.wear(on("carnival", 0));
    assert!(!Code::Evening.met(&masked));
}

#[test]
fn missions_bring_uniforms_once_their_goal_is_done() {
    assert_eq!(found("completion-day", 6, 9), Some("stewards"));
    // By another way that goal was never on.
    assert_eq!(found("completion-day", 5, 7), None);
    assert_eq!(found("cleaning-rota", 1, 0), None);
    assert_eq!(uniform_for("the-ledger", 2), Some("stewards"));
    assert_eq!(uniform_for("the-ledger", 4), None);
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions");
    let others = ["completion-day", "reserve-duty", "cleaning-rota", "the-ledger", "the-hedge-treaty"];
    for id in CODES.iter().map(|c| c.0).chain(others) {
        assert!(folder.join(format!("{id}.json")).is_file(), "{id}");
    }
    assert!(["stewards", "field", "overalls", "loft"].iter().all(|id| find(id).is_some_and(|i| !PIECES[i].for_sale())));
}

/// The numbers of the goals stand in our code, and the missions may be written anew.
#[test]
fn the_goals_with_uniforms_are_where_we_look_for_them() {
    let goals = |id: &str| -> Vec<serde_json::Value> {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../assets/missions/{id}.json"));
        let mission: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        mission["goals"].as_array().unwrap().clone()
    };
    for (id, key, word) in [
        ("completion-day", "thing", "uniforms"),
        ("reserve-duty", "text", "coats"),
        ("cleaning-rota", "thing", "overalls"),
        ("the-hedge-treaty", "thing", "coat"),
    ] {
        let goals = goals(id);
        let brings: Vec<usize> = (0..goals.len()).filter(|i| found(id, *i, i + 1).is_some()).collect();
        let fits: Vec<usize> = (0..goals.len()).filter(|i| goals[*i][key].as_str().is_some_and(|t| t.contains(word))).collect();
        assert_eq!(brings, fits, "{id}");
        // After the last goal there is no step any more, and nothing would be found.
        assert!(brings[0] + 1 < goals.len(), "{id}");
    }
    // In uniform by the front door, and only there.
    for (i, goal) in goals("the-ledger").iter().enumerate() {
        assert_eq!(uniform_for("the-ledger", i).is_some(), goal["when"] == "completion-day/lobby", "goal {i}");
    }
}
