//! What kinds of horses there are: how fast, how big, which colours, and who lives in the stable.

/// How a horse is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Build {
    /// Long legs and quick nerves.
    Riding,
    /// Slow, wide, and afraid of very little.
    Heavy,
    /// Small and tireless, turns on a plate.
    Pony,
}

/// What a build can do. Metres and seconds.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub model: &'static str,
    pub name: &'static str,
    /// Speeds of standing, walk, trot, canter and gallop.
    pub pace: [f32; 5],
    /// How fast it gains speed.
    pub push: f32,
    /// The most it turns, radians a second, and how hard it leans into a turn at speed, metres a second squared.
    pub turn: f32,
    pub grip: f32,
    /// How fast it leaves the ground in a jump.
    pub spring: f32,
    /// Seconds of gallop until it is spent, and seconds of walking until it is fresh again.
    pub breath: f32,
    pub rest: f32,
    /// Takes this much of every fright.
    pub nerves: f32,
    /// Half width, half height and half length.
    pub half: [f32; 3],
    /// From the ground to where a rider sits.
    pub back: f32,
    pub rent: i64,
    pub price: i64,
}

pub const RIDING: Kind = Kind {
    model: "horse_riding",
    name: "RIDING HORSE",
    pace: [0.0, 1.7, 3.9, 7.4, 13.4],
    push: 2.9,
    turn: 1.75,
    grip: 7.6,
    spring: 5.9,
    breath: 26.0,
    rest: 20.0,
    nerves: 1.0,
    half: [0.36, 0.9, 1.2],
    back: 1.62,
    rent: 40,
    price: 3400,
};
pub const HEAVY: Kind = Kind {
    model: "horse_heavy",
    name: "HEAVY HORSE",
    pace: [0.0, 1.6, 3.4, 6.0, 10.2],
    push: 2.0,
    turn: 1.3,
    grip: 6.0,
    spring: 5.6,
    breath: 34.0,
    rest: 26.0,
    nerves: 0.4,
    half: [0.46, 1.0, 1.32],
    back: 1.82,
    rent: 35,
    price: 2900,
};
pub const PONY: Kind = Kind {
    model: "horse_pony",
    name: "PONY",
    pace: [0.0, 1.5, 3.5, 5.9, 9.8],
    push: 3.2,
    turn: 2.3,
    grip: 7.8,
    spring: 5.6,
    breath: 40.0,
    rest: 16.0,
    nerves: 0.75,
    half: [0.31, 0.72, 0.95],
    back: 1.26,
    rent: 25,
    price: 1800,
};

