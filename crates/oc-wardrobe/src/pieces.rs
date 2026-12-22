//! Everything there is to wear, what it costs and in which colours it comes. Everyday clothes only. The names of cloth are ours;
//! there are no brands and no badges.

/// Where a piece goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Top,
    Jacket,
    Legs,
    Shoes,
    Hat,
    Glasses,
    /// Swimwear and uniforms: instead of top, jacket, legs and shoes.
    Set,
    Mask,
}
impl Place {
    pub const ALL: [Place; 8] = [Place::Top, Place::Jacket, Place::Legs, Place::Shoes, Place::Hat, Place::Glasses, Place::Set, Place::Mask];

    pub fn name(self) -> &'static str {
        match self {
            Place::Top => "Tops",
            Place::Jacket => "Jackets",
            Place::Legs => "Trousers and skirts",
            Place::Shoes => "Shoes",
            Place::Hat => "Hats",
            Place::Glasses => "Glasses",
            Place::Set => "Swimwear and work clothes",
            Place::Mask => "Masks",
        }
    }
    /// Nobody goes without top, legs and shoes.
    pub fn may_be_empty(self) -> bool {
        !matches!(self, Place::Top | Place::Legs | Place::Shoes)
    }
}

/// How a piece is sewn. **The figures** have a shape for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Sewn {
    Tee,
    Sleeveless,
    Polo,
    Shirt,
    Sweater,
    Hoodie,
    Dress,
    LongDress,
    Jacket,
    Suit,
    Vest,
    Coat,
    Swim,
    Trousers,
    Cargo,
    Bib,
    Shorts,
    Skirt,
    LongSkirt,
    Shoe,
    HighShoe,
    Boots,
    Sandals,
    Cap,
    Beanie,
    Bucket,
    Straw,
    Flat,
    Felt,
    Reading,
    Round,
    Dark,
    Wide,
    Cloth,
    Knitted,
    Painted,
}

/// One colour of a piece: the cloth, and the second colour (stripes, ties, bands, soles, or the legs of a set).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    pub name: &'static str,
    pub main: u32,
    pub second: u32,
}
const fn c(name: &'static str, main: u32, second: u32) -> Colour {
    Colour { name, main, second }
}
const fn plain(name: &'static str, main: u32) -> Colour {
    Colour { name, main, second: main }
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    /// Goes into the save.
    pub id: &'static str,
    pub name: &'static str,
    pub place: Place,
    pub sewn: Sewn,
    /// Dollars; the uniforms have none and are not for sale.
    pub price: i64,
    pub colours: &'static [Colour],
    /// 0 for every day, 1 neat, 2 for the evening.
    pub smart: u8,
    pub striped: bool,
    /// Only of a set.
    pub legs: Option<Sewn>,
}
impl Piece {
    pub fn for_sale(&self) -> bool {
        self.price > 0
    }
}

const fn piece(place: Place, id: &'static str, name: &'static str, sewn: Sewn, price: i64, colours: &'static [Colour]) -> Piece {
    Piece { id, name, place, sewn, price, colours, smart: 0, striped: false, legs: None }
}
const fn neat(p: Piece, smart: u8) -> Piece {
    Piece { smart, ..p }
}
const fn striped(p: Piece) -> Piece {
    Piece { striped: true, ..p }
}
const fn set(id: &'static str, name: &'static str, tops: Sewn, legs: Sewn, price: i64, colours: &'static [Colour]) -> Piece {
    Piece { legs: Some(legs), ..piece(Place::Set, id, name, tops, price, colours) }
}

const BASICS: &[Colour] = &[
    plain("slate", 0x2f4b57),
    plain("white", 0xe9e2cf),
    plain("black", 0x2c323c),
    plain("red", 0xb8453a),
    plain("green", 0x6f9a4a),
    plain("sky", 0x7fa8c4),
    plain("mustard", 0xe2c04c),
    plain("rose", 0xb06a93),
];
const SHIRTS: &[Colour] =
    &[plain("light blue", 0xc7d8e6), plain("cream", 0xf0ead8), plain("mint", 0xcfe0cb), plain("brick", 0x9a4a3a), plain("navy", 0x2c3e5a)];
