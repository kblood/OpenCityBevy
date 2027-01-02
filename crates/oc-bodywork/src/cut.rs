//! Cuts doors, bonnet and boot out of a car's mesh.
//!
//! The meshes are closed shells without a single moving part. A [`Plan`] says, from the numbers of a model and the height of its
//! roof line, where its panels are: each is what lies inside a few planes. [`cut`] then splits every triangle at those planes, so a
//! dented mesh is cut in the same places as a new one, and the skin stays where it was. Behind each opening comes a lining, or one
//! would look through the car. Each panel has an inner side; that of a door shows its window with the frame, as the outside does.

use crate::{BONNET, BOOT, BOOT_RIGHT, SLOTS};
use glam::{Quat, Vec3};
use std::collections::HashMap;

/// Place, normal, skin place.
pub type Vertex = [f32; 8];
pub type Triangle = [Vertex; 3];

/// How far below its surface a panel is cut off.
const SKIN: f32 = 0.09;
/// The windscreen and the rear window rise steeper than this, bonnets and boot lids do not.
const STEEP: f32 = 0.28;
/// Thickness of a panel.
const THICK: f32 = 0.05;
/// Vehicles higher than this have doors behind instead of a tailgate.
const TALL: f32 = 2.1;

/// A door as the rules know it, along z.
#[derive(Clone, Copy, Debug)]
pub struct DoorAt {
    pub seat: u8,
    /// The upright hinge and the edge with the handle.
    pub hinge: Vec3,
    pub handle: Vec3,
}

/// A car to be planned.
#[derive(Clone, Copy, Debug)]
pub struct Shell<'a> {
    pub vertices: &'a [Vertex],
    /// Width, height, length.
    pub size: Vec3,
    /// Rear and front end.
    pub z: [f32; 2],
    pub belly: f32,
    pub belt: f32,
    pub doors: &'a [DoorAt],
}

/// One part that opens. It is everything with `normal · p >= distance` for each plane that also faces outward.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    planes: Vec<(Vec3, f32)>,
    /// From the surface to the lining behind it.
    pub inward: Vec3,
    /// A point of the hinge, its direction, and the turn when wide open.
    pub pivot: Vec3,
    pub axis: Vec3,
    pub open: f32,
    /// The middle of the opening.
    pub middle: Vec3,
    /// Mirrors go with a front door: the side, from the handle to a bit ahead of the hinge, and the height they begin at.
    mirror: Option<(f32, [f32; 2], f32)>,
    /// The lower edge of a door's window.
    sill: Option<f32>,
}

impl Panel {
    /// The turn at `share` of wide open, about the pivot.
    pub fn turn(&self, share: f32) -> Quat {
        Quat::from_axis_angle(self.axis, self.open * share)
    }
}

/// Where the panels of a model are, by slot. A model that has none (a bike, a tank) never opens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub panels: [Option<Panel>; SLOTS],
    /// Two bumpers, then the two mirrors. None where the model has no such part.
    pub trim: [Option<Panel>; 4],
    width: f32,
}

/// The outside split into the rest of the body and the panels that were asked for.
#[derive(Clone, Debug, Default)]
pub struct Cut {
    pub body: Vec<Triangle>,
    /// Behind the openings.
    pub lining: Vec<Lined>,
    pub panels: [Option<Part>; SLOTS],
}
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub outside: Vec<Triangle>,
    /// The inner side and the edge.
    pub inside: Vec<Lined>,
    /// The window of a door with its frame, seen from inside. It wears the skin of the car.
    pub window: Vec<Triangle>,
}

/// What an inner side is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// Under bonnets and in boots.
    Bare,
    /// The card on a door.
    Card,
    /// What one sees through an open door: seats, and over them the dim windows of the other side.
    Seats,
    Dim,
}
/// A triangle without a skin.
pub type Lined = ([Vec3; 3], Stuff);

fn place(v: &Vertex) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

/// How high the shell reaches at a place in the ground plane; 0 beside it.
fn top(vertices: &[Vertex], x: f32, z: f32) -> f32 {
    let mut best = 0.0f32;
    for t in vertices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| place(&t[i]));
        let (ab, ac) = (b - a, c - a);
        let area = ab.x * ac.z - ac.x * ab.z;
        if area.abs() < 1e-9 {
            continue;
        }
        let (dx, dz) = (x - a.x, z - a.z);
        let u = (dx * ac.z - ac.x * dz) / area;
        let v = (ab.x * dz - dx * ab.z) / area;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
            best = best.max(a.y + u * ab.y + v * ac.y);
        }
    }
    best
}