impl Build {
    pub const ALL: [Build; 3] = [Build::Riding, Build::Heavy, Build::Pony];
    pub const fn kind(self) -> &'static Kind {
        match self {
            Build::Riding => &RIDING,
            Build::Heavy => &HEAVY,
            Build::Pony => &PONY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Coat {
    Bay,
    Chestnut,
    Black,
    Grey,
    Palomino,
    Piebald,
    Dun,
    Roan,
}

/// The colours of a horse, by the numbers that [`crate::model`] uses.
pub const INKS: usize = 14;
pub const QUARTER: u8 = 0;
pub const BARREL: u8 = 1;
pub const SHOULDER: u8 = 2;
pub const BELLY: u8 = 3;
pub const HEAD: u8 = 4;
pub const MANE: u8 = 5;
pub const SHANK: u8 = 6;
pub const HOOF: u8 = 7;
pub const MUZZLE: u8 = 8;
pub const EYE: u8 = 9;
pub const LEATHER: u8 = 10;
pub const CLOTH: u8 = 11;
pub const BLAZE: u8 = 12;
pub const SOCK: u8 = 13;

const HIDE: u32 = 0x5a3320;
const DARK: u32 = 0x14100f;

impl Coat {
    pub const ALL: [Coat; 8] =
        [Coat::Bay, Coat::Chestnut, Coat::Black, Coat::Grey, Coat::Palomino, Coat::Piebald, Coat::Dun, Coat::Roan];

    pub fn name(self) -> &'static str {
        match self {
            Coat::Bay => "BAY",
            Coat::Chestnut => "CHESTNUT",
            Coat::Black => "BLACK",
            Coat::Grey => "DAPPLE GREY",
            Coat::Palomino => "PALOMINO",
            Coat::Piebald => "PIEBALD",
            Coat::Dun => "DUN",
            Coat::Roan => "ROAN",
        }
    }

    /// Its colours with a saddle cloth of this one.
    pub fn inks(self, cloth: u32) -> [u32; INKS] {
        let solid = |body: u32, belly: u32, mane: u32, shank: u32, muzzle: u32, blaze: u32, sock: u32| {
            [body, body, body, belly, body, mane, shank, 0x3a322c, muzzle, DARK, HIDE, cloth, blaze, sock]
        };
        match self {
            Coat::Bay => solid(0x84492a, 0x9a6440, 0x1d1613, 0x231a16, 0x3a2620, 0xe6e0d4, 0x231a16),
            Coat::Chestnut => solid(0xa85a2c, 0xbd7a48, 0xb87436, 0x96502a, 0x8a5440, 0xece6da, 0xe6dfd2),
            Coat::Black => solid(0x33302f, 0x3d3a38, 0x181615, 0x262322, 0x221f1e, 0xe0dcd2, 0x262322),
            Coat::Grey => {
                let mut all = solid(0xa3a4a2, 0xd3d2cb, 0xded9cd, 0x66676a, 0x5d5a5a, 0xd8d6ce, 0x66676a);
                (all[1], all[2], all[4]) = (0xc6c6c0, 0xb4b5b2, 0xcfcec7);
                all
            }
            Coat::Palomino => solid(0xd2a05a, 0xe2bf86, 0xf2e8ce, 0xcf9c58, 0xa07a5c, 0xf2eee4, 0xeee8da),
            Coat::Piebald => {
                let mut all = solid(0x3b2c26, 0xe4ded0, 0x2a201c, 0xe4ded0, 0x8d7468, 0xeae4d8, 0xe4ded0);
                all[1] = 0xe6e0d2;
                all
            }
            Coat::Dun => solid(0xbb9a64, 0xcfb588, 0x2c231d, 0x3d3129, 0x54453a, 0xbb9a64, 0x3d3129),
            Coat::Roan => {
                let mut all = solid(0xb08a80, 0xc3a59b, 0x5e3327, 0x6c3b2c, 0x63423a, 0xb08a80, 0x6c3b2c);
                all[4] = 0x7c4433;
                all
            }
        }
    }
}

/// Who lives in a box of the stable.
#[derive(Clone, Copy, Debug)]
pub struct Resident {
    pub name: &'static str,
    pub build: Build,
    pub coat: Coat,
    pub cloth: u32,
    /// Spends dry days out in the paddock.
    pub grazes: bool,
    /// Belongs to one of the riders on the trail, and is not for rent.
    pub rider: bool,
    /// What the keeper says of it.
    pub word: &'static str,
}

const fn horse(name: &'static str, build: Build, coat: Coat, cloth: u32, word: &'static str) -> Resident {
    Resident { name, build, coat, cloth, grazes: false, rider: false, word }
}

/// In the order of the boxes.
pub const RESIDENTS: [Resident; 10] = [
    horse("BISCUIT", Build::Riding, Coat::Chestnut, 0x2f5a7a, "Honest, quick, and will sell you for a carrot."),
    Resident { grazes: true, ..horse("OLD MORTGAGE", Build::Heavy, Coat::Bay, 0x7a2f2f, "Slow to start. Impossible to get rid of.") },
    Resident { grazes: true, ..horse("CRUMB", Build::Pony, Coat::Piebald, 0x3f7a4a, "Small. Do not mention it in front of him.") },
    horse("ALIBI", Build::Riding, Coat::Black, 0x8a7a3a, "Fast. Never where you left her."),
    Resident { grazes: true, ..horse("GRAVY", Build::Pony, Coat::Dun, 0x9a5a2f, "Goes all day, mostly towards lunch.") },
    Resident { grazes: true, ..horse("CATHEDRAL", Build::Heavy, Coat::Grey, 0x33486a, "A bomb would annoy him. Slightly.") },
    horse("SMALL PRINT", Build::Riding, Coat::Palomino, 0x5a2f6a, "Pretty. There is a catch, and it is the left turn."),
    Resident { rider: true, ..horse("COMMITTEE", Build::Riding, Coat::Roan, 0x2f6a6a, "") },
    Resident { rider: true, ..horse("SECOND OPINION", Build::Riding, Coat::Bay, 0xa03c30, "") },
    Resident { rider: true, ..horse("PARSNIP", Build::Riding, Coat::Grey, 0xb08a2a, "") },
];

/// The names that one can give a horse of one's own.
pub const NAMES: [&str; 14] = [
    "BISCUIT",
    "THUNDERCLAP",
    "TAX REFUND",
    "MIDNIGHT",
    "SIR LEANS-A-LOT",
    "NOODLE",
    "PLAN B",
    "HONEYCOMB",
    "THE COLONEL",
    "MARGARET",
    "LOW TIDE",
    "OVERDRAFT",
    "SUNDAY",
    "KEVIN",
];
