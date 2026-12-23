//! The shadows of what moves: people, animals and cars. The city's own are baked; these cannot be, and a second picture seen from the
//! sun would be a render pass more. So the shape of each of the nearest things is laid on the ground here, the way the sun does it,
//! in 32 x 32 cells of one bit, and `moving_shade` in `assets/sky/retro.wesl` darkens the ground, the walls and the kerbs where one
//! falls. That is 2.8 KB a frame and no draw call. Sand, jetties and decks are drawn by the water, so `assets/water/water.wesl` gets the
//! same list and does the same.
//!
//! No crate has to do anything for it. Each writes its people or animals into one mesh, every body followed by a round shadow of four
//! corners with the code [`BLOB`]; the meshes are read here before they leave for the graphics card. Where a thing has its real shadow
//! the round one is not drawn. In Low nothing of this runs and the round ones stay as they were.

use crate::{
    core::{Built, Fleet},
    game::Game,
    look::{BLOB, COLOUR_CODE, Live, SHADE_ROWS, SHADES, sun_direction},
    stage::{CarParts, Stage},
};
use bevy::{
    math::Affine3A,
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    transform::TransformSystems,
};
use oc_animals::wants::AnimalMesh;
use oc_beasts::mesh::BeastMesh;
use oc_birds::wants::BirdMesh;
use oc_contract::{Seated, View};
use oc_farm::wants::FarmMesh;
use oc_figures::wants::{FigureMesh, Rides};
use oc_hud::wants::Settings;
use oc_water::plugin::Water;
use oc_wildlife::wants::WildlifeMesh;
use oc_zoo::wants::ZooMesh;
use std::ops::Range;

/// Farther from the eye nothing throws a shadow: a person's would be a few pixels long. Large things count as nearer than they are.
const REACH: f32 = 48.0;
/// The nearest are worked out anew every frame, the others every fourth, a few each time.
const LIVELY: usize = 3;
const CELLS: usize = 32;
/// The colour and code of the corners of a round shadow.
const MARK: [u8; 4] = [0, 0, 0, BLOB];
/// Round shadows lie so far over the floor.
const LIFT: f32 = 0.03;

pub struct ShadePlugin;
impl Plugin for ShadePlugin {
    fn build(&self, app: &mut App) {
        // After everybody has drawn, and before the meshes are handed over.
        let both = (cast, ashore).chain().after(TransformSystems::Propagate).before(Water::Shaded);
        app.add_systems(PostUpdate, both.run_if(resource_exists::<Stage>));
    }
}

/// How the light falls: so far aside does a point throw its shadow for each metre of height, and the axes of the pictures.
struct Fall {
    slope: Vec2,
    away: Vec2,
    side: Vec2,
}
impl Default for Fall {
    fn default() -> Fall {
        let sun = sun_direction();
        let slope = sun.xz() / sun.y;
        let away = -slope.normalize();
        Fall { slope, away, side: Vec2::new(-away.y, away.x) }
    }
}
impl Fall {
    /// Where the ray through a point meets the ground: across the shadow and along it. Both count from where the thing stands.
    fn laid(&self, p: Vec3) -> Vec2 {
        let on = p.xz() - self.slope * p.y;
        Vec2::new(on.dot(self.side), on.dot(self.away))
    }
}

/// The faces of one thing, laid on the ground.
#[derive(Default)]
struct Faces {
    fall: Fall,
    all: Vec<[Vec2; 3]>,
}
impl Faces {
    fn add(&mut self, corners: [Vec3; 3]) {
        let [a, b, c] = corners.map(|p| self.fall.laid(p));
        // Only what looks at the sun; the rest of a body lies in the same shadow.
        if (b - a).perp_dot(c - a) > 0.0 {
            self.all.push([a, b, c]);
        }
    }

    /// One body of a mesh.
    fn body(&mut self, places: &[[f32; 3]], indices: &[u32], spot: &Spot) {
        // People in cars have no shadow of their own and may lie between this body and the one before.
        let wide = 0.9 + 1.7 * spot.axes[0].length().max(spot.axes[1].length());
        let own = |i: u32| {
            let p = Vec3::from(places[i as usize]) - spot.at;
            (p.xz().length_squared() < wide * wide && (-0.3..8.0).contains(&p.y)).then_some(p)
        };
        let first = indices.partition_point(|i| (*i as usize) < spot.corners.start);
        let last = indices.partition_point(|i| (*i as usize) < spot.corners.end);
        for t in indices[first..last].chunks_exact(3) {
            if let (Some(a), Some(b), Some(c)) = (own(t[0]), own(t[1]), own(t[2])) {
                self.add([a, b, c]);
            }
        }
    }

