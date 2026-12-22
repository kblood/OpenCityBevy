//! The plan of the zoo, seen from above. North is towards smaller z; the gate looks south, to the city.

use crate::{kind::Kind, left, yaw_of};
use glam::Vec2;
use std::{f32::consts::PI, sync::LazyLock};

/// Least x and z, greatest x and z.
pub type Rect = [f32; 4];

/// The fence round everything, and the field between it and the street.
pub const GROUNDS: Rect = [-420.0, -960.0, -120.0, -710.0];
pub const FIELD: Rect = [-420.0, -707.0, -120.0, -607.2];
/// The pavement and the near half of the street in front, as far as animals go that got out.
pub const STREET: Rect = [-390.0, -607.2, -200.0, -594.0];
/// The road from the street to the gate.
pub const ROAD_X: f32 = -300.8;
pub const ROAD_HALF: f32 = 4.0;
pub const ROAD: Rect = [ROAD_X - ROAD_HALF, -712.0, ROAD_X + ROAD_HALF, -603.6];
pub const GATE: Vec2 = Vec2::new(ROAD_X, -710.0);
/// The wide gate, for vehicles and for what does not fit through the turnstile.
pub const WIDE: Rect = [ROAD_X - 3.6, -710.2, ROAD_X + 3.6, -709.8];
/// Where people go in and out.
pub const STILE: Vec2 = Vec2::new(-291.0, -710.0);
pub const STILE_HALF: f32 = 1.4;
/// Behind the fence.
pub const PLAZA: Rect = [-330.0, -748.5, -272.0, -711.0];
pub const PATH_HALF: f32 = 3.0;

pub const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}
pub fn inside(r: Rect, p: Vec2, margin: f32) -> bool {
    p.x > r[0] + margin && p.x < r[2] - margin && p.y > r[1] + margin && p.y < r[3] - margin
}
/// The nearest place in a rectangle.
pub fn into(r: Rect, p: Vec2) -> Vec2 {
    p.clamp(v(r[0], r[1]), v(r[2], r[3]))
}
/// How far a place is from the whole zoo, with its road.
pub fn away(p: Vec2) -> f32 {
    p.distance(into(GROUNDS, p)).min(p.distance(into(ROAD, p)))
}

