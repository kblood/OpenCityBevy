//! All of them together: who is there while the player is near, who takes a duck, what a shot does, and the struggle.

use crate::{
    mind::{Does, Gator, HOLDS, PRESSES, REACH, WRINGS},
    model,
    places::{Board, DENS, FIRST, Home, Kind, Part, bed, boards, nest},
    wants::{Hero, News, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_beasts::{
    Long, Model,
    luck::{Luck, ahead, flat, lift, off_line},
};
use oc_city::collide::{Kind as Solid, Obb, World};

/// They are there from here on, and gone from there on.
pub const COMES: f32 = 170.0;
pub const GOES: f32 = 200.0;
/// Strays have numbers of their own.
pub const STRAYS: u32 = 1900;
/// So many days until another one lives where one was shot.
const EMPTY: u32 = 3;
/// They forget who they had before.
const FORGETS: f32 = 90.0;
/// So long after the last shot a wound is as good as new: sooner than the hunt forgets who made it (180 s).
const HEALS: f32 = 170.0;
pub const YOUNG: usize = 5;

/// The shapes, made once.
pub struct Models {
    pub alligator: Model,
    pub crocodile: Model,
    pub giant: Model,
    pub hatchling: Model,
    pub nest: Model,
    pub board: Model,
    pub egret: Model,
    pub duck: Model,
    pub boar: Model,
    pub tape: oc_beasts::Part,
    /// Where the eyes are, in the same order as the first three.
    pub eyes: [[Vec3; 2]; 3],
}
impl Default for Models {
    fn default() -> Models {
        let (alligator, crocodile, giant) = (model::alligator(), model::crocodile(), model::giant());
        let eyes = |l: Long, m: &Model| model::eyes(&l, m);
        Models {
            eyes: [
                eyes(model::alligator_measures(), &alligator),
                eyes(model::crocodile_measures(), &crocodile),
                eyes(model::giant_measures(), &giant),
            ],
            alligator,
            crocodile,
            giant,
            hatchling: model::hatchling(),
            nest: model::nest(),
            board: model::board(),
            egret: model::egret(),
            duck: model::duck(),
            boar: model::boar(),
            tape: model::tape(),
        }
    }
}
impl Models {
    pub fn of(&self, g: &Gator) -> (&Model, &[Vec3; 2]) {
        match (g.part, g.kind) {
            (Part::Landlord, _) => (&self.giant, &self.eyes[2]),
            (_, Kind::Crocodile) => (&self.crocodile, &self.eyes[1]),
            _ => (&self.alligator, &self.eyes[0]),
        }
    }
}

/// Egrets that fly up where something moves under them.
#[derive(Clone, Copy, Debug)]
pub struct Flush {
    pub at: Vec3,
    pub away: Vec2,
    pub since: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dish {
    Fish,
    Duck,
    Boar,
}
/// Something eats, and something else hunts it. Of the end one sees a splash.
#[derive(Clone, Copy, Debug)]
pub struct Meal {
    pub what: Dish,
    pub at: Vec3,
    pub by: u32,
    pub yaw: f32,
    pub since: f32,
    /// It got away, and runs or flies since then.
    pub escaped: Option<f32>,
}

/// What a shot did, for the hunt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub kind: Kind,
    /// What the hunt calls it: a mother at her nest is protected, and no game.
    pub name: &'static str,
    pub id: u32,
    pub length: f32,
    pub at: Vec3,
    pub dead: bool,
    /// The hunt must not hear of it: it had the player, or was coming for them.
    pub defence: bool,
}

pub struct Pack {
    pub all: Vec<Gator>,
    pub luck: Luck,
    pub flushes: Vec<Flush>,
    pub meal: Option<Meal>,
    pub boards: Vec<Board>,
    /// The nest while the mother is there, and the ground under each of the young.
    pub nest: Option<(Vec3, [f32; YOUNG])>,
    /// Presses of the key since one of them has the player.
    pub presses: u32,
    /// Bites in this encounter, and seconds since the last one.
    pub bites: u32,
    pub since: f32,
    /// Numbers of those that were shot, and when.
    gone: Vec<(u32, u32)>,
    looks: u32,
    next_meal: f32,
}
impl Pack {
    pub fn new(seed: u64) -> Pack {
        Pack {
            all: Vec::new(),
            luck: Luck(seed),
            flushes: Vec::new(),
            meal: None,
            boards: Vec::new(),
            nest: None,
            presses: 0,
            bites: 0,
            since: 0.0,
            gone: Vec::new(),
            looks: 0,
            next_meal: 40.0,
        }
    }
    /// For a new city.
    pub fn settle(&mut self, solids: &World) {
        let gone = std::mem::take(&mut self.gone);
        *self = Pack { boards: boards(solids), gone, ..Pack::new(self.luck.0) };
    }

    /// For another game in the same city.
    pub fn anew(&mut self, seed: u64) {
        *self = Pack { boards: std::mem::take(&mut self.boards), ..Pack::new(seed) };
    }

    pub fn get(&self, id: u32) -> Option<&Gator> {
        self.all.iter().find(|g| g.id == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Gator> {
        self.all.iter_mut().find(|g| g.id == id)
    }
    pub fn holder(&self) -> Option<&Gator> {
        self.all.iter().find(|g| g.does == Does::Holds)
    }
    /// The nearest one with a name out of a script.
    pub fn nearest(&self, name: &str, to: Vec3) -> Option<Vec3> {
        let fits = |g: &&Gator| match name {
            "giant" => g.part == Part::Landlord,
            "mother" => g.part == Part::Mother,
            "stray" => g.part == Part::Stray,
            _ => g.kind.name() == name,
        };
        let far = |g: &&Gator| g.beast.at.distance_squared(to);
        self.all.iter().filter(fits).min_by(|a, b| far(a).total_cmp(&far(b))).map(|g| g.beast.at)
    }

    /// Who is there now. Nobody is while the player is elsewhere.
    fn plan(&mut self, s: &Senses) {
        self.looks += 1;
        if self.looks % 15 != 1 {
            return;
        }
        let eye = flat(s.eye);
        self.gone.retain(|g| s.day < g.1 + EMPTY && s.day >= g.1);
        self.all.retain(|g| {
            let far = g.here().distance(eye);
            // What the hunt has taken up stays until the hunt gives it back, also far away in the boot of a car.
            g.part == Part::Stray || g.does == Does::Holds || g.hauled || g.prize || far < if g.does == Does::Dead { COMES } else { GOES }
        });
        for (i, d) in DENS.iter().enumerate() {
            let id = FIRST + i as u32;
            if d.land.distance_squared(eye) > COMES * COMES || self.get(id).is_some() || self.gone.iter().any(|g| g.0 == id) {
                continue;
            }
            let Some(home) = d.home(s) else { continue };
            // Never upon somebody who is already there.
            let taken = |p: Vec2| s.hero.is_some_and(|h| flat(h.at).distance(p) < 10.0) || s.movers.iter().any(|m| m.gap(p) < 8.0);
            let ashore = s.sunny() && self.luck.unit() > 0.2 || matches!(d.part, Part::Mother | Part::Landlord);
            let wet = !ashore || taken(flat(home.bank)) || d.part == Part::Landlord && !s.sunny();
            self.all.push(Gator::new(id, d.kind, d.part, d.length, home, wet, &mut self.luck));
            if d.part == Part::Mother {
                let at = nest(&home, s.solids);
                let ground = |i: usize| s.solids.ground(flat(at) + young_at(i, 0.0), at.y + 0.6, 0.0);
                self.nest = Some((at, std::array::from_fn(ground)));
            }
        }
        if self.all.iter().all(|g| g.part != Part::Mother) {
            self.nest = None;
        }
    }

    /// The trapper's stray, on dry ground without any water.
    pub fn stray(&mut self, id: u32, length: f32, at: Vec3) {
        let home = Home { bank: at, water: flat(at), level: -100.0, leash: 0.0 };
        self.all.push(Gator::new(id, Kind::Alligator, Part::Stray, length, home, false, &mut self.luck));
    }

    pub fn step(&mut self, models: &Models, s: &Senses, told: &mut Told, dt: f32) {
        self.plan(s);
        self.since += dt;
        if self.since > FORGETS {
            self.bites = 0;
        }
        for f in &mut self.flushes {
            f.since += dt;
        }
        self.flushes.retain(|f| f.since < 6.0);
        if self.all.is_empty() {
            self.meal = None;
            return;
        }
        let held = self.holder().map(|g| g.id);
        let first = told.0.len();
        // One at a time: while one has the player, the others keep off.
        let kept = Senses { hero: s.hero.map(|h| Hero { busy: true, ..h }), ..*s };
        let mut holder = held;
        for g in &mut self.all {
            let before = g.does;
            g.beast.keep(dt);
            let s = if holder.is_some_and(|h| h != g.id) { &kept } else { s };
            g.step(&models.of(g).0.build, s, &mut self.luck, told, dt);
            if g.does == Does::Holds {
                holder = Some(g.id);
            }
            // The birds see it first.
            if g.does == Does::Stalks && before == Does::Floats && self.flushes.len() < 2 {
                let away = s.hero.map_or(Vec2::X, |h| (g.here() - flat(h.at)).normalize_or(Vec2::X));
                let at = lift(g.here() + away * 1.5, g.home.level + 0.3);
                self.flushes.push(Flush { at, away, since: 0.0 });
                told.sound("flutter", at, 0.9, 0.8);
            }
            // At first light the old ones tell each other that they are still here.
            let early = (5.0..7.5).contains(&s.hour) && g.kind == Kind::Alligator && g.length > 2.4 && g.does == Does::Floats;
            if early && self.luck.often(0.012, dt) {
                told.sound("gator_bellow", g.beast.at, 1.0, 1.25 - 0.1 * g.length);
                told.add(News::Splash { at: g.beast.at, size: 0.5 });
            }
        }
        // Two bites with a warning in between are two chances.
        for n in &mut told.0[first..] {
            if let News::Bite { last, .. } = n {
                *last = self.bites > 0;
                self.bites += 1;
                self.since = 0.0;
            }
        }
        self.struggle(held, s, told, dt);
        self.eats(s, told, dt);
        if let Some((at, _)) = self.nest
            && s.eye.distance(at) < 28.0
            && self.luck.often(0.35, dt)
        {
            told.sound("hatchling", at, 0.6, self.luck.between(0.9, 1.2));
        }
    }

    fn struggle(&mut self, before: Option<u32>, s: &Senses, told: &mut Told, dt: f32) {
        let Some((id, t, at)) = self.holder().map(|g| (g.id, g.t, g.snout())) else {
            if let Some(it) = before.and_then(|id| self.get(id)).map(|g| g.here()) {
                let near = |h: Hero| h.on_foot && !h.busy && s.is_wet(&h) && flat(h.at).distance(it) < 2.0 * REACH;
                if self.presses < PRESSES && s.hero.is_some_and(near) {
                    told.tell("IT HAS LET GO · OUT OF THE WATER");
                }
                // Time to get out for everybody, whoever else lives here.
                self.all.iter_mut().for_each(|g| g.rest = g.rest.max(10.0));
            }
            self.presses = 0;
            return;
        };
        if before.is_none() {
            self.presses = 0;
        }
        if (t as u32) != ((t - dt).max(0.0) as u32) && t < HOLDS {
            told.add(News::Bite { at, amount: WRINGS, push: Vec3::ZERO, last: self.bites > 1 });
        }
        // Whoever is dead or gone is let go.
        if s.hero.is_none_or(|h| !h.on_foot) {
            self.let_go(id, told);
        }
    }
    fn let_go(&mut self, id: u32, told: &mut Told) {
        let luck = &mut self.luck;
        if let Some(g) = self.all.iter_mut().find(|g| g.id == id) {
            g.lets_go(luck, told);
        }
    }
    /// The key, while one of them holds on.
    pub fn press(&mut self, told: &mut Told) {
        let Some((id, at)) = self.holder().map(|g| (g.id, g.snout())) else { return };
        self.presses += 1;
        told.add(News::Splash { at, size: 0.5 });
        if self.presses >= PRESSES {
            self.let_go(id, told);
            told.add(News::Reply("FREE · NOW OUT OF THE WATER, IT IS ONLY OFFENDED".into()));
        }
    }

    /// Now and then one takes something, if somebody is there to see it, and not too near.
    fn eats(&mut self, s: &Senses, told: &mut Told, dt: f32) {
        let Some(mut m) = self.meal else {
            self.next_meal -= dt;
            if self.next_meal > 0.0 {
                return;
            }
            self.next_meal = 12.0;
            let Some(h) = s.hero else { return };
            let good = |g: &&Gator| {
                let far = g.here().distance(flat(h.at));
                g.does == Does::Floats && g.length > 1.8 && (16.0..70.0).contains(&far)
            };
            let Some(g) = self.all.iter().find(good) else { return };
            let what = *self.luck.pick(&[Dish::Fish, Dish::Fish, Dish::Duck, Dish::Duck, Dish::Boar]);
            let yaw = self.luck.between(-3.1, 3.1);
            let level = g.home.level;
            let deep = |p: &Vec2| bed(s.solids, *p, level) < level - 0.25 && (s.water)(*p) > -50.0;
            let at = match what {
                // A boar comes down to the bank to drink.
                Dish::Boar => Some(flat(g.home.bank)).filter(|b| b.distance(flat(h.at)) > 16.0),
                _ => (0..8).map(|i| g.here() + ahead(yaw + i as f32 * 0.8) * 6.0).find(deep),
            };
            let Some(p) = at else { return };
            let y = if what == Dish::Boar { bed(s.solids, p, level) } else { level };
            self.next_meal = self.luck.between(70.0, 150.0);
            let yaw = if what == Dish::Boar { oc_beasts::luck::yaw_of(g.home.water - p) } else { yaw };
            self.meal = Some(Meal { what, at: lift(p, y), by: g.id, yaw, since: 0.0, escaped: None });
            return;
        };
        m.since += dt;
        if let Some(t) = &mut m.escaped {
            *t += dt;
            let on = *t < 5.0;
            self.meal = on.then_some(m);
            return;
        }
        let Some(g) = self.all.iter_mut().find(|g| g.id == m.by) else {
            self.meal = None;
            return;
        };
        let near = s.hero.is_some_and(|h| h.at.distance(m.at) < 11.0);
        let hunting = matches!(g.does, Does::Hunts(_));
        if near || m.since > 5.0 && !hunting && g.does != Does::Floats || m.since > 20.0 {
            // Somebody came: the one looks up and goes, and the other one too.
            if hunting {
                g.does(Does::Floats);
            }
            m.escaped = Some(0.0);
        } else if m.since > 5.0 && !hunting {
            g.does(Does::Hunts(flat(m.at)));
        } else if hunting && g.here().distance(flat(m.at)) < 0.5 * g.length + if m.what == Dish::Boar { 1.6 } else { 0.4 } {
            g.does(Does::Floats);
            let at = lift(flat(m.at), g.home.level);
            told.add(News::Splash { at, size: if m.what == Dish::Fish { 0.8 } else { 1.8 } });
            told.sound("splash", at, 1.0, 0.8);
            told.sound("gator_snap", at, 0.8, 1.0);
            // Mostly it goes hungry.
            if m.what != Dish::Fish && self.luck.unit() < 0.55 {
                m.escaped = Some(0.0);
            } else {
                self.meal = None;
                return;
            }
        }
        self.meal = Some(m);
    }

    // ---- what is done to them -------------------------------------------------------------------------------------------

    /// A loud noise.
    pub fn hears(&mut self, at: Vec3, reach: f32) {
        let luck = &mut self.luck;
        for g in self.all.iter_mut().filter(|g| g.beast.at.distance(at) < reach && g.does != Does::Holds) {
            g.flees(luck);
        }
    }

    /// Somebody hits out at this place. Fists have to do it twice.
    pub fn blow(&mut self, at: Vec3, armed: bool, told: &mut Told) -> bool {
        let near = |g: &&mut Gator| {
            !matches!(g.does, Does::Dead | Does::Carried | Does::Taped)
                && g.is_out()
                && (g.snout().distance(at) < 1.25 || g.beast.at.distance(at) < 0.4 * g.length + 0.5)
        };
        let Some(g) = self.all.iter_mut().find(near) else { return false };
        let head = g.snout().distance(at) < 1.25;
        g.blows += if armed || g.does == Does::Holds { 2 } else { 1 };
        told.sound("gator", g.snout(), 0.9, 1.15);
        if g.blows >= 2 {
            if g.does == Does::Holds {
                self.presses = PRESSES;
            }
            g.flees(&mut self.luck);
            told.tell(if head { "ON THE SNOUT · THAT, IT UNDERSTANDS" } else { "IT WOULD RATHER BE SOMEWHERE ELSE" });
        }
        true
    }

    /// A shot from here to there. Out of season, and for all that are protected, it is only a fright; but one that was hit in the
    /// season may be put out of its misery.
    pub fn shot(&mut self, from: Vec3, to: Vec3, open: impl Fn(&str) -> bool, day: u32, told: &mut Told) -> Option<Struck> {
        let hit = |g: &&mut Gator| {
            let long = lift(ahead(g.beast.yaw), 0.0) * g.length;
            let middle = g.beast.at + Vec3::Y * 0.05 * g.length;
            let round = 0.09 * g.length + 0.1;
            // Head, shoulders, hips, and the root of the tail.
            g.is_out() && g.does != Does::Carried && [0.42, 0.2, 0.0, -0.18].iter().any(|k| off_line(middle + long * *k, from, to) < round)
        };
        let g = self.all.iter_mut().filter(hit).min_by(|a, b| a.beast.at.distance(from).total_cmp(&b.beast.at.distance(from)))?;
        if g.does == Does::Dead {
            return None;
        }
        let defence = g.attacks() || g.part == Part::Stray;
        let name = if g.part == Part::Mother { "mother alligator" } else { g.kind.name() };
        let mut struck = Struck { kind: g.kind, name, id: g.id, length: g.length, at: g.beast.at, dead: false, defence };
        g.hisses(&mut self.luck, told);
        if g.part == Part::Landlord {
            if g.is_news() {
                told.tell("THE LANDLORD TAKES NOTE OF THAT, AND OF YOU");
            }
            struck.defence = true;
        } else if g.kind == Kind::Alligator && g.part == Part::Plain && !defence && (g.wounds > 0 || open(g.kind.name())) {
            let head = off_line(g.snout(), from, to) < 0.1 + 0.05 * g.length;
            (g.wounds, g.heals) = (g.wounds + if head { 3 } else { 1 }, HEALS);
            struck.dead = g.wounds > (g.length / 1.3) as u8;
        }
        if g.does == Does::Holds {
            self.presses = PRESSES;
        }
        if struck.dead {
            g.does(Does::Dead);
            self.gone.push((g.id, day));
        } else {
            g.flees(&mut self.luck);
        }
        Some(struck)
    }

    /// The hunt has it now: skinned, or on somebody's roof.
    pub fn taken(&mut self, id: u32) {
        self.all.retain(|g| g.id != id || g.does != Does::Dead);
    }
    /// Where the hunt has laid it down.
    pub fn haul(&mut self, id: u32, at: Vec3, yaw: f32, hidden: bool) {
        if let Some(g) = self.all.iter_mut().find(|g| g.id == id && g.does == Does::Dead) {
            (g.beast.at, g.beast.yaw, g.beast.velocity) = (at, yaw, Vec3::ZERO);
            (g.hauled, g.hidden) = (true, hidden);
        }
    }

    // ---- for the game ---------------------------------------------------------------------------------------------------

    /// The bodies that others bump into, near the player only.
    pub fn solids<'a>(&'a self, models: &'a Models, near: Vec3) -> impl Iterator<Item = (u32, Obb)> + 'a {
        let close = move |at: Vec3| at.distance_squared(near) < 45.0 * 45.0;
        let lying = self.all.iter().filter(move |g| g.is_solid() && close(g.beast.at));
        let bodies = lying.map(|g| (g.id, g.beast.solid(&models.of(g).0.build)));
        let nest = self
            .nest
            .filter(|n| close(n.0))
            .map(|(at, _)| (1, Obb::new(at + Vec3::Y * 0.25, Vec3::new(1.7, 0.7, 1.6), 0.0, 0.0, Solid::Solid)));
        let boards = self.boards.iter().enumerate().filter(move |b| close(b.1.at)).map(|(i, b)| (10 + i as u32, b.solid()));
        bodies.take(10).chain(nest).chain(boards)
    }

    pub fn reads(&self, h: &Hero) -> Option<&'static str> {
        self.boards.iter().find(|b| b.is_read_from(h.at)).map(|b| b.words)
    }

    /// Animals for the phone's camera.
    pub fn seen(&self) -> impl Iterator<Item = (&'static str, Vec3)> + '_ {
        let words = |g: &Gator| match (g.part, g.kind) {
            (Part::Landlord, _) => "the Landlord of the Hummock",
            (Part::Mother, _) => "an alligator with her young",
            (_, Kind::Crocodile) => "a crocodile",
            _ => "an alligator",
        };
        self.all.iter().filter(|g| g.is_out() && g.does != Does::Dead).map(move |g| (words(g), g.beast.at + Vec3::Y * 0.15))
    }
}

/// Where a young one creeps about the nest.
pub fn young_at(i: usize, time: f32) -> Vec2 {
    let a = i as f32 * 1.26 + 0.35 * (time * 0.13 + i as f32 * 1.7).sin();
    ahead(a) * (1.55 + 0.22 * (time * 0.21 + i as f32 * 2.3).sin())
}
