//! Hattie Quince has the Kettle Corner Shop. She has fed the Corridor for forty years, and thought the mice did.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const FLOUR: u32 = 0xeae2cf;
const APRON: u32 = 0xa8503f;
const BRASS: u32 = 0xc8a050;
const CRUST: u32 = 0xb07a3a;

pub static HATTIE: Person = Person {
    id: "hattie",
    name: "Hattie Quince",
    seed: 8212,
    looks: Looks { top: APRON, legs: 0x4a4650, hat: None, hair: None },
    about: "Keeps the Kettle Corner Shop. Feeds the street.",
    hail: "You're thin. Don't argue. I've a scale here, we can settle it.",
    hello: [
        "There you are. Eat this. Then talk.",
        "Morning! Mind the step, it's been there for forty years and people still act surprised.",
        "Remy, love. Hold the door. No, hold it open. There's a smell that wants to go out.",
    ],
    how: &[
        "Busy. A man wanted half an egg. I gave him the other half as well.",
        "I burnt a batch this morning, and sold it as dark. They've asked for more.",
        "My feet are older than I am. I've had them looked at.",
    ],
    after: &[
        ("short-measure", "Mr Lacey comes in every week to see that it's still wrong. He buys a pound of flour, and bows."),
        ("the-last-loaf/forgiven", "Nobody owes me a thing. And they won't stop bringing cake! I run a bakery! What am I to do with cake?"),
        (
            "the-last-loaf/collected",
            "It's got a window, the new oven. I pull up a chair. It's better than television. It rises at the end.",
        ),
    ],
    knows: &[
        (
            "ingrith",
            "Nurse Ingrith Vale buys two rolls on her way to work, and forgets them on the counter. I send them after her. By ambulance.",
        ),
        (
            "dolores",
            "Dolores Finch at the motor inn rings me at four in the morning. We're the only two up. We don't say much. We put the kettle on.",
        ),
        ("agatha", "Agatha Crewe walks a tortoise past my door. He has eaten a lettuce off my step twice, and she pays for both."),
    ],
    quests: &[
        Quest {
            id: "short-measure",
            name: "Short Measure",
            offer: "Somebody's been at my scale, and now the whole street thinks I'm a thief. I want to know who. I've a rolling pin, and you've got the legs.",
            ends: &[("short-measure", "Walter's scale gave thirty grams too much for forty years. Now it does again.")],
        },
        Quest {
            id: "the-last-loaf",
            name: "The Last Loaf",
            offer: "I've four dinners getting cold and nobody to drive them. You've a face that people open the door to. Would you?",
            ends: &[
                ("the-last-loaf/forgiven", "The tab book went into the oven. The street has been bringing cake."),
                ("the-last-loaf/collected", "The street remembered its bread, and Hattie has a new oven."),
            ],
        },
    ],
    minds: &[("the-last-loaf/forgiven", 2), ("the-last-loaf/collected", 1)],
    favour: Favour::Rebate(10),
    favour_lines: ["Do I still pay what you pay?", "Everywhere there's flour, love. Say my name. If they pull a face, tell me the face."],
    gone: "Hattie Quince is dead. There was bread on every step in the Corridor that morning, and nobody knew who from.",
    day: [
        spot(-485.0, -562.0, EAST, Stand, "before the Kettle Corner Shop, in the Corridor"),
        spot(-470.0, -540.0, NORTH, Eats, "round the corner from the Kettle Corner Shop"),
        spot(-450.0, -545.0, EAST, Stand, "on the pavement east of the Kettle Corner Shop"),
        spot(-485.0, -562.0, SOUTH, Call, "before the Kettle Corner Shop, waiting for the oven"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    Scene {
        id: "walters-scale",
        when: During("short-measure", 0, 6),
        at: [-479.0, -558.6],
        bricks: &[
            brick(-479.0, -558.0, 0.0, [1.0, 0.8, 0.7], WOOD),
            brick(-479.0, -558.0, 0.8, [0.34, 0.14, 0.24], DARK).airy(),
            brick(-479.0, -558.0, 0.94, [0.05, 0.24, 0.05], BRASS).airy(),
            brick(-479.0, -558.0, 1.18, [0.6, 0.03, 0.05], BRASS).airy().turned(0.1),
            brick(-479.27, -558.0, 1.05, [0.22, 0.04, 0.22], BRASS).airy(),
            brick(-478.73, -558.0, 1.05, [0.22, 0.04, 0.22], BRASS).airy(),
            brick(-479.14, -558.18, 0.82, [0.05, 0.05, 0.05], 0xffffff).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "scale-with-flowers",
        when: After("short-measure"),
        at: [-479.0, -558.6],
        bricks: &[
            brick(-479.0, -558.0, 0.0, [1.0, 0.8, 0.7], WOOD),
            brick(-479.0, -558.0, 0.8, [0.34, 0.14, 0.24], DARK).airy(),
            brick(-479.0, -558.0, 0.94, [0.05, 0.24, 0.05], BRASS).airy(),
            brick(-479.0, -558.0, 1.18, [0.6, 0.03, 0.05], BRASS).airy().turned(0.1),
            brick(-479.27, -558.0, 1.05, [0.22, 0.04, 0.22], BRASS).airy(),
            brick(-478.73, -558.0, 1.05, [0.22, 0.04, 0.22], BRASS).airy(),
            // A glass with flowers, for Walter.
            brick(-478.65, -558.2, 0.8, [0.08, 0.16, 0.08], 0xa8d0d8).airy(),
            brick(-478.65, -558.2, 0.96, [0.2, 0.16, 0.2], 0xe0b040).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "the-tab-book",
        when: During("the-last-loaf", 3, 6),
        at: [-480.4, -560.4],
        bricks: &[brick(-478.3, -558.25, 0.81, [0.26, 0.06, 0.2], 0x7a2f2a).airy().turned(0.3)],
        folk: &[],
    },
    Scene {
        id: "soup-table",
        when: After("the-last-loaf/forgiven"),
        at: [-488.6, -562.4],
        bricks: &[
            brick(-488.6, -560.4, 0.0, [3.2, 0.76, 0.9], WOOD),
            brick(-488.6, -560.4, 0.76, [3.3, 0.03, 1.0], FLOUR).airy(),
            brick(-488.6, -560.4, 0.79, [0.5, 0.36, 0.5], STEEL).airy(),
            brick(-489.7, -560.4, 0.79, [0.34, 0.14, 0.2], CRUST).airy(),
            brick(-487.6, -560.3, 0.79, [0.3, 0.16, 0.3], 0xe8a0b0).airy(),
            brick(-487.2, -560.6, 0.79, [0.26, 0.12, 0.26], 0x6a4028).airy(),
        ],
        folk: &[
            extra(
                "Nan Petty",
                8270,
                (0x8a7aa8, 0x3f4048),
                [-489.4, -559.0],
                NORTH,
                Eats,
                &["I still pay. One button a bowl. You can't let people give you things, you'd never get out from under it."],
            ),
            extra(
                "Mr Lacey",
                8267,
                (0x7c8086, 0x3f4247),
                [-487.2, -559.0],
                NORTH,
                Eats,
                &["I have measured this bowl. It is far too full. I've written: \"No objection.\""],
            ),
        ],
    },
    Scene {
        id: "the-new-oven",
        when: After("the-last-loaf/collected"),
        at: [-488.1, -560.2],
        bricks: &[
            brick(-488.1, -558.0, 0.0, [1.5, 1.6, 1.1], STEEL),
            brick(-488.1, -558.57, 0.6, [1.0, 0.6, 0.06], 0xffa040).airy(),
            brick(-488.1, -558.62, 1.28, [1.1, 0.06, 0.06], DARK).airy(),
            brick(-488.5, -558.0, 1.6, [0.14, 0.2, 0.14], 0xa8d0d8).airy(),
            brick(-488.5, -558.0, 1.8, [0.34, 0.26, 0.34], 0xe07a8a).airy(),
            brick(-487.7, -558.0, 1.6, [0.4, 0.18, 0.24], CRUST).airy(),
            brick(-490.1, -559.6, 0.0, [0.45, 0.45, 0.45], WOOD),
        ],
        folk: &[extra(
            "Nan Petty",
            8270,
            (0x8a7aa8, 0x3f4048),
            [-488.1, -559.3],
            SOUTH,
            Stand,
            &["Lovely, isn't it? I put in a button. It's somewhere under the paint."],
        )],
    },
];
