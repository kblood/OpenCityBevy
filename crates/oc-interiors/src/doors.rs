//! The front doors of the rooms. The city export draws only handles and rails into the open doorways of the shops, so one walked
//! through what looked like a shut glass door. Those bits are left out of the picture ([`is_drawn`]) and a real door hangs there: it
//! opens for whoever comes, shuts behind them, and is solid while it is shut.

use crate::{
    lifts::{DEEP, FRONT as WALL, GAP, LINTEL},
    rooms::{Kind, Room, rooms},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind as Stops, Obb};
use std::{f32::consts::PI, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    /// Two leaves of glass that slide apart by themselves, under the eye that the city has over them.
    Slides,
    /// One leaf of glass on hinges.
    Glass,
    /// One of wood.
    Wood,
    /// Two leaves of steel: they open when the lift is there, and for nobody else.
    Lift,
}

/// A door in the world. Its own frame has x to the right of somebody who comes in and z outwards, as [`Room`] has it.
#[derive(Clone, Debug)]
pub struct Door {
    /// Its room in [`rooms`].
    pub room: usize,
    pub style: Style,
    /// The middle of the shut leaves.
    pub middle: Vec2,
    /// 1 when it looks to +z, -1 when it looks to -z.
    pub out: f32,
    /// Half the width of the opening, and its heights in the world.
    pub half: f32,
    pub low: f32,
    pub high: f32,
    /// How far each sliding leaf goes.
    pub slides: f32,
    /// The yaw of the frame: 0 for a room's door; a street door on a wall at any angle has its outward normal at `out` times
    /// (sin turn, cos turn), see [`street`].
    pub turn: f32,
    /// The colour of a street door's panels (0 for a room's, which have their own).
    pub colour: u32,
}

/// The room of a street door: not in [`rooms`], so nothing about a room (its lock, its lift) is asked of it.
pub const STREET: usize = usize::MAX;

/// Somebody who may want to go through.
#[derive(Clone, Copy, Debug)]
pub struct Walker {
    pub at: Vec3,
    pub velocity: Vec2,
}

/// How far a door is open, and why.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leaf {
    /// 0 shut, 1 open.
    pub open: f32,
    /// Swings inwards (1) or outwards (-1): always away from who opened it.
    pub way: f32,
    /// Seconds until it shuts.
    pub stays: f32,
}
impl Leaf {
    /// Open enough to go through.
    const PASSES: f32 = 0.3;
    const TAKES: f32 = 0.5;
    const STAYS: f32 = 0.9;

    /// True while nobody gets through.
    pub fn shut(&self) -> bool {
        self.open < Self::PASSES
    }
    /// `from` is where somebody comes from who wants through, 1 outside and -1 inside. True when it moved.
    pub fn tick(&mut self, from: Option<f32>, blocked: bool, dt: f32) -> bool {
        if let Some(from) = from {
            if self.open == 0.0 {
                self.way = from;
            }
            self.stays = Self::STAYS;
        } else {
            self.stays = (self.stays - dt).max(0.0);
        }
        let opens = self.stays > 0.0;
        if !opens && blocked {
            return false;
        }
        let before = self.open;
        self.open = (self.open + if opens { dt } else { -dt } / Self::TAKES).clamp(0.0, 1.0);
        self.open != before
    }
}

