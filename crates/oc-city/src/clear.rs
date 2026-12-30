//! Taking what stands on a piece of ground out of a city that is running, and putting it back, without building the town again.
//!
//! What goes is everything whose middle is in the rectangle: the boxes of the export and of [`crate::fill`] alike, the trees, props,
//! lamps, signal poles and flat paving, and the kerbside parking that begins or ends there. The pavement slabs and the roads stay, so
//! nothing that stands on them is left hanging. The collision of a running world is taken out with [`crate::collide::World::lift`]
//! for the same rectangle, and given back with [`crate::collide::World::unlift`].
//!
//! Nothing here is done by itself: whoever calls it decides when, and it should be when nobody can see the ground change.

use crate::export::{BoxRow, City, Flat, Lamp, Parking, Prop, SignalPole, Tile, Tree};

/// The least and greatest corner of the ground: `[min x, min z, max x, max z]`.
pub type Ground = [f32; 4];

/// Whether a point is in the rectangle, edges included.
pub fn inside(ground: Ground, x: f32, z: f32) -> bool {
    (ground[0]..=ground[2]).contains(&x) && (ground[1]..=ground[3]).contains(&z)
}

/// What was taken out of one city, each piece with the place it had in its list, so that [`put_back`] puts every list back in order.
#[derive(Debug, Default)]
pub struct Gap {
    ground: Ground,
    tiles: Vec<TileGap>,
    parking: Vec<(usize, Parking)>,
}

#[derive(Debug, Default)]
struct TileGap {
    tile: usize,
    boxes: Vec<(usize, BoxRow)>,
    trees: Vec<(usize, Tree)>,
    props: Vec<(usize, Prop)>,
    lamps: Vec<(usize, Lamp)>,
    signal_poles: Vec<(usize, SignalPole)>,
    flats: Vec<(usize, Flat)>,
}

impl Gap {
    /// How many pieces were taken out, of every kind.
    pub fn len(&self) -> usize {
        self.tiles.iter().map(TileGap::len).sum::<usize>() + self.parking.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The rectangle these were taken from.
    pub fn ground(&self) -> Ground {
        self.ground
    }
}

/// The pieces of a list whose middle is in the rectangle, out of the list, each with its place.
fn take<T>(items: &mut Vec<T>, out: impl Fn(&T) -> bool) -> Vec<(usize, T)> {
    let mut taken = Vec::new();
    let mut kept = Vec::with_capacity(items.len());
    for (at, item) in items.drain(..).enumerate() {
        if out(&item) { taken.push((at, item)) } else { kept.push(item) }
    }
    *items = kept;
    taken
}

/// Puts back pieces that [`take`] took, in the order it took them, so that each goes back to the place it had.
/// Gives the items back at their places. A place that has moved, because another plot was taken out or put back since, is
/// clamped to the end: the same items come back, in case of a different order within their tile.
fn give<T>(items: &mut Vec<T>, taken: Vec<(usize, T)>) {
    for (at, item) in taken {
        items.insert(at.min(items.len()), item);
    }
}

/// Whether a tile's bounds touch the rectangle at all.
fn touches(tile: &Tile, ground: Ground) -> bool {
    let b = &tile.bounds;
    b.max_x >= ground[0] && b.min_x <= ground[2] && b.max_z >= ground[1] && b.min_z <= ground[3]
}

/// Takes out of `city` everything whose middle is in `ground`. The result is for [`put_back`], to the same city.
pub fn take_out(city: &mut City, ground: Ground) -> Gap {
    let mut tiles = Vec::new();
    for (tile, t) in city.tiles.iter_mut().enumerate().filter(|(_, t)| touches(t, ground)) {
        let gap = TileGap {
            tile,
            boxes: take(&mut t.boxes, |b| inside(ground, b.centre[0], b.centre[2])),
            trees: take(&mut t.trees, |t| inside(ground, t.x, t.z)),
            props: take(&mut t.props, |p| inside(ground, p.x, p.z)),
            lamps: take(&mut t.lamps, |l| inside(ground, l.x, l.z)),
            signal_poles: take(&mut t.signal_poles, |p| inside(ground, p.x, p.z)),
            flats: take(&mut t.flats, |f| inside(ground, f.x, f.z)),
        };
        if gap.len() > 0 {
            tiles.push(gap);
        }
    }
    let parking = take(&mut city.parking, |p| inside(ground, (p.from[0] + p.to[0]) / 2.0, (p.from[1] + p.to[1]) / 2.0));
    Gap { ground, tiles, parking }
}

impl TileGap {
    fn len(&self) -> usize {
        self.boxes.len() + self.trees.len() + self.props.len() + self.lamps.len() + self.signal_poles.len() + self.flats.len()
    }
}

/// Puts back what [`take_out`] took from this city. Only the same city, with nothing else changed in these places since.
pub fn put_back(city: &mut City, gap: Gap) {
    for part in gap.tiles {
        let t = &mut city.tiles[part.tile];
        give(&mut t.boxes, part.boxes);
        give(&mut t.trees, part.trees);
        give(&mut t.props, part.props);
        give(&mut t.lamps, part.lamps);
        give(&mut t.signal_poles, part.signal_poles);
        give(&mut t.flats, part.flats);
    }
    give(&mut city.parking, gap.parking);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        collide::{Kind, World},
        export::SOLID,
        fill::{self, Kind as LotKind},
    };
    use glam::Vec2;

