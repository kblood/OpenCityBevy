//! The jet of a fire hose, what it hits, and fires that go out under it.

use glam::Vec3;

/// The firefighter stands this far from the fire.
pub const REACH: f32 = 8.5;
/// Pieces the jet is drawn from.
pub const PIECES: usize = 5;
/// Seconds of water until a wreck is out.
const DOUSE: f32 = 7.0;
/// A wreck burns itself out after this, and never burns on for longer than that, even with an engine on the way.
const BURNS: f64 = 110.0;
const AT_MOST: f64 = 260.0;

/// The jet from the nozzle to where it lands: a low arch.
pub fn jet(from: Vec3, to: Vec3) -> [Vec3; PIECES + 1] {
    let high = 0.2 + 0.03 * from.distance(to);
    std::array::from_fn(|i| {
        let t = i as f32 / PIECES as f32;
        from.lerp(to, t) + Vec3::Y * (high * 4.0 * t * (1.0 - t))
    })
}

/// Whether the jet hits somebody who stands at `feet`, `tall` metres high.
pub fn hits(jet: &[Vec3], feet: Vec3, tall: f32) -> bool {
    jet.windows(2).any(|w| {
        let (a, way) = (w[0], w[1] - w[0]);
        let along = Vec3::new(way.x, 0.0, way.z);
        let to = feet - a;
        let t = ((to.x * along.x + to.z * along.z) / along.length_squared().max(1e-4)).clamp(0.0, 1.0);
        let q = a + way * t;
        let off = q - feet;
        off.x * off.x + off.z * off.z < 0.45 * 0.45 && (-0.1..tall).contains(&off.y)
    })
}

/// A wreck that burns until somebody puts it out, or for a while.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blaze {
    pub since: f64,
    pub wet: f32,
    pub out: bool,
}
impl Blaze {
    pub fn new(now: f64) -> Blaze {
        Blaze { since: now, wet: 0.0, out: false }
    }
    /// `coming`: an engine is on the way or there.
    pub fn step(&mut self, now: f64, coming: bool) {
        self.out |= self.wet >= DOUSE || now - self.since > if coming { AT_MOST } else { BURNS };
    }
    /// How big the flames are, 1 to 0.
    pub fn size(&self) -> f32 {
        if self.out { 0.0 } else { 1.0 - 0.75 * self.wet / DOUSE }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jet_lands_on_the_fire_and_hits_whoever_walks_into_it() {
        let (from, to) = (Vec3::new(0.0, 1.2, 0.0), Vec3::new(8.0, 0.9, 0.0));
        let jet = jet(from, to);
        assert!(jet[0].distance(from) < 1e-3 && jet[PIECES].distance(to) < 1e-3);
        assert!(jet.iter().all(|p| p.y < 2.2));
        assert!(hits(&jet, Vec3::new(4.0, 0.0, 0.2), 1.8));
        assert!(!hits(&jet, Vec3::new(4.0, 0.0, 0.8), 1.8), "beside it");
        assert!(!hits(&jet, Vec3::new(9.0, 0.0, 0.0), 1.8), "behind the fire");
        assert!(!hits(&jet, Vec3::new(4.0, 3.0, 0.0), 1.8), "on a roof");
    }

    #[test]
    fn water_puts_a_fire_out_and_without_it_the_fire_burns_down() {
        let mut b = Blaze::new(10.0);
        let mut now = 10.0;
        while !b.out {
            now += 0.1;
            b.wet += 0.1;
            b.step(now, true);
        }
        assert!((16.0..18.0).contains(&now) && b.size() == 0.0, "{now}");
        for (coming, end) in [(false, 120.0), (true, 270.0)] {
            let mut b = Blaze::new(10.0);
            b.step(end - 1.0, coming);
            assert!(!b.out);
            b.step(end + 1.0, coming);
            assert!(b.out);
        }
    }
}
