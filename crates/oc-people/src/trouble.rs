//! Where it is dangerous now: shots, blasts, armoured vehicles, roadblocks. One short list that the whole street remembers, so
//! nobody has to look for a fight: whoever makes up their mind asks it, and so do newcomers.

use glam::Vec2;

/// A circle to keep out of.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: Vec2,
    pub radius: f32,
    pub until: f64,
}

impl Place {
    /// The smallest circle round both, for as long as either lasts.
    fn with(&self, other: &Place) -> Place {
        let (big, small) = if self.radius >= other.radius { (self, other) } else { (other, self) };
        let (far, until) = (big.at.distance(small.at), big.until.max(small.until));
        if far + small.radius <= big.radius {
            return Place { until, ..*big };
        }
        let radius = (far + big.radius + small.radius) / 2.0;
        Place { at: big.at + (small.at - big.at) * ((radius - big.radius) / far), radius: radius + 0.01, until }
    }
}

#[derive(Default)]
pub struct Trouble {
    pub places: Vec<Place>,
}

/// How far people keep away, and for how many seconds after the last time.
pub const SHOT: (f32, f32) = (50.0, 25.0);
/// Where a bullet from afar lands.
pub const IMPACT: (f32, f32) = (25.0, 25.0);
pub const BLAST: (f32, f32) = (60.0, 35.0);
/// An armoured vehicle in the street.
pub const ARMOUR: (f32, f32) = (40.0, 6.0);
/// Police or army vehicles that stand across a road.
pub const BLOCK: (f32, f32) = (28.0, 6.0);
/// Somebody holds a gun on somebody.
pub const AIMED: (f32, f32) = (22.0, 4.0);
/// Soldiers send everybody out of the street.
pub const CLEARED: (f32, f32) = (45.0, 12.0);

/// More than a gunfight with the army has at once. Beyond that the nearest two become one: nothing is forgotten while it lasts.
pub(crate) const MOST: usize = 48;
/// Two places this near each other are one.
const SAME: f32 = 12.0;

impl Trouble {
    /// `size` is how far to keep away and for how long, such as [`SHOT`].
    pub fn note(&mut self, now: f64, at: Vec2, size: (f32, f32)) {
        let (radius, until) = (size.0, now + f64::from(size.1));
        if self.places.iter().any(|p| p.until >= until && p.at.distance(at) + radius <= p.radius) {
            return;
        }
        if let Some(p) = self.places.iter_mut().find(|p| p.at.distance_squared(at) < SAME * SAME) {
            *p = Place { at: p.at.lerp(at, 0.3), radius: p.radius.max(radius), until: p.until.max(until) };
            return;
        }
        // Those inside the new one that end before it say nothing more.
        self.places.retain(|p| p.until > until || p.at.distance(at) + p.radius > radius);
        self.places.push(Place { at, radius, until });
        if self.places.len() > MOST {
            self.join_two();
        }
    }

    /// Makes one place of the two that lose the least by it.
    fn join_two(&mut self) {
        let mut best: Option<(f32, usize, usize, Place)> = None;
        for (j, b) in self.places.iter().enumerate() {
            for (i, a) in self.places[..j].iter().enumerate() {
                let both = a.with(b);
                let more = both.radius - a.radius.max(b.radius);
                if best.as_ref().is_none_or(|b| more < b.0) {
                    best = Some((more, i, j, both));
                }
            }
        }
        if let Some((_, i, j, both)) = best {
            self.places[i] = both;
            self.places.swap_remove(j);
        }
    }

    /// Forgets what is over.
    pub fn step(&mut self, now: f64) {
        self.places.retain(|p| now < p.until);
    }

    /// The place that `p` is in, or less than `more` metres outside of: the one it is deepest in.
    pub fn around(&self, p: Vec2, more: f32) -> Option<&Place> {
        let out = |q: &Place| q.at.distance(p) - q.radius;
        self.places.iter().filter(|q| out(q) < more).min_by(|a, b| out(a).total_cmp(&out(b)))
    }

    /// The place that the way from `a` to `b` leads into.
    pub fn bars(&self, a: Vec2, b: Vec2) -> Option<&Place> {
        let way = b - a;
        self.places.iter().find(|p| {
            let t = ((p.at - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + way * t).distance_squared(p.at) < p.radius * p.radius
        })
    }

    /// How far `p` is from `danger` and from the middle of every place, whichever is nearest.
    pub fn gap(&self, p: Vec2, danger: Vec2) -> f32 {
        self.places.iter().map(|q| q.at.distance(p)).fold(p.distance(danger), f32::min)
    }
}
