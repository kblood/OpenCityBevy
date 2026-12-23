//! The tape: a ring of samples, all of its memory taken once and never more. An `A` is what a person's body does.

use glam::Vec3;
use std::f32::consts::{PI, TAU};

/// How many of the nearest are on it. The car that matters comes first, and so does the player.
pub const CARS: usize = 10;
pub const PEOPLE: usize = 14;
/// Samples a second, and how many seconds back it goes.
pub const RATE: usize = 30;
pub const SECONDS: usize = 12;

/// A car, a lorry or a bike.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarAt {
    pub who: u64,
    /// Its middle at road height, as it was drawn.
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    /// How its body stands, without what [`tip`](CarAt::tip) says. A bike leans by `roll`.
    pub pitch: f32,
    pub roll: f32,
    /// How far it is off its wheels, if it is.
    pub tip: Option<f32>,
    pub steer: f32,
    /// How far the front and the rear wheels have rolled, and how high the ground under each is over `at`.
    pub rolled: [f32; 2],
    pub ground: [f32; 4],
    /// The cranks of a bicycle, and whether a foot is down.
    pub crank: f32,
    pub foot: bool,
    pub brakes: bool,
    /// So many dents it had.
    pub dents: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PersonAt<A> {
    pub who: u64,
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub act: A,
    /// The car they sit in, and which seat.
    pub seat: Option<(u64, u8)>,
}

