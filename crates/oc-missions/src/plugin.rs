//! Joins the rules to the game through `oc-contract`.
//!
//! One system thinks for the whole crate, in `Phase::Think`; what happened since is heard in `Phase::React`. Everybody and every
//! car this crate makes is in one list, [`cast::Troupe`], and leaves the city through it.

mod again;
mod cast;
mod den;
mod desk;
mod scene;
mod stage;
mod story;
mod strangers;
#[cfg(test)]
mod tests;
mod town;
mod valet;
mod work;

use crate::{
    emergency::Depot,
    map::{Anchor, Map},
    mission::{Mission, Place},
    phone::Phone,
    race::Course,
    run::SEEN,
    taxi::Fare,
    wants::*,
};
use bevy::prelude::*;
use cast::Troupe;
use oc_city::export::City;
use oc_contract::*;
use oc_net::seam::{Side, guest};
use serde::Deserialize;
use stage::{Hero, Stage};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

/// Our name in [`Owner`] and our key in the save.
pub const MISSIONS: &str = "missions";
/// What was paid to enter a race that was still running when the game was saved.
const STAKE: &str = "missions/stake";
/// The [`Menu`] owner while the phone is out.
pub const PHONE: &str = "phone";

/// Add it after core's plugin, which registers the contract. The order among the other systems does not matter.
pub struct MissionsPlugin;

impl Plugin for MissionsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Hacked>()
            .add_message::<SetWanted>()
            .add_message::<Ignite>()
            .add_message::<Douse>()
            .init_resource::<Rings>()
            .init_resource::<Goal>()
            .init_resource::<RaceStreet>()
            .init_resource::<StopLines>();
        app.add_message::<FareDone>()
            .add_message::<RadioNews>()
            .add_message::<Reserve>()
            .add_message::<Reserved>()
            .add_message::<Unreserve>();
        app.add_message::<PlaceThing>()
            .add_message::<SetAlarm>()
            .add_message::<SetTruce>()
            .add_message::<HideoutNews>()
            .init_resource::<Hideouts>()
            .init_resource::<Noticed>()
            .init_resource::<Calling>()
            .init_resource::<AirUnit>()
            .init_resource::<Unarmed>()
            .init_resource::<Caught>()
            .init_resource::<MapMark>();
        app.add_message::<DepotAlarm>().init_resource::<DepotRules>().init_resource::<StoryEnd>();
        app.add_message::<StartAt>().add_message::<Begin>().init_resource::<Step>().add_message::<Film>();
        app.add_message::<AppOpened>().add_message::<BackToPhone>().init_resource::<PhoneApps>().init_resource::<Occupied>();
        app.add_message::<Memory>().init_resource::<Kept>();
        app.add_message::<FetchCar>()
            .add_message::<CarFetched>()
            .init_resource::<OwnCars>()
            .init_resource::<Laden>()
            .init_resource::<Armed>()
            .init_resource::<Along>();
        let waiting =
            |town: Option<Res<Town>>, desk: Option<Res<Desk>>, side: Option<Res<Side>>| town.is_some() && desk.is_none() && !guest(side);
        // A guest has no missions of their own: the host's machine runs them, and says what stands on the screen.
        let ready =
            |town: Option<Res<Town>>, desk: Option<Res<Desk>>, side: Option<Res<Side>>| town.is_some() && desk.is_some() && !guest(side);
        app.add_systems(Update, open.in_set(Phase::Think).run_if(waiting));
        app.add_systems(Update, (think, race_street).chain().in_set(Phase::Think).run_if(ready));
        app.add_systems(Update, scene::hurry.after(Phase::Input).before(Phase::Think).run_if(ready));
        app.add_systems(Update, (hear, desk::hint, scene::shown, save).in_set(Phase::React).run_if(ready));
    }
}

fn race_street(desk: Res<Desk>, mut street: ResMut<RaceStreet>) {
    let now = match &desk.work {
        Some(work::Work::Race { race, .. }) => Some(race.street()),
        _ => None,
    };
    street.set_if_neq(RaceStreet(now));
}

