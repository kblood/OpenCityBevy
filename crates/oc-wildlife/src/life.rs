//! All of it together: moves everything in fixed steps, passes on what the animals hear and what is done to them, and says what the
//! player can do.

use crate::{
    batch::{Batch, Eye, Shapes},
    bugs::{Air, Homes},
    creature::{Creature, Kind, Luck, flat, off_line},
    jobs::Jobs,
    places::{Places, Site},
    rounds::Round,
    small::{Doing as Does, Small, Smalls},
    station::{self, Station, Tuft},
    wants::{Deed, Din, FIXED, Folk, Hero, Mover, News, Offer, Senses, Told, Who},
    wild::Wild,
};
use glam::Vec3;
use oc_city::collide::{Obb, World};

pub const STEP: f32 = 1.0 / 30.0;
/// Steps between two looks at who comes and who goes.
const PLAN: u32 = 24;
/// Who moves farther than this in one plan came by another way than on foot or wheels.
const LEAP: f32 = 120.0;
/// A pony one can stroke gives way to whatever else the key does here; the ranks below are the game's own.
const STROKE: u8 = 4;
/// So near somebody sees that an animal is struck, and does not say so again for so long.
const SEEN: f32 = 25.0;
const AGAIN: f32 = 20.0;
const OBJECTIONS: [&str; 4] = [
    "Hey! What has it ever done to you?",
    "Leave it alone! It lives here.",
    "Shame on you. Pick on a vending machine.",
    "I saw that! Its mother saw that, too.",
];

pub struct Life {
    pub wild: Wild,
    pub smalls: Smalls,
    pub round: Round,
    pub jobs: Jobs,
    pub places: Places,
    /// Where the ranger, the robbed and the shopkeeper are; the game says so.
    pub folk: Folk,
    /// There is room for the ranger's hut.
    pub hut: bool,
    /// How many flowers and tufts were put somewhere since the places were found.
    pub grown: u32,
    /// Time not yet stepped.
    owed: f32,
    tick: u32,
    /// Where the camera was at the last plan.
    seen_from: Option<Vec3>,
    /// Until somebody objects again.
    cross: f32,
    luck: Luck,
}

/// What grows and flies round a place. It is found anew only together with the picture of what stands still.
#[derive(Default)]
pub struct Near {
    tufts: Vec<Tuft>,
    homes: Homes,
}

/// So much health no animal takes from anybody.
const LAST: f32 = 10.0;
/// How much of a blow is dealt: it hurts, but it never takes the last tenth of somebody.
pub fn spare(health: f32, amount: f32) -> f32 {
    amount.min(health - LAST).max(0.0)
}
/// Whether somebody is so badly hurt that nothing goes for them.
pub fn weak(health: f32) -> bool {
    health < LAST + 1.0
}

