//! The boot of the player's own cars: weapons, rounds and vests that wait there. All own cars share one, whichever is opened.

use crate::{
    health::PLATES,
    parts::{self, PARTS, Parts},
    weapons::{Arms, Gun, Weapon, find},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many weapons and vests have room, and rounds of each kind as many as one can carry, this many times.
pub const WEAPONS: usize = 10;
pub const VESTS: usize = 4;
const LOADS: u32 = 3;
/// Less armour than this is a rag.
const WORN_OUT: f32 = 1.0;

/// A weapon with the rounds that are in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stored {
    pub weapon: String,
    pub rounds: u32,
    #[serde(default)]
    pub parts: Parts,
    #[serde(default)]
    pub bought: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Boot {
    pub weapons: Vec<Stored>,
    /// Loose rounds, by the weapon they are for.
    pub rounds: BTreeMap<String, u32>,
    /// What is left of each vest, as armour.
    pub vests: Vec<f32>,
}

/// One line of the page, and what choosing it does.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// Not ours: the clothes that are in the boot, too.
    Clothes,
    PutWeapon(&'static str),
    PutRounds(&'static str),
    PutVest,
    /// By their places in the boot.
    TakeWeapon(usize),
    TakeRounds(&'static str),
    TakeVest(usize),
    Shut,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub row: Row,
    pub text: String,
    pub right: String,
    /// Why it cannot be done now.
    pub no: Option<&'static str>,
}

fn count(weapon: &Weapon, rounds: u32) -> String {
    match (weapon.gun(), weapon.thrown()) {
        (Some(_), _) if rounds == 1 => "1 round".into(),
        (Some(_), _) => format!("{rounds} rounds"),
        (_, Some(_)) => format!("{rounds} of them"),
        _ => String::new(),
    }
}
fn with(parts: Parts) -> String {
    PARTS.iter().filter(|(p, _)| parts.has(*p)).map(|(_, name)| format!(" · {name}")).collect()
}
fn vest(armour: f32) -> &'static str {
    if armour > crate::health::MOST_ARMOUR { "plate carrier" } else { "vest" }
}

impl Boot {
    /// From a save: nothing unknown, and nothing broken.
    pub fn sound(mut self) -> Boot {
        self.weapons.retain(|s| find(&s.weapon).is_some());
        self.rounds.retain(|id, n| *n > 0 && find(id).is_some_and(|w| w.gun().is_some()));
        self.vests.retain(|v| (WORN_OUT..=PLATES).contains(v));
        self
    }

    /// How many more rounds for this gun there is room for.
    pub fn room(&self, id: &str) -> u32 {
        let most = find(id).and_then(Weapon::gun).map_or(0, |g| g.most_spare() * LOADS);
        most.saturating_sub(self.rounds.get(id).copied().unwrap_or(0))
    }

    /// Something new from a shop. False when there is no room.
    pub fn stow(&mut self, id: &str, rounds: u32) -> bool {
        match id {
            "vest" | "armour" | "plates" => {
                let room = self.vests.len() < VESTS;
                if room {
                    self.vests.push(if id == "plates" { PLATES } else { crate::health::MOST_ARMOUR });
                }
                room
            }
            _ => {
                let Some(weapon) = find(id) else { return false };
                // More of what is thrown goes to the others.
                if let Some(t) = weapon.thrown()
                    && let Some(have) = self.weapons.iter_mut().find(|s| s.weapon == id && s.rounds + rounds <= t.most)
                {
                    have.rounds += rounds;
                    return true;
                }
                if self.weapons.len() >= WEAPONS {
                    return false;
                }
                let rounds = if rounds == 0 { weapon.gun().map_or(0, |g: &Gun| g.magazine) } else { rounds };
                self.weapons.push(Stored { weapon: id.into(), rounds, parts: Parts::default(), bought: true });
                true
            }
        }
    }
    /// Loose rounds from a shop. False when there is no room for all of them.
    pub fn stow_rounds(&mut self, id: &str, rounds: u32) -> bool {
        let room = self.room(id) >= rounds;
        if room {
            *self.rounds.entry(id.into()).or_default() += rounds;
        }
        room
    }

    /// All there is to do with these things in the hands and this armour on. `clothes`: why nobody can change here now.
    pub fn lines(&self, arms: &Arms, armour: f32, clothes: Option<&'static str>) -> Vec<Line> {
        let line = |row, text: String, right: String, no| Line { row, text, right, no };
        let mut all = vec![line(Row::Clothes, "Change clothes".into(), String::new(), clothes)];
        for (i, s) in self.weapons.iter().enumerate() {
            let Some(w) = find(&s.weapon) else { continue };
            let have = arms.all().iter().find(|c| c.weapon.id == w.id);
            let full = have.is_some_and(|c| w.thrown().is_none() || c.room() == 0);
            let no = full.then_some(if w.thrown().is_some() { "You cannot carry more" } else { "You carry one already" });
            all.push(line(Row::TakeWeapon(i), format!("Take {}{}", w.name, with(s.parts)), count(w, s.rounds), no));
        }
        for (id, n) in &self.rounds {
            let Some(w) = find(id) else { continue };
            let have = arms.all().iter().find(|c| c.weapon.id == w.id);
            let no = match have {
                None => Some("You do not carry the gun it is for"),
                Some(c) => (c.room() == 0).then_some("You cannot carry more"),
            };
            all.push(line(Row::TakeRounds(w.id), format!("Take rounds · {}", w.name), n.to_string(), no));
        }
        for (i, v) in self.vests.iter().enumerate() {
            let no = (armour >= *v).then_some("What you wear is better");
            all.push(line(Row::TakeVest(i), format!("Put on the {}", vest(*v)), format!("armour {v:.0}"), no));
        }
        let full = (self.weapons.len() >= WEAPONS).then_some("No room for more weapons");
        for c in arms.all() {
            let rounds = if c.weapon.thrown().is_some() { c.rounds.loaded } else { c.rounds.loaded + c.rounds.spare };
            all.push(line(
                Row::PutWeapon(c.weapon.id),
                format!("Put in {}{}", c.weapon.name, with(c.parts)),
                count(c.weapon, rounds),
                full,
            ));
            if c.gun().is_some() && c.rounds.spare > 0 {
                let no = (self.room(c.weapon.id) == 0).then_some("No room for more of these");
                all.push(line(Row::PutRounds(c.weapon.id), format!("Put in rounds · {}", c.weapon.name), c.rounds.spare.to_string(), no));
            }
        }
        if armour >= WORN_OUT {
            let no = (self.vests.len() >= VESTS).then_some("No room for more vests");
            all.push(line(Row::PutVest, format!("Put in the {}", vest(armour)), format!("armour {armour:.0}"), no));
        }
        all.push(line(Row::Shut, "Done".into(), String::new(), None));
        all
    }

    /// Does what a line says, one magazine at a time for rounds. The caller has looked at [`Line::no`].
    pub fn act(&mut self, row: &Row, arms: &mut Arms, armour: &mut f32) {
        match row {
            Row::PutWeapon(id) => {
                let Some(c) = arms.all().iter().find(|c| c.weapon.id == *id) else { return };
                let rounds = c.rounds.loaded + c.rounds.spare;
                self.weapons.push(Stored { weapon: (*id).into(), rounds, parts: c.parts, bought: c.bought });
                arms.part_with(id);
            }
            Row::PutRounds(id) => {
                let Some(c) = arms.all().iter().find(|c| c.weapon.id == *id) else { return };
                let (Some(gun), loaded, spare) = (c.gun(), c.rounds.loaded, c.rounds.spare) else { return };
                let some = gun.magazine.min(spare).min(self.room(id));
                *self.rounds.entry((*id).into()).or_default() += some;
                // Not through `load`, which would fill the magazine from the pocket.
                arms.set_rounds(id, loaded, spare - some);
            }
            Row::PutVest => {
                self.vests.push(*armour);
                *armour = 0.0;
            }
            Row::TakeWeapon(i) => {
                if *i >= self.weapons.len() {
                    return;
                }
                let Some(w) = find(&self.weapons[*i].weapon) else { return };
                if let (Some(_), Some(c)) = (w.thrown(), arms.all().iter().find(|c| c.weapon.id == w.id)) {
                    let some = c.room().min(self.weapons[*i].rounds);
                    arms.give(w, some);
                    self.weapons[*i].rounds -= some;
                    if self.weapons[*i].rounds == 0 {
                        self.weapons.remove(*i);
                    }
                    return;
                }
                let s = self.weapons.remove(*i);
                arms.give(w, s.rounds);
                for (part, _) in parts::PARTS.iter().filter(|(p, _)| s.parts.has(*p)) {
                    arms.fit(w.id, *part);
                }
                // An empty gun stays empty, and a larger magazine has its rounds.
                arms.load(w.id, s.rounds);
                if s.bought {
                    arms.buy(w.id);
                }
            }
            Row::TakeRounds(id) => {
                let Some(have) = self.rounds.get_mut(*id) else { return };
                let Some(c) = arms.all().iter().find(|c| c.weapon.id == *id) else { return };
                let (Some(gun), Some(w)) = (c.gun(), find(id)) else { return };
                let some = gun.magazine.min(*have).min(c.room());
                *have -= some;
                if *have == 0 {
                    self.rounds.remove(*id);
                }
                arms.give(w, some);
            }
            Row::TakeVest(i) if *i < self.vests.len() => {
                // The one that is taken off goes in its place.
                let old = std::mem::replace(armour, self.vests[*i]);
                if old >= WORN_OUT {
                    self.vests[*i] = old;
                } else {
                    self.vests.remove(*i);
                }
            }
            Row::TakeVest(_) | Row::Clothes | Row::Shut => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::Part;

    fn armed() -> Arms {
        let mut arms = Arms::default();
        arms.give(find("pistol").unwrap(), 60);
        arms.give(find("rifle").unwrap(), 90);
        arms.fit("rifle", Part::Sight);
        arms.buy("rifle");
        arms
    }
    fn total(arms: &Arms, id: &str) -> u32 {
        arms.all().iter().find(|c| c.weapon.id == id).map_or(0, |c| c.rounds.loaded + c.rounds.spare)
    }

    #[test]
    fn a_weapon_comes_out_as_it_went_in() {
        let (mut boot, mut arms, mut armour) = (Boot::default(), armed(), 0.0);
        arms.load("rifle", 7);
        boot.act(&Row::PutWeapon("rifle"), &mut arms, &mut armour);
        assert!(arms.all().len() == 1 && boot.weapons.len() == 1);
        let text = serde_json::to_string(&boot).unwrap();
        let mut boot = serde_json::from_str::<Boot>(&text).unwrap().sound();
        boot.act(&Row::TakeWeapon(0), &mut arms, &mut armour);
        let rifle = arms.all().iter().find(|c| c.weapon.id == "rifle").unwrap();
        assert!(rifle.parts.sight && rifle.bought && total(&arms, "rifle") == 7 && boot == Boot::default());
    }

    #[test]
    fn no_round_is_lost_or_made() {
        let (mut boot, mut arms, mut armour) = (Boot::default(), armed(), 0.0);
        let before = total(&arms, "pistol");
        for _ in 0..20 {
            boot.act(&Row::PutRounds("pistol"), &mut arms, &mut armour);
            assert_eq!(total(&arms, "pistol") + boot.rounds["pistol"], before);
        }
        assert!(total(&arms, "pistol") > 0, "what is in the magazine stays");
        for _ in 0..20 {
            boot.act(&Row::TakeRounds("pistol"), &mut arms, &mut armour);
            assert_eq!(total(&arms, "pistol") + boot.rounds.get("pistol").copied().unwrap_or(0), before);
        }
        assert!(boot.rounds.is_empty());
    }

    #[test]
    fn vests_keep_their_wear_and_change_places() {
        let (mut boot, mut arms, mut armour) = (Boot::default(), Arms::default(), 13.0);
        boot.act(&Row::PutVest, &mut arms, &mut armour);
        assert!(armour == 0.0 && boot.vests == [13.0]);
        assert!(boot.stow("plates", 0));
        armour = 25.0;
        let refused = |b: &Boot, a: f32| b.lines(&Arms::default(), a, None).iter().filter(|l| l.no.is_some()).count();
        assert_eq!(refused(&boot, armour), 1, "the worn one is no better");
        boot.act(&Row::TakeVest(1), &mut arms, &mut armour);
        assert!(armour == PLATES && boot.vests == [13.0, 25.0]);
        while boot.stow("vest", 0) {}
        assert_eq!(boot.vests.len(), VESTS);
    }

    #[test]
    fn a_shop_fills_it_only_as_far_as_there_is_room() {
        let mut boot = Boot::default();
        assert!(boot.stow("grenade", 1) && boot.stow("grenade", 1) && boot.weapons.len() == 1 && boot.weapons[0].rounds == 2);
        while boot.stow("shotgun", 12) {}
        assert_eq!(boot.weapons.len(), WEAPONS);
        while boot.stow_rounds("pistol", 15) {}
        assert!(boot.room("pistol") < 15 && !boot.stow("no such thing", 1));
        let lines = boot.lines(&armed(), 0.0, None);
        assert!(lines.iter().filter(|l| matches!(l.row, Row::PutWeapon(_))).all(|l| l.no.is_some()));
    }
}
