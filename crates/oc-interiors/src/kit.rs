//! The furniture, each piece built of a few boxes and set down facing one of four ways. It has no more solids than it needs: one
//! low box for a table or a chair, nothing for what hangs on a wall.

use crate::{
    Piece, Skin,
    rooms::{Room, side::*},
    shell::Style,
};
use glam::{Vec2, Vec3};
use oc_economy::backroom::{Back, CASE, CLOTH, DOOR_HIGH, GLASS};
use oc_sky::art::{Canvas, width};
use std::f32::consts::{FRAC_PI_2, PI};

/// Where a thing stands, across and deep, and which way its front looks.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub x: f32,
    pub d: f32,
    pub looks: Looks,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looks {
    /// To the door, as what stands at the back wall.
    Out,
    /// To the right, as what stands at the left wall.
    Right,
    /// Into the room.
    In,
    /// To the left, as what stands at the right wall.
    Left,
}
impl Spot {
    pub fn facing(self, looks: Looks) -> Spot {
        Spot { looks, ..self }
    }
}
pub const fn at(x: f32, d: f32, looks: Looks) -> Spot {
    Spot { x, d, looks }
}

type Look = (u32, Skin);
type Range = [f32; 2];
/// All sides but the one on the floor.
const OPEN: u8 = RIGHT | LEFT | TOP | FRONT | BACK;
/// And but the one at the wall.
const WALL: u8 = RIGHT | LEFT | TOP | FRONT;

const STEEL: u32 = 0x9aa0a3;
const DARK: u32 = 0x2b2c30;
const PAPER: u32 = 0xe6dfc8;

pub struct Kit<'a> {
    pub room: &'a Room,
    pub style: Style,
    pub all: Vec<Piece>,
    pub seats: Vec<Perch>,
}

/// A place to sit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perch {
    /// The floor right under the hips.
    pub at: Vec3,
    /// The top of the seat over that floor.
    pub up: f32,
    /// Which way one looks.
    pub yaw: f32,
    /// Where one gets in when a table is before it.
    pub from: Option<Vec2>,
}