impl Life {
    pub fn new(seed: u64, places: Places, hut: bool) -> Life {
        Life {
            wild: Wild::new(seed ^ 0xB0A2),
            smalls: Smalls::new(seed ^ 0x5A11),
            round: Round::default(),
            jobs: Jobs::new(seed ^ 0x70B5),
            places,
            folk: Folk::default(),
            hut,
            grown: 0,
            owed: 0.0,
            tick: 0,
            seen_from: None,
            cross: 0.0,
            luck: Luck(seed ^ 0x0B1E),
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &Creature> {
        self.wild.all().map(|b| &b.body).chain(self.smalls.list.iter().map(|b| &b.body)).chain(self.jobs.all())
    }
    /// Those who are on their feet: nobody takes a picture of the others.
    fn well(&self) -> impl Iterator<Item = &Creature> {
        let wild = self.wild.all().filter(|b| !b.down()).map(|b| &b.body);
        wild.chain(self.smalls.list.iter().filter(|b| !b.down()).map(|b| &b.body))
    }

    pub fn advance(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        self.owed = (self.owed + dt).min(4.0 * STEP);
        self.cross -= dt;
        while self.owed >= STEP {
            self.owed -= STEP;
            if self.tick.is_multiple_of(PLAN) {
                self.plan(s, told);
            }
            self.tick = self.tick.wrapping_add(1);
            self.wild.step(s, &self.places, told, STEP);
            if let Some(at) = self.jobs.runs().filter(|at| self.places.on_road(flat(*at))) {
                self.wild.crossing(at, s, told);
            }
            self.smalls.step(s, &self.places, told, STEP);
            self.jobs.step(s, &self.folk, told, STEP);
        }
    }

    fn plan(&mut self, s: &Senses, told: &mut Told) {
        let fresh = self.seen_from.is_none_or(|e| flat(e).distance(flat(s.eye)) > LEAP);
        self.seen_from = Some(s.eye);
        let dt = STEP * PLAN as f32;
        // After a leap a few plans at once fill the place.
        for i in 0..if fresh { 3 } else { 1 } {
            self.wild.plan(s, &self.places, fresh, if i == 0 { dt } else { 0.0 });
            self.smalls.plan(s, &self.places, fresh);
        }
        self.round.plan(s, self.hut, fresh, told);
        self.jobs.plan(s, &self.places, told, dt);
    }

    pub fn hear(&mut self, at: Vec3, din: Din, s: &Senses) {
        self.wild.hear(at, din, s);
        self.smalls.hear(at, din, s, &self.places);
    }

    /// Somebody near by has seen what the player did, and says so. Nothing else comes of it, and nobody is paid.
    fn objects(&mut self, hit: Vec3, s: &Senses, told: &mut Told) {
        let seen = s.movers.iter().any(|m| !m.player && !m.is_vehicle() && m.at.distance(hit) < SEEN);
        if seen && self.cross <= 0.0 {
            self.cross = AGAIN;
            told.add(News::Speak { who: "Passer-by", text: OBJECTIONS[self.luck.below(OBJECTIONS.len())] });
        }
    }

    /// A shot from one place to where it ended.
    pub fn shot(&mut self, from: Vec3, to: Vec3, by_player: bool, s: &Senses, told: &mut Told) {
        let near = |c: &Creature| off_line(c.middle(), from, to) < c.kind.girth().0 * c.size;
        if by_player {
            // Nobody has anything to say against somebody with a licence.
            if let Some((hit, legal)) = self.wild.hunted(from, to, s, told) {
                if !legal {
                    self.objects(hit, s, told);
                }
                return;
            }
        }
        let hits = [
            if by_player { None } else { self.wild.shot(from, to, told) },
            self.smalls.shot(from, to, told),
            self.jobs.struck(near, flat(from), s.solids, told),
        ];
        if let Some(hit) = hits.into_iter().flatten().next().filter(|_| by_player) {
            self.objects(hit, s, told);
        }
    }

    /// The player's fist, bat or knife ends at a place.
    pub fn blow(&mut self, at: Vec3, reach: f32, s: &Senses, told: &mut Told) {
        let near = |c: &Creature| c.middle().distance(at) < reach;
        let hit = self
            .wild
            .blow(at, reach, told)
            .or_else(|| self.smalls.blow(at, reach, told))
            .or_else(|| self.jobs.struck(near, flat(at), s.solids, told));
        if let Some(hit) = hit {
            self.objects(hit, s, told);
        }
    }

    /// What the player can do here and now.
    pub fn offer(&self, s: &Senses) -> Option<Offer> {
        let hero = s.hero.filter(Hero::free)?;
        let stroke = self.wild.tame(&hero).map(|(i, k)| (STROKE, "E  STROKE THE PONY", Deed::Stroke(i, k)));
        let round = self.round.offer(s, &hero, &self.folk, self.hut, self.well());
        let all = [self.jobs.offer(&hero, &self.folk, &self.places), round, stroke];
        all.into_iter().flatten().reduce(|a, b| if b.0 > a.0 { b } else { a })
    }

    pub fn act(&mut self, deed: Deed, hero: &Hero, solids: &World, told: &mut Told) {
        match deed {
            Deed::Stroke(i, k) => {
                // They may have changed places since.
                if self.wild.tame(hero) == Some((i, k)) {
                    self.wild.stroke((i, k), hero, told);
                }
            }
            Deed::Board | Deed::Borrow | Deed::HandIn | Deed::Ask | Deed::Snap(_) => self.round.act(deed, hero, self.places.marsh, told),
            _ => self.jobs.act(deed, hero, solids, told),
        }
    }

    /// What is solid of the animals, and from [`FIXED`] on of the ranger's things.
    pub fn bulk(&self, eye: Vec3, movers: &[Mover]) -> impl Iterator<Item = (u32, Obb)> {
        let fixed = station::solids(self.places.marsh).into_iter().skip(if self.hut { 0 } else { 2 });
        let animals = self.wild.bulk(eye, movers).enumerate().map(|(i, b)| (i as u32, b));
        animals.chain(fixed.enumerate().map(|(i, b)| (FIXED + i as u32, b)))
    }

    /// Where the marks on the map are: the ranger, and whatever is to be done now.
    pub fn marks(&self) -> [(&'static str, Option<Vec3>); 2] {
        [("wildlife/ranger", self.round.mark(self.hut)), ("wildlife/job", self.jobs.mark())]
    }

    /// Which way somebody of ours looks who has nothing else to do.
    pub fn looks(&self, who: Who, at: Vec3, hero: Option<Hero>) -> Option<f32> {
        match who {
            Who::Robbed if self.jobs.mark().is_some_and(|m| m.distance(at) > 3.0) => {
                self.jobs.mark().map(|m| crate::creature::yaw_of(flat(m - at)))
            }
            _ => Round::greets(hero, at),
        }
    }

    /// What stands still round a place.
    pub fn still(&self, station: &Station, from: Vec3, out: &mut Batch) {
        station.still(&self.places, self.hut, from, out);
    }
    /// What grows and flies round there.
    pub fn near(&self, from: Vec3) -> Near {
        Near { tufts: station::swaying(&self.places, from), homes: Homes::near(&self.places, from) }
    }
    /// What moves. `near` was found where the picture of what stands still was made.
    pub fn draw(&self, shapes: &Shapes, station: &Station, near: &Near, air: &Air, eye: &Eye, out: &mut Batch) {
        // They are drawn one step late, on their way to where they are.
        let t = self.owed / STEP;
        let dead = self.wild.dead.iter().filter(|b| !b.hidden).map(|b| &b.body);
        let all = self.wild.all().map(|b| &b.body).chain(dead).chain(self.smalls.list.iter().map(|b| &b.body));
        // In one step nobody goes farther than this.
        for body in all.filter(|c| eye.may_see(c.at, 3.0)) {
            shapes.draw(&body.between(t), eye, out);
        }
        self.jobs.draw(t, shapes, eye, out);
        station.sways(&near.tufts, eye, out);
        // From high up in the air there are no insects.
        if eye.at.y < 30.0 {
            near.homes.draw(air, eye, shapes, out);
        }
    }

    /// For trying it out: a home for one kind right there, or one small animal on the ground.
    pub fn place(&mut self, kind: Kind, at: Vec3) {
        if matches!(kind.rig(), crate::creature::Rig::Insect) {
            let homes = match kind {
                Kind::Firefly => &mut self.places.tufts,
                Kind::Dragonfly => &mut self.places.banks,
                _ => &mut self.places.flowers,
            };
            homes.put(flat(at), at);
            self.grown += 1;
        } else if kind.feral() {
            self.wild.asked = Some(Site { id: self.luck.roll(), kind, at: flat(at), range: 7.0, road: None });
        } else {
            self.smalls.list.push(Small::new(kind, at, Does::Idle, &mut self.luck));
        }
    }
    /// The same for the errands: the next plan has one, if there is a place for it.
    pub fn soon(&mut self) {
        self.jobs.soon();
    }
}

impl Kind {
    /// Whether it lives in the open country or the wetland.
    pub fn feral(self) -> bool {
        use Kind::*;
        matches!(self, Deer | Boar | Fox | Rabbit | Armadillo | Otter | Bear | Pony | Snake)
    }
}
