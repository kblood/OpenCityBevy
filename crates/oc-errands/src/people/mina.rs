//! Mina Takko hears what is wrong with an engine. For nineteen years she has sent other people into the air.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const TEAL: u32 = 0x2f6f73;
const YELLOW: u32 = 0xe8b84a;
const CRATE: u32 = 0x2f5f9a;

pub static MINA: Person = Person {
    id: "mina",
    name: "Mina Takko",
    seed: 7514,
    looks: Looks { top: TEAL, legs: 0x39404a, hat: Some(0xe0a02c), hair: None },
    about: "Mechanic at the airfield. Hears everything. Has never flown.",
    hail: "Stop! Your left front wheel is unhappy. I heard it from the gate.",
    hello: [
        "I heard you coming. I hoped it was the wind.",
        "Hello. Don't lean on that, it's drying. Don't lean on that either.",
        "There you are. I knew your step. You walk like a well-set engine.",
    ],
    how: &[
        "Good. Nothing fell down today that wasn't meant to.",
        "I dreamt that I was flying. I woke up and checked the bed for loose bolts.",
        "Tired. A gentleman landed with his wheels up and asked me whether that would cost extra.",
    ],
    after: &[
        ("if-it-rattles", "She hasn't rattled since. I nearly miss it. It was company."),
        (
            "both-feet/sky",
            "Eleven landings! Nine of them on purpose! Birdie says I'm the slowest pilot who ever lived. I had that put on a sign.",
        ),
        ("both-feet/bench", "Come and sit. No, don't talk. Do you hear that? That's a valve that wants a holiday."),
    ],
    knows: &[
        ("leopoldine", "In Alderbank lives Leopoldine Marsh. She drives by ear, too. She once told me my own gearbox over the phone."),
        ("amadou", "Amadou Reeve counts frogs out in the wetland. Whenever I test an engine he writes me a letter. A polite one."),
        ("sunniva", "Gannet Light has a lamp that turns on a bath of oil. Sunniva Drake looks after it. We talk about grease. For hours."),
    ],
    quests: &[
        Quest {
            id: "if-it-rattles",
            name: "If It Rattles",
            offer: "The yellow plane rattles. They don't make the part any more, so I need a bedspring and a hose clamp, and somebody with hands who isn't afraid of either.",
            ends: &[("if-it-rattles", "A bedspring from the motel, a clamp from the pumps. The yellow plane has stopped asking.")],
        },
        Quest {
            id: "both-feet",
            name: "Both Feet",
            offer: "Nineteen years I've sent people up, and I've never been. If you can fly the yellow one, take me with you. Ask me quickly. I'm holding on to a table.",
            ends: &[
                ("both-feet/sky", "She saw the sea from above, and now she's learning to fly. Thoroughly."),
                ("both-feet/bench", "She saw the sea from above. Now she teaches others to listen to engines."),
            ],
        },
    ],
    minds: &[("both-feet/sky", 2), ("both-feet/bench", 1)],
    favour: Favour::Mend,
    favour_lines: [
        "Something in my car is unhappy.",
        "Yes, I hear it. ... There. It was the small thing behind the big thing. It always is.",
    ],
    gone: "Mina Takko is dead. They let every engine on the airfield run for one minute, and then it was quiet.",
    day: [
        spot(-806.0, 14.0, EAST, Stand, "on the apron of the airfield, west of the city"),
        spot(-842.0, 26.0, 0.6, Stand, "at the yellow plane on the airfield"),
        spot(-712.0, -20.0, SOUTH, Eats, "in the car park before the airfield's gate"),
        spot(-800.0, -16.0, WEST, Call, "under the lamps on the airfield's apron"),
    ],
    moved: Some((
        "both-feet/sky",
        [
            spot(-855.0, 30.0, WEST, Stand, "by the taxiway of the airfield, with a checklist"),
            spot(-842.0, 26.0, 0.6, Stand, "at the yellow plane on the airfield"),
            spot(-712.0, -20.0, SOUTH, Eats, "in the car park before the airfield's gate"),
            spot(-800.0, -16.0, WEST, Call, "under the lamps on the airfield's apron"),
        ],
    )),
};

