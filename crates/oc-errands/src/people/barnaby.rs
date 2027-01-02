//! Barnaby Skoll steered the ferry until they built a road. He is not bored: he is on standby.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const FERRY: u32 = 0x2e5d73;
const ROPE: u32 = 0xc9b27a;

pub static BARNABY: Person = Person {
    id: "barnaby",
    name: "Barnaby Skoll",
    seed: 7223,
    looks: Looks { top: 0x2b3f5c, legs: 0x3a3a3e, hat: Some(0x24304a), hair: None },
    about: "Took the old ferry out for forty years. The new one has no whistle.",
    hail: "Mind the rope. No, the other one. That one there bites.",
    hello: [
        "I've thrown better people than you off a ferry. Politely.",
        "Afternoon. Wind's going round. You'd feel it, if you stood still for once.",
        "Ah, it's you. Stand here a bit. It's a good place. I've tried them all.",
    ],
    how: &[
        "Forty years, there and back, there and back. People ask whether I ever got anywhere. Twice a day.",
        "The road round the bay takes nine minutes. The ferry took eleven. For two minutes they closed my whole life.",
        "Can't complain. I've tried. The office is only open on Thursdays.",
    ],
    after: &[
        ("loose-ends", "Not one boat came loose this week. I had to eat breakfast sitting down."),
        ("the-bell", "Hear that? Soup. The boy rings it a bit fast. He'll learn. There's a sea in it."),
        ("what-the-nephew-owes/work", "Look at those benches. He's done the undersides, too. Who does the undersides? A Skoll does."),
        (
            "what-the-nephew-owes/report",
            "He wrote. He's in charge of a buoy. He asks what I eat. I've told him: eggs. ... You decided right. I think.",
        ),
    ],
    knows: &[
        ("juno", "Juno Pallister, down on the beach. Teaches bankers to float. I'd have paid money to watch, and it's free."),
        ("amadou", "There's a man out in the reeds who counts frogs. Amadou Reeve. Waves back, which is more than the frogs do."),
        ("osric", "Lost something? Osric Fennimore has it, at the bus stops. I lost a ferry. He's looking into it."),
    ],
    quests: &[
        Quest {
            id: "loose-ends",
            name: "Loose Ends",
            offer: "Every night somebody cuts a boat loose, and every morning I fetch it back. I'd like to know who it is. I don't want a policeman. I want a pair of eyes.",
            ends: &[("loose-ends", "It was his nephew Rollo, who wanted him to be needed. Barnaby knew.")],
        },
        Quest {
            id: "the-bell",
            name: "The Bell",
            offer: "The old ferry lies out there with her bell. It's not deep. It's only deep for me. Would you go down and see whether she still has it?",
            ends: &[("the-bell", "You brought up the ferry's bell. It rings for soup now.")],
        },
        Quest {
            id: "what-the-nephew-owes",
            name: "What the Nephew Owes",
            offer: "Rollo borrowed money to pay for those boats. From the kind of people who come and collect it. I'm slow, and they aren't. Would you stand next to him?",
            ends: &[
                ("what-the-nephew-owes/work", "Rollo works off his debt in paint and wood. The quay has new benches."),
                ("what-the-nephew-owes/report", "Rollo signed the harbour office's form, and is two months up the coast."),
            ],
        },
    ],
    minds: &[("what-the-nephew-owes/work", 2), ("what-the-nephew-owes/report", -1)],
    favour: Favour::Lend("harbour_rib", FERRY, [655.4, 55.0], 0.0),
    favour_lines: [
        "Can I take the Patience?",
        "She's at the end of the north pontoon. She pulls to the left. Give her a minute and she'll forgive you.",
    ],
    gone: "They rang the bell for Barnaby. Twice. Once for \"we're off\".",
    day: [
        spot(605.0, 75.0, EAST, Stand, "on the quay, by the north pontoon"),
        spot(605.0, 30.0, EAST, Eats, "at the north end of the quay"),
        spot(606.5, 150.0, EAST, Stand, "on the quay, by the benches"),
        spot(560.0, 120.0, SOUTH, Stand, "in front of his window, behind the quay"),
    ],
    moved: None,
};

/// A bench along the quay, painted like the ferry.
const fn bench(z: f32) -> [Brick; 4] {
    [
        brick(609.0, z, 0.38, [0.5, 0.07, 1.9], FERRY),
        brick(608.75, z, 0.6, [0.06, 0.42, 1.9], FERRY),
        brick(609.0, z - 0.75, 0.0, [0.42, 0.38, 0.08], DARK),
        brick(609.0, z + 0.75, 0.0, [0.42, 0.38, 0.08], DARK),
    ]
}
static FIRST: [Brick; 4] = bench(268.0);
static SECOND: [Brick; 4] = bench(284.0);
static THIRD: [Brick; 4] = bench(300.0);

