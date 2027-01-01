//! What this crate offers and needs beyond `oc-contract`, and who answers it. Everything here is made of plain names and places, so
//! that a mission can mirror it. The game works without the answers, only poorer.

use crate::build::Block;
use bevy::prelude::*;

// ---- for missions: anyone writes, this crate answers -------------------------------------------------------------------

/// Keep a hideout for a mission: from now on it does not fill up again by itself, and nobody else can reserve it. **This crate
/// answers** with [`Reserved`] in the same frame or the next. `by` is the mission's id.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Reserve {
    pub by: String,
    /// One of [`Hideouts`], such as `lock-ups`; empty for any that is free and not robbed lately, the nearest to the player first.
    pub hideout: String,
    /// Set it up anew, as if nobody had ever been there: all guards, a full safe. Never while the player is inside.
    pub fresh: bool,
}

/// The answer to [`Reserve`]. Written by this crate.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Reserved {
    pub by: String,
    /// The hideout that was asked for or chosen.
    pub hideout: String,
    /// Empty when it worked; otherwise why not: `unknown`, `taken`, `inside`.
    pub refused: &'static str,
}

/// The mission is over, one way or the other: its hideouts are free again and what it placed goes away. **This crate answers.**
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Unreserve {
    pub by: String,
}

/// Put a thing of the mission into a hideout it has reserved. The player takes it with the use key, which gives
/// [`What::ThingTaken`]. The same key again moves it. **This crate answers.** It draws and stands there like all other loot.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct PlaceThing {
    pub by: String,
    pub hideout: String,
    /// The mission's own name for it.
    pub key: String,
    /// What the prompt calls it: "E  TAKE THE LEDGER".
    pub name: String,
    pub spot: Spot,
}

/// Where in a hideout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Spot {
    /// In the best guarded room, near the safe and the boss.
    #[default]
    Heart,
    /// The other prepared places, counted from the way in to the heart; a number too high takes the last one.
    Shelf(u8),
    /// Anywhere. It is moved to the nearest floor where somebody can stand.
    At(Vec3),
}

/// Raise the alarm there, or end it and send everybody back to their posts. **This crate answers.**
#[derive(Message, Clone, Debug, PartialEq)]
pub struct SetAlarm {
    pub hideout: String,
    pub on: bool,
}

/// The people there let the player come and go, as guests do: they see and hear nothing until it is off again. It ends by itself
/// with an alarm and when the player hurts one of them or takes what is theirs. In a reserved hideout [`Unreserve`] ends it too; one
/// that was given while nobody had reserved the place, as in a building of the player's own, holds again then. While it lasts the map
/// shows no enemy there. **This crate answers.**
#[derive(Message, Clone, Debug, PartialEq)]
pub struct SetTruce {
    pub hideout: String,
    pub on: bool,
}

// ---- for missions: news and what is where ------------------------------------------------------------------------------

/// Something happened at a hideout, reserved or not. Written by this crate in `Phase::React`.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct HideoutNews {
    pub hideout: String,
    /// The mission that has reserved it, or empty.
    pub by: String,
    pub what: What,
}

/// The people of a hideout are gone: they are put out of sight, the places they stood on are empty until the rules fill them again,
/// and the hideout reports [`What::Cleared`] by its own state, not by a message beside it. Used by the play (`hideout clear <id>`)
/// and by anything that clears a place without a fight. **This crate answers.**
#[derive(Message, Clone, Debug, PartialEq)]
pub struct ClearHideout {
    pub hideout: String,
}