/// Side work: `assets/missions/work/jobs.json`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jobs {
    pub depots: Vec<Depot>,
    pub races: Vec<Course>,
    pub cab: CabFirm,
    /// Where Larkhaven's patients are taken in, as a point on its land: its hospital, which has no anchor.
    #[serde(default)]
    pub larkhaven_hospital: Option<[f32; 2]>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabFirm {
    pub name: String,
    pub model: String,
    pub paint: String,
    /// What the driver calls it, and the anchor.
    pub stops: Vec<(String, String)>,
    /// And in the town across the bay, which has no anchors: a point on the street.
    #[serde(default)]
    pub across: Vec<(String, [f32; 2])>,
}
impl CabFirm {
    /// Everywhere the firm goes, whether or not a road leads there from here.
    pub fn places(&self, map: &Map) -> impl Iterator<Item = (&str, Vec2)> {
        let known = self.stops.iter().filter_map(|(name, anchor)| Some((name.as_str(), map.anchors.get(anchor)?.at())));
        // Whoever has only the first town finds no street there.
        let street = |p: &Vec2| map.nearest_lane(*p, None).is_some_and(|s| s.off < 15.0);
        known.chain(self.across.iter().map(|(name, at)| (name.as_str(), Vec2::from(*at))).filter(move |(_, p)| street(p)))
    }
}

/// Everything this crate remembers.
#[derive(Resource, Default)]
pub struct Desk {
    /// Play only (`no calls` in a play script): no call rings while it is set. Nothing else changes.
    pub quiet: bool,
    pub map: Map,
    pub missions: BTreeMap<String, Mission>,
    pub jobs: Jobs,
    fares: Vec<Fare>,
    /// Finished missions and how often, and what was chosen in them, as `mission/tag`. This is all that is saved.
    pub done: BTreeMap<String, u32>,
    /// Missions with a place that is not there, such as a hideout nobody has built.
    shut: BTreeSet<String>,
    /// The hideouts as they were when `shut` was worked out.
    hearts: Option<Vec<(String, Vec3)>>,
    /// The mission whose start the map shows, after "Take the job".
    pub tracked: Option<String>,
    pub phone: Phone,
    story: Option<story::Story>,
    /// What somebody of the city has asked for, and when.
    asked: Option<(Begin, f64)>,
    work: Option<work::Work>,
    /// Where the depots' vehicles stand, and in which city that was worked out: it takes a look at every kerb and lane there is.
    stands: Option<(Arc<City>, Vec<[Option<(Vec2, f32)>; 2]>)>,
    /// The depot the player was sent to.
    sent: Option<usize>,
    cab: Option<town::Cab>,
    /// One of the player's own cars is being brought.
    valet: Option<valet::Valet>,
    /// A finished mission is played once more, and nothing counts.
    replay: Option<again::Replay>,
    /// Where a cab goes from here and for how much, worked out when the phone comes out.
    stops: Vec<(String, i64)>,
    /// The player's mark on the map: a cab goes there too.
    mark: Option<Vec2>,
    fire: crate::fire::Response,
    troupe: Troupe,
    /// When the places of cars to come are looked after again.
    prepared: f64,
    street: strangers::Street,
    heard: Heard,
    /// The player's health a moment ago; a hit puts the phone away.
    health: f32,
    since_ring: f32,
    /// A call comes in, and the player is free to see it.
    rings: bool,
    /// When a hint other than that of a call was last on the screen.
    hinted_at: f64,
    /// Somebody else's work has shown its goal.
    other_goal: bool,
    /// The player reads that E hurries a talk along, and has pressed it.
    can_skip: bool,
    skipped: bool,
}

