//! Leopoldine Marsh won the Coast Cup three times with a full cup of tea. Her eyes are going; her ears are not.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const RED: u32 = 0xa8232b;
const CONE: u32 = 0xe8642f;
const SCHOOL: u32 = 0xe2c04c;

pub static LEOPOLDINE: Person = Person {
    id: "leopoldine",
    name: "Leopoldine Marsh",
    seed: 7430,
    looks: Looks { top: RED, legs: 0xd8cfb8, hat: Some(0xf0ead8), hair: None },
    about: "Three times winner of the Coast Cup. Gives driving lessons, wanted or not.",
    hail: "You brake like a man shutting a suitcase! Come here!",
    hello: [
        "I heard you coming. Second gear, and no manners.",
        "Stand up straight. You sit the way you stand, and you drive the way you sit.",
        "I knew it was you. You're the only one who changes down before the hedge.",
    ],
    how: &[
        "I'm seventy. My knees are ninety, my hands are thirty, and my doctor is twelve.",
        "People ask what I was afraid of, in a race. The tea. It was very hot tea.",
        "I hear everything on this street. Number nine needs a new clutch. So does his marriage.",
    ],
    after: &[
        ("lesson-one", "You've improved. I could hear the hedge breathe out as you went by."),
        ("the-milk-round-record", "I dreamt of that last corner. I woke up in third."),
        ("keys/wheel", "Eleven pupils! One of them cries on roundabouts. I tell them all: so did I."),
        ("keys/keys", "The geraniums do nought to nothing in a whole summer. Cordula comes on Sundays. We listen to them grow."),
    ],
    knows: &[
        ("pell", "Pell Marchetti, at the paper. She rings every winter to ask how I am. I know perfectly well what she means."),
        ("mina", "The best ear for an engine belongs to Mina Takko, at the airfield. She has never been up in one. Ask her why."),
        ("dolores", "I once overshot the Ledger Motor Inn by a mile. Dolores Finch still charged me for the night. A great woman."),
    ],
    quests: &[
        Quest {
            id: "lesson-one",
            name: "Lesson One",
            offer: "I saw you corner yesterday, and I've been unwell since. I'll sit beside you with a full cup of tea. If I spill, we start again. Have you got ten minutes?",
            ends: &[("lesson-one", "You drove her round the loop, and she drank the tea at the second corner.")],
        },
        Quest {
            id: "the-milk-round-record",
            name: "The Milk Round Record",
            offer: "I've held the record for the Alderbank milk round for fifty years. It's lonely up here. The van is ready. Would you kindly beat me?",
            ends: &[("the-milk-round-record", "Six stops against the clock. Her watch had stopped. She was proud all the same.")],
        },
        Quest {
            id: "keys",
            name: "Keys",
            offer: "My daughter wants my keys. She says that I can't see. I can see very well that she's worried. Would you talk to her? She listens to people who drive slowly.",
            ends: &[
                ("keys/wheel", "She teaches, and the pupils have the wheel. There is a school in Alderbank."),
                ("keys/keys", "Cordula has the keys. The hatchback is full of geraniums."),
            ],
        },
    ],
    minds: &[("keys/wheel", 2), ("keys/keys", 0)],
    favour: Favour::Lend("skarv_gt", RED, [248.42, -299.1], EAST),
    favour_lines: [
        "Can I take the red one out?",
        "She's at the kerb, just down the street. Say \"come on, old girl\", or she won't start. That's not a joke.",
    ],
    gone: "Leopoldine Marsh is dead. The whole street drove at thirty for a day. She'd have hated it.",
    day: [
        spot(263.5, -297.5, NORTH, Stand, "on her street in Alderbank, listening to the traffic"),
        spot(241.5, -270.0, NORTH, Eats, "in the garden behind her house in Alderbank"),
        spot(280.0, -240.0, SOUTH, Stand, "round the corner from her house in Alderbank"),
        spot(246.5, -297.5, NORTH, Stand, "at her gate in Alderbank"),
    ],
    moved: None,
};

const fn cone(x: f32, z: f32) -> [Brick; 2] {
    [brick(x, z, 0.0, [0.42, 0.06, 0.42], DARK), brick(x, z, 0.06, [0.22, 0.55, 0.22], CONE)]
}
static CONES: [[Brick; 2]; 3] = [cone(290.5, -297.0), cone(293.0, -297.0), cone(295.5, -297.0)];

pub static SCENES: &[Scene] = &[
    Scene {
        id: "school",
        when: After("keys/wheel"),
        at: [283.0, -296.0],
        bricks: &[
            brick(283.5, -296.0, 0.0, [0.1, 1.2, 0.1], DARK),
            brick(284.9, -296.0, 0.0, [0.1, 1.2, 0.1], DARK),
            brick(284.2, -296.0, 1.2, [1.9, 0.9, 0.08], SCHOOL),
            brick(284.2, -296.06, 1.75, [1.5, 0.14, 0.06], RED).airy(),
            brick(284.2, -296.06, 1.4, [1.2, 0.1, 0.06], DARK).airy(),
        ],
        folk: &[extra(
            "Cordula",
            7435,
            (0x7c8590, 0x33405a),
            [287.0, -296.5],
            NORTH,
            Call,
            &[
                "Marsh and Daughter, good morning. No, the tea is not optional.",
                "I do the sign and the insurance. The insurance is thicker than the sign.",
            ],
        )],
    },
    Scene { id: "cone-1", when: After("keys/wheel"), at: [290.5, -297.0], bricks: &CONES[0], folk: &[] },
    Scene { id: "cone-2", when: After("keys/wheel"), at: [293.0, -297.0], bricks: &CONES[1], folk: &[] },
    Scene { id: "cone-3", when: After("keys/wheel"), at: [295.5, -297.0], bricks: &CONES[2], folk: &[] },
    // A yellow hatchback that will not go anywhere, with flowers where the engine was.
    Scene {
        id: "flower-bed",
        when: After("keys/keys"),
        at: [285.0, -295.0],
        bricks: &[
            brick(285.0, -295.0, 0.0, [3.9, 0.75, 1.65], SCHOOL),
            brick(285.5, -295.0, 0.75, [2.0, 0.6, 1.5], 0x2b3a44),
            brick(285.5, -295.0, 1.35, [2.1, 0.08, 1.55], SCHOOL),
            brick(283.8, -295.0, 0.75, [1.2, 0.18, 1.3], 0x5a3b28).airy(),
            brick(283.6, -295.35, 0.93, [0.45, 0.3, 0.45], 0xc8202c).airy(),
            brick(284.0, -294.8, 0.93, [0.45, 0.35, 0.45], 0xe8d3c6).airy(),
            brick(283.5, -294.7, 0.93, [0.4, 0.25, 0.4], 0xc05a8a).airy(),
            brick(285.5, -295.0, 1.43, [1.6, 0.26, 1.1], 0x6f9a4a).airy(),
        ],
        folk: &[],
    },
];
