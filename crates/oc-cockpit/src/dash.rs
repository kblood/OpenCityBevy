//! The dashboard of a car, a van, a lorry or a bus, and the mirror.

use crate::{
    Style,
    dial::{Face, dial},
    kit::{Parts, round, shade},
};
use glam::Vec3;

/// Where there is room for it, in the frame of the vehicle.
#[derive(Clone, Copy, Debug)]
pub struct Dash {
    /// Straight ahead of the driver.
    pub eye: f32,
    /// Its upper side, its edge towards the driver and the one at the windscreen, and half its width.
    pub top: f32,
    pub near: f32,
    pub far: f32,
    pub wide: f32,
    /// The dials stand up so much from it.
    pub lift: f32,
    pub style: Style,
    /// Of the speedometer.
    pub speed: Face,
}

const VENT: u32 = 0x15161a;
const SCREEN: u32 = 0x86c4b4;

impl Dash {
    /// The lid of the dials is so much higher than [`Dash::top`] without a lift, and so much nearer to the driver than the edge.
    pub const HIGH: f32 = 0.066;
    pub const BEFORE: f32 = 0.032;

    /// Speed and fuel: the middle of the dial and how large it is.
    pub fn dials(&self) -> [(Vec3, f32, Face); 2] {
        let at = |x: f32, y: f32| Vec3::new(self.eye + x, self.top + self.lift + y, self.near - 0.010);
        [(at(0.056, 0.004), 0.050, self.speed), (at(-0.056, -0.004), 0.040, Face::Fuel)]
    }

    /// All but the needles.
    pub fn parts(&self) -> Parts {
        let mut p = Parts::default();
        let tone = self.style.tone();
        self.body(&mut p);
        self.hood(&mut p);
        for (middle, r, face) in self.dials() {
            dial(&mut p, middle, r, face, self.style);
        }
        // The column with its two levers.
        let column = Vec3::new(self.eye, self.top - 0.10, self.near - 0.06);
        p.rod(column + Vec3::new(0.0, -0.05, -0.10), column + Vec3::Z * 0.10, 0.032, 6, shade(tone.trim, 0.8));
        for side in [1.0, -1.0] {
            let (from, to) = (column + Vec3::X * 0.02 * side, column + Vec3::new(0.135 * side, 0.034, -0.012));
            p.rod(from, to, 0.0055, 5, 0x2a2b30);
            p.rod(from.lerp(to, 0.82), to + (to - from) * 0.06, 0.008, 5, 0x4a4c54);
        }
        self.middle(&mut p);
        // Air at both ends, and a glove box before whoever sits beside the driver.
        let end = self.wide - 0.075;
        for x in [end, -end] {
            self.vent(&mut p, Vec3::new(x, self.top - 0.046, self.near), 0.050);
        }
        let z = self.near - 0.001;
        let (from, to) = (self.centre() - 0.20, -self.wide + 0.14);
        if from > to {
            let (middle, wide) = ((from + to) / 2.0, from - to);
            for y in [-0.074, -0.200] {
                p.plate(Vec3::new(middle, self.top + y, z), wide, 0.004, shade(tone.low, 0.45), false);
            }
            for x in [from, to] {
                p.plate(Vec3::new(x, self.top - 0.137, z), 0.004, 0.126, shade(tone.low, 0.45), false);
            }
            p.wedge(Vec3::new(middle - 0.03, self.top - 0.094, z - 0.010), Vec3::new(middle + 0.03, self.top - 0.082, z), 0.003, tone.trim);
        }
        p
    }

    /// From below the knees over a lighter edge to the windscreen.
    fn body(&self, p: &mut Parts) {
        let tone = self.style.tone();
        let Dash { top, near, far, wide, .. } = *self;
        let mut strip = |from: (f32, f32), to: (f32, f32), colour: u32| {
            let at = |x: f32, (y, z): (f32, f32)| Vec3::new(x, top + y, near + z);
            p.face(&[at(wide, from), at(-wide, from), at(-wide, to), at(wide, to)], colour);
        };
        let deep = far - near;
        let lip = 0.030f32.min(deep * 0.4);
        strip((-0.24, 0.05), (-0.068, 0.0), tone.low);
        strip((-0.068, 0.0), (-0.056, 0.0), tone.trim);
        strip((-0.056, 0.0), (-0.012, 0.0), shade(tone.low, 0.92));
        strip((-0.012, 0.0), (0.0, lip * 0.5), tone.lip);
        strip((0.0, lip * 0.5), (0.0, lip), shade(tone.lip, 0.86));
        strip((0.0, lip), (0.0, deep), tone.top);
        // The slit under the windscreen that keeps it dry, and a seam across.
        let mut line = |z: f32, long: f32, x: f32, half: f32, colour: u32| {
            let at = |sx: f32, dz: f32| Vec3::new(x + sx * half, top + 0.0015, near + z + dz);
            p.face(&[at(1.0, 0.0), at(-1.0, 0.0), at(-1.0, long), at(1.0, long)], colour);
        };
        if deep > 0.2 {
            line(deep - 0.09, 0.05, 0.0, wide * 0.86, VENT);
            line(lip + 0.02, 0.006, -(wide + 0.20) / 2.0, (wide - 0.20) / 2.0 - 0.03, shade(tone.top, 0.55));
        }
    }

