//! The city's solids change while the game runs: posts that cars knock over, the garages and their shutters, signs.

use crate::{
    collide::{Kind, Obb, World},
    core::CORE,
    game::Game,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::{Cleared, Town};
use oc_vehicles::wants::ChangeSolids;
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

/// The street things that lie broken now, by their place in centimetres. Whoever draws them leaves them out.
#[derive(Resource, Default)]
pub struct Hidden(pub HashSet<IVec2>);
impl Hidden {
    /// How far the middle of a solid may be from the thing it stands for, in centimetres.
    const NEAR: i32 = 35;
    pub fn key(at: Vec2) -> IVec2 {
        (at * 100.0).round().as_ivec2()
    }
    /// Whether what stands here lies broken.
    pub fn has(&self, key: IVec2) -> bool {
        // The square of what lies between two ends of the city has no room in the number.
        let near = |d: IVec2| d.abs().max_element() < Self::NEAR && d.length_squared() < Self::NEAR * Self::NEAR;
        self.0.iter().any(|at| near(*at - key))
    }
}

/// The broken street lamps: their key and where the bulb was. The ground's baked light is taken away there.
#[derive(Resource, Default)]
pub struct Dark(pub Vec<(IVec2, Vec2)>);
impl Dark {
    /// The nearest four, as the shader takes them; an unused place is far outside the city.
    pub fn nearest(&self, eye: Vec2) -> [Vec4; 2] {
        let mut bulbs: Vec<Vec2> = self.0.iter().map(|l| l.1).collect();
        bulbs.sort_by(|a, b| a.distance_squared(eye).total_cmp(&b.distance_squared(eye)));
        bulbs.resize(4, Vec2::splat(1e5));
        [bulbs[0].extend(bulbs[1].x).extend(bulbs[1].y), bulbs[2].extend(bulbs[3].x).extend(bulbs[3].y)]
    }
}

/// Changes the solids in place. `Town` is not marked as changed: that means a new city.
pub fn edit(town: &mut ResMut<Town>, game: &mut Game, change: impl FnOnce(&mut World)) {
    // With one owner nothing is copied.
    game.solids = Arc::default();
    let town = town.bypass_change_detection();
    change(Arc::make_mut(&mut town.solids));
    game.solids = town.solids.clone();
}

/// What breaks and what stands again. It runs before anybody moves, so that a car does not stop at a lamp it just broke.
pub fn change(
    town: Option<ResMut<Town>>,
    game: Option<ResMut<Game>>,
    mut changes: MessageReader<ChangeSolids>,
    mut hidden: ResMut<Hidden>,
    mut dark: ResMut<Dark>,
    cleared: Option<Res<Cleared>>,
) {
    let (Some(mut town), Some(mut game)) = (town, game) else { return };
    // The grounds of built plots reach the game's places and its kerbs the same way as the solids.
    if let Some(c) = cleared.filter(|c| c.is_changed()) {
        game.held.clone_from(&c);
    }
    // A plot cleared in the town changes its solids without a change here: the game's copy follows the town's, which is the one
    // that was changed. Nothing is copied while the town stays as it was.
    if town.is_changed() {
        game.solids = town.solids.clone();
    }
    if changes.is_empty() {
        return;
    }
    let city = town.city.clone();
    edit(&mut town, &mut game, |world| {
        for c in changes.read() {
            match c {
                ChangeSolids::Hide { at, .. } => {
                    world.hide(*at);
                    let key = Hidden::key(*at);
                    if !hidden.0.insert(key) {
                        continue;
                    }
                    let lamp = city.tiles.iter().flat_map(|t| &t.lamps).find(|l| Hidden::key(Vec2::new(l.x, l.z)) == key);
                    if let Some(l) = lamp {
                        dark.0.push((key, Vec2::new(l.bulb[0], l.bulb[2])));
                    }
                }
                ChangeSolids::Show { at, .. } => {
                    world.show(*at);
                    let key = Hidden::key(*at);
                    hidden.0.remove(&key);
                    dark.0.retain(|l| l.0 != key);
                }
                ChangeSolids::Put { key, solid } => world.put(*key, *solid),
                ChangeSolids::Remove { key } => world.remove(*key),
            }
        }
    });
}

/// Keys of our own, far from those of the vehicles.
pub fn key(name: &str, i: usize) -> u64 {
    let mut h = DefaultHasher::new();
    (CORE, name, i).hash(&mut h);
    h.finish() | 1 << 63
}

/// A box somebody builds, solid or not.
#[derive(Clone, Copy)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB.
    pub colour: u32,
    pub solid: bool,
}

