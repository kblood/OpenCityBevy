//! What this system needs from others, and what it offers them. The game's joins fill and read it.

use crate::{life::Bulk, reef::Reef, tasks::Steer};
use bevy::prelude::*;
use std::sync::Arc;

/// The moving surface of the water, written by the game each frame. Without it the water is flat.
#[derive(Resource, Clone, Default)]
pub struct Swell(pub Option<Arc<dyn Fn(Vec2) -> f32 + Send + Sync>>);

/// Whether the player swims, written by the game.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InWater(pub bool);

/// Where birds go into the water now, written by the game: fish are driven up there.
#[derive(Resource, Clone, Debug, Default)]
pub struct Feeding(pub Vec<Vec3>);

/// The big animals and the buoy near the player: the game keeps swimmers and boats out of them.
#[derive(Resource, Clone, Debug, Default)]
pub struct Bulks(pub Vec<Bulk>);

/// The rocks of the reef, there as soon as the city is.
#[derive(Resource, Clone, Default)]
pub struct Stones(pub Arc<Reef>);

/// On the whale boat while its skipper sails it. The game passes it on to whoever steers boats.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Heading(pub Steer);

/// Our two meshes, what moves and the reef. The game gives them its material.
#[derive(Component, Clone, Copy, Debug)]
pub struct SeaMesh;
