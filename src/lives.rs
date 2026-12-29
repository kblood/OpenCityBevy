//! The residents' day in the street: people who are on their way come into it, walk to their door and go in.
//!
//! The rules are in `oc-lives`; this joins them to the game. The debug key F10 says who is the nearest resident out of doors.

use bevy::prelude::*;
use oc_lives::{Lives, Residents, visit};
use oc_people::{
    plugin::{Pavement, People},
    population::Visitor,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// The town the street is: Port Wren is the first one in the city data.
const GAME_TOWN: usize = 0;
/// How far from a place's way in the interior door of the building must be to be its door.
const DOOR_NEAR: f32 = 15.0;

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

/// Each indoor place of the street's town with its door in the game: the point outside the door and the point inside.
/// Places with no interior door in the game (the houses without one) are left out, and a visitor there stands and goes.
fn door_map(lives: &Lives) -> HashMap<u32, (Vec2, Vec2)> {
    let doors = oc_interiors::doors::doors(&oc_interiors::rooms());
    let mut map = HashMap::new();
    for place in lives.places.iter().filter(|p| p.town == GAME_TOWN && p.kind.indoors()) {
        let nearest = doors.iter().map(|d| (d, d.middle.distance(place.door))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((d, _)) = nearest.filter(|(_, gap)| *gap <= DOOR_NEAR) {
            let step = Vec2::new(0.0, d.out);
            map.insert(place.id, (d.middle + step, d.middle - step));
        }
    }
    map
}

impl Plugin for LivesPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Folder(self.assets.clone()));
        app.add_systems(Update, attach);
        app.add_systems(Update, ask);
    }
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
        warn!("lives: no city folder, so nobody comes in from their day");
        return;
    };
    // Port Wren's streets are the game's own, read once with the city; only Larkhaven is read here.
    let started = std::time::Instant::now();
    match Lives::load_with(&port_wren, &pavement.0, &folder.0.join("../towns/larkhaven")) {
        Ok(lives) => {
            info!("lives: {} households in the city, read in {:.0} ms", lives.households(), started.elapsed().as_secs_f64() * 1000.0);
            let mut residents = Residents::new(lives);
            residents.doors = door_map(&residents.lives);
            let shared = Shared(Arc::new(Mutex::new(residents)));
            people.set_feed(Box::new(Feed(shared.0.clone())));
            commands.insert_resource(shared);
        }
        Err(why) => warn!("lives: {why}"),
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

    /// The real city, read as the game reads it: Port Wren's streets once, Larkhaven's for its own town, and the residents' feed
    /// asked for both. Without the city in the worktree the test says so and passes.
    #[test]
    fn residents_come_in_to_both_towns_from_the_real_city() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let pw = std::env::var_os("OC_CITY").map_or_else(|| root.join("assets/city"), PathBuf::from);
        let lh = root.join("towns/larkhaven");
        if !pw.join("layout.json").is_file() || !lh.join("graph.json").is_file() {
            eprintln!("lives: skipped: the city is not there");
            return;
        }
        let port_wren = streets_of(&pw).expect("Port Wren's streets read");
        let larkhaven = streets_of(&lh).expect("Larkhaven's streets read");
        let lives = Lives::load_with(&pw, &port_wren, &lh).expect("the city reads");
        let mut feed = Residents::new(lives);
        feed.doors = door_map(&feed.lives);
        let mut came = [0usize; 2];
        for (town, streets) in [(GAME_TOWN, &port_wren), (1, &larkhaven)] {
            // The feed serves one town's streets at a time: the game's is Port Wren's.
            feed.town = town;
            let centre = feed.lives.places.iter().find(|p| p.town == town && p.kind == Kind::Home).map(|p| p.door).expect("a home");
            for day in 1..=5u32 {
                for hour in [7.5f32, 8.25, 12.0, 17.5, 18.5] {
                    came[town] += feed.visitors(streets, centre, day, hour).len();
                }
            }
        }
        eprintln!("lives: visitors came in over five days: Port Wren {}, Larkhaven {}", came[GAME_TOWN], came[1]);
        assert!(came[GAME_TOWN] > 0 && came[1] > 0, "{came:?}");
    }
}