    /// An arch over the dials. It is highest over the middle, and goes down to the windscreen.
    fn hood(&self, p: &mut Parts) {
        const STEPS: usize = 8;
        const HALF: f32 = 0.128;
        const HIGH: f32 = Dash::HIGH;
        const EDGE: f32 = 0.009;
        let tone = self.style.tone();
        let (front, back) = (self.near - Dash::BEFORE, (self.near + 0.16).min(self.far));
        let over = self.top + self.lift;
        // Boxy in those that work, round in the others.
        let boxy = if matches!(self.style, Style::Work | Style::Army) { 0.45 } else { 0.72 };
        let at = |i: usize, less: f32, z: f32| {
            let c = round((i as f32 / STEPS as f32 - 0.5) * std::f32::consts::PI, 1.0);
            let full = |v: f32| v.signum() * v.abs().powf(boxy);
            Vec3::new(self.eye + full(c.x) * (HALF - less), over + full(c.y.max(0.0)) * (HIGH - less), z)
        };
        // Behind the dials it is dark, and the arch is closed below them.
        let z = self.near - 0.006;
        let foot = |x: f32, y: f32, z: f32| Vec3::new(self.eye + x, over + y, z);
        let (side, low) = (HALF - EDGE, -0.060);
        let mut wall = vec![foot(side, low, z), foot(-side, low, z)];
        wall.extend((0..=STEPS).rev().map(|i| at(i, EDGE, z)));
        p.flat(&wall, 0x17181c, false);
        for x in [HALF, -side] {
            p.face(&[foot(x, low, front), foot(x - EDGE, low, front), foot(x - EDGE, 0.0, front), foot(x, 0.0, front)], tone.lip);
        }
        p.face(&[foot(HALF, low - EDGE, front), foot(-HALF, low - EDGE, front), foot(-HALF, low, front), foot(HALF, low, front)], tone.lip);
        p.face(&[foot(side, low, front), foot(-side, low, front), foot(-side, low, z), foot(side, low, z)], 0x2a2b31);
        // Its sides, down to the dashboard.
        for x in [1.0, -1.0] {
            let c = [(low - EDGE, back), (low - EDGE, front), (0.0, front), (-self.lift, back)].map(|(y, z)| foot(HALF * x, y, z));
            p.face(&if x > 0.0 { c } else { [c[1], c[0], c[3], c[2]] }, shade(tone.top, 0.9));
        }
        for i in 0..STEPS {
            let (a, b) = (i, i + 1);
            p.face(&[at(a, EDGE, front), at(b, EDGE, front), at(b, 0.0, front), at(a, 0.0, front)], tone.lip);
            p.flat(&[at(a, EDGE, z), at(b, EDGE, z), at(b, EDGE, front), at(a, EDGE, front)], 0x202126, false);
            let down = |i: usize| at(i, 0.0, back).with_y(self.top.min(over));
            p.face(&[at(a, 0.0, front), at(b, 0.0, front), down(b), down(a)], shade(tone.top, 0.9));
        }
    }

    /// Between the seats, or within reach of a driver who sits far from the middle: beside the dials in any case.
    fn centre(&self) -> f32 {
        self.eye - 0.36f32.max(self.eye.min(0.42))
    }

    /// What is there: air, and what somebody listens to or works with.
    fn middle(&self, p: &mut Parts) {
        let tone = self.style.tone();
        let at = |x: f32, y: f32, z: f32| Vec3::new(self.centre() + x, self.top + y, self.near + z);
        let half = 0.150;
        p.wedge(at(-half, -0.23, -0.014), at(half, -0.010, 0.01), 0.006, if self.style == Style::Classic { tone.trim } else { 0x34363c });
        let z = -0.014;
        for side in [1.0, -1.0] {
            self.vent(p, at(side * half * 0.5, -0.034, z), half * 0.42);
        }
        match self.style {
            Style::Family | Style::Sport => {
                // A radio with a lit window between two knobs.
                p.plate(at(0.0, -0.082, z - 0.001), half * 1.7, 0.036, 0x1a1b20, false);
                p.plate(at(0.0, -0.080, z - 0.002), half * 0.95, 0.020, 0x24403c, true);
                p.plate(at(half * 0.12, -0.080, z - 0.003), half * 0.5, 0.0045, SCREEN, true);
                for side in [1.0, -1.0] {
                    p.disc(at(side * half * 0.68, -0.081, z - 0.006), 0.011, 8, 0xa9adb6, false);
                }
            }
            Style::Classic => {
                // The long scale of an old one, with its mark, and two chrome knobs.
                p.plate(at(0.0, -0.082, z - 0.001), half * 1.7, 0.034, 0xb9bdc6, false);
                p.plate(at(0.0, -0.081, z - 0.002), half * 1.1, 0.018, 0xd8b868, true);
                for i in 0..5 {
                    p.plate(at((i as f32 - 2.0) * half * 0.2, -0.078, z - 0.003), 0.0025, 0.008, 0x3a2c14, true);
                }
                p.plate(at(half * 0.28, -0.081, z - 0.004), 0.003, 0.018, 0xd84a30, true);
                for side in [1.0, -1.0] {
                    p.disc(at(side * half * 0.71, -0.082, z - 0.008), 0.012, 8, 0xe4e6ea, false);
                }
            }
            Style::Work | Style::Army => {
                // Rows of switches, some of them lit.
                for i in 0..5 {
                    let x = (i as f32 - 2.0) * half * 0.36;
                    p.wedge(at(x - half * 0.13, -0.098, z - 0.006), at(x + half * 0.13, -0.066, z), 0.002, 0x202126);
                    let lamp = [0xe0a030, 0x6fae5a, 0x3a3c42, 0xc84a34, 0x3a3c42][i];
                    p.plate(at(x, -0.073, z - 0.007), half * 0.12, 0.005, lamp, i != 2 && i != 4);
                }
            }
        }
    }

