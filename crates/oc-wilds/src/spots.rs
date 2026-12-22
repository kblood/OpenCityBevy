//! Places out here that other systems can use: somewhere to sleep, somewhere to hide things, a hideout. They stand in
//! `assets/wilds/spots.json`.

use glam::Vec3;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A bed under a roof that belongs to nobody.
    Sleep,
    /// Where something small can lie: one stands at `at` to pick it up.
    Hidden,
    /// A place for people who do not want visitors.
    Hideout,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub id: String,
    pub kind: Kind,
    /// Where one stands, with the feet on the ground or on boards.
    pub at: [f32; 3],
    /// Where one looks.
    pub yaw: f32,
    pub name: String,
    /// How to get there.
    pub note: String,
}
impl Spot {
    pub fn place(&self) -> Vec3 {
        Vec3::from_array(self.at)
    }
}

pub static SPOTS: LazyLock<Vec<Spot>> =
    LazyLock::new(|| read(include_str!("../../../assets/wilds/spots.json")).expect("assets/wilds/spots.json"));

pub fn read(text: &str) -> Result<Vec<Spot>, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

pub fn of(kind: Kind) -> impl Iterator<Item = &'static Spot> {
    SPOTS.iter().filter(move |s| s.kind == kind)
}
