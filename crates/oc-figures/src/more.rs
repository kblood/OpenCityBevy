//! What only some people wear or have: masks, frames, other shoes, beards, tattoos on the arms and trimmings. The player's
//! wardrobe uses it; everybody else has none of it but scarf and gloves in the snow. `body/more.rs` sews it.

use crate::sculpt::rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mask {
    /// A folded cloth over nose and mouth.
    Cloth,
    /// Knitted, over the whole head, with an opening for the eyes. Goes with a bald head and no hat, or hair sticks out.
    Knitted,
    /// A stiff painted face.
    Painted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Frames {
    /// Thin rims with clear glass.
    Reading,
    Round,
    /// Dark and square.
    Dark,
    /// One wide pane from temple to temple.
    Wide,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Feet {
    #[default]
    Plain,
    /// Up to the ankle.
    High,
    /// Up to the calf, over the trousers.
    Boots,
    /// A strap over a bare foot, in `Looks::shoe`.
    Sandals,
}

/// A full beard is `Looks::beard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Beard {
    Stubble,
    Moustache,
    Goatee,
    /// Goes with `Looks::beard`.
    Long,
}

/// Patterns round an arm, seen where the sleeve ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tattoo {
    Bands,
    Waves,
    Checks,
    Vine,
    /// The whole arm.
    Full,
}
/// A pattern has this many cells along the arm and round it.
pub const CELLS: (usize, usize) = (8, 5);

impl Tattoo {
    /// Whether a cell is inked: `row` from the wrist up, `side` round the arm.
    pub fn inked(self, row: usize, side: usize) -> bool {
        match self {
            Tattoo::Bands => matches!(row, 3 | 5 | 6),
            Tattoo::Waves => (row + side % 2).is_multiple_of(3),
            Tattoo::Checks => (2..6).contains(&row) && (row + side).is_multiple_of(2),
            Tattoo::Vine => [0, 1, 2, 1, 0, 4, 3, 4][row % CELLS.0] == side || (row % 3 == 1 && side == 3),
            Tattoo::Full => !(row % 4 == 3 && side.is_multiple_of(2)),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct More {
    pub mask: Option<(Mask, u32)>,
    pub frames: Option<(Frames, u32)>,
    pub feet: Feet,
    pub beard: Option<Beard>,
    /// On the left and on the right arm.
    pub tattoos: [Option<Tattoo>; 2],
    /// Rings round a closed top.
    pub stripes: Option<u32>,
    /// Skirts and dresses to below the knee.
    pub long: bool,
    /// On the outside of both thighs.
    pub pockets: bool,
    /// Bib and braces, in the legs' cloth.
    pub bib: bool,
    /// Wool round the neck, up to the chin, and one end of it down the chest.
    pub scarf: Option<u32>,
    pub gloves: Option<u32>,
}

/// Between two colours.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let (a, b) = (rgb(a), rgb(b));
    let [r, g, b] = [0, 1, 2].map(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t) as u32);
    r << 16 | g << 8 | b
}
