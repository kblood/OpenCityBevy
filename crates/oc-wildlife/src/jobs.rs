//! Two small favours: a raccoon has somebody's watch and must be followed to where it hides things, by night; and a snake has gone
//! into a shop, by day. One of them at a time, and each at most once a day.

use crate::{
    batch::{Batch, Eye, Shapes, loot, reach},
    creature::{Creature, Kind, Luck, Pose, ahead, flat, free, lift, way_out, yaw_of},
    places::{Places, Shop},
    wants::{Deed, Folk, Hero, News, Offer, Senses, Told, Who, between},
};
use glam::{Affine3A, Vec2, Vec3};
use oc_city::collide::World;
use std::f32::consts::FRAC_PI_4;

const TALK: u8 = 7;
pub const WATCH_PAY: i64 = 90;
pub const SNAKE_PAY: i64 = 75;
/// How often somebody may scare the raccoon until it is up a tree for good.
const FRIGHTS: u32 = 4;
/// Farther behind than this for so long, and it is lost.
const BEHIND: f32 = 45.0;
const LOST: f32 = 6.0;
/// The steps of the way: how many at least and at most, how long one is, and how far off the end lies.
const HOPS: (usize, usize) = (5, 7);
const HOP: (f32, f32) = (9.0, 27.0);
const AWAY: f32 = 40.0;
/// Somebody waits so long for help, and so long for the end of it.
const CALLS: f32 = 150.0;
const WAITS: f32 = 300.0;
/// The snake is let go at least so far from the door, or anywhere beyond the other distance.
const OUT: f32 = 14.0;
const FAR_OUT: f32 = 30.0;
/// Who is so near to the tree that is marked is there.
const BY_TREE: f32 = 3.0;
/// The night in which raccoons work, and the hours at which every shop is open and stays so for long enough.
const NIGHT: (f32, f32) = (20.0, 3.0);
const SHOPS: (f32, f32) = (11.0, 16.5);
/// Whoever has only been asked, and is farther away than this, need not know how it ended.
const TOLD: f32 = 60.0;
/// Between two looks for something to do.
const LOOK: f32 = 6.0;
/// Whoever moves faster than this is heard by a snake.
const SOFT: f32 = 1.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chase {
    /// On its bin, very pleased.
    Calls,
    Goes,
    Rests,
    /// The watch lies there.
    Dropped,
    Found,
}

