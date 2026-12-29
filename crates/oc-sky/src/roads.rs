//! What the signs need from the export's road graph: junctions, links, speed limits, kerbs and street names.

use glam::Vec2;
use serde::Deserialize;
use std::{collections::HashMap, path::Path};

#[derive(Clone, Debug, Deserialize)]
pub struct Junction {
    pub id: String,
    pub x: f32,
    pub z: f32,
    /// `signal`, `stop` or `yield`.
    pub mode: String,
    #[serde(default)]
    pub turnaround: bool,
}
impl Junction {
    pub fn at(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub id: String,
    pub street: String,
    pub class: String,
    pub from: String,
    pub to: String,
    pub length: f32,
    /// From the junction's middle to the line where cars wait, at both ends.
    #[serde(default)]
    pub stand_start: f32,
    #[serde(default)]
    pub stand_end: f32,
    pub line: Vec<[f32; 2]>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lane {
    link: Option<String>,
    speed_limit: f32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sidewalk {
    link: String,
    kerb_offset: f32,
}
#[derive(Deserialize)]
struct Graph {
    intersections: Vec<Junction>,
    links: Vec<Link>,
    lanes: Vec<Lane>,
    sidewalks: Vec<Sidewalk>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Street {
    pub id: String,
    pub line: Vec<[f32; 2]>,
}
#[derive(Deserialize)]
struct Layout {
    streets: Vec<Street>,
}

#[derive(Clone, Debug, Default)]
pub struct Roads {
    pub junctions: Vec<Junction>,
    pub links: Vec<Link>,
    pub streets: Vec<Street>,
    /// Metres a second, by link.
    speed: HashMap<String, f32>,
    /// From the middle of the road to its kerb, by link. The export has each link twice: +metres on the left, -metres on the right.
    kerb: HashMap<String, f32>,
}

/// A road that comes into a junction.
#[derive(Clone, Copy, Debug)]
pub struct Arm<'a> {
    pub link: &'a Link,
    /// The way cars drive on it towards the junction.
    pub way: Vec2,
    pub stand: f32,
    pub kerb: f32,
}
impl Arm<'_> {
    /// Which of the four travels it is: to -x, +x, -z or +z.
    pub fn travel(&self) -> usize {
        travel(self.way)
    }
    /// Bigger roads have the right of way.
    pub fn rank(&self) -> u8 {
        match self.link.class.as_str() {
            "arterial" => 3,
            "downtown" | "collector" => 2,
            _ => 1,
        }
    }
}

pub fn travel(way: Vec2) -> usize {
    if way.x.abs() > way.y.abs() { (way.x > 0.0) as usize } else { 2 + (way.y > 0.0) as usize }
}
/// To the right of somebody who goes `way`.
pub fn right(way: Vec2) -> Vec2 {
    Vec2::new(-way.y, way.x)
}

fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = oc_platform::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))
}

impl Roads {
    pub fn read(folder: &Path) -> Result<Roads, String> {
        let graph: Graph = json(&folder.join("graph.json"))?;
        let layout: Layout = json(&folder.join("layout.json"))?;
        Ok(Roads {
            junctions: graph.intersections,
            links: graph.links,
            streets: layout.streets,
            speed: graph.lanes.into_iter().filter_map(|l| Some((l.link?, l.speed_limit))).collect(),
            kerb: graph.sidewalks.into_iter().map(|s| (s.link, s.kerb_offset.abs())).collect(),
        })
    }

    pub fn kerb(&self, link: &Link) -> f32 {
        self.kerb.get(&link.id).copied().unwrap_or(6.0)
    }
    /// In miles an hour, in fives as signs have it.
    pub fn mph(&self, link: &Link) -> u32 {
        let speed = self.speed.get(&link.id).copied().unwrap_or(11.2);
        ((speed * 2.236_936 / 5.0).round() * 5.0) as u32
    }

