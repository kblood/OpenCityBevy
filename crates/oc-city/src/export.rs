//! Reads `opencity.city-export.v1`, the city written by OpenCity's `tools/city-export.mjs`.
//!
//! The export's frame is ours: right-handed, y up, metres, `yaw = atan2(x, z)`, so nothing is converted.

use oc_platform::{fs, thread};
use serde::Deserialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub const SCHEMA: &str = "opencity.city-export.v1";
pub const CURB: f32 = 0.16;

pub const SOLID: u8 = 1;
pub const HIDDEN: u8 = 2;

/// Median slabs; the other kinds are block interiors and pavements.
pub const SLAB_MEDIAN: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
    /// Road class index, or slab kind.
    pub kind: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Flat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    pub colour: u32,
    /// 0 paint, 1 verge, pit or parking lot, 2 apron.
    pub kind: u8,
}

/// A box by its centre and full size, turned by `Ry(yaw) * Rx(pitch)`.
#[derive(Clone, Copy, Debug)]
pub struct BoxRow {
    pub centre: [f32; 3],
    pub size: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub colour: u32,
    pub flags: u8,
    /// Index into the tile's facades, or -1.
    pub facade: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub x: f32,
    pub z: f32,
    pub scale: f32,
    pub yaw: f32,
    pub species: u8,
    pub crown: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Facade {
    pub layer: String,
    #[serde(default)]
    pub roof: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Prop {
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Lamp {
    pub x: f32,
    pub z: f32,
    pub bulb: [f32; 3],
}

#[derive(Clone, Debug, Deserialize)]
pub struct SignalPole {
    pub x: f32,
    pub z: f32,
    pub dx: f32,
    pub dz: f32,
    pub intersection: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Section {
    offset: usize,
    count: usize,
    stride: usize,
    fields: Vec<String>,
}

#[derive(Deserialize)]
struct Binary {
    file: String,
    bytes: usize,
    sections: HashMap<String, Section>,
}

#[derive(Deserialize)]
struct TileJson {
    schema: String,
    key: String,
    bounds: Bounds,
    binary: Binary,
    strings: Vec<Facade>,
    #[serde(default)]
    sites: Vec<SiteJson>,
    #[serde(default)]
    props: Vec<Prop>,
    #[serde(default)]
    lamps: Vec<Lamp>,
    #[serde(default, rename = "signalPoles")]
    signal_poles: Vec<SignalPole>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bounds {
    pub min_x: f32,
    pub min_z: f32,
    pub max_x: f32,
    pub max_z: f32,
}

/// A site of the tile's JSON: only what the houses below need.
#[derive(Deserialize)]
struct SiteJson {
    archetype: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    lot: Option<LotJson>,
    #[serde(default)]
    plan: Option<PlanJson>,
}

/// A site's lot: its centre on the ground and its yaw (0 or pi for every home).
#[derive(Deserialize)]
struct LotJson {
    x: f32,
    z: f32,
    yaw: f32,
}

/// A site's plan: the entrance of the building, in the lot's frame (x across, z along the yaw).
#[derive(Deserialize)]
struct PlanJson {
    #[serde(default)]
    entrance: Option<[f32; 2]>,
}

/// A home whose site gives its entrance: where the drawn front door is, on the ground, and the way out of it (unit, on the axis of the
/// building's front). The city's own data, not a guess from the boxes.
#[derive(Clone, Debug)]
pub struct Known {
    pub archetype: String,
    /// The site's name, where the export has one, and the tile it is in.
    pub name: String,
    pub tile: String,
    /// The lot's centre, to match the home's place by.
    pub lot: [f32; 2],
    pub at: [f32; 2],
    pub out: [f32; 2],
}

/// The homes of the tile whose site gives an entrance.
fn known_entrances(sites: &[SiteJson], tile: &str) -> Vec<Known> {
    let mut out = Vec::new();
    for s in sites {
        let (Some(lot), Some(e)) = (&s.lot, s.plan.as_ref().and_then(|p| p.entrance)) else { continue };
        if !matches!(s.archetype.as_str(), "house-real" | "apartment-real") {
            continue;
        }
        // Yaw is 0 or pi for every home: the lot's frame is the world's, with x and z flipped at pi.
        let c = lot.yaw.cos();
        let (lx, lz) = (e[0], e[1]);
        let local_out = if lz.abs() >= lx.abs() { [0.0, lz.signum()] } else { [lx.signum(), 0.0] };
        out.push(Known {
            archetype: s.archetype.clone(),
            name: s.name.clone().unwrap_or_default(),
            tile: tile.to_string(),
            lot: [lot.x, lot.z],
            at: [lot.x + lx * c, lot.z + lz * c],
            out: [local_out[0] * c, local_out[1] * c],
        });
    }
    out
}

/// Boxes per building in the tile's binary, by archetype: the walls and roof of a house are 48 boxes, of an apartment block 610.
const HOUSE_BOXES: usize = 48;
const APARTMENT_BOXES: usize = 610;

/// A building that the tile names but gives no lot. The game draws it from its boxes, which is where its place is:
/// its centre and its size in metres (the extent of its boxes, axis by axis).
#[derive(Clone, Debug)]
pub struct House {
    pub archetype: String,
    pub name: String,
    pub centre: [f32; 2],
    pub size: [f32; 2],
    /// The facade group of its boxes: no two houses share one.
    pub facade: i32,
    /// How many boxes draw it.
    pub boxes: usize,
}

/// The sites without a lot, in order, paired with the facade groups of the same number of boxes, in facade order. The export has
/// no other link between a site and its boxes; in every tile that has such sites the counts agree.
fn houses_without_lot(sites: &[SiteJson], boxes: &[BoxRow]) -> Vec<House> {
    let mut groups: std::collections::BTreeMap<i32, Vec<&BoxRow>> = std::collections::BTreeMap::new();
    for b in boxes.iter().filter(|b| b.facade >= 0) {
        groups.entry(b.facade).or_default().push(b);
    }
    let mut out = Vec::new();
    for (archetype, count) in [("house-real", HOUSE_BOXES), ("apartment-real", APARTMENT_BOXES)] {
        let named = sites.iter().filter(|s| s.archetype == archetype && s.lot.is_none());
        let shapes = groups.iter().filter(|(_, g)| g.len() == count);
        for (site, (&facade, group)) in named.zip(shapes) {
            let n = group.len() as f32;
            let (x, z) = (group.iter().map(|b| b.centre[0]).sum::<f32>() / n, group.iter().map(|b| b.centre[2]).sum::<f32>() / n);
            let low = |f: &dyn Fn(&BoxRow) -> f32| group.iter().map(|b| f(b)).fold(f32::INFINITY, f32::min);
            let high = |f: &dyn Fn(&BoxRow) -> f32| group.iter().map(|b| f(b)).fold(f32::NEG_INFINITY, f32::max);
            let size = [
                high(&|b| b.centre[0] + b.size[0] / 2.0) - low(&|b| b.centre[0] - b.size[0] / 2.0),
                high(&|b| b.centre[2] + b.size[2] / 2.0) - low(&|b| b.centre[2] - b.size[2] / 2.0),
            ];
            out.push(House {
                archetype: archetype.to_string(),
                name: site.name.clone().unwrap_or_else(|| archetype.to_string()),
                centre: [x, z],
                size,
                facade,
                boxes: group.len(),
            });
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Tile {
    pub key: String,
    pub bounds: Bounds,
    pub roads: Vec<Rect>,
    pub slabs: Vec<Rect>,
    pub flats: Vec<Flat>,
    pub boxes: Vec<BoxRow>,
    pub trees: Vec<Tree>,
    pub facades: Vec<Facade>,
    pub sites: usize,
    /// The buildings the tile names with no lot, where the game draws them.
    pub houses: Vec<House>,
    /// The homes whose site gives a drawn entrance (see [`Known`]).
    pub known: Vec<Known>,
    pub props: Vec<Prop>,
    pub lamps: Vec<Lamp>,
    pub signal_poles: Vec<SignalPole>,
}

/// One straight run of kerbside parking.
#[derive(Clone, Debug, Deserialize)]
pub struct Parking {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub length: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub tiles: usize,
    pub roads: usize,
    pub slabs: usize,
    pub flats: usize,
    pub boxes: usize,
    pub trees: usize,
    pub sites: usize,
    pub props: usize,
    pub lamps: usize,
    pub signal_poles: usize,
}

#[derive(Clone, Debug, Default)]
pub struct City {
    pub tiles: Vec<Tile>,
    pub parking: Vec<Parking>,
    pub spawn: [f32; 3],
    pub spawn_yaw: f32,
}

#[derive(Deserialize)]
struct Layout {
    schema: String,
    tiles: Vec<TileRef>,
    /// Larkhaven's export has no player spawn: its town reads with the spawn at the origin.
    #[serde(default)]
    spawns: Spawns,
}
#[derive(Deserialize)]
struct TileRef {
    key: String,
}
#[derive(Default, Deserialize)]
struct Spawns {
    #[serde(default)]
    player: Spawn,
}
#[derive(Default, Deserialize)]
struct Spawn {
    position: [f32; 3],
    yaw: f32,
}
#[derive(Deserialize)]
struct Graph {
    parking: Vec<Parking>,
}

fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Decodes one table of little-endian f64 rows after checking its columns are the ones this reader knows.
fn rows<T>(tile: &str, binary: &Binary, data: &[u8], name: &str, fields: &[&str], make: impl Fn(&[f64]) -> T) -> Result<Vec<T>, String> {
    let section = binary.sections.get(name).ok_or(format!("{tile}: no section {name}"))?;
    if section.fields != fields || section.stride != fields.len() * 8 {
        return Err(format!("{tile}: {name} has columns {:?}, expected {fields:?}", section.fields));
    }
    let bytes = data
        .get(section.offset..section.offset + section.count * section.stride)
        .ok_or(format!("{tile}: {name} runs past the end of the file"))?;
    let mut row = vec![0f64; fields.len()];
    Ok(bytes
        .chunks_exact(section.stride)
        .map(|chunk| {
            for (value, raw) in row.iter_mut().zip(chunk.chunks_exact(8)) {
                *value = f64::from_le_bytes(raw.try_into().unwrap());
            }
            make(&row)
        })
        .collect())
}

fn rect(r: &[f64]) -> Rect {
    Rect { x0: r[0].min(r[2]) as f32, z0: r[1].min(r[3]) as f32, x1: r[0].max(r[2]) as f32, z1: r[1].max(r[3]) as f32, kind: r[4] as u8 }
}

fn read_tile(dir: &Path, key: &str) -> Result<Tile, String> {
    let tile: TileJson = json(&dir.join(format!("tiles/{key}.json")))?;
    if tile.schema != SCHEMA || tile.key != key {
        return Err(format!("tile {key}: wrong schema or key"));
    }
    let path = dir.join("tiles").join(&tile.binary.file);
    let data = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if data.len() != tile.binary.bytes {
        return Err(format!("tile {key}: {} bytes, expected {}", data.len(), tile.binary.bytes));
    }
    let b = &tile.binary;
    let boxes =
        rows(key, b, &data, "boxes", &["x", "y", "z", "width", "height", "depth", "yaw", "pitch", "colour", "flags", "facade"], |r| {
            BoxRow {
                centre: [r[0] as f32, r[1] as f32, r[2] as f32],
                size: [r[3] as f32, r[4] as f32, r[5] as f32],
                yaw: r[6] as f32,
                pitch: r[7] as f32,
                colour: r[8].max(0.0) as u32,
                flags: r[9] as u8,
                facade: r[10] as i32,
            }
        })?;
    let houses = houses_without_lot(&tile.sites, &boxes);
    Ok(Tile {
        roads: rows(key, b, &data, "roads", &["x0", "z0", "x1", "z1", "class", "street"], rect)?,
        slabs: rows(key, b, &data, "slabs", &["x0", "z0", "x1", "z1", "kind", "block"], rect)?,
        flats: rows(key, b, &data, "flats", &["x", "y", "z", "width", "depth", "colour", "kind"], |r| Flat {
            x: r[0] as f32,
            y: r[1] as f32,
            z: r[2] as f32,
            width: r[3] as f32,
            depth: r[4] as f32,
            colour: r[5].max(0.0) as u32,
            kind: r[6] as u8,
        })?,
        boxes,
        houses,
        known: known_entrances(&tile.sites, &tile.key),
        trees: rows(key, b, &data, "trees", &["x", "z", "s", "yaw", "species", "crown"], |r| Tree {
            x: r[0] as f32,
            z: r[1] as f32,
            scale: r[2] as f32,
            yaw: r[3] as f32,
            species: r[4] as u8,
            crown: r[5] as u32,
        })?,
        key: tile.key,
        bounds: tile.bounds,
        facades: tile.strings,
        sites: tile.sites.len(),
        props: tile.props,
        lamps: tile.lamps,
        signal_poles: tile.signal_poles,
    })
}

/// Where the tests find the city, which is not in the repository: `OC_CITY`, or else both towns in `assets/city`, or else the first
/// one in `assets/imported/city-export`.
pub fn folder() -> PathBuf {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let both = assets.join("city");
    let here = || if both.join("graph.json").is_file() { both } else { assets.join("imported/city-export") };
    std::env::var_os("OC_CITY").map_or_else(here, PathBuf::from)
}

impl City {
    /// The export, with [`crate::fill`] on the ground it leaves bare.
    pub fn read(dir: &Path) -> Result<City, String> {
        let mut city = City::read_bare(dir)?;
        crate::fill::fill(&mut city);
        Ok(city)
    }

    /// Only what the export holds.
    pub fn read_bare(dir: &Path) -> Result<City, String> {
        let layout: Layout = json(&dir.join("layout.json"))?;
        if layout.schema != SCHEMA {
            return Err(format!("{}: schema {}, expected {SCHEMA}", dir.display(), layout.schema));
        }
        let graph: Graph = json(&dir.join("graph.json"))?;
        // Files are independent, so a few threads share them.
        let keys: Vec<&str> = layout.tiles.iter().map(|t| t.key.as_str()).collect();
        let tiles = thread::scope(|scope| {
            let workers: Vec<_> = keys
                .chunks(keys.len().div_ceil(6).max(1))
                .map(|part| scope.spawn(move || part.iter().map(|key| read_tile(dir, key)).collect::<Vec<_>>()))
                .collect();
            workers.into_iter().flat_map(|w| w.join().expect("a tile reader panicked")).collect::<Result<Vec<_>, _>>()
        })?;
        Ok(City { tiles, parking: graph.parking, spawn: layout.spawns.player.position, spawn_yaw: layout.spawns.player.yaw })
    }

    pub fn counts(&self) -> Counts {
        let sum = |f: fn(&Tile) -> usize| self.tiles.iter().map(f).sum();
        Counts {
            tiles: self.tiles.len(),
            roads: sum(|t| t.roads.len()),
            slabs: sum(|t| t.slabs.len()),
            flats: sum(|t| t.flats.len()),
            boxes: sum(|t| t.boxes.len()),
            trees: sum(|t| t.trees.len()),
            sites: sum(|t| t.sites),
            props: sum(|t| t.props.len()),
            lamps: sum(|t| t.lamps.len()),
            signal_poles: sum(|t| t.signal_poles.len()),
        }
    }
}

#[cfg(test)]
mod known_tests {
    use super::*;

    /// Every home site of the export gives its drawn entrance: 232 houses and 92 flats, 324 in all, each with a unit way out. Fails when
    /// the city is not there (it is not in the repository's tests without assets), instead of passing with nothing to check.
    #[test]
    fn every_home_site_gives_its_drawn_entrance() {
        let dir = folder();
        assert!(dir.join("graph.json").is_file(), "the city is missing at {dir:?}: the entrance test has nothing to read");
        let city = City::read_bare(&dir).expect("the city reads");
        let known: Vec<&Known> = city.tiles.iter().flat_map(|t| &t.known).collect();
        assert_eq!(known.len(), 324, "homes with a known entrance");
        for k in &known {
            assert!((k.out[0].hypot(k.out[1]) - 1.0).abs() < 1e-4, "not a unit way out: {k:?}");
        }
    }
}