    /// Slats with air between them; round ones in the sporty and the old.
    fn vent(&self, p: &mut Parts, middle: Vec3, half: f32) {
        let tone = self.style.tone();
        if matches!(self.style, Style::Sport | Style::Classic) {
            let r = half.min(0.024);
            p.disc(middle - Vec3::Z * 0.002, r, 10, VENT, false);
            p.arc(middle - Vec3::Z * 0.004, (r * 0.84, r * 1.12), (0.0, std::f32::consts::TAU), 10, shade(tone.lip, 1.25), false);
            p.plate(middle - Vec3::Z * 0.003, r * 1.6, r * 0.26, 0x4a4c54, false);
            return;
        }
        let high = 0.019;
        p.plate(middle - Vec3::Z * 0.002, half * 2.0, high * 2.0, VENT, false);
        for i in 0..3 {
            let y = (i as f32 - 1.0) * high * 0.62;
            p.plate(middle + Vec3::new(0.0, y, -0.004), half * 1.86, high * 0.24, shade(tone.lip, 0.86), false);
        }
    }
}

/// The mirror inside: `top` is where it hangs from, and `wide` and `high` its size. It shows what a mirror would by a plain picture:
/// sky, the far side of the street, and road through the rear window.
pub fn mirror(top: Vec3, wide: f32, high: f32) -> Parts {
    let mut p = Parts::default();
    let stem = 0.012;
    let middle = top - Vec3::Y * (stem + high / 2.0);
    p.block(top + Vec3::new(-0.009, -stem - 0.004, 0.0), top + Vec3::new(0.009, 0.006, 0.012), 0x34363c);
    let shape = |by: f32, z: f32| {
        let (x, y) = (wide / 2.0 - by, high / 2.0 - by);
        let cut = high * 0.24;
        [(x, -y + cut), (x - cut, -y), (-x + cut, -y), (-x, -y + cut), (-x, y - cut), (-x + cut, y), (x - cut, y), (x, y - cut)]
            .map(|(x, y)| middle + Vec3::new(x, y, z))
    };
    let (rim, glass) = (shape(0.0, 0.0), shape(0.0055, -0.002));
    p.flat(&rim, 0x26282d, false);
    p.flat(&glass, 0xa8c0d2, false);
    // Lower bands over the glass, each a slice of the same shape.
    let mut band = |to: f32, z: f32, colour: u32| {
        let line = middle.y + to * high / 2.0;
        let mut slice = Vec::new();
        for (i, a) in glass.iter().enumerate() {
            let b = &glass[(i + 1) % glass.len()];
            if a.y <= line {
                slice.push(*a);
            }
            if (a.y - line) * (b.y - line) < 0.0 {
                slice.push(a.lerp(*b, (line - a.y) / (b.y - a.y)));
            }
        }
        slice.iter_mut().for_each(|c| c.z = middle.z + z);
        p.flat(&slice, colour, false);
    };
    band(0.12, -0.003, 0x77808a);
    band(-0.20, -0.004, 0x565a62);
    // Houses stand up from the far side, and a light line goes down the road.
    let house = |x: f32, half: f32, to: f32, colour: u32, p: &mut Parts| {
        let (low, high_at) = (0.10 * high / 2.0, to * high / 2.0);
        p.plate(middle + Vec3::new(x * wide / 2.0, (low + high_at) / 2.0, -0.0035), half * wide, high_at - low, colour, false);
    };
    house(0.62, 0.16, 0.55, 0x77808a, &mut p);
    house(-0.40, 0.12, 0.42, 0x868e96, &mut p);
    house(-0.72, 0.10, 0.62, 0x6b747e, &mut p);
    p.plate(middle + Vec3::new(0.0, -0.52 * high / 2.0, -0.005), wide * 0.022, high * 0.22, 0xc8c8c0, false);
    p
}
