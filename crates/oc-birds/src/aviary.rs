//! All birds near the player: who lives where, who comes and goes unseen, and what frightens them.
//!
//! What it costs is bounded: at most [`Aviary::flocks`] flocks that sit, one group of each other sort, and so never more than about 200
//! birds; most of the time there are thirty. Who comes and goes is looked at every [`PLAN`] steps, and each group looks round for
//! people and cars in one step out of four.

use crate::{
    batch::{Batch, Eye, Shapes, Thing},
    bird::{Bird, Pose},
    flock::{Flock, Now, Throat},
    frame::{Luck, ahead, flat, lift, off_line},
    kinds::Kind,
    model::TUB,
    places::{Class, Places, SEA, Site, THERMALS, ring},
    sky::{Cloud, Fisher, Flutterers, Kettle, Sippers, Vee, travellers},
    wants::{Din, News, Senses, Told, jumped},
    water::{Divers, Pond, Runners},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{LAKE, World};
use std::f32::consts::TAU;

/// One step, in seconds.
pub const STEP: f32 = 1.0 / 30.0;
const PLAN: u32 = 24;
/// Most flocks that sit somewhere.
pub const FLOCKS: usize = 6;
/// The same for the low, the middle and the high quality.
pub const LEVELS: [usize; 3] = [3, FLOCKS, 8];
/// Somebody who comes on foot finds a tree nearer than this as it is: no flock settles in it.
const NEAR: f32 = 16.0;
/// Frightened again and again, a group minds it less and less, up to so many times; it forgets one of them in a minute.
const BOLDEST: f32 = 4.0;
const NERVOUS: f32 = 2.0;
const FORGETS: f32 = 1.0 / 60.0;
/// The great flock of an evening gathers over one of these, if the roofs under it leave room.
const ROOSTS: [Vec2; 6] = [
    LAKE.0,
    Vec2::new(655.0, -400.0),
    Vec2::new(60.0, 180.0),
    Vec2::new(-150.0, -220.0),
    Vec2::new(-820.0, -120.0),
    Vec2::new(300.0, 330.0),
];

/// What a group is, so that there is only one of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Site(usize),
    Pond,
    Thermal(usize),
    Tub(usize),
    Light(usize),
    Cloud,
    Vee,
}

#[derive(Clone, Debug)]
enum Way {
    Perch(Flock),
    Pond(Pond),
    Divers(Divers),
    Runners(Runners),
    Soar(Kettle),
    Fish(Fisher),
    Sip(Sippers),
    Bats(Flutterers),
    Cloud(Cloud),
    Vee(Vee),
}

#[derive(Clone, Debug)]
struct Group {
    key: Key,
    way: Way,
    birds: Vec<Bird>,
    fright: Option<Vec3>,
    /// How often it has been frightened of late, and how much longer the next time still counts as the same.
    frights: f32,
    startled: f32,
}

/// How far away a flock is looked for, how far off nobody sees it come, and how far away it is gone. Large ones are seen from
/// farther away than small ones, and nothing stands before those in the marsh.
fn reach(class: Class, kind: Kind) -> (f32, f32, f32) {
    match class {
        Class::Marsh => (150.0, 120.0, 185.0),
        _ if kind.facts().drawn > 125.0 => (105.0, 88.0, 135.0),
        _ => (95.0, 70.0, 125.0),
    }
}

