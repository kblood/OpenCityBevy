//! No hint is cut, whatever the size of the letters: neither for somebody who looks out of a vehicle nor on foot and from behind. What
//! can be offered is here with the longest names that the game has. Whoever writes a new one for somebody at the dials adds it.

use crate::stage::hud_dots;
use bevy::math::UVec2;
use oc_contract::Prompt;
use oc_hud::{
    bindings::{AIR, Bindings, Brand, CAR, DOINGS, FOOT, RIDE, Side},
    canvas::width,
    settings::TEXTS,
    view::{BarShown, FlightShown, Places, Shown},
};
use std::{collections::BTreeSet, path::Path};

/// The number for one place, its words, and those that may never go when there is no room for all of them.
type Hint = (u8, String, String);

fn hints() -> Vec<Hint> {
    let mut all: Vec<Hint> = Vec::new();
    let mut whole = |places: &[u8], text: String| all.extend(places.iter().map(|p| (*p, text.clone(), text.clone())));
    let everywhere = [CAR, RIDE, AIR];
    let missions =
        oc_missions::mission::Mission::read_all(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/missions")).expect("the missions");
    // What the use key does, which F's line can stand beside.
    let mut uses = vec!["E  GET OUT AND GIVE UP".to_owned()];
    let (mut rings, mut trials) = (Vec::new(), Vec::new());
    for m in missions.values() {
        whole(&everywhere, format!("{} calls · T  PHONE", m.giver));
        whole(&everywhere, format!("{} waits until you lose the police", m.first_name()));
        rings.push(format!("Stop in the ring · {}", m.name));
        let name = m.name.to_uppercase();
        uses.extend([format!("E  START {name}"), format!("E  TRY {name} AGAIN")]);
    }
    for text in
        ["HOLD E  OPEN THE PARCEL", "HOLD E  KEEP THE $45", "HOLD E  FORCE THE DOORS  88%", "HOLD E  THROW THEM OUT", "E  RACE FOR $100"]
    {
        uses.push(text.into());
    }
    for text in ["{interact}  HAND OVER $20 · HOLD {interact}  LAUGH", "{replay}  SEE IT AGAIN", "GATE 88 OF 88 · 8:88 · GOLD 8:88"] {
        whole(&everywhere, text.into());
    }
    whole(&[AIR], "F  JUMP OUT WITH THE PARACHUTE".into());
    for c in &oc_finds::trials::COURSES {
        for medal in oc_finds::trials::MEDALS {
            match c.kind {
                oc_finds::trials::Kind::Air => whole(&[AIR], c.hint(medal)),
                // On foot, so to speak.
                oc_finds::trials::Kind::Swim | oc_finds::trials::Kind::Dive => whole(&everywhere, c.hint(medal)),
                kind => trials.push((kind == oc_finds::trials::Kind::Water, c.hint(medal))),
            }
        }
    }
    for r in &oc_finds::ramps::RAMPS {
        whole(&[CAR, RIDE], r.hint(None));
        whole(&[CAR, RIDE], r.hint(Some(88.0)));
    }
    let piers = oc_transit::ferry::LANDINGS.iter().map(|l| l.name.to_uppercase()).collect::<Vec<_>>();
    for to in &piers {
        whole(&[CAR], format!("FERRY TO {to} · E  SKIP TO IT"));
        piers.iter().for_each(|from| whole(&[CAR], format!("{from} · F  GET OFF · NEXT {to}")));
    }
    for shop in oc_economy::shops::SHOPS.iter().filter(|s| s.kind == oc_economy::shops::Kind::Dealer) {
        whole(&[CAR], format!("E  SELL · {}", shop.name));
        whole(&[CAR], format!("{} · Closed · opens 08:00", shop.name));
    }
    for works in oc_economy::respray::all() {
        whole(&[CAR], format!("E  {}", works.name));
    }
    for text in [
        "Ambulance run waits until you lose the police",
        "E  START AMBULANCE RUN",
        "E  SKIP THE RIDE",
        "E  ASK TO STOP · F  GET OUT",
        "E  TAKE THE WHEEL · F  GET OUT",
        "F  CLIMB OUT",
        "E  WORKSHOP",
        "WORKSHOP · Roll out onto the drive",
        "SHUT AFTER THE FIRE",
        "NO MONEY FOR FUEL",
        "E  FILL UP · $8.88 A LITRE",
        "E  STOP · 88 L · $888",
        "E  UNLOAD THE MILK",
        "NO SHIFT WITH THE POLICE AFTER YOU",
        "NO SHIFT WHILE YOU HAVE OTHER WORK",
        "E  START A SHIFT ON LINE 8",
        "E  CLOSE THE DOORS",
        "CLOSER TO THE SHELTER, ALONG THE KERB",
        // From boat to boat.
        "E  TAKE OVER THE SKERRY SPEEDBOAT · F  GET OFF",
        "E  TAKE OVER THE CORMORANT TRAWLER · F  GET OFF",
        "E  TAKE OVER THE OTTER ROWING BOAT · F  GET OFF",
    ] {
        whole(&[CAR], text.into());
    }
    for name in oc_horses::breed::NAMES {
        whole(&[RIDE], format!("HOLD {{back}}  STEADY {name}"));
        whole(&[RIDE], format!("{name} IS IN THIS RACE ALREADY, WITH SOMEBODY ELSE"));
    }
    for text in [
        "RACES ARE RIDDEN BY DAY, AND DRY",
        "E  RACE · 3 RIVALS, 2 LAPS, $888",
        "E  JUMP THE COURSE · 8 FENCES, $888",
        "E  RIDE THE TRAIL TO THE VIEW",
        "E  GIVE UP · F  GET OFF",
        "HOLD {forward}  FASTER · {handbrake}  JUMP · {enter}  GET OFF",
    ] {
        whole(&[RIDE], text.into());
    }
    // The name of a mission can go: whoever stops reads it.
    for text in rings {
        all.extend(everywhere.map(|p| (p, text.clone(), if p == AIR { "Stop in the ring".into() } else { text.clone() })));
    }
    // F's line can go where the use key's is long: in the air and at a sail. At the oars and at the helm of a motor boat there is room
    // for both. In a car that burns F's line is the one that stays.
    let (boat, sail) = ((CAR, "F  GET OFF"), (CAR, "F  GET OFF · UP AND DOWN: SAIL"));
    let (burns, air) = ((CAR, "{enter}  GET OUT, IT IS BURNING"), (AIR, "F  GET OUT"));
    let uses = uses.into_iter().map(|text| (text, everywhere.to_vec(), vec![boat, sail, burns, air]));
    let trials = trials.into_iter().map(|(wet, text)| (text, vec![CAR, RIDE], if wet { vec![boat, sail] } else { vec![burns] }));
    for (text, places, outs) in uses.chain(trials) {
        all.extend(places.into_iter().map(|p| (p, text.clone(), text.clone())));
        for (place, out) in outs {
            let mut prompt = Prompt::default();
            prompt.offer(if (place, out) == burns { Prompt::URGENT } else { 4 }, out);
            prompt.offer(30, text.as_str());
            let both = prompt.line();
            let stays = match () {
                // Nobody is asked to choose between these two.
                () if (place, out) == boat || (place, out) == burns && text.ends_with("GIVE UP") => both.clone(),
                () if (place, out) == burns => out.into(),
                () => text.clone(),
            };
            assert!(both.starts_with(&stays) && both.len() > text.len(), "{both}");
            all.push((place, both, stays));
        }
    }
    all
}

/// What is offered on foot, with the longest names that the game has.
fn on_foot() -> Vec<Hint> {
    let mut all: Vec<Hint> = Vec::new();
    // What stands after `stays` can go: F's line or another bus, where the buttons have long names.
    let mut most = |stays: String, more: &str| all.push((FOOT, stays.clone() + more, stays));
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for m in oc_missions::mission::Mission::read_all(&root.join("assets/missions")).expect("the missions").values() {
        let name = m.name.to_uppercase();
        for text in [format!("E  START {name}"), format!("E  TRY {name} AGAIN")] {
            for beside in [" · F  GET IN", " · F  STEAL"] {
                most(format!("{text}{beside}"), "");
            }
            most(text, " · HOLD F  JACK");
        }
        for text in [
            format!("Stop in the ring · {}", m.name),
            format!("Start {}", m.name),
            format!("Try {} again", m.name),
            format!("{} calls · T  PHONE", m.giver),
            format!("{} waits until you lose the police", m.first_name()),
        ] {
            most(text, "");
        }
    }
    let mut named = 0;
    for kind in ["vehicles", "cars", "army", "transit", "aircraft", "boats"] {
        for file in std::fs::read_dir(root.join("assets").join(kind)).expect("a folder of models").map(|f| f.unwrap().path()) {
            if file.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            let Some(name) = text.split_once("\"name\":\"").and_then(|t| t.1.split_once('"')).map(|t| t.0.to_uppercase()) else { continue };
            named += 1;
            for what in
                ["HOLD F  BREAK THE LOCK OF THE", "HOLD F  JACK THE", "F  TAKE OVER THE", "F  STEAL THE", "NO ROOM TO GET OUT OF THE"]
            {
                most(format!("{what} {name}"), "");
            }
        }
    }
    assert!(named > 40, "{named} models");
    for shop in &oc_economy::shops::SHOPS {
        for what in ["Closed · opens 08:00", "Nobody is here", "The keeper is too frightened", "Closed while you're wanted"] {
            most(format!("{} · {what}", shop.name), "");
        }
        most(format!("E  Take the mask off · no masks at {}", shop.name), "");
        most(format!("E  {} · business for sale, $88,888", shop.name), "");
        most(format!("E  {} · $88,888 waiting", shop.name), "");
    }
    for home in &oc_economy::estate::HOMES {
        most(format!("E  {} · for sale, $88,888", home.name), "");
    }
    for l in &oc_transit::ferry::LANDINGS {
        let to = l.name.to_uppercase();
        most(format!("E  FERRY TO {to} - $12 · F  TAKE THE BOAT"), "");
        most(format!("FERRY TO {to} · IT LIES HERE NOW"), "");
        most(format!("{to} · FERRY 88 MIN · E  WAIT"), "");
    }
    for s in &oc_transit::tram::STATIONS {
        let to = s.name.to_uppercase();
        most(format!("E  RIDE THE HANGLINE TO {to} - $2"), "");
        most(format!("HANGLINE {to} · UP THE STAIRS - $2 A RIDE"), "");
    }
    for place in oc_transit::lines::Place::all() {
        let sign = |p: oc_transit::lines::Place| oc_transit::lines::sign(p.line, p.stop().toward);
        most(format!("E  RIDE LINE {} - $3", sign(place)), " · F  TAKE THE BUS");
        let others: String = place.shared().filter(|o| *o != place).map(|o| format!(" · {}  88 MIN", sign(o))).collect();
        most(format!("{}  88 MIN · E  WAIT", sign(place)), &others);
    }
    most("NO RIDE WITH THE POLICE AFTER YOU · F  TAKE THE BOAT".into(), "");
    most("PRESS E FAST TO BREAK FREE  88 %     R  OFFER $888".into(), "");
    all
}

const HANDS: [(Side, Brand); 4] =
    [(Side::Keys, Brand::Xbox), (Side::Pad, Brand::Xbox), (Side::Pad, Brand::PlayStation), (Side::Pad, Brand::Nintendo)];
/// As somebody reads it who has these in their hands.
fn rekeyed(text: &str, (side, brand): (Side, Brand), place: u8) -> String {
    let mut bindings = Bindings::default();
    bindings.brand = brand;
    bindings.rekey(text, side, place)
}
/// One gap between words, as in rows.
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The HUD on each screen with each size of the letters.
fn screens() -> Vec<Places> {
    let all: BTreeSet<(u32, u32)> = [(1280, 720), (1920, 1080), (2560, 1080), (3440, 1440)]
        .iter()
        .flat_map(|s| (0..TEXTS.len()).map(move |t| hud_dots(UVec2::new(s.0, s.1), t).0.into()))
        .collect();
    all.into_iter().map(|(w, h)| Places::of(w as i32, h as i32)).collect()
}

/// Whether some key stands at the end of a row and its word on the next, where there is room for both in `wide` dots. `HOLD` with a long
/// name may.
fn torn(text: &str, rows: &[String], wide: i32) -> bool {
    let parted = |key: &str, does: &str| {
        let both: Vec<&str> = key.split(' ').chain(does.split(' ').next()).collect();
        (1..both.len()).any(|n| {
            let (head, tail) = (both[..n].join(" "), both[n..].join(" "));
            let parts =
                |w: &[String]| format!(" {}", w[0]).ends_with(&format!(" {head}")) && format!("{} ", w[1]).starts_with(&format!("{tail} "));
            rows.windows(2).any(|w| parts(w) && width(&format!("{head} {}", w[1])) <= wide)
        })
    };
    text.split(" · ")
        .filter(|part| !part.starts_with("HOLD "))
        .filter_map(|part| part.split_once("  ").filter(|(key, _)| key.split(' ').count() <= 2))
        .any(|(key, does)| parted(key, does))
}

/// Those of `said` (place, text, what stays) that lose more than they may, or have a key without its word. Whether there is a bar only
/// matters at the dials.
fn cut(said: &BTreeSet<Hint>, dials: bool) -> Vec<String> {
    let mut cut = Vec::new();
    // At the dials there are always rows enough to keep a key with its word.
    let wide = |places: &Places| if dials { i32::MAX } else { places.prompt.w - 8 };
    let bar = || Some(BarShown { text: "SOMEBODY CALLS THE POLICE".into(), fill: 40, good: false });
    for places in screens() {
        for (place, text, stays) in said {
            for bar in [None, bar()].into_iter().take(if dials { 2 } else { 1 }) {
                let flight = (*place == AIR).then(FlightShown::default);
                let shown = Shown { prompt: text.clone(), bar, flight, dials, ..Default::default() };
                let rows = places.hint(&shown);
                let read = plain(&rows.join(" "));
                if !plain(text).starts_with(&read) || !read.starts_with(&plain(stays)) || torn(text, &rows, wide(&places)) {
                    cut.push(format!("{} dots: {text:?} is {rows:?}", places.lines.w));
                }
            }
        }
    }
    cut
}

#[test]
fn no_hint_is_cut_for_whoever_looks_out_of_a_vehicle() {
    let said: BTreeSet<Hint> =
        hints().into_iter().flat_map(|(p, text, stays)| HANDS.map(|h| (p, rekeyed(&text, h, p), rekeyed(&stays, h, p)))).collect();
    let cut = cut(&said, true);
    assert!(cut.is_empty(), "{} cut:\n{}", cut.len(), cut[..cut.len().min(40)].join("\n"));
}

/// From behind the rows are longer, but there are two of them: the way off a boat goes where a long line stands before it.
#[test]
fn no_hint_is_cut_on_foot_and_from_behind() {
    let riders =
        hints().into_iter().map(|(p, text, stays)| (p, text, stays.strip_suffix(" · F  GET OFF").map_or(stays.clone(), str::to_owned)));
    let said: BTreeSet<Hint> =
        riders.chain(on_foot()).flat_map(|(p, text, stays)| HANDS.map(|h| (p, rekeyed(&text, h, p), rekeyed(&stays, h, p)))).collect();
    let cut = cut(&said, false);
    assert!(cut.is_empty(), "{} cut:\n{}", cut.len(), cut[..cut.len().min(40)].join("\n"));
}

/// Every hint in the sources with a word for each hole in it, so that a new one is looked at without being added to a list.
#[test]
fn every_hint_in_the_sources_fits_two_rows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut folders = vec![root.join("src")];
    folders.extend(std::fs::read_dir(root.join("crates")).unwrap().map(|c| c.unwrap().path().join("src")));
    let mut said = BTreeSet::new();
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(&folder).into_iter().flatten().map(|f| f.unwrap().path()) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            // Tests, this list, and the scripts' own words.
            if path.is_dir() {
                folders.extend((name != "tests" && name != "play").then_some(path));
            } else if name.ends_with(".rs") && !["tests.rs", "hints.rs", "play.rs", "bot.rs"].contains(&name.as_str()) {
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]\nmod tests {").next().unwrap_or_default();
                said.extend(offered(code));
            }
        }
    }
    assert!(said.len() > 150, "only {} hints found", said.len());
    let said: BTreeSet<Hint> = said.iter().flat_map(|t| HANDS.map(|h| (FOOT, rekeyed(t, h, FOOT), rekeyed(t, h, FOOT)))).collect();
    let cut = cut(&said, false);
    assert!(cut.is_empty(), "{} cut:\n{}", cut.len(), cut[..cut.len().min(40)].join("\n"));
}