#[derive(Clone, Debug)]
pub struct Theft {
    pub stage: Chase,
    pub body: Creature,
    /// From beside the bin to where it hides things.
    pub way: Vec<Vec3>,
    pub next: usize,
    pub frights: u32,
    pub post: Vec3,
    /// Seconds left of the stage.
    left: f32,
    /// How long it has been too far ahead.
    lost: f32,
    /// How long it still runs, and how long until it can be scared again.
    runs: f32,
    calm: f32,
    said: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visit {
    InShop,
    Carried,
    Freed,
}

#[derive(Clone, Debug)]
pub struct Guest {
    pub stage: Visit,
    pub body: Creature,
    pub shop: Shop,
    /// Which place on the floor it goes to.
    pub spot: usize,
    /// A tree that would do.
    pub tree: Option<Vec3>,
    /// Beside it, and not on the street: many stand at the kerb.
    beside: Option<Vec2>,
    left: f32,
    moves: f32,
    said: u32,
}

#[derive(Clone, Debug, Default)]
pub enum Job {
    #[default]
    None,
    Theft(Box<Theft>),
    Guest(Box<Guest>),
}

/// An animal that has done its part and goes.
#[derive(Clone, Copy, Debug)]
struct Goer {
    body: Creature,
    way: Vec2,
    left: f32,
}

#[derive(Clone, Debug)]
pub struct Jobs {
    pub job: Job,
    goer: Option<Goer>,
    /// The night and the day of the last ones.
    night: Option<u32>,
    day: Option<u32>,
    wait: f32,
    /// How long nobody has been where somebody should wait.
    alone: f32,
    luck: Luck,
}

/// Says something once.
fn once(said: &mut u32, bit: u32) -> bool {
    let new = *said & 1 << bit == 0;
    *said |= 1 << bit;
    new
}

/// Nothing in between for somebody small, and no water and no step.
fn clear(solids: &World, a: Vec3, b: Vec3) -> bool {
    let way = b - a;
    let long = way.length();
    let open = solids.sweep(a + Vec3::Y * 0.45, way / long.max(0.01), long, 0.17) > long - 0.05;
    let level = |t: f32| {
        let p = a.lerp(b, t);
        solids.walks(flat(p), 0.2) && (solids.ground(flat(p), p.y + 0.5, 0.0) - p.y).abs() < 0.35
    };
    open && [0.25, 0.5, 0.75].into_iter().all(level)
}

/// A place on the ground beside something, where there is room.
fn beside(solids: &World, p: Vec2, y: f32) -> Option<Vec3> {
    let ground = solids.ground(p, y + 0.5, 0.0);
    ((ground - y).abs() < 0.5 && solids.walks(p, 0.25) && free(solids, p, ground, 0.16)).then(|| lift(p, ground))
}

/// From a bin to the next trees and bins, always farther away from where it began.
pub fn route(solids: &World, places: &Places, bin: Vec3, luck: &mut Luck) -> Option<Vec<Vec3>> {
    let round =
        |at: Vec2, y: f32, most: f32, to: f32| (0..8).filter_map(move |i| beside(solids, at + ahead(to + i as f32 * 0.785) * most, y));
    let start = round(flat(bin), bin.y - 0.95, 0.85, luck.between(0.0, 6.0)).next()?;
    let mut way = vec![start];
    while way.len() <= HOPS.1 {
        let here = way[way.len() - 1];
        let trees = places.trees.around(flat(here), HOP.1).map(|(p, t)| (p, t.radius + 0.5));
        let bins = places.bins.around(flat(here), HOP.1).map(|(p, _)| (p, 0.85));
        let mut best: Option<(f32, Vec3)> = None;
        for (p, off) in trees.chain(bins) {
            let to = p + (flat(here) - p).normalize_or(Vec2::Y) * off;
            let new = way.iter().all(|w| flat(*w).distance(to) > HOP.0);
            let good = to.distance(flat(start)) * luck.between(0.75, 1.3);
            if !new || best.is_some_and(|b| b.0 >= good) {
                continue;
            }
            if let Some(to) = beside(solids, to, here.y).filter(|to| clear(solids, here, *to)) {
                best = Some((good, to));
            }
        }
        let Some((_, to)) = best else { break };
        way.push(to);
    }
    let far = way[way.len() - 1].distance(start);
    (way.len() > HOPS.0 && far > AWAY).then_some(way)
}

impl Theft {
    fn new(bin: Vec3, way: Vec<Vec3>, post: Vec3, luck: &mut Luck) -> Theft {
        let mut body = Creature::new(Kind::Raccoon, bin, yaw_of(flat(post - bin)), luck);
        (body.loot, body.pose) = (true, Pose::Sit);
        let (left, stage) = (CALLS, Chase::Calls);
        Theft { stage, body, way, next: 0, frights: 0, post, left, lost: 0.0, runs: 0.0, calm: 0.0, said: 0 }
    }
    fn start(&mut self, stage: Chase, seconds: f32) {
        (self.stage, self.left) = (stage, seconds);
    }