/// A visit goes from `Entered` to `Left`. In between everything else comes at most once, but for `Looted` and `ThingTaken`, which
/// come once for each thing, and `GuardDown`.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The player knows the place from now on.
    Discovered,
    Entered,
    /// A guard is sure that the player is there. Before that they were only curious.
    Seen,
    /// Everybody there knows: they were called, or heard shots.
    Alarm,
    /// They gave up looking. `Seen` and `Alarm` may come again.
    Calm,
    /// Knocked out or dead.
    GuardDown {
        dead: bool,
        left: u32,
    },
    /// The last one is down.
    Cleared,
    /// `loot` is an id such as `safe`, `cash-1`, `crate-2`; `worth` in dollars.
    Looted {
        loot: String,
        worth: i64,
    },
    /// A thing from [`PlaceThing`].
    ThingTaken {
        key: String,
    },
    /// Out again, or dead or arrested there (`alive` is false then).
    Left {
        /// Nobody was ever sure to have seen the player, and there was no alarm.
        unseen: bool,
        cleared: bool,
        looted: bool,
        alive: bool,
    },
}

/// How all hideouts are doing. Written by this crate each frame; always the same places in the same order.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Hideouts(pub Vec<Hideout>);
impl Hideouts {
    pub fn find(&self, id: &str) -> Option<&Hideout> {
        self.0.iter().find(|h| h.id == id)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Hideout {
    pub id: &'static str,
    pub name: &'static str,
    /// The group's id and name.
    pub group: &'static str,
    pub group_name: &'static str,
    /// The middle, on the ground, and how far the place reaches from there.
    pub at: Vec3,
    pub radius: f32,
    /// The ways in, just outside: name (`gate`, `gap`, `roof`, `side door`, `water`) and place.
    pub ways_in: Vec<(&'static str, Vec3)>,
    /// Where [`Spot::Heart`] is.
    pub heart: Vec3,
    /// Other places in it that a story needs, by name, such as `cell` or `transmitter`: on the floor, free to stand on.
    pub marks: Vec<(&'static str, Vec3)>,
    pub mood: Mood,
    /// On their feet, and of how many.
    pub guards: u32,
    pub of: u32,
    /// The player knows it; it is on the map.
    pub known: bool,
    /// The player is inside.
    pub inside: bool,
    /// The day on which it fills up again after a robbery.
    pub back_on: Option<u32>,
    pub reserved_by: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mood {
    #[default]
    Calm,
    /// Somebody goes to look.
    Curious,
    /// They know somebody is there, not where.
    Searching,
    Alarmed,
}

// ---- for core and the others --------------------------------------------------------------------------------------------

/// Walls, fences, crates and roofs. **Core answers** exactly as it does for the economy's message of the same name: draw the boxes,
/// make the solid ones solid; the same key again replaces them, an empty list removes them. Sent once for each hideout when the
/// city is loaded, and again only for `hideouts/<id>/safe`, whose door opens, and `hideouts/<id>/loot`.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}

/// The picture on the wall of a corner, as one face: whose it is (`Some` of the group's index, or `None` for a wall painted over)
/// and its four corners in the world, bottom left first. `key` names it, as for [`Blocks`], and a new one replaces the old.
#[derive(Message, Clone, Debug)]
pub struct Mural {
    pub key: String,
    pub holder: Option<usize>,
    pub corners: [Vec3; 4],
}

/// The lamps of the hideouts that are lit now: where the bulb hangs and how far it lights the ground. **Core or sky** draws a
/// spot of light, as for a street lamp. Guards see better in them, so what is dark on the screen must be dark for them. Written by
/// this crate; it changes when a fuse box is switched off, and with day and night.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Lamps(pub Vec<Lamp>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: Vec3,
    pub reach: f32,
    /// `0xrrggbb`
    pub colour: u32,
}

/// How close the player is to being seen by the guards. Written by this crate. **Core** copies `notice` to the HUD's `Suspicion`
/// while `Wanted.stars` is 0 (the police write it otherwise), and the HUD fills its eye with it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Noticed {
    /// 0 hidden to 1 seen, of the guard who is closest to it.
    pub notice: f32,
    /// Where that guard is, for a mark at the edge of the picture.
    pub from: Option<Vec3>,
    pub mood: Mood,
    /// The player is inside a hideout or close to it; draw nothing otherwise.
    pub near: bool,
}

/// What a group wears. On every guard. **Figures** may dress them so; without it they look like other criminals.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uniform {
    /// `0xrrggbb`
    pub top: u32,
    pub legs: u32,
    /// A cap or beanie in this colour.
    pub hat: Option<u32>,
}

/// The klaxon of a place with an alarm: on an entity with a [`Body`](oc_contract::Body) that exists only while the alarm runs.
/// **Core** copies it to sound's component of the same name and shape, which hums until the entity goes.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Hum {
    pub sound: &'static str,
    pub volume: f32,
    pub pitch: f32,
}

/// Keep somebody who was put to sleep on the ground, for so many seconds from now. **Combat answers** by moving its `down_until`.
/// Without an answer this crate lays them down again itself with `Act::Limp`, with a twitch when combat lets them up.
#[derive(Message, Clone, Copy, Debug)]
pub struct Sleep {
    pub who: Entity,
    pub seconds: f32,
}

/// The player carries goods from a hideout (`what` is their name) or drags somebody (`somebody`). This crate slows the player's
/// `Walk` itself, between `Phase::Think` and `Phase::Move`. **Figures** may draw a box in the arms. On the player while it lasts.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carries {
    pub what: &'static str,
}

