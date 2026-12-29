//! The fifty-five tin crickets of Lantern Row: forty in Port Wren, and fifteen more across the bay in Larkhaven.
//!
//! Lantern Row was a street of forty houses. It was flattened for the tower. Odile Tansy, who mended clocks at number 40, made a
//! clockwork cricket for each house and hid them all over the city, so that somebody has to go and look. On the belly of each
//! one it says who lived there.

use glam::Vec3;
use std::f32::consts::{PI, TAU};

/// How one gets there. The tests prove each of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    /// On foot from the street.
    Foot,
    /// On foot, up the ramps to the top deck of a car park.
    Deck,
    /// Up somebody's stairs: from the foot to the head.
    Stairs { foot: Vec3, head: Vec3 },
    /// Through the gate of the airfield, on foot or by car.
    Field,
    /// Dive on one breath.
    Dive,
    /// Too deep for one breath: with the diving tank.
    Tank,
    /// Only something that flies can set down here, at this place.
    Air(Vec3),
}

#[derive(Clone, Copy, Debug)]
pub struct Cricket {
    /// Who lived there.
    pub name: &'static str,
    pub line: &'static str,
    /// What it stands on.
    pub at: Vec3,
    pub by: By,
}

const fn c(name: &'static str, line: &'static str, at: [f32; 3], by: By) -> Cricket {
    Cricket { name, line, at: Vec3::from_array(at), by }
}
const fn air(x: f32, y: f32, z: f32) -> By {
    By::Air(Vec3::new(x, y, z))
}

pub const COUNT: usize = 55;
/// The top of a slab, a car park's top deck, the two kinds of flat roof.
const S: f32 = 0.16;
const DECK: f32 = 13.36;
const LOW: f32 = 11.46;
const TOWER: f32 = 107.36;
use By::*;

