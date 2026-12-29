//! The plugin behind `game`: a sign on each plot, and the menu that buys the plot and builds on it. The boxes, the crew and the save
//! come with the rest of the plugin's parts.
//!
//! Money goes through `Wallet` and the menu through `Menu`, `Pressed` and `Prompt`, as the cash machines do. Nothing here draws:
//! the boxes are sent as `wants::Blocks`, and the root joins them to the economy's boxes.

use crate::{
    frame,
    plots::{PLOTS, Plot},
    save::Save,
    shape::Part,
    wants,
    yard::{self, Line, Pick},
};
use bevy::prelude::*;
use oc_contract::*;

/// What the plugin keeps, by key, in the save.
const KEY: &str = "build";
/// The owner of the menu.
const OWNER: &str = "build";
const RANK: u8 = 4;
/// How near the sign one must stand to be offered it, and how far one must go to lose the menu.
const REACH: f32 = 4.0;
const LEAVES: f32 = 8.0;
const SIGN_COLOUR: u32 = 0xd9b13c;
const POST_COLOUR: u32 = 0x33383c;

pub struct BuildPlugin;
impl Plugin for BuildPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<wants::Blocks>().init_resource::<Yard>();
        app.add_systems(Update, (signs, sign_and_menu).chain().after(Phase::Think).before(Phase::Move));
    }
}

/// What the plugin keeps while the game runs: the save, and the menu if one is open.
#[derive(Resource, Default)]
pub struct Yard {
    pub save: Save,
    pub open: Option<Open>,
    /// Whether every sign has been sent to the boxes.
    pub signs: bool,
}

/// The menu on one plot: the page, the row chosen, and the build being put together (which is the build on the plot at first).
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub plot: usize,
    pub page: Page,
    pub chosen: usize,
    pub candidate: crate::shells::Build,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Buy,
    Build,
}