pub static SCENES: &[Scene] = &[
    // The end of the rope on the pontoon, with a bow in it.
    Scene {
        id: "cut-rope",
        when: During("loose-ends", 0, 2),
        at: [626.0, 55.0],
        bricks: &[
            brick(626.0, 55.8, 0.0, [0.16, 0.3, 0.16], DARK).airy(),
            brick(626.0, 55.6, 0.3, [0.24, 0.08, 0.24], ROPE).airy(),
            brick(625.8, 55.5, 0.36, [0.22, 0.05, 0.08], ROPE).airy().turned(0.6),
            brick(626.2, 55.5, 0.36, [0.22, 0.05, 0.08], ROPE).airy().turned(-0.6),
        ],
        folk: &[],
    },
    // The old ferry on the bed of the bay, her bow to the south, sunk in to the waterline. The divers' way leads along her side.
    Scene {
        id: "old-ferry",
        when: During("the-bell", 2, 5),
        at: [808.0, 108.0],
        bricks: &[
            brick(809.5, 98.0, -8.4, [4.0, 1.8, 9.0], FERRY).airy(),
            brick(809.5, 107.0, -8.4, [4.0, 1.8, 9.0], FERRY).airy(),
            brick(809.5, 116.0, -8.4, [4.0, 1.8, 9.0], FERRY).airy(),
            brick(809.5, 120.5, -8.4, [2.82, 1.78, 2.82], FERRY).airy().turned(std::f32::consts::FRAC_PI_4),
            // The wheelhouse: the timetable on its door, a window beside it, the funnel behind.
            brick(809.4, 96.0, -6.6, [3.4, 2.3, 3.6], PALE).airy(),
            brick(809.4, 96.0, -4.3, [3.8, 0.15, 4.0], DARK).airy(),
            brick(807.68, 96.0, -6.6, [0.08, 1.95, 0.9], WOOD).airy(),
            brick(807.62, 96.0, -5.6, [0.05, 0.6, 0.45], PALE).airy(),
            brick(807.68, 97.2, -5.6, [0.06, 0.7, 0.8], DARK).airy(),
            brick(809.5, 99.6, -6.6, [1.1, 2.2, 1.1], ROPE).airy(),
            // A rail, and what the bell hangs from.
            brick(807.6, 107.0, -5.7, [0.08, 0.08, 9.0], STEEL).airy(),
            brick(807.6, 102.6, -6.6, [0.08, 0.9, 0.08], STEEL).airy(),
            brick(807.6, 111.4, -6.6, [0.08, 0.9, 0.08], STEEL).airy(),
            brick(808.6, 121.0, -6.6, [0.16, 1.9, 0.16], WOOD).airy(),
            brick(807.7, 121.0, -4.7, [2.0, 0.14, 0.16], WOOD).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "ferry-bell",
        when: During("the-bell", 2, 4),
        at: [806.9, 121.0],
        bricks: &[
            brick(806.9, 121.0, -5.22, [0.42, 0.52, 0.42], 0x5f8f74).airy(),
            brick(806.9, 121.0, -5.34, [0.56, 0.12, 0.56], 0x5f8f74).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "the-bell",
        when: After("the-bell"),
        at: [560.0, 117.5],
        bricks: &[
            brick(561.6, 118.5, 0.0, [0.12, 2.3, 0.12], WOOD),
            brick(562.8, 118.5, 0.0, [0.12, 2.3, 0.12], WOOD),
            brick(562.2, 118.5, 2.3, [1.5, 0.12, 0.16], WOOD).airy(),
            brick(562.2, 118.5, 1.78, [0.42, 0.42, 0.42], 0x5f8f74).airy(),
            brick(562.2, 118.5, 1.66, [0.56, 0.12, 0.56], 0x5f8f74).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "bench-north",
        when: After("what-the-nephew-owes/work"),
        at: [609.0, 268.0],
        bricks: &FIRST,
        folk: &[extra(
            "Rollo",
            7239,
            (FERRY, 0x4b4a46),
            [605.0, 271.0],
            EAST,
            Stand,
            &[
                "Mind the paint! It has been wet since Tuesday. It likes being wet.",
                "Nine benches down, thirty-one to go. I've named them all.",
                "He comes by every evening and says nothing. It's the nicest thing he does.",
            ],
        )],
    },
    Scene { id: "bench-middle", when: After("what-the-nephew-owes/work"), at: [609.0, 284.0], bricks: &SECOND, folk: &[] },
    Scene { id: "bench-south", when: After("what-the-nephew-owes/work"), at: [609.0, 300.0], bricks: &THIRD, folk: &[] },
    // A notice of the harbour office, and boards piled up where nobody will build a bench.
    Scene {
        id: "notice",
        when: After("what-the-nephew-owes/report"),
        at: [609.0, 284.0],
        bricks: &[
            brick(609.0, 284.0, 0.0, [0.1, 1.1, 0.1], STEEL),
            brick(609.0, 284.0, 1.1, [0.08, 0.8, 1.2], PALE),
            brick(608.94, 284.0, 1.62, [0.05, 0.14, 0.9], 0x9a3550).airy(),
            brick(608.94, 284.0, 1.3, [0.05, 0.08, 0.9], DARK).airy(),
            brick(609.0, 288.0, 0.0, [0.7, 0.3, 2.4], WOOD),
            brick(609.0, 288.1, 0.3, [0.5, 0.2, 2.2], WOOD),
        ],
        folk: &[],
    },
];