/// Where the rear face of the shell is at a height, seen from behind.
fn rear_face(vertices: &[Vertex], x: f32, y: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for t in vertices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| place(&t[i]));
        let (ab, ac) = (b - a, c - a);
        let area = ab.x * ac.y - ac.x * ab.y;
        if area.abs() < 1e-9 {
            continue;
        }
        let (dx, dy) = (x - a.x, y - a.y);
        let u = (dx * ac.y - ac.x * dy) / area;
        let v = (ab.x * dy - dx * ab.y) / area;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
            let z = a.z + u * ab.z + v * ac.z;
            best = Some(best.map_or(z, |b| b.min(z)));
        }
    }
    best
}

/// A plane along x through two points of the side view, given as (y, z), that keeps what is above or behind it.
fn slope(from: (f32, f32), to: (f32, f32)) -> (Vec3, f32) {
    let normal = Vec3::new(0.0, to.1 - from.1, from.0 - to.0).normalize_or(Vec3::Y);
    (normal, normal.dot(Vec3::new(0.0, from.0, from.1)))
}

/// Between two values of one axis.
fn between(axis: Vec3, low: f32, high: f32) -> [(Vec3, f32); 2] {
    [(axis, low), (-axis, -high)]
}

impl Plan {
    pub fn of(shell: &Shell) -> Plan {
        let mut plan = Plan { width: shell.size.x, ..Plan::default() };
        let high = |z: f32| top(shell.vertices, 0.06, z);
        let [back, front] = shell.z;
        let roof = (4..18).map(|k| high(back + (front - back) * k as f32 / 24.0)).fold(0.0, f32::max);
        for door in shell.doors.iter().filter(|d| d.seat < 4) {
            let side = door.hinge.x.signum();
            let (hinge, handle) = (door.hinge.z, door.handle.z);
            if hinge - handle < 0.3 {
                continue;
            }
            // Without a roof above it a door ends at the belt.
            let over = (high((hinge + handle) / 2.0) - 0.13).max(shell.belt);
            let mut planes = vec![(Vec3::X * side, 0.3 * shell.size.x)];
            planes.extend(between(Vec3::Z, handle + 0.02, hinge - 0.02));
            planes.extend(between(Vec3::Y, shell.belly + 0.12, over));
            plan.panels[door.seat as usize] = Some(Panel {
                planes,
                inward: Vec3::X * -side * 0.2,
                pivot: Vec3::new(door.hinge.x, 0.0, hinge),
                axis: Vec3::Y,
                open: -1.15 * side,
                middle: Vec3::new(door.hinge.x, shell.belt * 0.7, (hinge + handle) / 2.0),
                mirror: (door.seat < 2).then_some((side, [handle, hinge + 0.35], shell.belt - 0.3)),
                sill: Some(shell.belt),
            });
        }
        let first = shell.doors.iter().map(|d| d.hinge.z).fold(f32::MIN, f32::max);
        if first > f32::MIN {
            plan.panels[BONNET] = bonnet(shell, first, high);
            plan.boot(shell, roof, high);
            plan.trim = std::array::from_fn(|i| plan.trim_piece(shell, i));
        }
        plan
    }

    fn trim_piece(&self, shell: &Shell, slot: usize) -> Option<Panel> {
        let sign = if slot.is_multiple_of(2) { 1.0 } else { -1.0 };
        let (planes, inward, middle, mirror) = if slot < 2 {
            let z = shell.z[1 - slot];
            let bottom = shell.belly + 0.04;
            let top = (shell.belt * 0.64).min(bottom + 0.45).max(bottom + 0.22);
            let mut planes = vec![(Vec3::Z * sign, z * sign - 0.24)];
            planes.extend(between(Vec3::Y, bottom, top));
            (planes, -Vec3::Z * sign * 0.09, Vec3::new(0.0, (bottom + top) * 0.5, z - sign * 0.09), None)
        } else {
            let mirror = self.panels[slot - 2].as_ref()?.mirror?;
            let mut low = Vec3::splat(f32::MAX);
            let mut high = Vec3::splat(f32::MIN);
            for t in shell.vertices.as_chunks::<3>().0.iter().filter(|t| is_mirror(t, mirror, self.width)) {
                for p in t.iter().map(place) {
                    low = low.min(p);
                    high = high.max(p);
                }
            }
            if high.x < low.x {
                return None;
            }
            (Vec::new(), -Vec3::X * sign * 0.04, (low + high) * 0.5, Some(mirror))
        };
        Some(Panel { planes, inward, middle, mirror, pivot: middle, axis: Vec3::Y, open: 0.0, sill: None })
    }