impl Style {
    fn slides(self) -> bool {
        matches!(self, Style::Slides | Style::Lift)
    }
}
impl Door {
    /// Whether this is a street door of a home: see [`street`].
    pub fn is_street(&self) -> bool {
        self.room == STREET
    }
    /// The across and outward directions of the frame, in the ground plane.
    fn axes(&self) -> (Vec2, Vec2) {
        let (sin, cos) = self.turn.sin_cos();
        (Vec2::new(cos, -sin), Vec2::new(sin, cos))
    }
    /// A direction in the frame: across, and outwards (negated for a door that looks to -z).
    pub fn local(&self, v: Vec2) -> Vec2 {
        let (across, outwards) = self.axes();
        Vec2::new(v.dot(across), v.dot(outwards)) * self.out
    }
    /// Across and outwards.
    pub fn from(&self, p: Vec2) -> Vec2 {
        self.local(p - self.middle)
    }
    fn level(&self, y: f32) -> bool {
        (y - self.low).abs() < 1.2
    }
    /// Whether somebody is about to go through, and from which side. Who only walks past does not open it.
    pub fn wants(&self, who: &Walker) -> Option<f32> {
        let p = self.from(who.at.xz2());
        let to = Vec2::new(p.x.clamp(-self.half + 0.2, self.half - 0.2) - p.x, -p.y);
        let (far, speed) = (to.length(), who.velocity.length());
        if !self.level(who.at.y) || far > 5.0 {
            return None;
        }
        let comes = speed > 0.3 && self.local(who.velocity).dot(to) > 0.8 * speed * far && far < 1.1 + 0.55 * speed;
        let eye = if self.style == Style::Slides { 1.0 } else { 0.5 };
        (comes || far < eye).then_some(if p.y > 0.0 { 1.0 } else { -1.0 })
    }
    /// Whether somebody here would be hit by it as it shuts.
    pub fn blocks(&self, leaf: &Leaf, at: Vec3) -> bool {
        let p = self.from(at.xz2());
        // Inwards is -z here.
        let deep = -p.y * leaf.way;
        let swings = !self.style.slides() && (-0.45..2.0 * self.half + 0.35).contains(&deep);
        self.level(at.y) && p.x.abs() < self.half + 0.35 && (p.y.abs() < 0.45 || swings)
    }
    /// Whether the line between two places goes through the opening: the camera that still looks in from outside.
    pub fn between(&self, a: Vec3, b: Vec3) -> bool {
        let (p, q) = (self.from(a.xz2()), self.from(b.xz2()));
        if p.y * q.y >= 0.0 {
            return false;
        }
        let t = p.y / (p.y - q.y);
        let up = a.y + (b.y - a.y) * t;
        (p.x + (q.x - p.x) * t).abs() < self.half && up > self.low && up < self.high
    }
    pub fn solid(&self) -> Obb {
        let centre = Vec3::new(self.middle.x, (self.low + self.high) / 2.0, self.middle.y);
        let mut solid = Obb::new(centre, Vec3::new(self.half * 2.0, self.high - self.low, 0.08), self.turn, 0.0, Stops::Solid);
        solid.gives = true;
        solid
    }
    /// Width and height of one leaf.
    pub fn size(&self) -> Vec2 {
        let wide = if self.style.slides() { self.half } else { self.half * 2.0 };
        Vec2::new(wide - 0.01, self.high - self.low - 0.03)
    }
    /// Where the foot of each leaf's outer edge is, and its yaw. A leaf goes along +x from there.
    pub fn leaves(&self, leaf: &Leaf) -> Vec<(Vec3, f32)> {
        let s = leaf.open * leaf.open * (3.0 - 2.0 * leaf.open);
        let turn = self.turn + if self.out > 0.0 { 0.0 } else { PI };
        let (across, _) = self.axes();
        let at = |x: f32| {
            let on = self.middle + across * (x * self.out);
            Vec3::new(on.x, self.low + 0.015, on.y)
        };
        match self.style {
            Style::Slides | Style::Lift => {
                let edge = self.half + s * self.slides;
                vec![(at(-edge), turn), (at(edge), turn + PI)]
            }
            _ => vec![(at(-self.half), turn + s * leaf.way * 1.5)],
        }
    }
    /// The boxes of one leaf in its own frame: centre, size, colour, and whether one sees through.
    pub fn boxes(&self) -> Vec<(Vec3, Vec3, u32, bool)> {
        let Vec2 { x: w, y: h } = self.size();
        let mut all = Vec::new();
        let mut put = |x: [f32; 2], y: [f32; 2], t: f32, colour: u32, glass: bool| {
            let centre = Vec3::new((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0, 0.0);
            all.push((centre, Vec3::new(x[1] - x[0], y[1] - y[0], t), colour, glass));
        };
        if self.is_street() && self.style == Style::Wood {
            // A house's front door: two panels in the building's colour, a frame, a handle, a kick plate and a threshold at the foot.
            let panel = self.colour;
            put([0.0, w], [0.0, h], 0.05, FRAME, false);
            for y in [[0.22, 0.95], [1.1, h - 0.14]] {
                put([0.08, w - 0.08], y, 0.07, panel, false);
            }
            put([0.0, w], [0.0, 0.22], 0.06, 0x8a9296, false);
            put([w - 0.12, w - 0.07], [0.95, 1.05], 0.12, HANDLE, false);
            // A threshold strip along the foot, proud of the leaf: the sill the door shuts onto.
            put([0.0, w], [0.0, 0.03], 0.12, 0x6b6158, false);
            return all;
        }
        if self.style == Style::Wood {
            const TEAL: u32 = 0x2f7f86;
            put([0.0, w], [0.0, h], 0.05, TEAL, false);
            for y in [[0.2, 0.85], [1.15, h - 0.2]] {
                put([0.16, w - 0.16], y, 0.07, 0x3d929a, false);
            }
            put([w - 0.13, w - 0.06], [0.97, 1.04], 0.16, 0xc9a94e, false);
            return all;
        }
        if self.style == Style::Lift {
            put([0.0, w], [0.0, h], 0.04, 0xa9adae, false);
            put([w * 0.5 - 0.01, w * 0.5 + 0.01], [0.05, h - 0.05], 0.05, 0x7f8486, false);
            put([w - 0.012, w], [0.0, h], 0.05, 0x55585a, false);
            return all;
        }
        let (stile, foot) = (0.06, 0.24);
        put([0.0, stile], [0.0, h], 0.05, FRAME, false);
        put([w - stile, w], [0.0, h], 0.05, FRAME, false);
        put([stile, w - stile], [0.0, foot], 0.05, FRAME, false);
        put([stile, w - stile], [h - 0.09, h], 0.05, FRAME, false);
        put([stile, w - stile], [foot, h - 0.09], 0.012, 0x5f7f8a, true);
        put([w - 0.15, w - 0.11], [0.75, 1.4], 0.14, HANDLE, false);
        all
    }
}

trait Flat {
    fn xz2(self) -> Vec2;
}
impl Flat for Vec3 {
    fn xz2(self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
}

const FRAME: u32 = 0x3c464b;
const HANDLE: u32 = 0xd7dbde;
/// The export's door of the first home.
const HOME: u32 = 0x2f7f86;

/// The style of a room's doors, half the opening, how far the leaves are before the inner face of the wall, the upper edge over the
/// floor, and how far a leaf slides. Measured in the export like the rooms. Garages have shutters, and the houses that the economy
/// builds have doors of their own.
fn hangs(kind: Kind) -> Option<(Style, f32, f32, f32, f32)> {
    use Style::*;
    Some(match kind {
        Kind::Garage | Kind::Cabin | Kind::House | Kind::Landing | Kind::Roof => return None,
        // In the middle of the wall between it and the landing.
        Kind::Apartment => (Wood, 0.54, 0.1, 2.14, 0.0),
        Kind::Fuel => (Slides, 1.22, 0.265, 2.41, 1.2),
        // The two doors are 2 m apart.
        Kind::Grocer => (Slides, 1.215, 0.215, 2.42, 0.97),
        Kind::Arms | Kind::Jeweller | Kind::Pharmacy => (Slides, 0.91, 0.205, 2.11, 0.9),
        Kind::Motel => (Slides, 0.91, 0.345, 2.11, 0.9),
        Kind::Flats => (Slides, 1.215, 0.2, 2.72, 1.2),
        Kind::Tower => (Slides, 1.215, 0.25, 2.72, 1.2),
        Kind::Store => (Wood, 0.49, 0.16, 2.13, 0.0),
        _ => (Glass, 0.55, 0.01, 2.19, 0.0),
    })
}

/// Every door, always in the same order: those of the lifts come last.
pub fn doors(rooms: &[Room]) -> Vec<Door> {
    let mut all = Vec::new();
    for (i, room) in rooms.iter().enumerate() {
        let Some((style, half, off, high, slides)) = hangs(room.kind) else { continue };
        for [a, b] in &room.doors {
            let middle = room.at((a + b) / 2.0, -off);
            all.push(Door {
                room: i,
                style,
                middle,
                out: room.out,
                half,
                low: room.floor,
                high: room.floor + high,
                slides,
                turn: 0.0,
                colour: 0,
            });
        }
    }
    for (i, room) in rooms.iter().enumerate() {
        let Some(a) = room.cabin() else { continue };
        let (middle, low) = (room.at(a, room.depth() - DEEP - WALL / 2.0), room.floor);
        all.push(Door {
            room: i,
            style: Style::Lift,
            middle,
            out: room.out,
            half: GAP,
            low,
            high: low + LINTEL,
            slides: 0.5,
            turn: 0.0,
            colour: 0,
        });
    }
    all
}

/// The front door of a home, on a street wall: its middle on the wall, the wall's outward normal, the ground under it, and its style. A
/// door of 0.9 m and 2.15 m, one leaf on hinges (or two of glass that slide, for flats).
pub fn street(middle: Vec2, normal: Vec2, low: f32, style: Style, colour: u32) -> Door {
    // Outwards is (sin turn, cos turn): the normal, so the frame's outward direction is the wall's.
    let turn = normal.x.atan2(normal.y);
    let slides = if matches!(style, Style::Slides | Style::Lift) { 0.4 } else { 0.0 };
    Door { room: STREET, style, middle, out: 1.0, half: 0.45, low, high: low + 2.15, slides, turn, colour }
}

/// Whether this box of the export is a painted part of a door that really hangs there now.
pub fn is_drawn(centre: Vec3, size: Vec3, colour: u32) -> bool {
    static DOORS: LazyLock<Vec<Door>> = LazyLock::new(|| doors(&rooms()));
    if !matches!(colour, FRAME | HANDLE | HOME) || centre.y > 3.2 || size.x > 2.45 {
        return false;
    }
    DOORS.iter().filter(|d| d.style != Style::Lift).any(|d| {
        let p = d.from(centre.xz2());
        p.x.abs() + size.x / 2.0 < d.half + 0.012 && p.y.abs() < 0.3 && centre.y + size.y / 2.0 < d.high + 0.12
    })
}

#[cfg(test)]
mod street_tests {
    use super::*;

