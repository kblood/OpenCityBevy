//! The plugin behind `game`: a sign on each plot, and the menu that buys the plot and builds on it. The boxes, the crew and the save
//! come with the rest of the plugin's parts.
//!
//! Money goes through `Wallet` and the menu through `Menu`, `Pressed` and `Prompt`, as the cash machines do. Nothing here draws:
//! the boxes are sent as `wants::Blocks`, and the root joins them to the economy's boxes.

use crate::{
    frame,
    plots::{PLOTS, Plot},
    save::Save,
    shape::{self, Part, VAN_C},
    stages::{self, spot},
    wants,
    yard::{self, Line, Pick},
};
use bevy::prelude::*;
use oc_contract::*;
use std::collections::{BTreeMap, BTreeSet};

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
const OUTLINE_COLOUR: u32 = 0xf2e7a0;
const WORKER_COLOUR: u32 = 0xf2c230;
/// Work-minutes done for each second of game time while the crew is on the plot. A guess to tune.
const WORK_PER_SECOND: f32 = 1.0;
/// The crew's day: from 07:00 to 18:00, as the game's hour.
const DAY_START: f32 = stages::START_HOUR as f32;
const DAY_END: f32 = 18.0;
/// Metres a second for the van and for a person on foot.
const VAN_SPEED: f32 = 8.0;
const WALK_SPEED: f32 = 1.4;
/// How far off the plot the van comes from and goes back to, so that it is never in sight when it appears.
const VAN_OUT: f32 = 40.0;
const WORKER_SIZE: Vec3 = Vec3::new(0.5, 1.7, 0.5);

pub struct BuildPlugin;
impl Plugin for BuildPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<wants::Blocks>().init_resource::<Yard>();
        app.add_systems(Update, (signs, sign_and_menu, work, boxes, crew, saves).chain().after(Phase::Think).before(Phase::Move));
    }
}

