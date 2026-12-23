//! Saves, as small as GTA's: who and where he is, what he has, his cars, what he has done, and the time of day. Every other system
//! may add a part of its own. One JSON file per slot, replaced in one step; a file that is not right is refused whole.

use crate::{garage::OwnedCar, money};
use glam::Vec3;
use oc_platform::{env, fs};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub const SCHEMA: &str = "opencity-bevy.save";
pub const VERSION: u32 = 1;
/// Slot 0 is the autosave.
pub const SLOTS: u8 = 4;
/// No save of ours comes near this size.
const MOST_BYTES: u64 = 4 << 20;

pub fn title(slot: u8) -> String {
    if slot == 0 { "Autosave".into() } else { format!("Slot {slot}") }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hero {
    pub at: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub armour: f32,
    /// The clothes: seed of the look.
    pub look: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SaveFile {
    pub schema: String,
    pub version: u32,
    /// Seconds since 1970, to find the newest.
    pub saved: u64,
    /// Seconds played.
    pub played: f64,
    pub day: u32,
    pub hour: f32,
    pub place: String,
    pub player: Hero,
    pub cash: i64,
    #[serde(default)]
    pub cars: Vec<OwnedCar>,
    /// Finished missions.
    #[serde(default)]
    pub missions: Vec<String>,
    /// The other systems' parts, by their own keys: weapons, for one.
    #[serde(default)]
    pub parts: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Bad {
    Missing,
    /// Made by another version of the game.
    OtherVersion,
    Broken(String),
}

impl SaveFile {
    fn check(&self) -> Result<(), String> {
        let hero = &self.player;
        let numbers = [hero.yaw, hero.health, hero.armour, self.hour, self.played as f32];
        let need = |ok: bool, what: &str| if ok { Ok(()) } else { Err(what.to_string()) };
        need(numbers.iter().all(|n| n.is_finite()) && in_world(hero.at), "a number is out of range")?;
        need(hero.health > 0.0 && hero.armour >= 0.0, "health")?;
        need((0..=money::MOST).contains(&self.cash), "cash")?;
        need((0.0..24.0).contains(&self.hour) && self.played >= 0.0, "time")?;
        for car in &self.cars {
            let name = !car.model.is_empty() && car.model.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
            let place = match &car.place {
                crate::garage::Place::Street { at, yaw } => in_world(*at) && yaw.is_finite(),
                _ => true,
            };
            need(name && place && (0.0..=1.0).contains(&car.shape), "a car")?;
        }
        Ok(())
    }

    pub fn parse(text: &str) -> Result<SaveFile, Bad> {
        #[derive(Deserialize)]
        struct Head {
            schema: String,
            version: u32,
        }
        let broken = |e: serde_json::Error| Bad::Broken(e.to_string());
        let head: Head = serde_json::from_str(text).map_err(broken)?;
        if head.schema != SCHEMA {
            return Err(Bad::Broken("not a save of this game".into()));
        }
        if head.version != VERSION {
            return Err(Bad::OtherVersion);
        }
        let file: SaveFile = serde_json::from_str(text).map_err(broken)?;
        file.check().map_err(Bad::Broken)?;
        Ok(file)
    }

    /// "Downtown · $1,250 · 2 missions · 1 h 05 m".
    pub fn summary(&self) -> String {
        let (minutes, n) = (self.played as u64 / 60, self.missions.len());
        let missions = if n == 1 { "1 mission".into() } else { format!("{n} missions") };
        format!("{} · {} · {missions} · {} h {:02} m", self.place, money::dollars(self.cash), minutes / 60, minutes % 60)
    }
}
fn in_world(p: Vec3) -> bool {
    p.is_finite() && p.x.abs() < 2000.0 && p.z.abs() < 2000.0 && (-20.0..500.0).contains(&p.y)
}

/// The folder with the files.
#[derive(Clone, Debug)]
pub struct Store {
    folder: PathBuf,
}
impl Store {
    pub fn new(folder: impl Into<PathBuf>) -> Store {
        Store { folder: folder.into() }
    }
    /// The user's normal data folder on this platform.
    pub fn usual() -> Store {
        let var = |name: &str| env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let base = if cfg!(windows) {
            var("APPDATA")
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|h| h.join("Library/Application Support"))
        } else {
            var("XDG_DATA_HOME").filter(|p| p.is_absolute()).or_else(|| var("HOME").map(|h| h.join(".local/share")))
        };
        Store::new(base.unwrap_or_else(env::temp_dir).join("OpenCityBevy").join("saves"))
    }

    pub fn path(&self, slot: u8) -> PathBuf {
        self.folder.join(if slot == 0 { "auto.json".into() } else { format!("slot{slot}.json") })
    }

    pub fn read(&self, slot: u8) -> Result<SaveFile, Bad> {
        let path = self.path(slot);
        match fs::metadata(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Bad::Missing),
            Ok(m) if m.len() > MOST_BYTES => return Err(Bad::Broken("far too large".into())),
            _ => {}
        }
        SaveFile::parse(&fs::read_to_string(&path).map_err(|e| Bad::Broken(e.to_string()))?)
    }

    /// Writes beside the old file and then takes its place, so a crash or a full disk leaves the old save as it was.
    pub fn write(&self, slot: u8, file: &SaveFile) -> io::Result<()> {
        file.check().map_err(io::Error::other)?;
        fs::create_dir_all(&self.folder)?;
        let path = self.path(slot);
        let beside = path.with_extension("json.tmp");
        let done = write_whole(&beside, &serde_json::to_vec_pretty(file)?).and_then(|()| fs::rename(&beside, &path));
        if done.is_err() {
            let _ = fs::remove_file(&beside);
        }
        done
    }

    /// The newest save that can be loaded.
    pub fn newest(&self) -> Option<(u8, SaveFile)> {
        (0..SLOTS).filter_map(|s| Some((s, self.read(s).ok()?))).max_by_key(|(_, f)| f.saved)
    }
}

fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Why the game cannot be saved now.
pub fn save_refusal(busy: bool, stars: u8, on_mission: bool) -> Option<&'static str> {
    if busy {
        Some("Can't save now")
    } else if stars > 0 {
        Some("Can't save while wanted")
    } else {
        on_mission.then_some("Can't save during a mission")
    }
}
