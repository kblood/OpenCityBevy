//! No hint is cut for somebody who looks out of a vehicle, whatever the size of the letters: all that can be offered to a player who
//! sits in or on something is here, with the longest names that the game has. Whoever writes a new one for them adds it.

use crate::stage::hud_dots;
use bevy::math::UVec2;
use oc_contract::Prompt;
use oc_hud::{
    bindings::{AIR, Bindings, Brand, CAR, RIDE, Side},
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
    whole(&[CAR], format!("E  {}", oc_economy::respray::NAME));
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
    // F's line can go where the use key's is long: in the air, in a car that burns and at a sail. At the oars and at the helm of a motor
    // boat there is room for both.
    let (boat, sail) = ((CAR, "F  GET OFF"), (CAR, "F  GET OFF · UP AND DOWN: SHEET"));
    let (burns, air) = ((CAR, "{enter}  GET OUT, IT IS BURNING"), (AIR, "F  GET OUT"));
    let uses = uses.into_iter().map(|text| (text, everywhere.to_vec(), vec![boat, sail, burns, air]));
    let trials = trials.into_iter().map(|(wet, text)| (text, vec![CAR, RIDE], if wet { vec![boat, sail] } else { vec![burns] }));
    for (text, places, outs) in uses.chain(trials) {
        all.extend(places.into_iter().map(|p| (p, text.clone(), text.clone())));
        for (place, out) in outs {
            let mut prompt = Prompt::default();
            prompt.offer(4, out);
            prompt.offer(30, text.as_str());
            let both = prompt.line();
            assert!(both.starts_with(&text) && both.len() > text.len(), "{both}");
            all.push((place, both.clone(), if (place, out) == boat { both } else { text.clone() }));
        }
    }
    all
}

#[test]
fn no_hint_is_cut_for_whoever_looks_out_of_a_vehicle() {
    // One gap between words, as in rows.
    let plain = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let hands = [(Side::Keys, Brand::Xbox), (Side::Pad, Brand::Xbox), (Side::Pad, Brand::PlayStation), (Side::Pad, Brand::Nintendo)];
    let said: BTreeSet<(u8, String, String)> = hints()
        .into_iter()
        .flat_map(|(place, text, stays)| {
            hands.map(|(side, brand)| {
                let mut bindings = Bindings::default();
                bindings.brand = brand;
                (place, bindings.rekey(&text, side, place), bindings.rekey(&stays, side, place))
            })
        })
        .collect();
    let screens: BTreeSet<(u32, u32)> = [(1280, 720), (1920, 1080), (2560, 1080), (3440, 1440)]
        .iter()
        .flat_map(|s| (0..TEXTS.len()).map(move |t| hud_dots(UVec2::new(s.0, s.1), t).0.into()))
        .collect();
    let mut cut = Vec::new();
    for (w, h) in screens {
        let places = Places::of(w as i32, h as i32);
        for (place, text, stays) in &said {
            for bar in [None, Some(BarShown { text: "SOMEBODY CALLS THE POLICE".into(), fill: 40, good: false })] {
                let flight = (*place == AIR).then(FlightShown::default);
                let shown = Shown { prompt: text.clone(), bar, flight, dials: true, ..Default::default() };
                let read = plain(&places.hint(&shown).join(" "));
                if !plain(text).starts_with(&read) || !read.starts_with(&plain(stays)) {
                    cut.push(format!("{w}x{h}: {text:?} is {read:?}"));
                }
            }
        }
    }
    assert!(cut.is_empty(), "{} cut:\n{}", cut.len(), cut[..cut.len().min(40)].join("\n"));
}
