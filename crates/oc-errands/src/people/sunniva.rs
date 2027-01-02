//! Sunniva Drake keeps the lamp on Gannet Light. She can do anything with a spanner, and nothing in a boat.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const OIL: u32 = 0xd8a030;
const NAVY: u32 = 0x2f4058;
const RUST: u32 = 0xc8502f;

pub static SUNNIVA: Person = Person {
    id: "sunniva",
    name: "Sunniva Drake",
    seed: 7914,
    looks: Looks { top: OIL, legs: NAVY, hat: None, hair: None },
    about: "Keeps the lamp on Gannet Light. Gets seasick.",
    hail: "You! Does the ground move here, or is that me? I've come by boat.",
    hello: [
        "Hello. Stand still, please, there's enough going up and down today.",
        "Remy. Hold this. No, by the clean end. There isn't one? Then just hold it.",
        "Ah, dry feet! I like you better every time.",
    ],
    how: &[
        "The lamp's well. She has a new bearing. I'd like one, too, for my left knee.",
        "A cormorant has moved into the oil store. We've divided it up. I have the oil.",
        "Good. I've only been sick twice, and once was from a biscuit.",
    ],
    after: &[
        ("a-hundred-and-nine-steps", "I've counted again. A hundred and ten. I now say good morning to the doorstep."),
        (
            "fog-duty/machine",
            "The machine rang last night. It wanted to tell me that everything was fine. I was so touched that I went over.",
        ),
        ("fog-duty/by-hand", "Hob hums as well. It turns out that I'm the second voice. Twenty years, and I'm the second voice!"),
    ],
    knows: &[
        (
            "juno",
            "Juno Pallister swims out to me from the beach. For fun! I've told her there are boats. She said there's no need to be rude.",
        ),
        ("mina", "Do you know Mina Takko, at the airfield? She sends me grease on my birthday. In a tin, with a ribbon round it."),
        (
            "agatha",
            "Agatha Crewe walks a tortoise round the lighthouse path on Sundays, and writes down the times. I've never seen him once.",
        ),
    ],
    quests: &[
        Quest {
            id: "a-hundred-and-nine-steps",
            name: "A Hundred and Nine Steps",
            offer: "I need a lens taken out to the light. It's glass, it's heavy, and the sea is wet. I can carry it. I just can't look at the water while I do.",
            ends: &[("a-hundred-and-nine-steps", "Gannet Light has stopped winking. And it has a hundred and ten steps.")],
        },
        Quest {
            id: "fog-duty",
            name: "Fog Duty",
            offer: "There's fog coming, and my lamp stands still. Three boats, and all of them think they know the way. I need you out there, now.",
            ends: &[
                ("fog-duty/machine", "The light turns by itself. Sunniva sits on the quay and looks at it."),
                ("fog-duty/by-hand", "The skippers turn the light by hand. On Thursdays it goes a little fast."),
            ],
        },
    ],
    minds: &[("fog-duty/machine", 1), ("fog-duty/by-hand", 2)],
    favour: Favour::Ride(&[
        ("Gannet Light", [1078.0, 2.7, -640.0], EAST),
        ("The quay, by the ferry", [605.0, 0.2, 75.0], WEST),
        ("Stiltwater, in the wetland", [209.0, 0.2, -803.0], SOUTH),
    ]),
    favour_lines: [
        "Is the supply boat going anywhere?",
        "Always. It has never asked me first. Sit in the middle, look at the edge, and don't talk about soup.",
    ],
    gone: "Sunniva Drake is dead. Gannet Light was dark for one night, and every boat stayed at home.",
    day: [
        spot(605.0, 345.0, WEST, Stand, "on the quay, where the supply boat lies"),
        spot(605.0, 300.0, EAST, Eats, "on the quay, with her back to the boats"),
        spot(605.0, 195.0, WEST, Call, "on the quay, by the lamps"),
        spot(1097.0, -634.0, EAST, Stand, "on Gannet Light, the island in the bay"),
    ],
    moved: Some((
        "fog-duty/machine",
        [
            spot(605.0, 345.0, WEST, Stand, "on the quay, where the supply boat lies"),
            spot(605.0, 300.0, EAST, Eats, "on the quay, with her back to the boats"),
            spot(605.0, 195.0, WEST, Call, "on the quay, by the lamps"),
            spot(606.0, 304.0, EAST, Stand, "at the card table on the quay, looking at the light"),
        ],
    )),
};

