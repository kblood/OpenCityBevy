//! The residents' day in the street: people who are on their way come into it, walk to their door and go in.
//!
//! The rules are in `oc-lives`; this joins them to the game. The debug key F10 says who is the nearest resident out of doors.

use crate::join::rob::{clear, seen};
use bevy::prelude::*;
use oc_contract::{Body, Town, View};
use oc_lives::{Lives, Residents, visit};
use oc_net::puppets::Puppet;
use oc_people::{
    plugin::{Pavement, People},
    population::Visitor,
};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// How far from a place's way in the interior door of the building must be to be its door.

/// Where the assets are, to find the cities.
pub struct LivesPlugin {
    pub assets: PathBuf,
}

#[derive(Resource)]
struct Folder(PathBuf);

/// The residents, shared with the debug key.
#[derive(Resource, Clone)]
pub(crate) struct Shared(pub(crate) Arc<Mutex<Residents>>);

/// The street's feed: asks the shared residents.
struct Feed(Arc<Mutex<Residents>>);

impl oc_people::population::Feed for Feed {
    fn visitors(&mut self, streets: &oc_people::streets::Streets, centre: Vec2, day: u32, hour: f32) -> Vec<Visitor> {
        let mut residents = self.0.lock().unwrap_or_else(|e| e.into_inner());
        residents.visitors(streets, centre, day, hour)
    }

    fn way_on(&mut self, streets: &oc_people::streets::Streets, number: u32, at: Vec2, day: u32, hour: f32) -> Option<Visitor> {
        let mut residents = self.0.lock().unwrap_or_else(|e| e.into_inner());
        residents.way_on(streets, number, at, day, hour)
    }
}

impl Plugin for LivesPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Folder(self.assets.clone()));
        app.add_systems(Update, attach);
        app.add_systems(Update, ask);
        app.add_systems(Update, watch);
    }
}

/// Each frame: the homes without a known entrance whose door somebody sees now, for the residents to wait on. The player's picture is
/// as it is everywhere; a friend's body counts as looking every way from its eyes within 110 m, with a clear line.
fn watch(shared: Option<Res<Shared>>, town: Option<Res<Town>>, view: Option<Res<View>>, friends: Query<&Body, With<Puppet>>) {
    let (Some(shared), Some(town), Some(view)) = (shared, town, view) else { return };
    let eyes: Vec<Vec3> = friends.iter().map(|b| b.at + Vec3::Y * 1.6).collect();
    let mut residents = shared.0.lock().unwrap_or_else(|e| e.into_inner());
    let mut watched = HashSet::new();
    for (id, door) in residents.unseen_doors() {
        let near = |p: Vec2| p.distance(view.eye.xz()) < 120.0 || eyes.iter().any(|e| p.distance(e.xz()) < 120.0);
        if !near(door) {
            continue;
        }
        let at = Vec3::new(door.x, town.solids.ground(door, view.eye.y + 1.0, 0.0), door.y);
        let friend = eyes.iter().any(|&eye| {
            let to = at + Vec3::Y * 1.2 - eye;
            to.length() < 110.0 && clear(&town, eye, at + Vec3::Y * 1.2)
        });
        if friend || seen(&town, &view, at) {
            watched.insert(id);
        }
    }
    residents.watched = watched;
}

/// Once the people are in the game, the residents come with them. Runs once.
fn attach(
    mut done: Local<bool>,
    folder: Res<Folder>,
    people: Option<ResMut<People>>,
    pavement: Option<Res<Pavement>>,
    mut commands: Commands,
) {
    if *done {
        return;
    }
    let (Some(mut people), Some(pavement)) = (people, pavement) else { return };
    *done = true;
    let Some(port_wren) = ["city", "imported/city-export"].iter().map(|p| folder.0.join(p)).find(|p| p.join("layout.json").exists()) else {
        error!("lives: no city folder with layout.json (assets/city or assets/imported/city-export): nobody comes in from their day");
        return;
    };
    // Both towns are cut from the game's own streets, read once with the city.
    let started = std::time::Instant::now();
    match Lives::load_with(&port_wren, &pavement.0, &folder.0.join("../towns/larkhaven")) {
        Ok(lives) => {
            let (pw, lh) = (lives.places.iter().filter(|p| p.town == 0 && p.kind == oc_lives::Kind::Home).count(), lives.places.iter().filter(|p| p.town == 1 && p.kind == oc_lives::Kind::Home).count());
            info!(
                "lives: {} households loaded: Port Wren {pw} homes, Larkhaven {lh} homes; read in {:.0} ms",
                lives.households(),
                started.elapsed().as_secs_f64() * 1000.0
            );
            let mut residents = Residents::new(lives);
            residents.doors = visit::drawn_doors(&residents.lives);
            let shared = Shared(Arc::new(Mutex::new(residents)));
            people.set_feed(Box::new(Feed(shared.0.clone())));
            commands.insert_resource(shared);
        }
        Err(why) => error!("lives: {why}: nobody comes in from their day, and no doors are placed"),
    }
}

/// F10: says who the nearest resident out of doors is, at the last place and time the street asked.
fn ask(keys: Res<ButtonInput<KeyCode>>, shared: Option<Res<Shared>>) {
    if !keys.just_pressed(KeyCode::F10) {
        return;
    }
    let Some(shared) = shared else { return };
    let mut residents = shared.0.lock().unwrap_or_else(|e| e.into_inner());
    let Some((centre, day, hour)) = residents.last else {
        info!("lives: the street has not asked yet");
        return;
    };
    match visit::nearest(&mut residents, centre, 60.0, day, hour) {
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
        for town in 0..2 {
            let centre = feed.lives.places.iter().find(|p| p.town == town && p.kind == Kind::Home).map(|p| p.door).expect("a home");
            for day in 1..=5u32 {
                for hour in [7.5f32, 8.25, 12.0, 17.5, 18.5] {
                    came[town] += feed.visitors(&streets, centre, day, hour).len();
                }
            }
        }
        eprintln!("lives: visitors came in over five days: Port Wren {}, Larkhaven {}", came[0], came[1]);
        assert!(came[0] > 0 && came[1] > 0, "{came:?}");
    }
}
