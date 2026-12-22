//! A few short tips for a new player, each once in a saved game and at the moment it helps. Doing what a tip teaches also ends it.

use std::collections::BTreeSet;

#[derive(Debug, PartialEq)]
pub struct Tip {
    pub id: &'static str,
    pub title: &'static str,
    /// `{enter}` stands for the player's own key.
    pub text: &'static str,
}
/// Short enough for three lines on the smallest picture.
pub const TIPS: [Tip; 10] = [
    Tip { id: "wanted", title: "Wanted", text: "Stay unseen outside the map's circle until the stars go." },
    Tip { id: "controls", title: "Controls", text: "{pause} opens the menu. All keys are listed under Controls." },
    Tip { id: "cars", title: "Cars", text: "{enter} at a car gets in. In traffic it throws the driver out." },
    Tip { id: "shops", title: "Shops", text: "{interact} at a counter shows the goods. Garages repair and paint." },
    Tip { id: "weapons", title: "Weapons", text: "Hold {aim} to aim. {fire} fires, {reload} reloads." },
    Tip { id: "map", title: "Map", text: "{map} opens the map. Mark a place there and a line leads you to it." },
    Tip { id: "water", title: "Swimming", text: "{crouch} dives, {jump} comes up and climbs out at ladders and jetties." },
    Tip { id: "wheel", title: "Weapon wheel", text: "Hold {wheel}, or right on the pad, and point at a weapon." },
    Tip { id: "throw", title: "Throwing", text: "{aim} shows where it lands. {fire} throws." },
    Tip { id: "scope", title: "Sight", text: "Hold {run} to hold your breath for a steady aim." },
];
pub const HINT: &str = "{hide-tip}: hide";

const FIRST: f32 = 3.0;
const SHOWN: f32 = 9.0;
const GAP: f32 = 12.0;
/// Play time on foot before the weapon tip and the map tip, and time in a car before the map tip.
const WEAPONS_AFTER: f32 = 45.0;
const MAP_AFTER: f32 = 100.0;
const DRIVE_FOR: f32 = 12.0;

/// What goes on right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// A screen, a menu, a big notice or the hospital: nothing is shown and no time counts.
    pub quiet: bool,
    pub driving: bool,
    pub wanted: bool,
    pub by_car: bool,
    pub by_shop: bool,
    pub swims: bool,
    /// Several weapons are carried; something to throw is in the hand.
    pub armed: bool,
    pub throws: bool,
    /// Looks through the glass on a gun.
    pub scope: bool,
}

#[derive(Clone, Debug)]
pub struct Tips {
    seen: BTreeSet<&'static str>,
    now: Option<(usize, f32)>,
    wait: f32,
    walked: f32,
    drove: f32,
}
impl Default for Tips {
    fn default() -> Tips {
        Tips { seen: BTreeSet::new(), now: None, wait: FIRST, walked: 0.0, drove: 0.0 }
    }
}

impl Tips {
    pub fn step(&mut self, dt: f32, m: &Moment) -> Option<&'static Tip> {
        if m.driving {
            self.done("cars");
        }
        if m.quiet {
            return None;
        }
        *(if m.driving { &mut self.drove } else { &mut self.walked }) += dt;
        if let Some((_, left)) = &mut self.now {
            *left -= dt;
            if *left <= 0.0 {
                self.hide();
            }
        } else {
            self.wait -= dt;
            if self.wait <= 0.0
                && let Some(i) = TIPS.iter().position(|t| !self.seen.contains(t.id) && self.fits(t.id, m))
            {
                self.seen.insert(TIPS[i].id);
                self.now = Some((i, SHOWN));
            }
        }
        self.now.map(|(i, _)| &TIPS[i])
    }

    fn fits(&self, id: &str, m: &Moment) -> bool {
        match id {
            "wanted" => m.wanted,
            "controls" => true,
            "cars" => m.by_car && !m.driving && !m.swims,
            "water" => m.swims,
            "shops" => m.by_shop,
            "wheel" => m.armed && !m.wanted && !m.swims,
            "scope" => m.scope,
            "throw" => m.throws && !m.driving && !m.swims,
            // The rest waits for a calm moment.
            "weapons" => !m.wanted && !m.driving && !m.swims && self.walked >= WEAPONS_AFTER,
            _ => !m.wanted && (self.walked >= MAP_AFTER || self.drove >= DRIVE_FOR),
        }
    }

    /// The player did what the tip teaches.
    pub fn done(&mut self, id: &str) {
        let Some(i) = TIPS.iter().position(|t| t.id == id) else { return };
        self.seen.insert(TIPS[i].id);
        if self.now.is_some_and(|n| n.0 == i) {
            self.hide();
        }
    }

    pub fn hide(&mut self) {
        (self.now, self.wait) = (None, GAP);
    }

    pub fn to_json(&self) -> serde_json::Value {
        self.seen.iter().copied().collect::<Vec<_>>().into()
    }
    pub fn from_json(value: &serde_json::Value) -> Tips {
        let seen = value.as_array().into_iter().flatten().filter_map(|v| TIPS.iter().find(|t| v == t.id)).map(|t| t.id).collect();
        Tips { seen, ..Default::default() }
    }
}
