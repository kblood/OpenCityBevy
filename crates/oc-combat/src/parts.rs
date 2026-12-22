//! What is screwed onto a gun: a silencer, a larger magazine, a sight and a lamp. Bought once for one gun, and kept with it.

use crate::weapons::{Gun, WEAPONS, Weapon};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parts {
    pub silencer: bool,
    pub magazine: bool,
    pub sight: bool,
    pub lamp: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Silencer,
    Magazine,
    Sight,
    Lamp,
}
pub const PARTS: [(Part, &str); 4] =
    [(Part::Silencer, "silencer"), (Part::Magazine, "magazine"), (Part::Sight, "sight"), (Part::Lamp, "lamp")];

/// A silenced shot is heard this share as far, and hits a little softer.
const HUSH: f32 = 0.24;
const SOFTER: f32 = 0.92;
/// With a sight the aim is that much finer, the hand steadier under the kick, and the gun sooner up.
const FINER: f32 = 0.6;
const STEADIER: f32 = 0.75;
const SOONER: f32 = 0.85;
/// A gun quieter than this is one that people do not take for a gunshot from afar.
pub const QUIET: f32 = 25.0;

impl Parts {
    pub fn has(&self, part: Part) -> bool {
        match part {
            Part::Silencer => self.silencer,
            Part::Magazine => self.magazine,
            Part::Sight => self.sight,
            Part::Lamp => self.lamp,
        }
    }
    pub fn add(&mut self, part: Part) {
        match part {
            Part::Silencer => self.silencer = true,
            Part::Magazine => self.magazine = true,
            Part::Sight => self.sight = true,
            Part::Lamp => self.lamp = true,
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
        // The long rifles have a glass already.
        Part::Sight => matches!(id, "smg" | "shotgun" | "rifle"),
        Part::Lamp => matches!(id, "pistol" | "smg" | "shotgun" | "rifle"),
    }
}

/// Every gun with every set of parts it takes, made once.
static FITTED: LazyLock<Vec<(&'static str, Parts, Gun)>> = LazyLock::new(|| {
    let mut all = Vec::new();
    for (id, gun) in WEAPONS.iter().filter_map(|w| Some((w.id, w.gun()?))) {
        for set in 1..8 {
            let [silencer, magazine, sight] = [1, 2, 4].map(|bit| set & bit != 0);
            let on = Parts { silencer, magazine, sight, lamp: false };
            if PARTS.iter().any(|(part, _)| on.has(*part) && !takes(id, *part)) {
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
            if sight {
                (g.aimed, g.kick, g.kick_side, g.raise) = (g.aimed * FINER, g.kick * STEADIER, g.kick_side * STEADIER, g.raise * SOONER);
            }
            all.push((id, on, g));
        }
    }
    all
});

/// The gun as it is with these parts on it.
pub fn fitted(weapon: &'static Weapon, parts: Parts) -> Option<&'static Gun> {
    let plain = weapon.gun()?;
    // A lamp changes nothing about the shot.
    let parts = Parts { lamp: false, ..parts };
    if parts.is_none() {
        return Some(plain);
    }
    Some(FITTED.iter().find(|(id, p, _)| *id == weapon.id && *p == parts).map_or(plain, |f| &f.2))
}

/// Every gun with what shows of its parts, by name: `rifle-quiet-sight-lamp`.
static SHOWN: LazyLock<Vec<(&'static str, Parts, String)>> = LazyLock::new(|| {
    let mut all = Vec::new();
    for id in WEAPONS.iter().filter(|w| w.gun().is_some()).map(|w| w.id) {
        for set in 1..8 {
            let [silencer, sight, lamp] = [1, 2, 4].map(|bit| set & bit != 0);
            let on = Parts { silencer, magazine: false, sight, lamp };
            if PARTS.iter().any(|(part, _)| on.has(*part) && !takes(id, *part)) {
                continue;
            }
            let ends = [(silencer, "-quiet"), (sight, "-sight"), (lamp, "-lamp")];
            all.push((id, on, ends.iter().filter(|e| e.0).fold(id.to_string(), |name, e| name + e.1)));
        }
    }
    all
});

/// The name of the shape of a weapon with these parts on it, for the figures. A larger magazine does not show.
pub fn shown(id: &'static str, parts: Parts) -> &'static str {
    let parts = Parts { magazine: false, ..parts };
    if parts.is_none() {
        return id;
    }
    SHOWN.iter().find(|(gun, on, _)| *gun == id && *on == parts).map_or(id, |s| s.2.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::{Arms, find};

    #[test]
    fn parts_change_only_the_gun_they_are_on() {
        let pistol = find("pistol").unwrap();
        let plain = pistol.gun().unwrap();
        let quiet = fitted(pistol, Parts { silencer: true, ..Parts::default() }).unwrap();
        let both = fitted(pistol, Parts { silencer: true, magazine: true, ..Parts::default() }).unwrap();
        assert!(quiet.loud < QUIET && quiet.loud > 5.0 && quiet.magazine == plain.magazine && quiet.damage < plain.damage);
        assert_eq!((both.magazine, both.loud), (24, quiet.loud));
        assert_eq!(fitted(pistol, Parts::default()), Some(plain));
        // A part that does not fit changes nothing.
        let shotgun = find("shotgun").unwrap();
        assert_eq!(fitted(shotgun, Parts { silencer: true, magazine: true, ..Parts::default() }), shotgun.gun());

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

    #[test]
    fn a_sight_steadies_the_aim_and_a_lamp_changes_no_shot() {
        let rifle = find("rifle").unwrap();
        let plain = rifle.gun().unwrap();
        let sight = Parts { sight: true, ..Parts::default() };
        let with = fitted(rifle, sight).unwrap();
        assert!(with.aimed < plain.aimed && with.kick < plain.kick && with.raise < plain.raise);
        assert_eq!((with.hip, with.damage, with.magazine), (plain.hip, plain.damage, plain.magazine), "only for whoever aims");
        assert_eq!(fitted(rifle, Parts { lamp: true, ..sight }), Some(with));
        assert_eq!(fitted(rifle, Parts { lamp: true, ..Parts::default() }), Some(plain));
        let all = fitted(rifle, Parts { silencer: true, magazine: true, sight: true, lamp: true }).unwrap();
        assert!(all.loud < QUIET && all.magazine == 45 && all.aimed == with.aimed);
        assert!(
            takes("shotgun", Part::Lamp) && !takes("bat", Part::Lamp) && !takes("marksman", Part::Sight) && !takes("launcher", Part::Lamp)
        );
    }

    #[test]
    fn what_is_on_a_gun_shows() {
        let all = Parts { silencer: true, magazine: true, sight: true, lamp: true };
        assert_eq!(shown("rifle", all), "rifle-quiet-sight-lamp");
        assert_eq!(shown("pistol", Parts { lamp: true, ..Parts::default() }), "pistol-lamp");
        assert_eq!(shown("smg", Parts { magazine: true, ..Parts::default() }), "smg");
        assert_eq!((shown("bat", Parts::default()), shown("bat", all)), ("bat", "bat"));
    }

    #[test]
    fn an_old_save_has_no_lamp() {
        let old: Parts = serde_json::from_str(r#"{"silencer":true,"magazine":false}"#).unwrap();
        assert_eq!(old, Parts { silencer: true, ..Parts::default() });
    }
}
