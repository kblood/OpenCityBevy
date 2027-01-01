//! The places in the game. Everything looks at the player's surroundings twice a second; only the few people that are really there
//! are moved each frame. Nobody is made while the [most](LEVELS) of them are about, and far from all places nothing happens
//! at all.

mod guests;
mod ride;
mod show;
#[cfg(test)]
mod tests;

use crate::{
    crowd::{self, Eye, FAR, LEVELS, NEAR},
    hours::{self, hash},
    places::{self, Does, Lit, Venue, Wear},
    shapes,
    wants::*,
    wheel,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use guests::{Guest, State};
use oc_contract::*;

/// The owner of our people.
pub const OWNER: &str = "citylife";
/// The crowd of the streets, from which passers-by join in.
const PEOPLE: &str = "people";
/// The rank of the wheel's prompts, and of a chat with somebody.
pub const RANK_WHEEL: u8 = 8;
pub const RANK_CHAT: u8 = 3;
/// Seconds until people come back to a place where there were shots.
const CALM: f64 = 240.0;
/// Shots scatter the people within so many metres.
const PANIC: f32 = 70.0;
/// A fight, a drawn weapon or a body only those within so many metres, and for so many seconds nobody new comes.
const FRIGHT: f32 = 20.0;
const SHY: f64 = 20.0;

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// When everything of a frame is written that core draws or plays: at the end of ours in `Phase::Show`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shown;

pub struct CitylifePlugin;

impl Plugin for CitylifePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Built>().init_resource::<Lamps>().init_resource::<Stalls>().init_resource::<Rider>();
        app.init_resource::<Company>().init_resource::<Shared>();
        app.init_resource::<Courts>().init_resource::<Joined>();
        app.init_resource::<Places>().init_resource::<ride::Wheel>();
        app.add_message::<News>().add_message::<Return>().add_message::<Witnessed>().add_message::<CallStopped>().add_message::<Shell>();
        app.init_resource::<WalkerCount>();
        let think = (open, restart, tend, courts, listen, fill, guests::minds, count_walkers).chain();
        app.add_systems(Update, think.in_set(Phase::Think).run_if(resource_exists::<Town>));
        // All others offer what a key does while they think: only then is it known whether the key is free.
        app.add_systems(Update, (ride::board, ride::turn, chat).chain().in_set(Phase::Move).run_if(resource_exists::<Town>));
        let show = (show::people, show::tools, show::ball, show::courts, show::wheel, show::sparks).chain();
        app.add_systems(Update, show.in_set(Phase::Show).in_set(Shown).run_if(resource_exists::<Town>).run_if(no_film));
    }
}

/// In a sequence the clock and the eye are lent and not our own: the fire, the ball and the shells wait for the real ones.
fn no_film(filming: Option<Res<Filming>>) -> bool {
    !filming.is_some_and(|f| f.on)
}

/// A place as it is now.
struct Live {
    venue: Venue,
    /// The ground under each spot and under the gate.
    ground: Vec<f32>,
    gate: f32,
    /// The marks on the map: the event, then the stalls.
    marks: Vec<String>,
    marked: bool,
    /// Its set in [`Built`], the middle of that and how far it goes from there.
    set: Option<(usize, Vec3, f32)>,
    /// Since when that is waiting to be set up or taken away unseen.
    waits: f64,
    /// By the clock, and by the clock, the rain and the shots.
    due: bool,
    open: bool,
    near: bool,
    /// From the player to its edge.
    far: f32,
    /// So many of its spots are filled, of those the season lets be used (`slots`, in order).
    grant: usize,
    /// The spots the season lets be used, in order: see `places::slots`.
    slots: Vec<usize>,
    /// Until then people may simply be there, and whether the player came so suddenly that even those in sight may.
    fresh: f64,
    sudden: bool,
    scared: f64,
    /// Nobody comes before this.
    next: f64,
    /// How many have been here, for their looks.
    visits: u64,
    here: usize,
    /// All who play on the court are at their places.
    playing: bool,
    called: f64,
    music: Option<Entity>,
}
impl Live {
    /// Open, and its set is up; a set the season has folded away (the beach's parasols in a cold season) does not keep the place shut.
    fn ready(&self, up: &[bool], folded: bool) -> bool {
        self.open && (folded || self.set.is_none_or(|s| up[s.0]))
    }
    fn spot(&self, i: usize, angle: f32, foot: f32) -> Vec3 {
        let spot = &self.venue.spots[i];
        match spot.does {
            Does::Cabin(c) => Vec3::new(wheel::FOOT.x, foot, wheel::FOOT.y) + wheel::floor(c as usize, angle),
            _ => places::stand(spot, self.ground[i]),
        }
    }
    fn gate(&self) -> Vec3 {
        Vec3::new(self.venue.gate.x, self.gate, self.venue.gate.y)
    }
}

