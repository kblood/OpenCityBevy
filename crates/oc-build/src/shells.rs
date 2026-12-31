//! Shells and modules: what one can put on a plot, what each costs and how many work-hours it takes, what fits with what, and what a
//! finished building offers. The geometry itself is in `shape`; this file is the rules.
//!
//! Money is the game's own dollars, hours are work-hours (07:00 to 18:00, eleven a day).

use crate::plots::{Plot, SETBACK, SIDE};
use serde::{Deserialize, Serialize};

/// Hours a crew works in a day of the game.
pub const WORK_HOURS: u32 = 11;
/// What the demolition costs, taken off the 40 % paid back.
pub const DEMOLITION_FEE: i64 = 300;
/// Back garden needed for a workshop or a pool: from the back wall to the back edge of the plot.
pub const BACK_NEEDED: f32 = 7.0;
/// The most storeys above the ground floor.
pub const MAX_FLOORS: u8 = 2;
/// Garage places a plot can take at most.
pub const MAX_GARAGES: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shell {
    /// 8 by 10 m.
    S,
    /// 12 by 14 m.
    M,
    /// 16 by 20 m.
    L,
}

impl Shell {
    pub const ALL: [Shell; 3] = [Shell::S, Shell::M, Shell::L];

    /// Outer width (along the front) and depth, in metres.
    pub fn size(self) -> (f32, f32) {
        match self {
            Shell::S => (8.0, 10.0),
            Shell::M => (12.0, 14.0),
            Shell::L => (16.0, 20.0),
        }
    }

    /// Price and work-hours of the shell itself: the foundation and the ground floor walls.
    pub fn cost(self) -> Cost {
        match self {
            Shell::S => Cost { price: 1500, hours: 6 },
            Shell::M => Cost { price: 3000, hours: 8 },
            Shell::L => Cost { price: 6000, hours: 10 },
        }
    }

    /// What a shop takes in a day, by size: the plan's $300 to $600.
    pub fn takings(self) -> i64 {
        match self {
            Shell::S => 300,
            Shell::M => 450,
            Shell::L => 600,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Roof {
    Flat,
    Pitched,
}

/// The one thing a finished building is used for. Store room is a fitting of its own and goes with a shop or a club.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Use {
    Home,
    Shop,
    Club,
}

/// The sides of the plot that get a stone wall. The front never does, so that the driveway stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Walls {
    #[serde(default)]
    pub left: bool,
    #[serde(default)]
    pub right: bool,
    #[serde(default)]
    pub back: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub price: i64,
    pub hours: u32,
}

/// Everything built on one plot. An empty plot is `Build::default()`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    #[serde(default)]
    pub shell: Option<Shell>,
    /// Storeys above the ground floor.
    #[serde(default)]
    pub floors: u8,
    #[serde(default)]
    pub garages: u8,
    #[serde(default)]
    pub workshop: bool,
    #[serde(default)]
    pub pool: bool,
    #[serde(default)]
    pub jetty: bool,
    #[serde(default)]
    pub walls: Walls,
    #[serde(default)]
    pub roof: Option<Roof>,
    #[serde(default)]
    pub fitting: Option<Use>,
    #[serde(default)]
    pub store: bool,
}

/// Why a build is not allowed. Each reason says what to change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoShell,
    ShellTooBig,
    TooManyFloors,
    TooManyGarages,
    NeedsBackGarden(&'static str),
    WorkshopAndPool,
    NoWater,
    NeedsRoof(&'static str),
    OneUseOnly,
    StoreRoomNeedsKitchenSpace,
    StoreRoomNeedsShopOrClub,
}

impl Refusal {
    pub fn text(&self) -> &'static str {
        match self {
            Refusal::NoShell => "Choose a shell first.",
            Refusal::ShellTooBig => "The shell does not fit this plot. Try a smaller one.",
            Refusal::TooManyFloors => "Two storeys above the ground floor is the most.",
            Refusal::TooManyGarages => "This plot has no room for that many garage places beside the driveway.",
            Refusal::NeedsBackGarden(_) => "The back garden is too short for that. Leave it out.",
            Refusal::WorkshopAndPool => "A workshop and a pool both need the back garden. Pick one.",
            Refusal::NoWater => "No water lies beside this plot, so there is no jetty.",
            Refusal::NeedsRoof(_) => "Put a roof on first. Fittings go in under a roof.",
            Refusal::OneUseOnly => "A building is a home, a shop or a club, not two.",
            Refusal::StoreRoomNeedsKitchenSpace => "The kitchen takes the room the store would use. Pick a shop or a club, or no store.",
            Refusal::StoreRoomNeedsShopOrClub => "A store room goes with a shop or a club.",
        }
    }
}

/// Garage places beside the driveway. Two on each side, the inner pair first. A place needs a 1.2 m walkway past its outer edge.
pub const GARAGE_SLOTS: [(f32, f32, f32); 4] = [(1.0, 2.2, 5.4), (-1.0, 2.2, 5.4), (1.0, 5.4, 8.6), (-1.0, 5.4, 8.6)];

