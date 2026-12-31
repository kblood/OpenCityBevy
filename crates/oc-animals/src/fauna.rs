//! All animals together: moves them in fixed steps, and passes on what they hear and what is done to them.

use crate::{
    batch::{Batch, Eye, Shapes},
    bay::Bay,
    birds::Birds,
    creature::{Creature, flat},
    lake::Lake,
    pets::Pets,
    places::Places,
    signs::Sign,
    walks::Walks,
    wants::{Din, Hero, Leg, Senses, Told},
};
use glam::Vec3;

pub const STEP: f32 = 1.0 / 30.0;
/// Steps between two looks at who comes and who goes.
const PLAN: u32 = 24;
/// Who moves farther than this in one plan came by another way than on foot or wheels.
const LEAP: f32 = 120.0;

pub struct Fauna {
    pub birds: Birds,
    pub pets: Pets,
    pub walks: Walks,
    pub bay: Bay,
    pub lake: Lake,
    pub signs: Vec<Sign>,
    pub places: Places,
    /// The last shot hit a cat or a dog: somebody's.
    pub tame: bool,
    /// Time not yet stepped.
    owed: f32,
    tick: u32,
    /// Where the camera was at the last plan.
    seen_from: Option<Vec3>,
}

/// How much of a bite is dealt: it hurts, but it never takes the last tenth of somebody.
pub fn spare(health: f32, amount: f32) -> f32 {
    amount.min(health - 10.0).max(0.0)
}

impl Fauna {
    pub fn new(seed: u64, places: Places, legs: Vec<Leg>, signs: Vec<Sign>) -> Fauna {
        Fauna {
            birds: Birds::new(seed ^ 0xB1),
            pets: Pets::new(seed ^ 0xCA7),
            walks: Walks::new(seed ^ 0xD06, legs),
            bay: Bay::new(seed ^ 0xF15),
            lake: Lake::new(seed ^ 0xA11),
            signs,
            places,
            tame: false,
            owed: 0.0,
            tick: 0,
            seen_from: None,
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &Creature> {
        let dogs = self.walks.list.iter().chain(&self.walks.guests).map(|w| &w.dog);
        self.birds.all().chain(self.pets.list.iter().map(|p| &p.body)).chain(dogs).chain(self.bay.all()).chain(self.lake.all())
    }

    pub fn advance(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        self.owed = (self.owed + dt).min(4.0 * STEP);
        while self.owed >= STEP {
            self.owed -= STEP;
            if self.tick.is_multiple_of(PLAN) {
                self.plan(s, told);
            }
            self.tick = self.tick.wrapping_add(1);
            self.birds.step(s, &self.places, told, STEP);
            self.pets.step(s, &self.places, told, STEP);
            self.walks.step(s, told, STEP);
            self.bay.step(s, told, STEP);
            self.lake.step(s, STEP);
        }
    }

    fn plan(&mut self, s: &Senses, told: &mut Told) {
        let fresh = self.seen_from.is_none_or(|e| flat(e).distance(flat(s.eye)) > LEAP);
        self.seen_from = Some(s.eye);
        // After a leap a few plans at once fill the place.
        for _ in 0..if fresh { 3 } else { 1 } {
            self.birds.plan(s, &self.places, fresh);
            self.pets.plan(s, &self.places, fresh);
            let strays = self.walks.plan(s, fresh, told);
            self.pets.list.extend(strays);
        }
        self.bay.plan(s, fresh);
        self.lake.plan(s);
    }

    pub fn hear(&mut self, at: Vec3, din: Din, told: &mut Told) {
        self.birds.hear(at, din, &self.places, told);
        self.pets.hear(at, din, told);
        self.walks.hear(at, din, told);
        self.bay.hear(at, din, told);
        self.lake.hear(at, din);
    }

    /// The player whistles: dogs know what that is, and pigeons right beside it go up as at a horn.
    pub fn whistled(&mut self, at: Vec3, told: &mut Told) {
        self.pets.whistled(at, &self.places, told);
        self.birds.hear(at, Din::Horn, &self.places, told);
    }

    /// A shot from one place to where it ended.
    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> bool {
        let hits = [
            self.birds.shot(from, to, told),
            self.pets.shot(from, to, told),
            self.walks.shot(from, to, told),
            self.bay.shot(from, to, told),
            self.lake.shot(from, to),
        ];
        self.tame = hits[1] || hits[2];
        hits.contains(&true)
    }

    /// A fist, a bat or a knife that ends at a place.
    pub fn blow(&mut self, at: Vec3, reach: f32, told: &mut Told) -> bool {
        self.pets.blow(at, reach, told) || self.walks.blow(at, reach, told) || self.lake.blow(at, reach) || self.bay.blow(at, reach, told)
    }

    /// What the player may do with the animal beside them.
    pub fn offer(&self, hero: &Hero) -> Option<&'static str> {
        self.pets.offer(hero).or_else(|| self.walks.offer(hero))
    }
    /// The words of the board in front of the player.
    pub fn reads(&self, hero: &Hero) -> Option<&'static str> {
        self.signs.iter().find(|s| s.is_read_from(hero.at)).map(|s| s.picture.words())
    }
    pub fn interact(&mut self, hero: &Hero, told: &mut Told) {
        if self.pets.offer(hero).is_some() {
            self.pets.stroke(hero, told);
        } else {
            self.walks.stroke(hero, told);
        }
    }

    pub fn draw(&self, shapes: &Shapes, eye: &Eye, out: &mut Batch) {
        // They are drawn one step late, on their way to where they are.
        let t = self.owed / STEP;
        self.all().for_each(|c| shapes.draw(&c.between(t), eye, out));
        self.signs.iter().for_each(|s| shapes.board(s, eye, out));
        for (hand, neck) in self.walks.list.iter().chain(&self.walks.guests).filter_map(|w| w.lead()) {
            shapes.lead(hand, neck, eye, out);
        }
    }
}
