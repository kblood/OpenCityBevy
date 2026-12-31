//! What the hacks have changed for now, and when each one lets go: doors that are open, alarms that are off or diverting, lights that
//! are out, crossings on green, cars that run or are unlocked. Also the cooldown of each target. Only what is live is kept, and the
//! list is short, so a frame that hacks nothing costs nothing.

use crate::target::{Act, Axis, Kind, Target};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A change that lasts for a while.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    /// A door is open, or a car is unlocked.
    Unlocked,
    /// The alarm box of a place is off, or a car's alarm and tracker are.
    AlarmOff,
    /// The alarm of a place is on, to draw somebody.
    Diverting,
    /// The lights of a place are out.
    Dark,
    /// The street lamps of a block are out.
    DarkBlock,
    /// A crossing is green for this axis.
    Green(Axis),
    /// A crossing is all red.
    AllRed,
    /// A car's engine runs.
    Running,
    /// A car's horn and lights go.
    Lured,
    /// A car's boot is open.
    BootOpen,
    /// A moving car brakes to a stand.
    Braking,
}

impl What {
    /// Seconds it lasts. Lamps stay out longer than lights, a crossing's green is short.
    pub fn span(self) -> f32 {
        match self {
            What::Unlocked => 60.0,
            What::AlarmOff => 90.0,
            What::Diverting => 45.0,
            What::Dark => 60.0,
            What::DarkBlock => 180.0,
            What::Green(_) | What::AllRed => 20.0,
            What::Running => 120.0,
            What::Lured => 20.0,
            What::BootOpen => 40.0,
            What::Braking => 6.0,
        }
    }
}

/// A change that is in force, with the target and place it is for.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Live {
    pub target: u32,
    pub place: Option<u32>,
    pub what: What,
    pub until: f32,
}

/// The key of a target's cooldown. A car's acts each have their own, so one can be undone while the car stays open to the next.
pub fn cooling_key(target: &Target, act: Act) -> String {
    if target.kind.is_car() { format!("{}/{act:?}", target.id) } else { target.id.to_string() }
}

/// The world of hacks: the time it has run, the changes in force, and when each target is secure again or ready.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub now: f32,
    pub live: Vec<Live>,
    /// Target id to the time it is ready again: secured again after a hack, or refilled for a cash machine.
    pub ready_at: BTreeMap<String, f32>,
}

impl World {
    /// Time goes on. Changes that have run out are dropped.
    pub fn tick(&mut self, dt: f32) {
        self.now += dt.max(0.0);
        let now = self.now;
        self.live.retain(|l| l.until > now);
    }

    /// Starts a change for `target`; a new one for the same target replaces the old one.
    pub fn begin(&mut self, target: &Target, what: What) {
        self.live.retain(|l| !(l.target == target.id && l.what == what));
        self.live.push(Live { target: target.id, place: target.place, what, until: self.now + what.span() });
    }

    /// Whether the target is ready to be hacked: not in its cooldown.
    pub fn ready(&self, target: &Target, act: Act) -> bool {
        self.ready_at.get(&cooling_key(target, act)).is_none_or(|&t| self.now >= t)
    }

    /// Starts the cooldown of a target that was hacked. A cash machine waits longer than a door.
    pub fn cool(&mut self, target: &Target, act: Act) {
        self.ready_at.insert(cooling_key(target, act), self.now + target.cooldown());
    }

    /// Whether a change is in force for this target.
    pub fn on(&self, target: u32, what: What) -> bool {
        self.live.iter().any(|l| l.target == target && l.what == what)
    }

    /// Whether a change is in force at this place, for any of its targets.
    pub fn at_place(&self, place: u32, what: What) -> bool {
        self.live.iter().any(|l| l.place == Some(place) && l.what == what)
    }
}

/// The change an act makes while it lasts; `None` for those that happen at once (paying out) or are not in the world (watching).
/// Lights out on a street lamp darkens its block, not the rooms of a place.
pub fn effect(target: &Target, act: Act) -> Option<What> {
    Some(match act {
        Act::Unlock => What::Unlocked,
        Act::AlarmOff => What::AlarmOff,
        Act::Divert => What::Diverting,
        Act::LightsOut if matches!(target.kind, Kind::Lamps) => What::DarkBlock,
        Act::LightsOut => What::Dark,
        Act::GreenFor(axis) => What::Green(axis),
        Act::AllRed => What::AllRed,
        Act::Start => What::Running,
        Act::Lure => What::Lured,
        Act::OpenBoot => What::BootOpen,
        Act::Stop => What::Braking,
        Act::Lock | Act::Payout | Act::Watch | Act::Loop | Act::Wipe => return None,
    })
}

/// What a finished hack does to the world: starts its change, if it has one, and cools its target down.
pub fn land(world: &mut World, target: &Target, act: Act) {
    let change = effect(target, act);
    if let Some(what) = change {
        world.begin(target, what);
    }
    if change.is_some() || matches!(act, Act::Payout | Act::Lock) {
        world.cool(target, act);
    }
}

impl World {
    /// Ends a change early, as when a door is locked again.

    pub fn shut(&mut self, target: u32, what: What) {
        self.live.retain(|l| !(l.target == target && l.what == what));
    }
}
