//! Emeric Stout keeps pigeons in Midrise. He talks about them all day, and that's how one finds out about him.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const MOSS: u32 = 0x5a6247;
const CORN: u32 = 0xd8b050;
const SLATE: u32 = 0x8a96a8;
const HEDGE: u32 = 0x3f6a3a;
const BERRY: u32 = 0x5a2f6a;

pub static EMERIC: Person = Person {
    id: "emeric",
    name: "Emeric Stout",
    seed: 8145,
    looks: Looks { top: MOSS, legs: 0x4a4238, hat: None, hair: None },
    about: "Keeps pigeons in Midrise. They've had prizes.",
    hail: "Don't move! There's one behind you. ... Too late. You've met the Duchess.",
    hello: [
        "Ah, Remy. She's asked after you. In her way. On the windowsill.",
        "Hello. Put out your arm. No? Some people like it.",
        "You smell of bread. That's a compliment, up here.",
    ],
    how: &[
        "Thirty-one went out, thirty-two came back. I don't ask.",
        "The Baron has fallen out with the Duchess. They sit on the same pole with their backs to each other. It's like opera.",
        "I'm well. My knee says rain. The birds say that my knee is a fool.",
    ],
    after: &[
        ("return-to-sender", "Linus comes on Tuesdays as well now. He's bringing a girl next week. I've told the birds to behave."),
        ("the-hedge-treaty/bench", "She brings coffee, I bring the bird. We don't say much. Yesterday we didn't say much until ten."),
        ("the-hedge-treaty/fence", "She knocked at one minute past nine. She'd run out of fire, she said."),
    ],
    knows: &[
        ("pell", "Pell Marchetti prints my notices when one of the old birds goes. He never laughs. He asks me what it liked."),
        (
            "barnaby",
            "If you're by the quay, greet Barnaby Skoll. He lets my young ones rest on his railing. He says they've better manners than gulls.",
        ),
        ("osric", "I lost a pigeon on the number ten once. Osric Fennimore had it on a shelf. With a label. It looked very content."),
    ],
    quests: &[
        Quest {
            id: "return-to-sender",
            name: "Return to Sender",
            offer: "I've a bet on. Pigeon against moped, from the quay to here. I've got the pigeon. What I'm missing is somebody who minds losing.",
            ends: &[("return-to-sender", "The post won by half a loaf, and Linus comes to supper.")],
        },
        Quest {
            id: "the-hedge-treaty",
            name: "The Hedge Treaty",
            offer: "There's a war on between me and next door. It's about a bedsheet. You're not from this street, so they'd believe you. Do you know anything about purple?",
            ends: &[
                ("the-hedge-treaty/bench", "Two neighbours share a bench, and two hundred starlings a hedge."),
                ("the-hedge-treaty/fence", "Two neighbours have a fence, and a door in it that's never shut."),
            ],
        },
    ],
    minds: &[("the-hedge-treaty/bench", 2), ("the-hedge-treaty/fence", 1)],
    favour: Favour::Clothes("loft"),
    favour_lines: ["The coat fits.", "It suits you. If something coos in the pocket, bring it back on Thursday."],
    gone: "Emeric Stout is dead. The pigeons went round over Midrise until it was dark. Then Linus opened the loft.",
    day: [
        spot(-307.0, 310.0, EAST, Stand, "on the pavement in Midrise, before his house"),
        spot(-280.0, 300.0, NORTH, Eats, "in the yard in Midrise, with bread"),
        spot(-320.0, 330.0, SOUTH, Stand, "by the pigeon loft in Midrise"),
        spot(-300.0, 340.0, SOUTH, Call, "behind the houses in Midrise, calling somebody in"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    Scene {
        id: "half-a-loaf",
        when: During("return-to-sender", 5, 5),
        at: [-250.0, 325.5],
        bricks: &[
            brick(-250.0, 325.5, 0.0, [0.5, 0.2, 0.34], 0xb07a3a).airy(),
            brick(-250.0, 325.5, 0.2, [0.3, 0.05, 0.22], 0xf0dfb0).airy(),
            // The Duchess.
            brick(-250.0, 325.5, 0.24, [0.14, 0.16, 0.3], SLATE).airy(),
            brick(-250.0, 325.38, 0.38, [0.09, 0.12, 0.1], 0x4f7a6a).airy(),
            brick(-250.0, 325.3, 0.42, [0.03, 0.03, 0.06], CORN).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "stained-washing",
        when: During("the-hedge-treaty", 0, 6),
        at: [-270.0, 344.0],
        bricks: &[
            brick(-272.5, 344.0, 0.0, [0.1, 2.2, 0.1], WOOD),
            brick(-267.5, 344.0, 0.0, [0.1, 2.2, 0.1], WOOD),
            brick(-270.0, 344.0, 2.1, [5.0, 0.03, 0.03], PALE).airy(),
            brick(-271.2, 344.0, 0.6, [1.9, 1.5, 0.04], 0xf2efe6).airy(),
            brick(-268.9, 344.0, 0.6, [1.9, 1.5, 0.04], 0xf2efe6).airy(),
            brick(-271.5, 343.97, 1.5, [0.16, 0.2, 0.04], BERRY).airy(),
            brick(-270.8, 343.97, 1.1, [0.12, 0.16, 0.04], BERRY).airy(),
            brick(-269.2, 343.97, 1.7, [0.14, 0.14, 0.04], BERRY).airy(),
            brick(-268.5, 343.97, 1.2, [0.2, 0.24, 0.04], BERRY).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "purple-and-stumps",
        when: During("the-hedge-treaty", 2, 5),
        at: [-300.0, 316.0],
        bricks: &[
            brick(-350.0, 332.4, 0.0, [1.6, 1.8, 1.6], HEDGE).airy(),
            brick(-350.3, 331.55, 0.9, [0.9, 0.5, 0.1], BERRY).airy(),
            brick(-350.0, 330.6, 0.0, [1.8, 0.03, 1.2], BERRY).airy(),
            brick(-242.0, 298.4, 0.0, [0.24, 0.2, 0.24], WOOD).airy(),
            brick(-240.8, 298.4, 0.0, [0.2, 0.16, 0.2], WOOD).airy(),
            brick(-239.6, 298.4, 0.0, [0.26, 0.2, 0.26], WOOD).airy(),
            brick(-238.4, 298.4, 0.0, [0.2, 0.18, 0.2], WOOD).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "bench-between",
        when: After("the-hedge-treaty/bench"),
        at: [-272.0, 340.0],
        bricks: &[
            brick(-272.0, 342.4, 0.0, [2.4, 0.46, 0.5], WOOD),
            brick(-272.0, 342.7, 0.46, [2.4, 0.5, 0.08], WOOD),
            brick(-274.0, 343.8, 0.0, [1.4, 0.9, 0.7], HEDGE),
            brick(-272.4, 343.8, 0.0, [1.4, 0.8, 0.7], 0x4a7a42),
            brick(-270.8, 343.8, 0.0, [1.4, 0.95, 0.7], HEDGE),
            brick(-272.4, 343.8, 0.8, [0.2, 0.16, 0.26], DARK).airy(),
            brick(-270.6, 343.8, 0.95, [0.2, 0.16, 0.26], DARK).airy(),
        ],
        folk: &[extra(
            "Mrs Olander",
            8161,
            (0x7a8aa8, 0x3f3a46),
            [-271.4, 340.6],
            NORTH,
            Stand,
            &[
                "He's just gone to feed them. He'll be back at four. Not that I look.",
                "The starlings have moved in. They're dreadful. I've named some of them.",
                "I've written to the city again. One page. I took back \"menace\".",
            ],
        )],
    },
    Scene {
        id: "fence-between",
        when: After("the-hedge-treaty/fence"),
        at: [-272.0, 340.0],
        bricks: &[
            brick(-275.2, 342.6, 0.0, [3.0, 2.0, 0.1], 0x7a9a8a),
            brick(-269.6, 342.6, 0.0, [3.6, 2.0, 0.1], 0x7a9a8a),
            // The door. It's open.
            brick(-273.6, 341.9, 0.0, [0.08, 1.9, 1.2], CORN),
            brick(-273.5, 341.4, 0.95, [0.1, 0.08, 0.08], DARK).airy(),
            brick(-267.4, 341.6, 0.0, [0.4, 0.35, 0.4], 0x7a9a8a),
        ],
        folk: &[extra(
            "Mrs Olander",
            8161,
            (0x7a8aa8, 0x3f3a46),
            [-271.0, 340.6],
            NORTH,
            Stand,
            &[
                "It's a very good fence. We're both extremely pleased with it. Mind the door.",
                "It has to stand open. For the draught. The draught is good for the paint.",
            ],
        )],
    },
];