/// The beach's season, written each frame by the root (see `places::Shore`). Absent is the usual beach.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct BeachSeason(pub places::Shore);

#[derive(Resource, Default)]
pub(crate) struct Places {
    live: Vec<Live>,
    /// The ground under the wheel.
    foot: f32,
    wet: bool,
    /// When all was last looked over, and which hour it was.
    looked: f64,
    hour: Option<f32>,
    /// Where the player was then.
    at: Vec2,
    /// When the hour or the player last jumped: a sleep, a night in a cell, a cab.
    leapt: f64,
    /// Who phones the police, and until when.
    callers: Vec<(Entity, f64)>,
    /// How many people there may be in all, and at one place: one of [`LEVELS`].
    most: (usize, usize),
}
impl Places {
    fn find(&self, id: &str) -> Option<&Live> {
        self.live.iter().find(|l| l.venue.id == id)
    }
}

/// The player, as these systems see them.
type Me<'w, 's> = Query<'w, 's, (Entity, &'static Body, Has<Seated>, Has<Dead>), With<Player>>;

/// A new city: all places are looked up in it.
fn open(town: Res<Town>, mut places: ResMut<Places>, mut built: ResMut<Built>) {
    if !town.is_changed() && !places.live.is_empty() {
        return;
    }
    let ground = |p: Vec2| town.solids.ground(p, 1.0, 0.0);
    let sets = shapes::sets(&ground);
    let live = places::venues().into_iter().map(|venue| Live {
        ground: venue.spots.iter().map(|s| ground(s.at)).collect(),
        gate: ground(venue.gate),
        marks: std::iter::once(&venue.id).chain(venue.stalls).map(|id| format!("{OWNER}/{id}")).collect(),
        set: venue.set.and_then(|key| sets.iter().position(|s| s.key == key)).map(|i| (i, sets[i].middle(), sets[i].reach())),
        waits: 0.0,
        slots: (0..venue.spots.len()).collect(),
        venue,
        marked: false,
        due: false,
        open: false,
        near: false,
        far: f32::MAX,
        grant: 0,
        fresh: 0.0,
        sudden: false,
        scared: 0.0,
        next: 0.0,
        visits: 0,
        here: 0,
        playing: false,
        called: f64::MIN,
        music: None,
    });
    *places = Places { live: live.collect(), foot: ground(wheel::FOOT), looked: f64::MIN, leapt: f64::MIN, ..default() };
    let up = sets.iter().map(|s| s.always).collect();
    *built = Built { sets, up };
}

/// A loaded game: all start again.
fn restart(mut restored: MessageReader<Restored>, mut commands: Commands, mut places: ResMut<Places>, guests: Query<Entity, With<Guest>>) {
    if restored.read().count() == 0 {
        return;
    }
    guests.iter().for_each(|e| commands.entity(e).try_despawn());
    places.hour = None;
    places.looked = f64::MIN;
    places.callers.clear();
    for l in &mut places.live {
        (l.near, l.scared) = (false, 0.0);
        (l.next, l.called, l.waits) = (0.0, f64::MIN, 0.0);
    }
}

/// What the look round writes.
#[derive(SystemParam)]
struct Signs<'w> {
    built: ResMut<'w, Built>,
    lamps: ResMut<'w, Lamps>,
    stalls: ResMut<'w, Stalls>,
    blips: ResMut<'w, Blips>,
    news: MessageWriter<'w, News>,
    notices: MessageWriter<'w, Notice>,
}

