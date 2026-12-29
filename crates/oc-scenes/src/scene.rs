//! What stands in a file of `assets/scenes`.

use glam::Vec3;
use oc_platform::fs;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// The most letters in a line, as in the missions.
pub const LINE: usize = 84;
/// The most lines in one sequence.
pub const LINES: usize = 10;
pub const CAST: usize = 24;
pub const CROWD: [usize; 2] = [20, 28];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub id: String,
    #[serde(default)]
    pub hour: Option<f32>,
    #[serde(default)]
    pub weather: Option<String>,
    /// A lasting sound that plays all the while.
    #[serde(default)]
    pub music: Option<String>,
    /// Black for a second first while the game runs, so that the streets have filled when the last shot shows them.
    #[serde(default)]
    pub cover: bool,
    #[serde(default)]
    pub cast: BTreeMap<String, Part>,
    pub shots: Vec<Shot>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Part {
    /// `"you"`: somebody who looks like the player.
    Named(String),
    Made(Box<Made>),
}

/// Exactly one of `seed`, `car`, `boat` and `plane`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Made {
    /// A person with this face.
    pub seed: Option<u32>,
    /// What they wear, `#rrggbb`; without these it follows from the seed.
    pub top: Option<String>,
    pub legs: Option<String>,
    /// A cap.
    pub hat: Option<String>,
    /// An open coat or jacket over the top.
    pub coat: Option<String>,
    pub hair: Option<String>,
    pub car: Option<String>,
    pub boat: Option<String>,
    pub plane: Option<String>,
    pub paint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind<'a> {
    You,
    Person(u32),
    Car(&'a str),
    Boat(&'a str),
    Plane(&'a str),
}
impl Kind<'_> {
    pub fn person(&self) -> bool {
        matches!(self, Kind::You | Kind::Person(_))
    }
}
impl Part {
    pub fn kind(&self) -> Result<Kind<'_>, String> {
        let made = match self {
            Part::Named(name) if name == "you" => return Ok(Kind::You),
            Part::Named(name) => return Err(format!("nobody is called \"{name}\"; only \"you\" is a word")),
            Part::Made(made) => made,
        };
        let all = [
            made.seed.map(Kind::Person),
            made.car.as_deref().map(Kind::Car),
            made.boat.as_deref().map(Kind::Boat),
            made.plane.as_deref().map(Kind::Plane),
        ];
        let mut all = all.into_iter().flatten();
        match (all.next(), all.next()) {
            (Some(kind), None) => Ok(kind),
            _ => Err("needs one of seed, car, boat and plane".into()),
        }
    }
}

/// `#rrggbb`
pub fn colour(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6)?;
    u32::from_str_radix(hex, 16).ok()
}

/// On the ground, exactly there, or at an anchor of the city.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Place {
    Ground([f32; 2]),
    Exact([f32; 3]),
    Named(String),
}