/// Who lives in a place at an hour, and how many of them. The same place has the same tenants every day: one can go back to them.
pub fn tenants(site: &Site, hour: f32) -> Option<(Kind, usize)> {
    let mut luck = Luck(u64::from(site.luck));
    let (who, more) = (luck.unit(), luck.unit());
    let many = |low: usize, high: usize| low + ((high - low + 1) as f32 * more) as usize;
    let dusk = (18.0..20.4).contains(&hour);
    let crows = |low, high| if dusk { many(8, 10) } else { many(low, high) };
    let (kind, many) = match (site.class, who) {
        (Class::Crown, ..0.36) => (Kind::Sparrow, many(4, 7)),
        (Class::Crown, ..0.48) => (Kind::Cardinal, many(1, 2)),
        (Class::Crown, ..0.60) => (Kind::Jay, many(1, 3)),
        (Class::Crown, ..0.72) => (Kind::Crow, crows(3, 5)),
        (Class::Crown, ..0.76) => (Kind::Hawk, 1),
        // By day it sits there and sleeps.
        (Class::Crown, ..0.88) => (Kind::Owl, 1),
        (Class::Slim, ..0.6) => (Kind::Parrot, many(6, 9)),
        (Class::Slim, ..0.8) => (Kind::Sparrow, many(4, 6)),
        (Class::Slim, _) => (Kind::Starling, many(5, 7)),
        (Class::Wire, ..0.55) => (Kind::Sparrow, many(5, 8)),
        (Class::Wire, _) => (Kind::Starling, many(5, 8)),
        (Class::Edge, ..0.3) => (Kind::Crow, crows(2, 4)),
        (Class::Edge, ..0.55) => (Kind::Starling, many(5, 8)),
        (Class::Edge, ..0.65) => (Kind::Hawk, 1),
        (Class::Edge, ..0.8) => (Kind::Sparrow, many(4, 6)),
        (Class::Lamp, ..0.12) => (Kind::Hawk, 1),
        (Class::Lamp, ..0.4) => (Kind::Crow, many(1, 2)),
        (Class::Lamp, ..0.55) => (Kind::Jay, 1),
        (Class::Bin, ..0.45) if (7.0..19.0).contains(&hour) => (Kind::Crow, many(3, 5)),
        (Class::Bin, ..0.8) if (7.0..19.0).contains(&hour) => (Kind::Sparrow, many(3, 5)),
        (Class::Marsh, ..0.5) => (Kind::Egret, many(2, 3)),
        (Class::Marsh, _) => (Kind::Spoonbill, many(4, 6)),
        (Class::Beach, _) => (Kind::Sandpiper, 8),
        (Class::Harbour, _) => (Kind::Cormorant, many(3, 4)),
        _ => return None,
    };
    Some((kind, many.min(site.perches.len())))
}

/// One of the piles and moles belongs to the osprey, and the cormorants have the others.
fn eyrie(places: &Places) -> Option<usize> {
    let all = places.sites.iter().enumerate().filter(|(_, s)| s.class == Class::Harbour);
    all.min_by_key(|(_, s)| s.luck).map(|(i, _)| i)
}

/// How high the great flock turns over a roost; nothing where the roofs are too high.
fn room(solids: &World, p: Vec2) -> Option<Vec3> {
    let around = (0..9).map(|i| p + ahead(i as f32 * TAU / 8.0) * if i == 8 { 0.0 } else { 42.0 });
    let top = around.map(|q| solids.ground(q, 300.0, 3.0)).fold(0.0, f32::max);
    (top < 60.0).then(|| lift(p, top + 30.0))
}

#[derive(Clone, Debug)]
pub struct Aviary {
    groups: Vec<Group>,
    /// One of [`LEVELS`]. A flock that is one too many stays until the player is far off.
    pub flocks: usize,
    luck: Luck,
    throat: Throat,
    /// Steps since the start, and the seconds they make.
    tick: u32,
    pub time: f32,
    /// Where the eye was in the last step, and the hour.
    seen_from: Option<(Vec3, f32)>,
    /// What flies near here and is no bird, and how much room it needs.
    flyers: Vec<(Vec3, f32)>,
    /// The last travellers that came by.
    vee: Option<u32>,
    /// When crows next feel like chasing a hawk.
    temper: f32,
}

impl Default for Aviary {
    fn default() -> Aviary {
        Aviary::new(0x0B12D5)
    }
}

impl Aviary {
    pub fn new(seed: u64) -> Aviary {
        let (groups, throat) = (Vec::new(), Throat(0.0));
        Aviary {
            groups,
            flocks: FLOCKS,
            luck: Luck(seed),
            throat,
            tick: 0,
            time: 0.0,
            seen_from: None,
            flyers: Vec::new(),
            vee: None,
            temper: 6.0,
        }
    }

