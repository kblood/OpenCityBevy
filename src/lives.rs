//! The residents' day in the street: people who are on their way come into it, walk to their door and go in.
//!
//! The rules are in `oc-lives`; this joins them to the game. The debug key F10 says who is the nearest resident out of doors.

use bevy::prelude::*;
use oc_lives::{Lives, Residents, visit};
use oc_people::{plugin::People, population::Visitor};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// Where the assets are, to find the cities.
pub struct LivesPlugin {
    pub assets: PathBuf,
}

#[derive(Resource)]
struct Folder(PathBuf);

/// The residents, shared with the debug key.
#[derive(Resource, Clone)]
struct Shared(Arc<Mutex<Residents>>);

/// The street's feed: asks the shared residents.
struct Feed(Arc<Mutex<Residents>>);

impl oc_people::population::Feed for Feed {
    fn visitors(&mut self, streets: &oc_people::streets::Streets, centre: Vec2, day: u32, hour: f32) -> Vec<Visitor> {
        let mut residents = self.0.lock().unwrap_or_else(|e| e.into_inner());
        residents.visitors(streets, centre, day, hour)
    }
}

impl Plugin for LivesPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Folder(self.assets.clone()));
        app.add_systems(Update, attach);
        app.add_systems(Update, ask);
    }
}

/// Once the people are in the game, the residents come with them. Runs once.
fn attach(mut done: Local<bool>, folder: Res<Folder>, people: Option<ResMut<People>>, mut commands: Commands) {
    if *done {
        return;
    }
    let Some(mut people) = people else { return };
    *done = true;
    let Some(port_wren) = ["city", "imported/city-export"].iter().map(|p| folder.0.join(p)).find(|p| p.join("layout.json").exists()) else {
        warn!("lives: no city folder, so nobody comes in from their day");
        return;
    };
    match Lives::load(&port_wren, &folder.0.join("../towns/larkhaven")) {
        Ok(lives) => {
            info!("lives: {} households in the city", lives.households());
            let shared = Shared(Arc::new(Mutex::new(Residents::new(lives))));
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
