//! Where the water and the airfield are: the few numbers of `oc-water` and `oc-air` that missions need to put things there.

use glam::Vec2;

/// Still water in the bay and in the lake. Streets are at 0.
pub const SEA: f32 = -2.0;
pub const POND: f32 = -0.25;
const QUAY: f32 = 612.0;
const EDGE: f32 = 659.0;
const MOLE: f32 = -150.0;
/// Boats turn round here.
const FAR: Vec2 = Vec2::new(1250.0, 1000.0);
const LAKE: (Vec2, Vec2) = (Vec2::new(-190.0, 600.0), Vec2::new(126.0, 31.0));
const PONTOONS: [f32; 3] = [55.0, 415.0, 235.0];

const BOATS: [&str; 9] = [
    "skerry_speedboat",
    "gannet_jetski",
    "reed_airboat",
    "harbour_rib",
    "cormorant_trawler",
    "tern_sloop",
    "heron_cruiser",
    "harbour_patrol",
    "otter_rowboat",
];
const AIRCRAFT: [&str; 7] =
    ["plover_plane", "drift_ultralight", "kestrel_heli", "courier_twin", "swift_stunt", "pelican_seaplane", "osprey_heli"];

pub fn is_boat(model: &str) -> bool {
    BOATS.contains(&model)
}
pub fn is_aircraft(model: &str) -> bool {
    AIRCRAFT.contains(&model)
}

fn ring(p: Vec2) -> f32 {
    ((p - LAKE.0) / LAKE.1).length()
}

/// The height of still water, where there is any.
pub fn still(p: Vec2) -> Option<f32> {
    match () {
        () if p.x > QUAY && (p.x > EDGE || p.y.abs() < QUAY) => Some(SEA),
        () if ring(p) < 1.0 => Some(POND),
        () => None,
    }
}

fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The ground under the water; 0 on land. Without the deep hollow far out, which no mission needs.
pub fn bottom(p: Vec2) -> f32 {
    if still(p) == Some(SEA) {
        let sand = (-0.05 * (p.x - QUAY)).min(-2.6 - 0.2 * (p.x - 664.0));
        let shelf = -6.5 - 0.0185 * (p.x - EDGE).max(0.0);
        let beach = if p.x <= EDGE { f32::from(p.y < MOLE) } else { 1.0 - smooth(MOLE, MOLE + 30.0, p.y) };
        shelf + (sand.max(shelf) - shelf) * beach
    } else {
        -3.75 * smooth(0.0, 0.8, 1.0 - ring(p))
    }
}

/// Whether a boat floats here with room to turn, clear of the pontoons, the mole and the map's edge.
pub fn floats(p: Vec2) -> bool {
    let pier = p.x < 665.0 && PONTOONS.iter().any(|z| (p.y - z).abs() < 6.0) || p.x < 710.0 && (p.y - MOLE).abs() < 9.0;
    still(p).is_some_and(|y| y - bottom(p) > 0.7) && !pier && p.x < FAR.x - 30.0 && p.y.abs() < FAR.y - 30.0
}

/// Where boats lie, at the pontoons, off the beach and at the lake's jetty. One gets into a boat there.
const BERTHS: [Vec2; 13] = [
    Vec2::new(628.6, 51.0),
    Vec2::new(643.4, 51.0),
    Vec2::new(626.4, 57.7),
    Vec2::new(633.6, 57.6),
    Vec2::new(639.4, 57.4),
    // Free, with room for one more jet ski.
    Vec2::new(645.4, 57.4),
    Vec2::new(627.6, 412.0),
    Vec2::new(627.4, 417.7),
    Vec2::new(637.6, 418.0),
    // The same here; between the two a boat the player bought may lie.
    Vec2::new(649.0, 412.6),
    Vec2::new(662.0, -300.0),
    Vec2::new(-187.6, 577.2),
    Vec2::new(-192.0, 577.2),
];
pub fn at_berth(p: Vec2) -> bool {
    BERTHS.iter().any(|b| b.distance(p) < 1.5)
}

/// The gangways and pontoons in the harbour, a step away from every edge. `oc-water` builds them; the city's export has no such floor.
pub fn on_pontoon(p: Vec2) -> bool {
    (612.0..651.6).contains(&p.x) && PONTOONS.iter().any(|z| (p.y - z).abs() < if p.x < 620.0 { 0.5 } else { 1.0 })
}

/// Inside the fence of the army's depot, which `oc-army` builds; the city's export has only open ground there. Its few walls are not
/// checked here.
pub fn in_depot(p: Vec2) -> bool {
    (36.0..124.0).contains(&p.x) && (546.0..638.0).contains(&p.y)
}

/// The paved ground of the airfield west of the city: runway, taxiways, apron, and the road and car park before the gate.
pub fn on_airfield(p: Vec2) -> bool {
    let within = |x0: f32, x1: f32, z0: f32, z1: f32| (x0..x1).contains(&p.x) && (z0..z1).contains(&p.y);
    let runway = within(-909.0, -891.0, -198.0, 198.0) || within(-872.0, -864.0, -178.0, 178.0);
    let apron = within(-862.0, -793.0, -40.0, 40.0);
    runway || apron || within(-793.0, -624.0, -4.0, 4.0) || within(-736.0, -708.0, -24.0, -5.0)
}