    /// False when it is over without a good end.
    fn step(&mut self, s: &Senses, hero: &Hero, told: &mut Told, luck: &mut Luck, dt: f32) -> bool {
        self.left -= dt;
        self.runs -= dt;
        self.calm -= dt;
        let b = &mut self.body;
        b.keep();
        let here = b.here();
        let away = hero.here().distance(here);
        match self.stage {
            Chase::Calls => {
                b.watch(hero.here());
                if hero.here().distance(flat(self.post)) < 22.0 && once(&mut self.said, 0) {
                    told.speak(Who::Robbed, "Hey! That raccoon has my watch. It looked me in the eye, too.");
                }
                return self.left > 0.0 && away < 110.0;
            }
            Chase::Goes | Chase::Rests => {
                // It hears who comes near, and hardly hears who creeps.
                let speed = flat(hero.velocity).length();
                let near = if !hero.on_foot {
                    13.0
                } else if hero.low {
                    3.0
                } else {
                    5.6 + 0.8 * speed
                };
                if away < near && self.calm <= 0.0 {
                    (self.runs, self.calm) = (3.0, 4.5);
                    self.frights += 1;
                    told.sound("chitter", b.at, 0.7, 0.85);
                    if self.frights >= FRIGHTS {
                        told.tell("The raccoon has had enough of you. The watch goes up a tree, and stays there.");
                        return false;
                    }
                    if once(&mut self.said, 1) {
                        told.tell("It has noticed you. Keep some distance, or crouch.");
                    }
                    if self.stage == Chase::Rests {
                        self.stage = Chase::Goes;
                    }
                }
                self.lost = if away > BEHIND { self.lost + dt } else { 0.0 };
                if self.lost > LOST {
                    told.tell("You have lost the raccoon. It has not lost the watch.");
                    return false;
                }
            }
            Chase::Dropped | Chase::Found => return self.left > 0.0,
        }
        let b = &mut self.body;
        if self.stage == Chase::Goes {
            let to = flat(self.way[self.next]) - here;
            b.pose = Pose::Stand;
            b.tread(s.solids, to.normalize_or_zero(), if self.runs > 0.0 { 4.8 } else { 2.0 }, dt);
            // Nothing is in its way; if something is after all, it does not wait there for ever.
            if to.length() < 0.35 || self.left <= 0.0 {
                self.next += 1;
                if self.next == self.way.len() {
                    b.loot = false;
                    told.tell("It has hidden the watch and goes to bed. Have a look.");
                    told.sound("metal_light", b.at, 0.3, 1.5);
                    self.start(Chase::Dropped, WAITS);
                } else if self.runs > 0.0 {
                    self.left = 16.0;
                } else {
                    b.pose = if luck.unit() < 0.5 { Pose::Sit } else { Pose::Low };
                    let seconds = luck.between(1.8, 3.2);
                    self.start(Chase::Rests, seconds);
                }
            }
        } else {
            let pose = b.pose;
            b.stay(s.solids, dt);
            b.pose = pose;
            b.look = 0.9 * (self.left * 2.0).sin();
            // It does not run away from nobody: it waits a little for its audience.
            if self.left <= 0.0 && (away < 24.0 || self.left < -7.0) {
                self.start(Chase::Goes, 16.0);
            }
        }
        true
    }
}

impl Guest {
    fn new(shop: Shop, places: &Places, luck: &mut Luck) -> Guest {
        let mut body = Creature::new(Kind::Snake, shop.floor[0], luck.between(-3.0, 3.0), luck);
        body.pose = Pose::Alert;
        let door = flat(shop.door);
        let trees = places.trees.around(door, 70.0).filter(|(p, _)| p.distance(door) > OUT + 3.0);
        let nearest = trees.min_by(|a, b| a.0.distance_squared(door).total_cmp(&b.0.distance_squared(door)));
        let tree = nearest.map(|t| t.1.foot);
        // Not on the street, and a step away from it.
        let beside = nearest.and_then(|(p, t)| {
            let round = |far: f32| (0..8).map(move |i| p + ahead(i as f32 * FRAC_PI_4) * (t.radius + far));
            round(1.6).zip(round(0.7)).find(|(out, at)| !places.on_road(*out) && !places.on_road(*at)).map(|(_, at)| at)
        });
        Guest { stage: Visit::InShop, body, shop, spot: 0, tree, beside, left: CALLS, moves: 0.0, said: 0 }
    }
    /// At the tree it was told to go to.
    fn at_tree(&self, p: Vec2) -> bool {
        self.tree.is_some_and(|t| flat(t).distance(p) < BY_TREE)
    }

    /// Somewhere a snake would like to be, and nobody has to step over it.
    fn good(&self, places: &Places, p: Vec2) -> bool {
        let away = p.distance(flat(self.shop.door));
        let green = || {
            let tree = places.trees.around(p, 4.0).next().is_some();
            tree || places.tufts.around(p, 3.0).next().is_some() || places.flowers.around(p, 3.0).next().is_some()
        };
        away > OUT && (self.beside.is_some() && self.at_tree(p) || !places.on_road(p) && (away > FAR_OUT || green()))
    }

