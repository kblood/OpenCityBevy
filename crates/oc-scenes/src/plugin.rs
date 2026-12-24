//! Reads the files, waits for a [`Roll`], and says in each frame what the film shows. Core puts it on the stage.

use crate::{
    crowd::{SEED, Streets, fill},
    film::Film,
    reel::{Heard, Reel, Stage},
    scene::{CROWD, Scene, read_all},
    wants::*,
};
use bevy::prelude::*;
use oc_city::graph::read_anchors;
use oc_contract::{Filming, Town};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

/// Where the films move on. Core places it between the keys and the drawing, outside of what pauses.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Direct;

/// All sequences there are, by name.
#[derive(Resource, Default)]
pub struct Scenes(pub HashMap<String, Scene>);

/// The black after a film clears in so many seconds, while the game already runs.
const CLEARS: f32 = 0.5;

/// The folder of the files, before the app starts.
#[derive(Resource)]
pub struct SceneFolder(pub PathBuf);

/// What a film needs to know of the city beyond its solids.
#[derive(Default)]
struct Places {
    streets: Streets,
    anchors: HashMap<String, Vec3>,
}
impl Places {
    fn read(folder: &Path) -> Places {
        // A city without them has no passers-by in its films; the files with named places say so themselves.
        let streets = Streets::read(folder).unwrap_or_default();
        let anchors = read_anchors(folder).unwrap_or_default().into_iter().map(|a| (a.name.clone(), a.at())).collect();
        Places { streets, anchors }
    }
}

#[derive(Resource, Default)]
struct Booth {
    waiting: VecDeque<String>,
    running: Option<(Reel, Film)>,
    /// So many shots have their passers-by.
    filled: usize,
    /// Read on a thread of its own as soon as there is a city.
    places: Option<Arc<OnceLock<Places>>>,
    number: u32,
}

pub struct ScenesPlugin;
impl Plugin for ScenesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Scenes>()
            .init_resource::<Booth>()
            .init_resource::<Levers>()
            .init_resource::<CastReady>()
            .init_resource::<Showing>()
            .init_resource::<Filming>()
            .add_message::<Roll>()
            .add_message::<Rolled>()
            .add_systems(PreStartup, load)
            .add_systems(
                Update,
                (look_around.run_if(resource_added::<Town>), direct.run_if(resource_exists::<Town>)).chain().in_set(Direct),
            );
    }
}

fn load(folder: Option<Res<SceneFolder>>, mut scenes: ResMut<Scenes>) {
    let folder = folder.map_or_else(|| "assets/scenes".into(), |f| f.0.clone());
    let (read, wrong) = read_all(&folder);
    for w in wrong {
        error!("a sequence is left out: {w}");
    }
    scenes.0.extend(read.into_iter().map(|s| (s.id.clone(), s)));
}

fn look_around(town: Res<Town>, mut booth: ResMut<Booth>) {
    let (places, folder) = (Arc::new(OnceLock::new()), town.folder.clone());
    booth.places = Some(places.clone());
    oc_platform::thread::spawn(move || places.set(Places::read(&folder)).ok());
}

/// No film: at most the black of the last one goes away over the game.
fn rest(showing: &mut ResMut<Showing>, filming: &mut ResMut<Filming>, dt: f32) {
    if showing.on || showing.black > 0.0 {
        let black = (showing.black - dt / CLEARS).max(0.0);
        **showing = Showing { number: showing.number, black, ..default() };
    }
    filming.set_if_neq(Filming::default());
}