/// What happened since the last thought.
#[derive(Default)]
struct Heard {
    /// The player was taken away; true when arrested.
    setback: Option<bool>,
    restored: bool,
    start_at: Option<StartAt>,
    begin: Option<Begin>,
    /// Who, from, to, and how far one hears it.
    shots: Vec<(Entity, Vec2, Vec2, f32)>,
    /// Whose, where, and how far it is heard.
    blasts: Vec<(Entity, Vec2, f32)>,
    /// Hard knocks of cars.
    bumps: Vec<(Entity, f32)>,
    /// Who hurt whom. A crash hurts everybody in the car, and nobody did it.
    hurts: Vec<(Entity, Entity)>,
    /// Which car ran into which, the faster one first, and how hard.
    rams: Vec<(Entity, Entity, f32)>,
    /// Who got into which car, on which seat.
    entered: Vec<(Entity, Entity, u8)>,
    reserved: Vec<Reserved>,
    hideouts: Vec<HideoutNews>,
    /// The army's depot raised the alarm.
    depot: bool,
    /// The hacks that went in this frame, by the Hacking app: the target and the act's name.
    hacked: Vec<(u32, &'static str)>,
    /// What came of asking for the player's own car.
    fetched: Vec<CarFetched>,
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn colour(paint: &str) -> u32 {
    u32::from_str_radix(paint.trim_start_matches('#'), 16).unwrap_or(0x80_80_80)
}

/// `assets/missions`, found from the city's folder: `assets/imported/city-export` at home, `assets/city` in the packaged game.
pub fn folder(city: &Path) -> Option<PathBuf> {
    city.ancestors().skip(1).map(|a| a.join("missions")).find(|f| oc_platform::fs::is_dir(f))
}

impl Desk {
    /// A mission or a paid job is on, or a lost one may still be tried again.
    pub fn is_busy(&self) -> bool {
        self.story.is_some() || self.work.is_some() || self.asked.is_some() || self.replay.is_some()
    }
    /// Whether this mission could begin if nothing else were on.
    pub fn offers(&self, id: &str) -> bool {
        !self.shut.contains(id) && self.missions.get(id).is_some_and(|m| m.open(&self.done))
    }

    /// `hacks` adds the hacking jobs, which are only there while the hacking is on.
    pub fn read(city: &Path, hacks: bool) -> Result<Desk, String> {
        let map = Map::read(city)?;
        let folder = folder(city).ok_or("no assets/missions folder")?;
        let jobs = oc_platform::fs::read_to_string(folder.join("work/jobs.json")).map_err(|e| format!("work/jobs.json: {e}"))?;
        let jobs = serde_json::from_str(&jobs).map_err(|e| format!("work/jobs.json: {e}"))?;
        let mut missions = Mission::read_all(&folder)?;
        if hacks {
            missions.extend(Mission::read_hacks(&folder)?);
        }
        Ok(Desk { missions, fares: crate::taxi::fares(&map), map, jobs, ..default() })
    }
}

impl Desk {
    /// Makes every hideout's heart a place that missions can name, and sees which missions have all their places.
    fn find_hideouts(&mut self, hearts: &[(String, Vec3)]) {
        for (id, heart) in hearts {
            let name = format!("hideout/{id}");
            let anchor = Anchor { name: name.clone(), kind: "hideout".into(), position: heart.to_array(), yaw: 0.0 };
            self.map.anchors.insert(name, anchor);
        }
        // A named place inside, such as `hideout/den/cell`, is the heart for a hideout that does not tell where it is.
        let inside: Vec<(String, String)> = (self.missions.values().flat_map(|m| m.places()))
            .filter_map(|(_, p, _)| if let Place::Named(n) = p { Some(n) } else { None })
            .filter_map(|n| Some((n.clone(), n.strip_prefix("hideout/")?.split_once('/')?.0.to_string())))
            .collect();
        for (name, id) in inside {
            if let Some(heart) = self.map.anchors.get(&format!("hideout/{id}")).cloned() {
                self.map.anchors.entry(name.clone()).or_insert(Anchor { name, ..heart });
            }
        }
        self.hearts = Some(hearts.to_vec());
        self.stands = None;
        let lost = |m: &&Mission| m.places().iter().any(|(_, place, _)| place.at(&self.map).is_none());
        self.shut = self.missions.values().filter(lost).map(|m| m.id.clone()).collect();
    }
}

/// Put in by the game while the hacking is on: its jobs are then given out, otherwise they are not there at all.
#[derive(Resource)]
pub struct HackingJobs;

fn open(town: Res<Town>, hacks: Option<Res<HackingJobs>>, mut commands: Commands) {
    let mut desk = Desk::read(&town.folder, hacks.is_some()).unwrap_or_else(|why| {
        error!("no missions: {why}");
        Desk::default()
    });
    desk.map.bus_stops = crate::map::bus_stops(&town.city);
    commands.insert_resource(desk);
}

fn think(mut desk: ResMut<Desk>, mut stage: Stage, elsewhere: Option<Res<crate::wants::FireServiceElsewhere>>) {
    let desk = &mut *desk;
    stage.rings.0.clear();
    stage.blips.0.retain(|key, _| !key.starts_with(MISSIONS));
    // Here it still is what the last frame showed. Our own work keeps callers away by itself.
    desk.other_goal = !stage.goal.text.is_empty();
    *stage.goal = Goal::default();
    stage.noticed.0 = 0.0;
    stage.air.0 = None;
    if std::mem::take(&mut desk.heard.restored) {
        restore(desk, &mut stage);
    }
    if desk.hearts.as_ref() != Some(&stage.hideouts.0) {
        desk.find_hideouts(&stage.hideouts.0);
    }
    let Some(hero) = stage.hero() else { return };
    if let Some(to) = desk.heard.start_at.take() {
        start_at(desk, &mut stage, &hero, &to);
    }

    desk.mark = stage.map_mark.0;
    desk::think(desk, &mut stage, &hero);
    if let Some(begin) = desk.heard.begin.take() {
        desk.asked = Some((begin, stage.now()));
    }
    again::think(desk, &mut stage, &hero);
    story::asked(desk, &mut stage, &hero);
    story::think(desk, &mut stage, &hero);
    strangers::think(desk, &mut stage, &hero);
    let unarmed = Unarmed(desk.story.as_ref().is_some_and(|s| s.playing() && s.run.mission.unarmed));
    stage.unarmed.set_if_neq(unarmed);
    let guest = desk.story.as_ref().is_some_and(|s| s.playing() && s.run.mission.depot && !s.run.tags.contains(SEEN));
    stage.depot.set_if_neq(DepotRules { quiet: guest, guests: guest });
    stage.end.set_if_neq(match () {
        () if again::reopens(desk) => StoryEnd::Open,
        () if desk.done.contains_key("fine-print/burn") => StoryEnd::Burnt,
        () if desk.done.contains_key("fine-print/sign") => StoryEnd::Signed,
        () => StoryEnd::Open,
    });
    let on = desk.story.as_ref().filter(|s| s.playing()).map(|s| &s.run);
    let step = on.map(|r| Step { mission: r.mission.id.clone(), goal: r.goal, of: r.mission.goals.len() });
    let step = step.unwrap_or_default();
    if let Some(run) = on.filter(|_| step.mission == stage.step.mission && step.goal != stage.step.goal) {
        stage.film(&run.mission, &(step.goal + 1).to_string());
    }
    stage.step.set_if_neq(step);
    work::think(desk, &mut stage, &hero);
    town::cab(desk, &mut stage, &hero);
    valet::think(desk, &mut stage, &hero);
    if !elsewhere.is_some_and(|e| e.0) {
        town::fire(desk, &mut stage, &hero);
    }
    story::prepare(desk, &mut stage, &hero);
    desk.troupe.tidy(&mut stage, &desk.map, &hero, &desk.heard);

    let heard = &mut desk.heard;
    heard.setback = None;
    heard.shots.clear();
    heard.blasts.clear();
    heard.bumps.clear();
    heard.hurts.clear();
    heard.rams.clear();
    heard.entered.clear();
    heard.reserved.clear();
    heard.hideouts.clear();
    heard.depot = false;
    heard.hacked.clear();
    heard.fetched.clear();
}

/// A save was loaded: nothing of the old game stays, and only finished missions come back.
fn restore(desk: &mut Desk, stage: &mut Stage) {
    // Unless it is the game that was laid aside for a mission that was played again: then the phone has forgotten nothing.
    let back = desk.replay.take_if(|r| r.comes_back()).map(|r| {
        desk::close(&mut desk.phone, stage);
        (std::mem::take(&mut desk.phone), r)
    });
    drop_all(desk, stage);
    if let Some((phone, r)) = back {
        again::settle(desk, stage, phone, r);
    }
    desk.done = stage.saves.0.get(MISSIONS).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let stake = stage.saves.0.get(STAKE).and_then(|v| v.as_i64()).unwrap_or(0);
    if stake > 0 {
        stage.give(stake, "Race called off, entry back");
    }
    desk.done.retain(|id, times| desk.missions.contains_key(id.split('/').next().unwrap_or(id)) && *times > 0);
}

/// Whatever is on ends, and nobody and nothing of it stays.
fn drop_all(desk: &mut Desk, stage: &mut Stage) {
    if desk.replay.take().is_some() {
        stage.memory.write(Memory::Drop);
    }
    sweep(desk, stage);
    desk.phone.reset();
}

/// The same, but the phone keeps its messages.
fn sweep(desk: &mut Desk, stage: &mut Stage) {
    desk.troupe.clear(None, stage);
    strangers::reset(desk);
    if let Some(mut story) = desk.story.take()
        && story.close(stage)
    {
        stage.ended.write(MissionEnded { id: story.run.mission.id.clone(), won: false });
    }
    if stage.menu.owner == PHONE {
        desk::close(&mut desk.phone, stage);
    }
    (desk.work, desk.sent, desk.cab, desk.tracked) = (None, None, None, None);
    (desk.asked, desk.valet) = (None, None);
    desk.fire = default();
}

fn start_at(desk: &mut Desk, stage: &mut Stage, hero: &Hero, to: &StartAt) {
    let Some(at) = desk.missions.get(&to.id).and_then(|m| m.start.at(&desk.map)) else {
        warn!("no mission {}", to.id);
        return;
    };
    drop_all(desk, stage);
    // Of `a|b` the first is enough, and a choice as `a/tag` needs its mission.
    let mut before = vec![to.id.clone()];
    let mut seen = BTreeSet::new();
    let mut done: BTreeMap<String, u32> = to.tags.iter().map(|t| (t.clone(), 1)).collect();
    while let Some(id) = before.pop() {
        for one in desk.missions.get(&id).iter().flat_map(|m| &m.after) {
            let one = one.split('|').find(|o| to.tags.iter().any(|t| t == o)).or(one.split('|').next()).unwrap_or_default();
            let mission = one.split('/').next().unwrap_or(one).to_string();
            done.extend([(one.to_string(), 1), (mission.clone(), 1)]);
            if seen.insert(mission.clone()) {
                before.push(mission);
            }
        }
    }
    desk.done = done;
    let at = stage.ground(at);
    stage.heat.write(SetWanted { stars: 0, at });
    stage.teleport.write(Teleport { who: hero.id, at, yaw: 0.0 });
    // Nobody asks for it in the middle of a script, so it begins as soon as the player is there.
    if desk.missions[&to.id].asked_by.is_some() {
        desk.asked = Some((Begin { id: to.id.clone(), who: None }, stage.now()));
    }
}

fn hear(
    mut desk: ResMut<Desk>,
    mut setbacks: MessageReader<Setback>,
    mut restored: MessageReader<Restored>,
    (mut fired, mut alarms, quiet): (MessageReader<Fired>, MessageReader<Alarm>, Query<&Muffled>),
    (mut crashes, mut hurts): (MessageReader<Crash>, MessageReader<Hurt>),
    mut entered: MessageReader<GotIn>,
    (mut reserved, mut fetched): (MessageReader<Reserved>, MessageReader<CarFetched>),
    mut hideouts: MessageReader<HideoutNews>,
    (mut depot, mut starts, mut begins): (MessageReader<DepotAlarm>, MessageReader<StartAt>, MessageReader<Begin>),
    mut hacked: MessageReader<Hacked>,
) {
    let heard = &mut desk.heard;
    if let Some(s) = setbacks.read().last() {
        heard.setback = Some(s.arrested);
    }
    heard.restored |= restored.read().count() > 0;
    heard.shots.extend(fired.read().map(|f| (f.by, flat(f.from), flat(f.to), Muffled::reach(quiet.get(f.by).ok(), 40.0))));
    let blasts = alarms.read().filter(|a| a.kind == AlarmKind::Blast);
    heard.blasts.extend(blasts.filter_map(|a| Some((a.by?, flat(a.at), a.reach))));
    for c in crashes.read() {
        heard.bumps.push((c.car, c.speed));
        heard.rams.extend(c.other.map(|other| (c.car, other, c.speed)));
    }
    heard.hurts.extend(hurts.read().filter_map(|h| Some((h.by?, h.who))));
    heard.entered.extend(entered.read().map(|g| (g.who, g.car, g.seat)));
    heard.reserved.extend(reserved.read().cloned());
    heard.hideouts.extend(hideouts.read().cloned());
    heard.fetched.extend(fetched.read().copied());
    heard.depot |= depot.read().count() > 0;
    heard.hacked.extend(hacked.read().map(|h| (h.target, h.act)));
    heard.begin = begins.read().last().cloned().or(heard.begin.take());
    heard.start_at = starts.read().last().cloned().or(heard.start_at.take());
}

fn save(desk: Res<Desk>, mut saving: MessageReader<Saving>, mut parts: ResMut<SaveParts>) {
    if saving.read().count() > 0
        && let Ok(done) = serde_json::to_value(&desk.done)
    {
        parts.0.insert(MISSIONS.into(), done);
        parts.0.insert(STAKE.into(), desk.work.as_ref().map_or(0, |w| w.staked()).into());
    }
}