/// Twice a second: which places are open, near, set up, lit and on the map, and how many people each may have.
fn tend(
    mut commands: Commands,
    (town, clock, weather, view, plenty): (Res<Town>, Res<Clock>, Res<Weather>, Res<View>, Option<Res<Plenty>>),
    beach: Option<Res<BeachSeason>>,
    mut places: ResMut<Places>,
    mut signs: Signs,
    me: Me,
    guests: Query<&Guest>,
    cars: Query<&Body, With<Vehicle>>,
) {
    let now = clock.seconds;
    if now - places.looked < 0.5 && now >= places.looked {
        return;
    }
    let Ok((_, body, ..)) = me.single() else { return };
    let places = &mut *places;
    let first = places.hour.is_none();
    let leap = places.hour.map_or(0.0, |h| (clock.hour - h).rem_euclid(24.0));
    // Almost a day on is a clock that was put back a little.
    let jumped = (0.3..23.9).contains(&leap);
    let passed = now - places.looked;
    (places.looked, places.hour) = (now, Some(clock.hour));
    if jumped {
        places.leapt = now;
    }
    places.wet = hours::wet(places.wet, weather.foul());
    let (at, eye) = (flat(body.at), Eye { at: view.eye, forward: view.forward });
    // Faster than anything drives or flies: a cab, a cell, a hospital.
    let carried = !first && places.at.distance(at) > 60.0_f32.max(150.0 * passed as f32);
    places.at = at;
    if carried {
        places.leapt = now;
    }

    places.live.iter_mut().for_each(|l| (l.here, l.playing) = (0, false));
    for g in &guests {
        places.live[g.venue].here += 1;
    }
    // A game goes on while everybody is there: known with the look round, and only asked where somebody is.
    for (i, l) in places.live.iter_mut().enumerate().filter(|(_, l)| l.here > 0 && l.venue.court().is_some()) {
        l.playing = guests.iter().filter(|g| g.venue == i && g.state == State::There).count() == l.venue.spots.len();
    }
    let mut asks = Vec::with_capacity(4);
    let (mut lamps, mut stalls) = (Vec::new(), Vec::new());
    let dark = hours::dark(clock.hour);
    let shore = beach.as_deref().map_or_else(places::Shore::default, |b| b.0);
    for (i, l) in places.live.iter_mut().enumerate() {
        let v = &l.venue;
        l.slots = places::slots(v, clock.day, shore);
        let due = v.when.open(clock.day, clock.hour);
        let dry = v.roof || !places.wet;
        let begins = due && !l.due && !first;
        l.due = due;
        if jumped && leap >= 1.0 {
            l.scared = 0.0;
        }
        l.open = due && dry && now >= l.scared;
        l.far = (at.distance(v.middle) - v.reach).max(0.0);
        let near = l.far < if l.near { FAR } else { NEAR };
        if near && (!l.near || jumped || carried) {
            l.sudden = l.far < 90.0;
            l.fresh = now + if l.sudden { 2.0 } else { 6.0 };
            l.next = 0.0;
        }
        l.near = near;

        if let Some(event) = v.event.filter(|_| begins && dry) {
            signs.news.write(News { station: "low-tide", text: event.news });
            if l.far < 500.0 {
                signs.notices.write(Notice { text: event.name.into(), big: false, answer: false });
            }
        }
        // What only stands here for a while comes and goes unseen, and not before the last guest has left.
        if let Some((set, middle, reach)) = l.set {
            // The parasols and their towels are folded away when the season has no towels.
            let towels = v.set != Some("parasols") || shore.towels >= places::TOWELS_FROM;
            let want = due && (dry || signs.built.up[set]) && towels;
            if want == signs.built.up[set] {
                l.waits = now;
            } else {
                let far = at.distance(flat(middle)) - reach;
                let misses = || eye.misses(&town.solids, middle);
                // Whoever stands in the midst of it all the time must look away once.
                let away = far > 45.0 || l.sudden && now < l.fresh || (far > 2.0 || now - l.waits > 30.0) && misses();
                // Nor does it close round the player or a car.
                let parts = &signs.built.sets[set];
                let shuts = || parts.in_the_way(body.at, 0.5) || cars.iter().any(|c| parts.in_the_way(c.at, 2.6));
                let holds = |here: usize, far: f32| if want { shuts() } else { here > 0 && far <= FAR };
                if (away || first || jumped) && !holds(l.here, l.far) {
                    signs.built.up[set] = want;
                }
            }
        }
        // The parasols are folded away in a cold season, and the walkers still come to the beach then.
        let folded = v.set == Some("parasols") && shore.towels < places::TOWELS_FROM;
        let ready = l.ready(&signs.built.up, folded);
        l.grant = 0;
        if near && ready {
            asks.push((i, l.far, l.slots.len()));
        }

        let sounds = ready && l.far < 140.0;
        match (v.music, l.music) {
            (Some((sound, volume, place)), None) if sounds => {
                let body = Body { at: Vec3::new(place.x, l.gate + 1.2, place.y), ..default() };
                l.music = Some(commands.spawn((body, Music { sound, volume })).id());
            }
            (_, Some(e)) if !sounds => {
                commands.entity(e).try_despawn();
                l.music = None;
            }
            _ => {}
        }
        if near && (v.lit == Lit::Night && dark || v.lit == Lit::Open && ready) {
            let lamp = |b: &places::Bulb| Lamp { at: Vec3::new(b.at.x, l.gate + b.up, b.at.y), reach: b.reach, colour: b.colour };
            lamps.extend(v.bulbs.iter().map(lamp));
        }
        if ready {
            stalls.extend(v.stalls);
        }
        // Loading a game may have cleared the map, so the marks are looked for and not only remembered.
        let shown = ready && l.marks.iter().skip(v.event.is_none() as usize).all(|m| signs.blips.0.contains_key(m));
        if l.marked != ready || ready && !shown {
            l.marked = ready;
            for (k, mark) in l.marks.iter().enumerate() {
                let (place, icon) = match k {
                    0 if v.event.is_none() => continue,
                    0 => (v.middle, BlipIcon::Event),
                    _ => (sells(v.stalls[k - 1]), BlipIcon::Shop),
                };
                if ready {
                    signs.blips.0.insert(mark.clone(), Blip { at: Vec3::new(place.x, l.gate, place.y), icon, far: false });
                } else {
                    signs.blips.0.remove(mark);
                }
            }
        }
    }
    places.most = plenty.as_deref().copied().unwrap_or_default().of(LEVELS);
    for (i, grant) in crowd::shares(&mut asks, places.most) {
        places.live[i].grant = grant;
    }
    signs.lamps.set_if_neq(Lamps(lamps));
    signs.stalls.set_if_neq(Stalls(stalls));
}