/// Whether a shell's walls fit in the plot with room for walking round them.
pub fn shell_fits(plot: &Plot, shell: Shell) -> bool {
    let (w, d) = shell.size();
    plot.wide >= w + 2.0 * SIDE && plot.deep >= SETBACK + d + 2.0
}

/// How many garage places the plot takes.
pub fn garage_places(plot: &Plot) -> u8 {
    GARAGE_SLOTS.iter().filter(|(_, _, outer)| outer + 1.2 <= plot.wide / 2.0).count() as u8
}

/// The metres from the back wall of the shell to the back edge of the plot.
pub fn back_garden(plot: &Plot, shell: Shell) -> f32 {
    plot.deep - SETBACK - shell.size().1
}

/// Every reason the build is not allowed on the plot. Empty when it is allowed.
pub fn refusals(plot: &Plot, build: &Build) -> Vec<Refusal> {
    let mut out = Vec::new();
    let Some(shell) = build.shell else {
        let nothing_else = build.floors == 0 && build.garages == 0 && !build.workshop && !build.pool && !build.jetty;
        if !(nothing_else && build.walls == Walls::default() && build.roof.is_none() && build.fitting.is_none() && !build.store) {
            out.push(Refusal::NoShell);
        }
        return out;
    };
    if !shell_fits(plot, shell) {
        out.push(Refusal::ShellTooBig);
    }
    if build.floors > MAX_FLOORS {
        out.push(Refusal::TooManyFloors);
    }
    if build.garages > garage_places(plot).min(MAX_GARAGES) {
        out.push(Refusal::TooManyGarages);
    }
    let garden = back_garden(plot, shell);
    if build.workshop && build.pool {
        out.push(Refusal::WorkshopAndPool);
    }
    if build.workshop && garden < BACK_NEEDED {
        out.push(Refusal::NeedsBackGarden("workshop"));
    }
    if build.pool && garden < BACK_NEEDED {
        out.push(Refusal::NeedsBackGarden("pool"));
    }
    if build.jetty && !plot.waterside {
        out.push(Refusal::NoWater);
    }
    if build.fitting.is_some() && build.roof.is_none() {
        out.push(Refusal::NeedsRoof("fitting"));
    }
    if build.store && build.fitting == Some(Use::Home) {
        out.push(Refusal::StoreRoomNeedsKitchenSpace);
    }
    if build.store && build.fitting.is_none() {
        out.push(Refusal::StoreRoomNeedsShopOrClub);
    }
    out
}

/// Whether the build is allowed on the plot.
pub fn allowed(plot: &Plot, build: &Build) -> bool {
    refusals(plot, build).is_empty()
}

/// The price and work-hours of every module the build has, not counting the plot.
pub fn cost(build: &Build) -> Cost {
    let mut total = Cost { price: 0, hours: 0 };
    let mut add = |c: Cost| {
        total.price += c.price;
        total.hours += c.hours;
    };
    if let Some(shell) = build.shell {
        add(shell.cost());
    }
    for _ in 0..build.floors {
        add(Cost { price: 1000, hours: 4 });
    }
    for _ in 0..build.garages {
        add(Cost { price: 600, hours: 2 });
    }
    if build.workshop {
        add(Cost { price: 1500, hours: 6 });
    }
    if build.pool {
        add(Cost { price: 1200, hours: 4 });
    }
    if build.jetty {
        add(Cost { price: 800, hours: 3 });
    }
    for _ in 0..[build.walls.left, build.walls.right, build.walls.back].iter().filter(|w| **w).count() {
        add(Cost { price: 200, hours: 1 });
    }
    match build.roof {
        Some(Roof::Flat) => add(Cost { price: 400, hours: 2 }),
        Some(Roof::Pitched) => add(Cost { price: 700, hours: 3 }),
        None => {}
    }
    match build.fitting {
        Some(Use::Home) => add(Cost { price: 600, hours: 4 }),
        Some(Use::Shop) => add(Cost { price: 1200, hours: 4 }),
        Some(Use::Club) => add(Cost { price: 3000, hours: 6 }),
        None => {}
    }
    if build.store {
        add(Cost { price: 900, hours: 3 });
    }
    total
}

/// What a finished building offers. Only a roof makes it finished.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    /// A bed, for sleeping and saving.
    pub bed: bool,
    pub garage_places: u8,
    /// The takings of a shop in a day, when it is one.
    pub shop_takings: i64,
    pub store_room: bool,
    /// Night takings of a club in a day.
    pub club_takings: i64,
    pub workshop: bool,
    pub pool: bool,
}

pub fn finished(build: &Build) -> bool {
    build.shell.is_some() && build.roof.is_some()
}

pub fn offers(build: &Build) -> Offers {
    let mut o = Offers::default();
    if !finished(build) {
        return o;
    }
    let shell = build.shell.unwrap_or(Shell::S);
    o.bed = build.fitting == Some(Use::Home);
    o.garage_places = build.garages;
    o.shop_takings = if build.fitting == Some(Use::Shop) { shell.takings() } else { 0 };
    o.store_room = build.store;
    o.club_takings = if build.fitting == Some(Use::Club) { 900 } else { 0 };
    o.workshop = build.workshop;
    o.pool = build.pool;
    o
}

