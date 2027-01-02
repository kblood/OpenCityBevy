//! How many people are about, and where they appear and vanish: never where the player can see it.

use std::collections::BTreeSet;

use crate::{
    crowd::Crowd,
    mind::{Deed, Doing, Entry, Id, Luck, Mind, Scene, WET},
    streets::{Streets, WIDEST, in_solid, yaw_of},
    temper::{Sort, is_night, jogging, out_walking, playtime, seen},
    trouble::Trouble,
};
pub(crate) use far::OUT;
pub use far::SEEN;
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use oc_contract::{spread, watchers};

mod far;

/// People round the player on a dry noon downtown, as far as [`GONE`]. Beyond that there are fewer.
pub const FULL: f32 = 110.0;
/// The same for the low, the middle and the high quality.
pub const LEVELS: [f32; 3] = [60.0, FULL, 150.0];
/// The most people in the street at Low, residents and strangers together: where the Low setting was measured.
pub const LOW_CEILING: usize = 92;

/// A resident who has gone in at their own door and cannot be seen from the street takes no place in it: they are at home.
pub fn takes_no_place(gone_in: bool, unseen: bool) -> bool {
    gone_in && unseen
}

/// How many more strangers the street can take: up to `want`, and never past `cap` with the ones counted already.
pub fn shortfall(want: usize, cap: usize, counted: usize) -> usize {
    want.min(cap).saturating_sub(counted)
}

/// The diagnostic switch (OC_DOORS) read once per call: off by default.
fn dbg_leave() -> bool {
    std::env::var_os("OC_DOORS").is_some()
}

/// The near ring: people appear this far off. Whoever is no farther than [`GONE`] counts as near.
const RING: (f32, f32) = (30.0, 95.0);
pub(crate) const GONE: f32 = 110.0;
/// Nobody goes so near a friend, whatever stands between: their camera looks over and round what their body cannot.
const BY_A_FRIEND: f32 = 90.0;
/// After a jump across the city there is no time to walk in from afar.
const FILL: f32 = 12.0;
const BODIES: usize = 8;
/// A body goes after so many seconds, when nobody looks. An ambulance may need over two minutes to it.
const LAIN: f64 = 180.0;
/// Nobody appears this near to trouble, and with some this near to the player only half as many people are about.
const SHY: f32 = 15.0;
const UNEASY: f32 = 25.0;
/// Seconds until an empty street is full again.
const RETURN: f32 = 60.0;
/// Seconds until the next musician comes.
const BREAK: f64 = 60.0;

/// The camera.
#[derive(Clone, Copy, Debug, Default)]
pub struct Eye {
    pub at: Vec3,
    pub forward: Vec3,
}
impl Eye {
    /// Behind the camera, behind something solid, or too far off to tell.
    pub fn misses(&self, solids: &World, p: Vec2, y: f32) -> bool {
        let to = Vec3::new(p.x, y, p.y) - self.at;
        let flat = Vec2::new(to.x, to.z);
        if flat.length() > SEEN {
            return true;
        }
        let ahead = Vec2::new(self.forward.x, self.forward.z).normalize_or_zero();
        if flat.length() > 4.0 && flat.normalize().dot(ahead) < 0.4 {
            return true;
        }
        [0.9, 1.7].into_iter().all(|height| {
            let to = to + Vec3::Y * height;
            let length = to.length().max(0.01);
            solids.sweep(self.at, to / length, length, 0.0) < length - 0.4
        })
    }
}

impl Eye {
    /// In the view, nearer than [`FACES`] metres: the cone of the camera, whatever stands in the way. The sweep of [`Eye::misses`]
    /// cannot tell a glass front from a wall, so a glass door's inside would be counted as hidden: this is the check for glass.
    pub fn faces(&self, p: Vec2) -> bool {
        let to = Vec2::new(p.x, p.y) - Vec2::new(self.at.x, self.at.z);
        let ahead = Vec2::new(self.forward.x, self.forward.z).normalize_or_zero();
        to.length() < FACES && to.length() > 0.01 && to.normalize().dot(ahead) >= 0.4
    }
}

/// How far the camera's view of a glass door's inside reaches, metres: beyond it a leaver is born out of sight in any case.
pub const FACES: f32 = 45.0;

pub fn wanted(streets: &Streets, at: Vec2, hour: f32, rain: f32) -> usize {
    (FULL * streets.busy(at) * out_walking(hour, rain)).round() as usize
}
/// Out to rob somebody.
pub fn criminals(hour: f32, crowd: usize) -> usize {
    if crowd < 20 {
        0
    } else if is_night(hour) {
        3
    } else {
        2
    }
}

/// Somebody on their way somewhere in the city's day, as the host's [`Feed`] names them.
#[derive(Clone, Debug)]
pub struct Visitor {
    /// Their number among the city's people: the same number is the same person all day.
    pub number: u32,
    /// How they look.
    pub seed: u32,
    /// Where they are now, on the pavement.
    pub at: Vec2,
    /// The pavement links they walk, the first one where they start; the last one ends at their door's pavement.
    pub route: Vec<u32>,
    /// The door they go in at: the point outside it and the point inside. None at a house without a door in the city.
    pub door: Option<(Vec2, Vec2)>,
    /// The corner their way over the yard turns at, between the pavement and the point outside the door. Empty for a straight way.
    pub yard: Vec<Vec2>,
    /// Their door is glass (a lobby or a flat's): a leaver is not born where the player can see them (see [`Eye::faces`]).
    pub glass: bool,
    /// They come out of their door now: they start inside, and walk out first.
    pub leaving: bool,
}