    fn step(&mut self, s: &Senses, hero: &Hero, told: &mut Told, dt: f32) -> bool {
        self.left -= dt;
        let b = &mut self.body;
        b.keep();
        let away = hero.here().distance(b.here());
        match self.stage {
            Visit::InShop => {
                if hero.here().distance(flat(self.shop.stand)) < 18.0 && once(&mut self.said, 0) {
                    told.speak(Who::Keeper, "There is a snake in my shop, and it is not a customer. Could you?");
                    self.left = WAITS;
                }
                let speed = flat(hero.velocity).length();
                self.moves -= dt;
                if away < 2.8 && speed > SOFT && self.moves <= 0.0 && (hero.at.y - b.at.y).abs() < 1.5 {
                    self.moves = 2.6;
                    self.spot = (self.spot + 1) % self.shop.floor.len();
                    told.sound("hiss", b.at, 0.6, 1.2);
                    if once(&mut self.said, 1) {
                        told.tell("It feels every footstep. Slowly.");
                    }
                }
                let to = flat(self.shop.floor[self.spot]) - b.here();
                if to.length() > 0.3 {
                    b.pose = Pose::Stand;
                    b.tread(s.solids, to.normalize_or_zero(), 1.6, dt);
                } else {
                    b.stay(s.solids, dt);
                    b.pose = if away < 2.2 { Pose::Threat } else { Pose::Alert };
                    b.watch(hero.here());
                }
            }
            Visit::Carried => {
                b.pose = Pose::Limp;
                b.at = hero.at + lift(ahead(hero.yaw) * 0.42, 1.0);
                b.yaw = crate::creature::turn(0.0, hero.yaw + std::f32::consts::FRAC_PI_2);
                (b.velocity, b.ground) = (Vec3::ZERO, None);
                b.phase += 0.8 * dt;
            }
            Visit::Freed => {}
        }
        self.left > 0.0 && hero.here().distance(flat(self.shop.door)) < 180.0
    }
}

impl Jobs {
    pub fn new(seed: u64) -> Jobs {
        Jobs { job: Job::None, goer: None, night: None, day: None, wait: 40.0, alone: 0.0, luck: Luck(seed) }
    }
    /// For trying it out: something to do as soon as there is a place for it.
    pub fn soon(&mut self) {
        (self.night, self.day, self.wait) = (None, None, 0.0);
    }

    /// Who waits for the player's help.
    fn client(&self) -> Option<Who> {
        match self.job {
            Job::None => None,
            Job::Theft(_) => Some(Who::Robbed),
            Job::Guest(_) => Some(Who::Keeper),
        }
    }

    /// Looks for something to do, once every plan.
    pub fn plan(&mut self, s: &Senses, places: &Places, told: &mut Told, dt: f32) {
        self.wait -= dt;
        let Some(hero) = s.hero.filter(|h| h.free()) else { return };
        if self.wait > 0.0 || !matches!(self.job, Job::None) {
            return;
        }
        self.wait = LOOK;
        // The night belongs to the day on which it began.
        let night = if s.hour < 12.0 { s.day.wrapping_sub(1) } else { s.day };
        if between(s.hour, NIGHT.0, NIGHT.1) && self.night != Some(night) && s.rain < 0.5 {
            if let Some(theft) = self.theft(s, &hero, places) {
                told.add(News::Come {
                    who: Who::Robbed,
                    seed: self.luck.roll(),
                    at: theft.post,
                    yaw: yaw_of(flat(theft.body.at - theft.post)),
                });
                (self.job, self.night, self.alone) = (Job::Theft(Box::new(theft)), Some(night), 0.0);
            }
        } else if between(s.hour, SHOPS.0, SHOPS.1)
            && self.day != Some(s.day)
            && let Some(shop) = self.shop(s, &hero, places)
        {
            told.add(News::Come { who: Who::Keeper, seed: self.luck.roll(), at: shop.stand, yaw: yaw_of(flat(shop.door - shop.stand)) });
            let guest = Guest::new(shop, places, &mut self.luck);
            (self.job, self.day, self.alone) = (Job::Guest(Box::new(guest)), Some(s.day), 0.0);
        }
    }