/// What the economy, the hideouts, the army, the public transport, the places for fun and the animal shelter want built.
#[derive(SystemParam)]
pub struct Asked<'w, 's> {
    economy: MessageReader<'w, 's, oc_economy::wants::Blocks>,
    hideouts: MessageReader<'w, 's, oc_hideouts::wants::Blocks>,
    army: MessageReader<'w, 's, oc_army::wants::Blocks>,
    transit: MessageReader<'w, 's, oc_transit::wants::Blocks>,
    encounters: MessageReader<'w, 's, oc_encounters::wants::Blocks>,
    animals: MessageReader<'w, 's, oc_animals::wants::Blocks>,
    leisure: MessageReader<'w, 's, oc_leisure::wants::Blocks>,
}
impl Asked<'_, '_> {
    /// Each key with its boxes, in the order they were asked for.
    pub fn read(&mut self) -> Vec<(String, Vec<Block>)> {
        let mut all = Vec::new();
        for b in self.economy.read() {
            let one =
                |b: &oc_economy::buildings::Block| Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
            all.push((b.key.clone(), b.blocks.iter().map(one).collect()));
        }
        for b in self.hideouts.read() {
            let one =
                |b: &oc_hideouts::build::Block| Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
            all.push((b.key.clone(), b.blocks.iter().map(one).collect()));
        }
        for b in self.army.read() {
            let one = |b: &oc_army::wants::Block| Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
            all.push((b.key.clone(), b.blocks.iter().map(one).collect()));
        }
        for b in self.transit.read() {
            let one = |b: &oc_transit::wants::Block| Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
            all.push((b.key.clone(), b.blocks.iter().map(one).collect()));
        }
        for b in self.encounters.read() {
            let one =
                |b: &oc_encounters::wants::Block| Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
            all.push((b.key.into(), b.blocks.iter().map(one).collect()));
        }
        for b in self.animals.read() {
            let one = |b: &oc_animals::wants::Block| Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
            all.push((b.key.clone(), b.blocks.iter().map(one).collect()));
        }
        for b in self.leisure.read() {
            let one = |b: &oc_leisure::build::Block| Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
            all.push((b.key.clone(), b.blocks.iter().map(one).collect()));
        }
        all
    }
}

/// Whether a key's boxes change during the game. The rest comes once and joins the city, where it costs nothing to look past.
/// The houses that the players build change at every stage and when they are pulled down, so they are always replaced.
fn changes(key: &str) -> bool {
    key.starts_with("build/") || ["/shutter/", "/leaf/", "/safe", "/loot"].iter().any(|part| key.contains(part))
}

/// Puts the boxes of a key in place of the ones it had: the old ones are taken out first, so an empty list clears the key.
fn replace(world: &mut World, standing: &mut HashMap<String, usize>, name: &str, boxes: Vec<Obb>) {
    for i in 0..standing.insert(name.to_string(), boxes.len()).unwrap_or(0) {
        world.remove(key(name, i));
    }
    for (i, solid) in boxes.into_iter().enumerate() {
        world.put(key(name, i), solid);
    }
}

/// The walls and shutters of the garages and the hideouts. They are drawn in `shapes`.
pub fn blocks(town: Option<ResMut<Town>>, game: Option<ResMut<Game>>, mut asked: Asked, mut standing: Local<HashMap<String, usize>>) {
    let (Some(mut town), Some(mut game)) = (town, game) else { return };
    let asked = asked.read();
    if asked.is_empty() {
        return;
    }
    edit(&mut town, &mut game, |world| {
        let mut walls = Vec::new();
        for (name, blocks) in asked {
            let solid = blocks.iter().filter(|b| b.solid);
            let boxes: Vec<Obb> = solid.map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Kind::Solid)).collect();
            if !changes(&name) {
                walls.extend(boxes);
                continue;
            }
            replace(world, &mut standing, &name, boxes);
        }
        if !walls.is_empty() {
            world.add(walls);
        }
    });
}

/// The posts of the signs, once they are planned. Cars park only after that, or some would stand in a post.
pub fn posts(
    town: Option<ResMut<Town>>,
    game: Option<ResMut<Game>>,
    posts: Res<oc_sky::wants::Posts>,
    mut park: ResMut<oc_economy::plugin::ParkCars>,
) {
    let (Some(mut town), Some(mut game)) = (town, game) else { return };
    if posts.is_changed() && !posts.0.is_empty() {
        edit(&mut town, &mut game, |world| world.add(posts.0.iter().copied()));
        park.0 = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A walk along the street meets a house's wall at each stage, and nothing once the house is pulled down: an old wall of a
    /// stage stays in the way for nobody.
    #[test]
    fn a_house_that_is_rebuilt_leaves_no_old_wall() {
        let wall = |x: f32| Obb::new(Vec3::new(x, 1.0, 0.0), Vec3::new(0.2, 2.0, 4.0), 0.0, 0.0, Kind::Solid);
        let walk = |world: &World| world.sweep(Vec3::new(-5.0, 1.0, 0.0), Vec3::X, 10.0, 0.26);
        let (mut world, mut standing) = (World::default(), HashMap::new());
        let name = "build/fuel-row";
        replace(&mut world, &mut standing, name, vec![wall(0.0)]);
        assert!(walk(&world) < 5.0, "the first stage stops the walk: {}", walk(&world));
        replace(&mut world, &mut standing, name, vec![wall(3.0)]);
        assert!((6.0..9.0).contains(&walk(&world)), "the second stage stops it farther on, and not at the first: {}", walk(&world));
        replace(&mut world, &mut standing, name, Vec::new());
        assert!(walk(&world) >= 9.99, "pulled down, the walk is free: {}", walk(&world));
        assert_eq!(world.extras().len(), 0, "no box is left behind");
    }

    /// A key that changes during the game is replaced, one that does not is only added to the city.
    #[test]
    fn houses_are_replaced_and_the_rest_added() {
        assert!(changes("build/fuel-row"));
        assert!(!changes("economy/house/fuel-row"));
    }

    /// The leaf of a front door is solid only while it is shut, so it must not join the walls for good.
    #[test]
    fn doors_and_shutters_can_be_opened() {
        for h in oc_economy::house::HOUSES.iter().filter(|h| h.built.is_some()) {
            assert!(super::changes(&format!("economy/leaf/{}", h.id)));
            assert!(!super::changes(&format!("economy/house/{}", h.id)));
        }
        assert!(super::changes("economy/shutter/wren"));
        assert!(super::changes("robbery/leaf/market"));
    }
}
