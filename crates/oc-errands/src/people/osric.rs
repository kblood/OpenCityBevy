//! Osric Fennimore keeps what the city leaves on its buses. He knows the owners by what they forget.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const UMBRELLA: u32 = 0x1f2226;
const COUNTER: u32 = 0x4a6b5f;
const BRASS: u32 = 0xc09a4a;

pub static OSRIC: Person = Person {
    id: "osric",
    name: "Osric Fennimore",
    seed: 7602,
    looks: Looks { top: 0x4a5a4f, legs: 0x33363b, hat: None, hair: None },
    about: "Keeps the buses' lost property. Remembers every glove.",
    hail: "Excuse me! Have you lost anything? Take your time. People often don't know.",
    hello: [
        "Good day. Lost, found, or passing?",
        "You again. And with everything you came with. I'm always a little disappointed.",
        "Ah, Remy. Item nought. Found on a Tuesday, not to be handed out.",
    ],
    how: &[
        "Four gloves today. All left. Somewhere there's a very cold right hand.",
        "A lady left a cake on the ten. I've labelled it. I'm trying not to look at it.",
        "Somebody handed in a door key without a door. I've started trying doors.",
    ],
    after: &[
        ("umbrella-114", "Winifred and I walk on Fridays. It hasn't rained once. We take the umbrella all the same."),
        (
            "the-man-who-loses-things/chairs",
            "Eleven people last Thursday. Nobody had lost a thing. We had to borrow chairs from the hospital.",
        ),
        (
            "the-man-who-loses-things/finder",
            "Tobin found a trombone today. He played it all the way back on the thirty. They want him to stop. I don't.",
        ),
        (
            "left-luggage",
            "Mr Till has sent me a clock, to say thank you. It rings whenever it likes. We have that in common now, he and I.",
        ),
    ],
    knows: &[
        (
            "dolores",
            "The Ledger Motor Inn sends me what its guests forget. Dolores Finch packs it, at night. She folds socks like letters.",
        ),
        ("hattie", "Hattie Quince at the Kettle Corner Shop once handed in a penny. One penny. I framed the form."),
        (
            "ambrose",
            "Ambrose Tulley lost a deckchair on the number nine. It came to me. It is still on the list, under Deckchair, sulking.",
        ),
    ],
    quests: &[
        Quest {
            id: "umbrella-114",
            name: "Umbrella No. 114",
            offer: "There was a note in the handle of umbrella one hundred and fourteen. It has lain here for twenty-six years. I'd like to know who's been waiting. Officially.",
            ends: &[("umbrella-114", "Winifred lost her umbrellas on purpose. Now they share one, on Fridays.")],
        },
        Quest {
            id: "the-man-who-loses-things",
            name: "The Man Who Loses Things",
            offer: "One gentleman loses something every day. I don't believe in that much bad luck. Follow him for me, would you? Kindly.",
            ends: &[
                ("the-man-who-loses-things/chairs", "On Thursdays there's tea at the bus stop, for people who've lost nothing."),
                ("the-man-who-loses-things/finder", "Tobin rides all three lines and finds what others lose."),
            ],
        },
        Quest {
            id: "left-luggage",
            name: "Left Luggage",
            offer: "Come closer. No, not that close. There's a suitcase. It's ticking. I've been very brave since noon, and I'd like to stop now.",
            ends: &[("left-luggage", "Thirty-one alarm clocks in one suitcase. It was collected. Punctually.")],
        },
    ],
    minds: &[("the-man-who-loses-things/chairs", 2), ("the-man-who-loses-things/finder", 1)],
    favour: Favour::Ride(&[
        ("Lake Road, in the south", [17.0, 0.2, 560.0], WEST),
        ("Quayside, by the water", [571.0, 0.2, 370.0], EAST),
        ("West Coral Gate", [-433.0, 0.2, 18.0], NORTH),
        ("North Meridian", [17.0, 0.2, -372.0], WEST),
    ]),
    favour_lines: ["I've lost my way.", "Then hop on. The staff bus isn't on the timetable. Officially it's an umbrella."],
    gone: "Osric Fennimore is dead. The buses stopped for a minute, and nobody left anything behind.",
    day: [
        spot(240.0, 19.0, NORTH, Stand, "at the bus stop on Ibis Avenue"),
        spot(571.0, 368.0, SOUTH, Eats, "at the Quayside bus stop"),
        spot(290.0, 478.0, EAST, Stand, "at the bus stop on Harbor Street"),
        spot(-88.0, 19.0, NORTH, Umbrella, "at the last bus on Meridian West"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    Scene {
        id: "second-umbrella",
        when: During("umbrella-114", 1, 1),
        at: [295.2, 301.4],
        bricks: &[
            brick(295.2, 300.7, 0.0, [0.07, 0.95, 0.07], UMBRELLA).airy(),
            brick(295.2, 300.7, 0.3, [0.13, 0.55, 0.13], UMBRELLA).airy(),
            brick(295.2, 300.7, 0.95, [0.05, 0.08, 0.2], BRASS).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "third-umbrella",
        when: During("umbrella-114", 2, 2),
        at: [226.6, 371.4],
        bricks: &[
            brick(225.8, 371.8, 0.0, [0.07, 0.95, 0.07], UMBRELLA).airy(),
            brick(225.8, 371.8, 0.3, [0.13, 0.55, 0.13], UMBRELLA).airy(),
            brick(225.8, 371.8, 0.95, [0.05, 0.08, 0.2], BRASS).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "fridays",
        when: After("umbrella-114"),
        at: [576.0, 367.0],
        bricks: &[],
        folk: &[extra(
            "Winifred",
            7655,
            (0x7a3f5c, 0x2f3440),
            [578.5, 367.0],
            WEST,
            Umbrella,
            &[
                "He asked me to sign for the umbrella. I signed. Then he asked me to sign for the walk.",
                "Twenty-six years, dear. I've had buses that came later than that. Not many.",
                "No, it isn't raining. That's not what it's for.",
            ],
        )],
    },
    Scene {
        id: "lost-teapot",
        when: During("the-man-who-loses-things", 3, 4),
        at: [47.0, 27.6],
        bricks: &[
            brick(47.0, 27.6, 0.0, [0.4, 0.45, 0.4], WOOD).airy(),
            brick(47.0, 27.6, 0.45, [0.24, 0.2, 0.24], 0x3f6fa8).airy(),
            brick(47.0, 27.82, 0.55, [0.05, 0.06, 0.2], 0x3f6fa8).airy(),
            brick(47.0, 27.6, 0.65, [0.08, 0.06, 0.08], PALE).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "thursday-chairs",
        when: After("the-man-who-loses-things/chairs"),
        at: [247.0, 20.0],
        bricks: &[
            brick(247.0, 20.2, 0.0, [1.4, 0.74, 0.8], COUNTER),
            brick(247.0, 20.2, 0.74, [0.24, 0.2, 0.24], 0x3f6fa8).airy(),
            brick(247.4, 20.0, 0.74, [0.09, 0.09, 0.09], PALE).airy(),
            brick(246.6, 20.3, 0.74, [0.09, 0.09, 0.09], PALE).airy(),
            brick(245.4, 20.2, 0.0, [0.45, 0.45, 0.45], WOOD),
            brick(245.2, 20.2, 0.45, [0.06, 0.5, 0.45], WOOD).airy(),
            brick(248.6, 20.2, 0.0, [0.45, 0.45, 0.45], 0xa84a3a),
            brick(248.8, 20.2, 0.45, [0.06, 0.5, 0.45], 0xa84a3a).airy(),
            brick(250.2, 20.4, 0.0, [0.45, 0.45, 0.45], PALE),
        ],
        folk: &[
            extra(
                "Tobin",
                7683,
                (0x6b6f78, 0x3a3d42),
                [246.6, 18.6],
                SOUTH,
                Stand,
                &["Sugar? I've lost the spoon. Really lost it, this time.", "He still asks for my name. Then he pours."],
            ),
            extra(
                "Mrs Ambery",
                7604,
                (0x5f7f6a, 0x3f4048),
                [248.8, 18.7],
                SOUTH,
                Eats,
                &["I came for my hat, in spring. I've found it since. I haven't told them."],
            ),
        ],
    },
    Scene {
        id: "the-finder",
        when: After("the-man-who-loses-things/finder"),
        at: [-434.0, 18.6],
        bricks: &[
            brick(-436.0, 19.4, 0.0, [0.9, 0.6, 0.6], COUNTER),
            brick(-436.2, 19.4, 0.6, [0.3, 0.2, 0.3], 0xa84a3a).airy(),
            brick(-435.8, 19.4, 0.6, [0.1, 0.5, 0.1], UMBRELLA).airy(),
            brick(-437.2, 19.4, 0.0, [0.16, 1.1, 0.4], BRASS).airy(),
        ],
        folk: &[Extra {
            name: "Tobin",
            seed: 7683,
            looks: Looks { top: COUNTER, legs: 0x33363b, hat: Some(0xc0503a), hair: None },
            at: [-434.4, 18.4],
            yaw: NORTH,
            does: Stand,
            says: &[
                "Is this your hat? No? Pity. It would suit you.",
                "Two gloves this morning. Both right hands! I ran all the way to Osric.",
                "I used to look at my feet on the bus. You'd be surprised what's down there.",
            ],
        }],
    },
    Scene {
        id: "ticking-suitcase",
        when: During("left-luggage", 0, 1),
        at: [235.5, 18.2],
        bricks: &[
            brick(235.5, 18.4, 0.0, [0.7, 0.12, 0.5], 0xb86a7a).airy(),
            brick(235.5, 18.4, 0.12, [0.6, 0.42, 0.2], 0x7a5230).airy(),
            brick(235.5, 18.4, 0.54, [0.18, 0.05, 0.05], DARK).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "clock-stall",
        when: After("left-luggage"),
        at: [17.0, 560.0],
        bricks: &[
            brick(18.2, 558.0, 0.0, [0.6, 0.9, 1.8], WOOD),
            brick(18.2, 557.4, 0.9, [0.16, 0.26, 0.26], BRASS).airy(),
            brick(18.2, 557.8, 0.9, [0.16, 0.22, 0.22], 0xa84a3a).airy(),
            brick(18.2, 558.2, 0.9, [0.16, 0.3, 0.3], PALE).airy(),
            brick(18.2, 558.6, 0.9, [0.16, 0.2, 0.2], COUNTER).airy(),
        ],
        folk: &[extra(
            "Ansgar",
            7703,
            (0x8a6f4a, 0x3f3a36),
            [17.0, 560.0],
            WEST,
            Stand,
            &[
                "What time is it? Pick one. They're all mended, they only disagree.",
                "I've tied a string round my finger, so that I won't forget the suitcase. What's the string for?",
            ],
        )],
    },
];