    /// The cellar plot's ground, as it is in the export and as the game sells it.
    fn cellar() -> Ground {
        let lot =
            fill::lots().into_iter().find(|l| matches!(l.kind, LotKind::Site) && (l.x - 36.0).abs() < 0.5 && (l.z - 221.0).abs() < 0.5);
        lot.expect("the cellar plot is a site lot").rect()
    }

    fn real() -> Option<City> {
        let folder = crate::export::folder();
        if !folder.join("layout.json").is_file() {
            eprintln!("skipped: no city at {}", folder.display());
            return None;
        }
        Some(City::read(&folder).unwrap())
    }

    /// Everything in the city, as text, so that two states compare exactly.
    fn state(city: &City) -> Vec<String> {
        let mut all: Vec<String> = city
            .tiles
            .iter()
            .map(|t| format!("{:?}|{:?}|{:?}|{:?}|{:?}|{:?}", t.boxes, t.trees, t.props, t.lamps, t.signal_poles, t.flats))
            .collect();
        all.push(format!("{:?}", city.parking));
        all
    }

    fn parking_inside(city: &City, ground: Ground) -> usize {
        city.parking.iter().filter(|p| inside(ground, (p.from[0] + p.to[0]) / 2.0, (p.from[1] + p.to[1]) / 2.0)).count()
    }

    fn items_inside(city: &City, ground: Ground) -> usize {
        city.tiles
            .iter()
            .map(|t| {
                t.boxes.iter().filter(|b| inside(ground, b.centre[0], b.centre[2])).count()
                    + t.trees.iter().filter(|p| inside(ground, p.x, p.z)).count()
                    + t.props.iter().filter(|p| inside(ground, p.x, p.z)).count()
                    + t.lamps.iter().filter(|p| inside(ground, p.x, p.z)).count()
                    + t.signal_poles.iter().filter(|p| inside(ground, p.x, p.z)).count()
                    + t.flats.iter().filter(|p| inside(ground, p.x, p.z)).count()
            })
            .sum()
    }

    /// Whether a box of the collision world is one of the city's own that a cut takes out: not pavement.
    fn cut_box(b: &crate::collide::Obb) -> bool {
        !(b.kind == Kind::Floor && b.axes == glam::Mat3::IDENTITY)
    }

