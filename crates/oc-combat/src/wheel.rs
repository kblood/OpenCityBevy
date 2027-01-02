//! The fields of the weapons: eight, bare hands on top, clockwise. The one ring (F6) offers each weapon in its group, and the number
//! keys choose through the same fields: `by_key`.

use crate::weapons::{Arms, Carried, Weapon};

pub const FIELDS: usize = 8;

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

/// What is chosen when the wheel is let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// There is nothing in that field: all stays as it is.
    Keep,
    Hands,
    Weapon(&'static str),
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
    let in_field = || lie(arms, usize::from(key).wrapping_sub(1)).map(|c| c.weapon).filter(|w| fits(w));
    let next = match in_field().position(|w| Some(w.id) == held) {
        Some(i) => in_field().chain(in_field()).nth(i + 1),
        None => in_field().find(|w| before.is_some_and(|b| b.id == w.id)).or_else(|| in_field().next()),
    };
    next.map_or(Choice::Keep, |w| Choice::Weapon(w.id))
}

/// The weapons carried that lie in a field.
pub fn lie(arms: &Arms, at: usize) -> impl Iterator<Item = &Carried> {
    arms.all().iter().filter(move |c| field(c.weapon) == at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::{WEAPONS, find};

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
    fn every_field_but_the_hands_has_a_weapon() {
        let mut full = [0; FIELDS];
        WEAPONS.iter().for_each(|w| full[field(w)] += 1);
        assert!(full[0] == 0 && full[1..].iter().all(|n| *n > 0), "{full:?}");
    }
}