/// How long a visitor stands at a door in sight before they walk on instead.
const DONE_WAIT: f64 = 6.0;
/// How long somebody without a door stands at the front of their house.
const DOOR_HOLD: f64 = 1.0;

/// Who is on their way at a time: the host asks with the city's day and the walking residents near the player.
pub trait Feed: Send + Sync {
    fn visitors(&mut self, streets: &Streets, centre: Vec2, day: u32, hour: f32) -> Vec<Visitor>;
    /// Somebody who came out of their own door has been let into the street: offered once, not again today.
    fn came_out(&mut self, _number: u32, _day: u32) {}
    /// Where a frightened visitor goes on from, now: the way to where their day takes them next.
    fn way_on(&mut self, _streets: &Streets, _number: u32, _at: Vec2, _day: u32, _hour: f32) -> Option<Visitor> {
        None
    }
}

/// A visitor in the street, from the moment they are let in until they are out of it.
#[derive(Clone, Debug)]
struct Visit {
    id: Id,
    number: u32,
    /// The last pavement link of their route, and their door.
    last: u32,
    door: Option<(Vec2, Vec2)>,
    /// The corner of their way over the yard, if it turns.
    yard: Vec<Vec2>,
    leaving: bool,
    /// They have come to their door (or to the front of their house).
    arrived: bool,
    frightened: bool,
}

/// Somebody new for the street.
#[derive(Clone, Debug)]
pub struct Birth {
    pub seed: u32,
    pub criminal: bool,
    pub at: Vec2,
    pub y: f32,
    pub yaw: f32,
    pub link: u32,
    pub jogs: bool,
    /// Plays at this stage.
    pub plays: Option<u16>,
    /// The visitor, when this is somebody let in from their day.
    pub visit: Option<Visitor>,
}

/// Counts per game hour, for the diagnostic log (OC_CHAIN): what was wanted, offered, refused and made, hour by hour.
#[derive(Default)]
pub struct Tally {
    hour: Option<i64>,
    counts: std::collections::BTreeMap<&'static str, usize>,
}

impl Tally {
    pub fn add(&mut self, key: &'static str, n: usize) {
        if n > 0 {
            *self.counts.entry(key).or_default() += n;
        }
    }

