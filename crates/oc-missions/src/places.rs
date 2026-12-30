//! Named places for the mission files: `assets/missions/places.json`, a name and where it is, `{"at": [x, z]}` and optionally `"yaw"`.
//! A mission may write a name wherever it writes a position; [`resolve`](crate::mission::Mission::parse_with) turns the name into the
//! point when the mission is read. Names that are not here are anchors of the city export, or hideouts, as before.

use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// The file in the folder of the missions. It is not a mission itself.
pub const FILE: &str = "places.json";

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// x and z, in metres.
    pub at: [f32; 2],
    /// Facing, for a person or car that is placed here without a yaw of its own.
    #[serde(default)]
    pub yaw: Option<f32>,
}

/// The named places of the missions, by name.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(transparent)]
pub struct Places(pub BTreeMap<String, Entry>);

impl Places {
    /// The places of a file. Names are short words with dashes: a slash is for hideouts and for the tags of choices.
    pub fn parse(text: &str) -> Result<Places, String> {
        let places: Places = serde_json::from_str(text).map_err(|e| format!("{FILE}: {e}"))?;
        if let Some(name) = places.0.keys().find(|n| n.is_empty() || n.contains('/') || n.contains(' ')) {
            return Err(format!("{FILE}: \"{name}\" is not a name of a place"));
        }
        Ok(places)
    }

    /// The places of a folder. Nothing when there is no such file, which is also how the web build sees it.
    pub fn read(folder: &Path) -> Result<Places, String> {
        match oc_platform::fs::read_to_string(folder.join(FILE)) {
            Ok(text) => Places::parse(&text),
            Err(_) => Ok(Places::default()),
        }
    }

    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.0.get(name)
    }

    /// Every name, in order.
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }
}

/// The names of the anchors of the city export, when the export is there: a mission may name any of them. `missions` is the folder
/// of the missions; the city lies beside it, where the game itself finds it.
pub fn city_anchors(missions: &Path) -> Option<BTreeSet<String>> {
    #[derive(Deserialize)]
    struct Export {
        anchors: Vec<Named>,
    }
    #[derive(Deserialize)]
    struct Named {
        name: String,
    }
    let read = |city: &str| oc_platform::fs::read_to_string(missions.join("..").join(city).join("anchors.json")).ok();
    let text = ["city", "imported/city-export"].into_iter().find_map(read)?;
    let export: Export = serde_json::from_str(&text).ok()?;
    Some(export.anchors.into_iter().map(|a| a.name).collect())
}
