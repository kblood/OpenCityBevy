//! Pell Marchetti writes the obituaries. Nobody is kinder about people, provided that they are dead.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const INK: u32 = 0x2b2b33;

pub static PELL: Person = Person {
    id: "pell",
    name: "Pell Marchetti",
    seed: 7312,
    looks: Looks { top: INK, legs: INK, hat: None },
    about: "Writes the obituaries for the paper.",
    hail: "Hold still a moment. No. You're not on my list. Good for you.",
    hello: [
        "I've begun yours. It's short.",
        "Good day. How would you spell your name, if somebody had to?",
        "It's you! Sit down. I've just buried an admiral, and I need cheering up.",
    ],
    how: &[
        "Busy. People will insist on it. Tuesdays are the worst, and nobody knows why.",
        "I've written four thousand lives, and I've learnt one thing: it's always somebody's hands that they remember.",
        "They say it's a sad job. It's the only page in the paper on which everybody is forgiven.",
    ],
    after: &[
        ("deepest-sympathies/alive", "Mr Crumb has corrected my correction. I've never been so happy to be wrong."),
        ("deepest-sympathies/dead", "Somebody puts fresh bread on the Crumb memorial every morning. I'm not asking."),
        ("a-good-likeness", "I still get paper flowers in the post. One of them can stand up by itself."),
        ("stop-press", "Mr Bloom has given me the whole page. He has also given me the dog. It's his handwriting, but it's a start."),
    ],
    knows: &[
        ("leopoldine", "Leopoldine Marsh, in Alderbank. I've had her obituary ready since 'seventy-four. She keeps ruining it."),
        ("ingrith", "Ingrith Vale, night nurse at the hospital. We're in the same trade. She just wins more often."),
        ("emeric", "Emeric Stout keeps pigeons in Midrise. He sent me a death notice for one. I printed it. It was better than most."),
    ],
    quests: &[
        Quest {
            id: "deepest-sympathies",
            name: "Deepest Sympathies",
            offer: "On Tuesday I buried a Mr Abel Crumb in eleven lines. On Wednesday he bought a paper to read them. Would you find out which of us is wrong?",
            ends: &[
                ("deepest-sympathies/alive", "Abel Crumb is alive, and answers his sixty letters in person."),
                ("deepest-sympathies/dead", "Abel Crumb stays dead. He unveiled his own bench."),
            ],
        },
        Quest {
            id: "a-good-likeness",
            name: "A Good Likeness",
            offer: "Somebody died, and nobody rang to tell me who she was. I've got three things from her pocket, and until five o'clock. Will you go and look for her?",
            ends: &[("a-good-likeness", "Nella Ferris cleaned the hospital, and was a duchess at night. Two hundred came.")],
        },
        Quest {
            id: "stop-press",
            name: "Stop Press",
            offer: "My editor has cut the dead to six words each. I'd like him to see how that reads. It's childish, it's petty, and I've planned it for a month. Are you in?",
            ends: &[("stop-press", "The editor read his own obituary. Six words. The dead have as many as they need now.")],
        },
    ],
    minds: &[("deepest-sympathies/alive", 1), ("deepest-sympathies/dead", 0)],
    favour: Favour::Calm,
    favour_lines: ["Could I have passed away?", "\"Suddenly, and much regretted.\" It's on the wire. Nobody chases the dead for long."],
    gone: "Pell had written her own. It says: \"See above.\"",
    day: [
        spot(60.0, 95.0, 1.5708, Stand, "on the pavement west of the Wren Corner Market"),
        spot(96.0, 105.5, 0.0, Eats, "near the Wren Corner Market"),
        spot(140.0, 150.0, 1.5708, Call, "behind the crossing on Ledger High Street"),
        spot(45.0, 75.0, 0.0, Stand, "under a lamp, south of the hospital"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    // He is at home on Sundays, and at his place across from the diner on all other days.
    Scene {
        id: "crumb-alive",
        when: After("deepest-sympathies/alive"),
        at: [105.0, 146.0],
        bricks: &[
            brick(107.0, 146.0, 0.42, [0.5, 0.05, 0.5], 0x2f7f6b),
            brick(107.0, 146.3, 0.45, [0.5, 0.5, 0.05], 0x2f7f6b),
            brick(107.0, 146.0, 0.0, [0.36, 0.42, 0.36], STEEL),
            // Sixty letters.
            brick(108.0, 146.0, 0.0, [0.5, 0.45, 0.4], PALE),
            brick(108.0, 146.0, 0.45, [0.4, 0.14, 0.3], 0xf0ead8).airy().turned(0.3),
        ],
        folk: &[extra(
            "Abel",
            7321,
            (0x8a6f4c, 0x4b4a46),
            [105.0, 146.0],
            3.1416,
            Eats,
            &[
                "Letter forty-one. She wants her E flat back. I remember that E flat.",
                "Alive again! The rent's the same, but one gets more visitors.",
                "Sundays from three. Bring your own cup. I'm out of cups.",
            ],
        )],
    },
    // The bench with a plate and a loaf, and an old man in dark glasses who is nobody at all.
    Scene {
        id: "crumb-dead",
        when: After("deepest-sympathies/dead"),
        at: [107.0, 147.0],
        bricks: &[
            brick(108.0, 146.5, 0.4, [1.8, 0.08, 0.5], WOOD),
            brick(108.0, 146.74, 0.6, [1.8, 0.45, 0.06], WOOD),
            brick(107.3, 146.5, 0.0, [0.1, 0.4, 0.42], DARK),
            brick(108.7, 146.5, 0.0, [0.1, 0.4, 0.42], DARK),
            brick(108.0, 146.7, 0.72, [0.5, 0.2, 0.05], 0xcfa75c).airy(),
            brick(108.5, 146.45, 0.48, [0.3, 0.12, 0.14], 0xc98f6b).airy(),
        ],
        folk: &[extra(
            "Man in dark glasses",
            7321,
            (0x1c1c20, 0x1c1c20),
            [105.0, 146.0],
            3.1416,
            Stand,
            &[
                "I never knew him. But what a man! It says so on the plate.",
                "\"He left every room in tune.\" I have to sit down when I read that. On him, as it were.",
            ],
        )],
    },
    // Paper flowers at the stage where she once threw kisses.
    Scene {
        id: "duchess",
        when: After("a-good-likeness"),
        at: [88.0, 34.0],
        bricks: &[
            brick(86.0, 34.0, 0.0, [0.3, 0.25, 0.3], 0x9c3b2e),
            brick(86.0, 34.0, 0.25, [0.36, 0.3, 0.36], 0xf0ead8).airy(),
            brick(87.0, 34.2, 0.0, [0.3, 0.25, 0.3], 0x3f86a8),
            brick(87.0, 34.2, 0.25, [0.36, 0.3, 0.36], 0xb06a93).airy(),
            brick(88.0, 34.0, 0.0, [0.3, 0.25, 0.3], 0x9c3b2e),
            brick(88.0, 34.0, 0.25, [0.36, 0.3, 0.36], 0xe2c04c).airy(),
        ],
        folk: &[],
    },
];