    fn theft(&mut self, s: &Senses, hero: &Hero, places: &Places) -> Option<Theft> {
        let all: Vec<_> = places.bins.around(hero.here(), 48.0).filter(|(p, _)| p.distance(hero.here()) > 16.0).collect();
        let (at, bin) = *all.get(self.luck.below(all.len()))?;
        if !s.hidden(bin, 12.0, 32.0) {
            return None;
        }
        let stand = (0..8).filter_map(|i| beside(s.solids, at + ahead(i as f32 * 0.785 + 0.4) * 2.3, bin.y - 0.95));
        let post = stand.filter(|p| !places.on_road(flat(*p)) && free(s.solids, flat(*p), p.y, 0.4)).min_by(|a, b| {
            let far = |p: &Vec3| flat(*p).distance(hero.here());
            far(a).total_cmp(&far(b))
        })?;
        let way = route(s.solids, places, bin, &mut self.luck)?;
        Some(Theft::new(bin, way, post, &mut self.luck))
    }

    fn shop(&mut self, s: &Senses, hero: &Hero, places: &Places) -> Option<Shop> {
        let far = |p: Vec3| flat(p).distance(hero.here());
        let good = |k: &&Shop| (24.0..120.0).contains(&far(k.door)) && s.hidden(k.stand, 14.0, 55.0);
        places.shops.iter().filter(good).min_by(|a, b| far(a.door).total_cmp(&far(b.door))).copied()
    }

    pub fn step(&mut self, s: &Senses, folk: &Folk, told: &mut Told, dt: f32) {
        if let Some(g) = &mut self.goer {
            g.left -= dt;
            g.body.keep();
            g.body.pose = Pose::Stand;
            let speed = if g.body.kind == Kind::Snake { 0.8 } else { 4.4 };
            if g.body.tread(s.solids, g.way, speed, dt) {
                g.way = way_out(s.solids, g.body.at, g.body.here() - g.way);
            }
            if s.far(g.body.at) > 60.0 || g.left <= 0.0 && s.hidden(g.body.at, 5.0, 40.0) {
                self.goer = None;
            }
        }
        let Some(who) = self.client() else { return };
        // Somebody who ran away, or fell, or was never there needs no help any more.
        self.alone = if folk.at(who).is_some() { 0.0 } else { self.alone + dt };
        let before = told.0.len();
        let goes = match (&mut self.job, s.hero) {
            (_, None) => false,
            _ if self.alone > 4.0 => false,
            (Job::Theft(t), Some(h)) => {
                let before = t.stage;
                let on = t.step(s, &h, told, &mut self.luck, dt);
                if on && t.stage == Chase::Dropped && before != Chase::Dropped {
                    let (body, seen) = (t.body, h.here());
                    self.leaves(body, seen, s.solids);
                }
                on
            }
            (Job::Guest(g), Some(h)) => {
                let on = g.step(s, &h, told, dt);
                if on && g.stage == Visit::Carried && (!h.on_foot || h.swims) {
                    // It wants no part in this.
                    self.free(&h, s.solids);
                    told.tell("The snake would rather walk.");
                }
                on
            }
            (Job::None, _) => true,
        };
        if !goes {
            let said = told.0[before..].iter().any(|n| matches!(n, News::Tell(_)));
            if let Some(line) = s.hero.and_then(|h| self.farewell(&h)).filter(|_| !said) {
                told.tell(line);
            }
            self.stop(s, told);
        }
    }

    /// The words for an errand that ends by itself, for whoever has taken it on or still stands there.
    fn farewell(&self, hero: &Hero) -> Option<&'static str> {
        let near = |p: Vec3| flat(p).distance(hero.here()) < TOLD;
        match &self.job {
            Job::Theft(t) if t.stage != Chase::Calls || t.said != 0 && near(t.post) => {
                Some("Nobody waits for the watch any more. The raccoon was right about people.")
            }
            Job::Guest(g) if g.stage != Visit::InShop || g.said != 0 && near(g.shop.door) => {
                Some("The shopkeeper has stopped waiting for you. The snake never did.")
            }
            _ => None,
        }
    }
    /// Where the raccoon with the watch runs now, if it does.
    pub fn runs(&self) -> Option<Vec3> {
        matches!(&self.job, Job::Theft(t) if t.stage == Chase::Goes).then(|| self.mark()).flatten()
    }