    /// A model of its own, placed in the world.
    fn model(&mut self, corners: &[[f32; 8]], place: Affine3A, at: Vec3) {
        for t in corners.chunks_exact(3) {
            self.add([0, 1, 2].map(|i| place.transform_point3(Vec3::new(t[i][0], t[i][1], t[i][2])) - at));
        }
    }

    /// A round stick: an arm, a leg, a head.
    fn limb(&mut self, from: Vec3, to: Vec3, thick: f32) {
        let (a, b) = (self.fall.laid(from), self.fall.laid(to));
        let out = (b - a).perp().normalize_or_zero() * thick;
        self.all.extend([[a - out, b - out, b + out], [a - out, b + out, a + out]]);
        for end in [a, b] {
            let rim = |k: u8| end + Vec2::from_angle(f32::from(k) * std::f32::consts::FRAC_PI_4) * thick;
            self.all.extend((0..8).map(|k| [end, rim(k), rim(k + 1)]));
        }
    }

    /// Somebody on a saddle. They are drawn without a shadow of their own.
    fn rider(&mut self, r: &Rides, at: Vec3) {
        let hips = r.seat - at;
        let (up, ahead) = (r.turn * Vec3::Y, r.turn * Vec3::Z);
        let back = up * r.torso_lean.cos() + ahead * r.torso_lean.sin();
        let neck = hips + back * 0.5;
        self.limb(hips, neck, 0.15);
        self.limb(neck + back * 0.16, neck + back * 0.2, 0.12);
        for (hand, foot) in r.hands.into_iter().zip(r.feet) {
            self.limb(neck - back * 0.06, hand - at, 0.05);
            let knee = (hips + foot - at) / 2.0 + ahead * 0.14;
            self.limb(hips, knee, 0.08);
            self.limb(knee, foot - at, 0.06);
        }
    }
}

/// What the sun sees of a thing, laid on the ground. The outermost cells stay empty.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Picture {
    /// The corner of the first cell, across and along, from where the thing stands; and how large a cell is.
    low: Vec2,
    cell: Vec2,
    /// The lowest bit is the first cell across.
    rows: [u32; CELLS],
}
impl Picture {
    fn of(faces: &[[Vec2; 3]]) -> Option<Picture> {
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        for p in faces.iter().flatten() {
            (low, high) = (low.min(*p), high.max(*p));
        }
        if low.x > high.x {
            return None;
        }
        let most = CELLS as f32 - 1.0;
        let cell = ((high - low) / (most - 1.0)).max(Vec2::splat(0.004));
        let low = (low + high) / 2.0 - cell * (CELLS as f32 / 2.0);
        let mut rows = [0; CELLS];
        for face in faces {
            let [a, b, c] = face.map(|p| (p - low) / cell);
            // A cell is in when its middle is; where a row crosses less than one cell it still has one, or canes and wheels had gaps.
            let first = (a.y.min(b.y).min(c.y) - 0.5).ceil().clamp(0.0, most) as usize;
            let last = (a.y.max(b.y).max(c.y) - 0.5).floor().clamp(0.0, most) as usize;
            for (row, bits) in rows.iter_mut().enumerate().take(last + 1).skip(first) {
                let y = row as f32 + 0.5;
                let (mut left, mut right) = (f32::MAX, f32::MIN);
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    if (p.y <= y) != (q.y <= y) {
                        let x = p.x + (y - p.y) * (q.x - p.x) / (q.y - p.y);
                        (left, right) = (left.min(x), right.max(x));
                    }
                }
                if left > right {
                    continue;
                }
                // A hair more on both sides, or two faces with an edge in common could both miss the cell between them.
                let (mut from, mut to) = ((left - 0.51).ceil(), (right - 0.49).floor());
                if to < from {
                    from = ((left + right) / 2.0).floor();
                    to = from;
                }
                let (from, to) = (from.clamp(0.0, most) as u32, to.clamp(0.0, most) as u32);
                *bits |= (u32::MAX >> (31 - (to - from))) << from;
            }
        }
        Some(Picture { low, cell, rows })
    }
}

