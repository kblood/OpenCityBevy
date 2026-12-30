//! Reads the files, waits for a [`Roll`], and says in each frame what the film shows. Core puts it on the stage.

use crate::{
    crowd::{SEED, Streets, fill},
    film::Film,
    live::{Director, Person, Talk},
    reel::{Heard, Reel, Stage},
    scene::{CROWD, Scene, read_all},
    wants::*,
};
use bevy::prelude::*;
use oc_city::graph::read_anchors;
use oc_contract::{Body, Filming, Player, Town};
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

/// What is wanted next: a sequence from a second, or one picture of it (`still`, the shot's number).
#[derive(Clone, Debug)]
struct Want {
    id: String,
    at: f32,
    still: Option<usize>,
}

#[derive(Resource, Default)]
struct Booth {
    waiting: VecDeque<Want>,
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
            .add_message::<Seek>()
            .add_message::<Stills>()
            .add_message::<Rolled>()
            .add_message::<LiveFilmOrder>()
            .init_resource::<LiveFilm>()
            .init_resource::<TalkingPair>()
            .add_systems(PreStartup, load)
            .add_systems(Update, live_film.after(Direct).run_if(resource_exists::<Town>))
            .add_systems(
                Update,
                (look_around.run_if(resource_added::<Town>), direct.run_if(resource_exists::<Town>)).chain().in_set(Direct),
            );
    }
}

/// A sentence every this many seconds in a talk, where a cut may come.
const TALK_BEAT: f32 = 2.0;
/// The nearest walker counts within this distance.
const WALKER_REACH: f32 = 20.0;

/// The live director's state for `live-film`: how long is left, who is in the picture, and when the talk breaks.
#[derive(Resource, Default)]
pub struct LiveFilm {
    left: f32,
    director: Director,
    talk_clock: f32,
    cast: Vec<Entity>,
}