    /// Ends it as it is: the animal goes, and whoever waited walks on.
    fn stop(&mut self, s: &Senses, told: &mut Told) {
        let body = match &self.job {
            Job::Theft(t) if !matches!(t.stage, Chase::Dropped | Chase::Found) => Some(t.body),
            Job::Guest(g) if g.stage != Visit::Freed => Some(g.body),
            _ => None,
        };
        if let Some(body) = body {
            let from = s.hero.map_or(flat(s.eye), |h| h.here());
            self.leaves(body, from, s.solids);
        }
        self.end(told);
    }
    fn end(&mut self, told: &mut Told) {
        if let Some(who) = self.client() {
            told.add(News::Go(who));
        }
        (self.job, self.wait) = (Job::None, 60.0);
    }
    /// A mission begins, or another game: nobody waits any more, and nothing is left lying about.
    pub fn cancel(&mut self, told: &mut Told) {
        self.end(told);
        self.goer = None;
    }

    fn leaves(&mut self, mut body: Creature, from: Vec2, solids: &World) {
        body.loot = false;
        body.at.y = solids.ground(body.here(), body.at.y + 0.3, 0.0).max(body.at.y - 1.5);
        self.goer = Some(Goer { body, way: way_out(solids, body.at, from), left: 7.0 });
    }
    fn free(&mut self, hero: &Hero, solids: &World) {
        let Job::Guest(g) = &mut self.job else { return };
        let ahead = hero.here() + ahead(hero.yaw) * 0.8;
        let p = if free(solids, ahead, hero.at.y, 0.15) { ahead } else { hero.here() };
        // Whoever stands in the street before the tree puts it down behind the kerb.
        let beside = g.beside.filter(|b| g.at_tree(hero.here()) && free(solids, *b, hero.at.y, 0.15));
        let p = beside.unwrap_or(p);
        let mut body = g.body;
        body.at = lift(p, solids.ground(p, hero.at.y + 0.4, 0.0));
        let near = p.distance(flat(g.shop.door)) < OUT;
        (body.pitch, body.pose) = (0.0, Pose::Stand);
        if near {
            // Back in, where it was warm.
            (g.stage, g.moves) = (Visit::InShop, 3.0);
            body.at = g.shop.floor[g.spot];
            body.keep();
            g.body = body;
        } else {
            body.keep();
            g.stage = Visit::Freed;
            self.leaves(body, hero.here(), solids);
        }
    }

    pub fn offer(&self, hero: &Hero, folk: &Folk, places: &Places) -> Option<Offer> {
        let near = |p: Vec3, reach: f32| p.distance(hero.at) < reach;
        match &self.job {
            Job::None => None,
            Job::Theft(t) => match t.stage {
                Chase::Calls if folk.beside(Who::Robbed, hero) => Some((TALK, "E  OFFER TO FOLLOW IT", Deed::Follow)),
                Chase::Dropped if near(t.way[t.way.len() - 1], 1.7) => Some((TALK, "E  PICK UP THE WATCH", Deed::PickWatch)),
                Chase::Found if folk.beside(Who::Robbed, hero) => Some((TALK, "E  GIVE THE WATCH BACK", Deed::GiveWatch)),
                _ => None,
            },
            Job::Guest(g) => match g.stage {
                Visit::InShop if near(g.body.at, 1.6) && flat(hero.velocity).length() < SOFT && g.moves <= 0.0 => {
                    Some((TALK, "E  PICK UP THE SNAKE", Deed::PickSnake))
                }
                Visit::Carried if self.free_here(hero, places) => Some((TALK, "E  LET THE SNAKE GO", Deed::FreeSnake)),
                Visit::Freed if folk.beside(Who::Keeper, hero) => Some((TALK, "E  SAY THAT IT IS GONE", Deed::TellKeeper)),
                _ => None,
            },
        }
    }
    fn free_here(&self, hero: &Hero, places: &Places) -> bool {
        matches!(&self.job, Job::Guest(g) if g.good(places, hero.here()))
    }

