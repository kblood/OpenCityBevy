//! The weapon wheel: eight fields round the middle, bare hands on top. The mouse or the stick points at a field; the keys for the
//! next and the last weapon go through what lies in it. The number keys choose the same fields without it.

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

/// The number key for what was in the hand before; the keys below it are the fields.
pub const BEFORE: u8 = 9;

/// What a number key takes: the weapon of that field used last, or the first in it, and pressed again the next one. `fits` says what
/// can be drawn here. `Keep`: there is nothing of that kind.
pub fn by_key(arms: &Arms, key: u8, fits: impl Fn(&Weapon) -> bool) -> Choice {
    let held = arms.held().map(|c| c.weapon.id);
    let before = arms.last().map(|c| c.weapon).filter(|w| Some(w.id) != held);
    if key == 1 {
        return Choice::Hands;
    }
    if key == BEFORE {
        return match before {
            None => Choice::Hands,
            Some(w) if fits(w) => Choice::Weapon(w.id),
            Some(_) => Choice::Keep,
        };
    }
    let lie = || Wheel::lie(arms, usize::from(key).wrapping_sub(1)).map(|c| c.weapon).filter(|w| fits(w));
    let next = match lie().position(|w| Some(w.id) == held) {
        Some(i) => lie().chain(lie()).nth(i + 1),
        None => lie().find(|w| before.is_some_and(|b| b.id == w.id)).or_else(|| lie().next()),
    };
    next.map_or(Choice::Keep, |w| Choice::Weapon(w.id))
}

impl Wheel {
    /// Opens on what is in the hand.
    pub fn open(arms: &Arms) -> Wheel {
        let mut wheel = Wheel::default();
        wheel.point(arms, arms.held());
        wheel
    }

    fn point(&mut self, arms: &Arms, weapon: Option<&Carried>) {
        self.at = weapon.map_or(0, |c| field(c.weapon));
        if let Some(c) = weapon {
            self.within[self.at] = Self::lie(arms, self.at).position(|x| x.weapon.id == c.weapon.id).unwrap_or(0);
        }
    }

    /// A number key while the wheel is open points at its field; pressed again it goes on to the next weapon there.
    pub fn press(&mut self, arms: &Arms, key: u8) {
        // The hand on the mouse begins anew from here.
        self.way = Vec2::ZERO;
        match usize::from(key).wrapping_sub(1) {
            at if at == self.at => self.turn(arms, Vec2::ZERO, 1),
            at if at < FIELDS => self.at = at,
            _ => self.point(arms, arms.last()),
        }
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
    fn number_keys_take_a_kind_and_go_through_it() {
        let mut arms = Arms::default();
        for id in ["pistol", "revolver", "bat", "rifle"] {
            arms.give(find(id).unwrap(), 0);
        }
        let any = |_: &Weapon| true;
        let mut press = |key: u8, short: bool| {
            let choice = by_key(&arms, key, |w| !short || w.one_handed());
            match choice {
                Choice::Keep => {}
                Choice::Hands => arms.draw(None, 0.0),
                Choice::Weapon(id) => arms.draw(Some(id), 0.0),
            }
            (choice != Choice::Keep, arms.held().map_or("", |c| c.weapon.id))
        };
        // The two handguns in turn, whatever their order in the bag is.
        let first = press(3, false).1;
        let second = press(3, false).1;
        assert!(first != second && [first, second].iter().all(|id| ["pistol", "revolver"].contains(id)), "{first} {second}");
        assert_eq!(press(3, false).1, first, "round again");
        press(3, false);
        assert_eq!(press(6, false), (true, "rifle"));
        assert_eq!(press(6, false), (true, "rifle"), "the only one stays");
        assert_eq!(press(3, false).1, second, "the one used last, not the first");
        assert_eq!(press(5, false), (false, second), "no shotgun");
        assert_eq!(press(9, false), (true, "rifle"));
        assert_eq!(press(9, false).1, second, "there and back");
        // Out of a window only what one hand holds.
        assert_eq!(press(6, true), (false, second));
        assert_eq!(press(9, true), (false, second));
        assert_eq!(press(1, false), (true, ""));
        assert_eq!(press(9, false).1, second);
        assert_eq!(press(9, false), (true, ""), "and back to the bare hands");
        assert_eq!(by_key(&Arms::default(), 9, any), Choice::Hands);
        assert_eq!((by_key(&arms, 0, any), by_key(&arms, 200, any)), (Choice::Keep, Choice::Keep), "no such keys");
    }

    #[test]
    fn number_keys_point_the_open_wheel() {
        let mut arms = Arms::default();
        for id in ["pistol", "revolver", "bat"] {
            arms.give(find(id).unwrap(), 0);
        }
        arms.draw(Some("bat"), 0.0);
        arms.draw(Some("pistol"), 0.0);
        let mut w = Wheel::open(&arms);
        w.press(&arms, 3);
        assert_eq!(w.choice(&arms), Choice::Weapon("revolver"));
        w.press(&arms, 5);
        assert_eq!((w.at, w.choice(&arms)), (4, Choice::Keep));
        w.press(&arms, 9);
        assert_eq!(w.choice(&arms), Choice::Weapon("bat"));
        // A mouse that lies still does not take it back.
        w.turn(&arms, Vec2::ZERO, 0);
        assert_eq!(w.choice(&arms), Choice::Weapon("bat"));
        w.press(&arms, 1);
        assert_eq!(w.choice(&arms), Choice::Hands);
    }

    #[test]
    fn every_field_but_the_hands_has_a_weapon() {
        let mut full = [0; FIELDS];
        WEAPONS.iter().for_each(|w| full[field(w)] += 1);
        assert!(full[0] == 0 && full[1..].iter().all(|n| *n > 0), "{full:?}");
    }
}
