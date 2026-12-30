//! Saves, as small as GTA's: who and where he is, what he has, his cars, what he has done, and the time of day. Every other system
//! may add a part of its own. One JSON file per slot, replaced in one step; a file that is not right is refused whole. The game writes on
//! a thread of its own, as a disk may take half a second; whoever reads in the same folder waits for that.

use crate::{garage::OwnedCar, money};
use glam::Vec3;
use oc_platform::{env, fs};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Condvar, Mutex, MutexGuard, PoisonError, mpsc},
    thread::{self, JoinHandle},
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
            need(name && place && (0.0..=1.0).contains(&car.shape) && car.bent.abs() < 0.5, "a car")?;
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
/// How far from the middle of Port Wren anybody can come. The town across the bay ends at 2,760 m.
const FARTHEST: f32 = 4000.0;
fn in_world(p: Vec3) -> bool {
    p.is_finite() && p.x.abs() < FARTHEST && p.z.abs() < FARTHEST && (-20.0..500.0).contains(&p.y)
}

/// Who writes into which folder. There is one list for the whole game, because the menus have a [`Store`] of their own.
static LINES: Mutex<Vec<Line>> = Mutex::new(Vec::new());
static MOVED: Condvar = Condvar::new();

/// The writes of one folder, one after the other.
struct Line {
    folder: PathBuf,
    given: u64,
    done: u64,
}
fn lines() -> MutexGuard<'static, Vec<Line>> {
    LINES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A place in the line of a folder. The next one's turn comes when this is dropped, by a panic too.
pub(crate) struct Turn {
    folder: PathBuf,
    number: u64,
}
impl Turn {
    /// Does not wait.
    pub(crate) fn take(folder: &Path) -> Turn {
        let mut all = lines();
        let found = all.iter().position(|l| l.folder == folder);
        let at = found.unwrap_or_else(|| {
            all.push(Line { folder: folder.into(), given: 0, done: 0 });
            all.len() - 1
        });
        all[at].given += 1;
        Turn { folder: folder.into(), number: all[at].given - 1 }
    }
    fn wait(&self) {
        drop(MOVED.wait_while(lines(), |all| all.iter().any(|l| l.folder == self.folder && l.done < self.number)));
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        if let Some(line) = lines().iter_mut().find(|l| l.folder == self.folder) {
            line.done += 1;
        }
        MOVED.notify_all();
    }
}

/// Waits until every file is written, before the game ends.
pub fn finish() {
    drop(MOVED.wait_while(lines(), |all| all.iter().any(|l| l.done < l.given)));
}

/// A file on its way to the disk, see [`Store::write_aside`].
pub struct Writing {
    folder: PathBuf,
    number: u64,
    /// The file itself.
    path: PathBuf,
    end: End,
}
enum End {
    Thread(JoinHandle<io::Result<()>>),
    /// There was no thread for it, so it is written already.
    Here(io::Result<()>),
}
impl Writing {
    pub fn is_done(&self) -> bool {
        lines().iter().any(|l| l.folder == self.folder && l.done > self.number) && fs::kept(&self.path).is_some()
    }
    /// What became of it, once it is done.
    pub fn wait(self) -> io::Result<()> {
        match self.end {
            End::Thread(thread) => thread.join().unwrap_or_else(|_| Err(io::Error::other("the thread that writes panicked"))),
            End::Here(end) => end,
        }?;
        fs::kept(&self.path).unwrap_or(Ok(()))
    }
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

    /// Whether a file of this folder is on its way to the disk.
    pub fn is_writing(&self) -> bool {
        lines().iter().any(|l| l.folder == self.folder && l.done < l.given)
    }
    /// Waits until no file of this folder is on its way.
    pub fn wait(&self) {
        drop(MOVED.wait_while(lines(), |all| all.iter().any(|l| l.folder == self.folder && l.done < l.given)));
    }

    /// Waits for a file on its way, so it is never the old one.
    pub fn read(&self, slot: u8) -> Result<SaveFile, Bad> {
        self.wait();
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
        self.write_in_turn(slot, file, Turn::take(&self.folder))
    }

    /// The same on another thread. From now on whoever reads in this folder waits for the file, and the next write for its turn.
    /// Where there are no other threads it is written at once.
    pub fn write_aside(&self, slot: u8, file: SaveFile) -> Writing {
        let turn = Turn::take(&self.folder);
        let (folder, number, path) = (self.folder.clone(), turn.number, self.path(slot));
        if !oc_platform::THREADS {
            return Writing { folder, number, path, end: End::Here(self.write_in_turn(slot, &file, turn)) };
        }
        // The file goes there when the thread has started; without one it is still here to be written.
        let (hand, take) = mpsc::channel::<(Store, SaveFile, Turn)>();
        let started = thread::Builder::new().name("save".into()).spawn(move || match take.recv() {
            Ok((store, file, turn)) => store.write_in_turn(slot, &file, turn),
            Err(e) => Err(io::Error::other(e)),
        });
        let end = match started {
            Ok(thread) => {
                let _ = hand.send((self.clone(), file, turn));
                End::Thread(thread)
            }
            Err(_) => End::Here(self.write_in_turn(slot, &file, turn)),
        };
        Writing { folder, number, path, end }
    }

    /// The turn is over when this is.
    fn write_in_turn(&self, slot: u8, file: &SaveFile, turn: Turn) -> io::Result<()> {
        turn.wait();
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