/// What the plugin keeps while the game runs: the save, and the menu if one is open.
#[derive(Resource, Default)]
pub struct Yard {
    pub save: Save,
    pub open: Option<Open>,
    /// Whether every sign has been sent to the boxes.
    pub signs: bool,
    /// What was last sent for each plot, so that a box is sent again only when it changes.
    pub drawn: BTreeMap<usize, Vec<Part>>,
    /// The plot whose outline is drawn, while its menu is on the build page.
    pub outline: Option<usize>,
    /// Work-minutes not yet counted, as the clock moves on by fractions of a minute.
    pub carry: f32,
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

/// What stands on a plot now: the build, or the part of the work that is up at this minute. The van is left out, since it is
/// a crew member, not part of the house.
pub fn standing(save: &Save, plot: &Plot) -> Vec<Part> {
    match save.scene(plot) {
        Some(scene) => {
            let van = stages::van(plot);
            scene.standing.into_iter().map(|p| p.part).chain(scene.machines.into_iter().filter(|m| *m != van)).collect()
        }
        None => shape::shape(plot, &save.build(plot)).parts().cloned().collect(),
    }
}

/// Counts the work on the plots while the crew is on the clock. Only the game's day counts.
fn work(mut yard: ResMut<Yard>, clock: Res<Clock>) {
    if !(DAY_START..DAY_END).contains(&clock.hour) || clock.dt <= 0.0 {
        return;
    }
    yard.carry += clock.dt * WORK_PER_SECOND;
    let whole = yard.carry.floor();
    if whole < 1.0 {
        return;
    }
    yard.carry -= whole;
    let minutes = whole as u32;
    for plot in PLOTS.iter() {
        yard.save.work(plot, minutes);
    }
}

/// Sends the boxes of each plot whose standing parts have changed, and the outline while the build page is open.
/// A box is sent only when it changes, so the boxes change only at the end of a step.
fn boxes(mut yard: ResMut<Yard>, mut out: MessageWriter<wants::Blocks>) {
    for (i, plot) in PLOTS.iter().enumerate() {
        let parts = standing(&yard.save, plot);
        if yard.drawn.get(&i) == Some(&parts) {
            continue;
        }
        let blocks = parts.iter().map(|p| block(plot, p)).collect();
        out.write(wants::Blocks { key: format!("build/{}", plot.id), blocks });
        yard.drawn.insert(i, parts);
    }
    let outline = yard.open.as_ref().filter(|o| o.page == Page::Build).map(|o| o.plot);
    if outline != yard.outline {
        if let Some(old) = yard.outline {
            out.write(wants::Blocks { key: format!("build/outline/{}", PLOTS[old].id), blocks: Vec::new() });
        }
        if let Some(new) = outline {
            let plot = &PLOTS[new];
            let blocks = frame::outline(plot, OUTLINE_COLOUR).iter().map(|p| block(plot, p)).collect();
            out.write(wants::Blocks { key: format!("build/outline/{}", plot.id), blocks });
        }
        yard.outline = outline;
    }
}

/// A van or a worker on a plot. It walks to `to` at `speed`, and when it has come to a stop after leaving, it is gone.
/// The root draws it as a box of `size` and `colour`.
#[derive(Component, Clone, Debug)]
pub struct Crew {
    pub plot: usize,
    pub kind: Kind,
    pub to: Vec3,
    pub speed: f32,
    pub leaving: bool,
    pub size: Vec3,
    pub colour: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Van,
    Worker(usize),
}

/// The world point of a plot's `u` and `v`, on the ground.
fn ground(plot: &Plot, uv: [f32; 2]) -> Vec3 {
    let p = plot.at(uv[0], uv[1]);
    Vec3::new(p.x, 0.0, p.y)
}

/// Where the van is parked, and where it comes from: the parking spot moved `VAN_OUT` metres back along the plot's `v`.
fn van_spots(plot: &Plot) -> (Vec3, Vec3) {
    let van = stages::van(plot);
    let (u, v) = ((van.min[0] + van.max[0]) / 2.0, (van.min[2] + van.max[2]) / 2.0);
    (ground(plot, [u, v]), ground(plot, [u, v - VAN_OUT]))
}

/// The crew on the plots: the van while work is up, and one worker for each the stage needs. The van comes in from off the
/// plot, the workers get out once it has stopped, and at the end of the day all of them walk away and are gone.
fn crew(mut commands: Commands, clock: Res<Clock>, yard: Res<Yard>, mut members: Query<(Entity, &mut Crew, &mut Transform)>) {
    let working = (DAY_START..DAY_END).contains(&clock.hour);
    let mut has_van = BTreeSet::new();
    let mut arrived = BTreeSet::new();
    let mut has_worker = BTreeSet::new();
    let mut crew_wanted = BTreeMap::new();
    for (i, plot) in PLOTS.iter().enumerate() {
        if let Some(scene) = yard.save.scene(plot).filter(|_| working) {
            crew_wanted.insert(i, scene.workers.len());
        }
    }
    for (_, crew, transform) in members.iter_mut() {
        if crew.leaving {
            continue;
        }
        match crew.kind {
            Kind::Van => {
                has_van.insert(crew.plot);
                if transform.translation.distance(crew.to) < 0.05 {
                    arrived.insert(crew.plot);
                }
            }
            Kind::Worker(k) => {
                if crew_wanted.get(&crew.plot).is_some_and(|n| k < *n) {
                    has_worker.insert((crew.plot, k));
                }
            }
        }
    }
    // Whatever is not wanted any more walks away: the van to where it came from, the workers to the van.
    for (_, mut crew, _) in members.iter_mut() {
        if crew.leaving {
            continue;
        }
        let wanted = match crew.kind {
            Kind::Van => crew_wanted.contains_key(&crew.plot),
            Kind::Worker(k) => crew_wanted.get(&crew.plot).is_some_and(|n| k < *n),
        };
        if !wanted {
            let (van_at, van_from) = van_spots(&PLOTS[crew.plot]);
            crew.leaving = true;
            crew.to = match crew.kind {
                Kind::Van => van_from,
                Kind::Worker(_) => van_at,
            };
            crew.speed = if crew.kind == Kind::Van { VAN_SPEED } else { WALK_SPEED };
        }
    }
    // Move, and go once a leaving member has got to its place.
    for (entity, crew, mut transform) in members.iter_mut() {
        let delta = crew.to - transform.translation;
        let step = crew.speed * clock.dt;
        if delta.length() <= step.max(0.05) {
            transform.translation = crew.to;
            if crew.leaving {
                commands.entity(entity).despawn();
            }
        } else {
            transform.translation += delta.normalize() * step;
            transform.rotation = Quat::from_rotation_y(delta.x.atan2(delta.z));
        }
    }
    // New members: the van when there is none, and workers once the van has stopped at the kerb.
    for (&i, &n) in crew_wanted.iter() {
        let plot = &PLOTS[i];
        let (van_at, van_from) = van_spots(plot);
        if !has_van.contains(&i) {
            let size = frame::placed(plot, &stages::van(plot)).size;
            commands.spawn((
                Crew {
                    plot: i,
                    kind: Kind::Van,
                    to: van_at,
                    speed: VAN_SPEED,
                    leaving: false,
                    size: Vec3::from_array(size),
                    colour: VAN_C,
                },
                Transform::from_translation(van_from),
            ));
        }
        if arrived.contains(&i) {
            for k in 0..n {
                if !has_worker.contains(&(i, k)) {
                    let to = ground(plot, spot(plot, k));
                    commands.spawn((
                        Crew {
                            plot: i,
                            kind: Kind::Worker(k),
                            to,
                            speed: WALK_SPEED,
                            leaving: false,
                            size: WORKER_SIZE,
                            colour: WORKER_COLOUR,
                        },
                        Transform::from_translation(van_at),
                    ));
                }
            }
        }
    }
}

/// Saves the build with the rest of the game, and loads it back. Loading starts the drawing afresh.
fn saves(
    mut commands: Commands,
    mut yard: ResMut<Yard>,
    mut parts: ResMut<SaveParts>,
    mut saving: MessageReader<Saving>,
    mut restored: MessageReader<Restored>,
    crew_members: Query<Entity, With<Crew>>,
) {
    if saving.read().count() > 0 {
        if yard.save.plots.is_empty() {
            parts.0.remove(KEY);
        } else if let Ok(value) = serde_json::to_value(&yard.save) {
            parts.0.insert(KEY.into(), value);
        }
    }
    if restored.read().count() > 0 {
        yard.save = parts.0.get(KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        yard.open = None;
        yard.drawn.clear();
        yard.outline = None;
        yard.carry = 0.0;
        for entity in crew_members.iter() {
            commands.entity(entity).despawn();
        }
    }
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
            .add_message::<Saving>()
            .add_message::<Restored>()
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

    fn candidate() -> Build {
        Build { shell: Some(Shell::S), roof: Some(Roof::Flat), ..Build::default() }
    }

    /// Owns the plot and starts the work on it, as the menu does, without the menu.
    fn start_job(app: &mut App) {
        let plot = PLOTS[cellar()];
        let mut yard = app.world_mut().resource_mut::<Yard>();
        yard.save.buy(&plot);
        yard.save.start(&plot, candidate()).expect("the work starts");
    }

    fn crew_now(app: &mut App) -> Vec<Crew> {
        let mut q = app.world_mut().query::<&Crew>();
        q.iter(app.world()).cloned().collect()
    }

    fn run_clock(app: &mut App, hour: f32, dt: f32, updates: usize) {
        for _ in 0..updates {
            {
                let mut clock = app.world_mut().resource_mut::<Clock>();
                clock.hour = hour;
                clock.dt = dt;
            }
            app.update();
        }
    }

    #[test]
    fn the_boxes_change_only_when_a_step_ends() {
        let plot = &PLOTS[cellar()];
        let work = stages::plan(plot, &Build::default(), &candidate());
        let mut before = standing_at(plot, &work, 0);
        for m in 1..=work.minutes {
            let now = standing_at(plot, &work, m);
            if now != before {
                assert!(work.steps.iter().any(|s| s.start + s.minutes == m), "the boxes changed at minute {m}, which is no step's end");
            }
            before = now;
        }
    }

    fn standing_at(plot: &Plot, work: &stages::Plan, minute: u32) -> Vec<Part> {
        stages::scene_at(plot, work, minute).standing.into_iter().map(|p| p.part).collect()
    }

    #[test]
    fn the_van_comes_in_at_seven_and_the_crew_goes_at_six() {
        let mut app = world();
        start_job(&mut app);
        run_clock(&mut app, 6.5, 0.1, 20);
        assert!(crew_now(&mut app).is_empty(), "nothing comes before the day starts");
        run_clock(&mut app, 8.0, 0.1, 100);
        let crew = crew_now(&mut app);
        assert!(crew.iter().any(|c| c.kind == Kind::Van), "the van is on the plot");
        assert!(crew.iter().any(|c| matches!(c.kind, Kind::Worker(_))), "the workers are out");
        run_clock(&mut app, 18.5, 0.1, 900);
        assert!(crew_now(&mut app).is_empty(), "everyone has gone by six");
    }

    #[test]
    fn the_save_comes_back_as_it_went_out() {
        let mut app = world();
        start_job(&mut app);
        app.world_mut().write_message(Saving);
        app.update();
        let plot = PLOTS[cellar()];
        assert!(app.world().resource::<SaveParts>().0.contains_key(KEY), "the build is put with the save");
        app.world_mut().resource_mut::<Yard>().save = Save::default();
        app.world_mut().write_message(Restored);
        app.update();
        let yard = app.world().resource::<Yard>();
        assert!(yard.save.owned(&plot), "the plot is still ours after loading");
        assert!(yard.save.plots[plot.id].job.is_some(), "the work is still under way");
    }
}
