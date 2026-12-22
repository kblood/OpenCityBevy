//! The weapon wheel: eight fields round the middle, bare hands on top. The mouse or the stick points at a field; the keys for the
//! next and the last weapon go through what lies in it.

use crate::weapons::{Arms, Carried, Weapon};
use glam::Vec2;

pub const FIELDS: usize = 8;
pub const NAMES: [&str; FIELDS] = ["Hands", "Melee", "Handguns", "Automatics", "Shotguns", "Rifles", "Heavy", "Thrown"];

/// The field a weapon lies in, clockwise from the top.
pub fn field(weapon: &Weapon) -> usize {
    match weapon.id {
        _ if weapon.club().is_some() => 1,
        _ if weapon.thrown().is_some() => 7,
        "smg" => 3,
        "shotgun" | "sawnoff" => 4,
        "rifle" | "marksman" | "crossbow" => 5,
        "flaregun" | "launcher" => 6,
        _ => 2,
    }
}

/// Which field a direction points at: x to the right, y up. `None` near the middle.
pub fn pointed(way: Vec2) -> Option<usize> {
    if way.length_squared() < 0.09 {
        return None;
    }
    let turn = way.x.atan2(way.y) / std::f32::consts::TAU * FIELDS as f32;
    Some(turn.round().rem_euclid(FIELDS as f32) as usize % FIELDS)
}

/// What is chosen when the wheel is let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// There is nothing in that field: all stays as it is.
    Keep,
    Hands,
    Weapon(&'static str),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    way: Vec2,
    pub at: usize,
    /// Which weapon of each field.
    within: [usize; FIELDS],
}

impl Wheel {
    /// Opens on what is in the hand.
    pub fn open(arms: &Arms) -> Wheel {
        let mut wheel = Wheel::default();
        if let Some(held) = arms.held() {
            wheel.at = field(held.weapon);
            wheel.within[wheel.at] = Self::lie(arms, wheel.at).position(|c| c.weapon.id == held.weapon.id).unwrap_or(0);
        }
        wheel
    }

    /// The weapons carried that lie in a field.
    pub fn lie(arms: &Arms, at: usize) -> impl Iterator<Item = &Carried> {
        arms.all().iter().filter(move |c| field(c.weapon) == at)
    }

    /// `look` is the movement of the view in radians that the wheel takes for itself; `step` goes through the field.
    pub fn turn(&mut self, arms: &Arms, look: Vec2, step: i32) {
        const SHARP: f32 = 4.0;
        self.way = (self.way + look * SHARP).clamp_length_max(1.0);
        if let Some(at) = pointed(self.way) {
            self.at = at;
        }
        let n = Self::lie(arms, self.at).count();
        if n > 0 && step != 0 {
            self.within[self.at] = (self.within[self.at] as i32 + step).rem_euclid(n as i32) as usize;
        }
    }

    /// The weapon a field shows, and how many lie in it.
    pub fn shown<'a>(&self, arms: &'a Arms, at: usize) -> Option<(&'a Carried, usize)> {
        let n = Self::lie(arms, at).count();
        Self::lie(arms, at).nth(self.within[at].min(n.saturating_sub(1))).map(|c| (c, n))
    }

    pub fn choice(&self, arms: &Arms) -> Choice {
        match self.shown(arms, self.at) {
            _ if self.at == 0 => Choice::Hands,
            Some((c, _)) => Choice::Weapon(c.weapon.id),
            None => Choice::Keep,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::{WEAPONS, find};

    #[test]
    fn the_wheel_points_and_steps() {
        for (way, at) in [(Vec2::Y, 0), (Vec2::ONE, 1), (Vec2::X, 2), (Vec2::NEG_Y, 4), (Vec2::NEG_X, 6), (Vec2::new(-1.0, 1.0), 7)] {
            assert_eq!(pointed(way), Some(at), "{way}");
        }
        assert_eq!(pointed(Vec2::X * 0.1), None);

        let mut arms = Arms::default();
        for id in ["pistol", "revolver", "bat", "grenade"] {
            arms.give(find(id).unwrap(), 0);
        }
        arms.draw(Some("revolver"), 0.0);
        let mut w = Wheel::open(&arms);
        assert_eq!(w.choice(&arms), Choice::Weapon("revolver"), "let go at once, nothing changes");
        w.turn(&arms, Vec2::ZERO, 1);
        assert_eq!(w.choice(&arms), Choice::Weapon("pistol"));
        // A movement of the hand to the lower left, where the shotguns and the rifles are: there are none.
        w.turn(&arms, Vec2::new(-0.3, -0.3), 0);
        assert_eq!((w.at, w.choice(&arms)), (5, Choice::Keep));
        w.turn(&arms, Vec2::new(0.0, 1.0), 0);
        assert_eq!(w.choice(&arms), Choice::Hands);
        w.turn(&arms, Vec2::new(-1.0, 0.0), 3);
        assert_eq!(w.choice(&arms), Choice::Keep);
    }

    #[test]
    fn every_field_but_the_hands_has_a_weapon() {
        let mut full = [0; FIELDS];
        WEAPONS.iter().for_each(|w| full[field(w)] += 1);
        assert!(full[0] == 0 && full[1..].iter().all(|n| *n > 0), "{full:?}");
    }
}