/// The save keeps them by their number: add new ones at the end only.
pub const CRICKETS: [Cricket; COUNT] = [
    c("Bram Oster", "No. 1. Bram Oster swept the whole Row, and never his own step.", [-561.5, S, 39.5], Foot),
    c("Wilma Teague", "No. 2. Wilma Teague lent sugar by the cup and wrote down every cup.", [-433.5, S, 75.0], Foot),
    c("The Okonjos", "No. 3. The Okonjos had the first television. The Row had their sofa.", [-298.5, S, 178.0], Foot),
    c("Piet Harrow", "No. 4. Piet Harrow painted his door every spring. Always the same green.", [-102.0, S, 281.4], Foot),
    c("Dina Falk", "No. 5. Dina Falk sang while she hung the washing. Nobody complained but Piet.", [-553.5, S, 386.0], Foot),
    c("Old Marchetti", "No. 6. Marchetti kept pigeons. The pigeons kept Marchetti.", [-40.5, S, 491.5], Foot),
    c("Ines and Ruth", "No. 7. Ines and Ruth, two chairs in the window, one pair of glasses.", [-467.5, S, -233.0], Foot),
    c("Lionel Crabbe", "No. 8. Lionel Crabbe mended shoes and walked everywhere in slippers.", [-169.0, S, -205.5], Foot),
    c("Mrs. Adeyemi", "No. 9. Mrs. Adeyemi's pepper soup cured everything but Lionel.", [120.0, S, -422.0], Foot),
    c("The Brothers Voss", "No. 10. The brothers Voss did not speak for nine years. They shared a kitchen.", [475.5, S, -126.0], Foot),
    c("Hattie Roe", "No. 11. Hattie Roe drove the night bus and waved at her own window.", [154.0, S, -125.5], Foot),
    c("Yusuf Demir", "No. 12. Yusuf Demir grew tomatoes in the bath. He washed at No. 13.", [222.0, S, -576.5], Foot),
    c("Coral Whitlock", "No. 13. Coral Whitlock let Yusuf wash there. They married in the end.", [234.5, S, 104.2], Foot),
    c("Mr. Pennyweather", "No. 14. Mr. Pennyweather collected keys. None of them fitted.", [548.5, S, 39.5], Foot),
    c("Gerda Lund", "No. 15. Gerda Lund was afraid of the sea and lived to hear it.", [553.5, S, 286.5], Foot),
    c("The Castellanos", "No. 16. The Castellanos danced on Fridays. The ceiling below danced too.", [500.0, S, 216.5], Foot),
    c("Osric Bell", "No. 17. Osric Bell said the view from up here was wasted on cars.", [53.5, DECK, 364.5], Deck),
    c("Nell Garrity", "No. 18. Nell Garrity flew kites off the wash house. One is still up.", [85.8, DECK, 364.5], Deck),
    c("Tomas Reinholt", "No. 19. Tomas Reinholt owned a telescope and three opinions on the moon.", [98.6, DECK, 395.4], Deck),
    c("Auntie Pearl", "No. 20. Auntie Pearl was nobody's aunt. Ask anyone, they'll say she was theirs.", [187.6, DECK, 490.4], Deck),
    c("Casper Nye", "No. 21. Casper Nye sold balloons, and cried at every single one that got away.", [427.8, DECK, 490.4], Deck),
    c("Joan Abernethy", "No. 22. Joan Abernethy waited for a letter by plane. It came. It was a bill.", [-703.0, 0.0, 60.8], Field),
    c("Rolf Ekdal", "No. 23. Rolf Ekdal built a glider in the attic. Then he measured the window.", [-766.8, 0.0, -50.0], Field),
    c(
        "Nurse Imelda Quay",
        "No. 24. Nurse Quay took the stairs when the lift was full, and when it was not.",
        [88.0, 9.06, 113.5],
        Stairs { foot: Vec3::new(43.0, 0.0, 106.0), head: Vec3::new(55.0, 9.06, 104.5) },
    ),
    c("Silas Moor", "No. 25. Silas Moor caught nothing for thirty years and called it a hobby.", [640.0, -6.5, 55.0], Dive),
    c("Peg Lannigan", "No. 26. Peg Lannigan rowed to work. There was a bridge.", [640.0, -6.5, 415.0], Dive),
    c("Dov Shapiro", "No. 27. Dov Shapiro lost his ring here in June, and dived until September.", [632.0, -6.5, 235.0], Dive),
    c("Captain Eleanor Pike", "No. 28. Captain Pike never went to sea again, and never moved inland either.", [640.0, -6.5, -145.6], Dive),
    c("The Hallorans", "No. 29. The Hallorans skated on the lake each winter. Once in March.", [-190.0, -2.87, 586.0], Dive),
    c("Jonah Whitby", "No. 30. Jonah Whitby cooked on a coaster. She went down with his best pan.", [935.5, -11.615, 398.0], Dive),
    c("Amelie Strand", "No. 31. Amelie Strand jumped out of planes for a living, and took buses for fun.", [740.3, -8.004, -395.4], Dive),
    c("Ferdie Knox", "No. 32. Ferdie Knox drove well. He parked badly.", [674.95, -6.795, 653.2], Dive),
    c(
        "Mr. Tidewell",
        "No. 33. Mr. Tidewell said you could get away from the noise if you went deep enough.",
        [1126.13, -27.733, 431.64],
        Tank,
    ),
    c(
        "Zora Pell",
        "No. 34. Zora Pell cleaned the towers' windows and waved at every desk.",
        [203.5, TOWER, 319.5],
        air(206.5, TOWER, 317.0),
    ),
    c(
        "August Lindqvist",
        "No. 35. August Lindqvist signed the first petition. Then the second.",
        [506.5, TOWER, 197.5],
        air(502.0, TOWER, 191.5),
    ),
    c(
        "The Widow Sarkis",
        "No. 36. The widow Sarkis would not sell. They built around her for a year.",
        [541.0, TOWER, 445.0],
        air(545.5, TOWER, 442.0),
    ),
    c(
        "Benny Oduya",
        "No. 37. Benny Oduya chalked the goalposts. The digger parked between them.",
        [-424.0, LOW, -318.0],
        air(-432.5, LOW, -326.0),
    ),
    c(
        "Lotte Brandt",
        "No. 38. Lotte Brandt photographed every door before they came. Forty doors.",
        [-280.0, LOW, 246.0],
        air(-288.5, LOW, 237.5),
    ),
    c(
        "Emeka and Sons",
        "No. 39. Emeka and Sons moved everybody out, and would take no money for it.",
        [398.0, LOW, 286.0],
        air(389.5, LOW, 278.0),
    ),
    c(
        "Odile Tansy",
        "No. 40. Odile Tansy mended clocks. She left last, and turned off the lantern.",
        [422.0, LOW, -221.0],
        air(414.0, LOW, -228.5),
    ),
    c("Maud Tennant", "No. 41. Maud Tennant kept a flask for visitors who had lost their way to the ward.", [2176.000, S, -177.000], Foot),
    c("Cyril Abara", "No. 42. Cyril Abara mended the Tarpon Centre lifts, and always took the stairs.", [2323.000, S, 201.000], Foot),
    c("The Penhallows", "No. 43. The Penhallows ran the chip shop under Coquina. Never shut for the tide.", [2476.000, S, 318.000], Foot),
    c("Dorrie Venn", "No. 44. Dorrie Venn grew marrows in the Key Lime planters. Best on the bay.", [2608.000, S, 318.000], Foot),
    c("Hal Maddox", "No. 45. Hal Maddox kept one bay at Ledger Parking for thirty years. Never drove.", [2413.000, S, 261.000], Foot),
    c("Agnes Brill", "No. 46. Agnes Brill cut hair on Ledger High Street, and never sat in the chair.", [2362.000, S, 21.000], Foot),
    c("Tobias Lund", "No. 47. Tobias Lund painted the shop signs on Harrow Point, and spelt one wrong.", [2494.000, S, 111.000], Foot),
    c("Ruby Sayle", "No. 48. Ruby Sayle lost her door key every week and found it in the pot plant.", [2002.000, S, 18.000], Foot),
    c("Ignatius Croft", "No. 49. Ignatius Croft counted Saltmarsh windows each night. Never the same total.", [1966.000, S, 126.000], Foot),
    c("Nell and Pip", "No. 50. Nell and Pip were twins who disagreed about everything, the twins included.", [2086.000, S, 240.000], Foot),
    c("Vernon Ash", "No. 51. Vernon Ash checked the pumps at Egret Gas, for cash and for eggs.", [2101.000, S, -147.000], Foot),
    c("Frankie Oduya", "No. 52. Frankie Oduya kept the Osprey Garages ledger, the size of a door.", [2017.000, S, -108.000], Foot),
    c("Lorna Pike", "No. 53. Lorna Pike waited at the bus stop each morning and always let the first go.", [2002.000, S, 237.000], Foot),
    c("Bartholomew Stott", "No. 54. Bartholomew Stott checked the scales at Saltmarsh Market every Sunday.", [2284.000, S, -114.000], Foot),
    c("Mirela Quaye", "No. 55. Mirela Quaye taught swimming at the baths and never once got wet.", [2200.000, S, -309.000], Foot),
];

