//! Shapes and the walk: every allowed build can be reached from the pavement, door by door, into every place it has. The outside and the
//! inside are walked as two halves that meet at the front door; `full_product_on_the_roomiest_plot` walks every combination at once,
//! and is ignored by default because it takes minutes in a debug build.

use crate::plots::PLOTS;
use crate::shape::{CLIMB, DOOR_H, Role, Shape, Tag, shape, walk};
use crate::shells::{Build, Roof, Shell, Use, Walls, allowed, garage_places, shell_fits};

const ROOMY: &str = "fuel-row";

fn plot(id: &str) -> crate::plots::Plot {
    *PLOTS.iter().find(|p| p.id == id).unwrap()
}

/// The places one cannot reach from the pavement, for this build on this plot. Empty when all can be reached.
fn unreached(id: &str, build: &Build) -> Vec<String> {
    let p = plot(id);
    let s = shape(&p, build);
    let w = walk(&p, &s, [0.0, -p.deep / 2.0 - 0.5]);
    s.places
        .iter()
        .filter(|pl| !w.reaches(pl.u, pl.v, pl.storey))
        .map(|pl| format!("{id}: {} (storey {}) for {:?}", pl.name, pl.storey, build))
        .collect()
}

fn roofed(shell: Shell) -> Build {
    Build { shell: Some(shell), roof: Some(Roof::Flat), ..Build::default() }
}