pub static SCENES: &[Scene] = &[
    Scene {
        id: "the-lens",
        when: During("a-hundred-and-nine-steps", 4, 4),
        at: [1020.0, -640.0],
        bricks: &[brick(1040.0, -639.2, 0.0, [0.9, 0.8, 0.9], WOOD).airy(), brick(1040.0, -639.2, 0.8, [0.6, 0.12, 0.6], 0xa8d8e0).airy()],
        folk: &[],
    },
    Scene {
        id: "the-patience",
        when: During("fog-duty", 1, 2),
        at: [786.0, 66.0],
        bricks: &[
            brick(788.0, 66.0, -0.3, [2.4, 1.1, 7.0], 0x3f6a5a),
            brick(788.0, 65.0, 0.8, [1.6, 1.5, 2.0], PALE),
            brick(788.0, 68.0, 0.8, [0.1, 3.0, 0.1], WOOD).airy(),
            brick(788.0, 68.0, 3.8, [0.3, 0.3, 0.3], 0xffd860).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "the-second-patience",
        when: During("fog-duty", 1, 2),
        at: [928.0, -120.0],
        bricks: &[
            brick(928.0, -120.0, -0.3, [2.4, 1.1, 7.0], 0x3f5a7a).turned(0.6),
            brick(928.0, -120.0, 0.8, [1.6, 1.5, 2.0], PALE).turned(0.6),
            brick(929.6, -117.8, 0.8, [0.1, 3.0, 0.1], WOOD).airy(),
            brick(929.6, -117.8, 3.8, [0.3, 0.3, 0.3], 0xffd860).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "hobs-boat",
        when: During("fog-duty", 1, 2),
        at: [868.0, -360.0],
        bricks: &[
            brick(868.0, -360.0, -0.3, [2.0, 0.9, 5.4], RUST).turned(-0.4),
            brick(868.0, -360.0, 0.6, [1.2, 1.3, 1.4], WOOD).turned(-0.4),
            brick(867.3, -358.3, 0.6, [0.1, 2.6, 0.1], WOOD).airy(),
            brick(867.3, -358.3, 3.2, [0.3, 0.3, 0.3], 0xffd860).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "the-machine",
        when: After("fog-duty/machine"),
        at: [1086.0, -645.0],
        bricks: &[
            brick(1086.0, -646.0, 0.0, [1.2, 1.6, 0.8], STEEL),
            brick(1086.0, -645.58, 1.0, [0.5, 0.3, 0.05], 0x4fd08a).airy(),
            brick(1086.0, -646.0, 1.6, [0.14, 3.2, 0.14], DARK),
            brick(1086.0, -646.0, 4.7, [0.4, 0.3, 0.4], 0x60ff9a).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "card-table",
        when: After("fog-duty/machine"),
        at: [608.0, 304.0],
        bricks: &[
            brick(608.0, 306.0, 0.0, [0.8, 0.74, 0.8], WOOD),
            brick(608.0, 306.0, 0.74, [0.2, 0.03, 0.28], PALE).airy(),
            brick(607.8, 306.25, 0.74, [0.2, 0.03, 0.28], PALE).airy().turned(0.5),
            brick(608.25, 305.8, 0.74, [0.12, 0.2, 0.12], OIL).airy(),
        ],
        folk: &[extra(
            "Hob",
            7953,
            (0x4f5f4a, 0x3a3a40),
            [606.0, 307.4],
            EAST,
            Stand,
            &[
                "I've lost eleven games to her. She still doesn't know the rules. Nor do I. She's better at it.",
                "She looks up every nine seconds. That's the lamp. You could set a clock by her.",
            ],
        )],
    },
    Scene {
        id: "thursday-watch",
        when: After("fog-duty/by-hand"),
        at: [1088.0, -634.0],
        bricks: &[
            brick(1088.0, -631.6, 0.0, [1.8, 0.46, 0.5], WOOD),
            // The stove, and its pipe.
            brick(1085.6, -632.0, 0.0, [0.7, 0.9, 0.7], DARK),
            brick(1085.6, -632.0, 0.9, [0.14, 1.6, 0.14], DARK).airy(),
            brick(1085.6, -631.6, 0.3, [0.3, 0.25, 0.06], 0xff8a3a).airy(),
            brick(1085.5, -632.0, 0.9, [0.24, 0.24, 0.24], 0x3f6fa8).airy(),
            // The list: who, and when.
            brick(1090.6, -631.6, 0.0, [0.1, 1.9, 0.1], WOOD),
            brick(1090.6, -631.5, 1.0, [0.8, 0.8, 0.06], PALE).airy(),
        ],
        folk: &[
            extra(
                "Hob",
                7953,
                (0x4f5f4a, 0x3a3a40),
                [1088.0, -634.0],
                SOUTH,
                Stand,
                &["It's not fast. It's lively.", "A hundred and ten steps. I've started bringing the cake in two halves."],
            ),
            extra(
                "Yrsa",
                7962,
                (0x7a4a5a, 0x3f4650),
                [1085.8, -634.2],
                SOUTH,
                Eats,
                &["I've the Fridays. My boat goes home by the light that I'm turning. Think about that. I do, every Friday."],
            ),
        ],
    },
];