    fn boot(&mut self, shell: &Shell, roof: f32, high: impl Fn(f32) -> f32) {
        let back = shell.z[0];
        let wide = shell.size.x;
        // Many a flat rear end begins with a round edge.
        let edge = if high(back + 0.45) - high(back + 0.12) < 0.15 { back + 0.3 } else { back };
        let mut deck = back + 0.12;
        while deck < back + 1.1 && (deck < edge || (high(deck + 0.15) - high(deck)) / 0.15 < STEEP) {
            deck += 0.05;
        }
        let deck = deck - 0.03;
        let (gate, bed) = (high(back + 0.06), high(back + 0.3));
        if bed > 0.0 && gate > bed + 0.2 {
            // The tailgate of a pickup, hinged at its foot. It falls open.
            self.panels[BOOT] = Some(Panel {
                planes: [between(Vec3::Y, bed + 0.02, gate + 0.05), between(Vec3::X, -0.4 * wide, 0.4 * wide)]
                    .into_iter()
                    .flatten()
                    .chain([(Vec3::NEG_Z, -(back + 0.12))])
                    .collect(),
                // A little down as well, so that its upper edge goes with it.
                inward: Vec3::new(0.0, -0.02, 0.05),
                pivot: Vec3::new(0.0, bed + 0.02, back + 0.02),
                axis: Vec3::X,
                open: -1.5,
                middle: Vec3::new(0.0, (bed + gate) / 2.0, back),
                mirror: None,
                sill: None,
            });
        } else if deck - back >= 0.42 && high(back + 0.1) <= 1.35 {
            // A lid on a flat rear end, hinged at the window.
            let near = back + 0.08;
            let (low, up) = (high(near), high(deck));
            let mut planes = vec![slope((low - SKIN, near), (up - SKIN, deck))];
            planes.extend(between(Vec3::X, -0.4 * wide, 0.4 * wide));
            planes.extend(between(Vec3::Z, near, deck));
            self.panels[BOOT] = Some(Panel {
                planes,
                inward: Vec3::NEG_Y * 0.38,
                pivot: Vec3::new(0.0, up, deck),
                axis: Vec3::X,
                open: 1.15,
                middle: Vec3::new(0.0, low, (near + deck) / 2.0),
                mirror: None,
                sill: None,
            });
        } else if roof < TALL {
            // A tailgate with the window in it, hinged at the roof.
            let mut edge = back + 0.05;
            while high(edge) < 0.95 * roof && edge < back + 1.2 {
                edge += 0.05;
            }
            let (low, up) = ((shell.belly + 0.3).max(0.5), high(edge));
            let mut planes = vec![slope((low, back + 0.25), (up, edge))];
            planes.extend(between(Vec3::Y, low, up - 0.03));
            planes.extend(between(Vec3::X, -0.385 * wide, 0.385 * wide));
            self.panels[BOOT] = Some(Panel {
                planes,
                inward: Vec3::Z * 0.55,
                pivot: Vec3::new(0.0, up, edge),
                axis: Vec3::X,
                open: 1.25,
                middle: Vec3::new(0.0, (low + up) / 2.0, (back + edge) / 2.0),
                mirror: None,
                sill: None,
            });
        } else {
            // Two doors, right across the back. A bare deck has none.
            let up = high(back + 0.15);
            if up < 0.6 * roof {
                return;
            }
            let low = (0.3 * up).max(shell.belly + 0.3);
            let face = rear_face(shell.vertices, wide * 0.2, (low + up) * 0.55).unwrap_or(back).min(back + 0.5);
            for (slot, side) in [(BOOT, 1.0), (BOOT_RIGHT, -1.0)] {
                let mut planes = vec![(Vec3::NEG_Z, -(face + 0.07))];
                planes.extend(between(Vec3::Y, low, up - 0.12));
                planes.extend(between(Vec3::X * side, 0.004, 0.42 * wide));
                self.panels[slot] = Some(Panel {
                    planes,
                    inward: Vec3::Z * 1.2,
                    pivot: Vec3::new(side * 0.42 * wide, 0.0, face),
                    axis: Vec3::Y,
                    open: 2.0 * side,
                    middle: Vec3::new(side * 0.2 * wide, (low + up) / 2.0, face),
                    mirror: None,
                    sill: None,
                });
            }
        }
    }

    /// Where one stands to open the boot, and how high it is there: from the middle of the opening straight back.
    pub fn boot_at(&self) -> Option<Vec3> {
        self.panels[BOOT].as_ref().map(|p| Vec3::new(0.0, p.middle.y, p.middle.z))
    }

    /// The panel that opens when somebody uses the door on `side` (1 is left) of the row of `seat`.
    pub fn door_for(&self, seat: u8, side: f32) -> Option<usize> {
        let right = usize::from(side < 0.0);
        let row = usize::from(seat & 2);
        [row + right, right].into_iter().find(|s| self.panels[*s].is_some())
    }
}

/// The longest a bonnet is from its hinge, in metres.
const BONNET_LONG: f32 = 1.0;
/// How far a bonnet opens, in radians (about 50 degrees).
const BONNET_OPEN: f32 = 0.87;