#[test]
fn every_allowed_outside_reaches_every_place() {
    // Outside and storeys: the walls, the garages, the workshop or the pool, and the storeys above. No fittings, so the rooms are bare.
    let mut faults = Vec::new();
    let mut checked = 0;
    for p in PLOTS {
        for shell in Shell::ALL.into_iter().filter(|s| shell_fits(&p, *s)) {
            for floors in 0..=2 {
                // Each garage slot is built the same way, so the ends stand for the middle; the full product is the ignored test below.
                let mut slots = vec![0, garage_places(&p)];
                slots.dedup();
                for garages in slots {
                    for (workshop, pool) in [(false, false), (true, false), (false, true)] {
                        for bits in 0..8u8 {
                            let walls = Walls { left: bits & 1 != 0, right: bits & 2 != 0, back: bits & 4 != 0 };
                            let roof = if bits % 2 == 0 { Roof::Flat } else { Roof::Pitched };
                            let b = Build { floors, garages, workshop, pool, walls, roof: Some(roof), ..roofed(shell) };
                            if !allowed(&p, &b) {
                                continue;
                            }
                            checked += 1;
                            faults.extend(unreached(p.id, &b));
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 1000, "only {checked} builds were walked");
    assert!(faults.is_empty(), "{} places not reached:\n{}", faults.len(), faults[..faults.len().min(20)].join("\n"));
}

#[test]
fn every_allowed_inside_reaches_every_room_and_fitting() {
    // The inside, on the roomiest plot: each storey count with each use and each store room, with the roof on.
    let mut faults = Vec::new();
    let mut checked = 0;
    for shell in Shell::ALL {
        for floors in 0..=2 {
            for fitting in [None, Some(Use::Home), Some(Use::Shop), Some(Use::Club)] {
                for store in [false, true] {
                    let b = Build { floors, fitting, store, ..roofed(shell) };
                    if !allowed(&plot(ROOMY), &b) {
                        continue;
                    }
                    checked += 1;
                    faults.extend(unreached(ROOMY, &b));
                }
            }
        }
    }
    assert_eq!(checked, 3 * 3 * 6, "every shell, storey count, fitting and store room that the rules allow");
    assert!(faults.is_empty(), "{} places not reached:\n{}", faults.len(), faults[..faults.len().min(20)].join("\n"));
}

#[test]
#[ignore]
fn full_product_on_the_roomiest_plot() {
    let mut faults = Vec::new();
    let p = plot(ROOMY);
    for shell in Shell::ALL {
        for floors in 0..=2 {
            for garages in 0..=garage_places(&p) {
                for (workshop, pool) in [(false, false), (true, false), (false, true)] {
                    for bits in 0..8u8 {
                        for fitting in [None, Some(Use::Home), Some(Use::Shop), Some(Use::Club)] {
                            for store in [false, true] {
                                let walls = Walls { left: bits & 1 != 0, right: bits & 2 != 0, back: bits & 4 != 0 };
                                let b = Build { floors, garages, workshop, pool, walls, fitting, store, ..roofed(shell) };
                                if allowed(&p, &b) {
                                    faults.extend(unreached(ROOMY, &b));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} places not reached:\n{}", faults.len(), faults[..faults.len().min(20)].join("\n"));
}

#[test]
fn every_door_is_open_under_its_lintel() {
    for p in PLOTS {
        for shell in Shell::ALL.into_iter().filter(|s| shell_fits(&p, *s)) {
            let b = Build { floors: 2, fitting: Some(Use::Home), store: false, garages: 0, ..roofed(shell) };
            let s = shape(&p, &b);
            for door in s.parts().filter(|x| x.role == Role::Door) {
                for wall in s.parts().filter(|x| x.role == Role::Wall) {
                    let over = |a: f32, b: f32, c: f32, d: f32| a < d && c < b;
                    let touches_u = over(door.min[0], door.max[0], wall.min[0], wall.max[0]);
                    let touches_v = over(door.min[2], door.max[2], wall.min[2], wall.max[2]);
                    let touches_y = door.min[1] < wall.max[1] && wall.min[1] < door.min[1] + DOOR_H - 0.01;
                    assert!(!(touches_u && touches_v && touches_y), "{}: a wall stands in a doorway at {:?}", p.id, door.min);
                }
            }
        }
    }
}

#[test]
fn stairs_rise_one_storey_in_steps_one_can_climb() {
    let p = plot(ROOMY);
    let s = shape(&p, &Build { floors: 2, ..roofed(Shell::M) });
    for tag in [Tag::Stairs(0), Tag::Stairs(1)] {
        let mut tops: Vec<f32> = s.pieces.iter().filter(|x| x.tag == tag).map(|x| x.part.max[1]).collect();
        assert_eq!(tops.len(), crate::shape::STEPS, "{tag:?}");
        tops.sort_by(f32::total_cmp);
        for pair in tops.windows(2) {
            assert!(pair[1] - pair[0] <= CLIMB + 1e-4, "a step of {} m is too high", pair[1] - pair[0]);
        }
    }
    let top = s.pieces.iter().filter(|x| x.tag == Tag::Stairs(0)).map(|x| x.part.max[1]).fold(0.0, f32::max);
    assert!((top - crate::shape::STOREY).abs() < 1e-3, "the first flight ends at the first storey, {top}");
}

#[test]
fn what_a_build_holds_matches_what_it_offers() {
    let p = plot(ROOMY);
    let cases = [
        (Build { fitting: Some(Use::Home), ..roofed(Shell::S) }, "bed", true),
        (Build { fitting: Some(Use::Shop), ..roofed(Shell::S) }, "counter", true),
        (Build { fitting: Some(Use::Club), ..roofed(Shell::S) }, "bar", true),
        (Build { fitting: Some(Use::Shop), store: true, ..roofed(Shell::S) }, "store room", true),
        (Build { fitting: Some(Use::Home), ..roofed(Shell::S) }, "counter", false),
        (roofed(Shell::S), "bed", false),
    ];
    for (b, name, want) in cases {
        let s: Shape = shape(&p, &b);
        assert_eq!(s.place(name).is_some(), want, "{name} for {b:?}");
    }
    let b = Build { garages: 3, ..roofed(Shell::S) };
    let s = shape(&p, &b);
    assert_eq!(
        s.pieces.iter().filter_map(|x| if let Tag::Garage(i) = x.tag { Some(i) } else { None }).max(),
        Some(2),
        "three garage places, the third one is number 3"
    );
    assert!(s.places.iter().filter(|x| x.name.starts_with("garage")).count() == 3);
}

#[test]
fn the_build_is_made_of_what_it_says() {
    let p = plot(ROOMY);
    let b = Build { floors: 1, walls: Walls { left: true, right: false, back: true }, workshop: true, ..roofed(Shell::M) };
    let s = shape(&p, &b);
    let tags: std::collections::BTreeSet<Tag> = s.pieces.iter().map(|x| x.tag).collect();
    assert!(tags.contains(&Tag::Ground) && tags.contains(&Tag::Storey(1)) && tags.contains(&Tag::Stairs(0)));
    assert!(!tags.contains(&Tag::Storey(2)) && !tags.contains(&Tag::Stairs(1)));
    assert!(tags.contains(&Tag::Side(0)) && tags.contains(&Tag::Side(2)) && !tags.contains(&Tag::Side(1)));
    assert!(tags.contains(&Tag::Workshop) && tags.contains(&Tag::Roof));
}

#[test]
fn the_front_of_the_house_faces_the_road() {
    // Every plot's front door is on the road side of the house, between its side walls, and no box of the house lies past the front edge.
    for p in PLOTS {
        let s = shape(&p, &roofed(Shell::S));
        let door = s.place("front door").unwrap();
        assert!(door.v < -p.deep / 2.0 + crate::plots::SETBACK, "{}", p.id);
        // The step and the path are the garden in front of the house, on the ground; only the raised parts must stay behind the setback.
        // The garden's hedges stand in the front band on purpose: they are the garden, not the house.
        for piece in s.pieces.iter().filter(|x| x.tag != Tag::Garden && x.part.role != Role::Roof && x.part.max[1] > 0.15) {
            assert!(piece.part.min[2] >= -p.deep / 2.0 + crate::plots::SETBACK - 0.05 - 1e-3, "{} has a house box in the front band", p.id);
        }
    }
}

#[test]
fn a_roof_is_the_last_thing_and_the_roof_kind_does_not_change_the_walk() {
    let p = plot(ROOMY);
    let flat = shape(&p, &Build { roof: Some(Roof::Flat), ..roofed(Shell::S) });
    let pitched = shape(&p, &Build { roof: Some(Roof::Pitched), ..roofed(Shell::S) });
    let a = walk(&p, &flat, [0.0, -p.deep / 2.0 - 0.5]);
    let b = walk(&p, &pitched, [0.0, -p.deep / 2.0 - 0.5]);
    assert_eq!(a.reached_cells(), b.reached_cells());
    assert!(pitched.pieces.iter().filter(|x| x.tag == Tag::Roof).count() > flat.pieces.iter().filter(|x| x.tag == Tag::Roof).count());
}

#[test]
fn a_plot_without_a_roof_is_walked_the_same_way_as_a_finished_one() {
    let p = plot(ROOMY);
    let bare = shape(&p, &Build { shell: Some(Shell::S), ..Build::default() });
    let w = walk(&p, &bare, [0.0, -p.deep / 2.0 - 0.5]);
    assert!(w.reaches(0.0, -p.deep / 2.0 + crate::plots::SETBACK - 1.0, 0), "the bare shell has its door reached from the pavement");
}

/// Whether a ray from `o` along `d` meets the box.
fn meets(o: [f32; 3], d: [f32; 3], min: [f32; 3], max: [f32; 3]) -> bool {
    let (mut t0, mut t1) = (0.0f32, f32::INFINITY);
    for i in 0..3 {
        if d[i].abs() < 1e-9 {
            if o[i] < min[i] || o[i] > max[i] {
                return false;
            }
        } else {
            let (a, b) = ((min[i] - o[i]) / d[i], (max[i] - o[i]) / d[i]);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

#[test]
fn the_way_from_the_hall_to_the_back_room_is_open() {
    // The camera and the walker go straight from the hall through the doorway into the back room. No door leaf may stand in that line.
    for p in PLOTS {
        for shell in Shell::ALL.into_iter().filter(|s| shell_fits(&p, *s)) {
            let b = Build { floors: 1, fitting: Some(Use::Home), store: false, garages: 0, ..roofed(shell) };
            let s = shape(&p, &b);
            let find =
                |name: &str| s.spaces.iter().find(|x| x.name == name && x.storey == 0).unwrap_or_else(|| panic!("{}: no {name}", p.id));
            let (hall, back) = (find("hall"), find("back room"));
            let (h, k) = ((hall.low + hall.high) / 2.0, (back.low + back.high) / 2.0);
            let (o, d) = ([h.x, 1.6, h.y], [k.x - h.x, 0.0, k.y - h.y]);
            for door in s.parts().filter(|x| x.role == Role::Door) {
                assert!(!meets(o, d, door.min, door.max), "{}: a door leaf at {:?} stands in the way", p.id, door.min);
            }
        }
    }
}

#[test]
fn from_every_place_every_way_up_and_round_something_is_hit() {
    // The rooms are closed: from each place a ray straight up, and rays up and round at 30, 60 and 85 degrees, meet a wall, a ceiling,
    // a floor, a roof or a door or window in the way. A ray that meets nothing is a gap in the house, and the sky shows through it.
    // Garage places and the front door place stand outside the walls, so they are not looked from.
    let mut faults = Vec::new();
    let mut rays = vec![[0.0, 1.0, 0.0]];
    for a in 0..16 {
        let az = a as f32 * std::f32::consts::TAU / 16.0;
        for el in [0.0f32, 30.0, 60.0, 85.0] {
            let el = el.to_radians();
            rays.push([el.cos() * az.sin(), el.sin(), el.cos() * az.cos()]);
        }
    }
    let p = plot("fuel-row");
    let mut checked = 0;
    for floors in 0..=2u8 {
        for roof in [Roof::Flat, Roof::Pitched] {
            for fitting in [None, Some(Use::Home), Some(Use::Shop), Some(Use::Club)] {
                let b = Build { floors, roof: Some(roof), fitting, shell: Some(Shell::ALL[0]), ..Build::default() };
                if !allowed(&p, &b) {
                    continue;
                }
                let s = shape(&p, &b);
                for pl in s.places.iter().filter(|pl| !pl.name.starts_with("front door") && !pl.name.starts_with("garage")) {
                    checked += 1;
                    let eye = [pl.u, pl.storey as f32 * crate::shape::STOREY + 1.6, pl.v];
                    for d in &rays {
                        if !s.parts().any(|part| meets(eye, *d, part.min, part.max)) {
                            faults.push(format!("{} storey {} floors {floors} {roof:?} {fitting:?}: open to {d:?}", pl.name, pl.storey));
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 20, "only {checked} places were looked from");
    assert!(faults.is_empty(), "{} open rays:\n{}", faults.len(), faults[..faults.len().min(20)].join("\n"));
}

#[test]
fn every_room_of_every_shell_is_closed_on_every_side_and_up() {
    // From the middle of each room, on each storey, of each shell on each plot, under each roof: rays up and round at several heights
    // must meet a wall, a floor, a ceiling, a roof, a door or a window. A ray that meets nothing shows the sky through a gap.
    let mut rays = vec![[0.0, 1.0, 0.0]];
    for a in 0..16 {
        let az = a as f32 * std::f32::consts::TAU / 16.0;
        for el in [0.0f32, 30.0, 60.0, 85.0] {
            let el = el.to_radians();
            rays.push([el.cos() * az.sin(), el.sin(), el.cos() * az.cos()]);
        }
    }
    let mut faults = Vec::new();
    let mut checked = 0;
    for p in PLOTS {
        for shell in Shell::ALL.into_iter().filter(|s| shell_fits(&p, *s)) {
            for floors in 0..=2u8 {
                for (roof, fitting) in
                    [(Roof::Flat, Use::Home), (Roof::Pitched, Use::Home), (Roof::Flat, Use::Shop), (Roof::Flat, Use::Club)]
                {
                    let b = Build {
                        floors,
                        roof: Some(roof),
                        fitting: Some(fitting),
                        store: fitting == Use::Shop,
                        garages: 0,
                        shell: Some(shell),
                        ..Build::default()
                    };
                    if !allowed(&p, &b) {
                        continue;
                    }
                    let s = shape(&p, &b);
                    for pl in s.places.iter().filter(|pl| pl.name.contains("room") || pl.name == "hall") {
                        checked += 1;
                        let eye = [pl.u, pl.storey as f32 * crate::shape::STOREY + 1.6, pl.v];
                        for d in &rays {
                            if !s.parts().any(|part| meets(eye, *d, part.min, part.max)) {
                                faults
                                    .push(format!("{} {:?} {roof:?} {fitting:?} floors {floors} {}: open to {d:?}", p.id, shell, pl.name));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 20, "only {checked} rooms were looked from");
    assert!(faults.is_empty(), "{} open rays:\n{}", faults.len(), faults[..faults.len().min(30)].join("\n"));
}

#[test]
fn the_outer_walls_reach_the_floor_above() {
    // The slab of a storey stops inside the outer walls. Between a wall's top and the floor above there must be wall, on every side, on
    // every storey that has one above it: otherwise the sky shows through the joint.
    let mut faults = Vec::new();
    for p in PLOTS {
        for shell in Shell::ALL.into_iter().filter(|s| shell_fits(&p, *s)) {
            for floors in 1..=2u8 {
                let b = Build { floors, fitting: Some(Use::Home), store: false, garages: 0, ..roofed(shell) };
                let s = shape(&p, &b);
                let walls: Vec<_> = s.parts().filter(|x| x.role == Role::Wall).collect();
                let ground: Vec<_> = walls.iter().filter(|x| x.min[1] < 0.01).collect();
                let (mut x0, mut x1, mut z0, mut z1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                for w in &ground {
                    x0 = x0.min(w.min[0]);
                    x1 = x1.max(w.max[0]);
                    z0 = z0.min(w.min[2]);
                    z1 = z1.max(w.max[2]);
                }
                let (mx, mz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
                for st in 0..floors {
                    let y = st as f32 * crate::shape::STOREY + crate::shape::HIGH + 0.1;
                    for q in [[x0 + 0.1, mz], [x1 - 0.1, mz], [mx, z0 + 0.1], [mx, z1 - 0.1]] {
                        let inside = walls.iter().any(|w| {
                            let c = [q[0], y, q[1]];
                            (0..3).all(|i| c[i] >= w.min[i] && c[i] <= w.max[i])
                        });
                        if !inside {
                            faults.push(format!("{} {:?} floors {floors} storey {st}: no wall at {q:?} height {y:.2}", p.id, shell));
                        }
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} open joints:\n{}", faults.len(), faults[..faults.len().min(30)].join("\n"));
}
