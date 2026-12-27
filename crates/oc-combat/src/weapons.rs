//! What the weapons are and how they fire: magazines, reloads, spread and recoil. Numbers from our own GameSystems weapon catalogue.

use crate::{
    arsenal::*,
    parts::{self, Part, Parts},
    throw::Thrown,
};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    pub magazine: u32,
    /// Keeps firing while the trigger is held.
    pub auto: bool,
    /// Seconds between shots.
    pub interval: f32,
    /// Seconds for a magazine, or for one round when `by_round`.
    pub reload: f32,
    pub by_round: bool,
    pub pellets: u32,
    /// Of each pellet, at the muzzle.
    pub damage: f32,
    pub range: f32,
    /// The share of the range with full damage. It then drops in a line to a third.
    pub falloff: f32,
    /// Push on the body, in newton seconds.
    pub push: f32,
    /// Spread in radians from the hip and aimed, what a shot adds, and the most it can be.
    pub hip: f32,
    pub aimed: f32,
    pub per_shot: f32,
    pub widest: f32,
    /// Kick up and to the side in radians, and how fast it settles (radians a second).
    pub kick: f32,
    pub kick_side: f32,
    pub settle: f32,
    /// Seconds to bring it up.
    pub raise: f32,
    /// How far a shot is heard.
    pub loud: f32,
    /// Can be held out of a car window.
    pub one_hand: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Club {
    /// Extra damage: 1.35 makes a blow 3.7 times as hard.
    pub damage: f32,
    pub reach: f32,
    pub speed: f32,
    pub blade: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Gun(Gun),
    Club(Club),
    Thrown(Thrown),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    /// Seconds to swap to it.
    pub swap: f32,
    /// Walking speed with it in hand.
    pub pace: f32,
}
impl Weapon {
    pub fn gun(&self) -> Option<&Gun> {
        match &self.kind {
            Kind::Gun(g) => Some(g),
            Kind::Club(_) | Kind::Thrown(_) => None,
        }
    }
    pub fn club(&self) -> Option<&Club> {
        match &self.kind {
            Kind::Club(c) => Some(c),
            Kind::Gun(_) | Kind::Thrown(_) => None,
        }
    }
    pub fn thrown(&self) -> Option<&Thrown> {
        if let Kind::Thrown(t) = &self.kind { Some(t) } else { None }
    }
    /// A gun for one hand, the only kind used in a car.
    pub fn one_handed(&self) -> bool {
        self.gun().is_some_and(|g| g.one_hand)
    }
}

/// In the order the player steps through them, after bare hands.
pub static WEAPONS: [Weapon; 20] = [
    Weapon {
        id: "knife",
        name: "Shear Field Knife",
        kind: Kind::Club(Club { damage: 1.05, reach: 0.05, speed: 1.4, blade: true }),
        swap: 0.3,
        pace: 1.0,
    },
    Weapon {
        id: "bat",
        name: "Ash Bat",
        kind: Kind::Club(Club { damage: 1.35, reach: 0.55, speed: 0.85, blade: false }),
        swap: 0.4,
        pace: 1.0,
    },
    CROWBAR,
    HAMMER,
    GOLF,
    Weapon {
        id: "pistol",
        name: "Kestrel Service",
        kind: Kind::Gun(Gun {
            magazine: 15,
            auto: false,
            interval: 0.12,
            reload: 1.15,
            by_round: false,
            pellets: 1,
            damage: 38.0,
            range: 70.0,
            falloff: 0.55,
            push: 3.8,
            hip: 0.0064,
            aimed: 0.0016,
            per_shot: 0.004,
            widest: 0.03,
            kick: 0.016,
            kick_side: 0.003,
            settle: 0.3,
            raise: 0.16,
            loud: 35.0,
            one_hand: true,
        }),
        swap: 0.32,
        pace: 1.0,
    },
    REVOLVER,
    TASER,
    Weapon {
        id: "smg",
        name: "Harrier SMG",
        kind: Kind::Gun(Gun {
            magazine: 30,
            auto: true,
            interval: 0.075,
            reload: 1.45,
            by_round: false,
            pellets: 1,
            damage: 30.0,
            range: 60.0,
            falloff: 0.5,
            push: 3.0,
            hip: 0.0085,
            aimed: 0.0026,
            per_shot: 0.0024,
            widest: 0.036,
            kick: 0.0085,
            kick_side: 0.0034,
            settle: 0.42,
            raise: 0.2,
            loud: 36.0,
            one_hand: true,
        }),
        swap: 0.42,
        pace: 0.98,
    },
    SAWNOFF,
    Weapon {
        id: "shotgun",
        name: "Brant Pump",
        kind: Kind::Gun(Gun {
            magazine: 6,
            auto: false,
            interval: 0.78,
            reload: 0.48,
            by_round: true,
            pellets: 9,
            damage: 15.0,
            range: 32.0,
            falloff: 0.3,
            push: 2.4,
            hip: 0.034,
            aimed: 0.026,
            per_shot: 0.0,
            widest: 0.04,
            kick: 0.05,
            kick_side: 0.008,
            settle: 0.3,
            raise: 0.26,
            loud: 50.0,
            one_hand: false,
        }),
        swap: 0.5,
        pace: 0.96,
    },
    Weapon {
        id: "rifle",
        name: "Corvid AR",
        kind: Kind::Gun(Gun {
            magazine: 30,
            auto: true,
            interval: 0.086,
            reload: 1.6,
            by_round: false,
            pellets: 1,
            damage: 47.0,
            range: 140.0,
            falloff: 0.6,
            push: 5.0,
            hip: 0.0042,
            aimed: 0.001,
            per_shot: 0.0022,
            widest: 0.028,
            kick: 0.0105,
            kick_side: 0.003,
            settle: 0.38,
            raise: 0.25,
            loud: 46.0,
            one_hand: false,
        }),
        swap: 0.5,
        pace: 0.96,
    },
    MARKSMAN,
    CROSSBOW,
    FLARE_GUN,
    LAUNCHER,
    GRENADE,
    FIRE_BOTTLE,
    SMOKE,
    FLARE,
];