    /// How many groups there are now.
    pub fn groups(&self) -> usize {
        self.groups.len()
    }

    /// Another city, or a game that was loaded.
    pub fn clear(&mut self) {
        self.groups.clear();
        self.seen_from = None;
    }

    pub fn all(&self) -> impl Iterator<Item = &Bird> + Clone {
        self.groups.iter().flat_map(|g| &g.birds)
    }

    pub fn step(&mut self, s: &Senses, places: &Places, told: &mut Told) {
        self.tick += 1;
        self.time += STEP;
        self.throat.0 -= STEP;
        let fresh = jumped(self.seen_from.replace((s.eye, s.hour)), s.eye, s.hour);
        if fresh {
            self.plan(s, places, true);
        } else if self.tick.is_multiple_of(PLAN) {
            self.plan(s, places, false);
        }
        self.look_round(s);
        self.flyers.clear();
        // The blades reach farther than the body.
        self.flyers.extend(s.movers.iter().filter(|m| m.flies).map(|m| (m.at + Vec3::Y * m.half.y, m.half.z.max(m.half.x) + 7.0)));
        let hawk = self.quarrel(s);
        for g in &mut self.groups {
            let chased = matches!(&g.way, Way::Perch(f) if f.mob > 0.0);
            let fright = g.fright.take();
            g.frights = (g.frights - FORGETS * STEP).max(0.0);
            g.startled -= STEP;
            let (hawk, nervous) = (hawk.filter(|_| chased), g.frights >= NERVOUS);
            let now = Now { s, places, dt: STEP, time: self.time, fright, hawk, nervous, flyers: &self.flyers };
            g.step(&now, &mut self.throat, &mut self.luck, told);
        }
    }

    // ---- fright ---------------------------------------------------------------------------------------------------------

    fn look_round(&mut self, s: &Senses) {
        for (i, g) in self.groups.iter_mut().enumerate() {
            if !(i as u32 + self.tick).is_multiple_of(4) || matches!(g.way, Way::Soar(_) | Way::Vee(_)) {
                continue;
            }
            let Some(first) = g.birds.first() else { continue };
            let shy = first.kind.facts().shy;
            // On a busy pavement they learn that people only pass by, or they would never sit down.
            let bold = 1.0 + 0.6 * g.frights;
            let mut near = s.movers.iter().filter(|m| flat(m.at).distance_squared(flat(first.at)) < 60.0 * 60.0);
            let from = near.find(|m| {
                let scare = m.scares_at(shy) / if m.flies { 1.0 } else { bold };
                // What goes on under a branch or a lamp is no danger as long as it stays there.
                let gap = |b: &Bird| m.gap(b.middle()) * if b.at.y > m.at.y + m.half.y + 2.2 { 1.8 } else { 1.0 };
                // One that is in the air already has nothing more to fear, but for a helicopter.
                scare > 0.0 && g.birds.iter().any(|b| b.stun <= 0.0 && !b.hidden && (!b.air || m.flies) && gap(b) < scare)
            });
            if from.is_some_and(|m| !m.flies) && g.startled <= 0.0 {
                (g.frights, g.startled) = ((g.frights + 1.0).min(BOLDEST), 3.0);
            }
            g.fright = g.fright.or(from.map(|m| m.at));
        }
    }

    /// A noise: everybody near enough goes up.
    pub fn hear(&mut self, at: Vec3, din: Din) {
        let reach = din.reach();
        for g in self.groups.iter_mut().filter(|g| !matches!(g.way, Way::Soar(_) | Way::Vee(_))) {
            if g.birds.iter().any(|b| b.at.distance_squared(at) < reach * reach) {
                g.fright = Some(at);
            }
        }
    }

