//! Shapes: the boxes a building is made of on its plot, in the plot's own frame (`u` along the front, `v` into the plot, `y` up),
//! with the places where somebody works or sleeps, and a walk over the boxes that says which of those places one can reach.
//!
//! Sizes follow the houses that exist: 0.2 m walls, 2.7 m ceilings, a 1.1 m by 2.15 m door (`oc-economy`'s `house.rs`), and the
//! same kinds of thing in the rooms. Every storey has the same plan: a hall with the front door, a room on each side of it, and a
//! back room with the stairs in its corners. Stairs are fifteen steps of 0.28 m, which is one storey of 2.9 m.

use crate::plots::{Plot, SETBACK};
use crate::shells::{Build, GARAGE_SLOTS, Roof, Shell, Use};
use glam::Vec2;
use std::collections::VecDeque;

pub const WALL: f32 = 0.2;
pub const HIGH: f32 = 2.7;
pub const SLAB: f32 = 0.2;
pub const STOREY: f32 = HIGH + SLAB;
pub const DOOR_W: f32 = 1.1;
pub const DOOR_H: f32 = 2.15;
/// The width of the hall, from wall to wall inside.
pub const HALL: f32 = 2.2;
/// From the inside of the front wall to the back wall of the front rooms.
pub const FRONT_ZONE: f32 = 4.4;
pub const STAIR_W: f32 = 0.9;
pub const STEPS: usize = 15;
pub const STEP_RUN: f32 = 0.28;
pub const RISE: f32 = STOREY / STEPS as f32;
/// The grid the walk uses, in metres. Thin walls are wide enough to be seen on it.
pub const CELL: f32 = 0.2;
/// The most a step up or down one may be.
pub const CLIMB: f32 = 0.2;
/// The head room a person needs on the grid.
pub const HEAD: f32 = 2.0;
/// Garage places: how far they go back from the front edge, and how high their walls are.
pub const GARAGE_DEEP: f32 = 5.5;
pub const GARAGE_HIGH: f32 = 2.5;
/// Stone walls along the sides, which stand over the plot's edge.
pub const BOUNDARY_HIGH: f32 = 1.8;
/// The walls of the workshop.
pub const WORKSHOP_HIGH: f32 = 2.6;

pub const WALL_C: u32 = 0xe9e5da;
pub const TRIM_C: u32 = 0x33383c;
pub const ROOF_C: u32 = 0x3b3f43;
pub const PITCHED_C: u32 = 0x5b7480;
pub const DOOR_C: u32 = 0x7a4a2c;
/// A pane of the city's own glass colours (`citymesh::is_pane`), so that it is drawn as glass and lit at night.
pub const GLASS_C: u32 = 0x3f6275;
pub const SILL_C: u32 = 0xc4bfb3;
pub const CEIL_C: u32 = 0xeeebe3;
pub const LAMP_C: u32 = 0xffe2a0;
pub const BRASS_C: u32 = 0xc9a94e;
pub const PANEL_C: u32 = 0x5e3a22;
pub const POST_C: u32 = 0x4a3a2c;
pub const SIGN_C: u32 = 0x2d5d8a;
pub const MIXER_C: u32 = 0x6b6f72;
pub const BRICK_C: u32 = 0x9a5a3c;
pub const STONE_C: u32 = 0x8d8a82;
pub const GARAGE_C: u32 = 0xa7a296;
pub const WOOD_C: u32 = 0x8b6a48;
pub const VAN_C: u32 = 0x2f6f6b;
pub const CRANE_C: u32 = 0xe0a030;
pub const WATER_C: u32 = 0x4f7f8f;
pub const RIM_C: u32 = 0xb9ad93;
pub const FLOOR_C: u32 = 0x9c8f7c;
/// The frames of the windows: white, so that they read against the plaster.
pub const FRAME_C: u32 = 0xf6f3ea;
pub const BED_C: u32 = 0x9b3d4a;
pub const RUG_C: u32 = 0x9c4a3e;
pub const GARAGE_DOOR_C: u32 = 0x8f8a7e;
/// The plaster of a house's outer walls, by plot: a small palette, so that the plots do not all look the same.
const PLASTER: [u32; 4] = [0xd8c7a6, 0xb9c9b5, 0xc9d3dc, 0xd9b8a0];
pub const FITTING_C: u32 = 0x6b5a48;
/// The sofa in the left room, and the sideboard in the right.
pub const SOFA_C: u32 = 0x3f6b8a;
pub const SIDEBOARD_C: u32 = 0x6b4f35;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// Floors and foundations: one can stand on them.
    Slab,
    /// A step of a stair: one can climb it.
    Stair,
    /// Walls of a house, its partitions, the lintels over doors, the walls of the garage and workshop.
    Wall,
    /// Stone walls along the plot's sides.
    Boundary,
    /// The site hoarding, taken down at the end.
    Hoarding,
    /// Things one walks round: beds, counters, the bar, the fridge, the cabinet, the shelves.
    Fitting,
    /// The van and the crane.
    Machine,
    /// The rim of a pool.
    Pool,
    /// The water in a pool: one does not walk in it.
    Water,
    /// A door leaf, which opens for whoever comes.
    Door,
    /// Glass in a window.
    Window,
    /// A roof, far above where one walks.
    Roof,
    /// Trim on a house: frames, sills, skirting, plinths, lamps, panels on a door, ceilings. One walks through it.
    Trim,
}

impl Role {
    /// Whether it stops somebody on foot, at the height of one's head.
    pub fn blocks(self) -> bool {
        !matches!(self, Role::Slab | Role::Stair | Role::Door | Role::Window | Role::Roof | Role::Water | Role::Trim)
    }
}

/// A box, from `min` to `max`, in (u, y, v).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub role: Role,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub colour: u32,
}

impl Part {
    fn new(role: Role, u: [f32; 2], y: [f32; 2], v: [f32; 2], colour: u32) -> Part {
        Part { role, min: [u[0], y[0], v[0]], max: [u[1], y[1], v[1]], colour }
    }
    pub fn centre(&self) -> [f32; 3] {
        [0, 1, 2].map(|i| (self.min[i] + self.max[i]) / 2.0)
    }
    /// Whether the box covers the point, in (u, v), with some slack.
    fn covers(&self, u: f32, v: f32, slack: f32) -> bool {
        u >= self.min[0] - slack && u <= self.max[0] + slack && v >= self.min[2] - slack && v <= self.max[2] + slack
    }
}

/// The parts of a building by what makes them: a stage of the work builds one of these at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tag {
    /// The site hoarding that goes round the plot, not at the driveway.
    Hoarding,
    /// The foundation slab and the walls of the ground floor.
    Ground,
    /// The walls and the floor of a storey above the ground: `1` or `2`.
    Storey(u8),
    /// The stairs up to the storey after this one: `0` for the first flight, `1` for the second.
    Stairs(u8),
    Roof,
    /// A garage place, by its slot in `GARAGE_SLOTS`.
    Garage(u8),
    Workshop,
    Pool,
    /// The stone wall on the left, the right or the back: `0`, `1`, `2`.
    Side(u8),
    /// Things put in the rooms of the ground floor.
    Fitting(Fit),
    /// The garden: the lawn, the path, the drive and the hedges. It is made last, once the house is done.
    Garden,
    /// The crew's scaffold for a storey: the deck band round the house at its floor, and the stair tower at the corner. Taken down
    /// after the roof: `1` for the deck at the first floor above the ground, `2` for the next.
    Scaffold(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fit {
    Bed,
    Wardrobe,
    Fridge,
    Cabinet,
    Counter,
    Till,
    Bar,
    Dance,
    Shelves,
    Table,
    Chair,
    Stool,
    Sofa,
    Sideboard,
    /// A ceiling light or a lamp by a door: fitted last, hung from the ceiling or fixed to the wall beside it.
    Light,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub tag: Tag,
    pub part: Part,
}

/// A place somebody goes to, on the plot: where a person stands, and which storey.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub u: f32,
    pub v: f32,
    pub storey: u8,
}

/// Where the front wall of the shell stands, in the plot's `v`: its outer face.
pub fn front_v(plot: &Plot) -> f32 {
    -plot.deep / 2.0 + SETBACK
}

