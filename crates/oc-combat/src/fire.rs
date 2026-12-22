//! Burning ground: what a fire bottle leaves. It spreads a little, and it always ends by itself.

use glam::{Vec2, Vec3};

/// More flames than this never burn; a new one takes the place of the oldest.
pub const MOST: usize = 36;
/// Flames around the middle of a broken bottle.
const POOL: usize = 6;
/// How often a flame hurts who stands in it, in seconds, and how much.
pub const EVERY: f64 = 0.5;
pub const HURTS: f32 = 7.0;
/// The player steps out of it a little easier.
pub const HURTS_PLAYER: f32 = 4.5;
/// What a bullet for a person would do to the car over it.
pub const HURTS_CAR: f32 = 6.0;
const RADIUS: f32 = 0.95;

#[derive(Clone, Copy, Debug)]
pub struct Flame<K> {
    pub at: Vec3,
    /// Who lit it.
    pub by: Option<K>,
    pub until: f64,
    /// When it tries to jump over, and how many times its children may do so after it.
    jumps_at: f64,
    jumps: u8,
}

#[derive(Clone, Debug)]
pub struct Fires<K>(Vec<Flame<K>>);
impl<K> Default for Fires<K> {
    fn default() -> Self {
        Fires(Vec::new())
    }
}

/// Where a flame may stand beside `from`: `None` for a wall between them, a drop, or water.
pub type Floor<'a> = &'a dyn Fn(Vec3, Vec2) -> Option<Vec3>;

impl<K: Copy> Fires<K> {
    pub fn all(&self) -> &[Flame<K>] {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// One flame. `jumps` is how often it may pass itself on; `chance` gives numbers from 0 to 1.
    pub fn light(&mut self, at: Vec3, by: Option<K>, jumps: u8, now: f64, rain: f32, chance: &mut impl FnMut() -> f32) {
        let life = (8.0 + 4.0 * chance()) * (1.0 - 0.6 * rain.clamp(0.0, 1.0));
        let jumps_at = now + f64::from(1.5 + 3.0 * chance());
        let flame = Flame { at, by, until: now + f64::from(life), jumps_at, jumps };
        if self.0.len() < MOST {
            self.0.push(flame);
        } else if let Some(old) = self.0.iter_mut().min_by(|a, b| a.until.total_cmp(&b.until)) {
            *old = flame;
        }
    }

    /// A bottle breaks at `at`, on the ground.
    pub fn pour(&mut self, at: Vec3, by: Option<K>, now: f64, rain: f32, floor: Floor, chance: &mut impl FnMut() -> f32) {
        self.light(at, by, 1, now, rain, chance);
        for i in 0..POOL {
            let turn = (i as f32 + chance() * 0.7) / POOL as f32 * std::f32::consts::TAU;
            let far = 0.8 + 0.9 * chance();
            if let Some(at) = floor(at, Vec2::new(at.x, at.z) + Vec2::from_angle(turn) * far) {
                self.light(at, by, 1, now, rain, chance);
            }
        }
    }

    /// Ends what has burnt out, and lets some flames jump over once. Heavy rain keeps them from it.
    pub fn step(&mut self, now: f64, rain: f32, floor: Floor, chance: &mut impl FnMut() -> f32) {
        self.0.retain(|f| now < f.until);
        for i in 0..self.0.len() {
            let f = self.0[i];
            if f.jumps == 0 || now < f.jumps_at {
                continue;
            }
            self.0[i].jumps = 0;
            if chance() > 0.55 - 0.5 * rain {
                continue;
            }
            let way = Vec2::from_angle(chance() * std::f32::consts::TAU) * 1.3;
            // Never on top of another one.
            if let Some(at) = floor(f.at, Vec2::new(f.at.x, f.at.z) + way)
                && self.0.len() < MOST
                && self.0.iter().all(|o| o.at.distance_squared(at) > 0.5)
            {
                self.light(at, f.by, f.jumps - 1, now, rain, chance);
            }
        }
    }

    /// The flames somebody with these feet stands in; `wide` is how far they reach out themselves.
    pub fn under(&self, feet: Vec3, wide: f32) -> impl Iterator<Item = &Flame<K>> {
        self.0.iter().filter(move |f| (-1.2..1.3).contains(&(f.at.y - feet.y)) && (f.at.x - feet.x).hypot(f.at.z - feet.z) < RADIUS + wide)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dice() -> impl FnMut() -> f32 {
        let mut n = 0u32;
        move || {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (n >> 8) as f32 / (1u32 << 24) as f32
        }
    }

    #[test]
    fn a_fire_spreads_a_little_and_ends() {
        let mut chance = dice();
        let mut fires = Fires::default();
        // A wall stands at x = 1.
        let floor = |_: Vec3, to: Vec2| (to.x < 1.0).then_some(Vec3::new(to.x, 0.0, to.y));
        fires.pour(Vec3::ZERO, Some(7), 10.0, 0.0, &floor, &mut chance);
        let first = fires.all().len();
        assert!((3..=POOL + 1).contains(&first));
        let mut most = first;
        for i in 0..400 {
            fires.step(10.0 + f64::from(i) * 0.1, 0.0, &floor, &mut chance);
            most = most.max(fires.all().len());
            assert!(fires.all().iter().all(|f| f.at.x < 1.0 && f.at.length() < 4.4 && f.by == Some(7)));
        }
        assert!(most <= first * 2, "no flame passes itself on more than once: {first} then {most}");
        assert!(fires.is_empty(), "it is out long before 40 seconds");
    }

    #[test]
    fn rain_shortens_it_and_many_bottles_stay_within_the_limit() {
        let mut chance = dice();
        let open = |_: Vec3, to: Vec2| Some(Vec3::new(to.x, 0.0, to.y));
        let mut fires = Fires::default();
        for i in 0..20 {
            fires.pour(Vec3::X * i as f32 * 5.0, None::<u8>, 0.0, 1.0, &open, &mut chance);
        }
        assert_eq!(fires.all().len(), MOST);
        assert!(fires.all().iter().all(|f| f.until < 5.0));
        let f = fires.all()[0].at;
        assert!(fires.under(f + Vec3::X * 0.5, 0.0).next().is_some() && fires.under(f + Vec3::Y * 3.0, 0.0).next().is_none());
        fires.step(5.0, 1.0, &open, &mut chance);
        assert!(fires.is_empty());
    }
}