    /// A shot goes from here to there. The first bird on its way falls down stunned, and gets up again later. Nobody ever gains
    /// anything by it. Says which kind it was, and where it was hit.
    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> Option<(Kind, Vec3)> {
        let birds = self.groups.iter_mut().flat_map(|g| &mut g.birds);
        let hit = birds.filter(|b| !b.hidden && b.stun <= 0.0 && off_line(b.middle(), from, to) < b.kind.facts().girth.0 * b.size * 1.2);
        let b = hit.min_by(|a, b| a.at.distance_squared(from).total_cmp(&b.at.distance_squared(from)))?;
        b.stun = self.luck.between(8.0, 12.0);
        b.velocity += (to - from).normalize_or_zero() * 1.5;
        (b.afloat, b.air, b.goal) = (false, false, None);
        told.add(News::Struck(b.middle()));
        Some((b.kind, b.middle()))
    }

    /// Crows that know of a hawk do not leave it alone. Gives the hawk.
    fn quarrel(&mut self, s: &Senses) -> Option<Vec3> {
        let is = |g: &Group, kind: Kind| g.birds.first().is_some_and(|b| b.kind == kind && b.stun <= 0.0) && matches!(g.way, Way::Perch(_));
        let hawk = self.groups.iter().position(|g| is(g, Kind::Hawk))?;
        let at = self.groups[hawk].birds[0].middle();
        self.temper -= STEP;
        if self.temper < 0.0 && !s.wet() && !Kind::Crow.sleeps(s.hour) {
            self.temper = self.luck.between(60.0, 100.0);
            let near = |g: &&mut Group| is(g, Kind::Crow) && g.birds.len() > 1 && g.birds[0].at.distance(at) < 110.0;
            if let Some(g) = self.groups.iter_mut().find(near)
                && let Way::Perch(crows) = &mut g.way
            {
                crows.mob = 14.0;
                g.birds.iter_mut().for_each(|b| b.wait = b.wait.min(0.6));
                // It bears it for a moment, and then it goes.
                self.groups[hawk].fright = Some(at + Vec3::X);
            }
        }
        Some(at)
    }

    // ---- who comes and goes ---------------------------------------------------------------------------------------------