/// What so many crickets bring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reward {
    pub at: u32,
    pub pays: i64,
    pub text: &'static str,
}
pub const REWARDS: [Reward; 4] = [
    Reward { at: NEAR_FROM, pays: 1_500, text: "TEN CRICKETS · THOSE NEARBY ARE ON YOUR MAP NOW" },
    Reward { at: ALL_FROM, pays: 4_500, text: "TWENTY-FIVE CRICKETS · ALL THE OTHERS ARE ON YOUR MAP" },
    Reward { at: 40, pays: 12_000, text: "LANTERN ROW IS WOUND UP · ODILE HAS A CAR FOR YOU" },
    Reward { at: COUNT as u32, pays: 8_000, text: "THE BAY IS WOUND UP TOO · ODILE HAS A BOAT FOR YOU" },
];
/// From so many on, those within [`NEARBY`] metres are on the map, and later all of them.
pub const NEAR_FROM: u32 = 10;
pub const ALL_FROM: u32 = 25;
pub const NEARBY: f32 = 450.0;

/// What the count that was just reached brings.
pub fn reward(count: u32) -> Option<&'static Reward> {
    REWARDS.iter().find(|r| r.at == count)
}

pub fn has(found: u64, k: usize) -> bool {
    found >> k & 1 == 1
}

