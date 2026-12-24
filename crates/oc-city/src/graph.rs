//! The export's lane graph and named places, for whoever drives or needs to find something.

use glam::{Vec2, Vec3};
use oc_platform::fs;
use serde::Deserialize;
use std::{collections::HashMap, path::Path};

/// One lane between two junctions, or a turn through a junction.
#[derive(Clone, Debug)]
pub struct Lane {
    /// Turns are already drawn as short straight pieces.
    pub path: Vec<Vec2>,
    /// Lanes that start where this one ends.
    pub next: Vec<usize>,
    /// Metres a second.
    pub limit: f32,
    pub turn: bool,
    pub u_turn: bool,
}

/// A named place, such as `hospital`, `shop-diner-1` or `atm-2`.
#[derive(Clone, Debug, Deserialize)]
pub struct Anchor {
    pub name: String,
    pub kind: String,
    pub position: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
}
impl Anchor {
    pub fn at(&self) -> Vec3 {
        self.position.into()
    }
}

#[derive(Deserialize)]
struct Point {
    x: f32,
    z: f32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LaneRow {
    kind: String,
    from: String,
    to: String,
    path: Vec<serde_json::Value>,
    speed_limit: f32,
    #[serde(default)]
    u_turn: bool,
}
#[derive(Deserialize)]
struct GraphFile {
    lanes: Vec<LaneRow>,
}
#[derive(Deserialize)]
struct AnchorFile {
    anchors: Vec<Anchor>,
}

fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Points come as `[x, z]` or as `{ x, z }`.
fn point(value: &serde_json::Value) -> Result<Vec2, String> {
    if let Ok([x, z]) = <[f32; 2]>::deserialize(value) {
        return Ok(Vec2::new(x, z));
    }
    Point::deserialize(value).map(|p| Vec2::new(p.x, p.z)).map_err(|e| format!("a lane's path: {e}"))
}

pub fn read_lanes(folder: &Path) -> Result<Vec<Lane>, String> {
    let file: GraphFile = json(&folder.join("graph.json"))?;
    let mut starts: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, lane) in file.lanes.iter().enumerate() {
        starts.entry(&lane.from).or_default().push(i);
    }
    file.lanes
        .iter()
        .map(|lane| {
            let mut path = lane.path.iter().map(point).collect::<Result<Vec<_>, _>>()?;
            let turn = lane.kind != "lane";
            if turn && path.len() == 3 {
                let [a, b, c] = [path[0], path[1], path[2]];
                path = (0..=6).map(|i| i as f32 / 6.0).map(|t| a.lerp(b, t).lerp(b.lerp(c, t), t)).collect();
            }
            let next = starts.get(lane.to.as_str()).cloned().unwrap_or_default();
            Ok(Lane { path, next, limit: lane.speed_limit, turn, u_turn: lane.u_turn })
        })
        .collect()
}

pub fn read_anchors(folder: &Path) -> Result<Vec<Anchor>, String> {
    Ok(json::<AnchorFile>(&folder.join("anchors.json"))?.anchors)
}