fn bonnet(shell: &Shell, door: f32, high: impl Fn(f32) -> f32) -> Option<Panel> {
    let front = shell.z[1];
    let mut z = front - 0.3;
    while z > door - 0.25 && (high(z - 0.15) - high(z)) / 0.15 < STEEP {
        z -= 0.05;
    }
    // A real bonnet is about a metre long from its hinge: a longer one lifts its front edge past 1.8 m when it opens.
    let (base, nose) = ((z + 0.03).max(door - 0.25), (front - 0.16).min(((z + 0.03).max(door - 0.25)) + BONNET_LONG));
    let (up, low) = (high(base), high(nose));
    if nose - base < 0.5 || up > 1.35 {
        // The driver sits over the engine.
        return None;
    }
    let mut planes = vec![slope((up - SKIN, base), (low - SKIN, nose))];
    planes.extend(between(Vec3::X, -0.4 * shell.size.x, 0.4 * shell.size.x));
    planes.extend(between(Vec3::Z, base, nose));
    Some(Panel {
        planes,
        inward: Vec3::NEG_Y * 0.3,
        pivot: Vec3::new(0.0, up, base),
        axis: Vec3::X,
        open: -BONNET_OPEN,
        middle: Vec3::new(0.0, (up + low) / 2.0, (base + nose) / 2.0),
        mirror: None,
        sill: None,
    })
}

/// Splits a flat polygon at a plane: what lies on its positive side, and the rest.
fn split(polygon: &[Vertex], normal: Vec3, distance: f32) -> (Vec<Vertex>, Vec<Vertex>) {
    let (mut inside, mut outside) = (Vec::with_capacity(6), Vec::with_capacity(6));
    let far = |v: &Vertex| place(v).dot(normal) - distance;
    for (i, a) in polygon.iter().enumerate() {
        let b = &polygon[(i + 1) % polygon.len()];
        let (da, db) = (far(a), far(b));
        if da >= 0.0 {
            inside.push(*a)
        } else {
            outside.push(*a)
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            let new: Vertex = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
            inside.push(new);
            outside.push(new);
        }
    }
    (inside, outside)
}

fn fan(polygon: &[Vertex], out: &mut Vec<Triangle>) {
    for i in 1..polygon.len().saturating_sub(1) {
        out.push([polygon[0], polygon[i], polygon[i + 1]]);
    }
}

/// The edges that only one triangle has: the rim of a panel.
fn rim(triangles: &[Triangle]) -> Vec<(Vec3, Vec3)> {
    let key = |v: Vec3| (v * 500.0).round().as_ivec3();
    let mut open: HashMap<_, (usize, Vec3, Vec3)> = HashMap::new();
    for (n, t) in triangles.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = (place(&t[i]), place(&t[(i + 1) % 3]));
            let (ka, kb) = (key(a), key(b));
            if ka != kb && open.remove(&(kb, ka)).is_none() {
                open.insert((ka, kb), (n * 3 + i, a, b));
            }
        }
    }
    let mut all: Vec<_> = open.into_values().collect();
    // A map has no order, and the same car must give the same mesh.
    all.sort_unstable_by_key(|e| e.0);
    all.into_iter().map(|(_, a, b)| (a, b)).collect()
}

/// Splits triangles at a height: what is above it, and the rest. Without one there is nothing above.
fn parted(panel: &[Triangle], sill: Option<f32>) -> (Vec<Triangle>, Vec<Triangle>) {
    let Some(sill) = sill else { return (Vec::new(), panel.to_vec()) };
    let (mut above, mut below) = (Vec::new(), Vec::new());
    for t in panel {
        let (up, low) = split(t, Vec3::Y, sill);
        fan(&up, &mut above);
        fan(&low, &mut below);
    }
    (above, below)
}

/// What lies behind an opening, seen from outside.
fn lining(panel: &[Triangle], inward: Vec3, sill: Option<f32>, out: &mut Vec<Lined>) {
    let wall = |t: &Triangle| [0, 1, 2].map(|i| place(&t[i]) + inward);
    let low = if sill.is_some() { Stuff::Seats } else { Stuff::Bare };
    let (above, below) = parted(panel, sill);
    out.extend(above.iter().map(|t| (wall(t), Stuff::Dim)));
    out.extend(below.iter().map(|t| (wall(t), low)));
    for (a, b) in rim(panel) {
        out.push(([a, b, b + inward], low));
        out.push(([a, b + inward, a + inward], low));
    }
}

