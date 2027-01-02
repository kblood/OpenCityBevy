//! Juno Pallister teaches grown-ups to swim. The bay is her classroom, and somebody has put motors in it.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const PINK: u32 = 0xf08fb0;
const YELLOW: u32 = 0xf2d13c;

pub static JUNO: Person = Person {
    id: "juno",
    name: "Juno Pallister",
    seed: 7124,
    looks: Looks { top: 0xe8642f, legs: 0x26334b, hat: Some(YELLOW), hair: None },
    about: "Teaches grown-ups to swim, at the beach.",
    hail: "You! You look like somebody who can swim! Do you mind sharing?",
    hello: [
        "I've got a whistle, and I know how to use it. What do you want?",
        "Good morning! It's always morning in the water. Can you float?",
        "There you are! Shoulders down. You're carrying them again.",
    ],
    how: &[
        "Wet to the knees since April. It's the best office in the city, but the chairs are terrible.",
        "I learnt to swim at thirty. Everybody here thinks that they're the last one who can't. There are four hundred of you.",
        "People tell you the truth in the water. They've got no pockets to put a lie in.",
    ],
    after: &[
        ("deep-end", "Mr Pim has floated for nine seconds. He's written to his sister about it."),
        ("buoy-oh-buoy", "I sleep with the whistle on. In case somebody hires out my bedroom."),
        ("whose-bay/swimmers", "Look at that line of buoys! Yellow! Eleven heads in there, and not one motor."),
        ("last-metres", "Mr Pim swims to the buoy before breakfast now. He says good morning to it."),
        ("whose-bay/hire", "Lesson six. We lie on the grass and think of water. Go on. Hold your breath."),
    ],
    knows: &[
        ("barnaby", "Barnaby Skoll, on the quay. He took a ferry out for forty years. Now he looks at the place where it was."),
        ("sunniva", "Sunniva Drake mends the lamp on Gannet Light. When I swim out far she waves with a spanner. You'll need a boat."),
        ("ambrose", "Ambrose Tulley hires me his deckchairs when I'm not swimming. He says I'm the only one who brings them back wet."),
    ],
    quests: &[
        Quest {
            id: "deep-end",
            name: "Deep End",
            offer: "One of my pupils is drifting out to sea on an inflatable swan. He is fifty-three and he can't swim. That's why he's my pupil. Will you get him?",
            ends: &[("deep-end", "You fetched Mr Pim off his swan. The swan is still travelling.")],
        },
        Quest {
            id: "buoy-oh-buoy",
            name: "Buoy, Oh Buoy",
            offer: "Kit Larkin hires out jet skis, and he wants my bay for them. We'll race for it: four buoys, and the last one counts. I need somebody with no patience at all.",
            ends: &[("buoy-oh-buoy", "You had the last buoy before Kit did. He has asked for a form.")],
        },
        Quest {
            id: "whose-bay",
            name: "Whose Bay",
            offer: "The harbour office decides who gets the bay, and they like pictures. I've got a wet camera. Would you take three, before they lose interest?",
            ends: &[
                ("whose-bay/swimmers", "The bay belongs to the swimmers, behind a line of yellow buoys."),
                ("whose-bay/hire", "The pictures got lost. Kit has the bay, and Juno teaches on a lawn."),
            ],
        },
        // Only where there is a bay to swim in.
        Quest {
            id: "last-metres",
            name: "The Last Metres",
            offer: "Mr Pim wants to swim out to the yellow buoys. By himself. Would you go beside him? Make no waves, and don't help him. Not unless he asks.",
            ends: &[("last-metres", "Mr Pim has touched the ninth buoy. He'd like it known that it is cold.")],
        },
    ],
    minds: &[("whose-bay/swimmers", 2), ("whose-bay/hire", -4)],
    favour: Favour::Breath,
    favour_lines: [
        "How long can you hold it now?",
        "Twice as long as before. In through the nose, down into the belly, and think of something boring.",
    ],
    gone: "Juno? They put her whistle on the lifeguard's hook. Nobody has dared to blow it.",
    day: [
        spot(594.0, -210.5, EAST, Stand, "on the promenade above the beach"),
        spot(594.0, -257.5, EAST, Eats, "on the promenade, at the north end of the beach"),
        spot(594.0, -173.5, EAST, Stand, "on the promenade by the mole"),
        spot(520.0, -260.0, WEST, Call, "in front of her house, at the east end of Alderbank"),
    ],
    moved: Some((
        "whose-bay/hire",
        [
            spot(560.0, -240.0, SOUTH, Stand, "on the lawn behind the beach"),
            spot(560.0, -240.0, SOUTH, Eats, "on the lawn behind the beach"),
            spot(560.0, -240.0, SOUTH, Stand, "on the lawn behind the beach"),
            spot(520.0, -260.0, WEST, Call, "in front of her house, at the east end of Alderbank"),
        ],
    )),
};