    /// `fresh`: the camera or the clock has jumped, and whoever belongs here has been here all the time.
    fn plan(&mut self, s: &Senses, places: &Places, fresh: bool) {
        self.groups.retain(|g| !g.leaves(s, places, fresh));
        let unseen = |at: Vec3, beyond: f32| fresh || s.hidden(at, beyond);
        // Flocks that sit. The kinds that are not here yet come first.
        let mut here: Vec<(usize, Kind)> = self.groups.iter().filter_map(Group::sits).collect();
        let owned = eyrie(places);
        while here.len() < self.flocks {
            let mut best: Option<(u32, usize, Kind, usize)> = None;
            for (i, site) in places.sites.iter().enumerate() {
                let far = s.far(site.at);
                // After a jump they sit in the nearest tree as well.
                if !(if fresh { 0.0 } else { NEAR }..150.0).contains(&far) || matches!(site.class, Class::Beach | Class::Harbour) {
                    continue;
                }
                let Some((kind, many)) = tenants(site, s.hour) else { continue };
                let (most, off, _) = reach(site.class, kind);
                let hawks = kind == Kind::Hawk && here.iter().any(|h| h.1 == Kind::Hawk);
                if far > most || hawks || here.iter().any(|h| h.0 == i) || !unseen(site.at, off) {
                    continue;
                }
                let same = here.iter().filter(|h| h.1 == kind).count() as u32;
                // Fewest of its kind, then the nearest.
                let rank = same * 1000 + far as u32;
                if best.is_none_or(|b| rank < b.0) {
                    best = Some((rank, i, kind, many));
                }
            }
            let Some((_, i, kind, many)) = best else { break };
            let birds = Flock::arrive(kind, &places.sites[i], many, &mut self.luck);
            let flock = Flock::new(i, birds.len(), &mut self.luck);
            self.add(Key::Site(i), Way::Perch(flock), birds);
            here.push((i, kind));
            if !fresh {
                break;
            }
        }
        // One troop on the whole beach is enough, and it is where the player is.
        let sand = places.sites.iter().enumerate().filter(|(_, x)| x.class == Class::Beach && unseen(x.at, 100.0));
        let sand = sand.min_by(|a, b| s.far(a.1.at).total_cmp(&s.far(b.1.at))).map(|(i, _)| i);
        let sand = sand.filter(|_| !self.groups.iter().any(|g| matches!(g.way, Way::Runners(_))));
        for (i, site) in places.sites.iter().enumerate().filter(|(i, x)| x.class == Class::Harbour || sand == Some(*i)) {
            let (most, off) = match site.class {
                Class::Beach => (150.0, 100.0),
                _ if owned == Some(i) => (330.0, 300.0),
                _ => (200.0, 170.0),
            };
            if s.far(site.at) > most || self.has(Key::Site(i)) || !unseen(site.at, off) {
                continue;
            }
            let Some((kind, many)) = tenants(site, s.hour) else { continue };
            if site.class == Class::Beach {
                let birds = Flock::arrive(kind, site, many, &mut self.luck);
                let way = Way::Runners(Runners::new(site.at, &mut self.luck));
                self.add(Key::Site(i), way, birds);
            } else if owned == Some(i) {
                let fisher = Fisher::new(i, site.at, &mut self.luck);
                let birds = fisher.arrive(self.time, &mut self.luck);
                self.add(Key::Site(i), Way::Fish(fisher), birds);
            } else {
                let mut birds = Flock::arrive(kind, site, many, &mut self.luck);
                birds.iter_mut().for_each(|b| b.wait = self.luck.between(3.0, 40.0));
                self.add(Key::Site(i), Way::Divers(Divers::new(i, birds.len())), birds);
            }
        }
        if !self.has(Key::Pond) && s.far(lift(LAKE.0, 0.0)) < 245.0 && unseen(lift(LAKE.0 - Vec2::X * 40.0, 0.0), 190.0) {
            let birds = Pond::arrive(&mut self.luck);
            self.add(Key::Pond, Way::Pond(Pond::default()), birds);
        }
        if !Kind::Vulture.sleeps(s.hour) && !s.wet() {
            for (i, at) in THERMALS.into_iter().enumerate() {
                if !self.has(Key::Thermal(i)) && s.far(lift(at, 0.0)) < 640.0 && unseen(lift(at, 100.0), 590.0) {
                    let kettle = Kettle::new(at, &mut self.luck);
                    let birds = kettle.arrive(self.time, &mut self.luck);
                    self.add(Key::Thermal(i), Way::Soar(kettle), birds);
                }
            }
        }
        if !Kind::Hummingbird.sleeps(s.hour) && !s.wet() {
            for (i, at) in places.tubs.iter().enumerate() {
                if !self.has(Key::Tub(i)) && s.far(*at) < 42.0 && unseen(*at, 26.0) {
                    let sippers = Sippers::new(*at, 1 + i % 2);
                    let birds = sippers.arrive(&mut self.luck);
                    self.add(Key::Tub(i), Way::Sip(sippers), birds);
                }
            }
        }
        let bats = self.groups.iter().filter(|g| matches!(g.way, Way::Bats(_))).count();
        if !Kind::Bat.sleeps(s.hour) && !s.wet() && bats < 2 {
            let near = |at: &Vec3| (8.0..95.0).contains(&s.far(*at)) && unseen(*at, 75.0);
            let free = places.lights.iter().enumerate().filter(|(i, at)| near(at) && !self.has(Key::Light(*i)));
            let found = free.min_by(|a, b| s.far(*a.1).total_cmp(&s.far(*b.1)));
            if let Some((i, light)) = found {
                let flutterers = Flutterers { light: *light };
                // Many in the evening, and a few for the rest of the night.
                let birds = flutterers.arrive(if (19.0..22.0).contains(&s.hour) { 5 } else { 3 }, &mut self.luck);
                self.add(Key::Light(i), Way::Bats(flutterers), birds);
            }
        }
        if s.dusk() && !s.wet() && s.hour < 20.0 && !self.has(Key::Cloud) {
            let near = ROOSTS.into_iter().filter(|p| s.far(lift(*p, 0.0)) < 260.0);
            let found = near.filter_map(|p| room(s.solids, p));
            if let Some(at) = found.min_by(|a, b| s.far(*a).total_cmp(&s.far(*b))) {
                // Whoever stands there sees it grow.
                let cloud = Cloud::new(at, fresh, &mut self.luck);
                let birds = cloud.arrive(self.time, &mut self.luck);
                self.add(Key::Cloud, Way::Cloud(cloud), birds);
            }
        }
        let due = travellers(s.day, s.hour);
        if due.is_some() && due != self.vee && !s.wet() && !self.has(Key::Vee) {
            self.vee = due;
            let vee = Vee::new(s, &mut self.luck);
            let birds = vee.arrive(self.time, &mut self.luck);
            self.add(Key::Vee, Way::Vee(vee), birds);
        }
    }

