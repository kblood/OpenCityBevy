//! The fuller arsenal: tools to strike with, the other guns, and what is thrown. The first six weapons are in `weapons`.
//! Names are invented, numbers are meant to fit those of the first six.

use crate::{
    throw::{Thing, Thrown},
    weapons::{Club, Gun, Kind, Weapon},
};

const fn tool(id: &'static str, name: &'static str, club: Club, swap: f32) -> Weapon {
    Weapon { id, name, kind: Kind::Club(club), swap, pace: 1.0 }
}

/// Short and quick; breaks a guard a little worse than the bat.
pub const CROWBAR: Weapon = tool("crowbar", "Wrecking Bar", Club { damage: 1.28, reach: 0.4, speed: 0.95, blade: false }, 0.36);
pub const HAMMER: Weapon = tool("hammer", "Claw Hammer", Club { damage: 1.22, reach: 0.18, speed: 1.12, blade: false }, 0.3);
/// The longest, and the slowest.
pub const GOLF: Weapon = tool("golf", "Nine Iron", Club { damage: 1.3, reach: 0.72, speed: 0.78, blade: false }, 0.42);

/// Six heavy rounds, one after the other.
pub const REVOLVER: Weapon = Weapon {
    id: "revolver",
    name: "Vesper Six",
    kind: Kind::Gun(Gun {
        magazine: 6,
        auto: false,
        interval: 0.36,
        reload: 1.9,
        by_round: false,
        pellets: 1,
        damage: 64.0,
        range: 80.0,
        falloff: 0.5,
        push: 6.4,
        hip: 0.0075,
        aimed: 0.0014,
        per_shot: 0.0055,
        widest: 0.034,
        kick: 0.034,
        kick_side: 0.005,
        settle: 0.26,
        raise: 0.2,
        loud: 44.0,
        one_hand: true,
    }),
    swap: 0.36,
    pace: 1.0,
};

/// Two darts. They hurt nobody and put everybody down.
pub const TASER: Weapon = Weapon {
    id: "taser",
    name: "Jolt Stunner",
    kind: Kind::Gun(Gun {
        magazine: 2,
        auto: false,
        interval: 0.6,
        reload: 1.7,
        by_round: false,
        pellets: 1,
        damage: 0.0,
        range: 9.0,
        falloff: 0.9,
        push: 0.0,
        hip: 0.012,
        aimed: 0.003,
        per_shot: 0.0,
        widest: 0.012,
        kick: 0.004,
        kick_side: 0.001,
        settle: 0.3,
        raise: 0.16,
        loud: 8.0,
        one_hand: true,
    }),
    swap: 0.3,
    pace: 1.0,
};

/// The shotgun with nearly everything taken off.
pub const SAWNOFF: Weapon = Weapon {
    id: "sawnoff",
    name: "Cutdown Twin",
    kind: Kind::Gun(Gun {
        magazine: 2,
        auto: false,
        interval: 0.22,
        reload: 1.5,
        by_round: false,
        pellets: 9,
        damage: 14.0,
        range: 17.0,
        falloff: 0.25,
        push: 2.7,
        hip: 0.075,
        aimed: 0.06,
        per_shot: 0.0,
        widest: 0.08,
        kick: 0.062,
        kick_side: 0.012,
        settle: 0.3,
        raise: 0.18,
        loud: 50.0,
        one_hand: true,
    }),
    swap: 0.36,
    pace: 0.99,
};

/// One round at a time, with a glass on top.
pub const MARKSMAN: Weapon = Weapon {
    id: "marksman",
    name: "Heron Longsight",
    kind: Kind::Gun(Gun {
        magazine: 5,
        auto: false,
        interval: 1.15,
        reload: 2.2,
        by_round: false,
        pellets: 1,
        damage: 96.0,
        range: 260.0,
        falloff: 0.8,
        push: 8.0,
        hip: 0.02,
        aimed: 0.0003,
        per_shot: 0.004,
        widest: 0.03,
        kick: 0.04,
        kick_side: 0.004,
        settle: 0.2,
        raise: 0.42,
        loud: 70.0,
        one_hand: false,
    }),
    swap: 0.65,
    pace: 0.9,
};

/// One bolt, then a long pull at the string. Nobody a street away hears it.
pub const CROSSBOW: Weapon = Weapon {
    id: "crossbow",
    name: "Whimbrel Crossbow",
    kind: Kind::Gun(Gun {
        magazine: 1,
        auto: false,
        interval: 0.6,
        reload: 2.4,
        by_round: false,
        pellets: 1,
        damage: 88.0,
        range: 75.0,
        falloff: 0.6,
        push: 4.0,
        hip: 0.022,
        aimed: 0.0014,
        per_shot: 0.0,
        widest: 0.022,
        kick: 0.012,
        kick_side: 0.002,
        settle: 0.3,
        raise: 0.34,
        loud: 9.0,
        one_hand: false,
    }),
    swap: 0.55,
    pace: 0.94,
};

