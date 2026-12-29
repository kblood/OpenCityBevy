//! Agatha Crewe, retired from teaching, walks a tortoise called Mr Dunstable, who is not allowed to walk alone. She is right about him.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const LETTUCE: u32 = 0x5a8f3a;

pub static AGATHA: Person = Person {
    id: "agatha",
    name: "Agatha Crewe",
    seed: 9402,
    looks: Looks { top: 0x6b4f7a, legs: 0x3c3f46, hat: None },
    about: "Retired from teaching. Walks a tortoise called Mr Dunstable, who is not allowed out alone.",
    hail: "Oh, thank goodness, a sensible face! Have you seen a tortoise? Don't answer, I know.",
    hello: [
        "Remy! Sit down. Not there, that's Mr Dunstable's bench. He's had it since nine.",
        "Good morning. You look like a boy who has been told off by a tortoise.",
        "Remy, dear. Come and tell me something sensible. I've had a morning with the council.",
    ],
    how: &[
        "Mr Dunstable has had two leaves and a sulk. I've had a letter, and I'm sulking too.",
        "The council wrote to say that I'm a hazard. I wrote back to say that the council is a hedge.",
        "My knees are the only thing in Larkhaven that move more slowly than he does.",
    ],
    after: &[
        (
            "mr-dunstable",
            "Mr Dunstable is home, with lettuce, and he is writing a letter of his own. It's mostly leaves.",
        ),
        ("council-letter/signed", "Dorrit Vane signed the form in green. Mr Dunstable is now officially a pedestrian."),
        ("council-letter/torn", "The form went in the bin on the quay. Mr Dunstable has found a new hiding place. It is the bin."),
    ],
    knows: &[
        (
            "ambrose",
            "Ambrose Tulley rents out deckchairs and has never sat in one. He says it's a matter of principle, and of the chairs.",
        ),
        (
            "dolores",
            "Dolores Finch at the motor inn lets Mr Dunstable sleep in the yard. He's been promoted to night porter.",
        ),
        (
            "emeric",
            "Emeric Stout keeps pigeons, and says a tortoise is only a pigeon that has given up on flying and on everything else.",
        ),
    ],
    quests: &[
        Quest {
            id: "mr-dunstable",
            name: "Find Mr Dunstable",
            offer: "He's gone under the hedge in front of the hospital, and he won't come out for lettuce. Find him and carry him home before the council does.",
            ends: &[("mr-dunstable", "Mr Dunstable is home, with lettuce, and a letter from the council he has chosen not to read.")],
        },
        Quest {
            id: "council-letter",
            name: "The Council's Letter",
            offer: "The council says Mr Dunstable is a hazard on the highway. I need a form signed by the harbour office, and I'd rather not go in there alone.",
            ends: &[
                ("council-letter/signed", "Dorrit signed the form in green ink. There is now a sign by the bench, with a tortoise on it."),
                ("council-letter/torn", "The form went in a bin on the quay. The tortoise it concerned climbed in after it, looking pleased."),
            ],
        },
    ],
    minds: &[("council-letter/signed", 2), ("council-letter/torn", 1)],
    favour: Favour::Bed,
    favour_lines: [
        "You may sleep in the yard, dear. Mr Dunstable will show you where.",
        "A bed until morning, and the good blanket. He has had the other one, and is not giving it back.",
    ],
    gone: "Agatha Crewe is dead. Mr Dunstable sat by the bench all that morning, and nobody could make him move.",
    day: [
        spot(2380.0, 13.0, EAST, Stand, "on the bench across from Second Tide, with Mr Dunstable at her feet"),
        spot(2392.0, 40.0, NORTH, Stand, "by the hedge in front of the hospital, watching it closely"),
        spot(2352.0, 14.0, EAST, Umbrella, "under an umbrella, by the railings of the pawn shop lane"),
        spot(2366.0, 8.0, SOUTH, Call, "on the telephone at her window, rehearsing the council"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    Scene {
        id: "lettuce",
        when: After("mr-dunstable"),
        at: [2388.0, 14.5],
        bricks: &[
            brick(2388.0, 14.5, 0.0, [0.3, 0.03, 0.3], LETTUCE).airy(),
            brick(2388.6, 14.9, 0.0, [0.25, 0.03, 0.25], LETTUCE).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "tortoise-crossing",
        when: After("council-letter/signed"),
        at: [2396.0, 14.5],
        bricks: &[brick(2396.0, 14.5, 0.0, [0.08, 1.8, 0.08], DARK), brick(2396.0, 14.5, 1.6, [0.6, 0.45, 0.04], PALE).airy()],
        folk: &[],
    },
    Scene {
        id: "bin-on-the-quay",
        when: After("council-letter/torn"),
        at: [2398.0, 14.5],
        bricks: &[brick(2398.0, 14.5, 0.0, [0.6, 0.9, 0.6], DARK)],
        folk: &[],
    },
];
