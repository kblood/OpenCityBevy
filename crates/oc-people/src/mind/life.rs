//! Small life of the street: benches, bus shelters, umbrellas, musicians, circles of people who talk, onlookers with their
//! phones, angry words.

use super::{Ctx, Deed, Doing, Id, Mind, Pose, Seat, Speech};
use crate::{
    streets::{Streets, in_solid, right, yaw_of},
    temper::{Sort, hash, mealtime, playtime},
};
use glam::Vec2;
use oc_city::collide::World;

/// From here on it rains enough to look for a roof, and enough to run home.
pub const WET: f32 = 0.3;
const POURS: f32 = 0.5;
/// How far they go to a shelter: in the rain, and to wait for a bus.
const TO_ROOF: f32 = 25.0;
const TO_STOP: f32 = 14.0;
/// How far off music makes people stop, and how far a musician goes back to his place.
const TO_MUSIC: f32 = 10.0;

impl Mind {
    /// How much faster than their usual pace they walk, for the weather and for fun.
    pub(super) fn haste(&self, rain: f32) -> f32 {
        if self.jogs && rain < POURS {
            return 2.6 / self.pace * (0.9 + 0.25 * self.nerve);
        }
        if self.umbrella {
            return 1.0;
        }
        let careful = matches!(self.sort, Sort::Commuter | Sort::Shopper);
        if careful && rain > POURS { 1.75 } else { 1.0 + 0.18 * rain }
    }

    pub(super) fn talk(&mut self, c: &Ctx, with: Id, over: bool) {
        let now = c.scene.now;
        let other = c.near.find(with).filter(|o| o.talks_to.is_some() && !over && o.at.distance(self.at) < 5.0);
        let Some(other) = other else { return self.start(Doing::Walk, now, 0.0) };
        let joined = other.talks_to != Some(self.id);
        if joined && !self.go_to_spot(c, 1.0) {
            return;
        }
        let to = other.at - self.at;
        let near = if joined { 1.9 } else { 1.3 };
        if to.length() > near {
            self.orders.velocity = self.steer(c, to.normalize_or_zero() * 0.8);
        }
        self.orders.face = Some(yaw_of(to));
        // They take turns of about two seconds. Whoever joined says less.
        let turn = ((now - self.since) / 2.3) as i64;
        let speaks = if joined { turn % 4 == 1 } else { (turn % 2 == 0) == (self.id < with) };
        self.orders.pose = if speaks { Pose::Talk } else { Pose::Move };
    }

    /// Joins two who talk, at `spot` beside them.
    pub fn join(&mut self, with: Id, spot: Vec2, now: f64) {
        self.start(Doing::Talk(with), now, 25.0);
        self.spot = Some(spot);
    }

    /// Says something to somebody's face, and goes on.
    pub(super) fn speak(&mut self, c: &Ctx, to: Id, over: bool) {
        let Some(to) = c.near.find(to).filter(|_| !over) else { return self.start(Doing::Walk, c.scene.now, 0.0) };
        self.orders.face = Some(yaw_of(to.at - self.at));
        self.orders.pose = Pose::Talk;
    }

    // ---- accidents ------------------------------------------------------------------------------------------------------------

    /// Goes nearer to what happened at `at`, for a good picture.
    pub fn film(&mut self, at: Vec2, solids: &World, streets: &Streets, now: f64) {
        let seconds = self.luck.between(14.0, 26.0);
        let (from, reach) = ((self.at - at).normalize_or(Vec2::X), self.luck.between(6.0, 9.0));
        let turn = self.luck.between(-0.4, 0.4);
        self.start(Doing::Film(at), now, seconds);
        if self.at.distance(at) <= reach {
            return;
        }
        // Round it as far as the pavement goes.
        let spots = [turn, -turn, 0.7, -0.7, 1.2, -1.2].map(|t| at + Vec2::from_angle(t).rotate(from) * reach);
        self.spot = spots.into_iter().find(|p| !in_solid(solids, *p, self.y) && streets.dry_way(self.at, *p));
    }

    pub(super) fn onlook(&mut self, c: &Ctx, at: Vec2, over: bool) {
        if over {
            return self.start(Doing::Walk, c.scene.now, 0.0);
        }
        if self.go_to_spot(c, self.pace * 1.3) {
            self.orders.pose = Pose::Film;
            self.orders.face = Some(yaw_of(at - self.at));
            self.make_way(c);
        }
    }

    // ---- benches and shelters -------------------------------------------------------------------------------------------------

