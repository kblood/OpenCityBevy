//! The buy and build menu as rules: what each pick does to a build, what it costs, and what the row says. No engine here; the menu
//! itself is in the plugin.
//!
//! A pick that does not fit is still shown, greyed, with the reason. The reason is the first refusal of the build the pick would
//! make, so the owner reads what to change.

use crate::plots::Plot;
use crate::shells::{Build, MAX_FLOORS, MAX_GARAGES, Refusal, Roof, Shell, Use, cost, refund, refusals};
use crate::stages::plan;

/// A side of the plot that can get a stone wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Back,
}

/// One row of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Buy,
    Shell(Shell),
    Floor,
    Garage,
    Workshop,
    Pool,
    Wall(Side),
    Roof(Roof),
    Use(Use),
    Store,
    Start,
    Demolish,
    Leave,
}

/// What the row shows: its words, what is on the right, whether it can be chosen, and the note under the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub right: String,
    pub greyed: bool,
    pub note: String,
}

/// `$1500`, with no pence.
pub fn money(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-${out}") } else { format!("${out}") }
}

/// The build a pick makes of `build`. Buy, start, demolish and leave change nothing here.
pub fn apply(build: &Build, pick: Pick) -> Build {
    let mut b = build.clone();
    match pick {
        Pick::Shell(s) => b.shell = Some(s),
        Pick::Floor => b.floors = (b.floors + 1).min(MAX_FLOORS),
        Pick::Garage => b.garages = (b.garages + 1).min(MAX_GARAGES),
        Pick::Workshop => b.workshop = !b.workshop,
        Pick::Pool => b.pool = !b.pool,
        Pick::Wall(Side::Left) => b.walls.left = !b.walls.left,
        Pick::Wall(Side::Right) => b.walls.right = !b.walls.right,
        Pick::Wall(Side::Back) => b.walls.back = !b.walls.back,
        Pick::Roof(r) => b.roof = Some(r),
        Pick::Use(u) => b.fitting = if b.fitting == Some(u) { None } else { Some(u) },
        Pick::Store => b.store = !b.store,
        Pick::Buy | Pick::Start | Pick::Demolish | Pick::Leave => {}
    }
    b
}

/// The picks a menu shows for a build, in order. Demolish is there only when something stands.
pub fn picks(build: &Build) -> Vec<Pick> {
    let mut v = vec![
        Pick::Shell(Shell::S),
        Pick::Shell(Shell::M),
        Pick::Shell(Shell::L),
        Pick::Floor,
        Pick::Garage,
        Pick::Workshop,
        Pick::Pool,
        Pick::Wall(Side::Left),
        Pick::Wall(Side::Right),
        Pick::Wall(Side::Back),
        Pick::Roof(Roof::Flat),
        Pick::Roof(Roof::Pitched),
        Pick::Use(Use::Home),
        Pick::Use(Use::Shop),
        Pick::Use(Use::Club),
        Pick::Store,
        Pick::Start,
    ];
    if *build != Build::default() {
        v.push(Pick::Demolish);
    }
    v.push(Pick::Leave);
    v
}

/// The rows of the build menu for a plot: what stands (`current`), what is chosen so far (`candidate`), and the money there is.
pub fn build_lines(plot: &Plot, current: &Build, candidate: &Build, funds: i64) -> Vec<(Pick, Line)> {
    picks(candidate).into_iter().map(|pick| (pick, build_line(plot, current, candidate, funds, pick))).collect()
}

fn build_line(plot: &Plot, current: &Build, candidate: &Build, funds: i64, pick: Pick) -> Line {
    let chosen = |text: &str| Line { text: text.into(), right: String::new(), greyed: false, note: String::new() };
    match pick {
        Pick::Leave => chosen("Leave"),
        Pick::Start => {
            let work = plan(plot, current, candidate);
            if work.steps.is_empty() {
                return Line { text: "Start the work".into(), right: String::new(), greyed: true, note: "Nothing has changed yet.".into() };
            }
            let hours = work.minutes / 60;
            let reason = refusals(plot, candidate).first().map(Refusal::text);
            let short = work.money.max(0) - funds;
            let (greyed, note) = match (reason, short > 0) {
                (Some(r), _) => (true, r.to_string()),
                (None, true) => (true, format!("Short by {}. Earn it or sell something first.", money(short))),
                (None, false) => (false, format!("About {hours} hours of work, 07:00 to 18:00. Pay now, then the crew starts.")),
            };
            Line { text: "Start the work".into(), right: money(work.money.max(0)), greyed, note }
        }
        Pick::Demolish => Line {
            text: "Pull it all down".into(),
            right: format!("+{}", money(refund(current))),
            greyed: false,
            note: "The crew takes it down, top first. You get 40 % back, less a $300 fee.".into(),
        },
        Pick::Buy => chosen("Buy the plot"),
        _ => {
            let after = apply(candidate, pick);
            let text = text(pick, candidate);
            if after == *candidate {
                return Line { text, right: "on it".into(), greyed: false, note: String::new() };
            }
            let (price, hours) = (cost(&after).price - cost(candidate).price, cost(&after).hours as i64 - cost(candidate).hours as i64);
            let right = if price > 0 { format!("{} - {hours} h", money(price)) } else { String::new() };
            match refusals(plot, &after).first() {
                Some(r) => Line { text, right, greyed: true, note: r.text().into() },
                None => Line { text, right, greyed: false, note: String::new() },
            }
        }
    }
}