const STRIPES: &[Colour] = &[
    c("white and blue", 0xe9e2cf, 0x3c5a99),
    c("white and red", 0xe9e2cf, 0xb8453a),
    c("navy and white", 0x2c3e5a, 0xe9e2cf),
    c("green and cream", 0x2f7f6b, 0xf0ead8),
];
const WARM: &[Colour] = &[
    plain("grey", 0x7c8590),
    plain("navy", 0x2c3e5a),
    plain("oatmeal", 0xd8c9a8),
    plain("wine", 0x7a2f38),
    plain("pine", 0x2f5d4a),
    plain("black", 0x26282e),
];
const DRESSES: &[Colour] = &[
    c("teal", 0x2f7f6b, 0xe9e2cf),
    c("red", 0xb8453a, 0x2c323c),
    c("yellow", 0xe2c04c, 0x8a5a3c),
    c("violet", 0x6a4f9a, 0xc9ccd0),
    c("black", 0x2c323c, 0x7c8590),
];
const JACKETS: &[Colour] = &[
    c("amber", 0xd98a2b, 0xe9e2cf),
    c("blue", 0x3c5a99, 0xe9e2cf),
    c("olive", 0x55614a, 0x55614a),
    c("black", 0x2c323c, 0x2c323c),
    c("red", 0x9a3550, 0xe9e2cf),
];
const SUITS: &[Colour] = &[
    c("charcoal", 0x2c323c, 0x9a3550),
    c("navy", 0x33405a, 0xc7a24a),
    c("brown", 0x4a3a2c, 0x2f7f6b),
    c("cream", 0xc9b78f, 0x5b4c3c),
    c("light grey", 0x9aa0a8, 0x33405a),
];
const COATS: &[Colour] =
    &[plain("camel", 0x8a6f4c), plain("grey", 0x46505c), plain("wine", 0x7a3b3b), plain("moss", 0x55614a), plain("sand", 0xc2b08c)];
const DENIM: &[Colour] =
    &[plain("blue", 0x35496b), plain("light", 0x5e7694), plain("dark", 0x26334b), plain("black", 0x2a2b30), plain("grey", 0x7c8590)];
const CHINOS: &[Colour] =
    &[plain("sand", 0xb09a70), plain("brown", 0x5b4c3c), plain("navy", 0x2c3e5a), plain("olive", 0x5a5f52), plain("stone", 0xc9c2b0)];
const WORK: &[Colour] = &[plain("charcoal", 0x30343a), plain("khaki", 0x7a6a50), plain("green", 0x3f5a40), plain("blue", 0x33405a)];
const SHOES: &[Colour] = &[
    c("black", 0x2a2b30, 0xd8d4c8),
    c("white", 0xe4e1d8, 0xf2efe6),
    c("red", 0xa8433a, 0xe9e2cf),
    c("blue", 0x3c5a99, 0xe9e2cf),
    c("orange", 0xe2653a, 0xf2efe6),
];
const LEATHER: &[Colour] = &[c("black", 0x1c1c20, 0x1c1c20), c("brown", 0x5a3b28, 0x2a1d16), c("tan", 0x9a6a3c, 0x2a1d16)];
const HATS: &[Colour] = &[
    c("navy", 0x1f2a3c, 0xe9e2cf),
    c("red", 0xb8453a, 0x2c323c),
    c("green", 0x4f8a57, 0x2c323c),
    c("grey", 0x7c8590, 0x2c323c),
    c("cream", 0xe9e2cf, 0x9a3550),
    c("black", 0x26282e, 0x7c8590),
];
const FELTS: &[Colour] =
    &[c("brown", 0x5a4632, 0x2c323c), c("grey", 0x6a6e76, 0x26282e), c("black", 0x2a2b30, 0x7a2f38), c("sand", 0xb09a70, 0x5a3b28)];
const RIMS: &[Colour] = &[plain("black", 0x1c1c20), plain("brown", 0x5a3520), plain("red", 0x9a3030), plain("gold", 0xb08a3c)];
const LENSES: &[Colour] = &[plain("black", 0x1c1c20), plain("brown", 0x4a2e20), plain("blue", 0x2f5a8a), plain("green", 0x2f7f6b)];
const CLOTHS: &[Colour] = &[plain("wine", 0x9a3550), plain("black", 0x26282e), plain("blue", 0x3c5a99), plain("grey", 0x7c8590)];

use Place as P;
use Sewn as S;