/// What the owner gets back when the building comes down: 40 % of what its modules cost, less the fee. Never negative.
pub fn refund(build: &Build) -> i64 {
    ((cost(build).price * 2) / 5 - DEMOLITION_FEE).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PLOTS;

    fn plot(id: &str) -> Plot {
        *PLOTS.iter().find(|p| p.id == id).unwrap()
    }

    fn home(shell: Shell) -> Build {
        Build { shell: Some(shell), roof: Some(Roof::Flat), ..Build::default() }
    }

    #[test]
    fn a_small_home_costs_what_the_plan_says() {
        // One storey above, two garage places and a flat roof: $1.500 + $1.000 + $1.200 + $400 for the building, about $5.700 with the plot.
        let b = Build { floors: 1, garages: 2, ..home(Shell::S) };
        let c = cost(&b);
        assert_eq!(c.price, 4100);
        assert_eq!(c.hours, 6 + 4 + 4 + 2);
        assert!(allowed(&plot("fuel-row"), &b));
    }

    #[test]
    fn shells_fit_their_plots_and_the_small_ones_fit_the_small_plots() {
        assert!(shell_fits(&plot("lantern-end"), Shell::S));
        assert!(!shell_fits(&plot("lantern-end"), Shell::M), "16 m wide cannot take a 12 m shell with its side walkways");
        assert!(shell_fits(&plot("tide-gardens"), Shell::S));
        assert!(!shell_fits(&plot("tide-gardens"), Shell::M), "20 m deep is too short for a 14 m shell");
        for p in PLOTS {
            assert!(shell_fits(&p, Shell::S), "{} must take the small shell", p.id);
        }
    }

    #[test]
    fn garage_places_follow_the_width_of_the_plot() {
        assert_eq!(garage_places(&plot("lantern-end")), 2);
        assert_eq!(garage_places(&plot("fuel-row")), 4);
        assert_eq!(garage_places(&plot("tide-gardens")), 4);
    }

    #[test]
    fn workshop_and_pool_share_the_back_garden_and_need_room() {
        let p = plot("fuel-row");
        let both = Build { workshop: true, pool: true, ..home(Shell::S) };
        assert!(refusals(&p, &both).contains(&Refusal::WorkshopAndPool));
        let pool = Build { pool: true, ..home(Shell::S) };
        assert!(allowed(&p, &pool));
        let short = Build { pool: true, ..home(Shell::M) };
        assert!(!allowed(&plot("tide-gardens"), &short), "a 20 m plot has no room for a pool behind a medium shell");
    }

    #[test]
    fn a_jetty_needs_water() {
        for p in PLOTS {
            assert!(refusals(&p, &Build { jetty: true, ..home(Shell::S) }).contains(&Refusal::NoWater), "{}", p.id);
        }
    }

    #[test]
    fn fittings_wait_for_the_roof_and_are_one_use() {
        let p = plot("fuel-row");
        let early = Build { shell: Some(Shell::S), fitting: Some(Use::Home), ..Build::default() };
        assert!(refusals(&p, &early).contains(&Refusal::NeedsRoof("fitting")));
        let two = Build { fitting: Some(Use::Shop), ..home(Shell::S) };
        assert!(allowed(&p, &two));
        let store_home = Build { fitting: Some(Use::Home), store: true, ..home(Shell::S) };
        assert!(refusals(&p, &store_home).contains(&Refusal::StoreRoomNeedsKitchenSpace));
        let store_alone = Build { store: true, ..home(Shell::S) };
        assert!(refusals(&p, &store_alone).contains(&Refusal::StoreRoomNeedsShopOrClub));
        let store_shop = Build { fitting: Some(Use::Shop), store: true, ..home(Shell::S) };
        assert!(allowed(&p, &store_shop));
    }

    #[test]
    fn finished_buildings_offer_what_they_hold() {
        let shop = Build { fitting: Some(Use::Shop), store: true, garages: 2, ..home(Shell::M) };
        let o = offers(&shop);
        assert_eq!((o.shop_takings, o.store_room, o.garage_places, o.bed), (450, true, 2, false));
        let bed = Build { fitting: Some(Use::Home), ..home(Shell::S) };
        assert!(offers(&bed).bed);
        assert_eq!(offers(&Build { shell: Some(Shell::L), ..Build::default() }), Offers::default(), "no roof, nothing offered");
        assert!(offers(&Build { fitting: Some(Use::Club), ..home(Shell::L) }).club_takings > 0);
    }

    #[test]
    fn demolition_pays_forty_per_cent_less_the_fee() {
        let b = Build { floors: 1, ..home(Shell::S) };
        assert_eq!(refund(&b), (cost(&b).price * 2 / 5 - DEMOLITION_FEE).max(0));
        assert_eq!(refund(&Build { shell: Some(Shell::S), ..Build::default() }), 600 - 300);
        assert_eq!(refund(&Build::default()), 0);
    }
}