/// Somebody on the ground whom the player pulls along by the shoulders. **Figures** may stretch the arms. This crate moves the body.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dragged;

/// A message for the player's phone: somebody heard where a hideout is. **Missions** may put it into the phone's list; this crate
/// has already put the place on the map and shown the text as a notice.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Rumour {
    pub from: &'static str,
    pub text: String,
    pub hideout: &'static str,
}

/// The player found the key of a boat: lay one there, the player's own, for as long as nobody takes it. **Water answers.** `at` is
/// beside the quay; the height is up to the water.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct LayBoat {
    pub model: &'static str,
    pub at: Vec3,
    pub yaw: f32,
}

/// The player wears the colours of a gang: how much of them, 0 to 1. Its guards take them for one of their own from further off, as
/// long as nothing has made them look twice. **The wardrobe writes it**, by way of core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Disguise(pub Option<(&'static str, f32)>);

/// Clouds of smoke (middle, radius) nobody sees through. **Core writes it** from the army's grenades.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Smokes(pub Vec<(Vec3, f32)>);

// ---- the streets ------------------------------------------------------------------------------------------------------

/// The ground round each corner of the streets that the groups hold, for the map. Always the same corners in the same order. Written
/// by this crate when one changes hands. **Core** passes it on to the HUD.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Grounds(pub Vec<Ground>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub name: &'static str,
    /// The name of the group that holds it, or `nobody`.
    pub group: &'static str,
    pub at: Vec3,
    pub radius: f32,
    /// `0xrrggbb`
    pub colour: u32,
}

/// The work that the player does for a group. **Core** shows it as the goal while no mission has one, word for word: this crate knows
/// its own goal by its text. Without it the work is only a mark on the map.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Work(pub Option<Aim>);
#[derive(Clone, Debug, PartialEq)]
pub struct Aim {
    pub text: String,
    /// Seconds.
    pub left: f32,
    pub at: Vec3,
}

// ---- boxes in cars -----------------------------------------------------------------------------------------------------

/// A box of goods changes its place. Anyone writes it, **this crate answers** in `Phase::React`: it keeps all boxes that a buyer
/// takes.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum Haul {
    /// Out of the player's arms into this car.
    Into(Entity),
    /// The last one put into this car, into the player's empty arms.
    OutOf(Entity),
    /// A new one, in this car or in the player's arms. Without a car it stays away when the arms are full.
    New { car: Option<Entity>, name: String, worth: i64 },
    /// All that lie in one car, into another; without one they are gone.
    Over { from: Entity, to: Option<Entity> },
    /// What is in the player's arms goes to somebody else.
    Handed,
}

/// All boxes in the player's arms and in cars: name and worth. Written by this crate each frame.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Boxes {
    pub carried: Option<(String, i64)>,
    pub stowed: Vec<(Entity, String, i64)>,
}

/// What the use key does in the player's hands, in `Phase::Think`. Whoever offers a higher prompt before this keeps a carried box
/// from being put down by the same key.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hands;