/// The beach's walkers, for the play and the log: how many are alive, how many are within 40 m of the eye, and how far the nearest one is
/// that lies ahead of the eye (infinite when none does).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct WalkerCount {
    pub alive: usize,
    pub near: usize,
    pub nearest: f32,
    /// The walker nearest the eye in any direction, and how far off.
    pub closest: Option<Vec3>,
    pub closest_d: f32,
}
impl Default for WalkerCount {
    fn default() -> WalkerCount {
        WalkerCount { alive: 0, near: 0, nearest: f32::INFINITY, closest: None, closest_d: f32::INFINITY }
    }
}

fn count_walkers(places: Res<Places>, view: Res<View>, guests: Query<(&Guest, &Body)>, mut count: ResMut<WalkerCount>) {
    let mut now = WalkerCount::default();
    if let Some(beach) = places.live.iter().position(|l| l.venue.id == "beach") {
        let venue = &places.live[beach].venue;
        let forward = view.forward.normalize_or_zero();
        for (g, body) in &guests {
            if g.venue != beach || !matches!(venue.spots[g.spot].does, places::Does::Jog { .. } | places::Does::Talk) {
                continue;
            }
            now.alive += 1;
            let to = body.at - view.eye;
            let d = to.length();
            if d < 40.0 {
                now.near += 1;
            }
            if d > 0.0 && to.dot(forward) > 0.5 * d {
                now.nearest = now.nearest.min(d);
            }
            if d < now.closest_d {
                (now.closest_d, now.closest) = (d, Some(body.at));
            }
        }
    }
    count.set_if_neq(now);
}