/// The nearest one that is still out there, and how far it is along the ground.
pub fn nearest(found: u64, from: Vec3) -> Option<(usize, f32)> {
    let gap = |k: usize| crate::flat(CRICKETS[k].at).distance(crate::flat(from));
    (0..COUNT).filter(|k| !has(found, *k)).map(|k| (k, gap(k))).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Whether the map shows it already.
pub fn on_map(found: u64, k: usize, from: Vec3) -> bool {
    let count = found.count_ones();
    !has(found, k) && (count >= ALL_FROM || count >= NEAR_FROM && crate::flat(CRICKETS[k].at).distance(crate::flat(from)) < NEARBY)
}

/// `north-east`, for something that lies `gap` away.
pub fn bearing(from: Vec3, to: Vec3) -> &'static str {
    const NAMES: [&str; 8] = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"];
    let yaw = (to.x - from.x).atan2(to.z - from.z);
    NAMES[((yaw + TAU) / (PI / 4.0)).round() as usize % 8]
}

/// What Odile says about the nearest one.
pub fn hint(found: u64, from: Vec3) -> Option<String> {
    let (k, gap) = nearest(found, from)?;
    let to = &CRICKETS[k];
    let place = match to.by {
        Foot => "down in a yard, off the street",
        Deck => "on top of a car park. Take the ramps",
        Stairs { .. } => "on the hospital's roof. There are stairs",
        Field => "at the airfield, in the grass",
        Dive => "under water. Take a deep breath",
        Tank => "so deep that you need a tank",
        Air(_) => "on a roof without stairs. You'll have to fly",
    };
    let far = ((gap / 50.0).round() * 50.0).max(50.0);
    Some(format!("{far:.0} metres {} of here, {place}.", bearing(from, to.at)))
}

// ---- Odile and her cart ---------------------------------------------------------------------------------------------------

pub const ODILE: &str = "Odile Tansy";
/// On the quay, with her back to the water, where nobody else has a place: the boardwalk ends before her, the skaters begin after her.
pub const ODILE_AT: (Vec3, f32) = (Vec3::new(609.0, 0.0, 270.0), -PI / 2.0);
pub const CART_AT: Vec3 = Vec3::new(609.2, 0.0, 272.2);
/// Width, height and length of her cart, which is solid.
pub const CART: Vec3 = Vec3::new(0.8, 0.9, 1.3);
/// Her thanks for all forty stands here.
pub const CAR: &str = "skarv_gt";
pub const CAR_PAINT: u32 = 0xb0_8d3c;
pub const CAR_AT: (Vec3, f32) = (Vec3::new(609.0, 0.0, 279.0), 0.0);

/// What she says the first time.
pub const STORY: [&str; 5] = [
    "You heard one, didn't you? Tin crickets. I make them.",
    "There was a street once. Lantern Row, forty houses. Flattened for the tower.",
    "Nobody wrote Lantern Row down. So I wind it up: one cricket for every door.",
    "They're all over town. Roofs, yards, the harbour, places only a fool would fly to.",
    "Listen for the chirp, look for the glint. Ten of them are worth something to me.",
];