/// Something that stands on a round shadow.
#[derive(Clone, Debug, PartialEq)]
struct Spot {
    /// The mesh it is drawn in, or the car.
    of: Entity,
    /// The middle, on the ground.
    at: Vec3,
    /// Half as wide and half as long as the round shadow, on the ground.
    axes: [Vec2; 2],
    /// Its corners in the mesh; none for a car.
    corners: Range<usize>,
}
impl Spot {
    /// From the corners of a round shadow, in the order in which all write them.
    fn new(of: Entity, quad: [Vec3; 4], corners: Range<usize>) -> Option<Spot> {
        let [a, b, _, d] = quad;
        let axes = [(d - a).xz() / 2.0, (b - a).xz() / 2.0];
        let at = (b + d) / 2.0 - Vec3::Y * LIFT;
        axes.iter().all(|x| x.length_squared() > 1e-6).then_some(Spot { of, at, axes, corners })
    }

    /// How far it is from the eye; what is large counts as nearer, for its shadow is seen from farther away.
    fn far(&self, eye: Vec3) -> f32 {
        self.at.distance(eye) / (0.6 + 0.4 * self.axes[1].length()).clamp(0.7, 1.6)
    }
}

/// All that stands in a mesh. A body comes first and then its round shadow, so what lies between two of these is one body.
fn spots(of: Entity, places: &[[f32; 3]], colours: &[[u8; 4]], out: &mut Vec<Spot>) {
    let (mut from, mut next) = (0, 0);
    // Four in a row have the mark, so every fourth corner is enough to look at.
    while let Some(hit) = colours.get(next..).and_then(|rest| rest.iter().step_by(4).position(|c| *c == MARK)) {
        let mut first = next + hit * 4;
        while first > from && colours[first - 1] == MARK {
            first -= 1;
        }
        let Some(&[a, b, c, d]) = places.get(first..first + 4) else { return };
        out.extend(Spot::new(of, [a, b, c, d].map(Vec3::from), from..first));
        from = first + 4;
        next = from.next_multiple_of(4);
    }
}

/// The corners of a mesh that has not been handed over yet.
fn read(mesh: &Mesh) -> Option<(&[[f32; 3]], &[[u8; 4]])> {
    match (mesh.try_attribute(Mesh::ATTRIBUTE_POSITION), mesh.try_attribute(COLOUR_CODE)) {
        (Ok(VertexAttributeValues::Float32x3(places)), Ok(VertexAttributeValues::Unorm8x4(colours))) => Some((places, colours)),
        _ => None,
    }
}

/// Sorts what is near by distance and leaves the first `most`. Returns how far away the last shadow ends: at the first thing that has
/// to go without, so that a shadow fades away and never jumps when somebody else comes nearer.
fn choose(near: &mut Vec<(f32, Spot)>, most: usize) -> f32 {
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let end = near.get(most).map_or(REACH, |n| n.0);
    near.truncate(most);
    end
}

