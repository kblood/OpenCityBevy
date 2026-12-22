//! The hand that holds a gun with a glass on it: it sways a little, and lies still while the breath is held.

use glam::Vec2;

/// Seconds one can hold it, and how fast it comes back.
const HOLDS: f32 = 4.0;
const COMES_BACK: f32 = 0.5;
/// Radians the sight wanders to either side.
const WANDERS: f32 = 0.0034;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breath {
    /// 1 is full.
    pub left: f32,
    pub held: bool,
    /// Out of breath: nothing is held until the key was let go and enough came back.
    spent: bool,
    /// How wide it sways now.
    wide: f32,
    /// Where in the sway it is, and where the sight was put last.
    time: f32,
    off: Vec2,
}
impl Default for Breath {
    fn default() -> Self {
        Breath { left: 1.0, held: false, spent: false, wide: 1.0, time: 0.0, off: Vec2::ZERO }
    }
}

impl Breath {
    /// Nobody looks through the glass.
    pub fn rest(&mut self, dt: f32) {
        self.left = (self.left + COMES_BACK * dt).min(1.0);
        (self.held, self.off) = (false, Vec2::ZERO);
        self.spent &= self.left < 0.4;
    }

    /// The turn of the view in this frame: x to the left and y up, in radians.
    pub fn step(&mut self, holds: bool, walks: bool, dt: f32) -> Vec2 {
        self.held = holds && !self.spent;
        if self.held {
            self.left -= dt / HOLDS;
            if self.left <= 0.0 {
                (self.left, self.spent, self.held) = (0.0, true, false);
            }
        } else {
            self.left = (self.left + COMES_BACK * dt).min(1.0);
            self.spent &= holds || self.left < 0.4;
        }
        let to = match () {
            _ if self.held => 0.08,
            _ if self.spent => 2.2,
            _ => 1.0,
        } * if walks { 1.8 } else { 1.0 };
        self.wide += (to - self.wide) * (1.0 - (-5.0 * dt).exp());
        self.time += dt;
        let t = self.time;
        // Slow curves that do not come round together.
        let curve = Vec2::new((t * 0.83).sin() * 0.7 + (t * 1.91).sin() * 0.3, (t * 1.27 + 0.6).sin() * 0.65 + (t * 2.6).sin() * 0.25);
        let off = curve * WANDERS * self.wide;
        let turn = off - self.off;
        self.off = off;
        turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the sight gets from where it was in `seconds`.
    fn wanders(b: &mut Breath, holds: bool, seconds: f32) -> f32 {
        let (mut at, mut most) = (Vec2::ZERO, 0.0f32);
        for _ in 0..(seconds * 60.0) as usize {
            at += b.step(holds, false, 1.0 / 60.0);
            most = most.max(at.length());
        }
        most
    }

    #[test]
    fn a_held_breath_steadies_the_hand_until_it_is_spent() {
        let mut b = Breath::default();
        // At most a quarter of a degree either way, a small part of the thirteen degrees in the glass.
        let free = wanders(&mut b, false, 10.0);
        assert!((0.002..0.012).contains(&free), "{free}");
        wanders(&mut b, true, 1.0);
        assert!(b.held);
        let still = wanders(&mut b, true, 2.0);
        assert!(still < free * 0.25, "{still} and {free}");
        let spent = wanders(&mut b, true, 6.0);
        assert!(!b.held && spent > free * 0.8, "{spent}");
        // Letting go brings it back.
        wanders(&mut b, false, 3.0);
        wanders(&mut b, true, 0.5);
        assert!(b.held);
    }
}