    /// A street door on any wall: the outside is on the frame's outward side, the inside on the other, and the leaves stand on its middle.
    #[test]
    fn a_street_door_faces_its_wall_at_any_angle() {
        for normal in [Vec2::Y, Vec2::NEG_Y, Vec2::X, Vec2::NEG_X, Vec2::new(0.6, 0.8).normalize()] {
            let middle = Vec2::new(10.0, -4.0);
            let d = street(middle, normal, 0.0, Style::Wood, 0x123456);
            let out = d.from(middle + normal * 0.5);
            let inside = d.from(middle - normal * 0.5);
            assert!(out.y > 0.49 && out.y < 0.51, "{normal:?}: outside is {out:?}");
            assert!(inside.y < -0.49 && inside.y > -0.51, "{normal:?}: inside is {inside:?}");
            assert!(out.x.abs() < 1e-4 && inside.x.abs() < 1e-4, "{normal:?}: on the middle");
            // The leaf's foot is on the middle: its one leaf goes along the wall.
            let (foot, _) = d.leaves(&Leaf::default())[0];
            assert!((Vec2::new(foot.x, foot.z) - middle).length() <= d.half + 1e-3, "{normal:?}: {foot:?}");
        }
    }

    /// A shut street door stops a person and a shot at its middle, on any wall.
    #[test]
    fn a_shut_street_door_stops_a_person_and_a_shot() {
        use oc_city::collide::World;
        let middle = Vec2::new(3.0, 7.0);
        let d = street(middle, Vec2::X, 0.0, Style::Wood, 0x123456);
        let world = World::from_boxes(vec![d.solid()]);
        let mut person = false;
        world.solids_between(middle - Vec2::splat(1.0), middle + Vec2::splat(1.0), 0.0, 2.0, |b| {
            person |= b.touches(middle, 0.3);
        });
        assert!(person, "a person at the middle of a shut door is not stopped");
        // A shot fired from 2 m outside at chest height, straight through the middle, travels less than 2 m.
        let origin = Vec3::new(middle.x + 2.0, 1.0, middle.y);
        let travelled = world.sweep(origin, -Vec3::X, 5.0, 0.02);
        assert!(travelled < 2.0, "a shot went through the shut door: {travelled}");
    }
}