/// By its id, or by the first word of its name in lower case.
pub fn find(id: &str) -> Option<&'static Weapon> {
    WEAPONS.iter().find(|w| w.id == id || w.name.split(' ').next().is_some_and(|n| n.eq_ignore_ascii_case(id)))
}

fn place(id: &str) -> usize {
    WEAPONS.iter().position(|w| w.id == id).unwrap_or(WEAPONS.len())
}

impl Gun {
    /// What one pellet does to a chest at `distance`.
    pub fn damage_at(&self, distance: f32) -> f32 {
        if distance > self.range {
            return 0.0;
        }
        let full = self.range * self.falloff;
        self.damage * (1.0 - 2.0 / 3.0 * ((distance - full) / (self.range - full)).clamp(0.0, 1.0))
    }

    /// The most rounds carried beside the loaded ones.
    pub fn most_spare(&self) -> u32 {
        self.magazine * 5
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Fired,
    /// Nothing loaded: a click, and a reload if there are rounds.
    Dry,
    Waiting,
}

/// The rounds in one gun.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rounds {
    pub loaded: u32,
    pub spare: u32,
    next_shot: f64,
    /// When the present step of a reload is done.
    reload_done: Option<f64>,
}
impl Rounds {
    pub fn new(gun: &Gun, rounds: u32) -> Self {
        let loaded = rounds.min(gun.magazine);
        Rounds { loaded, spare: (rounds - loaded).min(gun.most_spare()), ..Rounds::default() }
    }

    pub fn reloading(&self) -> bool {
        self.reload_done.is_some()
    }

    /// Finishes the reload steps that are due. Returns the rounds that went in.
    pub fn update(&mut self, gun: &Gun, now: f64) -> u32 {
        let mut put_in = 0;
        while let Some(done) = self.reload_done.filter(|done| *done <= now) {
            let room = gun.magazine - self.loaded.min(gun.magazine);
            let n = if gun.by_round { 1 } else { room }.min(room).min(self.spare);
            self.loaded += n;
            self.spare -= n;
            put_in += n;
            let more = gun.by_round && self.loaded < gun.magazine && self.spare > 0;
            self.reload_done = more.then(|| done + f64::from(gun.reload));
        }
        put_in
    }

    /// False when there is nothing to do: full, no rounds left, or already at it.
    pub fn reload(&mut self, gun: &Gun, now: f64) -> bool {
        if self.reloading() || self.spare == 0 || self.loaded >= gun.magazine {
            return false;
        }
        self.reload_done = Some(now.max(self.next_shot) + f64::from(gun.reload));
        true
    }