    /// A bench or a shelter on the way, now and then; in the rain any roof will do.
    pub(super) fn maybe_rest(&mut self, c: &mut Ctx) {
        let (now, rain) = (c.scene.now, c.scene.rain);
        if let Some(stage) = self.plays {
            let near = c.streets.stages[stage as usize].at.distance(self.at) < TO_MUSIC;
            if near && now >= self.hurry_until && c.trouble.around(self.at, 20.0).is_none() {
                return self.start(Doing::Band { stage, place: 0 }, now, 900.0);
            }
            self.plays = None;
        }
        let wet = rain > WET && !self.umbrella;
        let due = if wet { self.roof_at } else { self.bench_at };
        if self.criminal || now < due || !wet && (self.jogs || now < self.hurry_until) {
            return;
        }
        (self.bench_at, self.roof_at) = (now + 4.0, now + 2.0);
        if self.on_crossing(c.streets) || c.trouble.around(self.at, 20.0).is_some() {
            return;
        }
        if !wet && self.find_music(c) {
            return;
        }
        let roll = self.luck.unit();
        if (wet || roll > 0.85) && self.find_roof(c, if wet { TO_ROOF } else { TO_STOP }) || rain > 0.15 || roll > 0.2 {
            return;
        }
        let Some(i) = c.streets.benches.iter().position(|b| b.at.distance_squared(self.at) < 16.0) else { return };
        let bench = i as u16;
        let b = &c.streets.benches[i];
        // Nor where somebody else has sat down, such as the player.
        let taken = |s: u8| {
            let place = b.at + right(b.front) * if s == 0 { 0.45 } else { -0.45 };
            c.scene.others.iter().any(|o| o.at.distance_squared(place) < 0.25)
        };
        let Some(seat) = (0..2u8).find(|&s| !c.seats.contains(&(bench, s)) && !taken(s)) else { return };
        c.seats.push((bench, seat));
        self.eats = mealtime(c.scene.hour) && self.luck.unit() < 0.5;
        let seconds = self.luck.between(25.0, 80.0);
        self.start(Doing::Sit { bench, seat }, now, seconds);
    }

    fn find_roof(&mut self, c: &mut Ctx, reach: f32) -> bool {
        let near = |s: &crate::streets::Shelter| s.at.distance_squared(self.at) < reach * reach && c.streets.dry_way(self.at, s.at);
        let Some(i) = c.streets.shelters.iter().position(near) else { return false };
        let shelter = i as u16;
        let places = c.streets.shelters[i].places.len() as u8;
        let Some(place) = (0..places).find(|&p| !c.stands.contains(&(shelter, p))) else { return false };
        c.stands.push((shelter, place));
        let seconds = self.luck.between(20.0, 60.0);
        self.start(Doing::Shelter { shelter, place }, c.scene.now, seconds);
        true
    }

    /// Waits under a roof: for the bus, or for the rain to stop.
    pub(super) fn shelter(&mut self, c: &Ctx, shelter: u16, place: u8, over: bool) {
        let s = &c.streets.shelters[shelter as usize];
        let (now, spot, wet) = (c.scene.now, s.places[place as usize], c.scene.rain > WET && !self.umbrella);
        let waited = now - self.since;
        if self.told && over && wet && waited < 240.0 {
            self.until = now + 15.0;
        } else if over || !self.told && waited > 14.0 {
            (self.bench_at, self.roof_at) = (now + 60.0, now + 60.0);
            return self.start(Doing::Walk, now, 0.0);
        }
        if !self.told {
            let aside = right(s.front);
            let (ahead, side) = ((self.at - s.at).dot(s.front), (self.at - s.at).dot(aside));
            // Round its walls: they are at the back and at both ends.
            let goal = if ahead < -0.9 && side.abs() < 2.4 {
                s.at - s.front * 1.5 + aside * side.signum() * 2.8
            } else if side.abs() > 1.8 && ahead < 1.2 {
                s.at + s.front * 1.5 + aside * side.signum() * 2.4
            } else {
                spot
            };
            let to = goal - self.at;
            self.told = self.at.distance(spot) < 0.3;
            let speed = if wet { 2.8 } else { self.pace };
            self.orders.velocity = self.steer(c, to.normalize_or_zero() * speed.min(0.4 + to.length() * 3.0));
            return;
        }
        self.orders.face = Some(yaw_of(s.front));
        // One in four has the phone out, for ten seconds at a time.
        if (now * 0.1) as u64 % 4 == u64::from(self.seed % 4) {
            self.orders.pose = Pose::Phone;
        }
        self.make_way(c);
        let back = spot - self.at;
        if self.orders.velocity == Vec2::ZERO && back.length() > 0.45 {
            self.orders.velocity = self.steer(c, back);
        }
    }