/// Films the people of `live-film`: a pair who talk, else the nearest walker, from the city's own solids.
fn live_film(
    mut orders: MessageReader<LiveFilmOrder>,
    time: Res<Time>,
    town: Res<Town>,
    pair: Res<TalkingPair>,
    player: Query<&Body, With<Player>>,
    people: Query<(Entity, &Body), (With<oc_contract::Person>, Without<Player>)>,
    mut live: ResMut<LiveFilm>,
    mut showing: ResMut<Showing>,
    mut filming: ResMut<Filming>,
) {
    for order in orders.read() {
        *live = LiveFilm { left: order.seconds, ..default() };
        info!("live-film: {} s", order.seconds);
    }
    if live.left <= 0.0 {
        return;
    }
    let dt = time.delta_secs();
    live.left -= dt;
    let Ok(me) = player.single().map(|b| b.at) else { return };
    let people: Vec<(Entity, Body)> = people.iter().map(|(e, b)| (e, *b)).collect();
    let find = |e: Entity| people.iter().find(|(x, _)| *x == e).copied();
    let talking = pair.0.and_then(|(a, b)| Some((find(a)?, find(b)?)));
    let cast: Vec<(Entity, Body)> = match talking {
        Some((a, b)) => vec![a, b],
        None => people
            .iter()
            .filter(|(_, b)| b.velocity.length() > 0.5 && b.at.distance(me) < WALKER_REACH)
            .min_by(|a, b| a.1.at.distance(me).total_cmp(&b.1.at.distance(me)))
            .copied()
            .into_iter()
            .collect(),
    };
    if live.left <= 0.0 || cast.is_empty() {
        (showing.on, showing.picture) = (false, None);
        if live.left <= 0.0 {
            live.cast.clear();
        }
        return;
    }
    let ids: Vec<Entity> = cast.iter().map(|c| c.0).collect();
    if ids != live.cast {
        live.cast = ids;
        live.director = Director::default();
        live.talk_clock = 0.0;
    }
    live.talk_clock += dt;
    let persons: Vec<Option<Person>> = cast.iter().map(|(_, b)| Some(Person { at: b.at, height: 1.7, yaw: b.yaw })).collect();
    let talk = (cast.len() == 2).then(|| {
        let t = live.talk_clock;
        let speaker = ((t / 4.0) as usize) % 2;
        Talk { speaker, to: Some(1 - speaker), mid_line: true, pause: t.rem_euclid(TALK_BEAT) < dt }
    });
    let solids = town.solids.clone();
    let solid = move |p: Vec3| solids.slide(Vec2::new(p.x, p.z), 0.2, p.y - 0.2, p.y + 0.2).1.is_some();
    if let Err(e) = live.director.step(dt, &persons, talk, &solid) {
        warn!("live-film: {e}");
        live.left = 0.0;
        return;
    }
    let Some(shot) = live.director.shot.as_ref() else { return };
    // The lens is up and down; the director's is across.
    let lens = 2.0 * ((shot.fov.to_radians() * 0.5).tan() * 9.0 / 16.0).atan();
    showing.on = true;
    showing.picture = Some(Picture { eye: shot.eye, look: shot.look, lens, hour: None, weather: None, home: 0.0, live: true, left: 0.0 });
    filming.set_if_neq(Filming { on: true, live: true });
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

/// No film: at most the black of the last one goes away over the game. `stills` are the pictures still to come.
fn rest(showing: &mut ResMut<Showing>, filming: &mut ResMut<Filming>, dt: f32, stills: usize) {
    if showing.on || showing.black > 0.0 || showing.stills != stills {
        let black = (showing.black - dt / CLEARS).max(0.0);
        **showing = Showing { number: showing.number, black, stills, ..default() };
    }
    filming.set_if_neq(Filming::default());
}

fn direct(
    mut rolls: MessageReader<Roll>,
    mut seeks: MessageReader<Seek>,
    mut pictures: MessageReader<Stills>,
    mut rolled: MessageWriter<Rolled>,
    (time, town, scenes): (Res<Time<Real>>, Res<Town>, Res<Scenes>),
    (levers, ready): (Res<Levers>, Res<CastReady>),
    (mut booth, mut showing, mut filming): (ResMut<Booth>, ResMut<Showing>, ResMut<Filming>),
) {
    if levers.stop {
        rolls.clear();
        seeks.clear();
        pictures.clear();
        booth.waiting.clear();
        booth.running = None;
    }
    booth.waiting.extend(rolls.read().map(|r| Want { id: r.0.clone(), at: 0.0, still: None }));
    booth.waiting.extend(seeks.read().map(|s| Want { id: s.id.clone(), at: s.at, still: None }));
    for picture in pictures.read() {
        match scenes.0.get(&picture.0) {
            Some(scene) => {
                booth.waiting.extend((0..scene.shots.len()).map(|shot| Want { id: picture.0.clone(), at: 0.0, still: Some(shot) }))
            }
            None => warn!("there is no sequence called {}", picture.0),
        }
    }
    let dt = time.delta_secs().min(0.1);
    if booth.running.is_none() && (booth.waiting.is_empty() || !levers.free) {
        // Nearly always: nothing to do.
        rest(&mut showing, &mut filming, dt, booth.waiting.iter().filter(|w| w.still.is_some()).count());
        return;
    }
    let booth = &mut *booth;
    let Some(places) = booth.places.as_ref().and_then(|p| p.get()) else { return };
    while booth.running.is_none() && levers.free {
        let Some(Want { id, at, still }) = booth.waiting.pop_front() else { break };
        let anchor = |name: &str| if name == "me" { Some(levers.me) } else { places.anchors.get(name).copied() };
        // A picture is of the whole film, whatever the short version leaves out, so that its number is the file's.
        let short = levers.version == Version::Short && still.is_none();
        let film = match scenes.0.get(&id) {
            _ if levers.version == Version::Off => None,
            None => {
                warn!("there is no sequence called {id}");
                None
            }
            Some(scene) => Film::settle_in(scene, short, &anchor, &town.solids).unwrap_or_else(|e| {
                error!("{e}");
                None
            }),
        };
        let Some(film) = film else {
            if still.is_none() {
                rolled.write(Rolled { id, skipped: true });
            }
            continue;
        };
        // A picture stands in the middle of its shot.
        let at = match still {
            Some(shot) => match film.cuts.get(shot) {
                Some(cut) => cut.start + cut.shot.seconds / 2.0,
                None => continue,
            },
            None => at,
        };
        let stays = !levers.title && still.is_none() && film.cuts.last().is_some_and(|c| c.shot.camera.home.is_some());
        let mut reel = Reel::new(film.seconds, film.scene.cover && !levers.title && still.is_none(), stays).seek(at);
        if still.is_some() {
            reel = reel.still();
        }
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
            music: if still.is_some() { None } else { film.scene.music.clone() },
            still: still.is_some(),
            ..default()
        };
        booth.running = Some((reel, film));
    }
    // The pictures still to come, after the one that may have begun just now.
    let queued = booth.waiting.iter().filter(|w| w.still.is_some()).count();
    let Some((reel, film)) = &mut booth.running else {
        rest(&mut showing, &mut filming, dt, queued);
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
    s.stills = queued + usize::from(reel.still);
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
        // Only what comes after the second it began at is heard; a picture is silent.
        if (was == Stage::Running || reel.stage == Stage::Running) && !reel.still {
            let begun = before;
            for cut in &film.cuts {
                let new = cut.sounds.iter().filter(|(at, ..)| (begun..reel.t).contains(&(cut.start + at)));
                s.sounds.extend(new.map(|(_, name, place)| (name.clone(), *place)));
            }
        }
    }
    let live = s.picture.as_ref().is_some_and(|p| p.live);
    filming.set_if_neq(Filming { on: s.picture.is_some(), live });
    if reel.stage == Stage::Over {
        if !reel.still {
            rolled.write(Rolled { id: s.id.clone(), skipped: reel.skipped });
        }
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

    #[test]
    fn a_seek_begins_at_its_second_and_hears_only_what_comes_after() {
        let mut app = app();
        app.world_mut().write_message(Seek { id: "t".into(), at: 2.0 });
        let (mut first, mut sounds, mut said) = (None, 0, vec![]);
        for _ in 0..400 {
            app.update();
            let showing = app.world().resource::<Showing>();
            sounds += showing.sounds.len();
            if first.is_none() && showing.picture.is_some() {
                first = Some((showing.shot, showing.t));
            }
            said.extend(app.world_mut().resource_mut::<Messages<Rolled>>().drain());
            if !said.is_empty() {
                break;
            }
        }
        let (shot, t) = first.expect("it shows a picture");
        assert_eq!(shot, 1, "the second shot");
        assert!((t - 2.0).abs() < 0.1, "begins at its second, not {t}");
        assert_eq!(sounds, 0, "the gulls of the first shot are before its second");
        assert_eq!(said, [Rolled { id: "t".into(), skipped: false }]);
    }

    #[test]
    fn a_seek_past_the_end_is_the_end() {
        let mut app = app();
        app.world_mut().write_message(Seek { id: "t".into(), at: 99.0 });
        let (frames, _, said) = (0..400)
            .find_map(|n| {
                app.update();
                let said: Vec<Rolled> = app.world_mut().resource_mut::<Messages<Rolled>>().drain().collect();
                (!said.is_empty()).then_some((n, (), said))
            })
            .expect("it ends");
        assert!(frames < 100 && said == [Rolled { id: "t".into(), skipped: false }], "{frames} frames, {said:?}");
    }

    #[test]
    fn stills_are_one_picture_per_shot_in_the_middle_and_silent() {
        let mut app = app();
        app.world_mut().write_message(Stills("t".into()));
        // (number of the picture, shot, second): one for each shot, once.
        let mut pictures: Vec<(u32, usize, f32)> = vec![];
        let (mut sounds, mut said) = (0, vec![]);
        for _ in 0..600 {
            app.update();
            let showing = app.world().resource::<Showing>();
            sounds += showing.sounds.len();
            if showing.still && showing.black == 0.0 && showing.picture.is_some() && pictures.iter().all(|p| p.0 != showing.number) {
                pictures.push((showing.number, showing.shot, showing.t));
            }
            assert!(showing.music.is_none(), "a picture has no music");
            said.extend(app.world_mut().resource_mut::<Messages<Rolled>>().drain());
            if !app.world().resource::<Showing>().on && app.world().resource::<Showing>().stills == 0 && pictures.len() == 2 {
                break;
            }
        }
        let shots: Vec<usize> = pictures.iter().map(|p| p.1).collect();
        assert_eq!(shots, [0, 1], "{pictures:?}");
        assert!((pictures[0].2 - 1.0).abs() < 0.1 && (pictures[1].2 - 3.0).abs() < 0.1, "the middles: {pictures:?}");
        assert_eq!((sounds, said.len()), (0, 0), "silent, and nothing is rolled for a picture");
        let showing = app.world().resource::<Showing>();
        assert!(!showing.on && showing.stills == 0);
    }
}
