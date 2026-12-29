//! Where the machines hang, and what they look like. All of them face along z: that is how the streets of the city run.

use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Machine {
    pub id: &'static str,
    /// The middle of its front, on the ground.
    pub front: [f32; 2],
    /// Which way it looks along z, 1 or -1.
    pub out: f32,
}
const fn machine(id: &'static str, x: f32, z: f32, out: f32) -> Machine {
    Machine { id, front: [x, z], out }
}
/// Two in the booths on the quay, one at the bank, two at towers, three at grocers and four at filling stations.
pub const MACHINES: [Machine; 16] = [
    machine("quay-west", 52.97, 92.65, -1.0),
    machine("quay-east", 104.97, 92.65, -1.0),
    machine("bank", 87.02, 140.37, -1.0),
    machine("bayline-tower", 198.58, 356.67, 1.0),
    machine("sawgrass-tower", 487.13, 28.61, -1.0),
    machine("corner-grocer", -366.57, -540.95, -1.0),
    machine("breakwater-food-hall", -536.31, -243.79, -1.0),
    machine("coral-gate-grocers", -235.0, -59.61, 1.0),
    machine("brindle-fuel", -92.39, -115.01, -1.0),
    machine("heron-petrol", -251.48, -406.11, -1.0),
    machine("sunray-gas", -540.32, -43.13, 1.0),
    machine("ledger-petrol", -368.97, -260.27, -1.0),
    // Larkhaven.
    machine("harrow-bank", 2395.3, 16.28, -1.0),
    machine("saltmarsh-market", 2233.94, -107.21, -1.0),
    machine("egret-gas", 2088.86, -123.69, -1.0),
    machine("tidewater-fuel", 2143.39, -43.13, 1.0),
];

/// Pavement height at all of them.
pub const GROUND: f32 = 0.16;
/// Width, height and depth. The depth reaches into the wall behind.
pub const SIZE: Vec3 = Vec3::new(0.9, 1.75, 0.5);
/// How far from its front one stands to use it.
pub const STANDS: f32 = 0.75;
/// So near one reads the prompt, and so far away one has left.
pub const REACH: f32 = 1.5;
pub const LEAVES: f32 = 2.4;

impl Machine {
    /// `out` metres before the front, `side` metres to its side.
    pub fn point(&self, side: f32, out: f32) -> Vec2 {
        Vec2::new(self.front[0] + side * self.out, self.front[1] + out * self.out)
    }
    pub fn stand(&self) -> Vec2 {
        self.point(0.0, STANDS)
    }
    /// Whoever stands there looks at it with this yaw.
    pub fn yaw(&self) -> f32 {
        if self.out > 0.0 { std::f32::consts::PI } else { 0.0 }
    }
}

/// The machine that somebody at `p` can use: before it, not behind the wall.
pub fn near(p: Vec2, reach: f32) -> Option<usize> {
    let all = MACHINES.iter().enumerate().filter(|(_, m)| (p.y - m.front[1]) * m.out > 0.0);
    let off = all.map(|(i, m)| (i, m.stand().distance(p))).filter(|m| m.1 < reach);
    off.min_by(|a, b| a.1.total_cmp(&b.1)).map(|m| m.0)
}

/// The same fields as the economy's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB
    pub colour: u32,
    pub solid: bool,
}

const BODY: u32 = 0x2d5a6b;
const PANEL: u32 = 0xb9bec2;
const DARK: u32 = 0x24282c;

fn block(m: &Machine, [side, up, out]: [f32; 3], size: Vec3, colour: u32, solid: bool) -> Block {
    let p = m.point(side, out);
    Block { centre: Vec3::new(p.x, GROUND + up, p.y), size, yaw: 0.0, colour, solid }
}
/// The body with its panel, the keys, and the slots for the card and the notes.
pub fn blocks(m: &Machine) -> Vec<Block> {
    vec![
        block(m, [0.0, SIZE.y / 2.0, -SIZE.z / 2.0], SIZE, BODY, true),
        block(m, [0.0, 1.1, 0.01], Vec3::new(0.7, 0.72, 0.03), PANEL, false),
        block(m, [0.0, 0.88, 0.09], Vec3::new(0.56, 0.05, 0.18), PANEL, false),
        block(m, [-0.1, 0.915, 0.1], Vec3::new(0.24, 0.02, 0.12), DARK, false),
        block(m, [0.24, 1.2, 0.03], Vec3::new(0.12, 0.025, 0.03), DARK, false),
        block(m, [0.0, 0.7, 0.03], Vec3::new(0.34, 0.05, 0.03), DARK, false),
    ]
}
/// What shines on it by day and by night: the screen. The joined game draws it as a lamp. The sign above it has letters, and is one of
/// `assets/sky/signs-places.json`.
pub fn lit(m: &Machine) -> Block {
    block(m, [-0.08, 1.26, 0.035], Vec3::new(0.42, 0.3, 0.02), 0x8fd8e8, false)
}