/// Where the visitors stand, seen from the pen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    North,
    South,
    East,
    West,
}
impl Side {
    pub fn way(self) -> Vec2 {
        match self {
            Side::North => v(0.0, -1.0),
            Side::South => v(0.0, 1.0),
            Side::East => v(1.0, 0.0),
            Side::West => v(-1.0, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    Grass,
    Sand,
    Earth,
    Stone,
}

/// Something round that animals walk round.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    pub at: Vec2,
    pub r: f32,
}

/// An enclosure. Places in it count from the middle of its front: `x` along the front, `y` away from the visitors.
pub struct Pen {
    pub id: &'static str,
    /// On the sign.
    pub name: &'static str,
    pub rect: Rect,
    pub front: Side,
    pub kinds: &'static [(Kind, usize)],
    pub floor: Floor,
    /// Water between the rail and the animals.
    pub moat: bool,
    /// Middle and radii.
    pub pool: Option<(Vec2, Vec2)>,
    /// The open house: middle of its floor, how wide, how high.
    pub shed: Option<(Vec2, f32, f32)>,
    pub trees: &'static [(f32, f32)],
    pub rocks: &'static [(f32, f32, f32)],
    /// Where the gate is, along the front.
    pub gate: f32,
    /// Facts, for the sign.
    pub facts: &'static [&'static str],
}

/// How deep the animals' house is, and how wide the moat with its rim.
pub const SHED_DEEP: f32 = 6.0;
pub const MOAT: f32 = 4.8;
pub const GATE_HALF: f32 = 2.2;

impl Pen {
    pub fn wide(&self) -> f32 {
        match self.front {
            Side::North | Side::South => self.rect[2] - self.rect[0],
            Side::East | Side::West => self.rect[3] - self.rect[1],
        }
    }
    pub fn deep(&self) -> f32 {
        match self.front {
            Side::North | Side::South => self.rect[3] - self.rect[1],
            Side::East | Side::West => self.rect[2] - self.rect[0],
        }
    }
    /// The middle of the front.
    pub fn mid(&self) -> Vec2 {
        let [x0, z0, x1, z1] = self.rect;
        let c = v((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        c + self.front.way() * self.deep() / 2.0
    }
    /// From the pen's own numbers to the world's.
    pub fn at(&self, along: f32, deep: f32) -> Vec2 {
        let out = self.front.way();
        self.mid() + left(out) * along - out * deep
    }
    /// The other way round.
    pub fn own(&self, p: Vec2) -> Vec2 {
        let (out, d) = (self.front.way(), p - self.mid());
        v(d.dot(left(out)), -d.dot(out))
    }
    pub fn yaw(&self) -> f32 {
        yaw_of(self.front.way())
    }
    /// Where the animals begin.
    pub fn brink(&self) -> f32 {
        if self.moat { MOAT } else { 0.6 }
    }
    /// The nearest place to `p` where an animal of this girth may stand.
    pub fn keep(&self, p: Vec2, girth: f32) -> Vec2 {
        let half = self.wide() / 2.0 - girth - 0.4;
        let mut q = self.own(p).clamp(v(-half, self.brink() + girth), v(half, self.deep() - girth - 0.4));
        for r in self.blocks() {
            let (d, least) = (q - r.at, r.r + girth);
            if d.length_squared() < least * least {
                q = r.at + d.normalize_or(v(0.0, -1.0)) * least;
            }
        }
        // The walls of the house: whoever is in it stays between them.
        if let Some((at, w, _)) = self.shed {
            let d = q - at;
            let (hw, hd) = (w / 2.0, SHED_DEEP / 2.0);
            if d.x.abs() < hw + girth && d.y > -hd - girth && d.x.abs() > hw - girth {
                // Beside the wall or against it: the nearer side counts.
                q.x = at.x + d.x.signum() * if d.x.abs() > hw { hw + girth } else { hw - girth };
            }
            if d.x.abs() < hw && d.y > hd - girth {
                q.y = at.y + hd - girth;
            }
        }
        self.at(q.x, q.y)
    }
    /// Trees and rocks, in the pen's own numbers.
    pub fn blocks(&self) -> impl Iterator<Item = Round> + '_ {
        let trees = self.trees.iter().map(|t| Round { at: v(t.0, t.1), r: 0.35 });
        trees.chain(self.rocks.iter().map(|r| Round { at: v(r.0, r.1), r: r.2 }))
    }
    /// 0 in the middle of the pool, 1 at its edge.
    pub fn ring(&self, p: Vec2) -> f32 {
        self.pool.map_or(9.0, |(at, radii)| ((self.own(p) - at) / radii).length())
    }
    /// On the path in front of the gate, and just inside.
    pub fn gate_out(&self) -> Vec2 {
        self.at(self.gate, -2.6)
    }
    pub fn gate_in(&self) -> Vec2 {
        self.at(self.gate, self.brink() + 2.4)
    }
    /// Where the food falls.
    pub fn table(&self) -> Vec2 {
        self.at(self.gate * 0.5, self.brink() + 5.0)
    }
    /// Where the keeper stands to throw it.
    pub fn server(&self) -> Vec2 {
        self.at(self.gate * 0.5, -0.9)
    }
    /// On the other side than the keeper.
    pub fn sign(&self) -> Vec2 {
        self.at(-self.gate.signum() * self.wide() * 0.22, -0.45)
    }
    pub fn holds(&self, p: Vec2) -> bool {
        inside(self.rect, p, 0.0)
    }
}

use Floor::*;
use Kind::*;
use Side::*;

pub const ELEPHANTS: usize = 0;
pub const PLAIN: usize = 1;
pub const LIONS: usize = 2;
pub const TIGER: usize = 3;
pub const RHINOS: usize = 4;
pub const HIPPOS: usize = 5;
pub const OSTRICHES: usize = 6;
pub const KANGAROOS: usize = 7;
pub const BEARS: usize = 8;
pub const FLAMINGOS: usize = 9;
pub const GORILLAS: usize = 10;
pub const MONKEYS: usize = 11;
pub const CROCODILES: usize = 12;
pub const TORTOISES: usize = 13;
pub const SEALS: usize = 14;
pub const PENGUINS: usize = 15;
pub const SNAKES: usize = 16;

pub static PENS: LazyLock<[Pen; 17]> = LazyLock::new(|| {
    [
        Pen {
            id: "elephants",
            name: "AFRICAN ELEPHANT",
            rect: [-266.0, -830.0, -172.0, -756.0],
            front: South,
            kinds: &[(Elephant, 4)],
            floor: Earth,
            moat: true,
            pool: Some((v(-16.0, 24.0), v(13.0, 8.0))),
            shed: Some((v(18.0, 69.0), 22.0, 4.6)),
            trees: &[(-38.0, 60.0), (-30.0, 66.0), (40.0, 40.0), (-41.0, 16.0)],
            rocks: &[(8.0, 40.0, 1.6), (-28.0, 44.0, 1.3)],
            gate: 38.0,
            facts: &[
                "It showers daily and uses no soap. It has asked us to mention the queue.",
                "An elephant's trunk has some 40,000 muscles. You have about 640, and use fewer of them.",
            ],
        },
        Pen {
            id: "plain",
            name: "GIRAFFE AND PLAINS ZEBRA",
            rect: [-368.0, -830.0, -274.0, -756.0],
            front: South,
            kinds: &[(Giraffe, 3), (Zebra, 5)],
            floor: Grass,
            moat: true,
            pool: Some((v(26.0, 22.0), v(8.0, 5.0))),
            shed: Some((v(-22.0, 69.0), 20.0, 6.2)),
            trees: &[(-12.0, 34.0), (10.0, 50.0), (34.0, 58.0), (-36.0, 30.0)],
            rocks: &[(0.0, 62.0, 1.2)],
            gate: -38.0,
            facts: &[
                "A giraffe has seven neck bones, exactly as many as you. It simply bought the longer ones.",
                "No two zebras have the same stripes. The zebras have not noticed.",
            ],
        },
        Pen {
            id: "lions",
            name: "LION",
            rect: [-368.0, -912.0, -323.0, -838.0],
            front: South,
            kinds: &[(Lion, 1), (Lioness, 2)],
            floor: Grass,
            moat: true,
            pool: Some((v(-13.0, 40.0), v(4.0, 3.0))),
            shed: Some((v(6.0, 69.0), 12.0, 3.2)),
            trees: &[(12.0, 30.0), (-15.0, 56.0)],
            rocks: &[(0.0, 22.0, 2.2), (4.0, 24.0, 1.6), (-16.0, 20.0, 1.2)],
            gate: 18.0,
            facts: &[
                "The lion sleeps twenty hours a day. The other four are meetings.",
                "He roars at dusk and is heard eight kilometres off. Mostly he is telling them where dinner is.",
            ],
        },
        Pen {
            id: "tiger",
            name: "TIGER",
            rect: [-319.0, -912.0, -274.0, -838.0],
            front: South,
            kinds: &[(Tiger, 1)],
            floor: Grass,
            moat: true,
            pool: Some((v(8.0, 26.0), v(7.0, 5.0))),
            shed: Some((v(-8.0, 69.0), 10.0, 3.2)),
            trees: &[(-14.0, 30.0), (-17.0, 48.0), (15.0, 44.0), (4.0, 56.0), (-6.0, 44.0)],
            rocks: &[(-4.0, 34.0, 1.6)],
            gate: -18.0,
            facts: &[
                "The tiger likes water, solitude and walking up and down. It would do well in offices.",
                "If you see one tiger here, that is all of them.",
            ],
        },
        Pen {
            id: "rhinos",
            name: "WHITE RHINOCEROS",
            rect: [-266.0, -912.0, -221.0, -838.0],
            front: South,
            kinds: &[(Rhino, 2)],
            floor: Earth,
            moat: true,
            pool: Some((v(-8.0, 24.0), v(7.0, 5.0))),
            shed: Some((v(4.0, 69.0), 16.0, 3.6)),
            trees: &[(15.0, 28.0), (-16.0, 52.0)],
            rocks: &[(6.0, 44.0, 1.4)],
            gate: 18.0,
            facts: &[
                "It sees badly, but at that weight this is mainly your problem.",
                "The white rhino is grey. So is the black one. The committee has moved on.",
            ],
        },
        Pen {
            id: "hippos",
            name: "HIPPOPOTAMUS",
            rect: [-217.0, -912.0, -172.0, -838.0],
            front: South,
            kinds: &[(Hippo, 2)],
            floor: Earth,
            moat: true,
            pool: Some((v(-2.0, 24.0), v(14.0, 10.0))),
            shed: Some((v(-6.0, 69.0), 14.0, 3.4)),
            trees: &[(-18.0, 48.0), (17.0, 50.0)],
            rocks: &[(16.0, 38.0, 1.4)],
            gate: -18.0,
            facts: &[
                "What you see is the ears. The rest is underneath, and considerable.",
                "A yawn is a warning. A second yawn is also a warning, but shorter.",
            ],
        },
        Pen {
            id: "ostriches",
            name: "OSTRICH",
            rect: [-366.0, -958.0, -310.0, -920.0],
            front: South,
            kinds: &[(Ostrich, 3)],
            floor: Sand,
            moat: false,
            pool: None,
            shed: Some((v(16.0, 33.0), 9.0, 3.2)),
            trees: &[(-22.0, 30.0), (0.0, 32.0)],
            rocks: &[(-10.0, 20.0, 1.0)],
            gate: 22.0,
            facts: &[
                "It does not hide its head in the sand. It is looking for something, and it was here a moment ago.",
                "At seventy kilometres an hour it is the fastest thing on two legs that has nowhere to be.",
            ],
        },
        Pen {
            id: "kangaroos",
            name: "RED KANGAROO",
            rect: [-306.0, -958.0, -250.0, -920.0],
            front: South,
            kinds: &[(Kangaroo, 5)],
            floor: Sand,
            moat: false,
            pool: None,
            shed: Some((v(-16.0, 33.0), 10.0, 2.8)),
            trees: &[(8.0, 28.0), (22.0, 30.0), (-4.0, 20.0)],
            rocks: &[(14.0, 14.0, 0.9)],
            gate: -22.0,
            facts: &[
                "A kangaroo cannot walk backwards. It regards this as a policy.",
                "They box over shade. Bets are not taken at the ticket office any more.",
            ],
        },
        Pen {
            id: "bears",
            name: "BROWN BEAR",
            rect: [-246.0, -958.0, -200.0, -920.0],
            front: South,
            kinds: &[(Bear, 2)],
            floor: Grass,
            moat: true,
            pool: Some((v(10.0, 14.0), v(6.0, 4.0))),
            shed: Some((v(-10.0, 33.0), 10.0, 3.0)),
            trees: &[(-12.0, 16.0), (4.0, 28.0), (12.0, 31.0), (18.0, 25.0), (-19.0, 24.0)],
            rocks: &[(-4.0, 24.0, 1.5)],
            gate: 19.0,
            facts: &[
                "It stands up to see better, and scratches its back on that tree. The tree is the third.",
                "In winter it sleeps five months without breakfast. We have written to it about this.",
            ],
        },
        Pen {
            id: "flamingos",
            name: "FLAMINGO",
            rect: [-196.0, -958.0, -140.0, -920.0],
            front: South,
            kinds: &[(Flamingo, 11)],
            floor: Grass,
            moat: false,
            pool: Some((v(0.0, 13.0), v(20.0, 7.0))),
            shed: Some((v(-18.0, 33.0), 9.0, 2.6)),
            trees: &[(10.0, 29.0), (20.0, 30.0)],
            rocks: &[(-24.0, 16.0, 0.9)],
            gate: -20.0,
            facts: &[
                "It is pink because of what it eats. Do not try this with crisps.",
                "Nobody knows why it stands on one leg. With none it would fall over.",
            ],
        },
        Pen {
            id: "gorillas",
            name: "WESTERN GORILLA",
            rect: [-418.0, -838.0, -376.0, -796.0],
            front: East,
            kinds: &[(Gorilla, 2)],
            floor: Grass,
            moat: true,
            pool: None,
            shed: Some((v(8.0, 37.0), 12.0, 3.2)),
            trees: &[(-12.0, 26.0), (-16.0, 34.0), (0.0, 30.0)],
            rocks: &[(4.0, 14.0, 1.6), (-8.0, 14.0, 1.2)],
            gate: 16.0,
            facts: &[
                "He sits with his back to you. It is not personal. It is about you, but it is not personal.",
                "The drumming on the chest carries a kilometre. He knows no other piece.",
            ],
        },
        Pen {
            id: "monkeys",
            name: "CAPUCHIN MONKEY",
            rect: [-418.0, -792.0, -376.0, -756.0],
            front: East,
            kinds: &[(Monkey, 8)],
            floor: Earth,
            moat: false,
            pool: None,
            shed: Some((v(-10.0, 31.0), 8.0, 2.8)),
            trees: &[],
            rocks: &[(12.0, 28.0, 1.4)],
            gate: 14.0,
            facts: &["MIND YOUR POCKETS. The monkeys do.", "Last year they took 41 pairs of sunglasses. They wear them on Sundays."],
        },
        Pen {
            id: "crocodiles",
            name: "NILE CROCODILE",
            rect: [-164.0, -912.0, -122.0, -876.0],
            front: West,
            kinds: &[(Crocodile, 2)],
            floor: Sand,
            moat: true,
            pool: Some((v(0.0, 17.0), v(11.0, 7.0))),
            shed: None,
            trees: &[(-14.0, 32.0), (13.0, 34.0)],
            rocks: &[(-13.0, 26.0, 1.2)],
            gate: -14.0,
            facts: &[
                "It has not moved since Tuesday. On Tuesday it moved very quickly.",
                "It can go a year without food. Nobody has asked whether it wants to.",
            ],
        },
        Pen {
            id: "tortoises",
            name: "GIANT TORTOISE",
            rect: [-164.0, -840.0, -122.0, -804.0],
            front: West,
            kinds: &[(Tortoise, 3)],
            floor: Grass,
            moat: false,
            pool: None,
            shed: Some((v(8.0, 36.0), 7.0, 2.4)),
            trees: &[(-10.0, 28.0), (13.0, 26.0)],
            rocks: &[(-3.0, 16.0, 1.0)],
            gate: -13.0,
            facts: &[
                "Gladys is 141 and hatched before the telephone. She has not missed a call.",
                "The race you are watching began in spring.",
            ],
        },
        Pen {
            id: "seals",
            name: "HARBOUR SEAL",
            rect: [-164.0, -798.0, -122.0, -756.0],
            front: West,
            kinds: &[(Seal, 4)],
            floor: Stone,
            moat: false,
            pool: Some((v(0.0, 14.0), v(16.0, 10.0))),
            shed: Some((v(-13.0, 37.0), 8.0, 2.6)),
            trees: &[],
            rocks: &[(10.0, 30.0, 1.4), (17.0, 26.0, 1.1)],
            gate: 18.0,
            facts: &[
                "It claps when it is pleased, and also when it would like you to be.",
                "A seal can hold its breath for half an hour. Its opinions, rather less.",
            ],
        },
        Pen {
            id: "penguins",
            name: "ROCKHOPPER PENGUIN",
            rect: [-262.0, -748.0, -222.0, -712.0],
            front: North,
            kinds: &[(Penguin, 11)],
            floor: Stone,
            moat: false,
            pool: Some((v(0.0, 9.0), v(14.0, 6.0))),
            shed: Some((v(10.0, 31.0), 8.0, 2.2)),
            trees: &[],
            rocks: &[(-14.0, 26.0, 1.5), (-10.0, 29.0, 1.1)],
            gate: -16.0,
            facts: &[
                "They march. Nobody has ordered it. The one in front has no idea either.",
                "It cannot fly, and dresses as though it had been told so at a dinner.",
            ],
        },
        Pen {
            id: "snakes",
            name: "THE SNAKE HOUSE",
            rect: [-160.0, -868.0, -138.0, -850.0],
            front: West,
            kinds: &[(Snake, 4)],
            floor: Stone,
            moat: false,
            pool: None,
            shed: None,
            trees: &[],
            rocks: &[],
            gate: 0.0,
            facts: &[
                "Please do not knock on the glass. It is good glass, but it is Thursday's.",
                "A snake smells with its tongue. So would you, if you had no choice.",
            ],
        },
    ]
});

/// The cases in the snake house: the middle of each, in the pen's own numbers, and half its size along and across the front.
pub const CASES: [(f32, f32, f32, f32); 4] = [(-7.4, 6.0, 1.1, 3.0), (-7.4, 15.0, 1.1, 3.0), (7.4, 6.0, 1.1, 3.0), (7.4, 15.0, 1.1, 3.0)];
/// How high the sand in them lies.
pub const CASE_FLOOR: f32 = 0.85;

/// What the monkeys climb on: poles with a seat on top, by place and height, and the ropes between them.
pub const POLES: [(f32, f32, f32); 7] =
    [(-8.0, 8.0, 4.2), (0.0, 6.5, 5.0), (8.0, 8.5, 4.2), (-4.5, 15.0, 5.8), (5.0, 15.5, 5.8), (0.0, 22.0, 4.6), (10.0, 21.0, 3.8)];
pub const ROPES: [(usize, usize); 8] = [(0, 1), (1, 2), (0, 3), (2, 4), (3, 4), (3, 5), (4, 5), (4, 6)];

// ---- the ways -----------------------------------------------------------------------------------------------------------

/// Crossings and ends of the paths. The last ones are outside.
pub const NODES: [Vec2; 21] = [
    v(-372.0, -752.0),
    v(-372.0, -834.0),
    v(-372.0, -916.0),
    v(-270.0, -916.0),
    v(-168.0, -916.0),
    v(-168.0, -834.0),
    v(-168.0, -752.0),
    v(-270.0, -752.0),
    v(-270.0, -834.0),
    v(-300.8, -752.0),
    v(-300.8, -722.0),
    // Through the turnstile.
    v(-291.0, -716.0),
    v(-291.0, -704.0),
    // Through the wide gate.
    v(-300.8, -714.0),
    v(-300.8, -705.0),
    v(-300.8, -660.0),
    v(-300.8, -612.0),
    v(-300.8, -605.5),
    v(-345.0, -605.5),
    v(-255.0, -605.5),
    // To the café.
    v(-346.0, -731.0),
];
/// Which nodes are joined, and by what kind of way.
pub const WAYS: [(usize, usize, Way); 25] = [
    (0, 9, Way::Path),
    (9, 7, Way::Path),
    (7, 6, Way::Path),
    (0, 1, Way::Path),
    (1, 2, Way::Path),
    (2, 3, Way::Path),
    (3, 4, Way::Path),
    (4, 5, Way::Path),
    (5, 6, Way::Path),
    (7, 8, Way::Path),
    (8, 3, Way::Path),
    (1, 8, Way::Path),
    (8, 5, Way::Path),
    (9, 10, Way::Open),
    (10, 11, Way::Stile),
    (11, 12, Way::Stile),
    (12, 15, Way::Stile),
    (10, 13, Way::Wide),
    (13, 14, Way::Wide),
    (14, 15, Way::Open),
    (15, 16, Way::Open),
    (16, 17, Way::Open),
    (17, 18, Way::Open),
    (17, 19, Way::Open),
    (10, 20, Way::Open),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// A paved path between the pens.
    Path,
    /// No path of its own: the plaza, the road, the pavement.
    Open,
    /// Only people fit.
    Stile,
    /// Only while the wide gate is open.
    Wide,
}

fn onto(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let way = b - a;
    a + way * ((p - a).dot(way) / way.length_squared()).clamp(0.0, 1.0)
}

/// The way from one place to another along the paths. Whoever is `wide` takes the wide gate, everybody else the turnstile.
pub fn route(from: Vec2, to: Vec2, wide: bool) -> Vec<Vec2> {
    let open = |w: Way| if wide { w != Way::Stile } else { w != Way::Wide };
    let near = |p: Vec2| {
        let ways = WAYS.iter().filter(|w| open(w.2)).map(|w| (onto(p, NODES[w.0], NODES[w.1]), w.0, w.1));
        ways.min_by(|a, b| a.0.distance_squared(p).total_cmp(&b.0.distance_squared(p))).unwrap_or((p, 0, 0))
    };
    let ((start, a0, a1), (end, b0, b1)) = (near(from), near(to));
    if (a0, a1) == (b0, b1) {
        return vec![start, end, to];
    }
    // Dijkstra over a handful of nodes.
    let (mut far, mut back, mut done) = ([f32::MAX; NODES.len()], [usize::MAX; NODES.len()], [false; NODES.len()]);
    far[a0] = start.distance(NODES[a0]);
    far[a1] = start.distance(NODES[a1]);
    while let Some(i) = (0..NODES.len()).filter(|i| !done[*i] && far[*i] < f32::MAX).min_by(|a, b| far[*a].total_cmp(&far[*b])) {
        done[i] = true;
        for w in WAYS.iter().filter(|w| open(w.2)) {
            let j = if w.0 == i {
                w.1
            } else if w.1 == i {
                w.0
            } else {
                continue;
            };
            let d = far[i] + NODES[i].distance(NODES[j]);
            if d < far[j] {
                (far[j], back[j]) = (d, i);
            }
        }
    }
    let last = if far[b0] + NODES[b0].distance(end) < far[b1] + NODES[b1].distance(end) { b0 } else { b1 };
    let mut out = vec![to, end];
    let mut i = last;
    while i != usize::MAX {
        out.push(NODES[i]);
        i = back[i];
    }
    out.push(start);
    out.reverse();
    out
}

/// Before the entrance, where people stand about.
const FORECOURT: Rect = [-360.0, -711.0, -240.0, -645.0];

/// Where a car stops for somebody in the zoo or before its gate: on the street. No road the city knows of leads nearer.
pub fn car_stop(p: Vec2) -> Option<Vec2> {
    (inside(GROUNDS, p, 0.0) || inside(FORECOURT, p, 0.0)).then_some(NODES[17])
}
/// The next place on foot for police and medics on their way in or out: through the wide gate and along the paths. It is `to` itself
/// when the hedge is not between, or when that is near.
pub fn way_on(from: Vec2, to: Vec2) -> Vec2 {
    let (inner, outer) = (NODES[13], NODES[14]);
    let before_gate = (from.x - ROAD_X).abs() < 2.0 && (-717.0..-702.0).contains(&from.y);
    match (inside(GROUNDS, from, 0.0), inside(GROUNDS, to, 0.0)) {
        (false, false) => to,
        (false, true) if before_gate => inner,
        (true, false) if before_gate => outer,
        // Round the hedge, if they come from behind it.
        (false, true) if from.y < GROUNDS[3] + 1.0 => {
            let side = if from.x < ROAD_X { GROUNDS[0] - 5.0 } else { GROUNDS[2] + 5.0 };
            let beside = from.x < GROUNDS[0] - 3.0 || from.x > GROUNDS[2] + 3.0;
            // Between the hedge and the gate there is nothing to walk round.
            let front = from.y > GROUNDS[3] - 1.0;
            v(if front { from.x } else { side }, if front || beside { GROUNDS[3] + 5.0 } else { GROUNDS[1] - 5.0 })
        }
        (false, true) => outer,
        (true, there) => {
            let to = if there { to } else { inner };
            if there && from.distance(to) < 18.0 {
                return to;
            }
            route(from, to, true).into_iter().find(|q| q.distance(from) > 1.6).unwrap_or(to)
        }
    }
}

/// Where an animal that got out may be: paths, plaza, the wide gate, the road, the field and the near side of the street.
pub fn abroad(p: Vec2) -> Vec2 {
    // The plaza as far as the path behind it, without a gap between them.
    let mut best = into([PLAZA[0], NODES[9].y, PLAZA[2], PLAZA[3]], p);
    let mut try_one = |q: Vec2| {
        if q.distance_squared(p) < best.distance_squared(p) {
            best = q;
        }
    };
    let half = PATH_HALF - 0.5;
    for w in WAYS.iter().filter(|w| w.2 == Way::Path) {
        let (a, b) = (NODES[w.0], NODES[w.1]);
        let (low, high) = (a.min(b) - half, a.max(b) + half);
        try_one(p.clamp(low, high));
    }
    try_one(into([WIDE[0] + 0.8, -712.0, WIDE[2] - 0.8, -706.0], p));
    try_one(into(FIELD, p));
    try_one(into(STREET, p));
    best
}

// ---- things beside the ways ---------------------------------------------------------------------------------------------

/// The café: its house and where people sit.
pub const CAFE: Rect = [-370.0, -742.0, -360.0, -722.0];
pub const TABLES: [Vec2; 5] = [v(-352.0, -740.0), v(-346.0, -737.5), v(-352.0, -724.0), v(-346.0, -721.0), v(-340.0, -740.5)];
/// The keepers' yard: the barn with the feed, and the shelf the buckets stand on.
pub const YARD: Rect = [-418.0, -912.0, -376.0, -842.0];
pub const BARN: Rect = [-412.0, -900.0, -396.0, -876.0];
pub const BUCKETS: Vec2 = v(-394.4, -882.0);
/// The ticket office beside the turnstile.
pub const OFFICE: Rect = [-288.0, -712.5, -281.0, -707.5];

/// Both ends of a bench are 0.9 m from its middle. The way one looks from it.
pub static BENCHES: LazyLock<Vec<(Vec2, f32)>> = LazyLock::new(|| {
    // Across the path from the pens in the middle, and in the plaza.
    let across = |i: usize, along: f32| (PENS[i].at(along, -6.1), PENS[i].yaw() + PI);
    let mut all = vec![
        across(ELEPHANTS, 8.0),
        across(ELEPHANTS, 24.0),
        across(PLAIN, -6.0),
        across(PLAIN, -30.0),
        across(OSTRICHES, 4.0),
        across(KANGAROOS, -14.0),
        across(BEARS, -4.0),
        across(FLAMINGOS, -14.0),
        across(GORILLAS, 4.0),
        across(MONKEYS, 2.0),
        across(TORTOISES, 4.0),
        across(SEALS, 2.0),
    ];
    // Beside the plaza's trees, looking at it.
    all.extend([(v(-327.0, -738.0), 1.571), (v(-275.0, -728.0), -1.571), (v(-275.0, -738.0), -1.571)]);
    all
});

/// Where the lamps stand.
pub static LAMPS: LazyLock<Vec<Vec2>> = LazyLock::new(|| {
    let mut all = Vec::new();
    for w in WAYS.iter().filter(|w| w.2 == Way::Path) {
        let (a, b) = (NODES[w.0], NODES[w.1]);
        let (long, way) = (a.distance(b), (b - a).normalize());
        let n = (long / 28.0).round().max(1.0) as i32;
        for i in 0..n {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let p = a + way * long * (i as f32 + 0.5) / n as f32 + left(way) * side * (PATH_HALF - 0.25);
            // Neither before a gate nor where another path begins.
            let clear = PENS.iter().all(|q| q.gate_out().distance(p) > 4.5 && q.server().distance(p) > 2.0 && q.sign().distance(p) > 2.2)
                && BENCHES.iter().all(|b| b.0.distance(p) > 1.8)
                && NODES.iter().all(|n| n.distance(p) > 5.0);
            if clear {
                all.push(p);
            }
        }
    }
    let road = (0..4).map(|i| v(ROAD_X + if i % 2 == 0 { 5.6 } else { -5.6 }, -624.0 - 24.0 * i as f32));
    all.extend(road);
    all.extend([v(-322.0, -716.0), v(-278.0, -718.0), v(-322.0, -742.0), v(-279.0, -744.0), v(-355.0, -735.5), v(-390.0, -872.0)]);
    all
});

/// Something written that belongs to no pen.
pub struct Sign {
    pub at: Vec2,
    pub yaw: f32,
    pub text: &'static str,
}
pub const SIGNS: [Sign; 6] = [
    Sign { at: v(-309.5, -610.5), yaw: 0.0, text: "TAMARIND ZOO, 100 M. OPEN 8 TO 20. THE ANIMALS ARE IN FROM 21." },
    Sign { at: v(-309.0, -704.5), yaw: 0.0, text: "PLEASE DO NOT FEED THE ANIMALS. SOME OF THEM LIE ABOUT HOW LONG IT HAS BEEN." },
    Sign {
        at: v(-312.0, -731.0),
        yaw: 0.0,
        text: "FEEDING: PENGUINS 10 · SEALS 11:30 · ELEPHANTS 13 · HIPPOS 14:30 · GIRAFFES 16 · LIONS 18 · STAFF WHEN THERE IS TIME",
    },
    Sign { at: v(-376.8, -846.0), yaw: 1.571, text: "KEEPERS' YARD. HANDS WANTED FOR THE FEEDING ROUND. BRING BOTH." },
    Sign { at: v(-340.0, -746.4), yaw: PI, text: "CAFÉ THE TROUGH. WHAT FALLS UNDER THE TABLE BELONGS TO THE SPARROWS." },
    Sign { at: v(-286.0, -704.5), yaw: 0.0, text: "TICKETS $14. CLIMBING IN IS FREE, BUT YOU MISS THE LEAFLET." },
];
