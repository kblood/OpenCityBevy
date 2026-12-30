//! The plots against the real city, with what `fill` puts on the ground at run time. The export is not in the repository: `OC_CITY`,
//! or else `assets/city`. Without it these tests say so and pass, as the tests of `oc-interiors` do.

use crate::plots::*;
use glam::Vec2;
use oc_city::{
    collide::World,
    export::{City, Rect},
    fill, graph,
};
use std::{collections::HashSet, path::PathBuf, sync::OnceLock};

const LOW: f32 = 0.2;
const HIGH: f32 = 3.0;

struct Data {
    /// The city as it stands before `fill` (the export alone), and the same with `fill`, as the game has it at run time.
    bare: City,
    filled: City,
    bare_world: World,
    world: World,
    /// The centre of each solid box of the export, to tell the boxes of `fill` from them.
    bare_centres: HashSet<[u32; 3]>,
    /// The road centrelines, as points in order.
    lanes: Vec<Vec<Vec2>>,
}

fn data() -> Option<&'static Data> {
    static DATA: OnceLock<Option<Data>> = OnceLock::new();
    DATA.get_or_init(|| {
        let folder: PathBuf = oc_city::export::folder();
        if !folder.join("layout.json").exists() {
            println!("SKIPPED: no city export in {}", folder.display());
            return None;
        }
        let bare = City::read_bare(&folder).unwrap();
        let filled = City::read(&folder).unwrap();
        let bare_world = World::from_city(&bare);
        let world = World::from_city(&filled);
        let mut bare_centres = HashSet::new();
        bare_world.solids_between(Vec2::splat(-1e5), Vec2::splat(1e5), LOW, HIGH, |b| {
            bare_centres.insert(centre_key(b.centre));
        });
        let lanes = graph::read_lanes(&folder).unwrap().into_iter().map(|l| l.path).collect();
        Some(Data { bare, filled, bare_world, world, bare_centres, lanes })
    })
    .as_ref()
}

fn centre_key(c: glam::Vec3) -> [u32; 3] {
    [c.x.to_bits(), c.y.to_bits(), c.z.to_bits()]
}

fn shrink(r: [f32; 4]) -> [f32; 4] {
    [r[0] + MARGIN, r[1] + MARGIN, r[2] - MARGIN, r[3] - MARGIN]
}

fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