/// The first colours of `tee`, `zip`, `jeans` and `trainers` are what the game begins in.
pub static PIECES: [Piece; 65] = [
    piece(P::Top, "tee", "Plain tee", S::Tee, 12, BASICS),
    striped(piece(P::Top, "stripe-tee", "Striped tee", S::Tee, 15, STRIPES)),
    piece(P::Top, "vest-top", "Sleeveless top", S::Sleeveless, 10, BASICS),
    neat(piece(P::Top, "polo", "Polo shirt", S::Polo, 18, BASICS), 1),
    neat(piece(P::Top, "shirt", "Button shirt", S::Shirt, 24, SHIRTS), 1),
    piece(P::Top, "work-shirt", "Work shirt", S::Shirt, 20, WORK),
    neat(piece(P::Top, "white-shirt", "Pressed white shirt", S::Shirt, 32, &[plain("white", 0xf2efe6)]), 1),
    neat(piece(P::Top, "sweater", "Knitted sweater", S::Sweater, 34, WARM), 1),
    striped(piece(P::Top, "jersey", "Quayside jersey", S::Sweater, 30, STRIPES)),
    piece(P::Top, "fleece", "Fleece", S::Sweater, 26, BASICS),
    piece(P::Top, "hoodie", "Hoodie", S::Hoodie, 28, WARM),
    neat(piece(P::Top, "dress", "Summer dress", S::Dress, 36, DRESSES), 1),
    neat(piece(P::Top, "long-dress", "Long dress", S::LongDress, 58, DRESSES), 2),
    piece(P::Jacket, "zip", "Zip jacket", S::Jacket, 45, JACKETS),
    piece(P::Jacket, "track-top", "Track top", S::Jacket, 32, STRIPES),
    piece(P::Jacket, "denim-jacket", "Denim jacket", S::Jacket, 50, DENIM),
    piece(P::Jacket, "road-jacket", "Road jacket", S::Jacket, 95, LEATHER),
    piece(P::Jacket, "padded-vest", "Padded vest", S::Vest, 40, WARM),
    piece(P::Jacket, "team-jacket", "Team jacket", S::Jacket, 55, HATS),
    neat(piece(P::Jacket, "blazer", "Blazer", S::Suit, 80, SUITS), 2),
    neat(piece(P::Jacket, "suit-jacket", "Suit jacket", S::Suit, 110, SUITS), 2),
    neat(
        piece(P::Jacket, "evening", "Evening jacket", S::Suit, 160, &[c("black", 0x1f2026, 0xe9e2cf), c("midnight", 0x232c44, 0x1c1c20)]),
        2,
    ),
    neat(piece(P::Jacket, "coat", "Long coat", S::Coat, 85, COATS), 1),
    piece(P::Jacket, "raincoat", "Raincoat", S::Coat, 38, &[plain("yellow", 0xe2b83c), plain("green", 0x2f5d4a), plain("navy", 0x2c3e5a)]),
    piece(P::Jacket, "parka", "Parka", S::Coat, 70, WORK),
    piece(P::Legs, "jeans", "Jeans", S::Trousers, 25, DENIM),
    piece(P::Legs, "work-trousers", "Work trousers", S::Trousers, 28, WORK),
    neat(piece(P::Legs, "chinos", "Chinos", S::Trousers, 30, CHINOS), 1),
    neat(piece(P::Legs, "suit-trousers", "Suit trousers", S::Trousers, 48, SUITS), 2),
    piece(P::Legs, "cargo", "Cargo trousers", S::Cargo, 34, WORK),
    piece(P::Legs, "track-pants", "Track pants", S::Trousers, 22, WARM),
    piece(P::Legs, "dungarees", "Dungarees", S::Bib, 42, DENIM),
    piece(P::Legs, "shorts", "Knee shorts", S::Shorts, 18, CHINOS),
    neat(piece(P::Legs, "skirt", "Skirt", S::Skirt, 24, DRESSES), 1),
    neat(piece(P::Legs, "long-skirt", "Long skirt", S::LongSkirt, 32, DRESSES), 2),
    piece(P::Shoes, "trainers", "Trainers", S::Shoe, 30, SHOES),
    piece(P::Shoes, "runners", "Running shoes", S::Shoe, 45, SHOES),
    piece(P::Shoes, "canvas", "Canvas high-tops", S::HighShoe, 35, SHOES),
    piece(P::Shoes, "work-boots", "Work boots", S::Boots, 60, LEATHER),
    neat(piece(P::Shoes, "loafers", "Polished shoes", S::Shoe, 55, LEATHER), 2),
    neat(piece(P::Shoes, "deck-shoes", "Deck shoes", S::Shoe, 40, &[c("tan", 0x9a6a3c, 0xe9e2cf), c("navy", 0x2c3e5a, 0xe9e2cf)]), 1),
    piece(P::Shoes, "sandals", "Sandals", S::Sandals, 16, LEATHER),
    piece(
        P::Shoes,
        "rain-boots",
        "Rain boots",
        S::Boots,
        22,
        &[plain("green", 0x2f5d4a), plain("yellow", 0xe2b83c), plain("red", 0xb8453a)],
    ),
    piece(P::Hat, "cap", "Cap", S::Cap, 12, HATS),
    piece(P::Hat, "beanie", "Beanie", S::Beanie, 10, HATS),
    piece(P::Hat, "bucket", "Bucket hat", S::Bucket, 14, HATS),
    piece(P::Hat, "straw", "Straw hat", S::Straw, 16, &[c("straw", 0xd9c48f, 0x5a3b28), c("white", 0xe9e2cf, 0x3c5a99)]),
    neat(piece(P::Hat, "flat-cap", "Flat cap", S::Flat, 22, FELTS), 1),
    neat(piece(P::Hat, "felt", "Felt hat", S::Felt, 38, FELTS), 2),
    piece(P::Glasses, "reading", "Reading glasses", S::Reading, 20, RIMS),
    piece(P::Glasses, "round", "Round glasses", S::Round, 24, RIMS),
    piece(P::Glasses, "dark", "Sunglasses", S::Dark, 25, LENSES),
    piece(P::Glasses, "visor", "Cycling glasses", S::Wide, 35, LENSES),
    striped(set(
        "swim-shorts",
        "Long swim shorts and top",
        S::Swim,
        S::Shorts,
        26,
        &[c("blue", 0x3f86a8, 0x33405a), c("red", 0xb8453a, 0x2c323c), c("green", 0x2f7f6b, 0xe2c04c)],
    )),
    set(
        "swim-suit",
        "Full swimsuit",
        S::Swim,
        S::Trousers,
        34,
        &[c("black", 0x26282e, 0x26282e), c("navy", 0x2c3e5a, 0x2c3e5a), c("teal", 0x2f7f6b, 0x26282e)],
    ),
    set(
        "swim-knee",
        "Knee-length swimsuit",
        S::Swim,
        S::Shorts,
        30,
        &[c("navy", 0x2c3e5a, 0x2c3e5a), c("red", 0xb8453a, 0xb8453a), c("violet", 0x6a4f9a, 0x26282e)],
    ),
    set(
        "swim-dress",
        "Swim dress",
        S::Swim,
        S::Skirt,
        32,
        &[c("teal", 0x2f7f6b, 0x2f7f6b), c("black", 0x2c323c, 0x2c323c), c("rose", 0xb06a93, 0x6a4f9a)],
    ),
    piece(P::Mask, "scarf", "Folded scarf", S::Cloth, 8, CLOTHS),
    piece(P::Mask, "ski-mask", "Knitted hood", S::Knitted, 12, CLOTHS),
    piece(
        P::Mask,
        "carnival",
        "Carnival face",
        S::Painted,
        20,
        &[plain("white", 0xe9e2cf), plain("gold", 0xd0a84c), plain("sky", 0x9fc0d4)],
    ),
    // Not for sale: from missions, or from a van.
    set("stewards", "Stewards' uniform", S::Shirt, S::Trousers, 0, &[c("white and green", 0xe8e8e2, 0x2f4a38)]),
    set("field", "Field coat without badges", S::Coat, S::Cargo, 0, &[c("dry grass", 0x8a855c, 0x6b7350)]),
    set("overalls", "Cleaner's overalls", S::Shirt, S::Bib, 0, &[c("pale blue", 0x8fa8b8, 0x4a6a80)]),
    set("loft", "Pigeon keeper's coat", S::Coat, S::Trousers, 0, &[c("moss and corn", 0x5a6247, 0x4a4238)]),
    neat(
        set(
            "deck-hand",
            "Deck hand's whites",
            S::Polo,
            S::Trousers,
            65,
            &[c("white and navy", 0xf0ead8, 0x2c3e5a), c("all white", 0xf0ead8, 0xe4e1d8)],
        ),
        1,
    ),
];

pub fn find(id: &str) -> Option<usize> {
    PIECES.iter().position(|p| p.id == id)
}

/// The cap that belongs to a uniform.
pub fn cap_of(id: &str) -> Option<(Sewn, u32, u32)> {
    match id {
        "stewards" => Some((Sewn::Cap, 0x4f8a57, 0x3f6e46)),
        "field" => Some((Sewn::Flat, 0x6b7350, 0x3a3f2c)),
        "overalls" => Some((Sewn::Cap, 0x4a6a80, 0x4a6a80)),
        _ => None,
    }
}
