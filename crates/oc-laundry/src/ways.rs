//! Where a courier's car stops for each front, and the way on foot from there to the door. The table is generated from the city by
//! `cargo test -p opencity-bevy --lib write_the_fronts_table -- --ignored` (in `ways_table.rs`), and the game checks it against the city
//! with `the_fronts_table_fits_the_city`. A front with no way is not in the table, and is not offered to the player.

use crate::ways_table::TABLE;

/// One front's way: its id, where the car stops (x, z), the heading of the lane there, where the car starts when no hideout's road
/// reaches the stop (None when a car drives from a hideout), and the way on foot to its door.
#[derive(Clone, Copy, Debug)]
pub struct FrontWay {
    pub id: &'static str,
    pub stop: [f32; 2],
    pub heading: f32,
    pub spawn: Option<[f32; 2]>,
    pub path: &'static [[f32; 2]],
}

/// Every front that has a way.
pub fn all() -> impl Iterator<Item = FrontWay> {
    TABLE.iter().map(|&(id, stop, heading, spawn, path)| FrontWay { id, stop, heading, spawn, path })
}

/// The way of one front, if it has one.
pub fn way(id: &str) -> Option<FrontWay> {
    all().find(|f| f.id == id)
}