    pub fn arms(&self, junction: &Junction) -> Vec<Arm<'_>> {
        let mut arms = Vec::new();
        for link in &self.links {
            let (Some(a), Some(b)) = (link.line.first(), link.line.last()) else { continue };
            let along = (Vec2::from(*b) - Vec2::from(*a)).normalize_or_zero();
            let kerb = self.kerb(link);
            if link.to == junction.id {
                arms.push(Arm { link, way: along, stand: link.stand_end, kerb });
            }
            if link.from == junction.id {
                arms.push(Arm { link, way: -along, stand: link.stand_start, kerb });
            }
        }
        arms
    }

    /// The street whose middle line is nearest, within `reach`.
    pub fn street_at(&self, p: Vec2, reach: f32) -> Option<&'static str> {
        let far = |s: &Street| {
            let (a, b) = (Vec2::from(s.line[0]), Vec2::from(s.line[s.line.len() - 1]));
            let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance(a + (b - a) * t)
        };
        let near = self.streets.iter().filter(|s| !s.line.is_empty()).map(|s| (far(s), s)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        (near.0 < reach).then(|| street_name(&near.1.id))
    }
}

/// The export numbers its streets; these are their names.
pub fn street_name(id: &str) -> &'static str {
    let key = id.split('#').next().unwrap_or(id).trim_end_matches(".0");
    match key {
        "arterial.ew" => "CORAL GATE BLVD",
        "arterial.ns" => "MERIDIAN AVE",
        "downtown.u1" => "LEDGER HIGH ST",
        "downtown.u2" => "CUSTOMS ST",
        "downtown.u3" => "ANCHOR ST",
        "downtown.u4" => "HARBOR ST",
        "downtown.v1" => "WREN AVE",
        "downtown.v2" => "IBIS AVE",
        "downtown.v3" => "EGRET AVE",
        "downtown.v4" => "QUAY DR",
        "midrise.u1" => "ALDER ST",
        "midrise.u2" => "BRINDLE ST",
        "midrise.u3" => "CINDER ST",
        "midrise.u4" => "MALLOW ST",
        "midrise.u5" => "LAKE RD",
        "midrise.v0" => "PALM HOLLOW RD",
        "midrise.v1" => "SEAGRAPE AVE",
        "midrise.v2" => "LANTERN AVE",
        "corridor.u0" => "TARPON RD",
        "corridor.u1" => "GULFSTAR RD",
        "corridor.u2" => "COQUINA RD",
        "corridor.u3" => "PELICAN RD",
        "corridor.v0" => "DRIFTWOOD WAY",
        "corridor.v1" => "MARSH HEN WAY",
        "suburb.u0" => "OSPREY LN",
        "suburb.u1" => "HERON LN",
        "suburb.u2" => "SANDPIPER LN",
        "suburb.u3" => "SUNFISH LN",
        "suburb.u4" => "KEY LIME LN",
        "suburb.u5" => "MANGROVE LN",
        "suburb.v1" => "LOW TIDE DR",
        "suburb.v2" => "BREAKWATER DR",
        "lh.arterial.ew" => "LARKHAVEN BLVD",
        "lh.arterial.ns" => "HARROW AVE",
        "lh.downtown.u1" => "CHANDLER ST",
        "lh.downtown.u2" => "ROPEWALK ST",
        "lh.downtown.u3" => "SOUTH POINT ST",
        "lh.downtown.v1" => "GANNET AVE",
        "lh.downtown.v2" => "EASTLIGHT AVE",
        "lh.midrise.u1" => "SALTPAN ST",
        "lh.midrise.u2" => "COOPER ST",
        "lh.midrise.u3" => "NETMAKER ST",
        "lh.midrise.v0" => "SHORE RD",
        "lh.midrise.v1" => "BARREL AVE",
        "lh.corridor.u0" => "DUNLIN RD",
        "lh.corridor.u1" => "CURLEW RD",
        "lh.corridor.v0" => "BEACHGRASS WAY",
        "lh.suburb.u0" => "WHIMBREL LN",
        "lh.suburb.u1" => "PLOVER LN",
        "lh.suburb.u2" => "SKYLARK LN",
        "lh.suburb.u3" => "TEAL LN",
        "lh.suburb.v1" => "ORCHARD DR",
        _ => "SERVICE RD",
    }
}