/// The inner side of a panel with its edge, and the window in it.
fn back(panel: &[Triangle], inward: Vec3, sill: Option<f32>) -> (Vec<Lined>, Vec<Triangle>) {
    let deep = inward.normalize_or_zero() * THICK;
    let stuff = if sill.is_some() { Stuff::Card } else { Stuff::Bare };
    let (above, below) = parted(panel, sill);
    let mut inside: Vec<Lined> = below.iter().map(|t| ([2, 1, 0].map(|i| place(&t[i]) + deep), stuff)).collect();
    for (a, b) in rim(panel) {
        inside.push(([b, a, a + deep], stuff));
        inside.push(([b, a + deep, b + deep], stuff));
    }
    let turned = |v: &Vertex| {
        let p = place(v) + deep;
        [p.x, p.y, p.z, -v[3], -v[4], -v[5], v[6], v[7]]
    };
    (inside, above.iter().map(|t| [2, 1, 0].map(|i| turned(&t[i]))).collect())
}

/// Cuts the panels of `slots` out of a mesh, which may be dented.
pub fn cut(vertices: &[Vertex], plan: &Plan, slots: [bool; SLOTS]) -> Cut {
    separate(vertices, plan, &plan.panels, |i| slots[i])
}

/// Peel the trim from the original mesh before denting. A mirror is a closed object on its own.
pub fn trim(vertices: &[Vertex], plan: &Plan, lost: u8) -> Cut {
    separate(vertices, plan, &plan.trim, |i| lost & (1 << i) != 0)
}

/// Both sides can share the same skin, and even a single face can span two windows.
/// Split at the pillar and flag whole triangles in the second UV coordinate. The shader
/// takes the flag back out before sampling and only changes actual glass texels.
pub fn mark_panes(cut: &mut Cut, plan: &Plan, panes: u8) {
    if panes == 0 {
        return;
    }
    let mark = |t: &mut Triangle, pane: usize| {
        if panes & (1 << pane) != 0 {
            for v in t {
                v[7] += 2.0;
            }
        }
    };
    let faces = |tris: &mut Vec<Triangle>| {
        for i in 0..tris.len() {
            let t = &mut tris[i];
            let [a, b, c] = t.map(|v| place(&v));
            let n = (b - a).cross(c - a).abs();
            let centre = (a + b + c) / 3.0;
            if n.x <= n.z {
                mark(t, usize::from(centre.z < 0.0));
                continue;
            }
            let side = usize::from(centre.x < 0.0);
            let front = 2 + side;
            let Some(rear) = &plan.panels[2 + side] else {
                mark(t, front);
                continue;
            };
            let z = rear.pivot.z;
            if a.z.min(b.z).min(c.z) < z && a.z.max(b.z).max(c.z) > z {
                let (ahead, behind) = split(t, Vec3::Z, z);
                let mut pieces = Vec::with_capacity(3);
                for (polygon, pane) in [(ahead, front), (behind, front + 2)] {
                    let start = pieces.len();
                    fan(&polygon, &mut pieces);
                    for part in &mut pieces[start..] {
                        mark(part, pane);
                    }
                }
                if let Some(first) = pieces.pop() {
                    *t = first;
                    tris.extend(pieces);
                }
            } else {
                mark(t, if centre.z < z { front + 2 } else { front });
            }
        }
    };
    faces(&mut cut.body);
    for p in cut.panels.iter_mut().flatten() {
        faces(&mut p.outside);
        faces(&mut p.window);
    }
}

fn separate(vertices: &[Vertex], plan: &Plan, panels: &[Option<Panel>], take: impl Fn(usize) -> bool) -> Cut {
    let mut done = Cut { body: vertices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(), ..Cut::default() };
    for (slot, panel) in panels.iter().enumerate() {
        let Some(panel) = panel.as_ref().filter(|_| take(slot)) else { continue };
        let outward = -panel.inward.normalize_or_zero();
        let mut part: Vec<Triangle> = Vec::new();
        // They are round about whole and need no inner side.
        let mut mirrors: Vec<Triangle> = Vec::new();
        let mut rest: Vec<Triangle> = Vec::with_capacity(done.body.len() + 32);
        for t in &done.body {
            if panel.mirror.is_some_and(|m| is_mirror(t, m, plan.width)) {
                mirrors.push(*t);
                continue;
            }
            let [a, b, c] = [0, 1, 2].map(|i| place(&t[i]));
            // Only the skin of the car, not the undersides of steps and sills behind it.
            if panel.planes.is_empty() || (b - a).cross(c - a).normalize_or_zero().dot(outward) < 0.12 {
                rest.push(*t);
                continue;
            }
            let mut left = t.to_vec();
            let mut around: Vec<Triangle> = Vec::new();
            for (normal, distance) in &panel.planes {
                let (inside, outside) = split(&left, *normal, *distance);
                fan(&outside, &mut around);
                left = inside;
                if left.len() < 3 {
                    break;
                }
            }
            if left.len() < 3 {
                // Untouched: no reason to keep it in pieces.
                rest.push(*t);
            } else {
                fan(&left, &mut part);
                rest.append(&mut around);
            }
        }
        done.body = rest;
        lining(&part, panel.inward, panel.sill, &mut done.lining);
        let (inside, window) = back(&part, panel.inward, panel.sill);
        part.append(&mut mirrors);
        done.panels[slot] = Some(Part { outside: part, inside, window });
    }
    done
}