/// The walls, floors, stairs and fittings of a build on the plot, each tagged by what it is part of, and the places in it.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub pieces: Vec<Piece>,
    pub places: Vec<Place>,
    /// The rooms of a house, on every storey, for the light, the rain and the sound indoors.
    pub spaces: Vec<Space>,
}

/// A room of a built house in the world: its corners on the ground and its heights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// `hall`, `left room`, `right room` or `back room`.
    pub name: &'static str,
    pub storey: u8,
    pub usage: Use,
    pub low: Vec2,
    pub high: Vec2,
    pub floor: f32,
    pub ceiling: f32,
}

/// The corners of a box of the plot, in the world, from its own `u` and `v`.
fn world_box(plot: &Plot, u: [f32; 2], v: [f32; 2]) -> (Vec2, Vec2) {
    [(u[0], v[0]), (u[1], v[0]), (u[0], v[1]), (u[1], v[1])]
        .into_iter()
        .map(|(u, v)| plot.at(u, v))
        .fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(low, high), c| (low.min(c), high.max(c)))
}

impl Shape {
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        self.pieces.iter().map(|p| &p.part)
    }
    pub fn place(&self, name: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.name == name)
    }
}

fn push(out: &mut Vec<Piece>, tag: Tag, part: Part) {
    out.push(Piece { tag, part });
}

/// A wall along `v` (a partition or a side), with openings along `v`, each with a door leaf and a lintel over it.
#[allow(clippy::too_many_arguments)]
fn wall_along_v(out: &mut Vec<Piece>, tag: Tag, u: [f32; 2], v: [f32; 2], y: [f32; 2], gaps: &[[f32; 2]], colour: u32, door: bool) {
    let mut at = v[0];
    for g in gaps {
        push(out, tag, Part::new(Role::Wall, u, [y[0], y[1]], [at, g[0]], colour));
        at = g[1];
    }
    push(out, tag, Part::new(Role::Wall, u, [y[0], y[1]], [at, v[1]], colour));
    for g in gaps {
        push(out, tag, Part::new(Role::Wall, u, [y[0] + DOOR_H, y[1]], *g, colour));
        if door {
            let mid = (u[0] + u[1]) / 2.0;
            push(out, tag, Part::new(Role::Door, [mid - 0.03, mid + 0.03], [y[0], y[0] + DOOR_H], *g, DOOR_C));
        }
    }
}

/// A wall along `u` (the front or back), with openings along `u`.
#[allow(clippy::too_many_arguments)]
fn wall_along_u(out: &mut Vec<Piece>, tag: Tag, v: [f32; 2], u: [f32; 2], y: [f32; 2], gaps: &[[f32; 2]], colour: u32, door: bool) {
    let mut at = u[0];
    for g in gaps {
        push(out, tag, Part::new(Role::Wall, [at, g[0]], [y[0], y[1]], v, colour));
        at = g[1];
    }
    push(out, tag, Part::new(Role::Wall, [at, u[1]], [y[0], y[1]], v, colour));
    for g in gaps {
        push(out, tag, Part::new(Role::Wall, [g[0], g[1]], [y[0] + DOOR_H, y[1]], v, colour));
        if door {
            let mid = (v[0] + v[1]) / 2.0;
            push(out, tag, Part::new(Role::Door, *g, [y[0], y[0] + DOOR_H], [mid - 0.03, mid + 0.03], DOOR_C));
        }
    }
}

/// An interior door drawn open: the leaf is swung back flat against the partition on the room side, hinged at the jamb,
/// so the doorway itself is clear for the walker and for the camera. `face` is its thin `u` range, `v` the wall span.
fn open_leaf_v(out: &mut Vec<Piece>, tag: Tag, face: [f32; 2], v: [f32; 2], g: [f32; 2], y0: f32) {
    let (a, b) = if v[1] - g[1] >= 0.5 { (g[1], (g[1] + DOOR_W).min(v[1])) } else { ((g[0] - DOOR_W).max(v[0]), g[0]) };
    push(out, tag, Part::new(Role::Door, face, [y0, y0 + DOOR_H], [a, b], DOOR_C));
}

/// The same for a wall along `u`: `face` is the thin `v` range, `u` the wall span.
fn open_leaf_u(out: &mut Vec<Piece>, tag: Tag, face: [f32; 2], u: [f32; 2], g: [f32; 2], y0: f32) {
    let (a, b) = if u[1] - g[1] >= 0.5 { (g[1], (g[1] + DOOR_W).min(u[1])) } else { ((g[0] - DOOR_W).max(u[0]), g[0]) };
    push(out, tag, Part::new(Role::Door, [a, b], [y0, y0 + DOOR_H], face, DOOR_C));
}

/// The floor of a storey: the inner rectangle `[u0, u1, v0, v1]`, without the holes of the stairs.
fn minus(r: [f32; 4], h: [f32; 4]) -> Vec<[f32; 4]> {
    let overlaps = h[0] < r[1] && r[0] < h[1] && h[2] < r[3] && r[2] < h[3];
    if !overlaps {
        return vec![r];
    }
    let mut out = Vec::new();
    if h[3] < r[3] {
        out.push([r[0], r[1], h[3], r[3]]);
    }
    if r[2] < h[2] {
        out.push([r[0], r[1], r[2], h[2]]);
    }
    let (v0, v1) = (h[2].max(r[2]), h[3].min(r[3]));
    if r[0] < h[0] {
        out.push([r[0], h[0], v0, v1]);
    }
    if h[1] < r[1] {
        out.push([h[1], r[1], v0, v1]);
    }
    out
}

/// The stair footprints: `A` climbs from the ground floor to the first storey, `B` from the first to the second.
fn stair_footprint(iu0: f32, iu1: f32, b0: f32, which: u8) -> [f32; 4] {
    let run = STEPS as f32 * STEP_RUN;
    if which == 0 { [iu0, iu0 + STAIR_W, b0, b0 + run] } else { [iu1 - STAIR_W, iu1, b0, b0 + run] }
}

/// Everything a build puts on the plot.
pub fn shape(plot: &Plot, build: &Build) -> Shape {
    let mut pieces = Vec::new();
    let mut places = Vec::new();
    let mut spaces = Vec::new();
    let (cw, cd) = (plot.wide, plot.deep);
    // The back wall of the shell: where the back garden starts. Without a shell nothing stands there, so the default depth is used.
    let vb = front_v(plot) + build.shell.unwrap_or(Shell::S).size().1;
    if let Some(shell) = build.shell {
        house(plot, shell, build, &mut pieces, &mut places, &mut spaces);
    }
    // Garage places: side walls, the back wall and a roof, open at the front.
    for (i, (sign, a, b)) in GARAGE_SLOTS.iter().enumerate().take(build.garages as usize) {
        let (u0, u1) = if *sign > 0.0 { (*a, *b) } else { (-*b, -*a) };
        let v = [-cd / 2.0 + 0.5, -cd / 2.0 + 0.5 + GARAGE_DEEP];
        let tag = Tag::Garage(i as u8);
        push(&mut pieces, tag, Part::new(Role::Wall, [u0, u0 + WALL], [0.0, GARAGE_HIGH], v, GARAGE_C));
        push(&mut pieces, tag, Part::new(Role::Wall, [u1 - WALL, u1], [0.0, GARAGE_HIGH], v, GARAGE_C));
        push(&mut pieces, tag, Part::new(Role::Wall, [u0, u1], [0.0, GARAGE_HIGH], [v[1] - WALL, v[1]], GARAGE_C));
        push(&mut pieces, tag, Part::new(Role::Roof, [u0, u1], [GARAGE_HIGH, GARAGE_HIGH + SLAB], v, ROOF_C));
        // The open front of the garage has a beam across the top and a garage door under it, so that it reads as a garage.
        push(&mut pieces, tag, Part::new(Role::Trim, [u0, u1], [GARAGE_HIGH - 0.3, GARAGE_HIGH], [v[0], v[0] + 0.2], TRIM_C));
        // A roller door of five slats, flush with the front of the opening, so that it reads as a door and not a grey plane.
        for k in 0..5 {
            let y = 0.05 + k as f32 * 0.5;
            push(&mut pieces, tag, Part::new(Role::Trim, [u0 + WALL, u1 - WALL], [y, y + 0.42], [v[0] - 0.02, v[0] + 0.04], GARAGE_DOOR_C));
        }
        places.push(Place { name: format!("garage {}", i + 1), u: (u0 + u1) / 2.0, v: v[0] + 2.0, storey: 0 });
    }
    // The stone walls on the sides and at the back, which never close the driveway.
    {
        let sides = [
            (build.walls.left, [-cw / 2.0, -cw / 2.0 + WALL], [-cd / 2.0, cd / 2.0]),
            (build.walls.right, [cw / 2.0 - WALL, cw / 2.0], [-cd / 2.0, cd / 2.0]),
        ];
        for (i, (on, u, v)) in sides.into_iter().enumerate() {
            if on {
                push(&mut pieces, Tag::Side(i as u8), Part::new(Role::Boundary, u, [0.0, BOUNDARY_HIGH], v, STONE_C));
            }
        }
        if build.walls.back {
            push(
                &mut pieces,
                Tag::Side(2),
                Part::new(Role::Boundary, [-cw / 2.0, cw / 2.0], [0.0, BOUNDARY_HIGH], [cd / 2.0 - WALL, cd / 2.0], STONE_C),
            );
        }
    }
    if build.workshop {
        workshop(plot, vb, &mut pieces, &mut places);
    }
    if build.pool {
        pool(vb, &mut pieces, &mut places);
    }
    // The garden is the last work on a house: the hedges along the sides that have no wall, then the lawn, the path and the drive.
    if let Some(shell) = build.shell {
        for part in crate::frame::hedges(plot, [build.walls.left, build.walls.right]).into_iter().chain(crate::frame::garden(
            plot,
            shell,
            build.garages,
        )) {
            push(&mut pieces, Tag::Garden, part);
        }
    }
    // A light holds to the ceiling or the wall it hangs from. Where nothing does (over the stair well, or where the stair comes
    // through the ceiling), it is not put up at all: a lamp in the air is a fault of the shape.
    let keep: Vec<bool> = (0..pieces.len())
        .map(|i| !matches!(pieces[i].tag, Tag::Fitting(Fit::Light)) || crate::stages::holders(i, &pieces).is_some())
        .collect();
    let mut k = keep.iter();
    pieces.retain(|_| *k.next().unwrap_or(&true));
    Shape { pieces, places, spaces }
}

