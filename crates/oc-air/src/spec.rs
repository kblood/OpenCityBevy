//! The seven aircraft: what `assets/aircraft/<id>.json` says about each, except how it looks ([`crate::shape`]).

use glam::Vec3;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Heli,
    Plane,
    Seaplane,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Seat {
    pub at: Vec3,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub pose: String,
}

/// A box of the hull, in the aircraft's own frame.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Block {
    pub at: Vec3,
    pub half: Vec3,
}

/// Everything about a model except how it looks. The origin is on the ground (seaplane: the still water) under the centre of mass.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Width, height, length.
    pub size: Vec3,
    pub mass: f32,
    pub seats: Vec<Seat>,
    /// Where people stand to get in.
    pub board: Vec<Vec3>,
    pub solids: Vec<Block>,
    pub cruise: f32,
    pub top_speed: f32,
    /// None for helicopters.
    pub stall_speed: Option<f32>,
    /// Metres a second.
    pub climb: f32,
    /// Wheels, skids or float points that touch.
    pub gear: Vec<Vec3>,
    pub rotor_radius: Option<f32>,
}

pub const IDS: [&str; 7] =
    ["kestrel_heli", "osprey_heli", "plover_plane", "swift_stunt", "pelican_seaplane", "courier_twin", "drift_ultralight"];

impl Spec {
    pub fn read(json: &str) -> Result<Spec, String> {
        let spec: Spec = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let sound = spec.size.min_element() > 0.0
            && spec.gear.len() >= 3
            && !spec.seats.is_empty()
            && spec.top_speed > 1.0
            && spec.climb > 0.0
            && (spec.kind == Kind::Heli || spec.stall_speed.is_some_and(|s| s > 1.0 && s < spec.top_speed));
        if sound { Ok(spec) } else { Err(format!("{}: numbers missing or out of range", spec.id)) }
    }

    /// The numbers without reading a file: `facts.json` has the heads of all files in `assets/aircraft`, without the drawings.
    /// An unknown id flies like the light helicopter.
    pub fn built_in(id: &str) -> Spec {
        static ALL: LazyLock<Vec<Spec>> =
            LazyLock::new(|| serde_json::from_str(include_str!("facts.json")).expect("facts.json is checked by a test"));
        ALL.iter().find(|s| s.id == id).unwrap_or(&ALL[0]).clone()
    }

    pub fn is_heli(&self) -> bool {
        self.kind == Kind::Heli
    }
    pub fn stall(&self) -> f32 {
        self.stall_speed.unwrap_or(0.0)
    }
    /// Planes carry a parachute behind the seat; the helicopters do not.
    pub fn has_parachute(&self) -> bool {
        !self.is_heli()
    }
    /// The height of the centre of mass over the origin.
    pub fn heart(&self) -> f32 {
        self.size.y * 0.42
    }
    /// How far from the origin any part can reach, seen from above.
    pub fn reach(&self) -> f32 {
        (self.size.x.max(self.size.z) / 2.0).max(self.rotor_radius.unwrap_or(0.0)) + 0.5
    }
    /// Radii of gyration, squared, about the left, up and forward axes.
    pub(crate) fn gyration(&self) -> Vec3 {
        let (w, l) = ((self.size.x * 0.21).max(0.95), (self.size.z * 0.22).max(0.95));
        Vec3::new(l * l, (w * w + l * l) * 0.8, w * w)
    }
    /// The hull's corners, which meet walls and roofs. Boxes round wheels, skids and floats start higher here: the ground under
    /// them is the legs' business.
    pub(crate) fn corners(&self) -> impl Iterator<Item = Vec3> {
        let low = self.gear.iter().map(|g| g.y).fold(f32::MAX, f32::min) + 0.35;
        self.solids.iter().flat_map(move |b| {
            (0..8).map(move |i| {
                let sign = |bit: usize| if i & bit == 0 { 1.0 } else { -1.0 };
                let p = b.at + b.half * Vec3::new(sign(1), sign(2), sign(4));
                Vec3::new(p.x, p.y.max(low), p.z)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aircraft_are_whole_and_the_facts_are_those_of_the_files() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/aircraft");
        for id in IDS {
            let known = Spec::built_in(id);
            let file = Spec::read(&std::fs::read_to_string(folder.join(format!("{id}.json"))).unwrap()).unwrap();
            assert_eq!(format!("{known:?}"), format!("{file:?}"), "copy the file's head to facts.json again");
            assert_eq!(known.id, id);
            assert_eq!(known.is_heli(), known.rotor_radius.is_some(), "{id}");
            // The centre of mass must stand between the wheels, or it falls over.
            let z = known.gear.iter().map(|g| g.z);
            assert!(z.clone().fold(f32::MAX, f32::min) < 0.0 && z.fold(f32::MIN, f32::max) > 0.0, "{id}");
        }
    }
}