    /// Put away or knocked down: the step that was not finished is lost, no rounds are.
    pub fn stop_reload(&mut self) {
        self.reload_done = None;
    }

    /// `fresh` is a new press of the trigger, not one still held.
    pub fn trigger(&mut self, gun: &Gun, now: f64, fresh: bool) -> Trigger {
        self.update(gun, now);
        if self.reloading() {
            // A tube gun can be fired between rounds; a magazine that is out cannot.
            if !(gun.by_round && fresh && self.loaded > 0) {
                return Trigger::Waiting;
            }
            self.stop_reload();
        }
        if now < self.next_shot || !(gun.auto || fresh) {
            return Trigger::Waiting;
        }
        if self.loaded == 0 {
            return if fresh { Trigger::Dry } else { Trigger::Waiting };
        }
        self.loaded -= 1;
        self.next_shot = now + f64::from(gun.interval);
        Trigger::Fired
    }

    /// Returns how many were taken.
    pub fn add(&mut self, gun: &Gun, rounds: u32) -> u32 {
        let n = rounds.min(gun.most_spare().saturating_sub(self.spare));
        self.spare += n;
        n
    }
}

/// How far the gun has been thrown up by the last shots.
#[derive(Clone, Copy, Debug, Default)]
pub struct Recoil(f32);
impl Recoil {
    const MOST: f32 = 0.075;

    pub fn settle(&mut self, gun: &Gun, dt: f32) {
        self.0 = (self.0 - gun.settle * dt).max(0.0);
    }

    /// `aim` is 0 from the hip to 1 with the gun up.
    pub fn spread(&self, gun: &Gun, aim: f32) -> f32 {
        let steady = gun.hip + (gun.aimed - gun.hip) * aim.clamp(0.0, 1.0);
        (steady + gun.per_shot * self.0 / gun.kick).min(gun.widest)
    }

    /// The kick of one shot: up, and to the left for `chance` above a half.
    pub fn shot(&mut self, gun: &Gun, chance: f32) -> (f32, f32) {
        self.0 = (self.0 + gun.kick).min(Self::MOST);
        (gun.kick, (chance * 2.0 - 1.0) * gun.kick_side)
    }
}

/// A direction inside a cone, even over its area. `a` and `b` are chances from 0 to 1.
pub fn scatter(way: Vec3, spread: f32, a: f32, b: f32) -> Vec3 {
    let side = way.cross(if way.y.abs() > 0.99 { Vec3::X } else { Vec3::Y }).normalize_or_zero();
    let up = side.cross(way);
    let (sin, cos) = (std::f32::consts::TAU * a).sin_cos();
    (way + (side * cos + up * sin) * (b.sqrt() * spread)).normalize_or(way)
}

#[derive(Clone, Copy, Debug)]
pub struct Carried {
    pub weapon: &'static Weapon,
    /// Of a thrown weapon `loaded` is how many there are.
    pub rounds: Rounds,
    pub parts: Parts,
    /// Paid for in a shop: an arrest does not cost it.
    pub bought: bool,
}
impl Carried {
    /// The gun with its parts on.
    pub fn gun(&self) -> Option<&'static Gun> {
        parts::fitted(self.weapon, self.parts)
    }

    /// How many more of a thrown weapon, or rounds for a gun, [`Arms::give`] would take.
    pub fn room(&self) -> u32 {
        let thrown = self.weapon.thrown().map_or(0, |t| t.most.saturating_sub(self.rounds.loaded));
        self.gun().map_or(thrown, |g| g.most_spare().saturating_sub(self.rounds.spare))
    }
}