/// The frame round a window of a storey and its sill, on the outer face `face` of a wall. `dir` is -1 at the front, where the
/// frame stands out towards the street, and 1 at the back. The glass is 1.0 m wide and 1.0 m high, from 0.9 m above the floor.
fn window_frame(out: &mut Vec<Piece>, tag: Tag, x: f32, y0: f32, face: f32, dir: f32) {
    let (out_v, back_v) = if dir < 0.0 { (face - 0.05, face + 0.02) } else { (face - 0.02, face + 0.05) };
    let frame = |u: [f32; 2], y: [f32; 2]| Part::new(Role::Trim, u, y, [out_v, back_v], FRAME_C);
    push(out, tag, frame([x - 0.66, x - 0.6], [y0 + 0.84, y0 + 1.96]));
    push(out, tag, frame([x + 0.6, x + 0.66], [y0 + 0.84, y0 + 1.96]));
    push(out, tag, frame([x - 0.66, x + 0.66], [y0 + 1.9, y0 + 1.96]));
    // The sill projects further, and is pale stone.
    let sill_v = if dir < 0.0 { [face - 0.05, face + 0.02] } else { [face - 0.02, face + 0.12] };
    push(out, tag, Part::new(Role::Trim, [x - 0.76, x + 0.76], [y0 + 0.8, y0 + 0.9], sill_v, SILL_C));
}

/// A window in a side wall, at `c` along the front: the same glass and frame as the front windows, with the axes turned.
fn side_window(out: &mut Vec<Piece>, tag: Tag, c: f32, y0: f32, face: f32, dir: f32) {
    let glass_u = if dir < 0.0 { [face - 0.02, face] } else { [face, face + 0.02] };
    push(out, tag, Part::new(Role::Window, glass_u, [y0 + 0.9, y0 + 1.9], [c - 0.5, c + 0.5], GLASS_C));
    let (out_u, back_u) = if dir < 0.0 { (face - 0.05, face + 0.02) } else { (face - 0.02, face + 0.05) };
    let frame = |v: [f32; 2], y: [f32; 2]| Part::new(Role::Trim, [out_u, back_u], y, v, FRAME_C);
    push(out, tag, frame([c - 0.56, c - 0.5], [y0 + 0.84, y0 + 1.96]));
    push(out, tag, frame([c + 0.5, c + 0.56], [y0 + 0.84, y0 + 1.96]));
    push(out, tag, frame([c - 0.56, c + 0.56], [y0 + 1.9, y0 + 1.96]));
    let sill_u = if dir < 0.0 { [face - 0.05, face + 0.02] } else { [face - 0.02, face + 0.12] };
    push(out, tag, Part::new(Role::Trim, sill_u, [y0 + 0.8, y0 + 0.9], [c - 0.66, c + 0.66], SILL_C));
}

/// The plaster of the outer walls of a plot's house: one of the palette, by the plot's name.
fn plaster(plot: &Plot) -> u32 {
    let h = plot.id.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(usize::from(b)));
    PLASTER[h % PLASTER.len()]
}