impl Kit<'_> {
    /// A box as somebody sees it who stands before the thing: to the right, up, and towards them.
    pub fn part(&mut self, s: Spot, r: Range, u: Range, f: Range, (colour, skin): Look, faces: u8) {
        let place = |r: f32, f: f32| match s.looks {
            Looks::Out => (s.x + r, s.d - f),
            Looks::Right => (s.x + f, s.d + r),
            Looks::In => (s.x - r, s.d + f),
            Looks::Left => (s.x - f, s.d - r),
        };
        let turned = match s.looks {
            Looks::Out => [RIGHT, LEFT, FRONT, BACK],
            Looks::Right => [BACK, FRONT, RIGHT, LEFT],
            Looks::In => [LEFT, RIGHT, BACK, FRONT],
            Looks::Left => [FRONT, BACK, LEFT, RIGHT],
        };
        let sides = [RIGHT, LEFT, FRONT, BACK].into_iter().zip(turned).filter(|(bit, _)| faces & bit != 0);
        let faces = sides.fold(faces & (TOP | UNDER), |all, (_, to)| all | to);
        let (a, b) = (place(r[0], f[0]), place(r[1], f[1]));
        let low = [a.0.min(b.0), u[0], a.1.min(b.1)];
        self.all.push(self.room.piece(low, [a.0.max(b.0), u[1], a.1.max(b.1)], colour, skin, faces));
    }
    /// Somebody can sit here: to the right and towards the front of the thing. `turn` is how far they look to its right.
    fn seat(&mut self, s: Spot, [r, f]: [f32; 2], up: f32, turn: f32, from: Option<[f32; 2]>) {
        let place = |[r, f]: [f32; 2]| match s.looks {
            Looks::Out => self.room.at(s.x + r, s.d - f),
            Looks::Right => self.room.at(s.x + f, s.d + r),
            Looks::In => self.room.at(s.x - r, s.d + f),
            Looks::Left => self.room.at(s.x - f, s.d - r),
        };
        let at = place([r, f]);
        let way = place([r + turn.sin(), f + turn.cos()]) - at;
        let perch = Perch { at: Vec3::new(at.x, self.room.floor, at.y), up, yaw: way.x.atan2(way.y), from: from.map(place) };
        self.seats.push(perch);
    }
    /// Something in the way that is not drawn itself.
    fn stop(&mut self, s: Spot, r: Range, u: Range, f: Range) {
        self.part(s, r, u, f, (0, Skin::Plain), 0);
        self.all.last_mut().unwrap().solid = true;
    }
    fn plain(&mut self, s: Spot, r: Range, u: Range, f: Range, colour: u32) {
        self.part(s, r, u, f, (colour, Skin::Plain), OPEN);
    }

    /// Letters on a wall or a board, `pixel` metres to each of their dots. The spot is their middle.
    pub fn text(&mut self, s: Spot, up: f32, text: &str, pixel: f32, look: Look) {
        let wide = width(text);
        let mut dots = Canvas::new(wide, 7, [0; 4]);
        dots.text(0, 0, 1, text, [255; 4]);
        let mut left: Vec<bool> = dots.px.iter().map(|p| p[3] > 0).collect();
        while let Some(i) = left.iter().position(|dot| *dot) {
            // As long a stroke as there is, down or to the right.
            let (x, y) = (i % wide, i / wide);
            let right = (x..wide).take_while(|x| left[y * wide + x]).count();
            let down = (y..7).take_while(|y| left[y * wide + x]).count();
            let (w, h) = if right >= down { (right, 1) } else { (1, down) };
            for row in y..y + h {
                left[row * wide + x..row * wide + x + w].fill(false);
            }
            let r = [x as f32 - wide as f32 / 2.0, (x + w) as f32 - wide as f32 / 2.0].map(|v| v * pixel);
            let u = [up + (3.5 - (y + h) as f32) * pixel, up + (3.5 - y as f32) * pixel];
            self.part(s, r, u, [0.0, 0.012], look, FRONT);
        }
    }
    /// A board with letters.
    pub fn sign(&mut self, s: Spot, up: f32, text: &str, pixel: f32, back: u32, ink: u32) {
        let (w, h) = ((width(text) as f32 + 5.0) * pixel / 2.0, 5.5 * pixel);
        self.part(s, [-w, w], [up - h, up + h], [0.0, 0.04], (back, Skin::Plain), OPEN | UNDER);
        self.text(Self::before(s, 0.055), up, text, pixel, (ink, Skin::Plain));
    }
    /// Letters that shine by themselves, on a dark board.
    pub fn neon(&mut self, s: Spot, up: f32, text: &str, pixel: f32, ink: u32) {
        let (w, h) = ((width(text) as f32 + 5.0) * pixel / 2.0, 5.5 * pixel);
        self.part(s, [-w, w], [up - h, up + h], [0.0, 0.05], (DARK, Skin::Plain), OPEN | UNDER);
        self.text(Self::before(s, 0.065), up, text, pixel, (ink, Skin::Glow));
    }
    /// The same place, a little nearer to whoever looks at it.
    pub fn before(s: Spot, f: f32) -> Spot {
        match s.looks {
            Looks::Out => Spot { d: s.d - f, ..s },
            Looks::Right => Spot { x: s.x + f, ..s },
            Looks::In => Spot { d: s.d + f, ..s },
            Looks::Left => Spot { x: s.x - f, ..s },
        }
    }
    /// A picture in a frame: a sky, something round before it, and a stripe with small print.
    pub fn poster(&mut self, s: Spot, up: f32, sky: u32, thing: u32) {
        self.part(s, [-0.36, 0.36], [up - 0.5, up + 0.5], [0.0, 0.03], (DARK, Skin::Plain), OPEN | UNDER);
        self.part(s, [-0.32, 0.32], [up - 0.46, up + 0.46], [0.03, 0.045], (sky, Skin::Plain), FRONT);
        self.part(s, [-0.18, 0.18], [up - 0.14, up + 0.26], [0.045, 0.06], (thing, Skin::Plain), FRONT);
        self.part(s, [-0.25, 0.25], [up - 0.06, up + 0.18], [0.045, 0.065], (thing, Skin::Plain), FRONT);
        self.part(s, [-0.32, 0.32], [up - 0.46, up - 0.28], [0.045, 0.06], (PAPER, Skin::Plain), FRONT);
    }

    // ---- what the city already has, dressed up ----------------------------------------------------------------------------
    /// Round a counter of the city: panels and a top that stands out a little.
    pub fn counter(&mut self, x: Range, high: f32, d: Range) {
        let s = at((x[0] + x[1]) / 2.0, (d[0] + d[1]) / 2.0, Looks::Out);
        let (w, t) = ((x[1] - x[0]) / 2.0 + 0.035, (d[1] - d[0]) / 2.0 + 0.035);
        let Style { dado, trim, .. } = self.style;
        self.part(s, [-w, w], [0.0, high], [-t, t], dado, OPEN);
        self.plain(s, [-w - 0.02, w + 0.02], [0.0, 0.1], [-t - 0.02, t + 0.02], trim);
        self.part(s, [-w - 0.05, w + 0.05], [high - 0.02, high + 0.04], [-t - 0.05, t + 0.05], (trim, Skin::Plain), OPEN | UNDER);
    }
    /// Round a shelf of the city: goods on the sides in `fronts` (bits as seen from the door), boards on the others.
    pub fn stock(&mut self, x: Range, u: Range, d: Range, goods: Skin, fronts: u8) {
        let s = at((x[0] + x[1]) / 2.0, (d[0] + d[1]) / 2.0, Looks::Out);
        let (w, t) = ((x[1] - x[0]) / 2.0 + 0.035, (d[1] - d[0]) / 2.0 + 0.035);
        self.part(s, [-w, w], u, [-t, t], (0xffffff, goods), fronts);
        let trim = self.style.trim;
        self.part(s, [-w, w], [u[0], u[1] + 0.03], [-t, t], (trim, Skin::Plain), OPEN & !fronts);
    }

    // ---- shops --------------------------------------------------------------------------------------------------------------
    /// A till that looks at its keeper, so the customer sees the back of it.
    pub fn till(&mut self, s: Spot, up: f32) {
        self.plain(s, [-0.2, 0.2], [up, up + 0.13], [-0.18, 0.18], DARK);
        self.plain(s, [-0.16, 0.16], [up + 0.13, up + 0.34], [-0.02, 0.06], 0x4a4d52);
        self.part(s, [-0.13, 0.13], [up + 0.16, up + 0.31], [0.06, 0.07], (0x9fd0a8, Skin::Glow), FRONT);
    }
    /// A shelf of our own at a wall.
    pub fn shelf(&mut self, s: Spot, wide: f32, high: f32, goods: Skin) {
        let (w, trim) = (wide / 2.0, self.style.trim);
        self.part(s, [-w, w], [0.0, high], [0.0, 0.42], (0xffffff, goods), FRONT);
        self.part(s, [-w - 0.03, w + 0.03], [0.0, high + 0.04], [0.0, 0.44], (trim, Skin::Plain), RIGHT | LEFT | TOP);
        self.stop(s, [-w, w], [0.0, high], [0.0, 0.42]);
    }
    /// A shelf in the middle of the room with goods on both long sides.
    pub fn aisle(&mut self, s: Spot, wide: f32, high: f32, goods: Skin) {
        let (w, trim) = (wide / 2.0, self.style.trim);
        self.part(s, [-w, w], [0.0, high], [-0.35, 0.35], (0xffffff, goods), FRONT | BACK);
        self.part(s, [-w - 0.03, w + 0.03], [0.0, high + 0.04], [-0.37, 0.37], (trim, Skin::Plain), RIGHT | LEFT | TOP);
        self.stop(s, [-w, w], [0.0, high], [-0.35, 0.35]);
    }
    /// A low glass case with things in it.
    pub fn case(&mut self, s: Spot, wide: f32) {
        let (w, dado, trim) = (wide / 2.0, self.style.dado, self.style.trim);
        self.part(s, [-w, w], [0.0, 0.5], [-0.3, 0.3], dado, OPEN);
        self.part(s, [-w + 0.03, w - 0.03], [0.5, 0.92], [-0.27, 0.27], (0xd8e2e4, Skin::Gear), OPEN);
        self.part(s, [-w, w], [0.92, 0.96], [-0.3, 0.3], (trim, Skin::Plain), OPEN | UNDER);
        self.stop(s, [-w, w], [0.0, 0.96], [-0.3, 0.3]);
    }
    /// A glass case whose goods and pane the theft system lays out: what is left of it here is the base and the posts.
    pub fn show_case(&mut self, s: Spot) {
        let ([w, t], dado, trim) = (CASE, self.style.dado, self.style.trim);
        self.part(s, [-w, w], [0.0, CLOTH - 0.04], [-t, t], dado, OPEN);
        self.part(s, [-w, w], [CLOTH - 0.04, CLOTH - 0.01], [-t, t], (trim, Skin::Plain), OPEN | UNDER);
        self.part(s, [-w + 0.03, w - 0.03], [CLOTH - 0.01, CLOTH], [-t + 0.03, t - 0.03], (0x5a2038, Skin::Plain), TOP);
        for (r, f) in [(-w, -t), (-w, t), (w, -t), (w, t)] {
            self.plain(s, [r - 0.012, r + 0.012], [CLOTH - 0.01, GLASS], [f - 0.012, f + 0.012], 0xc9a94e);
        }
        self.stop(s, [-w, w], [0.0, GLASS], [-t, t]);
    }
    /// A tall fridge, bright inside.
    pub fn fridge(&mut self, s: Spot, body: u32) {
        self.part(s, [-0.4, 0.4], [0.0, 2.0], [0.0, 0.62], (body, Skin::Plain), WALL);
        self.part(s, [-0.34, 0.34], [0.25, 1.72], [0.62, 0.635], (0xffffff, Skin::Bottles), FRONT);
        self.part(s, [-0.34, 0.34], [1.76, 1.95], [0.62, 0.64], (0xd6eef2, Skin::Glow), FRONT);
        self.stop(s, [-0.4, 0.4], [0.0, 2.0], [0.0, 0.62]);
    }
    /// Boxes on a pallet.
    pub fn crates(&mut self, s: Spot, colour: u32) {
        self.part(s, [-0.5, 0.1], [0.0, 0.5], [-0.3, 0.3], (colour, Skin::Boards), OPEN);
        self.part(s, [0.13, 0.55], [0.0, 0.42], [-0.25, 0.25], (colour, Skin::Boards), OPEN);
        self.part(s, [-0.4, 0.05], [0.5, 0.9], [-0.22, 0.22], (colour, Skin::Boards), OPEN);
        self.stop(s, [-0.5, 0.55], [0.0, 0.8], [-0.3, 0.3]);
    }
    /// A stand of fruit or vegetables: a sloping heap in a wooden tray.
    pub fn produce(&mut self, s: Spot, colours: [u32; 3]) {
        self.part(s, [-0.9, 0.9], [0.0, 0.72], [-0.45, 0.45], (0x8c6b43, Skin::Boards), OPEN);
        for (i, colour) in colours.into_iter().enumerate() {
            let r = -0.87 + i as f32 * 0.6;
            self.part(s, [r, r + 0.54], [0.72, 0.84], [-0.42, 0.42], (colour, Skin::Leaf), OPEN);
            self.part(s, [r + 0.08, r + 0.46], [0.84, 0.94], [-0.36, 0.1], (colour, Skin::Leaf), OPEN);
        }
        self.stop(s, [-0.9, 0.9], [0.0, 0.8], [-0.45, 0.45]);
    }
    /// Clothes on a rail.
    pub fn rail(&mut self, s: Spot, wide: f32, colours: &[u32]) {
        let w = wide / 2.0;
        for r in [-w, w] {
            self.plain(s, [r - 0.025, r + 0.025], [0.0, 1.55], [-0.025, 0.025], STEEL);
            self.plain(s, [r - 0.03, r + 0.03], [0.0, 0.05], [-0.28, 0.28], STEEL);
        }
        self.plain(s, [-w, w], [1.5, 1.54], [-0.02, 0.02], STEEL);
        let count = (wide / 0.15) as usize;
        for i in 0..count {
            let r = -w + 0.1 + i as f32 * (wide - 0.2) / count as f32;
            let low = 0.55 + (i * 7 % 4) as f32 * 0.1;
            self.plain(s, [r, r + 0.09], [low, 1.48], [-0.22, 0.22], colours[(i * 5 + i / 3) % colours.len()]);
        }
        self.stop(s, [-w, w], [0.0, 1.5], [-0.24, 0.24]);
    }
    /// A dressed dummy.
    pub fn dummy(&mut self, s: Spot, up: f32, coat: u32, legs: u32) {
        self.plain(s, [-0.13, 0.13], [up, up + 0.75], [-0.09, 0.09], legs);
        self.plain(s, [-0.24, 0.24], [up + 0.7, up + 1.35], [-0.13, 0.13], coat);
        self.plain(s, [-0.09, 0.09], [up + 1.38, up + 1.62], [-0.1, 0.1], 0xd9cbb4);
    }
    /// Long guns side by side on a board, in two rows.
    pub fn guns(&mut self, s: Spot, wide: f32) {
        let w = wide / 2.0;
        self.part(s, [-w, w], [1.15, 3.0], [0.0, 0.05], (0x6b5138, Skin::Boards), OPEN | UNDER);
        let count = (wide / 1.3) as usize;
        for i in 0..count * 3 {
            let (row, col) = (i / count, i % count);
            let r = -w + (col as f32 + 0.5) * wide / count as f32;
            let u = 1.5 + row as f32 * 0.52;
            let (long, wood) = (0.38 + (i * 3 % 4) as f32 * 0.06, [0x7a4a28, 0x3b3d3a, 0x59422e][i % 3]);
            self.plain(s, [r - 0.5, r - 0.18], [u - 0.09, u + 0.04], [0.05, 0.1], wood);
            self.plain(s, [r - 0.2, r + 0.12], [u - 0.03, u + 0.07], [0.05, 0.11], DARK);
            self.plain(s, [r + 0.1, r + 0.1 + long], [u + 0.01, u + 0.05], [0.05, 0.09], 0x46484c);
            self.plain(s, [r - 0.08, r - 0.02], [u - 0.14, u - 0.03], [0.05, 0.1], DARK);
        }
    }
    /// Screens of several sizes on a wall, all on.
    pub fn screens(&mut self, s: Spot) {
        let shows = [0x6fb7c9, 0xd9925a, 0x83b06a, 0xc96f86, 0x7d86c9];
        for (i, (r, u, half)) in
            [(-1.7, 2.1, 0.55), (-0.45, 2.3, 0.42), (0.75, 2.05, 0.6), (-0.5, 1.45, 0.36), (1.9, 2.35, 0.38)].into_iter().enumerate()
        {
            let high = half * 0.62;
            self.part(s, [r - half, r + half], [u - high, u + high], [0.0, 0.08], (DARK, Skin::Plain), OPEN | UNDER);
            let inner = [half - 0.05, high - 0.05];
            self.part(s, [r - inner[0], r + inner[0]], [u - inner[1], u + inner[1]], [0.08, 0.09], (shows[i], Skin::Glow), FRONT);
            let band = [u - inner[1], u - inner[1] * 0.3];
            self.part(s, [r - inner[0], r + inner[0] * 0.4], band, [0.09, 0.1], (0x2f4a3c, Skin::Glow), FRONT);
        }
    }

    // ---- to eat, to sit -------------------------------------------------------------------------------------------------------
    pub fn table(&mut self, s: Spot, w: f32, t: f32, top: u32) {
        self.plain(s, [-0.05, 0.05], [0.0, 0.72], [-0.05, 0.05], STEEL);
        self.plain(s, [-0.22, 0.22], [0.0, 0.04], [-0.22, 0.22], STEEL);
        self.part(s, [-w, w], [0.72, 0.77], [-t, t], (top, Skin::Plain), OPEN | UNDER);
        self.stop(s, [-w, w], [0.0, 0.77], [-t, t]);
    }
    pub fn chair(&mut self, s: Spot, colour: u32) {
        self.plain(s, [-0.2, 0.2], [0.42, 0.48], [-0.2, 0.2], colour);
        self.plain(s, [-0.2, 0.2], [0.48, 0.92], [-0.22, -0.17], colour);
        for r in [-0.19, 0.15] {
            self.plain(s, [r, r + 0.04], [0.0, 0.42], [-0.19, 0.19], DARK);
        }
        self.stop(s, [-0.2, 0.2], [0.0, 0.9], [-0.22, 0.2]);
        self.seat(s, [0.0, 0.0], 0.48, 0.0, None);
    }
    pub fn stool(&mut self, s: Spot, seat: u32) {
        self.plain(s, [-0.04, 0.04], [0.0, 0.62], [-0.04, 0.04], STEEL);
        self.plain(s, [-0.15, 0.15], [0.0, 0.03], [-0.15, 0.15], STEEL);
        self.plain(s, [-0.17, 0.17], [0.62, 0.72], [-0.17, 0.17], seat);
        self.stop(s, [-0.17, 0.17], [0.0, 0.72], [-0.17, 0.17]);
        // It stands before a counter.
        self.seat(s, [0.0, 0.0], 0.72, PI, None);
    }
    /// A table between two padded benches, its short side at the wall.
    pub fn booth(&mut self, s: Spot, seat: u32, top: u32) {
        for (back, front) in [(-0.95, -0.42), (0.95, 0.42)] {
            let (r, high) = (f32::min(back, front), if back < 0.0 { [-0.95, -0.83] } else { [0.83, 0.95] });
            self.plain(s, [r, r + 0.53], [0.0, 0.16], [0.0, 1.2], DARK);
            self.plain(s, [r, r + 0.53], [0.16, 0.48], [0.0, 1.2], seat);
            self.plain(s, high, [0.48, 1.12], [0.0, 1.2], seat);
            self.plain(s, [high[0] - 0.01, high[1] + 0.01], [1.12, 1.17], [0.0, 1.22], PAPER);
        }
        self.plain(s, [-0.05, 0.05], [0.0, 0.72], [0.5, 0.6], STEEL);
        self.part(s, [-0.36, 0.36], [0.72, 0.78], [0.0, 1.15], (top, Skin::Plain), OPEN | UNDER);
        // Salt, pepper and a bottle at the wall.
        for (r, high, colour) in [(-0.1, 0.1, PAPER), (0.0, 0.1, 0x4a4036), (0.1, 0.2, 0xa8322a)] {
            self.plain(s, [r - 0.03, r + 0.03], [0.78, 0.78 + high], [0.1, 0.16], colour);
        }
        self.stop(s, [-0.95, 0.95], [0.0, 1.1], [0.0, 1.2]);
        for side in [-1.0, 1.0] {
            for f in [0.88, 0.36] {
                self.seat(s, [side * 0.64, f], 0.48, -side * FRAC_PI_2, Some([side * 0.64, 1.56]));
            }
        }
    }
    /// A row of seats at a wall.
    pub fn bench(&mut self, s: Spot, wide: f32, colour: u32) {
        let w = wide / 2.0;
        self.plain(s, [-w, w], [0.4, 0.47], [0.05, 0.5], colour);
        self.plain(s, [-w, w], [0.47, 0.88], [0.03, 0.09], colour);
        for r in [-w + 0.1, w - 0.16] {
            self.plain(s, [r, r + 0.06], [0.0, 0.4], [0.08, 0.46], STEEL);
        }
        self.stop(s, [-w, w], [0.0, 0.85], [0.0, 0.5]);
        self.row(s, w - 0.05, 0.3, 0.47);
    }
    /// As many seats side by side as there is room for.
    fn row(&mut self, s: Spot, half: f32, f: f32, up: f32) {
        let count = (half * 2.0 / 0.62).floor().max(1.0);
        for i in 0..count as usize {
            self.seat(s, [((i as f32 + 0.5) / count * 2.0 - 1.0) * half, f], up, 0.0, None);
        }
    }
    /// Arms and a back round a plain block of the city, or a whole sofa.
    pub fn sofa(&mut self, s: Spot, half: f32, colour: u32, solid: bool) {
        self.plain(s, [-half - 0.04, half + 0.04], [0.0, 0.46], [-0.49, 0.49], colour);
        self.plain(s, [-half - 0.04, half + 0.04], [0.46, 0.94], [-0.49, -0.2], colour);
        for r in [-half - 0.05, half - 0.13] {
            self.plain(s, [r, r + 0.18], [0.0, 0.66], [-0.5, 0.52], colour);
        }
        self.row(s, half - 0.13, 0.02, 0.46);
        if solid {
            self.stop(s, [-half - 0.05, half + 0.05], [0.0, 0.9], [-0.5, 0.5]);
        }
    }
    pub fn plant(&mut self, s: Spot) {
        self.plain(s, [-0.17, 0.17], [0.0, 0.38], [-0.17, 0.17], 0xa3603f);
        self.part(s, [-0.3, 0.3], [0.42, 0.85], [-0.3, 0.3], (0x4f7f45, Skin::Leaf), OPEN | UNDER);
        self.part(s, [-0.2, 0.22], [0.8, 1.3], [-0.22, 0.18], (0x5d9150, Skin::Leaf), OPEN);
        self.plain(s, [-0.03, 0.03], [0.36, 0.45], [-0.03, 0.03], 0x5a4430);
        self.stop(s, [-0.2, 0.2], [0.0, 1.0], [-0.2, 0.2]);
    }
    /// A carpet: two colours, flat on the floor and under the feet's shadows.
    pub fn rug(&mut self, s: Spot, w: f32, t: f32, colour: u32, edge: u32) {
        self.part(s, [-w, w], [0.0, 0.0125], [-t, t], (edge, Skin::Plain), TOP);
        self.part(s, [-w + 0.15, w - 0.15], [0.0, 0.015], [-t + 0.15, t - 0.15], (colour, Skin::Plain), TOP);
    }

    // ---- trades -----------------------------------------------------------------------------------------------------------------
    pub fn barber_chair(&mut self, s: Spot) {
        let seat = 0x8f2f2f;
        self.plain(s, [-0.24, 0.24], [0.0, 0.05], [-0.24, 0.24], STEEL);
        self.plain(s, [-0.06, 0.06], [0.05, 0.42], [-0.06, 0.06], STEEL);
        self.plain(s, [-0.27, 0.27], [0.42, 0.58], [-0.25, 0.27], seat);
        self.plain(s, [-0.25, 0.25], [0.58, 1.2], [-0.3, -0.2], seat);
        self.plain(s, [-0.14, 0.14], [1.22, 1.4], [-0.29, -0.21], seat);
        for r in [-0.33, 0.27] {
            self.plain(s, [r, r + 0.06], [0.58, 0.78], [-0.22, 0.2], STEEL);
        }
        self.plain(s, [-0.18, 0.18], [0.16, 0.2], [0.3, 0.5], STEEL);
        self.stop(s, [-0.33, 0.33], [0.0, 1.2], [-0.3, 0.3]);
        self.seat(s, [0.0, 0.02], 0.58, 0.0, None);
    }
    /// Seen from any side but the front it is a cold pale glass; nothing is mirrored.
    pub fn mirror(&mut self, s: Spot, wide: f32, low: f32, high: f32) {
        let w = wide / 2.0;
        self.part(s, [-w - 0.05, w + 0.05], [low - 0.05, high + 0.05], [0.0, 0.04], (0xb79a5c, Skin::Plain), OPEN | UNDER);
        self.part(s, [-w, w], [low, high], [0.04, 0.052], (0x9fb9c2, Skin::Glass), FRONT);
        for r in [-w * 0.5, w * 0.2] {
            self.part(s, [r, r + 0.05], [low + 0.05, high - 0.05], [0.052, 0.06], (0xc4d6da, Skin::Plain), FRONT);
        }
    }
    /// The pole of barbers: red, white and blue bands.
    pub fn pole(&mut self, s: Spot, up: f32) {
        for i in 0..6 {
            let u = up + i as f32 * 0.13;
            self.plain(s, [-0.07, 0.07], [u, u + 0.13], [0.04, 0.18], [0xb03a34, PAPER, 0x3b5a94][i % 3]);
        }
        for u in [up - 0.07, up + 0.78] {
            self.plain(s, [-0.1, 0.1], [u, u + 0.07], [0.0, 0.21], STEEL);
        }
    }
    /// The door of a vault: a round plate of steps, bolts, and a wheel.
    pub fn vault(&mut self, s: Spot) {
        self.part(s, [-1.35, 1.35], [0.0, 2.55], [0.0, 0.1], (0x6f7478, Skin::Plain), OPEN);
        for (w, h) in [(1.1, 0.46), (0.95, 0.78), (0.78, 0.95), (0.46, 1.1)] {
            self.part(s, [-w, w], [1.27 - h, 1.27 + h], [0.1, 0.24], (0x9da4a8, Skin::Plain), OPEN | UNDER);
        }
        for (w, h) in [(0.62, 0.3), (0.3, 0.62)] {
            self.part(s, [-w, w], [1.27 - h, 1.27 + h], [0.24, 0.29], (0x858c91, Skin::Plain), OPEN | UNDER);
        }
        for (w, h) in [(0.42, 0.035), (0.035, 0.42)] {
            self.part(s, [-w, w], [1.27 - h, 1.27 + h], [0.33, 0.38], (0xc9a94e, Skin::Plain), OPEN | UNDER);
        }
        self.plain(s, [-0.09, 0.09], [1.18, 1.36], [0.29, 0.4], 0xc9a94e);
        for i in 0..3 {
            let u = 0.6 + i as f32 * 0.6;
            self.plain(s, [1.12, 1.3], [u, u + 0.16], [0.1, 0.2], 0xc9a94e);
        }
    }
    /// A wall between the sales floor and what is behind it, with a doorway for the staff, and what they have in there: the safe, the
    /// recorder on a desk and the box of the alarm. The theft system hangs the doors and lights the lamps.
    pub fn back_room(&mut self, b: &Back) {
        const THICK: f32 = 0.1;
        let (wide, high) = (self.room.half(), self.room.height());
        let wall = self.style.wall;
        let front = [b.low.y - THICK, b.low.y];
        let mut slab = |x: Range, u: Range, d: Range, faces: u8, solid: bool| {
            let mut piece = self.room.piece([x[0], u[0], d[0]], [x[1], u[1], d[1]], wall.0, wall.1, faces);
            piece.solid = solid;
            self.all.push(piece);
        };
        slab([b.low.x - THICK, b.door[0]], [0.0, high], front, FRONT | BACK | RIGHT | LEFT, true);
        slab([b.door[1], wide], [0.0, high], front, FRONT | BACK | LEFT, true);
        slab(b.door, [DOOR_HIGH, high], front, FRONT | BACK | UNDER, true);
        slab([b.low.x - THICK, b.low.x], [0.0, high], [b.low.y, self.room.depth()], RIGHT | LEFT, true);
        let middle = (b.door[0] + b.door[1]) / 2.0;
        self.sign(at(middle, front[0], Looks::Out), DOOR_HIGH + 0.24, "STAFF ONLY", 0.022, 0x8a2f28, PAPER);

        let (s, h) = (b.safe.hands, b.recorder.hands);
        let safe = at(s.x, s.z + 0.62, Looks::Out);
        // A box that is open to the front, so that one sees into it.
        let steel = (0x3f454c, Skin::Plain);
        for (r, u) in
            [([-0.36, -0.31], [0.0, 1.05]), ([0.31, 0.36], [0.0, 1.05]), ([-0.31, 0.31], [0.0, 0.1]), ([-0.31, 0.31], [1.0, 1.05])]
        {
            self.part(safe, r, u, [0.0, 0.62], steel, OPEN);
        }
        self.part(safe, [-0.31, 0.31], [0.1, 1.0], [0.0, 0.05], (0x23262a, Skin::Plain), FRONT);
        self.part(safe, [-0.31, 0.31], [0.52, 0.55], [0.05, 0.5], (0x5a6068, Skin::Plain), TOP | FRONT);
        self.stop(safe, [-0.36, 0.36], [0.0, 1.05], [0.0, 0.62]);

        let desk = at(h.x, h.z + 0.1, Looks::Out);
        self.part(desk, [-0.8, 0.8], [0.72, 0.78], [-0.32, 0.32], (0x7a6248, Skin::Boards), OPEN | UNDER);
        for r in [-0.78, 0.72] {
            self.plain(desk, [r, r + 0.06], [0.0, 0.72], [-0.3, 0.3], DARK);
        }
        self.stop(desk, [-0.8, 0.8], [0.0, 0.78], [-0.32, 0.32]);
        self.plain(desk, [-0.24, 0.24], [0.78, 0.92], [-0.16, 0.14], DARK);
        self.part(desk, [-0.2, 0.04], [0.83, 0.88], [0.14, 0.15], (0x55606a, Skin::Plain), FRONT);
        self.plain(desk, [0.34, 0.72], [0.8, 1.12], [-0.2, 0.06], 0x4c5054);
        self.part(desk, [0.37, 0.69], [0.85, 1.08], [0.06, 0.07], (0x7fa8b0, Skin::Glow), FRONT);

        let a = b.alarm.hands;
        let cover = at(a.x, b.low.y, Looks::In);
        self.plain(cover, [-0.17, 0.17], [a.y - 0.22, a.y + 0.22], [0.0, 0.07], 0xc7c3b4);
        for i in 0..6 {
            let (r, u) = (-0.1 + (i % 3) as f32 * 0.08, a.y - 0.12 + (i / 3) as f32 * 0.09);
            self.part(cover, [r, r + 0.05], [u, u + 0.05], [0.07, 0.085], (DARK, Skin::Plain), OPEN);
        }

        let c = b.camera;
        let eye = at(c.x, c.z, Looks::Out);
        self.plain(eye, [-0.02, 0.02], [c.y + 0.07, high], [-0.02, 0.02], STEEL);
        self.plain(eye, [-0.07, 0.07], [c.y - 0.07, c.y + 0.07], [-0.2, 0.12], 0xd6d6d0);
        self.part(eye, [-0.045, 0.045], [c.y - 0.05, c.y + 0.04], [0.12, 0.16], (DARK, Skin::Plain), OPEN | UNDER);
    }
    /// Glass over a counter, with a hole to speak through in the middle.
    pub fn panes(&mut self, s: Spot, half: f32, low: f32, high: f32) {
        for r in [-half, -0.42, 0.38, half - 0.04] {
            self.plain(s, [r, r + 0.04], [low, high], [-0.02, 0.02], 0xb79a5c);
        }
        for r in [[-half + 0.04, -0.42], [0.42, half - 0.04]] {
            self.part(s, r, [low, high], [-0.005, 0.005], (0xffffff, Skin::Pane), FRONT | BACK);
        }
        self.part(s, [-half, half], [high, high + 0.07], [-0.04, 0.04], (0xb79a5c, Skin::Plain), OPEN | UNDER);
    }
    /// Two posts and the rope between them.
    pub fn rope(&mut self, s: Spot, wide: f32) {
        let w = wide / 2.0;
        for r in [-w, w] {
            self.plain(s, [r - 0.03, r + 0.03], [0.0, 0.95], [-0.03, 0.03], 0xb79a5c);
            self.plain(s, [r - 0.12, r + 0.12], [0.0, 0.03], [-0.12, 0.12], 0xb79a5c);
        }
        self.part(s, [-w, w], [0.76, 0.82], [-0.02, 0.02], (0x8a2f3a, Skin::Plain), OPEN | UNDER);
        self.stop(s, [-w, w], [0.0, 0.9], [-0.03, 0.03]);
    }
    /// A desk with a lamp, papers and a chair behind it.
    pub fn desk(&mut self, s: Spot, colour: u32) {
        self.part(s, [-0.75, 0.75], [0.7, 0.76], [-0.38, 0.38], (colour, Skin::Boards), OPEN | UNDER);
        for r in [-0.72, 0.3] {
            self.part(s, [r, r + 0.42], [0.0, 0.7], [-0.34, 0.34], (colour, Skin::Boards), OPEN);
        }
        self.plain(s, [-0.2, 0.1], [0.76, 0.785], [-0.1, 0.15], PAPER);
        self.plain(s, [0.45, 0.57], [0.76, 0.8], [-0.1, 0.02], DARK);
        self.plain(s, [0.49, 0.53], [0.8, 1.08], [-0.06, -0.02], DARK);
        self.part(s, [0.4, 0.62], [1.08, 1.18], [-0.12, 0.08], (0x3f7a55, Skin::Glow), OPEN | UNDER);
        self.stop(s, [-0.75, 0.75], [0.0, 0.76], [-0.38, 0.38]);
        self.chair(Self::before(s, -0.75), 0x5b4a3c);
    }
    pub fn cabinet(&mut self, s: Spot, colour: u32) {
        self.part(s, [-0.24, 0.24], [0.0, 1.35], [0.0, 0.6], (colour, Skin::Plain), WALL);
        for i in 0..4 {
            let u = 0.06 + i as f32 * 0.32;
            self.part(s, [-0.2, 0.2], [u, u + 0.28], [0.6, 0.615], (colour + 0x0b0b0b, Skin::Plain), FRONT | TOP);
            self.part(s, [-0.07, 0.07], [u + 0.17, u + 0.2], [0.615, 0.64], (DARK, Skin::Plain), FRONT | TOP);
        }
        self.stop(s, [-0.24, 0.24], [0.0, 1.35], [0.0, 0.6]);
    }
    /// Photographs on a cork board, joined by red string.
    pub fn case_board(&mut self, s: Spot) {
        self.part(s, [-1.1, 1.1], [1.0, 2.3], [0.0, 0.04], (0x6b4c32, Skin::Plain), OPEN | UNDER);
        self.part(s, [-1.04, 1.04], [1.06, 2.24], [0.04, 0.05], (0xb08a5a, Skin::Plain), FRONT);
        let faces = [(-0.8, 1.95), (-0.25, 2.02), (0.35, 1.9), (0.82, 2.0), (-0.65, 1.35), (0.05, 1.45), (0.7, 1.3)];
        for (i, (r, u)) in faces.into_iter().enumerate() {
            self.part(s, [r - 0.12, r + 0.12], [u - 0.15, u + 0.15], [0.05, 0.065], (PAPER, Skin::Plain), FRONT);
            self.part(s, [r - 0.09, r + 0.09], [u - 0.08, u + 0.12], [0.065, 0.075], ([0x4b5563, 0x5a4a44][i % 2], Skin::Plain), FRONT);
            self.part(s, [r - 0.045, r + 0.045], [u - 0.03, u + 0.08], [0.075, 0.085], (0xc9a184, Skin::Plain), FRONT);
        }
        for pair in faces.windows(2) {
            // Strings run square: along, then up.
            let ((a, u), (b, v)) = (pair[0], pair[1]);
            self.part(s, [a.min(b), a.max(b)], [u, u + 0.015], [0.085, 0.095], (0xb3322c, Skin::Plain), FRONT);
            self.part(s, [b - 0.008, b + 0.008], [u.min(v), u.max(v)], [0.085, 0.095], (0xb3322c, Skin::Plain), FRONT);
        }
    }
    /// A washing machine; `on` has its lamp lit.
    pub fn washer(&mut self, s: Spot, on: bool) {
        self.part(s, [-0.34, 0.34], [0.0, 0.98], [0.0, 0.64], (0xdadcd8, Skin::Plain), WALL);
        for (w, h) in [(0.22, 0.12), (0.12, 0.22)] {
            self.part(s, [-w, w], [0.42 - h, 0.42 + h], [0.64, 0.67], (0x5c7f92, Skin::Plain), OPEN | UNDER);
        }
        self.part(s, [-0.3, 0.3], [0.78, 0.92], [0.64, 0.65], (0x3f4a55, Skin::Plain), FRONT);
        let lamp = if on { 0x7be08a } else { 0xd8574a };
        self.part(s, [0.18, 0.24], [0.82, 0.88], [0.65, 0.66], (lamp, Skin::Glow), FRONT);
        self.stop(s, [-0.34, 0.34], [0.0, 0.98], [0.0, 0.64]);
    }
    /// An oven of bricks with a fire in it.
    pub fn oven(&mut self, s: Spot) {
        self.part(s, [-0.9, 0.9], [0.0, 1.75], [0.0, 1.2], (0x9c5a3e, Skin::Block), WALL);
        self.part(s, [-0.5, 0.5], [0.95, 1.4], [1.2, 1.215], (0x1c1512, Skin::Plain), FRONT);
        self.part(s, [-0.42, 0.42], [0.95, 1.1], [1.215, 1.225], (0xff9a3a, Skin::Glow), FRONT);
        self.part(s, [-0.2, 0.25], [1.08, 1.22], [1.215, 1.23], (0xffc85a, Skin::Glow), FRONT);
        self.plain(s, [-0.65, 0.65], [0.86, 0.94], [1.2, 1.38], 0x7d7468);
        self.part(s, [-0.35, 0.35], [1.75, self.room.height()], [0.1, 0.8], (0x9c5a3e, Skin::Block), WALL);
        self.stop(s, [-0.9, 0.9], [0.0, 1.75], [0.0, 1.2]);
    }
    /// Boards that shine over a counter, with lines for the dishes and their prices.
    pub fn menu(&mut self, s: Spot, up: f32, titles: [&str; 3], back: u32) {
        for (i, title) in titles.into_iter().enumerate() {
            let s = match s.looks {
                Looks::Out => Spot { x: s.x + (i as f32 - 1.0) * 1.75, ..s },
                _ => Spot { d: s.d + (i as f32 - 1.0) * 1.75, ..s },
            };
            self.part(s, [-0.82, 0.82], [up - 0.5, up + 0.5], [0.0, 0.06], (DARK, Skin::Plain), OPEN | UNDER);
            self.part(s, [-0.78, 0.78], [up - 0.46, up + 0.46], [0.06, 0.07], (back, Skin::Glow), FRONT);
            self.text(Self::before(s, 0.075), up + 0.3, title, 0.028, (0xfff4d8, Skin::Glow));
            for line in 0..4 {
                let u = up + 0.08 - line as f32 * 0.14;
                let long = 0.5 + (line * 3 + i) as f32 % 4.0 * 0.11;
                self.part(s, [-0.68, -0.68 + long], [u, u + 0.045], [0.07, 0.08], (0xf0dfb8, Skin::Glow), FRONT);
                self.part(s, [0.46, 0.68], [u, u + 0.045], [0.07, 0.08], (0xf2c25a, Skin::Glow), FRONT);
            }
        }
    }
    pub fn jukebox(&mut self, s: Spot) {
        self.part(s, [-0.42, 0.42], [0.0, 1.2], [0.0, 0.55], (0x6d3a28, Skin::Boards), WALL);
        self.part(s, [-0.32, 0.32], [1.2, 1.42], [0.0, 0.55], (0x6d3a28, Skin::Plain), WALL);
        self.part(s, [-0.3, 0.3], [0.8, 1.36], [0.55, 0.565], (0xf2b34a, Skin::Glow), FRONT);
        for (r, colour) in [(-0.4, 0xe0524a), (0.34, 0x4ab0c8)] {
            self.part(s, [r, r + 0.06], [0.1, 1.15], [0.55, 0.58], (colour, Skin::Glow), FRONT);
        }
        self.part(s, [-0.28, 0.28], [0.15, 0.65], [0.55, 0.565], (0x33231c, Skin::Plain), FRONT);
        self.stop(s, [-0.42, 0.42], [0.0, 1.4], [0.0, 0.58]);
    }
    /// A pile of tyres.
    pub fn tyres(&mut self, s: Spot, count: usize) {
        for i in 0..count {
            let u = i as f32 * 0.2;
            for (w, t) in [(0.34, 0.2), (0.2, 0.34)] {
                self.plain(s, [-w, w], [u, u + 0.18], [-t, t], 0x26272a);
            }
        }
        self.stop(s, [-0.32, 0.32], [0.0, count as f32 * 0.2], [-0.32, 0.32]);
    }
    /// Tools on a board with holes.
    pub fn tools(&mut self, s: Spot, wide: f32) {
        let w = wide / 2.0;
        self.part(s, [-w, w], [1.25, 2.25], [0.0, 0.04], (0xa58a5e, Skin::Tiles), OPEN | UNDER);
        for i in 0..(wide / 0.25) as usize {
            let (r, long) = (-w + 0.12 + i as f32 * 0.25, 0.25 + (i * 5 % 4) as f32 * 0.09);
            self.plain(s, [r - 0.02, r + 0.02], [2.0 - long, 2.05], [0.04, 0.07], STEEL);
            self.plain(s, [r - 0.05, r + 0.05], [2.02, 2.12], [0.04, 0.09], [0xb23b2e, DARK, 0xc58f2f][i % 3]);
        }
    }
    /// Tins of paint in rows, each lid in its own colour.
    pub fn paints(&mut self, s: Spot, wide: f32) {
        let w = wide / 2.0;
        for (row, u) in [0.5, 1.05, 1.6].into_iter().enumerate() {
            self.plain(s, [-w, w], [u - 0.04, u], [0.0, 0.36], 0x5b5148);
            for i in 0..(wide / 0.32) as usize {
                let r = -w + 0.05 + i as f32 * 0.32;
                let colour = [0xb23b2e, 0x2f6f8f, 0xd6a83a, 0x4f8a4a, 0xe4ded0, 0x7a4a86, 0xc96a2e, 0x33353a][(i * 3 + row * 5) % 8];
                self.plain(s, [r, r + 0.22], [u, u + 0.26], [0.06, 0.28], colour);
            }
        }
        for r in [-w, w - 0.05] {
            self.plain(s, [r, r + 0.05], [0.0, 1.95], [0.0, 0.36], 0x5b5148);
        }
        self.stop(s, [-w, w], [0.0, 1.9], [0.0, 0.36]);
    }

    // ---- houses -----------------------------------------------------------------------------------------------------------------
    /// The doors of a lift with its lamp.
    pub fn lift(&mut self, s: Spot) {
        self.part(s, [-0.72, 0.72], [0.0, 2.35], [0.0, 0.06], (self.style.trim, Skin::Plain), OPEN);
        for r in [[-0.6, -0.01], [0.01, 0.6]] {
            self.part(s, r, [0.0, 2.2], [0.06, 0.09], (0xa9adae, Skin::Plain), OPEN);
        }
        self.part(s, [-0.09, 0.09], [2.42, 2.54], [0.0, 0.05], (0xf0b04a, Skin::Glow), OPEN | UNDER);
        self.plain(s, [0.86, 0.96], [1.05, 1.25], [0.0, 0.03], STEEL);
        self.part(s, [0.89, 0.93], [1.13, 1.17], [0.03, 0.04], (0xf0b04a, Skin::Glow), FRONT);
    }
    /// The door of somebody's flat: always shut, with a number, an eye and a mat.
    pub fn flat_door(&mut self, s: Spot, number: &str) {
        self.part(s, [-0.57, 0.57], [0.0, 2.2], [0.0, 0.05], (self.style.trim, Skin::Plain), OPEN);
        self.part(s, [-0.47, 0.47], [0.01, 2.1], [0.05, 0.07], (0x7a4a2c, Skin::Boards), OPEN);
        for u in [[0.2, 0.85], [1.1, 1.45]] {
            self.part(s, [-0.33, 0.33], u, [0.07, 0.08], (0x8a5a38, Skin::Boards), OPEN | UNDER);
        }
        self.plain(s, [0.34, 0.41], [0.97, 1.04], [0.07, 0.14], 0xc9a94e);
        self.plain(s, [-0.02, 0.02], [1.56, 1.6], [0.07, 0.085], 0xc9a94e);
        self.text(Self::before(s, 0.075), 1.8, number, 0.022, (0xc9a94e, Skin::Plain));
        self.part(s, [-0.4, 0.4], [0.0, 0.015], [0.2, 0.7], (0x5a4430, Skin::Plain), TOP);
    }
    /// Letter boxes in rows.
    pub fn letter_boxes(&mut self, s: Spot, columns: usize) {
        let w = columns as f32 * 0.17;
        self.part(s, [-w - 0.04, w + 0.04], [0.86, 1.84], [0.0, 0.12], (0x6f6a5e, Skin::Plain), OPEN | UNDER);
        for i in 0..columns * 4 {
            let (r, u) = (-w + (i % columns) as f32 * 0.34, 0.9 + (i / columns) as f32 * 0.23);
            self.part(s, [r + 0.02, r + 0.32], [u, u + 0.2], [0.12, 0.13], (0xb7a37a, Skin::Plain), FRONT);
            self.part(s, [r + 0.08, r + 0.26], [u + 0.13, u + 0.155], [0.13, 0.14], (DARK, Skin::Plain), FRONT);
        }
    }
    /// Keys on hooks, some of them out.
    pub fn keys(&mut self, s: Spot) {
        self.part(s, [-0.9, 0.9], [1.2, 2.1], [0.0, 0.05], (0x5b3f2b, Skin::Boards), OPEN | UNDER);
        for i in 0..24 {
            let (r, u) = (-0.77 + (i % 8) as f32 * 0.22, 1.38 + (i / 8) as f32 * 0.27);
            if i * 7 % 5 != 0 {
                self.part(s, [r - 0.02, r + 0.02], [u - 0.11, u], [0.05, 0.07], (0xc9a94e, Skin::Plain), FRONT);
                self.part(s, [r - 0.035, r + 0.035], [u - 0.2, u - 0.1], [0.05, 0.075], (0xa8322a, Skin::Plain), FRONT);
            }
        }
    }
    pub fn clock(&mut self, s: Spot, up: f32) {
        for (w, h) in [(0.22, 0.12), (0.12, 0.22)] {
            self.part(s, [-w, w], [up - h, up + h], [0.0, 0.05], (PAPER, Skin::Plain), OPEN | UNDER);
        }
        self.part(s, [-0.01, 0.01], [up, up + 0.15], [0.05, 0.06], (DARK, Skin::Plain), FRONT);
        self.part(s, [0.0, 0.1], [up - 0.01, up + 0.01], [0.05, 0.06], (DARK, Skin::Plain), FRONT);
    }
    /// Its head at the wall. Somebody can sit on the edge at `free` (-1 the left, 1 the right), so that side is in nobody's way.
    pub fn bed(&mut self, s: Spot, blanket: u32, free: f32) {
        self.part(s, [-0.5, 0.5], [0.0, 0.3], [-1.0, 1.0], (0x6d5138, Skin::Boards), OPEN);
        self.plain(s, [-0.48, 0.48], [0.3, 0.5], [-0.97, 0.97], PAPER);
        self.plain(s, [-0.5, 0.5], [0.34, 0.54], [-0.35, 1.0], blanket);
        self.plain(s, [-0.32, 0.32], [0.5, 0.6], [-0.88, -0.55], 0xf2ecdc);
        self.stop(s, if free > 0.0 { [-0.5, 0.0] } else { [0.0, 0.5] }, [0.0, 0.5], [-1.0, 1.0]);
    }
    /// A sofa of a home, whose cushions one can sit down on: only its back is in the way.
    pub fn settee(&mut self, s: Spot, half: f32, colour: u32) {
        self.sofa(s, half, colour, false);
        self.stop(s, [-half - 0.05, half + 0.05], [0.0, 0.9], [-0.5, -0.2]);
        for r in [-half, half] {
            self.stop(s, [r - 0.05, r + 0.05], [0.0, 0.66], [-0.5, 0.3]);
        }
        for r in [-half + 0.32, half - 0.32] {
            self.plain(s, [r - 0.17, r + 0.17], [0.5, 0.8], [-0.2, -0.1], self.style.dado.0);
        }
    }
    /// Two doors, one of them a mirror, and a suitcase on top.
    pub fn wardrobe(&mut self, s: Spot, colour: u32) {
        self.part(s, [-0.6, 0.6], [0.0, 2.05], [0.0, 0.58], (colour, Skin::Boards), WALL);
        self.plain(s, [-0.64, 0.64], [2.05, 2.11], [0.0, 0.62], self.style.trim);
        self.part(s, [-0.56, -0.02], [0.1, 1.98], [0.58, 0.6], (colour + 0x0b0b0b, Skin::Boards), OPEN);
        self.part(s, [0.02, 0.56], [0.1, 1.98], [0.58, 0.6], (0x9fb9c2, Skin::Glass), OPEN);
        for r in [-0.09, 0.05] {
            self.plain(s, [r, r + 0.04], [0.95, 1.15], [0.6, 0.63], 0xc9a94e);
        }
        self.plain(s, [-0.45, 0.15], [2.11, 2.33], [0.1, 0.5], 0x7a4a2c);
        self.stop(s, [-0.6, 0.6], [0.0, 2.1], [0.0, 0.6]);
    }
    /// The fridge of a kitchen, with notes on its door.
    pub fn icebox(&mut self, s: Spot, colour: u32) {
        self.part(s, [-0.35, 0.35], [0.0, 1.75], [0.0, 0.6], (colour, Skin::Plain), WALL);
        self.part(s, [-0.33, 0.33], [0.08, 1.16], [0.6, 0.64], (colour, Skin::Plain), OPEN | UNDER);
        self.part(s, [-0.33, 0.33], [1.19, 1.72], [0.6, 0.64], (colour, Skin::Plain), OPEN | UNDER);
        for u in [[0.7, 1.1], [1.24, 1.45]] {
            self.plain(s, [-0.29, -0.26], u, [0.64, 0.68], STEEL);
        }
        for (r, u, note) in [(0.0, 1.45, PAPER), (0.12, 1.36, 0xf2d25a), (-0.02, 0.92, 0x8fc0d6)] {
            self.part(s, [r, r + 0.1], [u, u + 0.12], [0.64, 0.645], (note, Skin::Plain), FRONT);
        }
        self.stop(s, [-0.35, 0.35], [0.0, 1.75], [0.0, 0.64]);
    }
    /// A worktop with a sink, a stove and a machine for coffee in the middle, and cupboards over it.
    pub fn kitchen(&mut self, s: Spot, front: u32) {
        self.part(s, [-0.9, 0.9], [0.0, 0.88], [0.0, 0.56], (front, Skin::Plain), WALL);
        self.part(s, [-0.93, 0.93], [0.88, 0.93], [0.0, 0.62], (0x6b625a, Skin::Plain), OPEN | UNDER);
        for r in [-0.87, -0.28, 0.31] {
            self.part(s, [r, r + 0.56], [0.12, 0.84], [0.56, 0.58], (front + 0x080808, Skin::Plain), OPEN);
            self.plain(s, [r + 0.2, r + 0.36], [0.74, 0.77], [0.58, 0.61], STEEL);
        }
        // The sink and its tap, two plates of the stove.
        self.part(s, [-0.78, -0.34], [0.93, 0.935], [0.12, 0.5], (0x7d8488, Skin::Plain), TOP);
        self.plain(s, [-0.58, -0.54], [0.93, 1.2], [0.05, 0.09], STEEL);
        self.plain(s, [-0.58, -0.54], [1.17, 1.2], [0.09, 0.26], STEEL);
        for f in [0.1, 0.35] {
            self.plain(s, [0.52, 0.74], [0.93, 0.945], [f, f + 0.2], DARK);
        }
        // The machine, its jug and two cups.
        self.plain(s, [-0.12, 0.14], [0.93, 1.27], [0.08, 0.24], 0x8f2f2f);
        self.plain(s, [-0.12, 0.14], [1.17, 1.27], [0.24, 0.4], 0x8f2f2f);
        self.plain(s, [-0.05, 0.07], [0.95, 1.1], [0.25, 0.37], 0x4a3020);
        for r in [0.2, 0.31] {
            self.plain(s, [r, r + 0.07], [0.93, 1.01], [0.3, 0.37], PAPER);
        }
        self.part(s, [-0.9, 0.9], [1.5, 2.15], [0.0, 0.34], (front, Skin::Plain), OPEN | UNDER);
        for r in [-0.3, 0.3] {
            self.part(s, [r - 0.008, r + 0.008], [1.52, 2.13], [0.34, 0.345], (DARK, Skin::Plain), FRONT);
        }
        self.stop(s, [-0.93, 0.93], [0.0, 0.93], [0.0, 0.6]);
    }
    /// A shower in a corner: a tray, tiles behind it, a pane at each side, and the way in from the front.
    pub fn shower(&mut self, s: Spot) {
        self.part(s, [-0.5, 0.5], [0.0, 0.015], [-0.5, 0.5], (0xdfe4e4, Skin::Plain), TOP);
        self.part(s, [-0.5, 0.5], [0.0, 2.2], [-0.5, -0.47], (0xb9d2d6, Skin::Tiles), OPEN);
        for r in [[-0.5, -0.47], [0.47, 0.5]] {
            self.part(s, r, [0.0, 2.0], [-0.47, 0.5], (0xffffff, Skin::Pane), RIGHT | LEFT);
            self.plain(s, r, [0.0, 2.03], [0.47, 0.5], STEEL);
            self.stop(s, r, [0.0, 2.0], [-0.5, 0.5]);
        }
        self.plain(s, [-0.02, 0.02], [1.0, 2.1], [-0.47, -0.44], STEEL);
        self.plain(s, [-0.02, 0.02], [2.07, 2.1], [-0.44, -0.2], STEEL);
        self.part(s, [-0.1, 0.1], [2.03, 2.07], [-0.28, -0.08], (STEEL, Skin::Plain), OPEN | UNDER);
        self.stop(s, [-0.5, 0.5], [0.0, 2.0], [-0.5, -0.45]);
    }
    /// A television on a low cabinet, on.
    pub fn telly(&mut self, s: Spot) {
        self.part(s, [-0.7, 0.7], [0.0, 0.45], [0.0, 0.42], (self.style.trim, Skin::Boards), WALL);
        self.plain(s, [-0.5, 0.5], [0.5, 1.12], [0.12, 0.26], DARK);
        self.plain(s, [-0.2, 0.2], [0.45, 0.5], [0.08, 0.32], DARK);
        self.part(s, [-0.46, 0.46], [0.54, 1.08], [0.26, 0.268], (0x7fb7c9, Skin::Glow), FRONT);
        self.part(s, [-0.46, 0.46], [0.54, 0.7], [0.268, 0.274], (0x2c3b6a, Skin::Glow), FRONT);
        self.part(s, [-0.1, 0.12], [0.7, 1.0], [0.268, 0.276], (0xd9a06a, Skin::Glow), FRONT);
        self.stop(s, [-0.7, 0.7], [0.0, 1.1], [0.0, 0.42]);
    }
    /// A tall cabinet with a pane before long guns.
    pub fn gun_cabinet(&mut self, s: Spot) {
        self.part(s, [-0.45, 0.45], [0.0, 1.95], [0.0, 0.4], (0x5b3f2b, Skin::Boards), WALL);
        self.part(s, [-0.39, 0.39], [0.5, 1.88], [0.4, 0.405], (0x2f3a33, Skin::Plain), FRONT);
        for (i, r) in [-0.26, -0.09, 0.08, 0.25].into_iter().enumerate() {
            let wood = [0x7a4a28, 0x3b3d3a, 0x59422e, 0x8a5a34][i];
            self.plain(s, [r - 0.035, r + 0.035], [0.56, 0.9], [0.405, 0.44], wood);
            self.plain(s, [r - 0.02, r + 0.02], [0.9, 1.55 + 0.07 * (i % 3) as f32], [0.405, 0.43], 0x46484c);
        }
        for r in [-0.45, -0.015, 0.41] {
            self.plain(s, [r, r + 0.04], [0.46, 1.92], [0.4, 0.46], 0x4a3322);
        }
        for r in [[-0.41, -0.01], [0.01, 0.41]] {
            self.part(s, r, [0.06, 0.42], [0.4, 0.42], (0x6b4c32, Skin::Boards), OPEN);
        }
        self.plain(s, [0.03, 0.06], [1.05, 1.15], [0.46, 0.49], 0xc9a94e);
        self.stop(s, [-0.45, 0.45], [0.0, 1.95], [0.0, 0.46]);
    }
    /// A window with its curtains drawn, on the inner side of a wall.
    pub fn curtains(&mut self, s: Spot, wide: f32, colour: u32) {
        let w = wide / 2.0;
        self.plain(s, [-w - 0.1, w + 0.1], [2.2, 2.24], [0.06, 0.09], 0xb79a5c);
        let folds = (wide / 0.18) as usize;
        for i in 0..folds {
            let r = -w + i as f32 * wide / folds as f32;
            let f = 0.05 + 0.03 * (i % 2) as f32;
            self.part(s, [r, r + wide / folds as f32], [0.85, 2.2], [0.0, f], (colour, Skin::Plain), RIGHT | LEFT | FRONT | UNDER);
        }
    }
}