/// The tennis courts about, and who plays there.
fn courts(places: Res<Places>, guests: Query<(Entity, &Guest)>, mut courts: ResMut<Courts>) {
    let near = |l: &&Live| l.near && l.far < 60.0 && l.venue.court().is_some_and(|c| c.game == crate::games::Game::Tennis);
    let open = places.live.iter().enumerate().filter(|(_, l)| near(l)).filter_map(|(id, l)| {
        let court = l.venue.court()?;
        let who = |spot: usize| guests.iter().find(|(_, g)| g.venue == id && g.spot == spot).map(|g| g.0);
        let players = if l.playing { who(0).zip(who(1)).map(|(a, b)| [a, b]) } else { None };
        Some(Open { id, at: Vec3::new(court.at.x, l.gate, court.at.y), yaw: court.yaw, players })
    });
    let open = Courts(open.collect());
    courts.set_if_neq(open);
}

fn sells(id: &str) -> Vec2 {
    places::STALLS.iter().find(|s| s.id == id).map_or(Vec2::ZERO, |s| s.counter)
}

#[derive(SystemParam)]
struct Heard<'w, 's> {
    alarms: MessageReader<'w, 's, Alarm>,
    crimes: MessageReader<'w, 's, Crime>,
    hurt: MessageReader<'w, 's, Hurt>,
    struck: MessageReader<'w, 's, Struck>,
    died: MessageReader<'w, 's, Died>,
}

/// Shots, blows and the police empty a place, a fight drives off those beside it; whoever saw a crime phones.
fn listen(
    (town, clock, wanted): (Res<Town>, Res<Clock>, Res<Wanted>),
    mut heard: Heard,
    mut places: ResMut<Places>,
    me: Me,
    mut guests: Query<(Entity, &Body, &mut Guest)>,
    mut witnessed: MessageWriter<Witnessed>,
    mut stopped: MessageWriter<CallStopped>,
) {
    let now = clock.seconds;
    // Who is gone from where, and from what they run.
    let mut scares: Vec<(usize, Vec2)> = Vec::new();
    for a in heard.alarms.read() {
        let danger = flat(a.at);
        match a.kind {
            AlarmKind::Gunshot | AlarmKind::Blast => {}
            AlarmKind::Fight | AlarmKind::WeaponDrawn | AlarmKind::Body => {
                let reach = a.reach.min(FRIGHT);
                for (who, body, mut g) in &mut guests {
                    if a.by != Some(who) && g.state != State::Fleeing && body.at.distance(a.at) < reach {
                        g.flee(danger, now);
                        let l = &mut places.live[g.venue];
                        l.next = l.next.max(now + SHY);
                    }
                }
                continue;
            }
            _ => continue,
        }
        let reach = a.reach.min(PANIC);
        // A place is empty for a while even if nobody was there to run.
        let at = |l: &Live| l.near && danger.distance(l.venue.middle) < l.venue.reach + reach;
        scares.extend(places.live.iter().enumerate().filter(|(_, l)| at(l)).map(|(i, _)| (i, danger)));
    }
    let mut hit = |who: Entity, guests: &Query<(Entity, &Body, &mut Guest)>| {
        if let Some(i) = places.callers.iter().position(|c| c.0 == who) {
            places.callers.swap_remove(i);
            stopped.write(CallStopped { who });
        }
        guests.get(who).ok().map(|(_, body, g)| (g.venue, flat(body.at)))
    };
    for h in heard.hurt.read() {
        scares.extend(hit(h.who, &guests));
    }
    for s in heard.struck.read() {
        scares.extend(hit(s.who, &guests));
    }
    for d in heard.died.read() {
        scares.extend(hit(d.who, &guests));
    }
    if let Ok((_, body, ..)) = me.single()
        && wanted.stars >= 2
        && wanted.seen
    {
        let at = flat(body.at);
        let close = guests.iter().find(|(_, b, g)| g.state != State::Fleeing && flat(b.at).distance(at) < 25.0);
        scares.extend(close.map(|(_, _, g)| (g.venue, at)));
    }

    for c in heard.crimes.read().filter(|c| serious(c.kind)) {
        let eyes = |b: &Body| b.at + Vec3::Y * 1.6;
        let sees = |b: &Body| {
            let to = c.at + Vec3::Y - eyes(b);
            let long = to.length().max(0.01);
            long < 35.0 && town.solids.sweep(eyes(b), to / long, long, 0.0) > long - 0.5
        };
        let calm = |g: &Guest| g.state != State::Fleeing && now - places.live[g.venue].called > 20.0;
        let saw = guests.iter().find(|(e, b, g)| Some(*e) != c.victim && *e != c.by && calm(g) && sees(b));
        if let Some((who, _, g)) = saw {
            witnessed.write(Witnessed { who, crime: *c, calls_in_seconds: 7.0 });
            places.live[g.venue].called = now;
            places.callers.push((who, now + 7.0));
        }
    }
    places.callers.retain(|c| c.1 > now);

    for (i, danger) in scares {
        let l = &mut places.live[i];
        (l.scared, l.open, l.grant) = (now + CALM, false, 0);
        for (_, body, mut g) in guests.iter_mut().filter(|g| g.2.venue == i) {
            // Those at the far end of a long beach hear it a little later than those beside it.
            g.flee(danger, now + (flat(body.at).distance(danger) / 90.0) as f64);
        }
    }
}