fn house(plot: &Plot, shell: Shell, build: &Build, out: &mut Vec<Piece>, places: &mut Vec<Place>, spaces: &mut Vec<Space>) {
    let (w, d) = shell.size();
    let wall = plaster(plot);
    let (hw, vf) = (w / 2.0, front_v(plot));
    let vb = vf + d;
    let (iu0, iu1, iv0, iv1) = (-hw + WALL, hw - WALL, vf + WALL, vb - WALL);
    let hall = HALL / 2.0;
    let fz = iv0 + FRONT_ZONE;
    let b0 = fz + WALL;
    let storeys = build.floors + 1;
    let top = storeys as f32 * STOREY;
    let front_gap = [-DOOR_W / 2.0, DOOR_W / 2.0];
    let room_gap = [iv0 + 0.6, iv0 + 0.6 + DOOR_W];
    let win = hw - 1.2;

    for s in 0..storeys {
        let y0 = s as f32 * STOREY;
        let y = [y0, y0 + HIGH];
        let tag = if s == 0 { Tag::Ground } else { Tag::Storey(s) };
        // Outer walls: the front has the door on the ground floor, and a window either side on every storey.
        let front_door: &[[f32; 2]] = if s == 0 { std::slice::from_ref(&front_gap) } else { &[] };
        wall_along_u(out, tag, [vf, vf + WALL], [-hw, hw], y, front_door, wall, s == 0);
        wall_along_u(out, tag, [vb - WALL, vb], [-hw, hw], y, &[], wall, false);
        wall_along_v(out, tag, [-hw, -hw + WALL], [vf, vb], y, &[], wall, false);
        wall_along_v(out, tag, [hw - WALL, hw], [vf, vb], y, &[], wall, false);
        // The slab of the storey above stops inside the outer walls, so the band between this wall's top and that floor is closed here.
        if s + 1 < storeys {
            let band = [y0 + HIGH, y0 + STOREY];
            wall_along_u(out, tag, [vf, vf + WALL], [-hw, hw], band, &[], wall, false);
            wall_along_u(out, tag, [vb - WALL, vb], [-hw, hw], band, &[], wall, false);
            wall_along_v(out, tag, [-hw, -hw + WALL], [vf, vb], band, &[], wall, false);
            wall_along_v(out, tag, [hw - WALL, hw], [vf, vb], band, &[], wall, false);
        }
        // Three windows across the front of each floor above the ground; on the ground floor two, either side of the door.
        let across = if s == 0 { vec![-win, win] } else { vec![-win, 0.0, win] };
        for x in across {
            push(out, tag, Part::new(Role::Window, [x - 0.6, x + 0.6], [y0 + 0.9, y0 + 1.9], [vf - 0.02, vf], GLASS_C));
            push(out, tag, Part::new(Role::Window, [x - 0.6, x + 0.6], [y0 + 0.9, y0 + 1.9], [vb, vb + 0.02], GLASS_C));
            window_frame(out, tag, x, y0, vf, -1.0);
            window_frame(out, tag, x, y0, vb, 1.0);
        }
        // The side walls have a window in each front room, on every storey. The back room's sides hold the stairs.
        let c = iv0 + 3.0;
        side_window(out, tag, c, y0, -hw, -1.0);
        side_window(out, tag, c, y0, hw, 1.0);
        // Partitions: the hall's two sides with a door each into the front rooms, and the back wall of the front rooms with its door.
        // Interior doors stand open, leaves flat against the partition on the room side; the front door stays shut.
        wall_along_v(out, tag, [-hall - WALL, -hall], [iv0, fz], y, &[room_gap], tones(Room::Left).0, false);
        open_leaf_v(out, tag, [-hall, -hall + 0.06], [iv0, fz], room_gap, y0);
        wall_along_v(out, tag, [hall, hall + WALL], [iv0, fz], y, &[room_gap], tones(Room::Right).0, false);
        open_leaf_v(out, tag, [hall - 0.06, hall], [iv0, fz], room_gap, y0);
        wall_along_u(out, tag, [fz, fz + WALL], [-hw, hw], y, &[front_gap], tones(Room::Back).0, false);
        // The back-room face: on the hall side the leaf would run into the end of the hall partitions.
        open_leaf_u(out, tag, [fz + WALL, fz + WALL + 0.06], [-hw + WALL, hw - WALL], front_gap, y0);
        // The slab under the storey, with the holes for the stairs that come up through it.
        if s == 0 {
            for (room, r) in by_room(&[[iu0, iu1, iv0, iv1]], [iu0, iu1], [iv0, iv1], hall, fz) {
                push(out, Tag::Ground, Part::new(Role::Slab, [r[0], r[1]], [-SLAB, 0.0], [r[2], r[3]], tones(room).1));
            }
        } else {
            let hole = if s == 1 {
                Some(stair_footprint(iu0, iu1, b0, 0))
            } else if s == 2 {
                Some(stair_footprint(iu0, iu1, b0, 1))
            } else {
                None
            };
            let mut rects = vec![[iu0, iu1, iv0, iv1]];
            if let Some(h) = hole {
                rects = minus([iu0, iu1, iv0, iv1], h);
            }
            for (room, r) in by_room(&rects, [iu0, iu1], [iv0, iv1], hall, fz) {
                push(out, tag, Part::new(Role::Slab, [r[0], r[1]], [y0 - SLAB, y0], [r[2], r[3]], tones(room).1));
            }
        }
        // The roof of the top storey is the slab above it, added below with the roof.
    }
    // The front step, a path to it from the pavement, and a letter box by the door.
    push(out, Tag::Ground, Part::new(Role::Slab, [-0.7, 0.7], [0.0, 0.15], [vf - 0.8, vf], STONE_C));
    push(out, Tag::Ground, Part::new(Role::Trim, [-0.45, 0.45], [0.0, 0.03], [-plot.deep / 2.0, vf - 0.8], STONE_C));
    // The letter box is fixed to the door's leaf, flush with its outer face.
    push(out, Tag::Ground, Part::new(Role::Trim, [0.25, 0.45], [1.0, 1.1], [vf + 0.02, vf + 0.07], BRASS_C));
    // A small roof over the front door, on two brackets against the wall, so that the door reads from the street.
    push(out, Tag::Ground, Part::new(Role::Roof, [-0.95, 0.95], [2.35, 2.5], [vf - 0.9, vf + 0.02], ROOF_C));
    // The brackets are walls in little: they carry the roof, and the roof holds to them.
    push(out, Tag::Ground, Part::new(Role::Wall, [-0.95, -0.85], [1.9, 2.35], [vf - 0.05, vf + 0.02], TRIM_C));
    push(out, Tag::Ground, Part::new(Role::Wall, [0.85, 0.95], [1.9, 2.35], [vf - 0.05, vf + 0.02], TRIM_C));
    // Stairs: the first flight rises from the ground floor in the back room's left corner; the second in the right corner from the first storey.
    if build.floors >= 1 {
        let f = stair_footprint(iu0, iu1, b0, 0);
        for k in 1..=STEPS {
            let (v0, v1) = (b0 + (k - 1) as f32 * STEP_RUN, b0 + k as f32 * STEP_RUN);
            push(out, Tag::Stairs(0), Part::new(Role::Stair, [f[0], f[1]], [0.0, k as f32 * RISE], [v0, v1], FLOOR_C));
        }
    }
    if build.floors >= 2 {
        let f = stair_footprint(iu0, iu1, b0, 1);
        for k in 1..=STEPS {
            let (v0, v1) = (b0 + (k - 1) as f32 * STEP_RUN, b0 + k as f32 * STEP_RUN);
            push(out, Tag::Stairs(1), Part::new(Role::Stair, [f[0], f[1]], [STOREY, STOREY + k as f32 * RISE], [v0, v1], FLOOR_C));
        }
    }
    // Roof: flat, or stepped in four layers to read as pitched.
    let tag = Tag::Roof;
    // The slab reaches the fascia round its edge (below), so that the fascia is fixed to it.
    let (ou, ov) = (hw + 0.45, [vf - 0.05, vb + 0.45]);
    match build.roof {
        Some(Roof::Flat) => push(out, tag, Part::new(Role::Roof, [-ou, ou], [top - SLAB, top], ov, ROOF_C)),
        Some(Roof::Pitched) => {
            // The ceiling of the top storey, as under a flat roof: without it the pitched layers leave a gap over the walls.
            push(out, tag, Part::new(Role::Roof, [-ou, ou], [top - SLAB, top], ov, CEIL_C));
            for k in 0..4 {
                let inset = 0.5 * k as f32;
                let y = top + 0.4 * k as f32;
                push(
                    out,
                    tag,
                    Part::new(
                        Role::Roof,
                        [-hw - 0.4 + inset, hw + 0.4 - inset],
                        [y, y + 0.4],
                        [vf - 0.4 + inset, vb + 0.4 - inset],
                        PITCHED_C,
                    ),
                );
            }
        }
        None => {}
    }
    let frame = Frame {
        hw,
        vf,
        vb,
        iu: [iu0, iu1],
        iv: [iv0, iv1],
        b0,
        hall,
        storeys: storeys as usize,
        top,
        stairs: [stair_footprint(iu0, iu1, b0, 0), stair_footprint(iu0, iu1, b0, 1)],
        fz,
    };
    trim(out, &frame);
    // Places, and the fittings on the ground floor.
    let lw = [-hw + WALL, -hall - WALL];
    let rw = [hall + WALL, hw - WALL];
    places.push(Place { name: "front door".into(), u: 0.0, v: vf - 0.6, storey: 0 });
    places.push(Place { name: "hall".into(), u: 0.0, v: iv0 + 2.5, storey: 0 });
    // The foot of the first flight, just inside the back room: the stairs climb from here in the direction of the room.
    let foot = stair_footprint(iu0, iu1, b0, 0);
    places.push(Place { name: "stairs foot 0".into(), u: (foot[0] + foot[1]) / 2.0, v: b0 + 0.4, storey: 0 });
    // The rooms in the world, for the light and the sound: the hall, the two front rooms and the back room, on each storey.
    let usage = build.fitting.unwrap_or(if build.store { Use::Shop } else { Use::Home });
    let rooms = [
        ("hall", [-hall, hall], [iv0, b0]),
        ("left room", lw, [iv0, fz]),
        ("right room", rw, [iv0, fz]),
        ("back room", [iu0, iu1], [b0, iv1]),
    ];
    for s in 0..storeys {
        let (floor, ceiling) = (s as f32 * STOREY, s as f32 * STOREY + HIGH);
        for (name, u, v) in rooms {
            let (low, high) = world_box(plot, u, v);
            spaces.push(Space { name, storey: s, usage, low, high, floor, ceiling });
        }
        places.push(Place { name: format!("left room {s}"), u: (lw[0] + lw[1]) / 2.0, v: iv0 + 3.0, storey: s });
        places.push(Place { name: format!("right room {s}"), u: (rw[0] + rw[1]) / 2.0, v: iv0 + 3.0, storey: s });
        places.push(Place { name: format!("back room {s}"), u: 0.0, v: b0 + 2.5, storey: s });
    }
    if let Some(usage) = build.fitting {
        fittings(usage, build.store, [iu0, iu1, iv0, iv1, fz, b0, hall, hw], out, places);
        let upper = [iu0, iu1, iv0, iv1, fz, b0, hall, hw];
        match usage {
            Use::Home => upper_home(out, places, storeys, upper),
            Use::Shop => upper_shop(out, places, storeys, upper),
            Use::Club => upper_club(out, places, storeys, upper),
        }
    } else if build.store {
        store(build.store, [iu0, iu1, iv0, iv1, fz, b0, hall, hw], out, places);
    }
}