    pub(super) fn sit(&mut self, c: &mut Ctx, bench: u16, seat: u8, over: bool) {
        let b = c.streets.benches[bench as usize];
        let along = right(b.front) * if seat == 0 { 0.45 } else { -0.45 };
        let up = b.at + b.front * 0.68 + along;
        let late = !self.told && c.scene.now - self.since > 9.0;
        if over || late || c.scene.rain > WET {
            self.bench_at = c.scene.now + 60.0;
            return self.start(Doing::Walk, c.scene.now, 0.0);
        }
        if !self.told && self.at.distance(up) > 0.35 {
            self.orders.velocity = self.steer(c, (up - self.at).normalize_or_zero() * self.pace.min(1.2));
            return;
        }
        self.told = true;
        self.orders.pose = Pose::Sit;
        let yaw = yaw_of(b.front);
        self.orders.face = Some(yaw);
        self.orders.seat = Some(Seat { at: b.at + b.front * 0.08 + along, yaw, up });
    }

    // ---- music ----------------------------------------------------------------------------------------------------------------

    fn find_music(&mut self, c: &mut Ctx) -> bool {
        let near = |s: &crate::streets::Stage| s.at.distance_squared(self.at) < TO_MUSIC * TO_MUSIC && c.streets.dry_way(self.at, s.at);
        let Some(i) = c.streets.stages.iter().position(near) else { return false };
        let stage = i as u16;
        let places = c.streets.stages[i].places.len() as u8;
        let place = (1..=places).find(|&p| !c.band.contains(&(stage, p)));
        let Some(place) = place.filter(|_| c.band.contains(&(stage, 0)) && self.luck.unit() < 0.5) else { return false };
        c.band.push((stage, place));
        let seconds = self.luck.between(20.0, 50.0);
        self.start(Doing::Band { stage, place }, c.scene.now, seconds);
        true
    }

    /// Plays, or listens for as long as somebody plays.
    pub(super) fn band(&mut self, c: &mut Ctx, stage: u16, place: u8, over: bool) {
        let s = &c.streets.stages[stage as usize];
        let (now, plays) = (c.scene.now, place == 0);
        let music = if plays { c.scene.rain < WET && playtime(c.scene.hour) } else { c.band.contains(&(stage, 0)) };
        if over || !music || !self.told && now - self.since > 12.0 {
            if self.told && !plays && over && self.luck.unit() < 0.4 {
                c.deeds.push(Deed::Says { who: self.id, line: Speech::Likes(self.seed) });
            }
            self.plays = None;
            self.bench_at = now + 60.0;
            return self.start(Doing::Walk, now, 0.0);
        }
        let spot = if plays { s.at } else { s.places[place as usize - 1] };
        let to = spot - self.at;
        if !self.told {
            self.told = to.length() < 0.3;
            self.orders.velocity = self.steer(c, to.normalize_or_zero() * self.pace.min(0.4 + to.length() * 3.0));
            return;
        }
        self.orders.face = Some(if plays { yaw_of(s.front) } else { yaw_of(s.at - self.at) });
        if to.length() > 0.5 {
            self.orders.velocity = self.steer(c, to);
        } else if plays {
            self.orders.pose = Pose::Play;
        } else {
            self.make_way(c);
        }
    }

    // ---- rain -----------------------------------------------------------------------------------------------------------------

    /// Two in five have an umbrella with them. They do not all open it at the same drop, nor close it at every lull.
    pub(super) fn open_umbrella(&mut self, rain: f32) {
        let dice = hash(self.seed ^ 0x0B4E_11A5);
        let has = dice % 5 < 2 && !self.criminal && !self.jogs && self.plays.is_none();
        let opens = WET * (0.5 + (dice >> 8) as f32 / (1u32 << 24) as f32 * 0.5);
        self.umbrella = has && rain > if self.umbrella { opens - 0.1 } else { opens };
    }

    /// Whether the umbrella is over their head: not in a shelter, and nobody runs for their life with it.
    pub fn under_umbrella(&self) -> bool {
        use Doing::*;
        self.umbrella && matches!(self.doing, Walk | Wait | Idle | Phone | Talk(_) | Speak(_) | Look(_) | Band { .. })
    }

    /// Lets somebody go whom they cannot catch.
    pub(super) fn shout_after(&self, c: &mut Ctx, whom: Id) {
        if whom == c.scene.player.id && !self.criminal {
            c.deeds.push(Deed::Says { who: self.id, line: Speech::KeepRunning });
        }
    }
}