    #[test]
    fn the_cellar_plot_is_cleared_and_nothing_else_changes() {
        let Some(mut city) = real() else { return };
        let ground = cellar();
        let inside_before = items_inside(&city, ground);
        let parking_before = parking_inside(&city, ground);
        assert!(inside_before > 0, "the plot has filling to take");
        let before = state(&city);
        let gap = take_out(&mut city, ground);
        assert_eq!(gap.len(), inside_before + parking_before, "the gap holds every piece that was in the rectangle");
        assert_eq!(items_inside(&city, ground), 0, "nothing of the plot is left in the tiles");
        assert_eq!(parking_inside(&city, ground), 0, "no kerb of the plot is left");
        assert_ne!(state(&city), before);
        put_back(&mut city, gap);
        assert_eq!(state(&city), before, "put back exactly as it was, in each list's order");
    }

    #[test]
    fn the_cut_lists_pavement_and_roads_as_they_were() {
        let Some(mut city) = real() else { return };
        let ground = cellar();
        let slabs = |c: &City| c.tiles.iter().map(|t| format!("{:?}{:?}", t.slabs, t.roads)).collect::<Vec<_>>();
        let before = slabs(&city);
        let gap = take_out(&mut city, ground);
        assert_eq!(slabs(&city), before, "pavement and roads stay");
        put_back(&mut city, gap);
    }

    #[test]
    fn the_collision_loses_what_the_city_loses_and_gets_it_back() {
        let Some(mut city) = real() else { return };
        let ground = cellar();
        let mut world = World::from_city(&city);
        let in_rect = |b: &crate::collide::Obb| inside(ground, b.centre.x, b.centre.z);
        let all_ground = |w: &World| {
            let mut found = Vec::new();
            w.solids_between(Vec2::new(ground[0] - 5.0, ground[1] - 5.0), Vec2::new(ground[2] + 5.0, ground[3] + 5.0), -10.0, 100.0, |b| {
                if in_rect(b) && cut_box(b) {
                    found.push((b.centre.x.to_bits(), b.centre.y.to_bits(), b.centre.z.to_bits()));
                }
            });
            found.sort_unstable();
            found
        };
        let standing = all_ground(&world);
        assert!(!standing.is_empty(), "the plot stands in the world before the cut");
        let inside_before_cut = items_inside(&city, ground);

        // What the city will lose that stands in the collision: solid boxes and posts whose middle is in the rectangle.
        let posts = |c: &City| {
            c.tiles
                .iter()
                .map(|t| {
                    t.boxes.iter().filter(|b| b.flags & SOLID != 0 && inside(ground, b.centre[0], b.centre[2])).count()
                        + t.lamps.iter().filter(|p| inside(ground, p.x, p.z)).count()
                        + t.signal_poles.iter().filter(|p| inside(ground, p.x, p.z)).count()
                        + t.trees.iter().filter(|p| inside(ground, p.x, p.z)).count()
                        + t.props
                            .iter()
                            .filter(|p| matches!(p.kind.as_str(), "hydrant" | "bin" | "bench") && inside(ground, p.x, p.z))
                            .count()
                })
                .sum::<usize>()
        };
        let expected = posts(&city);

        let gap = take_out(&mut city, ground);
        let lifted = world.lift(ground);
        assert_eq!(lifted.len(), expected, "the world takes out as many boxes as the city lost");
        assert!(all_ground(&world).is_empty(), "no solid of the plot is left in the world");
        // Pavement stays where it was in the collision too.
        assert!(world.extras().is_empty());

        world.unlift(&lifted);
        assert_eq!(all_ground(&world), standing, "the world is back as it was");
        put_back(&mut city, gap);
        assert_eq!(items_inside(&city, ground), inside_before_cut, "the city is back as it was");
    }

    #[test]
    fn a_rectangle_with_nothing_in_it_changes_nothing() {
        let Some(mut city) = real() else { return };
        let far: Ground = [-1.0e6, -1.0e6, -1.0e6 + 1.0, -1.0e6 + 1.0];
        let before = state(&city);
        let gap = take_out(&mut city, far);
        assert!(gap.is_empty());
        let mut world = World::from_city(&city);
        assert!(world.lift(far).is_empty());
        assert_eq!(state(&city), before);
        put_back(&mut city, gap);
    }
}