/// The measures of a house that its trim is set by.
struct Frame {
    hw: f32,
    vf: f32,
    vb: f32,
    /// The inner rectangle of the walls, in `u` and `v`.
    iu: [f32; 2],
    iv: [f32; 2],
    b0: f32,
    hall: f32,
    storeys: usize,
    top: f32,
    /// The footprints of the first and of the second flight of stairs.
    stairs: [[f32; 4]; 2],
    /// The back of the front rooms, where the back room starts.
    fz: f32,
}

/// The rooms of a house that have a tone of their own: the hall keeps the plain walls, and each other room has its own walls, floor and ceiling.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Room {
    Hall,
    Left,
    Right,
    Back,
}

/// The wall, floor and ceiling colours of a room.
fn tones(room: Room) -> (u32, u32, u32) {
    match room {
        Room::Hall => (WALL_C, WOOD_C, CEIL_C),
        Room::Left => (0x9dc7b0, 0x6b5a48, 0xf3f8f2),
        Room::Right => (0xf4c7a1, 0xb89868, 0xfffbf4),
        Room::Back => (0xc2d7ec, 0x5f7fa3, 0xf0f5fb),
    }
}

/// The inside of a house split by room, as `[u0, u1, v0, v1]` rectangles that cover it without overlap. A partition belongs to the
/// room on its side, and the back wall of the front rooms to the back room.
fn room_areas(iu: [f32; 2], iv: [f32; 2], hall: f32, fz: f32) -> [(Room, [f32; 4]); 4] {
    [
        (Room::Left, [iu[0], -hall, iv[0], fz]),
        (Room::Hall, [-hall, hall, iv[0], fz]),
        (Room::Right, [hall, iu[1], iv[0], fz]),
        (Room::Back, [iu[0], iu[1], fz, iv[1]]),
    ]
}

/// The pieces of some rectangles, each with the room it lies in.
fn by_room(rects: &[[f32; 4]], iu: [f32; 2], iv: [f32; 2], hall: f32, fz: f32) -> Vec<(Room, [f32; 4])> {
    let mut out = Vec::new();
    for r in rects {
        for (room, c) in room_areas(iu, iv, hall, fz) {
            let x = [r[0].max(c[0]), r[1].min(c[1]), r[2].max(c[2]), r[3].min(c[3])];
            if x[0] < x[1] && x[2] < x[3] {
                out.push((room, x));
            }
        }
    }
    out
}

/// What makes a house look built: a stone plinth, a fascia round the roof, a lamp and panels on the front door, plaster ceilings, skirting
/// boards on every storey and a light in each room. Trim walks through, so it never fences anybody in.
fn trim(out: &mut Vec<Piece>, f: &Frame) {
    let (hw, vf, vb) = (f.hw, f.vf, f.vb);
    let [iu0, iu1] = f.iu;
    let [iv0, iv1] = f.iv;
    let g = [-DOOR_W / 2.0, DOOR_W / 2.0];
    let ground = Tag::Ground;
    // The plinth round the ground floor, open at the door.
    let plinth = |u: [f32; 2], v: [f32; 2]| Part::new(Role::Trim, u, [0.0, 0.45], v, STONE_C);
    push(out, ground, plinth([-hw - 0.05, g[0]], [vf - 0.05, vf + 0.02]));
    push(out, ground, plinth([g[1], hw + 0.05], [vf - 0.05, vf + 0.02]));
    push(out, ground, plinth([-hw - 0.05, hw + 0.05], [vb - 0.02, vb + 0.05]));
    push(out, ground, plinth([-hw - 0.05, -hw + 0.02], [vf - 0.02, vb + 0.02]));
    push(out, ground, plinth([hw - 0.02, hw + 0.05], [vf - 0.02, vb + 0.02]));
    // Panels on the outside of the front door, a brass handle, and a lamp on a post by the door.
    let face = vf + 0.07;
    let panel = |u: [f32; 2], y: [f32; 2]| Part::new(Role::Trim, u, y, [face - 0.035, face], PANEL_C);
    push(out, ground, panel([g[0] + 0.12, g[1] - 0.12], [1.2, DOOR_H - 0.2]));
    push(out, ground, panel([g[0] + 0.12, g[1] - 0.12], [0.14, 1.0]));
    push(out, ground, Part::new(Role::Trim, [g[1] - 0.2, g[1] - 0.14], [0.98, 1.08], [face - 0.05, face], BRASS_C));
    // A lamp on the wall by the door, its head flush with the wall, so that nothing of the house stands out past the front.
    let post = g[1] + 0.8;
    push(out, Tag::Fitting(Fit::Light), Part::new(Role::Trim, [post - 0.16, post + 0.16], [2.3, 2.5], [vf - 0.05, vf + 0.05], LAMP_C));
    // A fascia round the roof, outside the walls, so that the edge reads as a roof and not as a box.
    let (y, t) = ([f.top - 0.3, f.top], 0.06);
    let (ou, ov) = (hw + 0.45, [vf - 0.05, vb + 0.45]);
    push(out, Tag::Roof, Part::new(Role::Trim, [-ou, ou], y, [ov[0], ov[0] + t], TRIM_C));
    push(out, Tag::Roof, Part::new(Role::Trim, [-ou, ou], y, [ov[1] - t, ov[1]], TRIM_C));
    push(out, Tag::Roof, Part::new(Role::Trim, [-ou, -ou + t], y, ov, TRIM_C));
    push(out, Tag::Roof, Part::new(Role::Trim, [ou - t, ou], y, ov, TRIM_C));
    // The lights and the plaster of each storey: the ceiling is the underside of the slab above, and the skirting goes round the walls.
    let lw = [-hw + WALL, -f.hall - WALL];
    let rw = [f.hall + WALL, hw - WALL];
    for s in 0..f.storeys {
        let y0 = s as f32 * STOREY;
        let tag = if s == 0 { Tag::Ground } else { Tag::Storey(s as u8) };
        // The slab above a storey has the stairs' holes in it: the first in the ceiling of the ground floor, the second in the first's.
        let mut rects = vec![[iu0, iu1, iv0, iv1]];
        let hole = if s == 0 && f.storeys > 1 {
            Some(f.stairs[0])
        } else if s == 1 && f.storeys > 2 {
            Some(f.stairs[1])
        } else {
            None
        };
        if let Some(h) = hole {
            rects = minus([iu0, iu1, iv0, iv1], h);
        }
        for (room, r) in by_room(&rects, f.iu, f.iv, f.hall, f.fz) {
            push(out, tag, Part::new(Role::Trim, [r[0], r[1]], [y0 + HIGH - 0.05, y0 + HIGH], [r[2], r[3]], tones(room).2));
        }
        let skirt = |u: [f32; 2], v: [f32; 2]| Part::new(Role::Trim, u, [y0, y0 + 0.12], v, WOOD_C);
        push(out, tag, skirt([iu0, iu0 + 0.02], [iv0, iv1]));
        push(out, tag, skirt([iu1 - 0.02, iu1], [iv0, iv1]));
        push(out, tag, skirt([iu0, iu1], [iv1 - 0.02, iv1]));
        if s == 0 {
            push(out, tag, skirt([iu0, g[0]], [iv0, iv0 + 0.02]));
            push(out, tag, skirt([g[1], iu1], [iv0, iv0 + 0.02]));
        } else {
            push(out, tag, skirt([iu0, iu1], [iv0, iv0 + 0.02]));
        }
        // A light in each room, a small box on the ceiling.
        let bulb =
            |u: f32, v: f32| Part::new(Role::Trim, [u - 0.16, u + 0.16], [y0 + HIGH - 0.2, y0 + HIGH - 0.05], [v - 0.16, v + 0.16], LAMP_C);
        let (lmid, rmid) = ((lw[0] + lw[1]) / 2.0, (rw[0] + rw[1]) / 2.0);
        let light = Tag::Fitting(Fit::Light);
        push(out, light, bulb(0.0, iv0 + 2.5));
        push(out, light, bulb(lmid, iv0 + 3.0));
        push(out, light, bulb(rmid, iv0 + 3.0));
        push(out, light, bulb(0.0, f.b0 + 2.5));
    }
}