fn rect_of(r: &Rect) -> [f32; 4] {
    [r.x0, r.z0, r.x1, r.z1]
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

/// The nearest road centreline to a point.
fn road_distance(d: &Data, p: Vec2) -> f32 {
    d.lanes.iter().flat_map(|path| path.windows(2).map(move |w| segment_distance(p, w[0], w[1]))).fold(f32::MAX, f32::min)
}

/// Every solid box that touches the rectangle, in the export and as `fill` makes it: (export, from fill).
fn solids_in(d: &Data, r: [f32; 4]) -> (Vec<glam::Vec3>, Vec<glam::Vec3>) {
    let (mut own, mut added) = (Vec::new(), Vec::new());
    d.world.solids_between(Vec2::new(r[0], r[1]), Vec2::new(r[2], r[3]), LOW, HIGH, |b| {
        if d.bare_centres.contains(&centre_key(b.centre)) {
            own.push(b.centre);
        } else {
            added.push(b.centre);
        }
    });
    (own, added)
}

/// A walk-up from the pavement: the driveway, from the kerb to the front wall, has nothing solid in it, and it is ground one can walk.
fn driveway_faults(d: &Data, p: &Plot) -> Vec<String> {
    let mut faults = Vec::new();
    let mut v = -p.deep / 2.0 - p.drive - 0.5;
    while v <= -p.deep / 2.0 + SETBACK {
        let mut u = -DRIVE_HALF;
        while u <= DRIVE_HALF + 1e-3 {
            let c = p.at(u, v);
            let mut hit = false;
            d.bare_world.solids_between(c - Vec2::splat(0.12), c + Vec2::splat(0.12), LOW, HIGH, |_| hit = true);
            if hit {
                faults.push(format!("driveway blocked at u={u:.2} v={v:.2}"));
                return faults;
            }
            if !d.bare_world.walks(c, 0.3) {
                faults.push(format!("driveway not walkable at u={u:.2} v={v:.2}"));
                return faults;
            }
            u += 0.5;
        }
        v += 0.5;
    }
    faults
}

/// Everything the plot needs to be a plot: the list of faults, empty when it is fine.
fn faults_of(d: &Data, p: &Plot) -> Vec<String> {
    let mut f = Vec::new();
    let r = shrink(p.rect());
    if d.bare.tiles.iter().all(|t| !(t.bounds.min_x..=t.bounds.max_x).contains(&p.x) || !(t.bounds.min_z..=t.bounds.max_z).contains(&p.z)) {
        f.push("outside the export".into());
    }
    for t in &d.bare.tiles {
        for s in &t.roads {
            if overlaps(r, rect_of(s)) {
                f.push(format!("on road or pavement at {:?}", rect_of(s)));
            }
        }
    }
    let (own, added) = solids_in(d, r);
    if !own.is_empty() {
        f.push(format!("{} boxes of the city stand on it", own.len()));
    }
    let lots = fill::lots();
    for lot in &lots {
        if !overlaps(r, lot.rect()) {
            continue;
        }
        let kind = format!("{:?}", lot.kind);
        let cleared = p.clears.iter().any(|c| c.kind == kind && (c.x - lot.x).abs() < 1e-3 && (c.z - lot.z).abs() < 1e-3);
        if !cleared {
            f.push(format!("lot {kind} at ({}, {}) is on it and is not cleared", lot.x, lot.z));
        }
    }
    // What `fill` put on the ground must come from a lot that the plot clears when it is bought.
    for c in &added {
        let from_cleared = lots.iter().any(|l| {
            let kind = format!("{:?}", l.kind);
            let cleared = p.clears.iter().any(|k| k.kind == kind && (k.x - l.x).abs() < 1e-3 && (k.z - l.z).abs() < 1e-3);
            cleared && inside(grow(l.rect(), 1.0), Vec2::new(c.x, c.z))
        });
        if !from_cleared {
            f.push(format!("fill box at ({:.1}, {:.1}) is not from a cleared lot", c.x, c.z));
            break;
        }
    }
    for park in &d.filled.parking {
        if segment_rect_distance(Vec2::from(park.from), Vec2::from(park.to), r) < 3.0 {
            f.push("kerbside parking by it".into());
        }
    }
    let road = road_distance(d, p.front());
    if road > ROAD_NEAR {
        f.push(format!("the road is {road:.1} m away, more than {ROAD_NEAR} m"));
    }
    // The pavement at the end of the driveway: a slab or the road right beyond the kerb.
    let beyond = p.at(0.0, -p.deep / 2.0 - p.drive - 0.5);
    let on_pavement = d.bare.tiles.iter().any(|t| t.slabs.iter().chain(t.roads.iter()).any(|s| inside(rect_of(s), beyond)));
    if !on_pavement {
        f.push("no pavement at the end of the driveway".into());
    }
    f.extend(driveway_faults(d, p));
    f
}

fn grow(r: [f32; 4], by: f32) -> [f32; 4] {
    [r[0] - by, r[1] - by, r[2] + by, r[3] + by]
}

fn inside(r: [f32; 4], c: Vec2) -> bool {
    c.x >= r[0] && c.x <= r[2] && c.y >= r[1] && c.y <= r[3]
}

fn segment_rect_distance(a: Vec2, b: Vec2, r: [f32; 4]) -> f32 {
    // Sampled: plenty for a three-metre margin.
    let mut best = f32::MAX;
    for i in 0..=40 {
        let p = a.lerp(b, i as f32 / 40.0);
        let dx = (r[0] - p.x).max(p.x - r[2]).max(0.0);
        let dz = (r[1] - p.y).max(p.y - r[3]).max(0.0);
        best = best.min(dx.hypot(dz));
    }
    best
}

/// Every plot is on the ground of the real city, with what `fill` puts there at run time taken into account.
#[test]
fn every_plot_is_on_the_ground() {
    let Some(d) = data() else { return };
    let mut all = Vec::new();
    for p in PLOTS {
        for fault in faults_of(d, &p) {
            all.push(format!("{}: {fault}", p.id));
        }
    }
    assert!(all.is_empty(), "plots that do not fit the city:\n{}", all.join("\n"));
}

/// Every plot with something of `fill` on it says so, and only what the game clears is listed: the clearing must match the lots.
#[test]
fn what_fill_puts_on_a_plot_is_cleared_when_it_is_bought() {
    let Some(d) = data() else { return };
    let lots = fill::lots();
    for p in PLOTS {
        let r = shrink(p.rect());
        let under: Vec<String> = lots.iter().filter(|l| overlaps(r, l.rect())).map(|l| format!("{:?}", l.kind)).collect();
        for c in p.clears {
            let lot = lots.iter().find(|l| format!("{:?}", l.kind) == c.kind && (l.x - c.x).abs() < 1e-3 && (l.z - c.z).abs() < 1e-3);
            assert!(lot.is_some(), "{}: no lot {} at ({}, {}) in lots.txt", p.id, c.kind, c.x, c.z);
            assert!(
                lot.is_some_and(|l| overlaps(r, l.rect())),
                "{}: the lot {} at ({}, {}) does not lie on the plot",
                p.id,
                c.kind,
                c.x,
                c.z
            );
        }
        assert_eq!(under.len(), p.clears.len(), "{}: lots on the plot {under:?}, clearings {:?}", p.id, p.clears);
        let (own, _) = solids_in(d, r);
        assert!(own.is_empty(), "{}: the city's own boxes are on it", p.id);
    }
}

#[test]
#[ignore]
fn scan_larkhaven() {
    let Some(d) = data() else { return };
    let mut found = Vec::new();
    let mut x = 1960.0;
    while x < 2700.0 {
        let mut z = -800.0;
        while z < 800.0 {
            for turn in [0u8, 1] {
                let p = Plot {
                    id: "scan",
                    name: "scan",
                    town: Town::Larkhaven,
                    x,
                    z,
                    wide: 30.0,
                    deep: 40.0,
                    turn,
                    drive: 0.0,
                    zone: Zone::Downtown,
                    price: 0,
                    clears: &[],
                    waterside: false,
                };
                if d.bare.tiles.iter().any(|t| x >= t.bounds.min_x && x <= t.bounds.max_x && z >= t.bounds.min_z && z <= t.bounds.max_z) {
                    let f = faults_of(d, &p);
                    if f.is_empty() {
                        found.push((road_distance(d, p.front()), x, z, turn));
                    }
                }
            }
            z += 4.0;
        }
        x += 4.0;
    }
    found.retain(|c| (6.0..=20.0).contains(&c.0));
    found.sort_by(|a, b| {
        Vec2::new(a.1, a.2).distance(Vec2::new(2335.0, 139.0)).total_cmp(&Vec2::new(b.1, b.2).distance(Vec2::new(2335.0, 139.0)))
    });
    println!("{} candidates", found.len());
    for c in found.iter().take(25) {
        println!("road {:.1} at ({}, {}) turn {}", c.0, c.1, c.2, c.3);
    }
}