    /// The hour now. In a new hour, the one before is given back with its counts, and the counts start again.
    pub fn turn(&mut self, hour: f32) -> Option<(i64, String)> {
        let now = hour.rem_euclid(24.0).floor() as i64;
        if self.hour == Some(now) {
            return None;
        }
        let before = self.hour.replace(now);
        let counts = std::mem::take(&mut self.counts);
        before.map(|h| (h, counts.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")))
    }
}

pub struct Population {
    /// How many are about where and when it is fullest: one of [`LEVELS`].
    pub full: f32,
    /// Where the other players are, when friends play together. Alone none.
    pub friends: Vec<Vec3>,
    /// Those of them whose surroundings overlap with ours, which makes one group. Alone or apart none.
    pub mates: Vec<Vec3>,
    /// Which way the cameras of the mates look.
    pub looks: Vec<f32>,
    /// Another of the group is its master: nobody is made here, and nobody goes for being one too many.
    pub follows: bool,
    /// Passers-by near the group whom other machines keep. They are part of the crowd all the same.
    pub theirs: Vec<Vec2>,
    /// Who was taken away within [`GONE`] of a friend, and why: for the log.
    pub told: Vec<String>,
    luck: Luck,
    next: f64,
    /// Fill the street at once until then.
    fill: f64,
    last: Option<Vec2>,
    /// Pavements within the ring, and where the player was when they were listed.
    around: Vec<u32>,
    /// The same for the far band.
    afar: Vec<u32>,
    /// The ring that newcomers are placed in.
    band: (f32, f32),
    listed: Option<Vec2>,
    /// The share of the usual people that are about: it falls at once with trouble, and rises slowly when that is over.
    share: f32,
    shared: f64,
    music_at: f64,
    /// Who is on their way somewhere, when the host has the city's day.
    feed: Option<Box<dyn Feed>>,
    /// The city's day, as the host gives it each frame.
    pub day: u32,
    /// Visitors in the street.
    visiting: Vec<Visit>,
    /// Residents who died in the street: they do not come back.
    dead: BTreeSet<u32>,
    /// The diagnostic counts of each hour (OC_CHAIN).
    pub tally: Tally,
}

/// How far inside their door a resident coming out is born, metres: out of sight behind the glass, and no farther than 1 m from the
/// door line, so that the first sight of them is at the door.
const LEAVE_DEEP: f32 = 0.8;
/// Residents who come out of their door this near the player are what the player can notice.
const NEAR: f32 = 60.0;
/// Might a mate's camera see somebody appear or go there?
fn mate_sees(mates: &[Vec3], looks: &[f32], solids: &World, at: Vec2, y: f32) -> bool {
    let head = Vec3::new(at.x, y + 1.4, at.y);
    watchers(mates, looks, at).any(|eye| solids.is_clear(eye, head, |_| false))
}

impl Population {
    pub fn new(seed: u64) -> Population {
        Population {
            full: FULL,
            friends: Vec::new(),
            mates: Vec::new(),
            looks: Vec::new(),
            follows: false,
            theirs: Vec::new(),
            told: Vec::new(),
            luck: Luck(seed),
            next: 0.0,
            fill: 0.0,
            last: None,
            around: Vec::new(),
            afar: Vec::new(),
            band: RING,
            listed: None,
            share: 1.0,
            shared: 0.0,
            music_at: 0.0,
            feed: None,
            day: 0,
            visiting: Vec::new(),
            dead: BTreeSet::new(),
            tally: Tally::default(),
        }
    }

    pub fn set_feed(&mut self, feed: Box<dyn Feed>) {
        self.feed = Some(feed);
    }

    /// The residents who died here, for the save.
    pub fn dead(&self) -> Vec<u32> {
        self.dead.iter().copied().collect()
    }

    pub fn restore_dead(&mut self, dead: impl IntoIterator<Item = u32>) {
        self.dead = dead.into_iter().collect();
    }

    /// A visitor's mind is in the street: it walks their route, and goes in at their door.
    pub fn arrived(&mut self, id: Id, v: &Visitor) {
        let leaving = v.leaving;
        self.visiting.push(Visit {
            id,
            number: v.number,
            last: v.route.last().copied().unwrap_or_default(),
            door: v.door,
            yard: v.yard.clone(),
            leaving,
            arrived: leaving,
            frightened: false,
        });
    }

    /// The visitors who may come into the street now: nobody dead, nobody already here.
    fn visitors(&mut self, streets: &Streets, centre: Vec2, hour: f32) -> Vec<Visitor> {
        let Some(feed) = self.feed.as_mut() else { return Vec::new() };
        // The master asks round every player of its group, not only its own place: a door by a mate is the master's to open.
        let mut out: Vec<Visitor> = Vec::new();
        for at in std::iter::once(centre).chain(self.mates.iter().map(|m| Vec2::new(m.x, m.z))) {
            for v in feed.visitors(streets, at, self.day, hour) {
                if !out.iter().any(|o| o.number == v.number) {
                    out.push(v);
                }
            }
        }
        self.tally.add("feed_given", out.len());
        out.retain(|v| !v.route.is_empty() && !self.dead.contains(&v.number) && !self.visiting.iter().any(|x| x.number == v.number));
        out
    }

    /// Metres from `at` to the nearest of the group: the own player at `me`, or a mate.
    fn away(&self, me: Vec2, at: Vec2) -> f32 {
        self.mates.iter().fold(me.distance(at), |d, m| d.min(Vec2::new(m.x, m.z).distance(at)))
    }

    /// Takes the far ones out (as [`Deed::Leaves`]) and names newcomers. The host makes them and adds their minds.
    pub fn step(&mut self, crowd: &mut Crowd, s: &Scene, streets: &Streets, eye: &Eye) -> Vec<Birth> {
        let centre = s.player.at;
        let dbg = std::env::var_os("OC_DOORS").is_some();
        if std::env::var_os("OC_CHAIN").is_some()
            && let Some((h, counts)) = self.tally.turn(s.hour)
        {
            let near = |r: f32| crowd.minds.iter().filter(|m| !m.criminal && !m.dead() && self.away(s.player.at, m.at) <= r).count();
            eprintln!("CHAIN step hour {h} near60 {} near120 {} {counts}", near(60.0), near(120.0));
        }
        if self.last.is_none_or(|last| last.distance(centre) > 50.0) {
            (self.fill, self.next, self.music_at) = (s.now + 1.5, s.now, s.now);
        }
        self.last = Some(centre);
        // Diagnostic log (OC_DOORS, off by default): every use of a home's front door, in or out, with the hour and the player's distance.
        if std::env::var_os("OC_DOORS").is_some() {
            for (door, seed) in self.arrive(crowd, streets, s.now) {
                eprintln!(
                    "DOOR in {:.2} {:.2} hour {:.2} player {:.1} seed {seed} now {:.1}",
                    door.x,
                    door.y,
                    s.hour,
                    centre.distance(door),
                    s.now
                );
            }
        } else {
            self.arrive(crowd, streets, s.now);
        }
        if s.now < self.next {
            return Vec::new();
        }
        let filling = s.now < self.fill;
        self.next = s.now + if filling { 0.05 } else { 0.5 };
        self.list(streets, centre);
        let target = self.open(streets, centre, &crowd.trouble);
        let risen = self.share + (s.now - self.shared) as f32 / RETURN;
        (self.share, self.shared) = (if filling { target } else { target.min(risen) }, s.now);
        let usual = wanted(streets, centre, s.hour, s.rain) as f32 * self.share * spread(centre, &self.mates, RING.1);
        let want = (usual * self.full / FULL).round() as usize;
        self.leave(crowd, s, streets, eye, want);

        // Who is far off, or was left beside a friend, does not fill this street.
        let here = |at: Vec2| self.away(centre, at) <= GONE;
        let alive = |criminal: bool| crowd.minds.iter().filter(|m| m.criminal == criminal && !m.dead() && here(m.at)).count();
        // A resident who has gone in at their own door and is out of sight is at home behind their walls: they take no place
        // in the street. Outside, they count like anybody else. Only this cut is made, no stranger is added or taken away for it.
        let at_home = |m: &Mind| {
            let gone_in = self.visiting.iter().any(|v| v.id == m.id && !v.leaving && m.entry.as_ref().is_some_and(|e| e.done.is_some()));
            takes_no_place(gone_in, eye.misses(s.solids, m.at, m.y))
        };
        let walkers = crowd.minds.iter().filter(|m| !m.criminal && !m.dead() && here(m.at) && !at_home(m)).count()
            + self.theirs.iter().filter(|&&p| here(p)).count();
        let robbers = alive(true);
        let beyond = self.beyond(crowd, centre, &at_home);
        if self.follows {
            return Vec::new();
        }
        let mut births: Vec<Birth> = self.musician(crowd, s, streets, eye, filling).into_iter().collect();
        // Residents on their way come first; strangers only fill what is still missing. Residents have their own
        // allowance: a crowd already at its cap must not keep a resident from their own door.
        // Who holds the allowance: the residents walking within `NEAR` of the player. Those far off, or stood at a door out of
        // sight, do not take a place from the ones the player can see coming.
        let visiting_near = self.visiting.iter().filter(|v| crowd.get(v.id).is_some_and(|m| m.at.distance(centre) <= NEAR)).count();
        let homes = (want / 4).max(2).saturating_sub(visiting_near);
        let mut offered = self.visitors(streets, centre, s.hour);
        // The nearest doors first: the ones the player can see.
        offered.sort_by(|a, b| a.at.distance_squared(centre).total_cmp(&b.at.distance_squared(centre)));
        for mut v in offered {
            self.tally.add(
                match (v.leaving, v.door.is_some()) {
                    (true, _) => "offered_out",
                    (false, true) => "offered_in",
                    (false, false) => "offered_walk",
                },
                1,
            );
            // Somebody coming out of their door is born a little way inside it, where the glass does not show them: they walk out in sight.
            if let (true, Some((out, inside))) = (v.leaving, v.door) {
                v.at = inside + (inside - out).normalize_or_zero() * LEAVE_DEEP;
            }
            // Somebody coming out of their own door is not held back by the allowance for those walking in: they are few, and the player sees them.
            if !v.leaving && births.iter().filter(|b| b.visit.is_some()).count() >= homes {
                self.tally.add("refused_cap", 1);
                if dbg && v.door.is_some() {
                    eprintln!(
                        "OFFER in seed {} reason 1 hour {:.2} player {:.1} homes {homes} near {visiting_near}",
                        v.seed,
                        s.hour,
                        v.at.distance(centre)
                    );
                }
                continue;
            }
            let y = s.solids.ground(v.at, 1.0, 0.0);
            let crowded = |p: Vec2| p.distance_squared(v.at) < 2.4 * 2.4;
            // Somebody coming out of their door is born inside it, out of sight: only a body right at that spot stops them. A person
            // standing at the door (a shopkeeper, say) must not stop every departure from it, so the others are not counted for them.
            let crowd_here = if v.leaving {
                let close = |p: Vec2| p.distance_squared(v.at) < 1.0;
                crowd.minds.iter().any(|m| close(m.at)) || births.iter().any(|b| close(b.at))
            } else {
                crowd.minds.iter().any(|m| crowded(m.at)) || s.others.iter().any(|o| crowded(o.at)) || births.iter().any(|b| crowded(b.at))
            };
            let trouble_here = crowd.trouble.around(v.at, SHY).is_some();
            let solid_here = in_solid(s.solids, v.at, y);
            // Nobody sees a resident come into being: they appear out of sight, as the rest do.
            let reason = if crowd_here {
                2
            } else if trouble_here {
                3
            } else if solid_here {
                4
            } else if !eye.misses(s.solids, v.at, y) || (v.leaving && v.glass && eye.faces(v.at)) {
                5
            } else {
                0
            };
            if dbg && v.door.is_some() {
                eprintln!(
                    "OFFER {} seed {} reason {} hour {:.2} player {:.1}",
                    if v.leaving { "out" } else { "in" },
                    v.seed,
                    reason,
                    s.hour,
                    v.at.distance(centre)
                );
            }
            self.tally.add(
                match reason {
                    2 => "refused_crowd",
                    3 => "refused_trouble",
                    4 => "refused_solid",
                    5 => "refused_sight",
                    _ => "",
                },
                1,
            );
            if reason == 0 {
                self.tally.add(if v.leaving { "made_out" } else { "made_in" }, 1);
                let yaw = yaw_of(streets.link(v.route[0]).way);
                let (leaving, number, seed) = (v.leaving, v.number, v.seed);
                let door_out = v.door.map(|d| d.0).unwrap_or(v.at);
                let v_at = v.at;
                let lk = streets.link(v.route[0]);
                let lnk = (lk.a.x, lk.a.y, lk.b.x, lk.b.y);
                births.push(Birth {
                    seed: v.seed,
                    criminal: false,
                    at: v.at,
                    y,
                    yaw,
                    link: v.route[0],
                    jogs: false,
                    plays: None,
                    visit: Some(v),
                });
                if !leaving && dbg {
                    eprintln!(
                        "BORN in seed {seed} now {:.1} hour {:.2} door {:.2} {:.2} at {:.2} {:.2} player {:.1} pl {:.2} {:.2} lnk {:.2} {:.2} {:.2} {:.2}",
                        s.now,
                        s.hour,
                        door_out.x,
                        door_out.y,
                        v_at.x,
                        v_at.y,
                        centre.distance(v_at),
                        centre.x,
                        centre.y,
                        lnk.0,
                        lnk.1,
                        lnk.2,
                        lnk.3
                    );
                }
                if leaving && dbg {
                    eprintln!(
                        "DOOR out {:.2} {:.2} hour {:.2} player {:.1} seed {}",
                        door_out.x,
                        door_out.y,
                        s.hour,
                        centre.distance(door_out),
                        seed
                    );
                }
                if let (true, Some(feed)) = (leaving, self.feed.as_mut()) {
                    feed.came_out(number, self.day);
                }
            }
        }
        // At Low the whole crowd, residents and strangers together, is held to the ceiling measured there.
        let cap = if self.full <= LEVELS[0] { LOW_CEILING } else { usize::MAX };
        let counted = walkers + births.iter().filter(|b| b.visit.is_some()).count();
        let short = shortfall(want, cap, counted).min(if filling { 14 } else { 4 });
        let rogue = robbers < criminals(s.hour, usual.round() as usize);
        for i in 0..short + usize::from(rogue) {
            if let Some(b) = self.place(crowd, s, streets, eye, filling, &births) {
                let criminal = i >= short;
                births.push(Birth { criminal, jogs: b.jogs && !criminal, ..b });
            }
        }
        self.fill_afar((far::wanted(want), beyond), (crowd, s, streets, eye), filling, &mut births);
        births
    }

    /// Visitors who have reached the pavement of their door are given the walk in: every step, so that nobody who passes it between
    /// the slower looks at the street is missed.
    fn arrive(&mut self, crowd: &mut Crowd, streets: &Streets, now: f64) -> Vec<(Vec2, u32)> {
        let mut doors = Vec::new();
        for v in self.visiting.iter_mut().filter(|v| !v.arrived) {
            let Some(m) = crowd.get_mut(v.id) else { continue };
            let end = streets.link(v.last).b;
            if m.link == v.last && m.at.distance(end) < 3.0 {
                let (points, hold) = match v.door {
                    // Over the yard by the way they came, to the door; inside it, if the door is not the house's own wall.
                    Some((out, inside)) => {
                        let mut points = v.yard.clone();
                        points.push(out);
                        if inside != out {
                            points.push(inside);
                        }
                        (points, 0.0)
                    }
                    None => (vec![end], DOOR_HOLD),
                };
                m.entry = Some(Entry::new(points, hold, now));
                v.arrived = true;
                doors.extend(v.door.map(|d| (d.0, m.seed)));
            }
        }
        doors
    }

    /// How many walk in the far band: farther than [`GONE`] and no farther than [`OUT`], and not at home behind their walls.
    fn beyond(&self, crowd: &Crowd, centre: Vec2, at_home: &dyn Fn(&Mind) -> bool) -> usize {
        let there = |at: Vec2| (GONE..=OUT).contains(&self.away(centre, at));
        let mine = crowd.minds.iter().filter(|m| !m.criminal && !m.dead() && there(m.at) && !at_home(m)).count();
        mine + self.theirs.iter().filter(|&&p| there(p)).count()
    }

    fn leave(&mut self, crowd: &mut Crowd, s: &Scene, streets: &Streets, eye: &Eye, want: usize) {
        let mut gone: Vec<Id> = Vec::new();
        let mut sites: Vec<(Id, &'static str)> = Vec::new();
        // A friend has no camera here: they see whoever is near them with nothing in between.
        let friends = &self.friends;
        // A mate's camera sees round and past what their body cannot: near them nobody goes at all.
        let mates = &self.mates;
        let looks = &self.looks;
        let beside_a_mate = |m: &Mind| mates.iter().any(|f| Vec2::new(f.x, f.z).distance(m.at) < GONE);
        let watched = |m: &Mind| {
            let head = Vec3::new(m.at.x, m.y + 1.4, m.at.y);
            let near = |f: &&Vec3| Vec2::new(f.x, f.z).distance(m.at) < OUT;
            friends
                .iter()
                .filter(near)
                .any(|f| Vec2::new(f.x, f.z).distance(m.at) < BY_A_FRIEND || s.solids.is_clear(*f + Vec3::Y * 1.6, head, |_| false))
        };
        let watched = |m: &Mind| watched(m) || beside_a_mate(m) || mate_sees(mates, looks, s.solids, m.at, m.y);
        let hidden = |m: &Mind| eye.misses(s.solids, m.at, m.y) && !watched(m);
        // Visitors: the dead stay dead; at their door they go in when nobody sees, and a frightened one goes on from where it is.
        let mut kept = Vec::new();
        for mut v in std::mem::take(&mut self.visiting) {
            let Some(m) = crowd.get(v.id) else { continue };
            if m.dead() {
                self.dead.insert(v.number);
                continue;
            }
            let (at, link, out_of_sight) = (m.at, m.link, hidden(m));
            let (walks, calm) = (m.doing == Doing::Walk, matches!(m.doing, Doing::Walk | Doing::Idle));
            let done = m.entry.as_ref().and_then(|e| e.done);
            if let Some(done) = done {
                if v.leaving {
                    // Out of the house and on their way: the day goes on from here.
                    continue;
                }
                if out_of_sight {
                    gone.push(v.id);
                    sites.push((v.id, concat!("visit:", line!())));
                } else if s.now - done > DONE_WAIT && v.door.is_some() {
                    // Seen standing at a door for too long: they walk on along the pavement instead. Without a door they stay where
                    // they stop, and go only when nobody sees them.
                    let route: std::collections::VecDeque<u32> = streets.escape(streets.link(link).to, at, &crowd.trouble).into();
                    if let Some(m) = crowd.get_mut(v.id) {
                        (m.entry, m.route) = (None, route);
                    }
                    if dbg_leave() {
                        eprintln!("ROLE escape seed {} now {:.1}", crowd.get(v.id).map_or(0, |m| m.seed), s.now);
                    }
                } else {
                    kept.push(v);
                }
                continue;
            }
            if !calm && !v.leaving {
                v.frightened = true;
            }
            // A frightened one goes on from where they stand, to where their day takes them: the door they were making for included.
            if v.frightened && walks {
                let way = self.feed.as_mut().and_then(|f| f.way_on(streets, v.number, at, self.day, s.hour));
                if let Some(way) = way.filter(|w| !w.route.is_empty()) {
                    if let Some(m) = crowd.get_mut(v.id) {
                        (m.link, m.entry) = (way.route[0], None);
                        m.route = way.route[1..].iter().copied().collect();
                    }
                    if dbg_leave() {
                        eprintln!("ROLE on seed {} now {:.1}", crowd.get(v.id).map_or(0, |m| m.seed), s.now);
                    }
                    (v.last, v.door, v.arrived, v.frightened) = (way.route.last().copied().unwrap_or(way.route[0]), way.door, false, false);
                }
            }
            kept.push(v);
        }
        self.visiting = kept;
        let mut dead: Vec<(f64, Id)> = crowd.minds.iter().filter(|m| m.dead()).map(|m| (m.since, m.id)).collect();
        dead.sort_by(|a, b| a.0.total_cmp(&b.0));
        let old = dead.len().saturating_sub(BODIES);
        for (i, (since, id)) in dead.into_iter().enumerate() {
            let m = crowd.get(id).filter(|m| i < old || s.now - since > LAIN || self.away(s.player.at, m.at) > GONE);
            if let Some(m) = m.filter(|m| hidden(m)) {
                gone.push(m.id);
                sites.push((m.id, concat!("dead:", line!())));
            }
        }
        // Two at a time: nobody should turn round and find the street empty.
        let here = |at: Vec2| self.away(s.player.at, at) <= GONE;
        let counted = crowd.minds.iter().filter(|m| !m.dead() && !m.criminal && here(m.at)).count()
            + self.theirs.iter().filter(|&&p| here(p)).count();
        // Only the master says that there are too many.
        let over = |counted: usize, want: usize| if self.follows { 0 } else { counted.saturating_sub(want + want / 10).min(2) };
        let mut surplus = over(counted, want);
        let at_home_here = |m: &Mind| {
            let gone_in = self.visiting.iter().any(|v| v.id == m.id && !v.leaving && m.entry.as_ref().is_some_and(|e| e.done.is_some()));
            takes_no_place(gone_in, eye.misses(s.solids, m.at, m.y))
        };
        let mut far_surplus = over(self.beyond(crowd, s.player.at, &at_home_here), far::wanted(want));
        let mut walking: Vec<&Mind> = crowd.minds.iter().filter(|m| !m.dead()).collect();
        if !friends.is_empty() {
            // The farthest from everybody goes first.
            let away = |m: &Mind| friends.iter().fold(m.at.distance(s.player.at), |d, f| d.min(Vec2::new(f.x, f.z).distance(m.at)));
            walking.sort_by(|a, b| away(b).total_cmp(&away(a)));
        }
        for m in walking {
            let distance = self.away(s.player.at, m.at);
            let pinned = matches!(m.doing, Doing::Call | Doing::HandsUp(_) | Doing::Rob(_) | Doing::Fight(_) | Doing::Down)
                || matches!(m.doing, Doing::Breaks(_) | Doing::GetsIn(_));
            let left = if distance <= GONE { &mut surplus } else { &mut far_surplus };
            // A resident on their way to a door is not a stranger to be thinned out: they stay until they are far off or gone in.
            let on_the_way = self.visiting.iter().any(|v| v.id == m.id);
            let too_many = *left > 0 && !m.criminal && m.plays.is_none() && distance > 40.0 && !on_the_way;
            let go = if pinned {
                distance > OUT * 1.1
            } else if on_the_way {
                // Stuck short of their door for a while: they go once nobody sees them, as the others do.
                distance > OUT || m.stuck >= 8
            } else {
                distance > OUT || m.stuck >= 8 || too_many
            };
            if go && !watched(m) && (distance > OUT * 1.1 || hidden(m)) {
                gone.push(m.id);
                sites.push((m.id, concat!("walk:", line!())));
                *left = left.saturating_sub(1);
            }
        }
        for id in gone {
            if let Some(m) = crowd.get(id) {
                let key = if m.entry.as_ref().is_some_and(|e| e.done.is_some()) {
                    "left_went_in"
                } else if self.away(s.player.at, m.at) > GONE {
                    "left_far"
                } else {
                    "left_other"
                };
                self.tally.add(key, 1);
                let theirs = friends.iter().map(|f| Vec2::new(f.x, f.z).distance(m.at)).fold(f32::MAX, f32::min);
                if theirs <= GONE {
                    let here = m.at.distance(s.player.at);
                    let why = match () {
                        _ if m.dead() => "a body that has lain its time",
                        _ if here > OUT => "too far from this player",
                        _ if m.stuck >= 8 => "stuck",
                        _ => "one too many",
                    };
                    self.told.push(format!("{why}, at {:.0}, {here:.0} m from this player, {theirs:.0} m from a friend", m.at));
                }
            }
            if std::env::var_os("OC_DOORS").is_some()
                && let Some(m) = crowd.get(id)
            {
                {
                    let how = if m.dead() {
                        "dead"
                    } else if m.entry.as_ref().is_some_and(|e| e.done.is_some()) {
                        "went in"
                    } else if m.at.distance(s.player.at) > GONE {
                        "far"
                    } else if m.stuck >= 8 {
                        "stuck"
                    } else {
                        "hidden or thinned"
                    };
                    let site = sites.iter().find(|(i, _)| *i == id).map_or("?", |(_, t)| *t);
                    eprintln!(
                        "END seed {} {} site {} now {:.1} hour {:.2} player {:.1} at {:.2} {:.2} pl {:.2} {:.2} doing {:?}",
                        m.seed,
                        how,
                        site,
                        s.now,
                        s.hour,
                        m.at.distance(s.player.at),
                        m.at.x,
                        m.at.y,
                        s.player.at.x,
                        s.player.at.y,
                        m.doing
                    );
                }
            }
            crowd.remove(id);
            crowd.deeds.push(Deed::Leaves { who: id });
        }
    }

    /// The pavements round `centre`, and round the mates when this machine fills for them.
    fn list(&mut self, streets: &Streets, centre: Vec2) {
        let mates: Vec<Vec2> = self.mates.iter().map(|m| Vec2::new(m.x, m.z)).collect();
        // The sum moves when any one of them does.
        let moved = mates.iter().fold(centre, |sum, &m| sum + m);
        if self.listed.is_some_and(|p| p.distance(moved) <= 12.0) {
            return;
        }
        self.listed = Some(moved);
        let reaches = |l: &crate::streets::Link| {
            let near = |p: Vec2| l.point(l.place(p).0.clamp(0.0, l.length), 0.0).distance(p) < RING.1;
            l.crossing.is_none() && l.length > 1.0 && (near(centre) || mates.iter().any(|&m| near(m)))
        };
        let near = streets.links.iter().enumerate().step_by(2).filter(|(_, l)| reaches(l));
        self.around = near.map(|(i, _)| i as u32).collect();
        // Any pavement that has a part in the far band: looked at loosely, [`Population::place`] asks for the exact distance.
        let far = |l: &crate::streets::Link| {
            let within = |p: Vec2| l.point(l.place(p).0.clamp(0.0, l.length), 0.0).distance(p) < SEEN;
            let beyond = |p: Vec2| [0.0, l.length].into_iter().any(|s| l.point(s, 0.0).distance(p) > GONE);
            l.crossing.is_none() && l.length > 1.0 && (within(centre) && beyond(centre))
        };
        let afar = streets.links.iter().enumerate().step_by(2).filter(|(_, l)| far(l));
        self.afar = afar.map(|(i, _)| i as u32).collect();
    }

    /// The share of those pavements that is out of trouble, and half of it with trouble near.
    fn open(&self, streets: &Streets, centre: Vec2, trouble: &Trouble) -> f32 {
        if trouble.places.is_empty() {
            return 1.0;
        }
        let (mut all, mut open) = (0.0, 0.0);
        for l in self.around.iter().map(|&i| streets.link(i)) {
            all += l.length;
            open += if trouble.around(l.point(l.length * 0.5, 0.0), 0.0).is_none() { l.length } else { 0.0 };
        }
        let uneasy = trouble.around(centre, UNEASY).is_some();
        open / f32::max(all, 1.0) * if uneasy { 0.5 } else { 1.0 }
    }

    /// Somebody with a guitar, for a stage nearby that has nobody.
    fn musician(&mut self, crowd: &Crowd, s: &Scene, streets: &Streets, eye: &Eye, filling: bool) -> Option<Birth> {
        if s.now < self.music_at || s.rain >= WET || !playtime(s.hour) {
            return None;
        }
        let nearest = if filling { FILL } else { RING.0 };
        let empty = |i: usize, at: Vec2| {
            (nearest..RING.1).contains(&at.distance(s.player.at))
                && crowd.trouble.around(at, 20.0).is_none()
                && crowd.minds.iter().all(|m| m.plays != Some(i as u16) && m.at.distance(at) > 1.0)
                && s.others.iter().all(|o| o.at.distance(at) > 1.0)
                && (filling || eye.misses(s.solids, at, s.solids.ground(at, 1.0, 0.0)))
        };
        let (i, stage) = streets.stages.iter().enumerate().find(|(i, stage)| empty(*i, stage.at))?;
        self.music_at = s.now + BREAK;
        let (at, link) = (stage.at, streets.nearest(stage.at)?.0);
        let seed = self.somebody(streets.district(at), s.hour);
        let y = s.solids.ground(at, 1.0, 0.0);
        Some(Birth { seed, criminal: false, at, y, yaw: yaw_of(stage.front), link, jogs: false, plays: Some(i as u16), visit: None })
    }

    /// Somebody of a sort that goes out there at that hour.
    pub fn somebody(&mut self, district: &str, hour: f32) -> u32 {
        let mut seed = 0;
        for _ in 0..8 {
            seed = (self.luck.unit() * 16_777_216.0) as u32;
            if self.luck.unit() < seen(Sort::of(seed), district, hour) {
                break;
            }
        }
        seed
    }

    fn place(&mut self, crowd: &Crowd, s: &Scene, streets: &Streets, eye: &Eye, filling: bool, births: &[Birth]) -> Option<Birth> {
        let centre = s.player.at;
        if self.around.is_empty() {
            return None;
        }
        // Over a group somebody new goes where there are fewest.
        let emptiest = (!self.mates.is_empty() && self.band == RING).then(|| {
            let about = |p: Vec2| {
                let mine = crowd.minds.iter().filter(|m| !m.dead() && !m.criminal).map(|m| m.at);
                let all = mine.chain(self.theirs.iter().copied()).chain(births.iter().map(|b| b.at));
                all.filter(|at| at.distance(p) < RING.1).count()
            };
            let members = std::iter::once(centre).chain(self.mates.iter().map(|m| Vec2::new(m.x, m.z)));
            members.min_by_key(|&p| about(p)).unwrap_or(centre)
        });
        for turn in 0..48 {
            let pick = (self.luck.unit() * self.around.len() as f32) as usize;
            let id = self.around[pick.min(self.around.len() - 1)] ^ u32::from(self.luck.unit() < 0.5);
            let link = streets.link(id);
            // Long pavements hold more people.
            if self.luck.unit() > link.length / 40.0 {
                continue;
            }
            let along = self.luck.between(0.0, link.length);
            let side = self.luck.between(-1.0, 1.0) * link.half_at(along);
            let ring = if filling && self.band == RING { FILL } else { self.band.0 }..=self.band.1;
            // The clear side is worked out for the whole pavement the first time: not for one that is out of the ring anyway.
            let (middle, aside) = (self.away(centre, link.point(along, 0.0)), side.abs().max(WIDEST) + 0.1);
            if middle - aside > *ring.end() || middle + aside < *ring.start() {
                continue;
            }
            let at = link.point(along, streets.clear_side(s.solids, id, along, side));
            // The cheap questions first; the sight lines cost the most.
            let crowded = |p: Vec2| p.distance_squared(at) < 2.4 * 2.4;
            // The later tries go anywhere, should there be no room where the fewest are.
            let elsewhere = turn < 32 && emptiest.is_some_and(|p| p.distance(at) > RING.1);
            if !ring.contains(&self.away(centre, at))
                || elsewhere
                || crowd.minds.iter().any(|m| crowded(m.at))
                || s.others.iter().any(|o| crowded(o.at))
                || births.iter().any(|b| crowded(b.at))
                || crowd.trouble.around(at, SHY).is_some()
                || streets.on_road(at, 0.3)
            {
                continue;
            }
            let y = s.solids.ground(at, 1.0, 0.0);
            // Not even when filling may somebody spring up before a mate, who has not jumped anywhere.
            if in_solid(s.solids, at, y) || !filling && !eye.misses(s.solids, at, y) || mate_sees(&self.mates, &self.looks, s.solids, at, y)
            {
                continue;
            }
            let district = streets.district(at);
            let seed = self.somebody(district, s.hour);
            let jogs = self.luck.unit() < jogging(district, s.hour, s.rain);
            return Some(Birth { seed, criminal: false, at, y, yaw: yaw_of(link.way), link: id, jogs, plays: None, visit: None });
        }
        None
    }
}

/// Cash on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Cash {
    pub at: Vec3,
    pub amount: i64,
    pub until: f64,
    /// The host's handle of what is drawn.
    pub shown: Id,
}
/// How long cash lies, how much of it, and how near one has to come.
const LIES: f64 = 35.0;
const PILES: usize = 20;
const PICK_UP: f32 = 1.0;

#[derive(Default)]
pub struct Piles(pub Vec<Cash>);
impl Piles {
    pub fn drop(&mut self, now: f64, at: Vec3, amount: i64, shown: Id) {
        if amount > 0 {
            self.0.push(Cash { at, amount, until: now + LIES, shown });
        }
    }
    /// Takes away what the player at `feet` picks up, and what has lain too long. Gives the dollars and what to stop drawing.
    pub fn step(&mut self, now: f64, feet: Option<Vec3>) -> (i64, Vec<Id>) {
        let (mut sum, mut gone) = (0, Vec::new());
        let mut spare = self.0.len().saturating_sub(PILES);
        self.0.retain(|c| {
            let taken = feet.is_some_and(|f| f.distance_squared(c.at) < PICK_UP * PICK_UP);
            if taken {
                sum += c.amount;
            }
            let keep = !taken && spare == 0 && now < c.until;
            spare = spare.saturating_sub(1);
            if !keep {
                gone.push(c.shown);
            }
            keep
        });
        (sum, gone)
    }
}

#[cfg(test)]
mod room_tests {
    use super::{shortfall, takes_no_place};

    /// Residents inside their own walls take no place; outside, in sight, they count like anybody.
    #[test]
    fn a_resident_at_home_takes_no_place_and_one_outside_counts() {
        assert!(takes_no_place(true, true), "gone in and unseen: at home");
        assert!(!takes_no_place(true, false), "gone in but seen: still in the street");
        assert!(!takes_no_place(false, true), "not gone in: on the street, out of sight but counted");
        assert!(!takes_no_place(false, false), "on the street in sight");
    }

    /// The ceiling holds at Low: strangers fill up to the cap, never past it, and nothing is added once the cap is reached.
    #[test]
    fn the_low_ceiling_holds_residents_and_strangers_together() {
        assert_eq!(shortfall(100, 92, 50), 42, "92 is the cap, not want");
        assert_eq!(shortfall(60, 92, 50), 10, "want is the cap here");
        assert_eq!(shortfall(100, 92, 92), 0, "at the cap nobody more");
        assert_eq!(shortfall(100, 92, 120), 0, "over the cap, nobody more");
        assert_eq!(shortfall(110, usize::MAX, 50), 60, "above Low there is no ceiling");
    }
}
