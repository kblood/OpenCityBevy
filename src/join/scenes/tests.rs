use super::*;
use oc_missions::mission::Mission;
use oc_scenes::scene::{Scene, read_all};
use std::path::{Path, PathBuf};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}
fn scenes() -> Vec<Scene> {
    let (scenes, wrong) = read_all(&assets().join("scenes"));
    assert_eq!(wrong, Vec::<String>::new());
    scenes
}

#[test]
fn every_name_in_a_sequence_exists() {
    let mut wrong = vec![];
    let there = |folders: &[&str], id: &str| folders.iter().any(|f| assets().join(f).join(format!("{id}.json")).exists());
    for s in scenes() {
        for (who, part) in &s.cast {
            let known = match part.kind().unwrap() {
                Kind::You | Kind::Person(_) => true,
                Kind::Car(id) => there(&["cars", "vehicles", "army"], id),
                Kind::Boat(id) => oc_water::berths::BOATS.contains(&id),
                Kind::Plane(id) => IDS.contains(&id),
            };
            if !known {
                wrong.push(format!("{}: {who} is of no known kind", s.id));
            }
        }
        if s.music.as_ref().is_some_and(|m| !table::sound(m).is_some_and(|t| t.looped)) {
            wrong.push(format!("{}: no such music", s.id));
        }
        for name in s.shots.iter().flat_map(|s| &s.sounds).map(|n| n.parts().1) {
            // A lasting one has no end of its own.
            if table::sound(name).is_none_or(|t| t.looped) {
                wrong.push(format!("{}: no such sound as {name}", s.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_sequence_has_its_moment_and_its_length() {
    let scenes = scenes();
    let missions = Mission::read_all(&assets().join("missions")).unwrap();
    let mut used: HashSet<&str> = [INTRO].into();
    for (id, m) in &missions {
        for (moment, film) in &m.films {
            assert!(scenes.iter().any(|s| s.id == *film), "{id} asks for {film}, which is not there");
            let goal = moment.parse::<usize>().is_ok_and(|n| (1..=m.goals.len()).contains(&n));
            assert!(goal || moment == "start" || moment == "end" || moment.starts_with("end/"), "{id}: {moment} never comes");
            used.insert(film);
        }
    }
    for s in &scenes {
        assert!(used.contains(s.id.as_str()), "nobody plays {}", s.id);
        let seconds = s.seconds(false);
        let (least, most) = if s.id == INTRO { (60.0, 90.0) } else { (8.0, 45.0) };
        assert!((least..=most).contains(&seconds), "{} lasts {seconds} s", s.id);
        assert!(s.shots.iter().any(|shot| shot.short), "nothing is left of {} when it is short", s.id);
        assert!(s.seconds(true) <= seconds * 0.7 || seconds < 16.0, "{} is hardly shorter when it is short", s.id);
    }
    let intro = scenes.iter().find(|s| s.id == INTRO).expect("no intro");
    assert!(intro.cover && intro.shots.last().is_some_and(|s| s.camera.home.is_some() && s.short), "it ends in the game");
    assert!(intro.shots.iter().any(|s| s.card.as_ref().is_some_and(|c| c.title)), "it says the game's name");
}

#[test]
fn the_camera_ends_where_the_player_looks_from() {
    let mut own = Game::new(Default::default()).eye.clone();
    (own.place, own.yaw, own.pitch, own.fov) = (Vec3::new(5.0, 2.0, 1.0), 3.0, 0.2, 0.9);
    let mut picture = Picture { eye: Vec3::ZERO, look: Vec3::new(-1.0, 0.0, -1.0), lens: 0.5, ..default() };
    let (at, yaw, pitch, fov) = eye_of(&picture, &own);
    assert!(at == Vec3::ZERO && (yaw + 2.356).abs() < 1e-3 && pitch == 0.0 && fov == 0.5, "{yaw} {pitch}");
    picture.home = 0.5;
    // The short way round, over the north.
    assert!((eye_of(&picture, &own).1 + 2.82).abs() < 0.01, "{}", eye_of(&picture, &own).1);
    picture.home = 1.0;
    let (at, yaw, pitch, fov) = eye_of(&picture, &own);
    assert!(at.distance(own.place) < 1e-5 && turn(yaw, own.yaw).abs() < 1e-5);
    assert!((pitch - own.pitch).abs() < 1e-5 && (fov - own.fov).abs() < 1e-5);
}

#[test]
fn clothes_change_what_the_file_names_and_no_more() {
    assert_eq!(dressed(7, &Made::default()), None);
    let own = Looks::new(Figure::Civilian, 7);
    let made = Made { coat: Some("#30303a".into()), hat: Some("#e07020".into()), ..default() };
    let looks = dressed(7, &made).unwrap();
    assert_eq!((looks.top, looks.cloth, looks.under, looks.skin), (Top::Coat, 0x30303a, own.under, own.skin));
    assert_eq!(looks.hat.map(|h| h.colour), Some(0xe07020));
}

#[test]
fn the_setting_counts_unless_a_script_plays() {
    let with = |films: usize, off: bool| version(&FilmsOff(off), &Settings { films, ..default() });
    assert_eq!([0, 1, 2].map(|f| with(f, false)), [Version::Full, Version::Short, Version::Off]);
    assert_eq!([0, 1, 2].map(|f| with(f, true)), [Version::Off; 3]);
}