fn direct(
    mut rolls: MessageReader<Roll>,
    mut rolled: MessageWriter<Rolled>,
    (time, town, scenes): (Res<Time<Real>>, Res<Town>, Res<Scenes>),
    (levers, ready): (Res<Levers>, Res<CastReady>),
    (mut booth, mut showing, mut filming): (ResMut<Booth>, ResMut<Showing>, ResMut<Filming>),
) {
    if levers.stop {
        rolls.clear();
        booth.waiting.clear();
        booth.running = None;
    }
    booth.waiting.extend(rolls.read().map(|r| r.0.clone()));
    let dt = time.delta_secs().min(0.1);
    if booth.running.is_none() && (booth.waiting.is_empty() || !levers.free) {
        // Nearly always: nothing to do.
        rest(&mut showing, &mut filming, dt);
        return;
    }
    let booth = &mut *booth;
    let Some(places) = booth.places.as_ref().and_then(|p| p.get()) else { return };
    while booth.running.is_none() && levers.free {
        let Some(id) = booth.waiting.pop_front() else { break };
        let anchor = |name: &str| if name == "me" { Some(levers.me) } else { places.anchors.get(name).copied() };
        let film = match scenes.0.get(&id) {
            _ if levers.version == Version::Off => None,
            None => {
                warn!("there is no sequence called {id}");
                None
            }
            Some(scene) => Film::settle(scene, levers.version == Version::Short, &anchor).unwrap_or_else(|e| {
                error!("{e}");
                None
            }),
        };
        let Some(film) = film else {
            rolled.write(Rolled { id, skipped: true });
            continue;
        };
        let stays = !levers.title && film.cuts.last().is_some_and(|c| c.shot.camera.home.is_some());
        let mut reel = Reel::new(film.seconds, film.scene.cover && !levers.title, stays);
        reel.black = reel.black.max(showing.black);
        booth.number += 1;
        booth.filled = 0;
        *showing = Showing {
            on: true,
            id,
            number: booth.number,
            cast: film.scene.cast.values().cloned().collect(),
            crowd: [0, 1].map(|i| film.cuts.iter().map(|c| c.shot.crowd[i]).max().map_or(0, |most| if most > 0 { CROWD[i] } else { 0 })),
            seconds: film.seconds,
            music: film.scene.music.clone(),
            ..default()
        };
        booth.running = Some((reel, film));
    }
    let Some((reel, film)) = &mut booth.running else {
        rest(&mut showing, &mut filming, dt);
        return;
    };
    if booth.filled < film.cuts.len() {
        // One shot in each frame, behind the black.
        let i = booth.filled;
        fill(&mut film.cuts[i], i, SEED, &places.streets, &town.solids);
        booth.filled += 1;
    }
    let before = reel.t;
    let was = reel.stage;
    let ready = ready.0 && booth.filled == film.cuts.len();
    reel.step(Heard { dt, held: levers.skip, paused: levers.paused, ready });

    let s = &mut *showing;
    s.on = reel.stage != Stage::Over;
    s.frozen = reel.frozen();
    s.t = reel.t;
    s.dt = if levers.paused { 0.0 } else { dt };
    (s.ring, s.hint) = (reel.ring(), reel.hold.hint > 0.0 && reel.stage != Stage::Cover);
    s.black = reel.black;
    s.poses.clear();
    s.sounds.clear();
    s.line.clear();
    (s.card, s.picture) = (None, None);
    if reel.filming() {
        let frame = film.frame(reel.t, &town.solids);
        s.shot = frame.shot;
        s.black = s.black.max(frame.black);
        s.line.push_str(frame.line.unwrap_or_default());
        s.card = frame.card.map(|(card, there)| (card.clone(), there));
        s.picture = Some(Picture::of(&frame, film.seconds - reel.t, levers.title));
        film.poses(reel.t, &town.solids, &mut s.poses);
        if was == Stage::Running || reel.stage == Stage::Running {
            let begun = if was == Stage::Running { before } else { -1.0 };
            for cut in &film.cuts {
                let new = cut.sounds.iter().filter(|(at, ..)| (begun..reel.t).contains(&(cut.start + at)));
                s.sounds.extend(new.map(|(_, name, place)| (name.clone(), *place)));
            }
        }
    }
    let live = s.picture.as_ref().is_some_and(|p| p.live);
    filming.set_if_neq(Filming { on: s.picture.is_some(), live });
    if reel.stage == Stage::Over {
        rolled.write(Rolled { id: s.id.clone(), skipped: reel.skipped });
        s.black = if reel.black >= 1.0 { 1.0 } else { 0.0 };
        booth.running = None;
        s.poses.clear();
        s.picture = None;
        s.music = None;
        filming.set_if_neq(Filming::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const TEXT: &str = r##"{ "id": "t", "cast": { "remy": "you" }, "shots": [
        { "seconds": 2, "camera": { "from": [0, 2, 9], "watch": "remy" }, "act": [{ "who": "remy", "at": "me" }],
          "lines": [[0, "Remy: None?"]], "sounds": [[0, "gull"], [1, "gull"]] },
        { "seconds": 2, "camera": { "from": [0, 2, 9], "look": [0, 1, 0], "home": 1 }, "short": true } ] }"##;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ScenesPlugin)).insert_resource(SceneFolder("nowhere".into()));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(50)));
        app.insert_resource(Town { city: Arc::default(), solids: Arc::default(), folder: "nowhere".into() });
        app.insert_resource(CastReady(true));
        app.world_mut().resource_mut::<Scenes>().0.insert("t".into(), Scene::read(TEXT).unwrap());
        let levers = Levers { free: true, me: Vec3::new(1.0, 0.0, 2.0), ..default() };
        app.insert_resource(levers);
        app.update();
        while app.world().resource::<Booth>().places.as_ref().is_none_or(|p| p.get().is_none()) {
            std::thread::yield_now();
        }
        app
    }
    fn levers(app: &mut App, change: impl Fn(&mut Levers)) {
        change(&mut app.world_mut().resource_mut::<Levers>());
    }
    /// Until it is over: how many frames, how many sounds, and what was said at the end.
    fn play(app: &mut App) -> (usize, usize, Vec<Rolled>) {
        app.world_mut().write_message(Roll("t".into()));
        let mut sounds = 0;
        for frames in 1..400 {
            app.update();
            sounds += app.world().resource::<Showing>().sounds.len();
            let said: Vec<Rolled> = app.world_mut().resource_mut::<Messages<Rolled>>().drain().collect();
            if !said.is_empty() {
                assert_eq!(*app.world().resource::<Filming>(), Filming::default());
                assert!(app.world().resource::<Showing>().picture.is_none());
                return (frames, sounds, said);
            }
        }
        panic!("it never ends");
    }

    #[test]
    fn a_film_is_played_once_and_leaves_nothing_behind() {
        let mut app = app();
        let (frames, sounds, said) = play(&mut app);
        assert_eq!((sounds, said), (2, vec![Rolled { id: "t".into(), skipped: false }]));
        assert!((85..100).contains(&frames), "{frames} frames of 0.05 s for 4 s and the black before them");
        app.update();
        assert!(!app.world().resource::<Showing>().on);
    }

    #[test]
    fn off_and_unknown_ones_are_over_at_once_and_short_ones_sooner() {
        let mut app = app();
        levers(&mut app, |l| l.version = Version::Off);
        assert_eq!(play(&mut app).0, 1);
        levers(&mut app, |l| l.version = Version::Short);
        assert!(play(&mut app).0 < 60);
        app.world_mut().write_message(Roll("who".into()));
        app.update();
        let said: Vec<Rolled> = app.world_mut().resource_mut::<Messages<Rolled>>().drain().collect();
        assert_eq!(said, [Rolled { id: "who".into(), skipped: true }]);
    }

    #[test]
    fn it_waits_for_its_turn_and_stops_with_the_game() {
        let mut app = app();
        levers(&mut app, |l| l.free = false);
        app.world_mut().write_message(Roll("t".into()));
        (0..20).for_each(|_| app.update());
        assert!(!app.world().resource::<Showing>().on);
        levers(&mut app, |l| l.free = true);
        (0..20).for_each(|_| app.update());
        let showing = app.world().resource::<Showing>();
        assert!(showing.on && showing.line == "Remy: None?" && showing.poses[0].at == Vec3::new(1.0, 0.0, 2.0), "{showing:?}");
        assert!(app.world().resource::<Filming>().hides(false) && !app.world().resource::<Filming>().hides(true));
        levers(&mut app, |l| l.stop = true);
        app.update();
        assert!(!app.world().resource::<Showing>().on && !app.world().resource::<Filming>().on);
    }
}
