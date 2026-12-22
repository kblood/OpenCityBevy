//! What is screwed onto a gun: a silencer and a larger magazine. Bought once for one gun, and kept with it.

use crate::weapons::{Gun, WEAPONS, Weapon};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parts {
    pub silencer: bool,
    pub magazine: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Silencer,
    Magazine,
}
pub const PARTS: [(Part, &str); 2] = [(Part::Silencer, "silencer"), (Part::Magazine, "magazine")];

/// A silenced shot is heard this share as far, and hits a little softer.
const HUSH: f32 = 0.24;
const SOFTER: f32 = 0.92;
/// A gun quieter than this is one that people do not take for a gunshot from afar.
pub const QUIET: f32 = 25.0;

impl Parts {
    pub fn has(&self, part: Part) -> bool {
        if part == Part::Silencer { self.silencer } else { self.magazine }
    }
    pub fn add(&mut self, part: Part) {
        match part {
            Part::Silencer => self.silencer = true,
            Part::Magazine => self.magazine = true,
        }
    }
    pub fn is_none(&self) -> bool {
        *self == Parts::default()
    }
}

/// The part with this name in the shop.
pub fn part(id: &str) -> Option<Part> {
    PARTS.iter().find(|p| p.1 == id).map(|p| p.0)
}

/// How many rounds the larger magazine of a gun holds, for those that there is one for.
fn larger(id: &str) -> Option<u32> {
    match id {
        "pistol" => Some(24),
        "smg" => Some(50),
        "rifle" => Some(45),
        _ => None,
    }
}

/// Whether a part goes onto this weapon at all.
pub fn takes(id: &str, part: Part) -> bool {
    match part {
        Part::Silencer => matches!(id, "pistol" | "smg" | "rifle" | "marksman"),
        Part::Magazine => larger(id).is_some(),
    }
}

/// Every gun with every set of parts it takes, made once.
static FITTED: LazyLock<Vec<(&'static str, Parts, Gun)>> = LazyLock::new(|| {
    let mut all = Vec::new();
    for (id, gun) in WEAPONS.iter().filter_map(|w| Some((w.id, w.gun()?))) {
        for (silencer, magazine) in [(true, false), (false, true), (true, true)] {
            if silencer && !takes(id, Part::Silencer) || magazine && !takes(id, Part::Magazine) {
                continue;
            }
            let mut g = *gun;
            if silencer {
                (g.loud, g.damage) = (g.loud * HUSH, g.damage * SOFTER);
            }
            if let Some(rounds) = larger(id).filter(|_| magazine) {
                // The same spare rounds go into fewer magazines: see `Gun::most_spare`.
                (g.magazine, g.reload) = (rounds, g.reload * 1.12);
            }
            all.push((id, Parts { silencer, magazine }, g));
        }
    }
    all
});

/// The gun as it is with these parts on it.
pub fn fitted(weapon: &'static Weapon, parts: Parts) -> Option<&'static Gun> {
    let plain = weapon.gun()?;
    if parts.is_none() {
        return Some(plain);
    }
    Some(FITTED.iter().find(|(id, p, _)| *id == weapon.id && *p == parts).map_or(plain, |f| &f.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::{Arms, find};

    #[test]
    fn parts_change_only_the_gun_they_are_on() {
        let pistol = find("pistol").unwrap();
        let plain = pistol.gun().unwrap();
        let quiet = fitted(pistol, Parts { silencer: true, magazine: false }).unwrap();
        let both = fitted(pistol, Parts { silencer: true, magazine: true }).unwrap();
        assert!(quiet.loud < QUIET && quiet.loud > 5.0 && quiet.magazine == plain.magazine && quiet.damage < plain.damage);
        assert_eq!((both.magazine, both.loud), (24, quiet.loud));
        assert_eq!(fitted(pistol, Parts::default()), Some(plain));
        // A part that does not fit changes nothing.
        let shotgun = find("shotgun").unwrap();
        assert_eq!(fitted(shotgun, Parts { silencer: true, magazine: true }), shotgun.gun());

        let mut arms = Arms::default();
        arms.give(pistol, 45);
        arms.give(shotgun, 0);
        arms.draw(Some("pistol"), 0.0);
        assert!(arms.fit("pistol", Part::Magazine) && !arms.fit("pistol", Part::Magazine), "once is enough");
        assert!(!arms.fit("shotgun", Part::Magazine) && !arms.fit("rifle", Part::Silencer), "not that one, not without one");
        let gun = arms.gun().unwrap();
        let held = arms.held_mut().unwrap();
        assert_eq!((held.rounds.loaded, held.rounds.spare), (15, 30));
        assert!(held.rounds.reload(gun, 1.0), "there is room for nine more");
        held.rounds.update(gun, 9.0);
        assert_eq!((held.rounds.loaded, held.rounds.spare), (24, 21));
    }
}
