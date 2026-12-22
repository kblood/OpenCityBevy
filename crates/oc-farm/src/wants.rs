//! What the farm offers to the rest of the game, and what core does with it.

use crate::farm::Aim;
use bevy::prelude::*;
use oc_city::collide::Obb;

/// What is solid of the animals and the gates now, by number. **Core** puts it among the city's solids. The buildings, fences and
/// trees are in [`crate::solids::solids`] and stay.
#[derive(Resource, Clone, Default)]
pub struct Bulk(pub Vec<(u32, Obb)>);

/// The one mesh with all that moves here. **Core** gives it the game's material.
#[derive(Component, Clone, Copy, Debug)]
pub struct FarmMesh;

/// The goal of the farm's work, if there is any. **Core** shows it where missions show theirs, while they have none.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct FarmGoal(pub Option<Aim>);

/// A line for the radio news. **Core** passes it on.
#[derive(Message, Clone, Debug)]
pub struct RadioLine(pub &'static str);