/// One moment.
#[derive(Clone, Debug)]
pub struct Sample<A> {
    pub when: f64,
    cars: [CarAt; CARS],
    people: [PersonAt<A>; PEOPLE],
    count: [u8; 2],
}
impl<A: Copy + Default> Default for Sample<A> {
    fn default() -> Self {
        Sample { when: 0.0, cars: Default::default(), people: Default::default(), count: [0; 2] }
    }
}
impl<A: Copy> Sample<A> {
    /// What there is no room for is left out.
    pub fn add_car(&mut self, car: CarAt) {
        if let Some(slot) = self.cars.get_mut(self.count[0] as usize) {
            *slot = car;
            self.count[0] += 1;
        }
    }
    pub fn add_person(&mut self, person: PersonAt<A>) {
        if let Some(slot) = self.people.get_mut(self.count[1] as usize) {
            *slot = person;
            self.count[1] += 1;
        }
    }
    pub fn cars(&self) -> &[CarAt] {
        &self.cars[..self.count[0] as usize]
    }
    pub fn cars_mut(&mut self) -> &mut [CarAt] {
        &mut self.cars[..self.count[0] as usize]
    }
    pub fn people(&self) -> &[PersonAt<A>] {
        &self.people[..self.count[1] as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Tape<A> {
    ring: Box<[Sample<A>]>,
    /// Where the next sample goes, and how many there are.
    next: usize,
    count: usize,
}
impl<A: Copy + Default> Default for Tape<A> {
    fn default() -> Self {
        Tape { ring: vec![Sample::default(); RATE * SECONDS].into_boxed_slice(), next: 0, count: 0 }
    }
}
impl<A: Copy + Default> Tape<A> {
    /// Bytes, now and always.
    pub fn size(&self) -> usize {
        size_of_val(&*self.ring)
    }
    pub fn clear(&mut self) {
        (self.next, self.count) = (0, 0);
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    /// The time for another sample has come. Where frames are longer than samples, each frame is one.
    pub fn due(&self, now: f64) -> bool {
        self.last().is_none_or(|last| now - last.when >= 1.0 / RATE as f64 - 1e-3)
    }
    /// An empty sample in the place of the oldest one.
    pub fn take(&mut self, now: f64) -> &mut Sample<A> {
        let k = self.next;
        self.next = (k + 1) % self.ring.len();
        self.count = (self.count + 1).min(self.ring.len());
        let sample = &mut self.ring[k];
        (sample.when, sample.count) = (now, [0; 2]);
        sample
    }
    /// The oldest is 0.
    fn at(&self, k: usize) -> &Sample<A> {
        &self.ring[(self.next + self.ring.len() - self.count + k) % self.ring.len()]
    }
    pub fn last(&self) -> Option<&Sample<A>> {
        self.count.checked_sub(1).map(|k| self.at(k))
    }
    pub fn last_mut(&mut self) -> Option<&mut Sample<A>> {
        let k = (self.next + self.ring.len() - 1) % self.ring.len();
        (self.count > 0).then(|| &mut self.ring[k])
    }
    pub fn first(&self) -> Option<f64> {
        (self.count > 0).then(|| self.at(0).when)
    }
    /// The samples from one time to another, in their order.
    pub fn between(&self, from: f64, to: f64) -> impl Iterator<Item = &Sample<A>> {
        (0..self.count).map(|k| self.at(k)).filter(move |s| (from..=to).contains(&s.when))
    }

    /// The last sample until then that has something, and the first one after it.
    fn around<T>(&self, when: f64, of: impl Fn(&Sample<A>) -> Option<T>) -> [Option<(f64, T)>; 2] {
        let mut found = [None, None];
        for sample in (0..self.count).map(|k| self.at(k)) {
            if sample.when > when && found[1].is_some() {
                break;
            }
            if let Some(it) = of(sample) {
                found[usize::from(sample.when > when)] = Some((sample.when, it));
            }
        }
        found
    }
    /// Where a car was. Before it came on the tape and after it left, it stands where it was seen first or last.
    pub fn car(&self, who: u64, when: f64) -> Option<CarAt> {
        match self.around(when, |s| s.cars().iter().find(|c| c.who == who).copied()) {
            [Some((a, from)), Some((b, to))] => Some(from.on_the_way(&to, ((when - a) / (b - a)) as f32, (b - a) as f32)),
            [Some((a, it)), None] | [None, Some((a, it))] if (a - when).abs() > 0.5 / RATE as f64 => {
                Some(CarAt { velocity: Vec3::ZERO, ..it })
            }
            [it, None] | [None, it] => it.map(|i| i.1),
        }
    }
    pub fn person(&self, who: u64, when: f64) -> Option<PersonAt<A>> {
        match self.around(when, |s| s.people().iter().find(|p| p.who == who).copied()) {
            [Some((a, from)), Some((b, to))] => {
                let part = ((when - a) / (b - a)) as f32;
                Some(PersonAt { at: from.at.lerp(to.at, part), yaw: turned(from.yaw, to.yaw, part), ..from })
            }
            [Some((a, it)), None] | [None, Some((a, it))] if (a - when).abs() > 0.5 / RATE as f64 => {
                Some(PersonAt { velocity: Vec3::ZERO, ..it })
            }
            [it, None] | [None, it] => it.map(|i| i.1),
        }
    }
}

/// The short way round from one angle to another, a part of it.
fn turned(from: f32, to: f32, part: f32) -> f32 {
    from + ((to - from + PI).rem_euclid(TAU) - PI) * part
}

/// About what the wheels of a car measure.
const WHEEL: f32 = 0.33;

impl CarAt {
    /// Between two samples that are `dt` seconds apart. What cannot be in between is as in the first.
    fn on_the_way(&self, to: &CarAt, part: f32, dt: f32) -> CarAt {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        // A wheel turns up to half round from one sample to the next, and its angle does not say which way or how often.
        let ahead = (self.velocity + to.velocity).dot(Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())) / 2.0;
        let roll = |a: f32, b: f32| {
            let short = (b - a + PI).rem_euclid(TAU) - PI;
            a + (short + TAU * ((ahead * dt / WHEEL - short) / TAU).round()) * part
        };
        CarAt {
            at: self.at.lerp(to.at, part),
            velocity: self.velocity.lerp(to.velocity, part),
            yaw: turned(self.yaw, to.yaw, part),
            pitch: turned(self.pitch, to.pitch, part),
            roll: turned(self.roll, to.roll, part),
            tip: match (self.tip, to.tip) {
                (None, None) => None,
                (a, b) => Some(turned(a.unwrap_or(0.0), b.unwrap_or(0.0), part)),
            },
            steer: mix(self.steer, to.steer),
            rolled: [0, 1].map(|k| roll(self.rolled[k], to.rolled[k])),
            ground: std::array::from_fn(|k| mix(self.ground[k], to.ground[k])),
            crank: turned(self.crank, to.crank, part),
            ..*self
        }
    }
}

/// The nearest few of many, without asking for memory.
#[derive(Clone, Copy, Debug)]
pub struct Nearest<T, const N: usize> {
    found: [Option<(f32, T)>; N],
}
impl<T: Copy, const N: usize> Default for Nearest<T, N> {
    fn default() -> Self {
        Nearest { found: [None; N] }
    }
}
impl<T: Copy, const N: usize> Nearest<T, N> {
    pub fn add(&mut self, far: f32, it: T) {
        let mut new = Some((far, it));
        // Nearly all of them end at the last one.
        if self.found[N - 1].is_some_and(|last| last.0 <= far) {
            return;
        }
        for place in &mut self.found {
            if place.is_none_or(|p| new.is_some_and(|n| n.0 < p.0)) {
                std::mem::swap(place, &mut new);
            }
            if new.is_none() {
                return;
            }
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = T> {
        self.found.iter().flatten().map(|f| f.1)
    }
}