fn strength(far: f32, end: f32) -> f32 {
    let t = ((1.0 - far / end.max(0.1)) / 0.3).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One of the shader's list.
struct Shade {
    of: Entity,
    at: Vec3,
    axes: [Vec2; 2],
    strength: f32,
    picture: Picture,
    /// How a car stood when the picture was made: while it stands so, that is good.
    stood: Option<Affine3A>,
}
impl Shade {
    fn write(&self, to: &mut [UVec4]) {
        let bits = |v: Vec4| UVec4::from_array(v.to_array().map(f32::to_bits));
        let [wide, long] = self.axes.map(|a| a / a.length_squared());
        to[0] = bits(self.at.extend(self.strength));
        to[1] = bits(Vec4::new(wide.x, wide.y, long.x, long.y));
        to[2] = bits(Vec4::new(self.picture.low.x, self.picture.low.y, 1.0 / self.picture.cell.x, 1.0 / self.picture.cell.y));
        for (to, rows) in to[3..].iter_mut().zip(self.picture.rows.chunks_exact(4)) {
            *to = UVec4::from_slice(rows);
        }
    }
}

/// The shader's list, the strongest first; a strength of 0 ends it.
fn write(shades: &[Shade], to: &mut [UVec4; SHADES * SHADE_ROWS]) {
    for (shade, to) in shades.iter().zip(to.chunks_exact_mut(SHADE_ROWS)) {
        shade.write(to);
    }
    if let Some(end) = to.get_mut(shades.len() * SHADE_ROWS) {
        *end = UVec4::ZERO;
    }
}

/// What [`cast`] keeps from frame to frame, most of it only for the room.
#[derive(Default)]
struct Kept {
    frame: usize,
    /// What stood in each mesh when it was last written.
    seen: Vec<(Entity, Vec<Spot>)>,
    near: Vec<(f32, Spot)>,
    shades: Vec<Shade>,
    before: Vec<Shade>,
    faces: Faces,
}

type Bodies = Or<(With<FigureMesh>, With<AnimalMesh>, With<BeastMesh>, With<BirdMesh>, With<FarmMesh>, With<WildlifeMesh>, With<ZooMesh>)>;

fn cast(
    game: Res<Game>,
    view: Res<View>,
    fleet: Res<Fleet>,
    settings: Res<Settings>,
    meshes: Res<Assets<Mesh>>,
    bodies: Query<(Entity, &Mesh3d, Option<&FigureMesh>), Bodies>,
    cars: Query<(Entity, &GlobalTransform, &CarParts, &Built, &Visibility)>,
    riders: Query<&Rides, With<Seated>>,
    places: Query<&GlobalTransform>,
    mut kept: Local<Kept>,
    mut live: ResMut<Live>,
) {
    let most = [0, SHADES / 2, SHADES][settings.quality.min(2)];
    let Kept { frame, seen, near, shades, before, faces } = &mut *kept;
    *frame = frame.wrapping_add(1);
    std::mem::swap(shades, before);
    shades.clear();
    if most == 0 {
        return write(shades, &mut live.shades);
    }

    near.clear();
    let eye = view.eye;
    // What is well behind the camera throws nothing into the picture.
    let mut take = |spot: &Spot| {
        let far = spot.far(eye);
        if far < REACH && (spot.at - eye).dot(view.forward) > -6.0 {
            near.push((far, spot.clone()));
        }
    };
    for (entity, mesh, _) in &bodies {
        let i = seen.iter().position(|s| s.0 == entity).unwrap_or_else(|| {
            seen.push((entity, Vec::new()));
            seen.len() - 1
        });
        let there = &mut seen[i].1;
        // One that was not written anew is drawn as it was.
        if let Some((places, colours)) = meshes.get(&mesh.0).and_then(read) {
            there.clear();
            spots(entity, places, colours, there);
        }
        there.iter().for_each(&mut take);
    }
    for (entity, at, parts, _, visible) in &cars {
        if *visible != Visibility::Hidden
            && at.translation().distance_squared(eye) < 4.0 * REACH * REACH
            && let Ok(round) = places.get(parts.blob)
        {
            let quad = [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)].map(|(x, z)| round.transform_point(Vec3::new(x, 0.0, z)));
            Spot::new(entity, quad, 0..0).iter().for_each(&mut take);
        }
    }

    let end = choose(near, most);
    for (i, (far, spot)) in near.iter().enumerate() {
        let car = cars.get(spot.of).ok();
        let old = before.iter().filter(|s| s.of == spot.of && (car.is_some() || s.at.distance_squared(spot.at) < 0.5));
        let old = old.min_by(|a, b| a.at.distance_squared(spot.at).total_cmp(&b.at.distance_squared(spot.at)));
        let stands = car.and_then(|c| places.get(c.2.body).ok()).map(|t| t.affine());
        let rides = car.is_some_and(|c| fleet.models[c.3.model].bike.is_some());
        let turn = i >= LIVELY && !(*frame + i).is_multiple_of(4);
        let same = |old: &Shade| turn || stands.is_some() && !rides && old.stood == stands;
        let picture = match old {
            Some(old) if same(old) => Some(old.picture),
            _ => {
                faces.all.clear();
                if let Some((_, _, parts, built, _)) = car {
                    let model = &fleet.models[built.model];
                    faces.model(&model.vertices, stands.unwrap_or_default(), spot.at);
                    if let Some(bike) = &model.bike {
                        for (corners, part) in [&bike.front, &bike.wheels[0], &bike.wheels[1]].into_iter().zip(&parts.wheels) {
                            if let Ok(place) = places.get(*part) {
                                faces.model(corners, place.affine(), spot.at);
                            }
                        }
                    }
                } else if let Ok((_, mesh, whose)) = bodies.get(spot.of)
                    && let Some(mesh) = meshes.get(&mesh.0)
                    && let (Some((places, _)), Ok(Indices::U32(indices))) = (read(mesh), mesh.try_indices())
                {
                    faces.body(places, indices, spot);
                    if whose == Some(&FigureMesh::Player) && game.eye.own.is_some() {
                        // Whoever looks out of their own eyes is drawn without a head.
                        faces.limb(eye - spot.at - Vec3::Y * 0.05, eye - spot.at + Vec3::Y * 0.02, 0.11);
                    }
                }
                // On a bicycle, a motorbike or a horse.
                if rides || spot.axes[1].length() > 0.8 && car.is_none() {
                    let near = |r: &&Rides| (r.seat - spot.at).xz().length_squared() < 1.4 && (0.3..2.4).contains(&(r.seat.y - spot.at.y));
                    riders.iter().filter(near).for_each(|r| faces.rider(r, spot.at));
                }
                Picture::of(&faces.all).or(old.map(|old| old.picture))
            }
        };
        if let Some(picture) = picture {
            let strength = strength(*far, end);
            shades.push(Shade { of: spot.of, at: spot.at, axes: spot.axes, strength, picture, stood: stands });
        }
    }
    write(shades, &mut live.shades);
}