    fn has(&self, key: Key) -> bool {
        self.groups.iter().any(|g| g.key == key)
    }
    fn add(&mut self, key: Key, way: Way, birds: Vec<Bird>) {
        if !birds.is_empty() {
            self.groups.push(Group { key, way, birds, fright: None, frights: 0.0, startled: 0.0 });
        }
    }

    // ---- the lake, for whoever feeds ------------------------------------------------------------------------------------

    /// Where to throw oats from here, when there are ducks who would come for them.
    pub fn feeding(&self, from: Vec2) -> Option<Vec2> {
        let g = self.groups.iter().find(|g| g.key == Key::Pond)?;
        let awake = g.birds.iter().filter(|b| b.kind == Kind::Duck && !b.air && b.stun <= 0.0 && b.pose != Pose::Sleep);
        let near = awake.filter(|b| flat(b.at).distance(from) < 80.0).count();
        if near == 0 {
            return None;
        }
        // Straight out from the bank, as far as an arm throws, to where there is water under them.
        let way = ((LAKE.0 - from) / (LAKE.1 * LAKE.1)).normalize_or_zero();
        (5..16).map(|far| from + way * far as f32).find(|at| ring(*at) < 0.9)
    }
    pub fn throw(&mut self, at: Vec2) {
        for g in &mut self.groups {
            if let Way::Pond(pond) = &mut g.way {
                pond.oats = Some((at, 24.0));
            }
        }
    }

    // ---- the picture ----------------------------------------------------------------------------------------------------

    pub fn draw(&self, shapes: &Shapes, places: &Places, eye: &Eye, share: f32, out: &mut Batch) {
        for b in self.all() {
            shapes.draw(&b.between(share), eye, out);
        }
        for g in &self.groups {
            if let Way::Perch(f) = &g.way
                && f.opened
            {
                let site = &places.sites[f.site];
                shapes.thing(Thing::Litter, site.perches[site.high].at, 0.4, eye, out);
            }
        }
        for at in &places.tubs {
            shapes.thing(Thing::Tub, *at, 0.0, eye, out);
        }
        for (what, stand) in [(Thing::Telescope, places.telescope), (Thing::Board, places.board)] {
            if let Some(s) = stand {
                shapes.thing(what, s.at, s.yaw, eye, out);
            }
        }
    }
}

impl Group {
    fn sits(&self) -> Option<(usize, Kind)> {
        match &self.way {
            Way::Perch(f) => Some((f.site, self.birds.first()?.kind)),
            _ => None,
        }
    }