    pub fn act(&mut self, deed: Deed, hero: &Hero, solids: &World, told: &mut Told) {
        match (&mut self.job, deed) {
            (Job::Theft(t), Deed::Follow) => {
                t.start(Chase::Goes, 16.0);
                t.calm = 5.0;
                told.speak(Who::Robbed, "Would you? It always goes the same way. I am told they have a place.");
                told.reply("Follow the raccoon. Not too near, and not too far behind.");
            }
            (Job::Theft(t), Deed::PickWatch) => {
                t.start(Chase::Found, WAITS);
                told.sound("metal_light", hero.at, 0.4, 1.4);
                told.reply("A wristwatch, hardly chewed. Bring it back.");
            }
            (Job::Theft(_), Deed::GiveWatch) => {
                told.speak(Who::Robbed, "It still runs! Ten minutes slow, but so was I. Here, for your trouble.");
                told.add(News::Pay { amount: WATCH_PAY, why: "A watch brought back" });
                self.end(told);
            }
            (Job::Guest(g), Deed::PickSnake) => {
                (g.stage, g.left) = (Visit::Carried, WAITS);
                told.sound("hiss", hero.at, 0.3, 1.3);
                told.reply("It is calm, and heavier than it looks. Take it to a tree, well away from the shop.");
            }
            (Job::Guest(g), Deed::FreeSnake) => {
                g.left = WAITS;
                self.free(hero, solids);
                told.reply("It does not look back. The shop will want to know.");
            }
            (Job::Guest(_), Deed::TellKeeper) => {
                told.speak(Who::Keeper, "Gone? Good. It never bought anything. Take this, please.");
                told.add(News::Pay { amount: SNAKE_PAY, why: "A snake moved out" });
                self.end(told);
            }
            _ => {}
        }
    }

    /// Hit or shot at: nobody is paid for that, and the animal is off.
    pub fn struck(&mut self, near: impl Fn(&Creature) -> bool, from: Vec2, solids: &World, told: &mut Told) -> Option<Vec3> {
        let body = match &self.job {
            Job::Theft(t) if matches!(t.stage, Chase::Calls | Chase::Goes | Chase::Rests) => t.body,
            Job::Guest(g) if g.stage == Visit::InShop => g.body,
            _ => return None,
        };
        if !near(&body) {
            return None;
        }
        told.sound("yelp", body.at, 0.4, 1.5);
        told.tell("It is off. That was not the kind of help anybody asked for.");
        self.leaves(body, from, solids);
        self.end(told);
        Some(body.at)
    }

    /// Where to go now.
    pub fn mark(&self) -> Option<Vec3> {
        Some(match &self.job {
            Job::None => return None,
            Job::Theft(t) => match t.stage {
                Chase::Calls | Chase::Found => t.post,
                Chase::Dropped => t.way[t.way.len() - 1],
                Chase::Goes | Chase::Rests => t.body.at,
            },
            Job::Guest(g) => match g.stage {
                Visit::InShop => g.shop.door,
                Visit::Carried => g.tree.unwrap_or(g.shop.door + lift(g.shop.out * FAR_OUT, 0.0)),
                Visit::Freed => g.shop.stand,
            },
        })
    }

    /// The animals of it that are there now.
    pub fn all(&self) -> impl Iterator<Item = &Creature> {
        let mine = match &self.job {
            Job::Theft(t) if !matches!(t.stage, Chase::Dropped | Chase::Found) => Some(&t.body),
            Job::Guest(g) if g.stage != Visit::Freed => Some(&g.body),
            _ => None,
        };
        mine.into_iter().chain(self.goer.as_ref().map(|g| &g.body))
    }

    pub fn draw(&self, t: f32, shapes: &Shapes, eye: &Eye, out: &mut Batch) {
        self.all().for_each(|c| shapes.draw(&c.between(t), eye, out));
        if let Job::Theft(j) = &self.job
            && j.stage == Chase::Dropped
        {
            let at = j.way[j.way.len() - 1];
            if eye.sees(at, reach(Kind::Raccoon).1).is_some() {
                // It turns a little in the light: easier to find.
                let turn = Affine3A::from_rotation_y(eye.time * 0.7);
                out.part(&loot(), &(Affine3A::from_translation(at + Vec3::Y * 0.07) * Affine3A::from_scale(Vec3::splat(1.4)) * turn));
            }
        }
    }
}

/// Beside the way out of a shop the player is asked in; only used to look at one.
#[cfg(test)]
pub(crate) fn shop_at(door: Vec3) -> Shop {
    let place = |d: f32, s: f32| door + lift(Vec2::NEG_Y * d + crate::creature::left(Vec2::Y) * s, 0.0);
    Shop { door, out: Vec2::Y, stand: place(-4.6, 1.4), floor: [place(1.6, 1.3), place(2.6, -1.2), place(3.2, 1.0)] }
}