/// The beach is drawn by the water.
fn ashore(live: Res<Live>, mut shades: ResMut<oc_water::wants::Shades>) {
    shades.0 = live.shades;
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_figures::wants::Perch;

    /// What the shader reads for a place, given from where the thing stands; without the soft edge.
    fn dark(picture: &Picture, at: Vec3) -> bool {
        let cell = ((Fall::default().laid(at) - picture.low) / picture.cell).floor();
        let inside = cell.min_element() >= 0.0 && cell.max_element() < CELLS as f32;
        inside && (picture.rows[cell.y as usize] >> cell.x as u32) & 1 == 1
    }

    /// The ground where the ray through a height over the middle comes down.
    fn under(height: f32) -> Vec3 {
        let on = -Fall::default().slope * height;
        Vec3::new(on.x, 0.0, on.y)
    }

    /// A box from the ground up, its faces seen from outside.
    fn post(half: f32, high: f32) -> Faces {
        let (x, y, z) = (Vec3::X * half, Vec3::Y * high / 2.0, Vec3::Z * half);
        let mut faces = Faces::default();
        for (n, u, v) in [(x, -z, y), (-x, z, y), (y, x, -z), (-y, x, z), (z, x, y), (-z, -x, y)] {
            let on = [n - u - v, n + u - v, n + u + v, n - u + v].map(|p| p + y);
            faces.add([on[0], on[1], on[2]]);
            faces.add([on[0], on[2], on[3]]);
        }
        faces
    }

    fn spot(at: Vec3) -> Spot {
        Spot { of: Entity::PLACEHOLDER, at, axes: [Vec2::X * 0.5, Vec2::Y * 0.5], corners: 0..0 }
    }

    #[test]
    fn a_box_shows_the_sun_three_of_its_six_sides() {
        assert_eq!(post(0.5, 1.0).all.len(), 6);
    }

    #[test]
    fn a_post_throws_its_shadow_away_from_the_sun() {
        let picture = Picture::of(&post(0.2, 2.0).all).unwrap();
        assert!(dark(&picture, Vec3::ZERO) && dark(&picture, under(1.0)) && dark(&picture, under(1.95)));
        assert!(!dark(&picture, under(-0.8)), "not towards the sun");
        assert!(!dark(&picture, under(2.8)), "and no longer than the post is high");
        // On a wall half a metre of shadow behind it the rest of the shadow stands upright.
        assert!(dark(&picture, under(0.6) + Vec3::Y) && !dark(&picture, under(0.6) + Vec3::Y * 2.2));
        let long = picture.cell.y * 30.0;
        assert!((2.18..2.28).contains(&long), "{long}");
    }

    #[test]
    fn what_is_full_fills_all_but_the_edge() {
        let [a, b, c, d] = [(0.0, 0.0), (3.0, 0.0), (3.0, 6.0), (0.0, 6.0)].map(|(x, y)| Vec2::new(x, y));
        let picture = Picture::of(&[[a, b, c], [a, c, d]]).unwrap();
        assert!(picture.rows[0] == 0 && picture.rows[31] == 0);
        assert!(picture.rows[1..31].iter().all(|r| *r == 0x7fff_fffe), "{:x?}", picture.rows);
        assert_eq!(Picture::of(&[]), None);
    }

    #[test]
    fn a_cane_has_no_gaps() {
        let [a, b, c, d] = [(0.0, 0.0), (1.0, 1.0), (1.002, 1.0), (0.002, 0.0)].map(|(x, y)| Vec2::new(x, y));
        let picture = Picture::of(&[[a, b, c], [a, c, d]]).unwrap();
        assert!(picture.rows[1..31].iter().all(|r| (1..=2).contains(&r.count_ones())), "{:x?}", picture.rows);
    }

    #[test]
    fn bodies_are_told_apart_by_their_round_shadows() {
        let round = |x: f32| [(-0.3, -0.6), (-0.3, 0.6), (0.3, 0.6), (0.3, -0.6)].map(|(u, v)| [x + u, 0.03, 2.0 + v]);
        let (mut places, mut colours) = (Vec::new(), Vec::new());
        for (corners, at) in [(3, Some(5.0)), (5, Some(9.0)), (2, None)] {
            places.extend(vec![[at.unwrap_or(0.0), 1.0, 2.0]; corners]);
            colours.extend(vec![[90, 80, 70, 0]; corners]);
            if let Some(x) = at {
                places.extend(round(x));
                colours.extend([MARK; 4]);
            }
        }
        let mut found = Vec::new();
        spots(Entity::PLACEHOLDER, &places, &colours, &mut found);
        assert_eq!(found.iter().map(|s| s.corners.clone()).collect::<Vec<_>>(), [0..3, 7..12]);
        assert!(found[1].at.abs_diff_eq(Vec3::new(9.0, 0.0, 2.0), 1e-4), "{:?}", found[1]);
        assert!(found[1].axes[0].abs_diff_eq(Vec2::X * 0.3, 1e-4) && found[1].axes[1].abs_diff_eq(Vec2::Y * 0.6, 1e-4));
        // A round shadow that has shrunk to nothing under a jump throws none.
        assert_eq!(Spot::new(Entity::PLACEHOLDER, [Vec3::ZERO; 4], 0..0), None);
    }

    #[test]
    fn who_sits_in_a_car_beside_somebody_is_not_in_their_shadow() {
        let flat = |x: f32| [[x, 1.0, 0.0], [x, 1.0, 0.2], [x + 0.2, 1.0, 0.0]];
        let places = [flat(0.0), flat(6.0)].concat();
        let mut faces = Faces::default();
        faces.body(&places, &[0, 1, 2, 3, 4, 5], &Spot { corners: 0..6, ..spot(Vec3::ZERO) });
        assert_eq!(faces.all.len(), 1);
        faces.body(&places, &[0, 1, 2, 3, 4, 5], &Spot { corners: 3..6, ..spot(Vec3::X * 6.0) });
        assert_eq!(faces.all.len(), 2);
    }

    #[test]
    fn a_rider_is_in_the_shadow_of_the_horse() {
        let (hands, feet) = ([0.2, -0.2].map(|x| Vec3::new(x, 1.1, 0.5)), [0.3, -0.3].map(|x| Vec3::new(x, 0.4, 0.1)));
        let rides = Rides { pose: Perch::Astride, seat: Vec3::Y, turn: Quat::IDENTITY, hands, feet, torso_lean: 0.0 };
        let mut faces = Faces::default();
        faces.rider(&rides, Vec3::ZERO);
        let picture = Picture::of(&faces.all).unwrap();
        assert!(dark(&picture, under(1.25)) && dark(&picture, under(1.6)), "back and head");
        assert!(!dark(&picture, under(1.25) + Vec3::X) && !dark(&picture, under(2.2)));
    }

    #[test]
    fn the_nearest_go_first_and_the_last_ones_fade() {
        let mut near: Vec<_> = (1..=20).rev().map(|i| (i as f32, spot(Vec3::X * i as f32))).collect();
        let end = choose(&mut near, SHADES);
        assert_eq!((near.len(), near[0].0, end), (SHADES, 1.0, 17.0));
        assert!(strength(1.0, end) == 1.0 && strength(16.99, end) < 0.01 && strength(16.99, end) >= 0.0);
        assert!((1..17).all(|i| strength(i as f32, end) >= strength(i as f32 + 0.5, end)));
        // With room for all of them each goes on to the full distance.
        assert_eq!(choose(&mut near, SHADES), REACH);
        // A lorry is seen from farther away than a hen at the same place.
        let long = |half: f32| Spot { axes: [Vec2::X * half, Vec2::Y * half], ..spot(Vec3::X * 40.0) }.far(Vec3::ZERO);
        assert!(long(4.0) < 26.0 && long(0.1) > REACH);
    }

    #[test]
    fn the_beach_gets_the_same_list_as_the_city() {
        let mut app = App::new();
        app.init_resource::<Live>().init_resource::<oc_water::wants::Shades>().add_systems(PostUpdate, ashore);
        app.world_mut().resource_mut::<Live>().shades = std::array::from_fn(|i| UVec4::splat(i as u32 + 1));
        app.update();
        let shades = app.world().resource::<oc_water::wants::Shades>().0;
        assert!(shades == app.world().resource::<Live>().shades && shades[175] == UVec4::splat(176));
    }

    /// Bright light is toned down at night. A shadow that came before that was toned down with it: under a lamp a quarter was left.
    #[test]
    fn who_stands_under_a_street_lamp_has_a_shadow_at_their_feet() {
        let shader = include_str!("../assets/sky/retro.wesl");
        let at = |text: &str| {
            assert_eq!(shader.matches(text).count(), 1, "{text}");
            shader.find(text).unwrap()
        };
        let steps = [
            "light += spots(in.world, n);",
            "light *= mix(1.0, (1.15 - 0.15 * exp(1.0 - peak)) / peak, night);",
            "light *= under;",
            "var c = base * mix(light, vec3<f32>(1.0), glow);",
        ];
        assert!(steps.map(at).is_sorted(), "{:?}", steps.map(at));
        // In Low everybody keeps the round one.
        assert!(at("under = shade.y;") > at("if (rich > 0.5 && still) {"));
    }

    #[test]
    fn the_shader_reads_what_is_written_here() {
        for shader in [include_str!("../assets/sky/retro.wesl"), include_str!("../assets/water/water.wesl")] {
            assert!(shader.contains(&format!("shades: array<vec4<u32>, {}>;", SHADES * SHADE_ROWS)));
            assert!(shader.contains(&format!("const SHADES_END: u32 = {}u;", SHADES * SHADE_ROWS)));
            assert!(shader.contains(&format!("const SHADE_ROWS: u32 = {SHADE_ROWS}u;")));
        }
        assert_eq!(3 + CELLS / 4, SHADE_ROWS);

        let picture = Picture::of(&post(0.2, 2.0).all).unwrap();
        let Spot { of, at, axes, .. } = spot(Vec3::new(3.0, 0.5, -7.0));
        let shade = || Shade { of, at, axes, strength: 0.75, picture, stood: None };
        let mut list = [UVec4::MAX; SHADES * SHADE_ROWS];
        write(&[shade(), shade()], &mut list);
        assert_eq!(list[SHADE_ROWS].to_array().map(f32::from_bits), [3.0, 0.5, -7.0, 0.75]);
        assert_eq!(list[1].to_array().map(f32::from_bits), [2.0, 0.0, 0.0, 2.0], "one over the half axes");
        assert_eq!(list[3 + 4].to_array(), picture.rows[16..20]);
        assert_eq!(list[2 * SHADE_ROWS], UVec4::ZERO, "the list ends after the second");
        // All sixteen fill it to the end, and Low ends it at once.
        write(&std::array::from_fn::<_, SHADES, _>(|_| shade()), &mut list);
        assert!(list.chunks(SHADE_ROWS).all(|s| f32::from_bits(s[0].w) == 0.75));
        write(&[], &mut list);
        assert_eq!(list[0], UVec4::ZERO);
    }
}