/// The index of the plot whose sign is within `reach` of `here`, the nearest one.
pub fn nearest(here: Vec2, reach: f32) -> Option<usize> {
    PLOTS
        .iter()
        .enumerate()
        .map(|(i, p)| (i, Vec2::from(frame::sign_spot(p)).distance(here)))
        .filter(|(_, d)| *d < reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// A box of the plot frame, in the world, for the boxes of the game.
pub fn block(plot: &Plot, part: &Part) -> wants::Block {
    let b = frame::placed(plot, part);
    wants::Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: part.colour, solid: part.role.blocks() }
}

/// Sends the signs once, with the boxes of the plots that have them.
fn signs(mut yard: ResMut<Yard>, mut out: MessageWriter<wants::Blocks>) {
    if std::mem::replace(&mut yard.signs, true) {
        return;
    }
    for p in PLOTS.iter() {
        let blocks = frame::sign_parts(p, SIGN_COLOUR, POST_COLOUR).iter().map(|part| block(p, part)).collect();
        out.write(wants::Blocks { key: format!("build/sign/{}", p.id), blocks });
    }
}

fn sign_and_menu(
    mut yard: ResMut<Yard>,
    player: Query<&Body, With<Player>>,
    mut pressed: ResMut<Pressed>,
    mut prompt: ResMut<Prompt>,
    mut menu: ResMut<Menu>,
    mut wallet: ResMut<Wallet>,
    mut notice: MessageWriter<Notice>,
) {
    let Ok(body) = player.single() else { return };
    let here = Vec2::new(body.at.x, body.at.z);
    let Some(mut open) = yard.open.clone() else {
        if pressed.focus != Focus::Game || !menu.owner.is_empty() {
            return;
        }
        let Some(i) = nearest(here, REACH) else { return };
        let plot = &PLOTS[i];
        let (line, page) = if yard.save.owned(plot) {
            (format!("E  BUILD ON {}", plot.name.to_uppercase()), Page::Build)
        } else {
            (format!("E  BUY {} · {}", plot.name.to_uppercase(), yard::money(plot.price)), Page::Buy)
        };
        prompt.offer(RANK, line.clone());
        if pressed.takes(Action::Interact, &prompt, &line) {
            let candidate = yard.save.build(plot);
            yard.open = Some(Open { plot: i, page, chosen: 0, candidate });
            pressed.focus = Focus::Menu;
            pressed.just.clear();
        }
        return;
    };
    let plot = &PLOTS[open.plot];
    if Vec2::from(frame::sign_spot(plot)).distance(here) > LEAVES {
        close(&mut yard, &mut menu, &mut pressed);
        return;
    }
    let items = items_of(&yard, &open, plot, wallet.funds());
    let n = items.len();
    open.chosen = open.chosen.min(n - 1);
    if pressed.now(Action::Down) || pressed.now(Action::Up) {
        open.chosen = (open.chosen + if pressed.now(Action::Down) { 1 } else { n - 1 }) % n;
    } else if pressed.now(Action::Back) {
        close(&mut yard, &mut menu, &mut pressed);
        return;
    } else if pressed.now(Action::Accept) {
        let (pick, line) = items[open.chosen].clone();
        if pick == Pick::Leave {
            close(&mut yard, &mut menu, &mut pressed);
            return;
        }
        if line.greyed {
            notice.write(Notice { text: line.note.clone(), big: false, answer: false });
        } else {
            act(&mut yard, &mut open, pick, plot, &mut wallet, &mut notice);
        }
    }
    yard.open = Some(open.clone());
    let items = items_of(&yard, &open, plot, wallet.funds());
    *menu = Menu {
        owner: OWNER.into(),
        title: format!("{} · {}", plot.name, if yard.save.owned(plot) { "yours" } else { "for sale" }),
        rows: items.iter().map(|(_, l)| MenuRow { text: l.text.clone(), right: l.right.clone(), greyed: l.greyed }).collect(),
        chosen: open.chosen,
        note: items[open.chosen].1.note.clone(),
        beside: false,
    };
    pressed.focus = Focus::Menu;
}

fn items_of(yard: &Yard, open: &Open, plot: &Plot, funds: i64) -> Vec<(Pick, Line)> {
    match open.page {
        Page::Buy => {
            let short = plot.price - funds;
            let (greyed, note) = if short > 0 {
                (true, format!("Short by {}. Come back when you have it.", yard::money(short)))
            } else {
                (false, "Yours after you pay. Then you can build on it.".to_string())
            };
            vec![
                (Pick::Buy, Line { text: "Buy the plot".into(), right: yard::money(plot.price), greyed, note }),
                (Pick::Leave, Line { text: "Leave".into(), right: String::new(), greyed: false, note: String::new() }),
            ]
        }
        Page::Build => {
            let current = yard.save.build(plot);
            yard::build_lines(plot, &current, &open.candidate, funds)
        }
    }
}

/// Carries out a pick that fits. Money moves with the change, and the menu moves to the next page where there is one.
fn act(yard: &mut Yard, open: &mut Open, pick: Pick, plot: &Plot, wallet: &mut Wallet, notice: &mut MessageWriter<Notice>) {
    match pick {
        Pick::Buy => {
            if !wallet.spend(plot.price) {
                return;
            }
            yard.save.buy(plot);
            open.page = Page::Build;
            open.chosen = 0;
            open.candidate = yard.save.build(plot);
            notice.write(Notice { text: format!("Yours: {}", plot.name), big: true, answer: true });
        }
        Pick::Start => {
            let money = yard.save.plan_of(plot).map_or(0, |p| p.money);
            let to = open.candidate.clone();
            if let Ok(work) = yard.save.start(plot, to) {
                if work.money > 0 {
                    wallet.spend(work.money);
                }
                notice.write(Notice {
                    text: format!("The work starts on {} · {}", plot.name, yard::money(work.money.max(money))),
                    big: false,
                    answer: true,
                });
            }
            open.candidate = yard.save.build(plot);
        }
        Pick::Demolish => {
            if let Ok(work) = yard.save.demolish(plot) {
                wallet.cash += -work.money;
                notice.write(Notice { text: format!("Coming down: {}", plot.name), big: false, answer: true });
            }
            open.candidate = yard.save.build(plot);
        }
        other => open.candidate = yard::apply(&open.candidate, other),
    }
}

fn close(yard: &mut Yard, menu: &mut Menu, pressed: &mut Pressed) {
    yard.open = None;
    if menu.owner == OWNER {
        *menu = Menu::default();
    }
    pressed.focus = Focus::Game;
    pressed.just.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PLOTS;
    use crate::shells::{Build, Roof, Shell};
    use bevy::MinimalPlugins;

    fn cellar() -> usize {
        PLOTS.iter().position(|p| p.id == "cellar-street").unwrap()
    }

    /// The plugin in a small app, with a player standing at the sign of Cellar Street and the contract's resources as the game has them.
    fn world() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Pressed>()
            .init_resource::<Prompt>()
            .init_resource::<Menu>()
            .init_resource::<Wallet>()
            .init_resource::<Clock>()
            .init_resource::<SaveParts>()
            .add_message::<Notice>()
            .add_plugins(BuildPlugin);
        let s = frame::sign_spot(&PLOTS[cellar()]);
        app.world_mut().spawn((Player, Body { at: Vec3::new(s[0], 0.0, s[1]), ..default() }));
        app
    }

    fn press(app: &mut App, action: Action) {
        let mut pressed = app.world_mut().resource_mut::<Pressed>();
        pressed.focus = Focus::Menu;
        pressed.just = vec![action];
    }

    fn open_at(app: &mut App, page: Page, candidate: Build, chosen: usize) {
        app.world_mut().resource_mut::<Yard>().open = Some(Open { plot: cellar(), page, chosen, candidate });
    }

    #[test]
    fn buying_takes_the_price_and_makes_the_plot_yours() {
        let mut app = world();
        app.world_mut().resource_mut::<Wallet>().cash = 5000;
        open_at(&mut app, Page::Buy, Build::default(), 0);
        press(&mut app, Action::Accept);
        app.update();
        let yard = app.world().resource::<Yard>();
        assert!(yard.save.owned(&PLOTS[cellar()]));
        assert_eq!(app.world().resource::<Wallet>().cash, 5000 - PLOTS[cellar()].price);
        assert_eq!(yard.open.as_ref().map(|o| o.page), Some(Page::Build), "the menu moves on to building");
    }

    #[test]
    fn a_plot_that_costs_more_than_the_money_stays_for_sale() {
        let mut app = world();
        app.world_mut().resource_mut::<Wallet>().cash = 100;
        open_at(&mut app, Page::Buy, Build::default(), 0);
        press(&mut app, Action::Accept);
        app.update();
        assert!(!app.world().resource::<Yard>().save.owned(&PLOTS[cellar()]));
        assert_eq!(app.world().resource::<Wallet>().cash, 100);
    }

    #[test]
    fn a_build_that_is_paid_for_starts_the_work() {
        let mut app = world();
        let plot = PLOTS[cellar()];
        app.world_mut().resource_mut::<Yard>().save.buy(&plot);
        app.world_mut().resource_mut::<Wallet>().cash = 10_000;
        let candidate = Build { shell: Some(Shell::S), roof: Some(Roof::Flat), ..Build::default() };
        let start = yard::picks(&candidate).iter().position(|p| *p == Pick::Start).unwrap();
        open_at(&mut app, Page::Build, candidate, start);
        press(&mut app, Action::Accept);
        app.update();
        let yard = app.world().resource::<Yard>();
        assert!(yard.save.plots[plot.id].job.is_some(), "the job is saved");
        assert_eq!(app.world().resource::<Wallet>().cash, 10_000 - 1900, "the work costs its money");
    }

    #[test]
    fn a_plot_out_of_reach_has_no_menu() {
        let mut app = world();
        let far = Vec3::new(10_000.0, 0.0, 0.0);
        app.world_mut().query::<&mut Body>().single_mut(app.world_mut()).unwrap().at = far;
        app.update();
        assert!(app.world().resource::<Yard>().open.is_none());
    }

    #[test]
    fn a_sign_is_near_its_own_plot_only() {
        for (i, p) in PLOTS.iter().enumerate() {
            let s = Vec2::from(frame::sign_spot(p));
            assert_eq!(nearest(s, REACH), Some(i), "{}", p.id);
        }
        assert_eq!(nearest(Vec2::new(100_000.0, 0.0), REACH), None);
    }
}