/// Degrees (0 is south, 90 east), or somebody of the cast.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Face {
    Degrees(f32),
    Somebody(String),
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    #[default]
    None,
    Both,
    In,
    Out,
}
impl Ease {
    pub fn of(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::None => t,
            Ease::Both => t * t * (3.0 - 2.0 * t),
            // Half of the way fast, half of it gentle, at the same speed where they meet.
            Ease::In => t * t * (2.0 - t),
            Ease::Out => 1.0 - (1.0 - t) * (1.0 - t) * (1.0 + t),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Camera {
    pub from: Option<Vec3>,
    pub to: Option<Vec3>,
    pub path: Vec<Vec3>,
    pub orbit: Option<Vec3>,
    pub radius: Option<f32>,
    pub height: Option<f32>,
    pub degrees: Option<[f32; 2]>,
    pub follow: Option<String>,
    pub behind: Option<f32>,
    pub up: Option<f32>,
    pub side: Option<f32>,
    pub look: Option<Vec3>,
    pub look_to: Option<Vec3>,
    pub watch: Option<String>,
    pub rise: Option<f32>,
    pub lens: Option<f32>,
    pub lens_to: Option<f32>,
    pub ease: Ease,
    /// Flies to the game's own camera in the last seconds.
    pub home: Option<f32>,
    /// Framing by intent: how much of `of` is in the picture. Where the camera stands is worked out
    /// once, when the film begins; the shot then reads as if it had said from and look.
    pub frame: Option<Framing>,
    /// The one the picture is of.
    pub of: Option<String>,
    /// Over whose shoulder the camera looks; the camera stands behind this one.
    pub over: Option<String>,
    /// "left" or "right": the side of `of` the camera stands on, as `of` faces the other talker.
    pub hand: Option<String>,
    /// "in" or "out": a slow push in or pull out over the shot.
    pub push: Option<String>,
}

/// How much of a person the picture takes in, from wide to close.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Framing {
    Wide,
    Full,
    Medium,
    Close,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    #[default]
    Nothing,
    Talk,
    Phone,
    Sit,
    HandsUp,
    Cower,
    Film,
    Umbrella,
    Guitar,
    Meal,
    Jog,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Role {
    pub who: String,
    pub at: Option<Place>,
    pub path: Vec<Place>,
    pub speed: Option<f32>,
    /// Seconds into the shot when they set off; below zero they are on their way already.
    pub from: f32,
    pub starts: bool,
    pub stops: bool,
    pub face: Option<Face>,
    pub does: Does,
    /// Sits in this car.
    #[serde(rename = "in")]
    pub inside: Option<String>,
    pub seat: u8,
    pub lights: bool,
    pub siren: bool,
    pub blinker: i8,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Noise {
    Everywhere(f32, String),
    There(f32, String, Place),
}
impl Noise {
    pub fn parts(&self) -> (f32, &str, Option<&Place>) {
        match self {
            Noise::Everywhere(at, name) => (*at, name, None),
            Noise::There(at, name, place) => (*at, name, Some(place)),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Card {
    pub text: String,
    pub under: String,
    pub at: f32,
    pub seconds: f32,
    /// The game's own name, in its largest letters.
    pub title: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shot {
    pub seconds: f32,
    pub camera: Camera,
    pub act: Vec<Role>,
    pub lines: Vec<(f32, String)>,
    pub card: Option<Card>,
    pub fade: [f32; 2],
    pub sounds: Vec<Noise>,
    pub hour: Option<f32>,
    pub weather: Option<String>,
    /// Cars and people of its own.
    pub crowd: [usize; 2],
    /// Stays in the short version.
    pub short: bool,
    /// Who speaks from outside the picture, a voice off: the names of cast members who are not in `act`.
    pub voices_off: Vec<String>,
}

/// How long a line stands, as in the missions.
pub fn line_seconds(text: &str) -> f32 {
    (1.4 + text.chars().count() as f32 * 0.055).clamp(2.2, 6.5)
}

/// The names of the weather.
pub const WEATHERS: [&str; 7] = ["clear", "cloudy", "overcast", "rain", "storm", "fog", "snow"];

impl Scene {
    pub fn read(text: &str) -> Result<Scene, String> {
        let scene: Scene = serde_json::from_str(text).map_err(|e| e.to_string())?;
        scene.check()?;
        Ok(scene)
    }

    pub fn seconds(&self, short: bool) -> f32 {
        self.shots.iter().filter(|s| s.short || !short).map(|s| s.seconds).sum()
    }

    /// Everything that can be wrong without a look at the city.
    pub fn check(&self) -> Result<(), String> {
        let bad = |what: String| Err(format!("{}: {what}", self.id));
        if self.shots.is_empty() || self.cast.len() > CAST {
            return bad("no shots, or too many in the cast".into());
        }
        if self.shots.iter().map(|s| s.lines.len()).sum::<usize>() > LINES {
            return bad(format!("more than {LINES} lines"));
        }
        for (name, part) in &self.cast {
            let kind = part.kind().map_err(|e| format!("{}: {name}: {e}", self.id))?;
            if let Part::Made(m) = part {
                let colours = [&m.top, &m.legs, &m.hat, &m.coat, &m.hair, &m.paint];
                if colours.into_iter().flatten().any(|c| colour(c).is_none()) {
                    return bad(format!("{name}: a colour is not #rrggbb"));
                }
                if kind.person() && m.paint.is_some() {
                    return bad(format!("{name}: people are not painted"));
                }
            }
        }
        let kind = |who: &str| self.cast.get(who).and_then(|p| p.kind().ok());
        for (i, shot) in self.shots.iter().enumerate() {
            if shot.camera.home.is_some() && i + 1 < self.shots.len() {
                return bad(format!("shot {i}: only the last shot can fly home"));
            }
            if let Err(e) = self.check_shot(shot, &kind) {
                return bad(format!("shot {i}: {e}"));
            }
        }
        Ok(())
    }

    fn check_shot<'a>(&'a self, shot: &Shot, kind: &dyn Fn(&str) -> Option<Kind<'a>>) -> Result<(), String> {
        let c = &shot.camera;
        if !(0.5..=30.0).contains(&shot.seconds) {
            return Err(format!("lasts {} seconds", shot.seconds));
        }
        let moves = [c.from.is_some(), !c.path.is_empty(), c.orbit.is_some(), c.follow.is_some()];
        if c.frame.is_some() {
            if moves.iter().any(|m| *m) || c.look.is_some() || c.watch.is_some() {
                return Err("a framed shot takes no from, path, orbit, follow, look or watch: it says of and over".into());
            }
            if c.of.is_none() {
                return Err("a framed shot needs of: whom the picture is of".into());
            }
            if c.push.as_deref().is_some_and(|p| p != "in" && p != "out") {
                return Err("push is in or out".into());
            }
        } else {
            if moves.iter().filter(|m| **m).count() != 1 {
                return Err("the camera needs one of from, path, orbit and follow".into());
            }
            if c.watch.is_some() == c.look.is_some() && c.follow.is_none() {
                return Err("the camera needs one of look and watch".into());
            }
        }
        if c.path.len() == 1 || c.orbit.is_some() && (c.radius.is_none() || c.height.is_none()) {
            return Err("a path of one point, or an orbit without radius and height".into());
        }
        if [c.lens, c.lens_to].into_iter().flatten().any(|l| !(8.0..=80.0).contains(&l)) {
            return Err("a lens from 8 to 80 degrees".into());
        }
        let here: BTreeSet<&str> = shot.act.iter().map(|r| r.who.as_str()).collect();
        if here.len() != shot.act.len() {
            return Err("somebody is there twice".into());
        }
        for who in c.watch.iter().chain(&c.follow).chain(&c.of).chain(&c.over) {
            if !here.contains(who.as_str()) {
                return Err(format!("the camera minds {who}, who is not there"));
            }
        }
        for r in &shot.act {
            let Some(own) = kind(&r.who) else { return Err(format!("{} is not in the cast", r.who)) };
            let ways = [r.at.is_some(), !r.path.is_empty(), r.inside.is_some()];
            if ways.iter().filter(|w| **w).count() != 1 || r.path.len() == 1 {
                return Err(format!("{} needs one of at, path (two places or more) and in", r.who));
            }
            if let Some(car) = &r.inside
                && (!here.contains(car.as_str()) || !own.person() || kind(car).is_none_or(|k| k.person()) || r.seat > 3)
            {
                return Err(format!("{} cannot sit in {car}", r.who));
            }
            if let Some(Face::Somebody(other)) = &r.face
                && !here.contains(other.as_str())
            {
                return Err(format!("{} faces {other}, who is not there", r.who));
            }
        }
        if [&self.weather, &shot.weather].into_iter().flatten().any(|w| !WEATHERS.contains(&w.as_str())) {
            return Err("no such weather".into());
        }
        if shot.crowd[0] > CROWD[0] || shot.crowd[1] > CROWD[1] {
            return Err(format!("a crowd of more than {CROWD:?}"));
        }
        let mut free = 0.0;
        for (at, text) in &shot.lines {
            if text.chars().count() > LINE {
                return Err(format!("too long: {text}"));
            }
            if *at < free {
                return Err(format!("too early: {text}"));
            }
            free = at + line_seconds(text);
        }
        if free > shot.seconds + 0.25 {
            return Err(format!("the last line needs {:.1} seconds more", free - shot.seconds));
        }
        if let Some(card) = &shot.card
            && (card.seconds <= 0.0 || card.at + card.seconds > shot.seconds + 0.01 || card.text.is_empty() && !card.title)
        {
            return Err("a card without text or time".into());
        }
        Ok(())
    }
}

/// Every file of a folder; what is wrong with the others comes second.
pub fn read_all(folder: &Path) -> (Vec<Scene>, Vec<String>) {
    let (mut scenes, mut wrong) = (vec![], vec![]);
    let Ok(files) = fs::read_dir(folder) else { return (scenes, wrong) };
    let mut paths: Vec<_> = files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    paths.sort();
    for path in paths {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        match fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| Scene::read(&text)) {
            Ok(scene) if scene.id == name => scenes.push(scene),
            Ok(scene) => wrong.push(format!("{name}.json calls itself {}", scene.id)),
            Err(e) => wrong.push(format!("{name}.json: {e}")),
        }
    }
    (scenes, wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(shot: &str) -> Result<Scene, String> {
        Scene::read(&format!(
            r##"{{ "id": "t", "cast": {{ "remy": "you", "mote": {{ "car": "mote_hatch", "paint": "#8fae9b" }} }}, "shots": [{shot}] }}"##
        ))
    }

    #[test]
    fn a_shot_says_what_is_wrong_with_it() {
        let camera = r#""seconds": 4, "camera": { "from": [0, 2, 0], "look": [0, 1, 9] }"#;
        assert!(with(&format!("{{ {camera} }}")).is_ok());
        for (wrong, says) in [
            (format!(r#"{{ {camera}, "act": [{{ "who": "tess", "at": [1, 2] }}] }}"#), "not in the cast"),
            (format!(r#"{{ {camera}, "act": [{{ "who": "mote", "at": [1, 2], "in": "mote" }}] }}"#), "needs one of"),
            (format!(r#"{{ {camera}, "act": [{{ "who": "remy", "in": "mote" }}] }}"#), "cannot sit"),
            (format!(r#"{{ {camera}, "lines": [[3.0, "Remy: I only drive, and I always did."]] }}"#), "seconds more"),
            (format!(r#"{{ {camera}, "lines": [[0.0, "{}"]] }}"#, "a".repeat(85)), "too long"),
            (format!(r#"{{ {camera}, "weather": "hail" }}"#), "weather"),
            (r#"{ "seconds": 4, "camera": { "from": [0, 2, 0], "watch": "remy" } }"#.into(), "not there"),
            (r#"{ "seconds": 4, "camera": { "look": [0, 2, 0] } }"#.into(), "one of from"),
        ] {
            let error = with(&wrong).unwrap_err();
            assert!(error.contains(says), "{error} for {wrong}");
        }
    }

    #[test]
    fn easing_starts_and_ends_where_it_should() {
        for ease in [Ease::None, Ease::Both, Ease::In, Ease::Out] {
            assert_eq!((ease.of(0.0), ease.of(1.0), ease.of(2.0)), (0.0, 1.0, 1.0));
            assert!((1..=100).all(|i| ease.of(i as f32 / 100.0) >= ease.of((i - 1) as f32 / 100.0)));
        }
    }
}