/// The words of a pick, given the build it is added to.
fn text(pick: Pick, build: &Build) -> String {
    match pick {
        Pick::Shell(Shell::S) => "A small shell, 8 by 10 m".into(),
        Pick::Shell(Shell::M) => "A medium shell, 12 by 14 m".into(),
        Pick::Shell(Shell::L) => "A large shell, 16 by 20 m".into(),
        Pick::Floor => format!("Another floor - {} now", build.floors),
        Pick::Garage => format!("A garage place - {} now", build.garages),
        Pick::Workshop => "A workshop".into(),
        Pick::Pool => "A pool".into(),
        Pick::Wall(Side::Left) => "A stone wall on the left".into(),
        Pick::Wall(Side::Right) => "A stone wall on the right".into(),
        Pick::Wall(Side::Back) => "A stone wall at the back".into(),
        Pick::Roof(Roof::Flat) => "A flat roof".into(),
        Pick::Roof(Roof::Pitched) => "A pitched roof".into(),
        Pick::Use(Use::Home) => "Use it as a home".into(),
        Pick::Use(Use::Shop) => "Use it as a shop".into(),
        Pick::Use(Use::Club) => "Use it as a club".into(),
        Pick::Store => "A store room".into(),
        other => format!("{other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PLOTS;
    use crate::shells::Walls;

    fn plot(id: &str) -> Plot {
        *PLOTS.iter().find(|p| p.id == id).unwrap()
    }

    #[test]
    fn money_has_commas_and_a_sign() {
        assert_eq!(money(0), "$0");
        assert_eq!(money(950), "$950");
        assert_eq!(money(1500), "$1,500");
        assert_eq!(money(1234567), "$1,234,567");
        assert_eq!(money(-300), "-$300");
    }

    #[test]
    fn a_pick_makes_the_build_it_says() {
        let b = apply(&Build::default(), Pick::Shell(Shell::M));
        assert_eq!(b.shell, Some(Shell::M));
        let b = apply(&b, Pick::Floor);
        let b = apply(&b, Pick::Floor);
        let b = apply(&b, Pick::Floor);
        assert_eq!(b.floors, MAX_FLOORS, "no more floors than the rules allow");
        let b = apply(&b, Pick::Wall(Side::Left));
        assert_eq!(b.walls, Walls { left: true, right: false, back: false });
        assert_eq!(apply(&b, Pick::Use(Use::Home)).fitting, Some(Use::Home));
        assert_eq!(apply(&apply(&b, Pick::Use(Use::Home)), Pick::Use(Use::Home)).fitting, None, "a second choice takes it off");
        assert_eq!(apply(&b, Pick::Start), b, "start changes no build, it starts the work");
    }

    #[test]
    fn demolish_is_on_the_menu_only_when_something_stands() {
        assert!(!picks(&Build::default()).contains(&Pick::Demolish));
        let built = Build { shell: Some(Shell::S), ..Build::default() };
        assert!(picks(&built).contains(&Pick::Demolish));
    }

    #[test]
    fn a_row_that_does_not_fit_says_why() {
        let p = plot("cellar-street");
        let base = Build { shell: Some(Shell::S), roof: Some(Roof::Flat), ..Build::default() };
        let lines = build_lines(&p, &base, &base, 1_000_000);
        let (_, big) = lines.iter().find(|(pk, _)| *pk == Pick::Shell(Shell::L)).unwrap();
        assert!(!big.greyed, "a large shell fits Cellar Street");
        let small = tiny();
        let lines = build_lines(&small, &base, &base, 1_000_000);
        let (_, big) = lines.iter().find(|(pk, _)| *pk == Pick::Shell(Shell::L)).unwrap();
        assert!(big.greyed && !big.note.is_empty(), "a large shell does not fit a plot this small, and says so");
    }

    #[test]
    fn start_says_what_it_costs_and_stops_when_money_is_short() {
        let p = plot("cellar-street");
        let to = Build { shell: Some(Shell::S), roof: Some(Roof::Flat), ..Build::default() };
        let lines = build_lines(&p, &Build::default(), &to, 0);
        let (_, start) = lines.iter().find(|(pk, _)| *pk == Pick::Start).unwrap();
        assert!(start.greyed && start.note.starts_with("Short by"), "{start:?}");
        let lines = build_lines(&p, &Build::default(), &to, 1_000_000);
        let (_, start) = lines.iter().find(|(pk, _)| *pk == Pick::Start).unwrap();
        assert!(!start.greyed && start.right == "$1,900", "{start:?}");
    }

    /// A plot with its sides so tight that a large shell cannot fit, to see the refusal.
    fn tiny() -> Plot {
        Plot { wide: 8.0, deep: 8.0, ..plot("lantern-end") }
    }
}
