//! Ambrose Tulley rents out deckchairs on the Larkhaven front. He has never once sat in one, which he says is a matter of principle.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const STRIPE: u32 = 0xc8483a;
const CREAM: u32 = 0xe9e1cf;
const BUNTING: u32 = 0xd8a33a;
const BOARD: u32 = 0xf3efe4;

pub static AMBROSE: Person = Person {
    id: "ambrose",
    name: "Ambrose Tulley",
    seed: 9401,
    looks: Looks { top: 0xc9b48a, legs: 0x2e3440, hat: Some(0x7a1f1f) },
    about: "Rents out deckchairs on the Larkhaven front. Has never once sat in one.",
    hail: "Deckchairs! A dollar a sit. Mind the wet one, a gull has had a sit in it.",
    hello: [
        "Morning. Don't touch the blue one, it's got a gull's opinion on it.",
        "Remy! You're standing in a chair. I'm not saying you've sat in it. I'm saying it's standing in you.",
        "Remy, my friend. Come and sit. Nobody's sat in them since June.",
    ],
    how: &[
        "Twelve chairs out, nine back in. The other three are on a boat somewhere, having a lovely time.",
        "Trade is poor. The sea is a terrible advertisement for itself, and it never stops talking.",
        "My back has opinions about the chairs, and lately I've started agreeing with it.",
    ],
    after: &[
        ("twelve-deckchairs", "Twelve chairs back on the front. Thirteen, when the gull has been counted."),
        (
            "a-good-offer/refused",
            "The front isn't for sale. I told Ruddle so, and then I sat down in a chair to recover from the excitement.",
        ),
        ("a-good-offer/sold", "The stand's shut. There's a card in the window with a bucket on it. I'm very proud of the bucket."),
    ],
    knows: &[
        (
            "hattie",
            "Hattie Quince sells me a bun every morning. I give her a deckchair every Friday. We're both getting the better of it.",
        ),
        (
            "sunniva",
            "Sunniva Drake keeps the light. She's the only one who sits in my chairs, and she sits in them in the rain.",
        ),
        ("juno", "Juno Pallister swims past my stand and waves. She has never once asked for a chair."),
    ],
    quests: &[
        Quest {
            id: "twelve-deckchairs",
            name: "Twelve Deckchairs",
            offer: "Twelve of my chairs are scattered from the diner to the quay. A van, a quick hand and a count. Will you?",
            ends: &[("twelve-deckchairs", "Twelve chairs are back on the front, and the gull has been asked to leave.")],
        },
        Quest {
            id: "a-good-offer",
            name: "A Good Offer",
            offer: "A man called Ruddle wants my stand for a car park. His letter is in the bin behind the diner. Fetch it, and tell me what it says.",
            ends: &[
                ("a-good-offer/refused", "The stand stays on the front. Ruddle's car park has gone to someone with a view of the sea."),
                ("a-good-offer/sold", "The stand is sold and shut. Ambrose has bought a boat, and looks at the stand from it."),
            ],
        },
    ],
    minds: &[("a-good-offer/refused", 2), ("a-good-offer/sold", -1)],
    favour: Favour::Ride(&[
        ("Harrow Row, by the bank", [2398.0, 0.2, 14.0], EAST),
        ("The quay, by Dorrit's pier", [1956.0, 0.2, 9.0], WEST),
        ("The Gannet Diner's door", [2410.0, 0.2, 13.0], NORTH),
    ]),
    favour_lines: [
        "Where to? Anywhere with a chair on the way.",
        "Hop in. Mind the bucket. It's the only thing in the van that's ever been useful.",
    ],
    gone: "Ambrose Tulley is dead. There was a deckchair out on the front that morning, and nobody sat in it.",
    day: [
        spot(1960.0, 13.0, WEST, Stand, "on the front, by his stand of deckchairs"),
        spot(2404.0, 13.0, NORTH, Eats, "outside the Gannet Diner, with a bun he has not paid for"),
        spot(1962.0, 20.0, WEST, Call, "on the harbour steps, on the telephone to the council"),
        spot(1950.0, 6.0, SOUTH, Stand, "by his lock-up on the quay road, with the chairs stacked behind him"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    Scene {
        id: "chairs-out",
        when: After("twelve-deckchairs"),
        at: [1959.0, 11.0],
        bricks: &[
            brick(1956.0, 11.0, 0.0, [0.55, 0.9, 0.55], STRIPE).airy(),
            brick(1958.0, 11.0, 0.0, [0.55, 0.9, 0.55], CREAM).airy(),
            brick(1960.0, 11.0, 0.0, [0.55, 0.9, 0.55], STRIPE).airy(),
            brick(1962.0, 11.0, 0.0, [0.55, 0.9, 0.55], CREAM).airy(),
            brick(1964.0, 11.0, 0.0, [0.55, 0.9, 0.55], STRIPE).airy(),
            brick(1956.0, 9.0, 0.0, [0.55, 0.9, 0.55], CREAM).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "bunting",
        when: After("a-good-offer/refused"),
        at: [1959.0, 9.0],
        bricks: &[brick(1958.0, 9.0, 2.6, [4.0, 0.03, 0.05], BUNTING).airy()],
        folk: &[],
    },
    Scene {
        id: "for-sale",
        when: After("a-good-offer/sold"),
        at: [1957.0, 10.5],
        bricks: &[
            brick(1957.0, 10.5, 0.0, [0.08, 1.6, 0.08], DARK),
            brick(1957.0, 10.5, 1.1, [1.2, 0.9, 0.05], BOARD),
        ],
        folk: &[],
    },
];
