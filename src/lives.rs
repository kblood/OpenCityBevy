//! The residents' day in the street: people who are on their way come into it, walk to their door and go in.
//!
//! The rules are in `oc-lives`; this joins them to the game. The debug key F10 says who is the nearest resident out of doors.

use crate::join::rob::{clear, seen};
use bevy::{prelude::*, time::TimeUpdateStrategy};
use oc_contract::{Body, Phase, Town, View};
use oc_lives::{Lives, Residents, visit};
use oc_net::puppets::Puppet;
use oc_people::{
    plugin::{Pavement, People},
    population::Visitor,
};
use oc_platform::task;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// Where the assets are, to find the cities.
pub struct LivesPlugin {
    pub assets: PathBuf,
}

#[derive(Resource)]
struct Folder(PathBuf);

/// Whether the residents are read and in the street: the flag that the tests wait for.
pub fn loaded(app: &App) -> bool {
    app.world().get_resource::<Shared>().is_some_and(|s| s.is_loaded())
}

/// Run condition: the residents are read and in the street.
pub(crate) fn is_loaded(shared: Option<Res<Shared>>) -> bool {
    shared.is_some_and(|s| s.is_loaded())
}

/// Each known door of the city as (outside, inside), for the tests that stand at one. Sorted by place, so that it is the same in
/// every run.
pub fn doors(app: &App) -> Vec<(Vec2, Vec2)> {
    let Some(shared) = app.world().get_resource::<Shared>() else { return Vec::new() };
    let slot = shared.lock();
    let Some(residents) = slot.as_ref() else { return Vec::new() };
    let mut doors: Vec<(u32, (Vec2, Vec2))> = residents.doors.iter().map(|(&id, &door)| (id, door)).collect();
    doors.sort_by_key(|&(id, _)| id);
    doors.into_iter().map(|(_, door)| door).collect()
}

/// The residents, shared with the debug key. Inserted when the game is built, empty until they are read: `None` until then.
/// Inserting it at the start (and not when the residents arrive) keeps the order of the resources the same in every run.
#[derive(Resource, Clone)]
pub(crate) struct Shared(pub(crate) Arc<Mutex<Option<Residents>>>);

impl Shared {
    /// The lock, which is never poisoned for anything that is done in a frame.
    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, Option<Residents>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Read and given to the street.
    pub(crate) fn is_loaded(&self) -> bool {
        self.lock().is_some()
    }
}

/// The street's feed: asks the shared residents, and nobody until they are read.
struct Feed(Arc<Mutex<Option<Residents>>>);

impl Feed {
    fn residents(&self) -> std::sync::MutexGuard<'_, Option<Residents>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl oc_people::population::Feed for Feed {
    fn visitors(&mut self, streets: &oc_people::streets::Streets, centre: Vec2, day: u32, hour: f32) -> Vec<Visitor> {
        match self.residents().as_mut() {
            Some(residents) => residents.visitors(streets, centre, day, hour),
            None => Vec::new(),
        }
    }

    fn way_on(&mut self, streets: &oc_people::streets::Streets, number: u32, at: Vec2, day: u32, hour: f32) -> Option<Visitor> {
        self.residents().as_mut()?.way_on(streets, number, at, day, hour)
    }
}

impl Plugin for LivesPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Folder(self.assets.clone())).insert_resource(Shared(Arc::new(Mutex::new(None))));
        // The residents' shared lock is not seen by Bevy, so these order themselves against `Think`, which asks the same residents:
        // attach sets the feed, watch writes the watched homes (street, in doors.rs, is put after watch before Think as well).
        app.add_systems(Update, (attach, watch).chain().before(Phase::Think));
        // The debug key reads the residents after everything else has answered this frame.
        app.add_systems(Update, ask.in_set(Phase::Show));
    }
}