/// A pink swan two metres high, afloat at its middle.
const fn swan(x: f32, z: f32) -> [Brick; 5] {
    [
        brick(x, z, -0.1, [1.7, 0.6, 2.3], PINK).airy(),
        brick(x, z - 0.95, 0.5, [0.34, 1.2, 0.34], PINK).airy(),
        brick(x, z - 1.1, 1.6, [0.42, 0.4, 0.62], PINK).airy(),
        brick(x, z - 1.5, 1.68, [0.2, 0.14, 0.3], 0xe8872f).airy(),
        brick(x, z + 1.05, 0.4, [0.7, 0.5, 0.3], PINK).airy(),
    ]
}
static ADRIFT: [Brick; 5] = swan(830.0, -330.0);
static AGROUND: [Brick; 5] = swan(292.0, -745.0);

const fn buoy(x: f32, z: f32) -> Brick {
    brick(x, z, -0.2, [0.5, 0.6, 0.5], YELLOW).airy()
}

pub static SCENES: &[Scene] = &[
    // It stays afloat when Mr Pim has left it. He is of the mission's own people.
    Scene { id: "swan", when: During("deep-end", 0, 4), at: [830.0, -330.0], bricks: &ADRIFT, folk: &[] },
    Scene {
        id: "swan-seat",
        when: During("deep-end", 0, 2),
        at: [830.0, -330.0],
        // Inside the swan and out of sight: what Mr Pim has his feet on.
        bricks: &[brick(830.0, -329.9, -0.05, [0.8, 0.15, 0.8], PINK)],
        folk: &[],
    },
    // It has found somebody: it lies by the bird hide.
    Scene { id: "swan-aground", when: After("deep-end"), at: [292.0, -745.0], bricks: &AGROUND, folk: &[] },
    Scene {
        id: "buoys",
        when: During("buoy-oh-buoy", 1, 3),
        at: [820.0, -320.0],
        bricks: &[
            brick(720.0, -340.0, -0.3, [0.9, 1.3, 0.9], 0xe8642f).airy(),
            brick(790.0, -300.0, -0.3, [0.9, 1.3, 0.9], 0xe8642f).airy(),
            brick(850.0, -360.0, -0.3, [0.9, 1.3, 0.9], 0xe8642f).airy(),
            brick(920.0, -300.0, -0.3, [0.9, 1.8, 0.9], 0xc8202c).airy(),
        ],
        folk: &[],
    },
    // What the pictures show: skis at the swimmers' ladder, an arm float, and the price list.
    Scene {
        id: "skis",
        when: During("whose-bay", 0, 5),
        at: [650.0, -250.0],
        bricks: &[
            brick(660.0, -242.5, -0.15, [0.9, 0.7, 2.6], 0xc8202c).airy(),
            brick(660.0, -245.5, -0.15, [0.9, 0.7, 2.6], 0xc8202c).airy(),
            brick(662.2, -244.0, -0.15, [0.9, 0.7, 2.6], 0xc8202c).airy(),
            brick(657.6, -244.0, -0.05, [0.3, 0.2, 0.3], 0xe8872f).airy(),
            brick(600.0, -311.0, 0.0, [0.1, 1.0, 0.1], DARK),
            brick(600.0, -311.0, 1.0, [0.1, 0.9, 1.3], PALE),
            brick(599.93, -311.0, 1.55, [0.06, 0.16, 1.0], 0xc8202c).airy(),
            brick(599.93, -311.0, 1.2, [0.06, 0.1, 0.8], DARK).airy(),
        ],
        folk: &[],
    },
    // A line of yellow buoys from the mole to the north end, and a board on the promenade.
    Scene {
        id: "swimmers",
        when: After("whose-bay/swimmers"),
        at: [640.0, -230.0],
        bricks: &[
            buoy(680.0, -180.0),
            buoy(690.0, -192.0),
            buoy(696.0, -204.0),
            buoy(700.0, -216.0),
            buoy(702.0, -228.0),
            buoy(700.0, -240.0),
            buoy(696.0, -252.0),
            buoy(690.0, -264.0),
            buoy(680.0, -276.0),
            brick(600.0, -234.0, 0.0, [0.1, 1.0, 0.1], DARK),
            brick(600.0, -234.0, 1.0, [0.1, 0.8, 1.6], YELLOW),
            brick(599.93, -234.0, 1.3, [0.06, 0.16, 1.2], 0x26334b).airy(),
        ],
        folk: &[extra(
            "Kit",
            7148,
            (0xc8202c, 0x35496b),
            [594.0, -325.5],
            EAST,
            Call,
            &["Tuesdays only, behind the line. My mother has found out. She came for a ride."],
        )],
    },
    Scene {
        id: "pim-nine",
        when: Until("whose-bay/swimmers", "last-metres"),
        at: [594.0, -236.0],
        bricks: &[],
        folk: &[extra(
            "Mr Pim",
            7120,
            (0x5e7694, 0xe6e1d3),
            [594.0, -236.0],
            EAST,
            Stand,
            &["Good day! I'm on lesson nine. It has water in it!", "Inside the yellow line, please. We're very strict. I made the sign."],
        )],
    },
    Scene {
        id: "pim-swims",
        when: After("last-metres"),
        at: [594.0, -236.0],
        bricks: &[],
        folk: &[extra(
            "Mr Pim",
            7120,
            (0x5e7694, 0xe6e1d3),
            [594.0, -236.0],
            EAST,
            Stand,
            &["Do you see that buoy? The ninth. That's mine. I've touched it.", "I'm looking for a longer bay."],
        )],
    },
    // A hut with a flag, and skis on the sand.
    Scene {
        id: "hire",
        when: After("whose-bay/hire"),
        at: [600.0, -311.0],
        bricks: &[
            brick(601.0, -314.0, 0.0, [2.2, 2.3, 2.8], 0xc8202c),
            brick(601.0, -314.0, 2.3, [2.8, 0.14, 3.4], PALE),
            brick(601.0, -316.0, 0.0, [0.1, 4.6, 0.1], STEEL),
            brick(601.6, -316.0, 3.9, [1.2, 0.7, 0.05], YELLOW).airy(),
            brick(600.0, -309.0, 0.0, [0.1, 1.0, 0.1], DARK),
            brick(600.0, -309.0, 1.0, [0.1, 0.9, 1.3], PALE),
        ],
        folk: &[
            extra(
                "Kit",
                7148,
                (0xc8202c, 0x35496b),
                [597.0, -311.0],
                WEST,
                Stand,
                &[
                    "Jet skis! Loud, wet and by the hour! Swimmers are over there, on the grass!",
                    "Business is lovely. A bit quiet. It's odd, with all this noise.",
                ],
            ),
            extra(
                "Mr Pim",
                7120,
                (0x5e7694, 0xe6e1d3),
                [563.0, -240.0],
                WEST,
                Stand,
                &["I can do the whole breaststroke now. My knees are green."],
            ),
        ],
    },
];