    /// Whether it may go now: too far away, or its time is over and nobody looks.
    fn leaves(&self, s: &Senses, places: &Places, fresh: bool) -> bool {
        let Some(b) = self.birds.first() else { return true };
        let (over, far) = (b.kind.sleeps(s.hour) || s.wet(), s.far(b.at));
        let unseen = |at: Vec3, beyond: f32| fresh || s.hidden(at, beyond);
        match &self.way {
            Way::Perch(f) => {
                let site = &places.sites[f.site];
                let others = tenants(site, s.hour).is_none_or(|t| t.0 != b.kind);
                let (away, (most, _, gone)) = (s.far(site.at), reach(site.class, b.kind));
                // Behind the camera it makes room earlier for one that is nearer.
                away > gone || away > most + 10.0 && s.hidden(site.at, gone) || others && unseen(site.at, 110.0)
            }
            Way::Pond(_) => s.far(lift(LAKE.0, 0.0)) > 285.0,
            Way::Divers(d) => s.far(places.sites[d.site].at) > 235.0,
            Way::Runners(r) => s.far(r.middle()) > if fresh { 40.0 } else { 190.0 },
            Way::Soar(_) => far > 760.0 || over && unseen(b.at, 560.0),
            Way::Fish(f) => s.far(places.sites[f.site].at) > 370.0,
            Way::Sip(p) => s.far(p.tub) > 55.0 || over && unseen(b.at, 20.0),
            Way::Bats(l) => s.far(l.light) > 110.0 || over && unseen(l.light, 70.0),
            Way::Cloud(c) => far > 400.0 || c.over() || fresh && (!s.dusk() || s.wet()),
            Way::Vee(v) => v.over() || far > 700.0,
        }
    }

    fn step(&mut self, now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        for b in &mut self.birds {
            b.keep();
            if b.stun > 0.0 && b.slump(now.s, now.dt) {
                self.way.gets_up(b, now);
            }
        }
        let birds = &mut self.birds;
        match &mut self.way {
            Way::Perch(f) => f.step(birds, now, throat, luck, told),
            Way::Pond(p) => p.step(birds, now, throat, luck, told),
            Way::Divers(d) => d.step(birds, now, luck, told),
            Way::Runners(r) => r.step(birds, now, throat, luck, told),
            Way::Soar(k) => k.step(birds, now),
            Way::Fish(f) => f.step(birds, now, throat, luck, told),
            Way::Sip(p) => p.step(birds, now, throat, luck, told),
            Way::Bats(l) => l.step(birds, now, luck),
            Way::Cloud(c) => c.step(birds, now, throat, luck, told),
            Way::Vee(v) => v.step(birds, now, throat, luck, told),
        }
    }
}

impl Way {
    /// It shakes itself, and goes back to the others.
    fn gets_up(&self, b: &mut Bird, now: &Now) {
        let perch = |i: usize| now.places.sites[i].perches[b.spot].at;
        let to = match self {
            Way::Perch(f) => perch(f.site),
            Way::Divers(d) => perch(d.site),
            Way::Pond(_) if ring(flat(b.at)) < 0.9 => {
                (b.air, b.afloat, b.goal, b.pose) = (false, true, None, Pose::Float);
                return;
            }
            Way::Pond(_) => lift(LAKE.0 - Vec2::X * 40.0, 1.0),
            Way::Runners(r) => r.middle(),
            _ => b.at + Vec3::Y * 6.0,
        };
        b.takes_off(now.s, to);
    }
}

/// Where one can see a kind at an hour, for the test script of the game: the nearest place to somewhere.
pub fn where_lives(places: &Places, kind: Kind, hour: f32, near: Vec3) -> Option<Vec3> {
    let closest = |all: &mut dyn Iterator<Item = Vec3>| all.min_by(|a, b| a.distance_squared(near).total_cmp(&b.distance_squared(near)));
    match kind {
        Kind::Duck | Kind::Duckling | Kind::Swan => Some(lift(LAKE.0 - Vec2::X * 40.0, 0.0)),
        Kind::Osprey => eyrie(places).map(|i| places.sites[i].at),
        Kind::Vulture => closest(&mut THERMALS.into_iter().map(|p| lift(p, SEA + 100.0))),
        Kind::Hummingbird => closest(&mut places.tubs.iter().map(|t| *t + Vec3::Y * TUB.0)),
        Kind::Bat => closest(&mut places.lights.iter().copied()),
        Kind::Goose => Some(near),
        _ => {
            let mine = places.sites.iter().enumerate().filter(|(i, _)| kind != Kind::Cormorant || eyrie(places) != Some(*i));
            closest(&mut mine.filter(|(_, s)| tenants(s, hour).is_some_and(|t| t.0 == kind)).map(|(_, s)| s.at))
        }
    }
}