/// What people call the police for.
fn serious(kind: CrimeKind) -> bool {
    use CrimeKind::*;
    matches!(kind, CarJacking | Assault | Murder | OfficerHurt | OfficerKilled | ShotFired | HitAndRun | Robbery)
}

/// Somebody from the street who could join in.
type Passer = (Entity, &'static Body, &'static Person, &'static Owner, &'static Act);
type Free = (Without<Guest>, Without<Seated>, Without<Dead>, Without<Player>);

/// Brings the people: at once where nobody looks, else on foot from the gate, or out of those who walk by.
fn fill(
    mut commands: Commands,
    (town, clock, view, wheel): (Res<Town>, Res<Clock>, Res<View>, Res<ride::Wheel>),
    beach: Option<Res<BeachSeason>>,
    mut places: ResMut<Places>,
    me: Me,
    guests: Query<&Guest>,
    passers: Query<Passer, Free>,
    turf: Option<Res<Turf>>,
    mut make: MessageWriter<MakePerson>,
    mut release: MessageWriter<Release>,
) {
    if places.live.iter().all(|l| l.grant == 0) {
        return;
    }
    let Ok((_, body, ..)) = me.single() else { return };
    let (now, at) = (clock.seconds, body.at);
    let eye = Eye { at: view.eye, forward: view.forward };
    let mut total = guests.iter().count();
    // One and the same passer-by is not asked twice.
    let mut asked = false;
    let (foot, most) = (places.foot, places.most.0);
    let shore = beach.as_deref().map_or_else(places::Shore::default, |b| b.0);
    let mut made = 0;
    for i in 0..places.live.len() {
        let l = &mut places.live[i];
        if l.grant == 0 || now < l.next {
            continue;
        }
        let fresh = now < l.fresh;
        let mut came = false;
        for k in 0..l.grant.min(l.slots.len()) {
            let s = l.slots[k];
            if total >= most || made >= 3 || came && !fresh {
                break;
            }
            if guests.iter().any(|g| g.venue == i && g.spot == s && matches!(g.state, State::Coming | State::There)) {
                continue;
            }
            let spot = l.venue.spots[s];
            let place = l.spot(s, wheel.angle, foot);
            if !Turf::fills(turf.as_deref(), place) {
                continue;
            }
            let unseen = |p: Vec3| p.distance(at) > 6.0 && eye.misses(&town.solids, p);
            let far = place.distance(at) > 2.0;
            let seed = hash(&[clock.day as u64, i as u64, s as u64, l.visits]) as u32;
            let gate = l.gate();
            let (from, state) = if (fresh || spot.stays) && (unseen(place) || fresh && l.sudden && far) {
                (place, State::There)
            } else if spot.stays {
                continue;
            } else if l.venue.town
                && spot.wear == Wear::Own
                && !asked
                && let Some(who) = passer(&passers, l.venue.middle, l.venue.reach + 25.0, flat(at))
            {
                release.write(Release { entity: who, to: OWNER });
                commands.entity(who).try_insert(Guest::new(i, s, seed, State::Coming, now, true));
                (total, made, came, asked) = (total + 1, made + 1, true, true);
                continue;
            } else if unseen(gate) {
                (gate, State::Coming)
            } else if place.distance(at) > 30.0 && unseen(place) {
                (place, State::There)
            } else {
                continue;
            };
            let mut e = commands.spawn(Guest::new(i, s, seed, state, now, false));
            match places::dressed(&l.venue, &spot, shore) {
                Wear::Own => {}
                // Whoever starts out as a runner keeps the light clothes.
                Wear::Light => {
                    e.insert(Pastime::Jog);
                }
                Wear::Work(top, legs, cap) => {
                    // A runner in cold clothes still runs.
                    if matches!(spot.does, Does::Jog { .. }) {
                        e.insert(Pastime::Jog);
                    }
                    e.insert(Outfit(top, legs, cap));
                }
            }
            if matches!(spot.does, Does::Swim | Does::Wade { .. }) {
                e.insert(Bathes);
            }
            make.write(MakePerson { entity: e.id(), owner: OWNER, role: Role::Civilian, seed, at: from, yaw: spot.yaw });
            l.visits += 1;
            (total, made, came) = (total + 1, made + 1, true);
        }
        // One after another, and no search in every frame when nobody can come.
        if !fresh {
            l.next = now + if came { 1.5 + 2.5 * hours::share(&[i as u64, l.visits]) as f64 } else { 0.5 };
        } else if made == 0 {
            l.next = now + 0.2;
        }
    }
}

