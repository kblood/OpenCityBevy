//! The seven aircraft: read from `assets/aircraft/<id>.json`, or from the numbers here while a file is missing.

use glam::Vec3;
use serde::Deserialize;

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

    /// The numbers known without a file. An unknown id flies like the light helicopter.
    pub fn built_in(id: &str) -> Spec {
        let v = Vec3::new;
        let tricycle = |nose: f32, side: f32, back: f32| vec![v(0.0, 0.0, nose), v(side, 0.0, back), v(-side, 0.0, back)];
        let four =
            |side: f32, front: f32, back: f32, y: f32| vec![v(side, y, front), v(-side, y, front), v(side, y, back), v(-side, y, back)];
        let (name, kind, size, mass, speeds, climb, gear, rotor, seats) = match id {
            "osprey_heli" => ("Osprey", Kind::Heli, v(2.6, 3.9, 13.0), 3400.0, [36.0, 48.0, 0.0], 7.0, four(1.2, 1.9, -1.7, 0.0), 5.6, 4),
            "plover_plane" => ("Plover", Kind::Plane, v(10.5, 2.7, 8.0), 1000.0, [30.0, 40.0, 15.0], 5.0, tricycle(1.7, 1.2, -0.5), 0.0, 4),
            "swift_stunt" => ("Swift", Kind::Plane, v(7.6, 2.1, 6.2), 700.0, [38.0, 52.0, 17.0], 9.0, tricycle(-3.0, 1.0, 0.7), 0.0, 1),
            "pelican_seaplane" => {
                ("Pelican", Kind::Seaplane, v(11.5, 3.6, 8.8), 1400.0, [30.0, 39.0, 15.0], 4.5, four(1.35, 2.3, -2.1, -0.35), 0.0, 4)
            }
            "courier_twin" => {
                ("Courier", Kind::Plane, v(15.0, 4.2, 12.0), 4200.0, [40.0, 52.0, 19.0], 5.5, tricycle(3.8, 1.9, -0.8), 0.0, 4)
            }
            "drift_ultralight" => ("Drift", Kind::Plane, v(9.6, 2.6, 5.6), 260.0, [17.0, 24.0, 9.0], 3.0, tricycle(1.3, 0.8, -0.4), 0.0, 2),
            _ => ("Kestrel", Kind::Heli, v(2.0, 2.8, 9.4), 1100.0, [32.0, 43.0, 0.0], 6.0, four(0.95, 1.3, -1.1, 0.0), 4.2, 4),
        };
        let half = size / 2.0;
        let cabin = if kind == Kind::Heli { half.x * 0.8 } else { 0.6 };
        let seat = |i: usize| Seat {
            at: v(if i.is_multiple_of(2) { 0.38 } else { -0.38 }, size.y * 0.38, if i < 2 { 0.6 } else { -0.4 }),
            yaw: 0.0,
            pose: "sit".into(),
        };
        let mut solids = vec![
            Block { at: v(0.0, size.y * 0.42, half.z * 0.35), half: v(cabin, size.y * 0.28, half.z * 0.6) },
            Block { at: v(0.0, size.y * 0.52, -half.z * 0.6), half: v(0.25, 0.3, half.z * 0.38) },
        ];
        if kind != Kind::Heli {
            let wing = if id == "swift_stunt" { 0.35 } else { 0.85 };
            solids.push(Block { at: v(0.0, size.y * wing, 0.1), half: v(half.x, 0.12, half.z * 0.18) });
        }
        let beside = cabin + if kind == Kind::Seaplane { 1.6 } else { 0.7 };
        Spec {
            id: if IDS.contains(&id) { id } else { IDS[0] }.into(),
            name: name.into(),
            kind,
            size,
            mass,
            seats: (0..seats).map(seat).collect(),
            board: vec![v(beside, 0.0, 0.5), v(-beside, 0.0, 0.5)],
            solids,
            cruise: speeds[0],
            top_speed: speeds[1],
            stall_speed: (kind != Kind::Heli).then_some(speeds[2]),
            climb,
            gear,
            rotor_radius: (rotor > 0.0).then_some(rotor),
        }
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
    /// The hull's corners, which meet walls and roofs.
    pub(crate) fn corners(&self) -> impl Iterator<Item = Vec3> {
        self.solids.iter().flat_map(|b| {
            (0..8).map(move |i| {
                let sign = |bit: usize| if i & bit == 0 { 1.0 } else { -1.0 };
                b.at + b.half * Vec3::new(sign(1), sign(2), sign(4))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aircraft_are_whole_with_and_without_files() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/aircraft");
        for id in IDS {
            let known = Spec::built_in(id);
            assert_eq!(known.id, id);
            let file = std::fs::read_to_string(folder.join(format!("{id}.json"))).map(|j| Spec::read(&j).unwrap());
            for s in [Some(known), file.ok()].into_iter().flatten() {
                assert!(s.gear.len() >= 3 && !s.seats.is_empty() && !s.board.is_empty(), "{id}");
                assert_eq!(s.is_heli(), s.rotor_radius.is_some(), "{id}");
                // The centre of mass must stand between the wheels, or it falls over.
                let z = s.gear.iter().map(|g| g.z);
                assert!(z.clone().fold(f32::MAX, f32::min) < 0.0 && z.fold(f32::MIN, f32::max) > 0.0, "{id}");
            }
        }
    }
}