/// Everything somebody carries, and what is in the hand.
#[derive(Clone, Debug, Default)]
pub struct Arms {
    carried: Vec<Carried>,
    held: Option<&'static str>,
    last: Option<&'static str>,
    /// Drawing the weapon until then.
    pub ready_at: f64,
}
impl Arms {
    pub fn all(&self) -> &[Carried] {
        &self.carried
    }
    pub fn held(&self) -> Option<&Carried> {
        self.held.and_then(|id| self.carried.iter().find(|c| c.weapon.id == id))
    }
    pub fn held_mut(&mut self) -> Option<&mut Carried> {
        self.held.and_then(|id| self.carried.iter_mut().find(|c| c.weapon.id == id))
    }
    /// What was in the hand before this.
    pub fn last(&self) -> Option<&Carried> {
        self.last.and_then(|id| self.carried.iter().find(|c| c.weapon.id == id))
    }
    pub fn gun(&self) -> Option<&'static Gun> {
        self.held().and_then(Carried::gun)
    }
    pub fn thrown(&self) -> Option<&'static Thrown> {
        self.held().and_then(|c| c.weapon.thrown())
    }
    pub fn club(&self) -> Option<&'static Club> {
        self.held().and_then(|c| c.weapon.club())
    }

    /// A gun that is carried already only gets the rounds. True when it is new. Zero rounds with a new gun mean one full magazine.
    pub fn give(&mut self, weapon: &'static Weapon, rounds: u32) -> bool {
        if let Some(have) = self.carried.iter_mut().find(|c| c.weapon.id == weapon.id) {
            if let Some(gun) = have.gun() {
                have.rounds.add(gun, rounds);
            } else if let Some(t) = weapon.thrown() {
                have.rounds.loaded = (have.rounds.loaded + rounds.max(1)).min(t.most);
            }
            return false;
        }
        let rounds = match &weapon.kind {
            Kind::Gun(g) => Rounds::new(g, if rounds == 0 { g.magazine } else { rounds }),
            Kind::Thrown(t) => Rounds { loaded: rounds.clamp(1, t.most), ..Rounds::default() },
            Kind::Club(_) => Rounds::default(),
        };
        self.carried.push(Carried { weapon, rounds, parts: Parts::default(), bought: false });
        self.carried.sort_by_key(|c| place(c.weapon.id));
        true
    }

    /// Gives one weapon away with its rounds. False when it was not there.
    pub fn part_with(&mut self, id: &str) -> bool {
        let before = self.carried.len();
        self.carried.retain(|c| c.weapon.id != id);
        self.held = self.held.filter(|h| *h != id);
        self.last = self.last.filter(|l| *l != id);
        self.carried.len() < before
    }

    /// The gun a new part goes on: the one in hand if it takes it, else the first that does.
    pub fn wants(&self, part: Part) -> Option<&'static Weapon> {
        let lacks = |c: &&Carried| parts::takes(c.weapon.id, part) && !c.parts.has(part);
        self.held().filter(lacks).or_else(|| self.carried.iter().find(lacks)).map(|c| c.weapon)
    }

    /// Exactly so many rounds for a gun that is carried, as many of them loaded as go in with the parts that are on it.
    pub fn load(&mut self, id: &str, rounds: u32) {
        if let Some(c) = self.carried.iter_mut().find(|c| c.weapon.id == id)
            && let Some(gun) = c.gun()
        {
            c.rounds = Rounds::new(gun, rounds);
        }
    }

    /// Puts a part on a gun that is carried. False when it does not fit, or is on already.
    pub fn fit(&mut self, id: &str, part: Part) -> bool {
        let Some(c) = self.carried.iter_mut().find(|c| c.weapon.id == id) else { return false };
        if !parts::takes(id, part) || c.parts.has(part) {
            return false;
        }
        c.parts.add(part);
        true
    }

    /// One of the thrown weapon in hand is gone. After the last one the hand is empty.
    pub fn spend(&mut self) {
        let Some(id) = self.held.filter(|_| self.thrown().is_some()) else { return };
        self.carried.retain_mut(|c| {
            if c.weapon.id == id {
                c.rounds.loaded = c.rounds.loaded.saturating_sub(1);
            }
            c.weapon.id != id || c.rounds.loaded > 0
        });
        if self.held().is_none() {
            self.held = None;
        }
    }

    /// Rounds for every gun, `rounds` each or one magazine for 0. Returns how many were taken.
    pub fn restock(&mut self, rounds: u32) -> u32 {
        let add = |c: &mut Carried| c.gun().map_or(0, |g| c.rounds.add(g, if rounds == 0 { g.magazine } else { rounds }));
        self.carried.iter_mut().map(add).sum()
    }

    pub fn draw(&mut self, id: Option<&str>, now: f64) {
        let next = id.and_then(|id| self.carried.iter().find(|c| c.weapon.id == id)).map(|c| c.weapon);
        if next.map(|w| w.id) == self.held {
            return;
        }
        if let Some(old) = self.held_mut() {
            old.rounds.stop_reload();
            self.last = self.held;
        }
        self.held = next.map(|w| w.id);
        self.ready_at = now + f64::from(next.map_or(0.0, |w| w.swap));
    }

    /// Round the ring: bare hands, then each weapon.
    pub fn step(&mut self, by: i32, now: f64) {
        self.step_among(by, now, |_| true);
    }
    /// The same with only the weapons that fit.
    pub fn step_among(&mut self, by: i32, now: f64, fits: fn(&Weapon) -> bool) {
        let ring: Vec<&'static str> = self.carried.iter().filter(|c| fits(c.weapon)).map(|c| c.weapon.id).collect();
        let here = self.held.and_then(|id| ring.iter().position(|r| *r == id)).map_or(0, |i| i + 1);
        let next = (here as i32 + by).rem_euclid(ring.len() as i32 + 1) as usize;
        self.draw(next.checked_sub(1).map(|i| ring[i]), now);
    }

    /// Aiming with empty hands draws the gun used last, or the first one carried.
    pub fn draw_gun(&mut self, now: f64) {
        self.draw_gun_among(now, |w| w.gun().is_some());
    }
    pub fn draw_gun_among(&mut self, now: f64, fits: fn(&Weapon) -> bool) {
        let fitting = |id: &str| self.carried.iter().any(|c| c.weapon.id == id && fits(c.weapon));
        let id = self.last.filter(|id| fitting(id)).or_else(|| self.carried.iter().find(|c| fits(c.weapon)).map(|c| c.weapon.id));
        if id.is_some() {
            self.draw(id, now);
        }
    }

    /// Gives this one away; what was in the hand is not in it any more.
    pub fn lose(&mut self, id: &str) {
        self.carried.retain(|c| c.weapon.id != id);
        self.held = self.held.filter(|h| *h != id);
        self.last = self.last.filter(|l| *l != id);
    }

    pub fn clear(&mut self) {
        *self = Arms::default();
    }

    /// This one was paid for.
    pub fn buy(&mut self, id: &str) {
        self.carried.iter_mut().filter(|c| c.weapon.id == id).for_each(|c| c.bought = true);
    }
    /// The police keep what was found or taken. Returns how many weapons that were.
    pub fn seize(&mut self) -> usize {
        let before = self.carried.len();
        self.carried.retain(|c| c.bought);
        (self.held, self.last) = (None, None);
        before - self.carried.len()
    }
    /// These rounds in the gun, and those in the pocket.
    pub fn set_rounds(&mut self, id: &str, loaded: u32, spare: u32) {
        if let Some(c) = self.carried.iter_mut().find(|c| c.weapon.id == id) {
            c.rounds = Rounds { loaded, spare, ..Rounds::default() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gun(id: &str) -> &'static Gun {
        find(id).unwrap().gun().unwrap()
    }

    #[test]
    fn damage_falls_off_to_a_third_and_then_to_nothing() {
        // id, at the muzzle, at the end of the full part, at the range, past it
        for (id, near, far) in [("pistol", 38.0, 38.0 / 3.0), ("smg", 30.0, 10.0), ("shotgun", 15.0, 5.0), ("rifle", 47.0, 47.0 / 3.0)] {
            let g = gun(id);
            assert!((g.damage_at(0.0) - near).abs() < 1e-3, "{id}");
            assert!((g.damage_at(g.range * g.falloff) - near).abs() < 1e-3, "{id}");
            assert!((g.damage_at(g.range) - far).abs() < 1e-3, "{id}");
            assert_eq!(g.damage_at(g.range + 0.1), 0.0, "{id}");
        }
        assert_eq!(find("kestrel").unwrap().id, "pistol");
    }

    #[test]
    fn a_magazine_reload_moves_only_the_rounds_there_are() {
        let g = gun("pistol");
        let mut r = Rounds::new(g, 20);
        assert_eq!((r.loaded, r.spare), (15, 5));
        assert!(!r.reload(g, 0.0), "a full gun is not reloaded");
        for i in 0..15 {
            assert_eq!(r.trigger(g, f64::from(i), true), Trigger::Fired);
        }
        assert_eq!(r.trigger(g, 20.0, true), Trigger::Dry);
        assert!(r.reload(g, 20.0) && !r.reload(g, 20.5), "one reload at a time");
        assert_eq!(r.trigger(g, 21.0, true), Trigger::Waiting, "the magazine is out");
        // Put away half way: nothing is lost, nothing is gained.
        r.stop_reload();
        assert_eq!((r.update(g, 99.0), r.loaded, r.spare), (0, 0, 5));
        assert!(r.reload(g, 100.0));
        assert_eq!(r.update(g, 101.2), 5);
        assert_eq!((r.loaded, r.spare), (5, 0));
        assert!(!r.reload(g, 102.0), "no rounds left");
    }

    #[test]
    fn a_tube_is_filled_round_by_round_and_can_be_fired_between() {
        let g = gun("shotgun");
        let mut r = Rounds::new(g, 10);
        for i in 0..6 {
            r.trigger(g, f64::from(i), true);
        }
        assert!(r.reload(g, 10.0));
        // A slow frame finishes two steps at once.
        assert_eq!(r.update(g, 11.0), 2);
        assert_eq!(r.trigger(g, 11.1, false), Trigger::Waiting, "a held trigger does not break off the reload");
        assert_eq!(r.trigger(g, 11.1, true), Trigger::Fired);
        assert!(!r.reloading());
        assert_eq!((r.loaded, r.spare), (1, 2));
        assert_eq!(r.trigger(g, 11.2, true), Trigger::Waiting, "the pump takes its time");
    }

    #[test]
    fn a_held_trigger_repeats_only_on_an_automatic() {
        for (id, more) in [("pistol", Trigger::Waiting), ("smg", Trigger::Fired)] {
            let mut r = Rounds::new(gun(id), 30);
            assert_eq!(r.trigger(gun(id), 0.0, true), Trigger::Fired);
            assert_eq!(r.trigger(gun(id), 0.01, true), Trigger::Waiting);
            assert_eq!(r.trigger(gun(id), 1.0, false), more, "{id}");
        }
    }

    #[test]
    fn spread_grows_with_the_shots_and_settles() {
        let g = gun("smg");
        let mut r = Recoil::default();
        let calm = r.spread(g, 1.0);
        for _ in 0..40 {
            r.shot(g, 0.5);
        }
        assert!(r.spread(g, 1.0) > calm * 4.0 && r.spread(g, 0.0) <= g.widest);
        r.settle(g, 1.0);
        assert_eq!(r.spread(g, 1.0), calm);
        for i in 0..100 {
            let way = scatter(Vec3::Z, 0.03, i as f32 / 100.0, (i * 37 % 100) as f32 / 100.0);
            assert!(way.angle_between(Vec3::Z) < 0.0301);
        }
    }

    #[test]
    fn the_ring_goes_round_through_bare_hands() {
        let mut arms = Arms::default();
        arms.step(1, 0.0);
        assert!(arms.held().is_none());
        assert!(arms.give(find("rifle").unwrap(), 0) && arms.give(find("bat").unwrap(), 0));
        assert!(!arms.give(find("rifle").unwrap(), 10), "a second one only gives rounds");
        let mut seen = vec![];
        for _ in 0..3 {
            arms.step(1, 0.0);
            seen.push(arms.held().map(|c| c.weapon.id));
        }
        assert_eq!(seen, [Some("bat"), Some("rifle"), None]);
        arms.draw_gun(5.0);
        assert_eq!(arms.held().unwrap().rounds.spare, 10);
        assert_eq!(arms.ready_at, 5.5);
    }

    #[test]
    fn thrown_things_are_counted_and_the_last_one_leaves_the_hand_empty() {
        let mut arms = Arms::default();
        arms.give(find("pistol").unwrap(), 0);
        let grenade = find("grenade").unwrap();
        assert!(arms.give(grenade, 0) && !arms.give(grenade, 1));
        assert_eq!(arms.restock(5), 5, "a box of rounds has no grenades");
        arms.draw(Some("grenade"), 0.0);
        assert!(arms.gun().is_none() && arms.club().is_none() && arms.thrown().is_some());
        assert_eq!(arms.held().unwrap().rounds.loaded, 2);
        arms.spend();
        assert_eq!(arms.held().unwrap().rounds.loaded, 1);
        arms.spend();
        assert!(arms.held().is_none() && arms.all().len() == 1);
        arms.spend();
        arms.draw_gun(1.0);
        assert_eq!(arms.held().unwrap().weapon.id, "pistol", "aiming with empty hands takes the gun again");
        for _ in 0..50 {
            arms.give(grenade, 3);
        }
        assert_eq!(arms.all()[1].rounds.loaded, 6);
    }
}