/// Each frame: the homes without a known entrance whose door somebody sees now, for the residents to wait on. The player's picture is
/// as it is everywhere; a friend's body counts as looking every way from its eyes within 110 m, with a clear line.
pub(crate) fn watch(shared: Option<Res<Shared>>, town: Option<Res<Town>>, view: Option<Res<View>>, friends: Query<&Body, With<Puppet>>) {
    let (Some(shared), Some(town), Some(view)) = (shared, town, view) else { return };
    let eyes: Vec<Vec3> = friends.iter().map(|b| b.at + Vec3::Y * 1.6).collect();
    let mut slot = shared.lock();
    let Some(residents) = slot.as_mut() else { return };
    let doors: Vec<(u32, Vec3)> = residents
        .unseen_doors()
        .into_iter()
        .filter(|(_, door)| door.distance(view.eye.xz()) < 120.0 || eyes.iter().any(|e| door.distance(e.xz()) < 120.0))
        .map(|(id, door)| (id, Vec3::new(door.x, town.solids.ground(door, view.eye.y + 1.0, 0.0), door.y)))
        .collect();
    residents.watched = watched_doors(&doors, &eyes, |at| seen(&town, &view, at), |eye, at| clear(&town, eye, at));
}

/// The homes whose door is watched: from the player's picture (`picture`), or from a friend's eyes within 110 m with a clear line
/// (`clear`). Either one watching is enough.
pub(crate) fn watched_doors(
    doors: &[(u32, Vec3)],
    friends: &[Vec3],
    picture: impl Fn(Vec3) -> bool,
    clear: impl Fn(Vec3, Vec3) -> bool,
) -> HashSet<u32> {
    doors
        .iter()
        .filter(|&&(_, at)| {
            picture(at)
                || friends.iter().any(|&eye| {
                    let to = at + Vec3::Y * 1.2;
                    to.distance(eye) < 110.0 && clear(eye, to)
                })
        })
        .map(|&(id, _)| id)
        .collect()
}

/// Where the residents are read: not yet, being read in the background, or read and given to the street.
#[derive(Default)]
enum Reading {
    #[default]
    NotYet,
    Going(task::Task<Result<(Lives, f64), String>>),
    Done,
}

/// Once the people are in the game, the residents come with them. The households are read and built in the background, and the
/// street gets no feed before they are ready: until then nobody leaves a door or comes in from one. Nothing waits for them, except
/// a run with a fixed step (scripts, headless, tests): there the frame waits for the reading, so that it lands on the same frame in
/// every run.
fn attach(
    mut reading: Local<Reading>,
    folder: Res<Folder>,
    people: Option<ResMut<People>>,
    pavement: Option<Res<Pavement>>,
    shared: Res<Shared>,
    clock: Option<Res<TimeUpdateStrategy>>,
) {
    let (Some(mut people), Some(pavement)) = (people, pavement) else { return };
    let fixed = clock.is_some_and(|c| matches!(*c, TimeUpdateStrategy::ManualDuration(_)));
    match std::mem::take(&mut *reading) {
        Reading::NotYet => {
            let Some(port_wren) =
                ["city", "imported/city-export"].iter().map(|p| folder.0.join(p)).find(|p| p.join("layout.json").exists())
            else {
                error!(
                    "lives: no city folder with layout.json (assets/city or assets/imported/city-export): nobody comes in from their day"
                );
                *reading = Reading::Done;
                return;
            };
            let larkhaven = folder.0.join("../towns/larkhaven");
            // Both towns are cut from the game's own streets, which are shared with the task (not copied).
            let streets = pavement.0.clone();
            *reading = Reading::Going(task::begin(async move {
                let started = std::time::Instant::now();
                Lives::load_with(&port_wren, &streets, &larkhaven).map(|lives| (lives, started.elapsed().as_secs_f64() * 1000.0))
            }));
        }
        Reading::Going(mut work) => {
            // Fixed step: wait for the reading, so it lands on this frame in every run. Otherwise: take it if it is done.
            let outcome = if fixed {
                Ok(task::wait(work))
            } else {
                match task::ready(&mut work) {
                    Some(outcome) => Ok(outcome),
                    None => Err(work),
                }
            };
            let outcome = match outcome {
                Ok(outcome) => outcome,
                Err(work) => {
                    *reading = Reading::Going(work);
                    return;
                }
            };
            match outcome {
                Ok((lives, ms)) => {
                    let (pw, lh) = (
                        lives.places.iter().filter(|p| p.town == 0 && p.kind == oc_lives::Kind::Home).count(),
                        lives.places.iter().filter(|p| p.town == 1 && p.kind == oc_lives::Kind::Home).count(),
                    );
                    info!(
                        "lives: {} households loaded: Port Wren {pw} homes, Larkhaven {lh} homes; read in {ms:.0} ms in the background",
                        lives.households(),
                    );
                    let mut residents = Residents::new(lives);
                    residents.doors = visit::drawn_doors(&residents.lives);
                    *shared.lock() = Some(residents);
                    people.set_feed(Box::new(Feed(shared.0.clone())));
                    *reading = Reading::Done;
                }
                Err(why) => {
                    error!("lives: {why}: nobody comes in from their day, and no doors are placed");
                    *reading = Reading::Done;
                }
            }
        }
        Reading::Done => *reading = Reading::Done,
    }
}