pub const FLARE_GUN: Weapon = Weapon {
    id: "flaregun",
    name: "Beacon Flare Gun",
    kind: Kind::Gun(Gun {
        magazine: 1,
        auto: false,
        interval: 0.5,
        reload: 1.3,
        by_round: false,
        pellets: 1,
        // What the burning ball does to whomever it meets.
        damage: 34.0,
        range: 90.0,
        falloff: 0.99,
        push: 3.0,
        hip: 0.014,
        aimed: 0.006,
        per_shot: 0.0,
        widest: 0.014,
        kick: 0.018,
        kick_side: 0.003,
        settle: 0.3,
        raise: 0.18,
        loud: 24.0,
        one_hand: true,
    }),
    swap: 0.34,
    pace: 1.0,
};

/// Rare, dear, slow, and heard in half the city.
pub const LAUNCHER: Weapon = Weapon {
    id: "launcher",
    name: "Moth Launcher",
    kind: Kind::Gun(Gun {
        magazine: 1,
        auto: false,
        interval: 0.9,
        reload: 3.1,
        by_round: false,
        pellets: 1,
        damage: 0.0,
        range: 160.0,
        falloff: 0.99,
        push: 0.0,
        hip: 0.02,
        aimed: 0.005,
        per_shot: 0.0,
        widest: 0.02,
        kick: 0.05,
        kick_side: 0.01,
        settle: 0.2,
        raise: 0.55,
        loud: 130.0,
        one_hand: false,
    }),
    swap: 0.9,
    pace: 0.82,
};

const fn thrown(id: &'static str, name: &'static str, thing: Thing, most: u32) -> Weapon {
    Weapon { id, name, kind: Kind::Thrown(Thrown { thing, most }), swap: 0.3, pace: 1.0 }
}
pub const GRENADE: Weapon = thrown("grenade", "Pip Grenade", Thing::Grenade, 6);
pub const FIRE_BOTTLE: Weapon = thrown("firebottle", "Fire Bottle", Thing::Bottle, 6);
pub const SMOKE: Weapon = thrown("smoke", "Smoke Can", Thing::Smoke, 6);
pub const FLARE: Weapon = thrown("flare", "Road Flare", Thing::Flare, 10);

/// What comes out of a gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Bullet,
    /// Puts down whom it hits for [`STUNS`] seconds.
    Stun,
    /// Something that flies and is seen flying.
    Flies(Thing),
}
pub const STUNS: f64 = 6.0;

pub fn load(id: &str) -> Load {
    match id {
        "taser" => Load::Stun,
        "flaregun" => Load::Flies(Thing::Ball),
        "launcher" => Load::Flies(Thing::Shell),
        _ => Load::Bullet,
    }
}

/// The field of view through the glass on it, in degrees; `None` without one.
pub fn zoom(id: &str) -> Option<f32> {
    (id == "marksman").then_some(13.0)
}

/// The view turns this much slower through the glass, so that a movement of the hand goes as far on the screen.
pub fn slow(zoom: f32) -> f32 {
    ((zoom / 2.0).to_radians().tan() / 24f32.to_radians().tan()).clamp(0.1, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::{WEAPONS, find};

    #[test]
    fn every_weapon_is_found_by_its_id_and_by_its_first_word() {
        for w in &WEAPONS {
            assert!(std::ptr::eq(find(w.id).unwrap(), w), "{}", w.id);
            let word = w.name.split(' ').next().unwrap().to_lowercase();
            assert_eq!(find(&word).unwrap().id, w.id, "two weapons are called {word}");
            assert_eq!(usize::from(w.gun().is_some()) + usize::from(w.club().is_some()) + usize::from(w.thrown().is_some()), 1);
        }
    }

    #[test]
    fn each_gun_has_its_own_use() {
        let gun = |id: &str| find(id).unwrap().gun().unwrap();
        // The heaviest hit for one hand, but a third of the rounds in the same time.
        assert!(gun("revolver").damage > gun("pistol").damage * 1.5 && gun("revolver").interval > gun("pistol").interval * 2.0);
        assert!(gun("sawnoff").range < gun("shotgun").range && gun("sawnoff").one_hand && !gun("shotgun").one_hand);
        assert!(gun("marksman").damage_at(200.0) > gun("rifle").damage_at(0.0));
        assert!(gun("marksman").hip > gun("rifle").widest * 0.6, "it is no use from the hip");
        assert_eq!((gun("taser").damage_at(5.0), load("taser")), (0.0, Load::Stun));
        assert!(WEAPONS.iter().filter_map(|w| w.gun()).all(|g| g.loud <= gun("launcher").loud));
        // A bolt is as good as a rifle's round near by, no use far away, and quiet without a silencer.
        assert!(gun("crossbow").damage_at(30.0) > 80.0 && gun("crossbow").damage_at(80.0) == 0.0);
        assert!(gun("crossbow").loud < crate::parts::QUIET);
        // Turning through the glass is about a quarter as fast.
        assert!((0.2..0.3).contains(&slow(zoom("marksman").unwrap())) && zoom("rifle").is_none());
    }
}
