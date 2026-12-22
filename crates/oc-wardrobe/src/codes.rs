//! What others make of the player's clothes: a description, a uniform, a dress code.

use crate::{
    closet::{Shown, Style},
    pieces::{PIECES, Place, Sewn},
};

/// What a witness remembers: a colour and a number for the cut of each part. The fields are those of the police.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub top: (u32, u8),
    pub legs: (u32, u8),
    /// The hat, or else the hair.
    pub head: (u32, u8),
    pub masked: bool,
}
impl Marks {
    pub fn of(s: &Shown) -> Marks {
        let of = |c: crate::closet::Cloth| (c.main, c.sewn as u8);
        let hood = s.mask.filter(|m| m.sewn == Sewn::Knitted);
        Marks {
            top: of(s.over.unwrap_or(s.top)),
            legs: of(s.legs),
            head: hood.or(s.hat).map_or((s.hair, 100 + s.cut as u8), of),
            masked: s.mask.is_some(),
        }
    }
    /// How many of the three parts are others.
    pub fn changes(&self, old: &Marks) -> usize {
        [(self.top, old.top), (self.legs, old.legs), (self.head, old.head)].into_iter().filter(|(a, b)| a != b).count()
    }
}

/// How much of a likeness is in the top, the legs and the head, and from where on the police take somebody for the one described.
/// These are their numbers; a test of core compares the two.
const SHARES: [f32; 3] = [0.45, 0.25, 0.30];
pub const FITS: f32 = 0.5;
impl Marks {
    /// 1 for the same clothes, 0 for nothing alike, as the police count it.
    pub fn like(&self, old: &Marks) -> f32 {
        let same = |(a, b): ((u32, u8), (u32, u8))| {
            let far = [16, 8, 0].into_iter().any(|s| (a.0 >> s & 255).abs_diff(b.0 >> s & 255) > 44);
            match (far, a.1 == b.1) {
                (false, true) => 1.0,
                (false, false) => 0.6,
                (true, true) => 0.2,
                (true, false) => 0.0,
            }
        };
        let parts = [(self.top, old.top), (self.legs, old.legs), (self.head, old.head)];
        parts.into_iter().zip(SHARES).map(|(part, share)| same(part) * share).sum()
    }
}

/// The colours of a group that knows its own by them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Livery {
    pub id: &'static str,
    pub name: &'static str,
    pub top: u32,
    pub legs: u32,
    pub hat: Option<u32>,
}
/// From here on somebody is taken for one of them.
pub const PASSES: f32 = 0.7;

fn near(a: u32, b: u32) -> bool {
    [16, 8, 0].into_iter().all(|s| (a >> s & 255).abs_diff(b >> s & 255) <= 40)
}
/// Whose clothes these are at a glance, and how well they fit, 0.7 to 1. Nobody trusts a mask.
pub fn guise(s: &Shown, liveries: &[Livery]) -> Option<(Livery, f32)> {
    if s.mask.is_some() {
        return None;
    }
    let like = |l: &Livery| {
        let hat = match (l.hat, s.hat) {
            (None, None) => true,
            (Some(a), Some(b)) => near(a, b.main),
            _ => false,
        };
        let parts = [(near(l.top, s.over.unwrap_or(s.top).main), 0.5), (near(l.legs, s.legs.main), 0.3), (hat, 0.2)];
        parts.into_iter().filter(|p| p.0).map(|p| p.1).sum::<f32>()
    };
    let best = liveries.iter().map(|l| (*l, like(l))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    (best.1 >= PASSES - 0.001).then_some(best)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// An evening jacket or a long dress, and good trousers.
    Evening,
    Neat,
    /// Nothing anybody remembers.
    Plain,
}
/// What a mission likes its people to wear, and how it is said. None of it is needed to win.
pub const CODES: [(&str, Code, &str); 5] = [
    ("office-hours", Code::Plain, "Dress code: plain and dull. Nobody looks twice at grey"),
    ("open-house", Code::Neat, "Dress code: neat. A buyer wears a good shirt"),
    ("courtesy-call", Code::Neat, "Dress code: neat. The Courtesy notice bad shoes"),
    ("guest-list", Code::Neat, "Dress code: neat. The quay is full of guests"),
    ("the-regatta", Code::Evening, "Dress code: evening. A suit jacket or a long dress"),
];
/// Dollars for being dressed for the part.
pub const BONUS: i64 = 75;

pub fn code_of(mission: &str) -> Option<(Code, &'static str)> {
    CODES.iter().find(|c| c.0 == mission).map(|c| (c.1, c.2))
}
impl Code {
    pub fn met(self, style: &Style) -> bool {
        let shown = style.shown();
        if shown.mask.is_some() {
            return false;
        }
        let smart = |place| style.at(place).map(|on| PIECES[on.piece].smart);
        // A set speaks for top and legs at once, and so does a dress for the legs.
        let set = smart(Place::Set);
        let top = set.or(smart(Place::Jacket)).or(smart(Place::Top)).unwrap_or(0);
        let gown = matches!(shown.top.sewn, Sewn::Dress | Sewn::LongDress);
        let legs = if gown { smart(Place::Top) } else { set.or(smart(Place::Legs)) }.unwrap_or(0);
        match self {
            Code::Evening => top == 2 && legs >= 1,
            Code::Neat => top >= 1 && legs >= 1,
            Code::Plain => {
                let m = Marks::of(&shown);
                [m.top.0, m.legs.0, m.head.0].into_iter().all(dull)
            }
        }
    }
}
/// Neither bright nor strong.
fn dull(c: u32) -> bool {
    let c = [16, 8, 0].map(|s| c >> s & 255);
    let (low, most) = c.into_iter().fold((255, 0), |(l, m), v| (l.min(v), m.max(v)));
    most - low <= 64 && most <= 200
}

/// The clothes a mission's goal brings into the wardrobe once it is done, by the number of the goal.
const FOUND: [(&str, usize, &str); 4] =
    [("completion-day", 6, "stewards"), ("reserve-duty", 2, "field"), ("cleaning-rota", 1, "overalls"), ("the-hedge-treaty", 2, "loft")];
/// Goals the player goes to in uniform, if they own it.
const IN_UNIFORM: (&str, std::ops::RangeInclusive<usize>, &str) = ("the-ledger", 1..=3, "stewards");

/// What the step from one goal to the next brings. A goal that was skipped brings nothing.
pub fn found(mission: &str, was: usize, now: usize) -> Option<&'static str> {
    (now > was).then(|| FOUND.iter().find(|f| f.0 == mission && f.1 == was).map(|f| f.2)).flatten()
}
pub fn uniform_for(mission: &str, goal: usize) -> Option<&'static str> {
    (mission == IN_UNIFORM.0 && IN_UNIFORM.1.contains(&goal)).then_some(IN_UNIFORM.2)
}