/// F10: says who the nearest resident out of doors is, at the last place and time the street asked.
fn ask(keys: Res<ButtonInput<KeyCode>>, shared: Option<Res<Shared>>) {
    if !keys.just_pressed(KeyCode::F10) {
        return;
    }
    let Some(shared) = shared else { return };
    let mut slot = shared.lock();
    let Some(residents) = slot.as_mut() else { return };
    let Some((centre, day, hour)) = residents.last else {
        info!("lives: the street has not asked yet");
        return;
    };
    match visit::nearest(residents, centre, 60.0, day, hour) {
        Some(n) => info!("lives: nearest {}", visit::describe(&residents.lives, n, day, hour)),
        None => info!("lives: nobody out of doors within 60 m"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_lives::world::{Kind, streets_of};
    use oc_people::population::Feed as _;

    /// The real city, read as the game reads it: its streets once, and the residents' feed asked from a home in each town, with
    /// the player standing there. Without the city in the worktree the test says so and passes.
    #[test]
    fn residents_come_in_to_both_towns_from_the_real_city() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let pw = std::env::var_os("OC_CITY").map_or_else(|| root.join("assets/city"), PathBuf::from);
        let lh = root.join("towns/larkhaven");
        if !pw.join("layout.json").is_file() || !lh.join("layout.json").is_file() {
            eprintln!("lives: skipped: the city is not there");
            return;
        }
        let streets = streets_of(&pw).expect("the game's streets read");
        let lives = Lives::load_with(&pw, &streets, &lh).expect("the city reads");
        let mut feed = Residents::new(lives);
        feed.doors = visit::drawn_doors(&feed.lives);
        let mut came = [0usize; 2];
        for (town, came) in came.iter_mut().enumerate() {
            let centre = feed.lives.places.iter().find(|p| p.town == town && p.kind == Kind::Home).map(|p| p.door).expect("a home");
            for day in 1..=5u32 {
                for hour in [7.5f32, 8.25, 12.0, 17.5, 18.5] {
                    *came += feed.visitors(&streets, centre, day, hour).len();
                }
            }
        }
        eprintln!("lives: visitors came in over five days: Port Wren {}, Larkhaven {}", came[0], came[1]);
        assert!(came[0] > 0 && came[1] > 0, "{came:?}");
    }
}

#[cfg(test)]
mod watch_tests {
    use super::*;

    /// Two homes in front of the players: one door, one not watched by anybody.
    #[test]
    fn one_watching_is_enough_and_nobody_watching_is_not() {
        let doors = [(7u32, Vec3::new(10.0, 0.0, 10.0)), (8u32, Vec3::new(500.0, 0.0, 10.0))];
        let friend = Vec3::new(20.0, 1.6, 10.0);
        // Two players, the friend watching every way (within 110 m, clear), the local player not looking here: the door waits.
        let friends_only = watched_doors(&doors, &[friend], |_| false, |_, _| true);
        assert_eq!(friends_only, HashSet::from([7]), "a friend within 110 m with a clear line watches the door");
        // The local player watching and the friend not: the same door waits.
        let local_only = watched_doors(&doors, &[], |at| at.x < 100.0, |_, _| true);
        assert_eq!(local_only, HashSet::from([7]), "the local player's picture watches the door");
        // A friend with the way blocked does not watch it.
        let blocked = watched_doors(&doors, &[friend], |_| false, |_, _| false);
        assert!(blocked.is_empty(), "a blocked line is no watch");
        // Nobody watching: nothing waits.
        assert!(watched_doors(&doors, &[], |_| false, |_, _| true).is_empty());
    }
}