/// `f` is `[iu0, iu1, iv0, iv1, fz, b0, hall, hw]`.
fn fittings(usage: Use, store_room: bool, f: [f32; 8], out: &mut Vec<Piece>, places: &mut Vec<Place>) {
    let [iu0, iu1, iv0, iv1, fz, b0, hall, hw] = f;
    match usage {
        Use::Home => {
            // Bed and wardrobe in the back room, the fridge in the right room, the cabinet for guns in the left room.
            let tag = Tag::Fitting(Fit::Bed);
            push(out, tag, Part::new(Role::Fitting, [iu1 - 1.8, iu1 - 0.2], [0.0, 0.6], [iv1 - 2.2, iv1 - 0.2], WOOD_C));
            // A bed cover over the frame, and a rug on the floor by it.
            push(out, tag, Part::new(Role::Fitting, [iu1 - 1.8, iu1 - 0.2], [0.6, 0.72], [iv1 - 2.2, iv1 - 0.2], BED_C));
            push(out, Tag::Ground, Part::new(Role::Trim, [-1.2, 1.2], [0.0, 0.02], [b0 + 0.6, b0 + 2.4], RUG_C));
            push(
                out,
                Tag::Fitting(Fit::Wardrobe),
                Part::new(Role::Fitting, [iu0 + 1.1, iu0 + 1.7], [0.0, 2.0], [iv1 - 0.8, iv1 - 0.2], WOOD_C),
            );
            push(
                out,
                Tag::Fitting(Fit::Fridge),
                Part::new(Role::Fitting, [hall + WALL + 0.1, hall + WALL + 0.8], [0.0, 1.8], [fz - 0.9, fz - 0.2], FITTING_C),
            );
            push(
                out,
                Tag::Fitting(Fit::Cabinet),
                Part::new(Role::Fitting, [-hw + WALL + 0.1, -hw + WALL + 0.6], [0.0, 1.9], [iv0 + 1.2, iv0 + 2.4], WOOD_C),
            );
            // A table with two chairs in the right room, and a kitchen counter along its outer wall, by the fridge.
            let (rmid, top_v) = ((hall + WALL + hw - WALL) / 2.0, iv0 + 5.0);
            let table = [rmid - 0.4, rmid + 0.4, top_v - 0.4, top_v + 0.4];
            push(out, Tag::Fitting(Fit::Table), Part::new(Role::Fitting, [table[0], table[1]], [0.72, 0.78], [table[2], table[3]], WOOD_C));
            for leg in [
                [table[0] + 0.05, table[2] + 0.05],
                [table[1] - 0.05, table[2] + 0.05],
                [table[0] + 0.05, table[3] - 0.05],
                [table[1] - 0.05, table[3] - 0.05],
            ] {
                push(
                    out,
                    Tag::Fitting(Fit::Table),
                    Part::new(Role::Fitting, [leg[0] - 0.03, leg[0] + 0.03], [0.0, 0.72], [leg[1] - 0.03, leg[1] + 0.03], WOOD_C),
                );
            }
            for at in [top_v - 0.8, top_v + 0.8] {
                chair(out, rmid, at, 0.0);
            }
            push(
                out,
                Tag::Fitting(Fit::Counter),
                Part::new(Role::Fitting, [hw - WALL - 0.6, hw - WALL], [0.0, 0.9], [iv0 + 0.6, iv0 + 2.4], WOOD_C),
            );
            // A sofa with its back to the outer wall of the left room, and a sideboard along the outer wall of the right room.
            let lmid = (iu0 - hall) / 2.0;
            push(
                out,
                Tag::Fitting(Fit::Sofa),
                Part::new(Role::Fitting, [lmid - 1.0, lmid + 1.0], [0.0, 0.45], [iv0 + 0.2, iv0 + 0.7], SOFA_C),
            );
            push(
                out,
                Tag::Fitting(Fit::Sofa),
                Part::new(Role::Fitting, [lmid - 1.0, lmid + 1.0], [0.45, 0.9], [iv0 + 0.2, iv0 + 0.4], SOFA_C),
            );
            push(
                out,
                Tag::Fitting(Fit::Sideboard),
                Part::new(Role::Fitting, [hw - WALL - 0.45, hw - WALL - 0.05], [0.0, 0.9], [iv0 + 2.8, iv0 + 3.6], SIDEBOARD_C),
            );
            // A table lamp on the table.
            push(
                out,
                Tag::Fitting(Fit::Table),
                Part::new(Role::Fitting, [rmid - 0.1, rmid + 0.1], [0.78, 1.02], [top_v - 0.1, top_v + 0.1], LAMP_C),
            );
            places.push(Place { name: "table".into(), u: rmid, v: top_v - 1.3, storey: 0 });
            places.push(Place { name: "kitchen".into(), u: hw - WALL - 1.0, v: iv0 + 1.5, storey: 0 });
            places.push(Place { name: "bed".into(), u: iu1 - 1.0, v: iv1 - 3.0, storey: 0 });
            places.push(Place { name: "wardrobe".into(), u: iu0 + 1.4, v: iv1 - 1.2, storey: 0 });
            places.push(Place { name: "fridge".into(), u: hall + WALL + 0.45, v: fz - 1.3, storey: 0 });
            places.push(Place { name: "cabinet".into(), u: -hw + WALL + 1.2, v: iv0 + 2.8, storey: 0 });
        }
        Use::Shop => {
            // A counter across the left room with a till on it; the customers stand in front of it.
            push(
                out,
                Tag::Fitting(Fit::Counter),
                Part::new(Role::Fitting, [-hw + WALL + 0.4, -hw + WALL + 1.6], [0.0, 1.0], [iv0 + 0.4, iv0 + 1.0], WOOD_C),
            );
            push(
                out,
                Tag::Fitting(Fit::Till),
                Part::new(Role::Fitting, [-hw + WALL + 0.7, -hw + WALL + 1.1], [1.0, 1.2], [iv0 + 0.5, iv0 + 0.8], FITTING_C),
            );
            push(
                out,
                Tag::Fitting(Fit::Shelves),
                Part::new(Role::Fitting, [-hw + WALL + 0.02, -hw + WALL + 0.35], [0.0, 2.0], [iv0 + 1.4, iv0 + 3.4], WOOD_C),
            );
            places.push(Place { name: "counter".into(), u: -hw + WALL + 1.0, v: iv0 + 1.6, storey: 0 });
        }
        Use::Club => {
            // A bar in the left room, and a dance floor marked out in the back room.
            push(
                out,
                Tag::Fitting(Fit::Bar),
                Part::new(Role::Fitting, [-hw + WALL + 0.4, -hall - WALL - 0.4], [0.0, 1.1], [iv0 + 0.4, iv0 + 1.0], WOOD_C),
            );
            push(
                out,
                Tag::Fitting(Fit::Dance),
                Part::new(Role::Fitting, [iu0 + 1.2, iu1 - 0.4], [0.0, 0.02], [b0 + 1.0, b0 + 3.5], FLOOR_C),
            );
            for u in [-hw + WALL + 1.0, -hw + WALL + 1.6, -hw + WALL + 2.2] {
                stool(out, u, iv0 + 1.6);
            }
            places.push(Place { name: "bar".into(), u: -hw + WALL + 1.0, v: iv0 + 1.2, storey: 0 });
            places.push(Place { name: "dance floor".into(), u: iu0 + 2.5, v: b0 + 2.25, storey: 0 });
        }
    }
    if store_room {
        store(true, f, out, places);
    }
}