/// The texts in some code that begin with a key (`E  `, `HOLD F  `, `{enter}  `) or stand in an `.offer(`.
fn offered(code: &str) -> Vec<String> {
    let (mut all, mut offers) = (Vec::new(), false);
    for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
        offers |= line.contains(".offer(");
        // What stands between quotes is every second part. A text with a quote or a break of its own is none of ours.
        if !line.contains('\\') {
            all.extend(line.split('"').skip(1).step_by(2).filter(|t| offers && !t.is_empty() || on_a_key(t)).map(filled));
        }
        offers &= !line.contains(';');
    }
    all
}

fn on_a_key(text: &str) -> bool {
    let text = ["HOLD ", "PRESS "].iter().find_map(|h| text.strip_prefix(h)).unwrap_or(text);
    let Some((key, rest)) = text.split_once("  ") else { return false };
    let letter = key.len() == 1 && key.chars().all(|c| c.is_ascii_uppercase()) || key == "SPACE";
    (letter || key.len() > 2 && !key.contains(' ') && key.starts_with('{') && key.ends_with('}')) && rest.starts_with(|c: char| c != ' ')
}

/// The names of keys stay (`{enter}`, or `{{enter}}` in a format), money and shares are figures, and the rest is some word.
fn filled(text: &str) -> String {
    let text = text.replace("{{", "{").replace("}}", "}");
    let (mut out, mut rest) = (String::new(), text.as_str());
    while let Some((before, (hole, after))) = rest.split_once('{').and_then(|(b, t)| Some((b, t.split_once('}')?))) {
        out += before;
        out += &match () {
            () if DOINGS.iter().any(|d| d.id == hole) => format!("{{{hole}}}"),
            () if before.ends_with('$') => "888".into(),
            () if hole.ends_with(":.0") => "88".into(),
            () => "SOMETHING".into(),
        };
        rest = after;
    }
    out + rest
}

#[test]
fn hints_are_found_in_code() {
    let code = "// F  NOT THIS\nlet a = \"F  GET IN\"; let b = \"No hint\";\nprompt.offer(\n 3,\n format!(\"HOLD {{enter}}  JACK THE {name} - ${COST}\"),\n);\n\
                let c = \"Not one\";\nprompt.offer(1, \"Nobody is here\");";
    assert_eq!(offered(code), ["F  GET IN", "HOLD {enter}  JACK THE SOMETHING - $888", "Nobody is here"]);
}

#[test]
fn a_key_without_its_word_is_seen() {
    let rows = |rows: [&str; 2]| rows.map(str::to_owned);
    let calls = "Ann calls · Pad up  PHONE";
    assert!(!torn(calls, &rows(["Ann calls ·", "Pad up PHONE"]), 200));
    assert!(torn(calls, &rows(["Ann calls · Pad", "up PHONE"]), 200));
    assert!(torn(calls, &rows(["Ann calls · Pad up", "PHONE"]), 200));
    // The next row has no room for it.
    assert!(!torn(calls, &rows(["Ann calls · Pad up", "PHONE"]), width("Pad up PHONE") - 1));
}