/// The nearest calm passer-by round a place, but nobody right in front of the player.
fn passer(passers: &Query<Passer, Free>, middle: Vec2, reach: f32, me: Vec2) -> Option<Entity> {
    let fits = |(_, b, p, o, a): &(Entity, &Body, &Person, &Owner, &Act)| {
        let at = flat(b.at);
        o.0 == PEOPLE && p.role == Role::Civilian && **a == Act::Move && at.distance(middle) < reach && at.distance(me) > 7.0
    };
    let calm = passers.iter().filter(|p| fits(p) && flat(p.1.velocity).length() < 2.0);
    calm.min_by(|a, b| flat(a.1.at).distance_squared(middle).total_cmp(&flat(b.1.at).distance_squared(middle))).map(|p| p.0)
}

/// Asked what goes on, people tell what is on today.
fn chat(
    (clock, held, pressed): (Res<Clock>, Res<Held>, Res<Pressed>),
    places: Res<Places>,
    me: Me,
    guests: Query<(&Body, &Guest)>,
    mut prompt: ResMut<Prompt>,
    mut said: Local<(usize, f64)>,
    mut say: MessageWriter<Say>,
) {
    let Ok((_, body, false, false)) = me.single() else { return };
    // Whatever else can be done here goes first.
    if pressed.focus != Focus::Game || held.aiming || !prompt.text.is_empty() || clock.seconds < said.1 {
        return;
    }
    let ear = |(b, g): &(&Body, &Guest)| {
        g.state == State::There && b.at.distance(body.at) < 1.7 && places.live[g.venue].venue.spots[g.spot].does.listens()
    };
    let Some((_, g)) = guests.iter().find(ear) else { return };
    prompt.offer(RANK_CHAT, "E  ASK WHAT IS ON");
    if pressed.now(Action::Interact) {
        let l = &places.live[g.venue];
        let who = match (l.venue.id, l.venue.spots[g.spot].does) {
            ("club", Does::Guard) => "Doorman",
            ("beach", Does::Guard) => "Lifeguard",
            (_, Does::Paint) => "Painter",
            (_, Does::Guitar) => "Musician",
            ("market", Does::Stand) if g.spot < places::MARKET.len() => "Stallholder",
            ("building site" | "dock" | "garden" | "sweepers" | "plaza-sweepers" | "deliveries" | "bakers", _) => "Worker",
            _ => "Passer-by",
        };
        let venues: Vec<Venue> = places.live.iter().map(|l| l.venue.clone()).collect();
        let text = places::what_is_on(&venues, clock.day, clock.hour, said.0);
        say.write(Say { who: who.into(), text, seconds: 4.5, kind: Spoken::Street });
        *said = (said.0 + 1, clock.seconds + 1.0);
    }
}