/// A dining chair facing `-v`, with its back to the outer wall side: a seat, four legs and a back.
fn chair(out: &mut Vec<Piece>, u: f32, v: f32, y0: f32) {
    let tag = Tag::Fitting(Fit::Chair);
    push(out, tag, Part::new(Role::Fitting, [u - 0.22, u + 0.22], [y0 + 0.42, y0 + 0.46], [v - 0.22, v + 0.22], WOOD_C));
    push(out, tag, Part::new(Role::Fitting, [u - 0.22, u + 0.22], [y0 + 0.46, y0 + 0.92], [v + 0.19, v + 0.22], WOOD_C));
    for (du, dv) in [(-0.19, -0.19), (0.19, -0.19), (-0.19, 0.19), (0.19, 0.19)] {
        push(
            out,
            tag,
            Part::new(Role::Fitting, [u + du - 0.025, u + du + 0.025], [y0, y0 + 0.42], [v + dv - 0.025, v + dv + 0.025], WOOD_C),
        );
    }
}

/// The floors above the ground of a home: a bedroom in the left room (a bed along the outer wall, a wardrobe by the front), and a
/// dining table with two chairs in the right room. The back room has the stairs in its corners, so it stays bare.
fn upper_home(out: &mut Vec<Piece>, places: &mut Vec<Place>, storeys: u8, f: [f32; 8]) {
    let [_, _, iv0, _, fz, _, _, hw] = f;
    let lw0 = -hw + WALL;
    let rw1 = hw - WALL;
    for s in 1..storeys {
        let y0 = s as f32 * STOREY;
        push(out, Tag::Fitting(Fit::Bed), Part::new(Role::Fitting, [lw0 + 0.1, lw0 + 1.0], [y0, y0 + 0.6], [iv0 + 0.9, iv0 + 2.7], WOOD_C));
        push(
            out,
            Tag::Fitting(Fit::Wardrobe),
            Part::new(Role::Fitting, [lw0 + 0.1, lw0 + 0.7], [y0, y0 + 2.0], [fz - 0.9, fz - 0.3], WOOD_C),
        );
        // The table stands against the outer wall, so that the place of the room in its middle stays free.
        let (top, tu) = (iv0 + 3.0, rw1 - 0.6);
        table_for_two(out, tu, top, y0);
        places.push(Place { name: format!("bed {s}"), u: lw0 + 1.5, v: iv0 + 1.8, storey: s });
        places.push(Place { name: format!("dining {s}"), u: tu - 0.9, v: top, storey: s });
    }
}

/// A table with its top on a pedestal, and a chair at each end, of the storey that starts at `y0`.
fn table_for_two(out: &mut Vec<Piece>, tu: f32, top: f32, y0: f32) {
    push(
        out,
        Tag::Fitting(Fit::Table),
        Part::new(Role::Fitting, [tu - 0.4, tu + 0.4], [y0 + 0.72, y0 + 0.78], [top - 0.4, top + 0.4], WOOD_C),
    );
    push(
        out,
        Tag::Fitting(Fit::Table),
        Part::new(Role::Fitting, [tu - 0.05, tu + 0.05], [y0, y0 + 0.72], [top - 0.05, top + 0.05], WOOD_C),
    );
    for at in [top - 0.8, top + 0.8] {
        chair(out, tu, at, y0);
    }
}

/// The storerooms of a shop above the ground: shelves along both sides of the front rooms, and a desk for the books.
fn upper_shop(out: &mut Vec<Piece>, places: &mut Vec<Place>, storeys: u8, f: [f32; 8]) {
    let [_, _, iv0, _, fz, _, _, hw] = f;
    let (lw0, rw1) = (-hw + WALL, hw - WALL);
    for s in 1..storeys {
        let y0 = s as f32 * STOREY;
        push(
            out,
            Tag::Fitting(Fit::Shelves),
            Part::new(Role::Fitting, [rw1 - 0.5, rw1 - 0.1], [y0, y0 + 2.0], [iv0 + 0.9, fz - 0.9], FITTING_C),
        );
        push(
            out,
            Tag::Fitting(Fit::Shelves),
            Part::new(Role::Fitting, [lw0 + 0.1, lw0 + 0.5], [y0, y0 + 2.0], [iv0 + 0.9, fz - 0.9], FITTING_C),
        );
        // The desk stands against the front wall of the left room, clear of the room's middle, where its place is.
        let (top, du) = (fz - 0.7, lw0 + 1.4);
        push(
            out,
            Tag::Fitting(Fit::Table),
            Part::new(Role::Fitting, [du - 0.6, du + 0.6], [y0 + 0.72, y0 + 0.78], [top - 0.4, top + 0.4], WOOD_C),
        );
        push(
            out,
            Tag::Fitting(Fit::Table),
            Part::new(Role::Fitting, [du - 0.05, du + 0.05], [y0, y0 + 0.72], [top - 0.05, top + 0.05], WOOD_C),
        );
        places.push(Place { name: format!("stock {s}"), u: du, v: iv0 + 2.2, storey: s });
    }
}

/// The lounge of a club above the ground: a table with two chairs in the right room.
fn upper_club(out: &mut Vec<Piece>, places: &mut Vec<Place>, storeys: u8, f: [f32; 8]) {
    let [_, _, iv0, _, _, _, _, hw] = f;
    let rw1 = hw - WALL;
    for s in 1..storeys {
        let y0 = s as f32 * STOREY;
        let (top, tu) = (iv0 + 3.0, rw1 - 0.6);
        table_for_two(out, tu, top, y0);
        places.push(Place { name: format!("lounge {s}"), u: tu - 0.9, v: top, storey: s });
    }
}

/// A bar stool: a round seat on one leg, as a seat box and a post.
fn stool(out: &mut Vec<Piece>, u: f32, v: f32) {
    let tag = Tag::Fitting(Fit::Stool);
    push(out, tag, Part::new(Role::Fitting, [u - 0.2, u + 0.2], [0.7, 0.76], [v - 0.2, v + 0.2], WOOD_C));
    push(out, tag, Part::new(Role::Fitting, [u - 0.04, u + 0.04], [0.0, 0.7], [v - 0.04, v + 0.04], FITTING_C));
}

fn store(on: bool, f: [f32; 8], out: &mut Vec<Piece>, places: &mut Vec<Place>) {
    if !on {
        return;
    }
    let [_, _, iv0, _, _, _, hall, hw] = f;
    // Shelves along the outer wall of the right room, and a place to stand in front of them.
    push(
        out,
        Tag::Fitting(Fit::Shelves),
        Part::new(Role::Fitting, [hw - WALL - 0.5, hw - WALL - 0.1], [0.0, 2.0], [iv0 + 0.3, iv0 + 3.5], WOOD_C),
    );
    places.push(Place { name: "store room".into(), u: hall + WALL + 0.9, v: iv0 + 2.0, storey: 0 });
}

fn workshop(plot: &Plot, vb: f32, out: &mut Vec<Piece>, places: &mut Vec<Place>) {
    let _ = plot;
    let (u0, u1) = (-3.0, 3.0);
    let (v0, v1) = (vb + 1.0, vb + 5.0);
    let tag = Tag::Workshop;
    push(out, tag, Part::new(Role::Slab, [u0, u1], [-SLAB, 0.0], [v0, v1], FLOOR_C));
    push(out, tag, Part::new(Role::Wall, [u0, u1], [0.0, WORKSHOP_HIGH], [v0, v0 + WALL], WALL_C));
    push(out, tag, Part::new(Role::Wall, [u0, u1], [0.0, WORKSHOP_HIGH], [v1 - WALL, v1], WALL_C));
    push(out, tag, Part::new(Role::Wall, [u0, u0 + WALL], [0.0, WORKSHOP_HIGH], [v0, v1], WALL_C));
    // The right wall has the door, which faces the back garden.
    wall_along_v(out, tag, [u1 - WALL, u1], [v0, v1], [0.0, WORKSHOP_HIGH], &[[v0 + 0.6, v0 + 0.6 + DOOR_W]], WALL_C, true);
    push(out, tag, Part::new(Role::Roof, [u0 - 0.2, u1 + 0.2], [WORKSHOP_HIGH, WORKSHOP_HIGH + SLAB], [v0 - 0.2, v1 + 0.2], ROOF_C));
    places.push(Place { name: "workshop".into(), u: 0.0, v: v0 + 2.0, storey: 0 });
}