/// Whether a thing with its foot at `p` stands on these triangles: they come as near as `reach`.
pub fn carries(panel: &[Triangle], p: Vec3, reach: f32) -> bool {
    panel.iter().any(|t| near(t.map(|v| place(&v)), p).distance_squared(p) <= reach * reach)
}

/// The place on a triangle that is nearest to `p`.
fn near([a, b, c]: [Vec3; 3], p: Vec3) -> Vec3 {
    let n = (b - a).cross(c - a);
    let inside = |from: Vec3, to: Vec3| (to - from).cross(p - from).dot(n) >= 0.0;
    if n.length_squared() > 1e-12 && inside(a, b) && inside(b, c) && inside(c, a) {
        return p - n * ((p - a).dot(n) / n.length_squared());
    }
    let edge = |from: Vec3, to: Vec3| {
        let way = to - from;
        from + way * ((p - from).dot(way) / way.length_squared().max(1e-12)).clamp(0.0, 1.0)
    };
    let all = [edge(a, b), edge(b, c), edge(c, a)];
    all.into_iter().min_by(|x, y| x.distance_squared(p).total_cmp(&y.distance_squared(p))).unwrap_or(a)
}

/// A small thing that sticks out beside the window, whole or not at all.
fn is_mirror(t: &Triangle, (side, [from, to], low): (f32, [f32; 2], f32), width: f32) -> bool {
    let p = [0, 1, 2].map(|i| place(&t[i]));
    let least = p[0].min(p[1]).min(p[2]);
    let most = p[0].max(p[1]).max(p[2]);
    let middle = (p[0] + p[1] + p[2]) / 3.0;
    let out = most.x.abs().max(least.x.abs()) > 0.46 * width && middle.x * side > 0.0;
    out && least.y > low && most.z - least.z < 0.35 && most.y - least.y < 0.4 && middle.z > from && middle.z < to
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A closed three-box saloon: 1.8 m wide, 4.4 m long, belt at 0.95 m, roof at 1.4 m.
    pub fn saloon() -> (Vec<Vertex>, Vec<DoorAt>) {
        // The side view, from the lower rear corner round to the lower front corner.
        let line = [(0.2, -2.2), (0.95, -2.2), (1.0, -1.3), (1.4, -0.7), (1.4, 0.4), (0.95, 1.0), (0.85, 2.2), (0.2, 2.2)];
        let mut mesh = Vec::new();
        let mut face = |p: [Vec3; 3]| {
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
            mesh.extend(p.map(|p| [p.x, p.y, p.z, n.x, n.y, n.z, p.z * 0.1, p.y * 0.1]));
        };
        for i in 0..line.len() {
            let (a, b) = (line[i], line[(i + 1) % line.len()]);
            let at = |x: f32, p: (f32, f32)| Vec3::new(x, p.0, p.1);
            face([at(-0.9, a), at(-0.9, b), at(0.9, b)]);
            face([at(-0.9, a), at(0.9, b), at(0.9, a)]);
        }
        for i in 1..line.len() - 1 {
            for side in [1.0, -1.0] {
                let at = |p: (f32, f32)| Vec3::new(0.9 * side, p.0, p.1);
                let (a, b, c) = (at(line[0]), at(line[i]), at(line[i + 1]));
                face(if side > 0.0 { [a, b, c] } else { [a, c, b] });
            }
        }
        let door = |seat: u8, side: f32| DoorAt { seat, hinge: Vec3::new(0.9 * side, 0.6, 0.85), handle: Vec3::new(0.9 * side, 0.8, -0.3) };
        (mesh, vec![door(0, 1.0), door(1, -1.0)])
    }

    pub fn shell<'a>(vertices: &'a [Vertex], doors: &'a [DoorAt]) -> Shell<'a> {
        Shell { vertices, size: Vec3::new(1.8, 1.4, 4.4), z: [-2.2, 2.2], belly: 0.2, belt: 0.95, doors }
    }

    fn area(triangles: &[Triangle]) -> f32 {
        triangles.iter().map(|t| (place(&t[1]) - place(&t[0])).cross(place(&t[2]) - place(&t[0])).length() / 2.0).sum()
    }

    #[test]
    fn a_bumper_and_mirror_leave_the_rest_of_the_shell_intact() {
        let (mut mesh, doors) = saloon();
        mesh.extend([[0.89, 1.0, 0.72], [1.01, 1.06, 0.8], [0.98, 1.1, 0.8]].map(|[x, y, z]| [x, y, z, 0.0, 1.0, 0.0, 0.0, 0.0]));
        let plan = Plan::of(&shell(&mesh, &doors));
        let c = trim(&mesh, &plan, 5);
        let bumper = &c.panels[0].as_ref().unwrap().outside;
        let mirror = &c.panels[2].as_ref().unwrap().outside;
        assert!(area(bumper) > 0.3 && bumper.iter().flatten().all(|v| v[2] > 1.95));
        assert_eq!(mirror.len(), 1);
        assert!(c.panels[1].is_none() && c.panels[3].is_none());
        assert!((area(mesh.as_chunks::<3>().0) - area(&c.body) - area(bumper) - area(mirror)).abs() < 0.001);
    }

    #[test]
    fn a_face_spanning_the_pillar_only_breaks_over_the_hit_seat() {
        let (mesh, mut doors) = saloon();
        doors.push(DoorAt { seat: 2, hinge: doors[0].handle, handle: Vec3::new(0.9, 0.7, -1.25) });
        let plan = Plan::of(&shell(&mesh, &doors));
        let mut c = cut(&mesh, &plan, [false; SLOTS]);
        let before = area(&c.body);
        mark_panes(&mut c, &plan, 1 << 4);
        let broken: Vec<_> = c.body.iter().filter(|t| t[0][7] > 1.5).collect();
        assert!(!broken.is_empty() && broken.iter().all(|t| t.iter().all(|v| v[7] > 1.5 && v[0] > 0.0 && v[2] < -0.299)));
        assert!((area(&c.body) - before).abs() < 0.001);
    }

    #[test]
    fn a_saloon_has_two_doors_a_bonnet_and_a_lid() {
        let (mesh, doors) = saloon();
        let plan = Plan::of(&shell(&mesh, &doors));
        let there: Vec<usize> = (0..SLOTS).filter(|s| plan.panels[*s].is_some()).collect();
        assert_eq!(there, [0, 1, BONNET, BOOT]);
        let bonnet = plan.panels[BONNET].as_ref().unwrap();
        assert!((0.95..1.25).contains(&bonnet.pivot.z), "hinged at the windscreen: {}", bonnet.pivot);
        let lid = plan.panels[BOOT].as_ref().unwrap();
        assert!((-1.5..-1.2).contains(&lid.pivot.z), "hinged at the rear window: {}", lid.pivot);
        // Doors by seat and side; behind a front door there is none, so the rear seats use the front one.
        assert_eq!((plan.door_for(0, 1.0), plan.door_for(0, -1.0), plan.door_for(3, -1.0)), (Some(0), Some(1), Some(1)));
        // Without a roof the doors end at the belt.
        let low: Vec<Vertex> = mesh.iter().map(|v| std::array::from_fn(|i| if i == 1 { v[1].min(0.95) } else { v[i] })).collect();
        let open = Plan::of(&shell(&low, &doors));
        let door = cut(&low, &open, [true; SLOTS]).panels[0].clone().expect("a door").outside;
        assert!((door.iter().flatten().map(|v| v[1]).fold(0.0, f32::max) - 0.95).abs() < 1e-3);
        assert_eq!(Plan::of(&Shell { doors: &[], ..shell(&mesh, &doors) }).panels, Plan::default().panels, "a tank stays shut");
    }

    #[test]
    fn everything_opens_away_from_the_car() {
        let (mesh, doors) = saloon();
        let plan = Plan::of(&shell(&mesh, &doors));
        let free = |slot: usize, edge: Vec3| {
            let p = plan.panels[slot].as_ref().unwrap();
            p.pivot + p.turn(1.0) * (edge - p.pivot)
        };
        assert!(free(0, Vec3::new(0.9, 0.8, -0.3)).x > 1.5, "the left door to the left");
        assert!(free(1, Vec3::new(-0.9, 0.8, -0.3)).x < -1.5);
        assert!(free(BONNET, Vec3::new(0.0, 0.85, 2.0)).y > 1.5, "the bonnet up");
        assert!(free(BOOT, Vec3::new(0.0, 0.95, -2.1)).y > 1.5, "the lid up");
    }

    #[test]
    fn a_thing_goes_with_the_panel_it_stands_on() {
        let (mesh, doors) = saloon();
        let all = cut(&mesh, &Plan::of(&shell(&mesh, &doors)), [true; SLOTS]);
        let on = |slot: usize, p: Vec3| carries(&all.panels[slot].as_ref().unwrap().outside, p, 0.05);
        let wing = Vec3::new(0.54, 0.97, -1.9);
        assert!(on(BOOT, wing) && !on(BONNET, wing) && !on(0, wing), "a wing on the lid");
        assert!(!on(BOOT, Vec3::new(0.54, 1.4, -0.6)), "one on the roof stays there");
        assert!(!on(BOOT, Vec3::new(0.0, 0.7, -2.2)) && !on(BONNET, Vec3::new(0.0, 0.6, 2.2)), "and so do plates on the bumpers");
        let t = [Vec3::ZERO, Vec3::X, Vec3::Z];
        assert_eq!(near(t, Vec3::new(0.2, 3.0, 0.2)), Vec3::new(0.2, 0.0, 0.2));
        assert_eq!(near(t, Vec3::new(-1.0, 0.0, 0.5)), Vec3::new(0.0, 0.0, 0.5));
    }

    #[test]
    fn cutting_loses_no_metal_and_leaves_no_view_through_the_car() {
        let (mesh, doors) = saloon();
        let plan = Plan::of(&shell(&mesh, &doors));
        let whole: Vec<Triangle> = mesh.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        let nothing = cut(&mesh, &plan, [false; SLOTS]);
        assert!(nothing.body == whole && nothing.lining.is_empty());
        let all = cut(&mesh, &plan, [true; SLOTS]);
        let parts: f32 = all.panels.iter().flatten().map(|p| area(&p.outside)).sum();
        assert!((area(&all.body) + parts - area(&whole)).abs() < 1e-2, "{} + {parts} of {}", area(&all.body), area(&whole));
        for (slot, part) in all.panels.iter().enumerate().filter_map(|(i, p)| Some((i, p.as_ref()?))) {
            let size = area(&part.outside);
            assert!((0.5..2.5).contains(&size), "slot {slot}: {size} m²");
            assert!(part.inside.len() > part.outside.len(), "slot {slot} has an edge");
        }
        // The door is 1.11 m long: from 2 cm behind the hinge to 2 cm before the handle.
        let door = &all.panels[0].as_ref().unwrap().outside;
        let z = |f: fn(f32, f32) -> f32, start: f32| door.iter().flatten().map(|v| v[2]).fold(start, f);
        assert!((z(f32::max, -9.0) - 0.83).abs() < 1e-3 && (z(f32::min, 9.0) + 0.28).abs() < 1e-3);
        assert!(all.lining.iter().flat_map(|l| l.0).all(|p| p.is_finite() && p.x.abs() < 0.91));
    }

    #[test]
    fn a_door_shows_its_window_from_inside_and_the_card_below_it() {
        let (mesh, doors) = saloon();
        let plan = Plan::of(&shell(&mesh, &doors));
        let all = cut(&mesh, &plan, [true; SLOTS]);
        for slot in [0, 1] {
            let (part, side) = (all.panels[slot].as_ref().unwrap(), 1.0 - 2.0 * slot as f32);
            // Belt at 0.95 m; the door ends 13 cm under the roof, at 1.27 m.
            assert!(part.window.iter().flatten().all(|v| (0.949..1.28).contains(&v[1])), "slot {slot}");
            assert!((0.2..0.4).contains(&area(&part.window)), "slot {slot}: {} m²", area(&part.window));
            for t in &part.window {
                let [a, b, c] = [0, 1, 2].map(|i| place(&t[i]));
                assert!((b - a).cross(c - a).x * side <= 0.0 && t[0][3] * side < -0.9, "it looks into the car");
                // The skin stays where it was: `saloon` lays it by place.
                assert!(t.iter().all(|v| (v[0].abs() - 0.85).abs() < 1e-4 && (v[6] - v[2] * 0.1).abs() < 1e-4));
            }
            // Nothing is there twice and nothing is missing.
            let flat = |stuff: Stuff, faces: &[Lined]| -> f32 {
                let flank = faces.iter().filter(|(t, s)| *s == stuff && t.iter().all(|p| p.x == t[0].x && p.x * side > 0.0));
                flank.map(|(t, _)| (t[1] - t[0]).cross(t[2] - t[0]).length() / 2.0).sum()
            };
            let (window, whole) = (area(&part.window), area(&part.outside));
            assert!((flat(Stuff::Card, &part.inside) + window - whole).abs() < 1e-2, "slot {slot}");
            assert!((flat(Stuff::Dim, &all.lining) - window).abs() < 1e-2, "slot {slot}");
            assert!((flat(Stuff::Seats, &all.lining) + window - whole).abs() < 1e-2, "slot {slot}");
            assert!(part.inside.iter().all(|l| l.1 == Stuff::Card));
        }
        for slot in [BONNET, BOOT] {
            let part = all.panels[slot].as_ref().unwrap();
            assert!(part.window.is_empty() && part.inside.iter().all(|l| l.1 == Stuff::Bare), "slot {slot}");
        }
    }
}
