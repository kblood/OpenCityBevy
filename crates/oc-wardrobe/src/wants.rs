//! What this crate offers and needs that `oc-contract` does not have, and who is on the other side.

pub use crate::{
    closet::{Beard, Cloth, Cut, Ink, Shown},
    codes::{Livery, Marks},
    pieces::Sewn,
};
use bevy::prelude::*;

/// Opens a page, if no other menu is open. **This crate answers.** Core turns the economy's `Dress` into it.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// Everything there is to buy.
    Shop,
    /// Hair, beard and tattoos.
    Barber,
    /// What the player owns.
    Home,
    /// No page: the mask comes off.
    Unmask,
}

/// What the player wears now. **The figures** draw it, by way of core.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worn(pub Shown);
impl Default for Worn {
    fn default() -> Worn {
        Worn(crate::closet::Style::default().shown())
    }
}

/// While the page is open: the player with the chosen thing on. **Core** has the figures draw it and gives it to the HUD.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mirror(pub Option<Tried>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tried {
    pub shown: Shown,
    /// Head and shoulders only.
    pub near: bool,
}

/// What others make of it. **The police, the people, the shops and the hideouts** read it, by way of core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Impression {
    pub marks: Marks,
    /// The group the clothes belong to, and how well they fit, 0.7 to 1.
    pub guise: Option<(&'static str, f32)>,
}

/// The colours of the groups. **Core writes it** once, from the hideouts.
#[derive(Resource, Clone, Debug, Default)]
pub struct Liveries(pub Vec<Livery>);

/// The mission that runs and its goal, counted from 0; no name without one. **Core copies it** from the missions.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub mission: String,
    pub goal: usize,
}

/// On the player's own cars: weapons lie in their boot beside the clothes, and one page has both. **Core writes it.**
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Together;
/// The player asks for that page. **Combat** answers, by way of core; it sends [`Open::Home`] for the clothes.
#[derive(Message, Clone, Copy, Debug)]
pub struct AskBoot;

/// The police look for a car and know nobody's clothes. **Core copies it** from the police.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarOnly(pub bool);