fn pool(vb: f32, out: &mut Vec<Piece>, places: &mut Vec<Place>) {
    let (u0, u1, v0, v1) = (-1.6, 1.6, vb + 1.2, vb + 6.8);
    let tag = Tag::Pool;
    push(out, tag, Part::new(Role::Pool, [u0, u1], [0.0, 0.6], [v0, v0 + 0.3], RIM_C));
    push(out, tag, Part::new(Role::Pool, [u0, u1], [0.0, 0.6], [v1 - 0.3, v1], RIM_C));
    push(out, tag, Part::new(Role::Pool, [u0, u0 + 0.3], [0.0, 0.6], [v0, v1], RIM_C));
    push(out, tag, Part::new(Role::Pool, [u1 - 0.3, u1], [0.0, 0.6], [v0, v1], RIM_C));
    push(out, tag, Part::new(Role::Water, [u0 + 0.3, u1 - 0.3], [-1.5, -0.3], [v0 + 0.3, v1 - 0.3], WATER_C));
    places.push(Place { name: "pool deck".into(), u: 2.2, v: vb + 4.0, storey: 0 });
}

/// Which storey a floor surface at height `top` belongs to.
fn storey_of(top: f32) -> usize {
    (((top + 0.05) / STOREY).floor().max(0.0) as usize).min(2)
}

/// The walk over the plot: which cells, on which storey, one can stand on, and which of them one reaches from `from`.
pub struct Walk {
    u0: f32,
    v0: f32,
    nu: usize,
    nv: usize,
    reached: Vec<bool>,
}

impl Walk {
    fn cell(&self, u: f32, v: f32) -> Option<usize> {
        let i = ((u - self.u0) / CELL).floor();
        let j = ((v - self.v0) / CELL).floor();
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.nu && (j as usize) < self.nv).then(|| j as usize * self.nu + i as usize)
    }

    /// Whether one reaches the place at (u, v) on the storey from the start of the walk.
    pub fn reaches(&self, u: f32, v: f32, storey: u8) -> bool {
        self.cell(u, v).is_some_and(|c| self.reached[c * 3 + storey as usize])
    }

    /// How many grid cells one reaches, on any storey: a rough measure of how much of the plot is open.
    pub fn reached_cells(&self) -> usize {
        self.reached.iter().filter(|r| **r).count()
    }
}

/// Walks the plot from `from` (in the plot's frame): every cell is a place one can stand on if the floor is there, nothing blocks
/// it at head height, and one can step to it from the cell one is on. The pavement in front of the plot is walkable.
pub fn walk(plot: &Plot, shape: &Shape, from: [f32; 2]) -> Walk {
    let (u0, v0) = (-plot.wide / 2.0 - 1.0, -plot.deep / 2.0 - plot.drive - 1.0);
    let (u1, v1) = (plot.wide / 2.0 + 1.0, plot.deep / 2.0 + 1.0);
    let nu = ((u1 - u0) / CELL).ceil() as usize;
    let nv = ((v1 - v0) / CELL).ceil() as usize;
    let n = nu * nv;
    let mut height: Vec<[Option<f32>; 3]> = vec![[None; 3]; n];
    let mut blockers: Vec<Vec<(f32, f32)>> = vec![Vec::new(); n];
    let mut water = vec![false; n];
    let mut w = Walk { u0, v0, nu, nv, reached: vec![false; n * 3] };

    for j in 0..nv {
        for i in 0..nu {
            let (u, v) = (u0 + (i as f32 + 0.5) * CELL, v0 + (j as f32 + 0.5) * CELL);
            let inside = u.abs() <= plot.wide / 2.0 && v.abs() <= plot.deep / 2.0;
            let pavement = v < -plot.deep / 2.0;
            if inside || pavement {
                height[j * nu + i][0] = Some(0.0);
            }
        }
    }
    let cells_of = |p: &Part| {
        let a0 = ((p.min[0] - u0) / CELL).floor().max(0.0) as usize;
        let a1 = (((p.max[0] - u0) / CELL).ceil().max(0.0) as usize).min(nu);
        let b0 = ((p.min[2] - v0) / CELL).floor().max(0.0) as usize;
        let b1 = (((p.max[2] - v0) / CELL).ceil().max(0.0) as usize).min(nv);
        (a0..a1).flat_map(move |i| (b0..b1).map(move |j| j * nu + i)).collect::<Vec<usize>>()
    };
    for piece in &shape.pieces {
        let p = &piece.part;
        for c in cells_of(p) {
            match p.role {
                Role::Slab => {
                    let s = storey_of(p.max[1]);
                    let h = &mut height[c][s];
                    *h = Some(h.map_or(p.max[1], |old| old.max(p.max[1])));
                }
                Role::Stair => {
                    // Each step is one tread: a cell stands at the step its centre is on, so a climb is one step high.
                    let (i, j) = (c % nu, c / nu);
                    let cu = u0 + (i as f32 + 0.5) * CELL;
                    let cv = v0 + (j as f32 + 0.5) * CELL;
                    if cu >= p.min[0] && cu < p.max[0] && cv >= p.min[2] && cv < p.max[2] {
                        let s = storey_of(p.max[1]);
                        height[c][s] = Some(p.max[1]);
                    }
                }
                Role::Water => water[c] = true,
                r if r.blocks() => blockers[c].push((p.min[1], p.max[1])),
                _ => {}
            }
        }
    }
    let walkable = |c: usize, s: usize, h: f32| -> bool {
        !water[c] && !blockers[c].iter().any(|(bottom, top)| *bottom < h + HEAD && *top > h + 0.4) && height[c][s].is_some()
    };
    let Some(start) = w.cell(from[0], from[1]) else { return w };
    if !walkable(start, 0, 0.0) {
        return w;
    }
    let mut queue = VecDeque::new();
    w.reached[start * 3] = true;
    queue.push_back((start, 0usize));
    while let Some((c, s)) = queue.pop_front() {
        let h = height[c][s].unwrap_or(0.0);
        let (i, j) = (c % nu, c / nu);
        let mut next = Vec::with_capacity(4);
        if i > 0 {
            next.push(c - 1);
        }
        if i + 1 < nu {
            next.push(c + 1);
        }
        if j > 0 {
            next.push(c - nu);
        }
        if j + 1 < nv {
            next.push(c + nu);
        }
        for d in next {
            for (t, hd) in height[d].iter().enumerate() {
                let Some(hd) = *hd else { continue };
                if (hd - h).abs() <= CLIMB && walkable(d, t, hd) && !w.reached[d * 3 + t] {
                    w.reached[d * 3 + t] = true;
                    queue.push_back((d, t));
                }
            }
        }
    }
    w
}

/// Whether a box covers a point of the plot's frame, within the slack. Used to place people on the ground.
pub fn covered(shape: &Shape, u: f32, v: f32, slack: f32) -> bool {
    shape.parts().any(|p| p.role.blocks() && p.covers(u, v, slack))
}

#[cfg(test)]
mod room_tone_tests {
    use super::*;

    /// The rooms of a house cover its inside exactly: their areas add up to the inside, and no two overlap.
    #[test]
    fn the_rooms_cover_the_inside_without_overlap() {
        let (iu, iv, hall, fz) = ([-6.0, 6.0], [2.0, 14.0], HALL / 2.0, 2.0 + FRONT_ZONE);
        let areas = room_areas(iu, iv, hall, fz);
        let total: f32 = areas.iter().map(|(_, r)| (r[1] - r[0]) * (r[3] - r[2])).sum();
        assert!((total - 12.0 * 12.0).abs() < 1e-3, "the rooms add up to {total}");
        for (i, (_, a)) in areas.iter().enumerate() {
            for (_, b) in areas.iter().skip(i + 1) {
                let overlap = a[0].max(b[0]) < a[1].min(b[1]) && a[2].max(b[2]) < a[3].min(b[3]);
                assert!(!overlap, "{a:?} overlaps {b:?}");
            }
        }
    }

    /// A floor cut by the rooms keeps all of its area, each piece in one room.
    #[test]
    fn a_floor_split_by_room_keeps_its_area() {
        let (iu, iv, hall, fz) = ([-6.0, 6.0], [2.0, 14.0], HALL / 2.0, 2.0 + FRONT_ZONE);
        let pieces = by_room(&[[iu[0], iu[1], iv[0], iv[1]]], iu, iv, hall, fz);
        let total: f32 = pieces.iter().map(|(_, r)| (r[1] - r[0]) * (r[3] - r[2])).sum();
        assert!((total - 144.0).abs() < 1e-3, "the pieces add up to {total}");
        assert_eq!(pieces.len(), 4, "one piece for each room");
    }
}