pub static SCENES: &[Scene] = &[
    // Beds that nobody will sleep in again, standing on their sides.
    Scene {
        id: "old-beds",
        when: During("if-it-rattles", 1, 2),
        at: [-92.0, -178.0],
        bricks: &[
            brick(-92.0, -178.0, 0.0, [0.22, 1.2, 1.9], 0xcfc4b0),
            brick(-92.3, -177.8, 0.0, [0.2, 1.1, 1.8], 0x9fb0b8).turned(0.12),
            brick(-91.8, -176.0, 0.0, [1.9, 0.24, 0.95], 0xd8c0b0).turned(0.3),
            brick(-91.8, -179.9, 0.0, [0.5, 0.32, 0.5], STEEL).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "blue-crate",
        when: During("if-it-rattles", 1, 3),
        at: [-83.8, -120.0],
        bricks: &[
            brick(-83.8, -120.0, 0.0, [0.9, 0.55, 0.7], CRATE),
            brick(-83.8, -120.2, 0.55, [0.5, 0.12, 0.14], STEEL).airy().turned(0.5),
            brick(-83.6, -119.8, 0.55, [0.24, 0.16, 0.24], DARK).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "slowest-pilot",
        when: After("both-feet/sky"),
        at: [-852.0, 36.0],
        bricks: &[
            brick(-851.0, 37.0, 0.0, [0.1, 1.5, 0.1], WOOD),
            brick(-851.0, 34.4, 0.0, [0.1, 1.5, 0.1], WOOD),
            brick(-851.0, 35.7, 0.95, [0.08, 0.95, 3.0], YELLOW),
            brick(-851.05, 35.7, 1.5, [0.06, 0.16, 2.4], DARK).airy(),
            brick(-851.05, 35.7, 1.15, [0.06, 0.12, 1.7], TEAL).airy(),
            // A pole with ribbons, one for each landing on purpose.
            brick(-851.0, 38.4, 0.0, [0.08, 3.4, 0.08], PALE),
            brick(-851.0, 38.8, 3.1, [0.04, 0.16, 0.8], 0xc8402f).airy(),
            brick(-851.0, 38.8, 2.85, [0.04, 0.16, 0.7], YELLOW).airy(),
            brick(-851.0, 38.8, 2.6, [0.04, 0.16, 0.8], TEAL).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "listening-bench",
        when: After("both-feet/bench"),
        at: [-800.0, 36.0],
        bricks: &[
            brick(-798.0, 37.0, 0.0, [0.9, 0.85, 3.0], WOOD),
            // An engine on the bench, with its lid off.
            brick(-798.0, 37.4, 0.85, [0.6, 0.5, 0.8], STEEL),
            brick(-798.0, 37.4, 1.35, [0.34, 0.12, 0.66], YELLOW).airy(),
            brick(-798.0, 36.0, 0.85, [0.4, 0.1, 0.5], 0xb23a2c).airy(),
            brick(-799.6, 37.6, 0.0, [0.4, 0.5, 0.4], DARK),
            brick(-799.6, 36.2, 0.0, [0.4, 0.5, 0.4], DARK),
            brick(-797.4, 37.0, 0.85, [0.08, 1.0, 1.6], DARK),
        ],
        folk: &[
            extra(
                "Fenno",
                7539,
                (0x8a5a3a, 0x3a3d42),
                [-800.6, 38.8],
                EAST,
                Stand,
                &[
                    "Ssh. It's saying something. ... No. That was you.",
                    "Mina made me listen to a kettle for a week. I've never felt so much for a kettle.",
                ],
            ),
            extra(
                "Edda",
                7547,
                (0x5f8a5a, 0x4a4238),
                [-800.6, 34.6],
                EAST,
                Stand,
                &["First you listen, then you may have a spanner. I'm still at listening."],
            ),
        ],
    },
];
