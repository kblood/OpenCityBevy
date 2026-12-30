//! The Hacking app on the phone, and what its hacks do. The phone's menu is the cash machine's: `Menu` with its owner, `Pressed` for
//! the keys. Each connection runs while the world goes on. Its end is written as messages: crimes, alarms, and who should come
//! (`Summon`). Only the kit is saved.
//!
//! The root crate says what is installed (`Installed`) and opens the app (`Open`); this crate needs neither the economy nor the
//! missions. Watching a camera keeps the menu open as its controls. The picture itself is not drawn yet.

use crate::{
    cameras::{Camera, Notice as CameraNotice, next_in},
    city,
    gear::{Device, Kit, PLANT_PRICE, Short, Tool},
    puzzle::Arrow,
    session::{Breach, Outcome, Session, Told},
    target::{Act, Axis, Kind, Target},
    view,
    world::{self, What, World},
};
use bevy::prelude::*;
use oc_contract::*;

const KEY: &str = "hacking";
/// Metres from a camera within which the player is in its picture.
const SEES: f32 = 25.0;
/// Seconds a camera stays in view after a watch, when nothing else is done.
const WATCH: f32 = 180.0;
/// Radians a camera turns for one press.
const TURN: f32 = 0.35;
/// Metres from a plant's place within which a plant can be bought.
const PLANT_NEAR: f32 = 15.0;

pub struct HackingPlugin;
impl Plugin for HackingPlugin {
    fn build(&self, app: &mut App) {
        let town = resource_exists::<Town>;
        app.init_resource::<Hacks>()
            .init_resource::<Installed>()
            .add_message::<Open>()
            .add_message::<Summon>()
            .add_message::<HackDone>()
            .add_message::<Dirty>()
            .add_systems(Update, serve.after(Phase::Think).before(Phase::Move).run_if(town))
            .init_resource::<view::WatchView>()
            .add_message::<Hacked>()
            .add_systems(Update, announce.after(serve).run_if(town))
            .add_systems(Update, view::watch_view.after(serve).run_if(town))
            .add_systems(Update, saves.in_set(Phase::React).run_if(town));
    }
}

/// The phone's Hacking app was chosen. **The root crate writes it** from the app's `AppOpened`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Open;

/// Somebody must come: a keeper or a guard of a place, the owner of a car, a patrol, or the force. **Nothing answers it in this crate.**
#[derive(Message, Clone, Copy, Debug)]
pub struct Summon {
    pub told: Told,
    pub at: Vec3,
    pub target: u32,
}

/// A hack went in, and what it did to what. The root crate carries out what the world needs for a car, a crossing or a block of lamps
/// (`target` is the id of the target; for a car the root finds the car in [`Hacks::cars`]).
#[derive(Message, Clone, Copy, Debug)]
pub struct HackDone {
    pub target: u32,
    pub kind: Kind,
    pub act: Act,
    pub at: Vec3,
}

/// One thing installed in the city that can be hacked, with its name on the phone. A camera target carries its camera.
#[derive(Clone, Debug, PartialEq)]
pub struct Installation {
    pub target: Target,
    pub label: String,
    pub camera: Option<Camera>,
}

/// The installed targets. **The root crate writes it** once the town is there.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Installed(pub Vec<Installation>);

/// The player's hacking: the kit (saved), what is in force and cooling (not saved), the cameras and the connection in progress.
#[derive(Resource, Clone, Debug, Default)]
pub struct Hacks {
    pub kit: Kit,
    pub world: World,
    /// The cameras, copied from `Installed` the first time the app opens.
    pub cameras: Vec<Camera>,
    pub session: Option<Session>,
    /// The app is open on the phone.
    pub open: bool,
    /// The row chosen in the menu.
    pub chosen: usize,
    /// The camera being watched (its index in `cameras`), and the seconds the watch has left.
    pub watching: Option<(usize, f32)>,
    /// What the menu shows, row by row.
    pub rows: Vec<Row>,
    /// Counts the connections, for their seeds.
    pub seeds: u64,
    /// The things in reach that are not installed, and change: cars, crossings and cash machines near the player and the lamps of a
    /// block. **The root crate writes them** while the app is open or a connection runs; nothing is kept otherwise.
    pub street: Vec<Installation>,
    /// The cars in `street`, by target id, with the entity of each.
    pub cars: Vec<(u32, Entity)>,
    /// The places whose footage was wiped since the last picture taken there: nothing of it is told to anybody.
    pub wiped: Vec<u32>,
    /// The hacks that went in since the last frame; `announce` writes them as `Hacked`.
    pub landed: Vec<Hacked>,
}

/// What a row of the menu does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    Hack { target: u32, act: Act },
    Buy(Item),
    Close,
}

/// What the gear shop sells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Device(Device),
    Tool(Tool),
    Plant(u32),
}

fn act_label(act: Act) -> &'static str {
    match act {
        Act::Watch => "Watch",
        Act::Loop => "Put on loop",
        Act::Wipe => "Wipe the tape",
        Act::Unlock => "Unlock",
        Act::Lock => "Lock",
        Act::AlarmOff => "Alarm off",
        Act::Divert => "Alarm on, to draw them",
        Act::LightsOut => "Lights out",
        Act::GreenFor(Axis::NorthSouth) => "Green, north and south",
        Act::GreenFor(Axis::EastWest) => "Green, east and west",
        Act::AllRed => "All red",
        Act::Payout => "Take the cash",
        Act::Start => "Start the engine",
        Act::Lure => "Horn and lights",
        Act::OpenBoot => "Open the boot",
        Act::Stop => "Stop it",
    }
}

fn item_label(item: Item) -> (&'static str, i64) {
    match item {
        Item::Device(Device::Phone) => ("Phone", 0),
        Item::Device(Device::Handset) => ("field handset, reach 25 m", Device::Handset.price()),
        Item::Device(Device::Rig) => ("ruggedised rig, reach 60 m", Device::Rig.price()),
        Item::Tool(Tool::Doors) => ("software: doors and alarms", Tool::Doors.price()),
        Item::Tool(Tool::Cars) => ("software: cars", Tool::Cars.price()),
        Item::Tool(Tool::City) => ("software: the city", Tool::City.price()),
        Item::Plant(_) => ("network plant for this place", PLANT_PRICE),
    }
}

/// The installed things and the ones in reach, as one list.
fn all<'a>(hacks: &'a Hacks, installed: &'a Installed) -> impl Iterator<Item = &'a Installation> {
    installed.0.iter().chain(hacks.street.iter())
}

/// The thing with this target id, installed or in reach.
pub fn find<'a>(hacks: &'a Hacks, installed: &'a Installed, id: u32) -> Option<&'a Installation> {
    all(hacks, installed).find(|i| i.target.id == id)
}

/// The rows in reach from `at`, the gear still to buy, and a plant for each place near by.
pub fn rows(hacks: &Hacks, installed: &Installed, at: Vec3) -> Vec<Row> {
    let here = Vec2::new(at.x, at.z);
    let mut out = Vec::new();
    for inst in all(hacks, installed) {
        if hacks.kit.reaches(&inst.target, here.distance(Vec2::from(inst.target.at))).is_ok() {
            out.extend(inst.target.kind.acts().iter().map(|&act| Row::Hack { target: inst.target.id, act }));
        }
    }
    for device in [Device::Handset, Device::Rig] {
        let rig_ready = device != Device::Rig || hacks.kit.device == Some(Device::Handset);
        if device > hacks.kit.best() && rig_ready {
            out.push(Row::Buy(Item::Device(device)));
        }
    }
    for tool in [Tool::Doors, Tool::Cars, Tool::City] {
        if !hacks.kit.tools.contains(&tool) {
            out.push(Row::Buy(Item::Tool(tool)));
        }
    }
    for inst in &installed.0 {
        if let Some(place) = inst.target.place
            && here.distance(Vec2::from(inst.target.at)) <= PLANT_NEAR
            && !hacks.kit.plants.contains(&place)
            && !out.contains(&Row::Buy(Item::Plant(place)))
        {
            out.push(Row::Buy(Item::Plant(place)));
        }
    }
    out.push(Row::Close);
    out
}

fn row_text(row: &Row, hacks: &Hacks, installed: &Installed) -> MenuRow {
    match *row {
        Row::Hack { target, act } => {
            let Some(inst) = find(hacks, installed, target) else {
                return MenuRow { text: String::new(), right: String::new(), greyed: true };
            };
            let cooling = !hacks.world.ready(&inst.target, act);
            MenuRow {
                text: format!("{}: {}", inst.label, act_label(act)),
                right: if cooling { "cooling".into() } else { String::new() },
                greyed: cooling,
            }
        }
        Row::Buy(item) => {
            let (name, price) = item_label(item);
            MenuRow { text: format!("Buy {name}"), right: format!("${price}"), greyed: false }
        }
        Row::Close => MenuRow { text: "Put the phone away".into(), right: String::new(), greyed: false },
    }
}

/// Fills the menu with the rows from `hacks.rows`, and the note under them.
fn draw(hacks: &mut Hacks, installed: &Installed, at: Vec3, menu: &mut Menu, note: String) {
    hacks.rows = rows(hacks, installed, at);
    hacks.chosen = hacks.chosen.min(hacks.rows.len().saturating_sub(1));
    let note = if hacks.rows.len() <= 1 && note.is_empty() {
        "Nothing in reach from here. Stand nearer, or plant a box at a place.".into()
    } else {
        note
    };
    *menu = Menu {
        owner: KEY.into(),
        title: "Hacking".into(),
        rows: hacks.rows.iter().map(|r| row_text(r, hacks, installed)).collect(),
        chosen: hacks.chosen,
        note,
        beside: false,
    };
}

/// Whether the player stands where the camera's picture shows them: near, or in front of it.
pub fn sees_from(camera: &Camera, at: Vec3) -> bool {
    let c = Vec3::from_array(camera.at);
    let to = Vec2::new(at.x - c.x, at.z - c.z);
    let dist = to.length();
    if dist > SEES {
        return false;
    }
    let forward = Vec2::new(camera.yaw.sin(), camera.yaw.cos());
    dist < 3.0 || to.normalize_or_zero().dot(forward) > 0.5
}

fn arrow_word(arrow: Arrow) -> &'static str {
    match arrow {
        Arrow::Up => "UP",
        Arrow::Down => "DOWN",
        Arrow::Left => "LEFT",
        Arrow::Right => "RIGHT",
    }
}

/// Serves the phone's app and the connections. Ordered after the root crate's `nearby` pass, which fills [`Hacks::street`].
#[allow(clippy::too_many_arguments)]
pub fn serve(
    time: Res<Clock>,
    mut hacks: ResMut<Hacks>,
    installed: Res<Installed>,
    mut opens: MessageReader<Open>,
    player: Query<(Entity, &Body, &oc_contract::Act, Has<Seated>, Has<Dead>), With<Player>>,
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    mut wallet: ResMut<Wallet>,
    mut crimes: MessageWriter<Crime>,
    mut alarms: MessageWriter<Alarm>,
    mut summons: MessageWriter<Summon>,
    mut notice: MessageWriter<Notice>,
    (mut dirty, mut done): (MessageWriter<Dirty>, MessageWriter<HackDone>),
) {
    let opened = opens.read().count() > 0;
    let Ok((who, body, act, seated, dead)) = player.single() else { return };
    let able = !seated && !dead && !matches!(act, oc_contract::Act::Cuffed | oc_contract::Act::HandsUp | oc_contract::Act::Limp);
    let at = body.at;
    let dt = time.dt;

    // Nothing hacked and nothing open: this is all the work of a frame.
    if !opened && !hacks.open && hacks.session.is_none() && hacks.watching.is_none() && hacks.world.live.is_empty() {
        return;
    }
    if opened && able && pressed.focus == Focus::Game && menu.owner.is_empty() {
        open_app(&mut hacks, &installed, at, &mut menu, &mut pressed);
        return;
    }
    hacks.world.tick(dt);
    if !able {
        // Falling down or being taken ends the watch and any connection, which is carried out as it stands.
        hacks.watching = None;
        if let Some(mut session) = hacks.session.take() {
            let _ = session.leave();
            if let Some(report) = session.report() {
                carry_out(&report, &mut hacks, who, at, &mut crimes, &mut alarms, &mut summons, &mut notice, &mut dirty, &mut done);
            }
        }
        if hacks.open {
            close(&mut hacks, &mut menu, &mut pressed);
        }
        return;
    }

    if let Some(mut session) = hacks.session.take() {
        let finished = connection(
            &mut session,
            &time,
            &mut pressed,
            &mut menu,
            &mut hacks,
            who,
            at,
            &mut crimes,
            &mut alarms,
            &mut summons,
            &mut notice,
            &mut dirty,
            &mut done,
        );
        if !finished {
            hacks.session = Some(session);
        }
        return;
    }
    if hacks.watching.is_some() {
        watch(&mut hacks, &installed, at, dt, &mut menu, &mut pressed, &mut summons, &mut notice);
        return;
    }
    if !hacks.open || menu.owner != KEY {
        hacks.open = false;
        hacks.chosen = 0;
        return;
    }
    menu_keys(&mut hacks, &installed, at, &mut menu, &mut pressed, &mut wallet, &mut notice);
}

/// A connection in progress takes the keys: the arrows press, Back steps off. Its end is carried out at once.
#[allow(clippy::too_many_arguments)]
fn connection(
    session: &mut Session,
    time: &Clock,
    pressed: &mut Pressed,
    menu: &mut Menu,
    hacks: &mut Hacks,
    who: Entity,
    at: Vec3,
    crimes: &mut MessageWriter<Crime>,
    alarms: &mut MessageWriter<Alarm>,
    summons: &mut MessageWriter<Summon>,
    notice: &mut MessageWriter<Notice>,
    dirty: &mut MessageWriter<Dirty>,
    done: &mut MessageWriter<HackDone>,
) -> bool {
    let mut out = session.tick(time.dt);
    for (key, arrow) in [(Action::Up, Arrow::Up), (Action::Down, Arrow::Down), (Action::Left, Arrow::Left), (Action::Right, Arrow::Right)] {
        if out.is_none() && pressed.now(key) {
            out = session.press(arrow);
        }
    }
    if out.is_none() && pressed.now(Action::Back) {
        out = session.leave();
    }
    if out.is_some() {
        let report = session.report();
        if let Some(report) = report {
            carry_out(&report, hacks, who, at, crimes, alarms, summons, notice, dirty, done);
        }
        pressed.focus = if hacks.open { Focus::Menu } else { Focus::Game };
        if !hacks.open {
            *menu = Menu::default();
        }
        return true;
    }
    let (shown, note) = match session.puzzle() {
        Some(p) => {
            let done = p.progress();
            let words: Vec<String> = p
                .steps()
                .iter()
                .enumerate()
                .map(|(i, a)| match i {
                    _ if i < done => format!("({})", arrow_word(*a)),
                    _ if i == done => format!("[{}]", arrow_word(*a)),
                    _ => arrow_word(*a).to_string(),
                })
                .collect();
            let note = format!("Trace {:.0} %   ·   {:.1} s left   ·   Back: step off", session.trace.share() * 100.0, p.left());
            (words.join("  "), note)
        }
        None => ("Connecting...".to_string(), format!("Trace {:.0} %", session.trace.share() * 100.0)),
    };
    *menu = Menu {
        owner: KEY.into(),
        title: session.target.kind.title().into(),
        rows: vec![MenuRow { text: shown, right: String::new(), greyed: false }],
        chosen: 0,
        note,
        beside: false,
    };
    false
}

/// Watching a camera: the menu is its controls. Left and right turn it, Accept takes the next one in reach, Up puts it on loop,
/// Down wipes the tape, Back stops. Its picture is not drawn yet; the menu says what the camera sees of the player.
#[allow(clippy::too_many_arguments)]
fn watch(
    hacks: &mut Hacks,
    installed: &Installed,
    at: Vec3,
    dt: f32,
    menu: &mut Menu,
    pressed: &mut Pressed,
    summons: &mut MessageWriter<Summon>,
    notice: &mut MessageWriter<Notice>,
) {
    let Some((index, left)) = hacks.watching else { return };
    let left = left - dt;
    if left <= 0.0 || pressed.now(Action::Back) || index >= hacks.cameras.len() {
        hacks.watching = None;
        if hacks.open {
            hacks.open = false;
            hacks.chosen = 0;
        }
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        return;
    }
    hacks.watching = Some((index, left));
    let sees = sees_from(&hacks.cameras[index], at);
    if hacks.cameras[index].record(dt, sees, false) == Some(CameraNotice::Loop) {
        let target =
            installed.0.iter().find(|i| i.camera.as_ref().is_some_and(|c| c.id == hacks.cameras[index].id)).map_or(0, |i| i.target.id);
        summons.write(Summon { told: Told::Guard, at: Vec3::from_array(hacks.cameras[index].at), target });
    }
    if pressed.now(Action::Right) {
        hacks.cameras[index].turn(TURN);
    } else if pressed.now(Action::Left) {
        hacks.cameras[index].turn(-TURN);
    }
    if pressed.now(Action::Accept) {
        let here = hacks.cameras[index].id;
        let reach = hacks.kit.best().reach();
        let cams = hacks.cameras.clone();
        let near = |c: &Camera| Vec2::new(at.x, at.z).distance(Vec2::new(c.at[0], c.at[2])) <= reach;
        if let Some(next) = next_in(&cams, here, near) {
            hacks.watching = hacks.cameras.iter().position(|c| c.id == next).map(|i| (i, WATCH));
        }
    } else if pressed.now(Action::Up) {
        camera_act(hacks, installed, index, Act::Loop, at, pressed, notice);
    } else if pressed.now(Action::Down) {
        camera_act(hacks, installed, index, Act::Wipe, at, pressed, notice);
    }
    let Some((index, _)) = hacks.watching else { return };
    let c = &hacks.cameras[index];
    let note = format!(
        "{} · turned {:.0}° · {} · {:.0} s of you kept",
        if c.looped { "on loop" } else { "live" },
        c.yaw.to_degrees(),
        if c.has_looks() { "police could get a look" } else { "no looks" },
        c.kept
    );
    *menu = Menu {
        owner: KEY.into(),
        title: "Camera".into(),
        rows: vec![MenuRow { text: "Left/right turn · Accept next · Up loop · Down wipe".into(), right: String::new(), greyed: false }],
        chosen: 0,
        note,
        beside: false,
    };
}

/// The app's menu: Up and Down choose, Accept does the row, Back puts the phone away.
fn menu_keys(
    hacks: &mut Hacks,
    installed: &Installed,
    at: Vec3,
    menu: &mut Menu,
    pressed: &mut Pressed,
    wallet: &mut Wallet,
    notice: &mut MessageWriter<Notice>,
) {
    if pressed.now(Action::Back) {
        close(hacks, menu, pressed);
        return;
    }
    let n = hacks.rows.len().max(1);
    if pressed.now(Action::Down) || pressed.now(Action::Up) {
        hacks.chosen = (hacks.chosen + if pressed.now(Action::Down) { 1 } else { n - 1 }) % n;
        draw(hacks, installed, at, menu, String::new());
    } else if pressed.now(Action::Accept) {
        let Some(row) = hacks.rows.get(hacks.chosen).copied() else { return };
        match row {
            Row::Close => close(hacks, menu, pressed),
            Row::Buy(item) => {
                buy(hacks, item, wallet, notice);
                draw(hacks, installed, at, menu, String::new());
            }
            Row::Hack { target: id, act } => {
                let Some(target) = find(hacks, installed, id).map(|i| i.target) else { return };
                if !hacks.world.ready(&target, act) {
                    notice.write(Notice { text: "That is still cooling down.".into(), big: false, answer: true });
                    return;
                }
                start_session(hacks, target, act, pressed);
            }
        }
    }
}

/// Opens the app: the cameras are copied once, and the menu shows what is in reach.
fn open_app(hacks: &mut Hacks, installed: &Installed, at: Vec3, menu: &mut Menu, pressed: &mut Pressed) {
    hacks.open = true;
    if hacks.cameras.is_empty() {
        hacks.cameras = installed.0.iter().filter_map(|i| i.camera.clone()).collect();
    }
    hacks.chosen = 0;
    pressed.focus = Focus::Menu;
    pressed.just.clear();
    draw(hacks, installed, at, menu, String::new());
}

fn close(hacks: &mut Hacks, menu: &mut Menu, pressed: &mut Pressed) {
    hacks.open = false;
    hacks.chosen = 0;
    *menu = Menu::default();
    pressed.focus = Focus::Game;
    pressed.just.clear();
}

fn start_session(hacks: &mut Hacks, target: Target, act: Act, pressed: &mut Pressed) {
    hacks.seeds = hacks.seeds.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    if let Some(session) = Session::new(target, act, hacks.seeds ^ u64::from(target.id)) {
        hacks.session = Some(session);
        pressed.focus = Focus::Menu;
        pressed.just.clear();
    }
}

/// Starts a connection for Loop or Wipe on the camera at `index`, when the player is in reach of it.
fn camera_act(
    hacks: &mut Hacks,
    installed: &Installed,
    index: usize,
    act: Act,
    at: Vec3,
    pressed: &mut Pressed,
    notice: &mut MessageWriter<Notice>,
) {
    let id = hacks.cameras[index].id;
    let Some(inst) = installed.0.iter().find(|i| i.camera.as_ref().is_some_and(|c| c.id == id)) else { return };
    let target = inst.target;
    if !hacks.world.ready(&target, Act::Watch) {
        notice.write(Notice { text: "That camera is still cooling down.".into(), big: false, answer: true });
        return;
    }
    if hacks.kit.reaches(&target, Vec2::new(at.x, at.z).distance(Vec2::from(target.at))).is_err() {
        notice.write(Notice { text: "Too far from it to reach.".into(), big: false, answer: true });
        return;
    }
    start_session(hacks, target, act, pressed);
}

fn buy(hacks: &mut Hacks, item: Item, wallet: &mut Wallet, notice: &mut MessageWriter<Notice>) {
    let (_, price) = item_label(item);
    let funds = wallet.funds();
    let bought = match item {
        Item::Device(d) => hacks.kit.buy_device(d, funds).map(|_| ()),
        Item::Tool(t) => hacks.kit.buy_tool(t, funds).map(|_| ()),
        Item::Plant(p) => hacks.kit.buy_plant(p, funds).map(|_| ()),
    };
    let text = match bought {
        Ok(()) => {
            wallet.take(price);
            format!("Bought, ${price}. The parcel is left at the door.")
        }
        Err(Short::Money) => "Not enough in the pocket for that.".into(),
        Err(Short::Owned) => "You have that already.".into(),
        Err(Short::Order) => "A rig wants a handset first.".into(),
    };
    notice.write(Notice { text, big: false, answer: true });
}

/// Carries out the end of a connection: the world and the cameras change, crimes and alarms are written, and who must come is sent.
#[allow(clippy::too_many_arguments)]
fn carry_out(
    report: &crate::session::Report,
    hacks: &mut Hacks,
    who: Entity,
    at: Vec3,
    crimes: &mut MessageWriter<Crime>,
    alarms: &mut MessageWriter<Alarm>,
    summons: &mut MessageWriter<Summon>,
    notice: &mut MessageWriter<Notice>,
    dirty: &mut MessageWriter<Dirty>,
    done: &mut MessageWriter<HackDone>,
) {
    let target = report.target;
    let spot = Vec3::new(target.at[0], at.y, target.at[1]);
    let text = match report.outcome {
        Outcome::In => "Done.",
        Outcome::Out => "You step off. Nothing has changed.",
        Outcome::Traced => "Traced!",
    };
    notice.write(Notice { text: text.into(), big: false, answer: true });
    if report.outcome == Outcome::In {
        apply(hacks, &target, report.act, dirty);
        hacks.landed.push(Hacked { target: target.id, act: act_name(report.act) });
        // An alarm set off on purpose draws the police to the box, as a tripped one would.
        if report.act == Act::Divert {
            alarms.write(Alarm { at: spot, kind: AlarmKind::Siren, by: None, reach: 60.0 });
        }
        if report.act == Act::Watch {
            hacks.watching = hacks.cameras.iter().position(|c| c.id == target.id).map(|i| (i, WATCH));
        }
        // Lamps of a block are a change of their own: the street, not a building, and it lasts longer.
        let what = match (target.kind, report.act) {
            (Kind::Lamps, Act::LightsOut) => Some(What::DarkBlock),
            _ => world::effect(report.act),
        };
        if let Some(what) = what {
            hacks.world.begin(&target, what);
        }
        if world::effect(report.act).is_some() || matches!(report.act, Act::Payout | Act::Lock) {
            hacks.world.cool(&target, report.act);
        }
        done.write(HackDone { target: target.id, kind: target.kind, act: report.act, at: spot });
    }
    match report.breach {
        Breach::None => {}
        Breach::Burglary => {
            crimes.write(Crime { kind: CrimeKind::Burglary, by: who, victim: None, at: spot });
        }
        Breach::Robbery => {
            crimes.write(Crime { kind: CrimeKind::Robbery, by: who, victim: None, at: spot });
        }
        Breach::CarTheft => {
            crimes.write(Crime { kind: CrimeKind::CarTheft, by: who, victim: None, at: spot });
        }
        Breach::CarJacking => {
            crimes.write(Crime { kind: CrimeKind::CarJacking, by: who, victim: None, at: spot });
        }
    };
    for &told in &report.told {
        if told == Told::Police {
            alarms.write(Alarm { at: spot, kind: AlarmKind::Siren, by: None, reach: 60.0 });
        } else {
            summons.write(Summon { told, at: spot, target: target.id });
        }
    }
}

/// The act's name, as the missions write it (`oc_contract::HACK_ACTS`).
pub fn act_name(act: Act) -> &'static str {
    match act {
        Act::Watch => "watch",
        Act::Loop => "loop",
        Act::Wipe => "wipe",
        Act::Unlock => "unlock",
        Act::Lock => "lock",
        Act::AlarmOff => "alarm off",
        Act::Divert => "divert",
        Act::LightsOut => "lights out",
        Act::GreenFor(_) => "green",
        Act::AllRed => "all red",
        Act::Payout => "payout",
        Act::Start => "start",
        Act::Lure => "lure",
        Act::OpenBoot => "open boot",
        Act::Stop => "stop",
    }
}

/// Writes the hacks that went in as messages, the frame after they were carried out.
fn announce(mut hacks: ResMut<Hacks>, mut hacked: MessageWriter<Hacked>) {
    for h in std::mem::take(&mut hacks.landed) {
        hacked.write(h);
    }
}

/// What a finished act does to the player's own things: the cameras' footage, a door that locks again, and the cash machine's money,
/// which is crime money: it goes to the dirty purse, where the laundry takes it.
fn apply(hacks: &mut Hacks, target: &Target, act: Act, dirty: &mut MessageWriter<Dirty>) {
    match act {
        Act::Loop => {
            if let Some(c) = hacks.cameras.iter_mut().find(|c| c.id == target.id) {
                c.loop_on();
            }
        }
        Act::Wipe => {
            if let Some(c) = hacks.cameras.iter_mut().find(|c| c.id == target.id) {
                c.wipe();
            }
            if let Some(place) = target.place
                && !hacks.wiped.contains(&place)
            {
                hacks.wiped.push(place);
            }
        }
        Act::Payout => _ = dirty.write(Dirty { amount: city::payout(), why: "Cash machine".into() }),
        Act::Lock => hacks.world.shut(target.id, What::Unlocked),
        _ => {}
    }
}

/// The kit goes into the save; the rest starts again on each run.
fn saves(
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut parts: ResMut<SaveParts>,
    mut hacks: ResMut<Hacks>,
) {
    if saving.read().count() > 0
        && let Ok(value) = serde_json::to_value(&hacks.kit)
    {
        parts.0.insert(KEY.into(), value);
    }
    if restored.read().count() > 0 {
        hacks.kit = parts.0.get(KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    }
}

#[cfg(test)]
mod reopen_tests {
    use super::*;

    fn two_rows() -> Hacks {
        Hacks {
            rows: vec![Row::Close; 3],
            ..Default::default()
        }
    }

    #[test]
    fn reopening_the_app_starts_at_the_first_row() {
        let installed = Installed::default();
        let (mut hacks, mut menu, mut pressed) = (two_rows(), Menu::default(), Pressed::default());
        open_app(&mut hacks, &installed, Vec3::ZERO, &mut menu, &mut pressed);
        hacks.chosen = 2;
        draw(&mut hacks, &installed, Vec3::ZERO, &mut menu, String::new());
        assert_eq!(menu.chosen, 2);

        // Opened again while the last visit never closed: the cursor is at the top.
        open_app(&mut hacks, &installed, Vec3::ZERO, &mut menu, &mut pressed);
        assert_eq!(hacks.chosen, 0);
        assert_eq!(menu.chosen, 0);
    }

    #[test]
    fn closing_the_app_forgets_the_cursor() {
        let installed = Installed::default();
        let (mut hacks, mut menu, mut pressed) = (two_rows(), Menu::default(), Pressed::default());
        open_app(&mut hacks, &installed, Vec3::ZERO, &mut menu, &mut pressed);
        hacks.chosen = 1;
        close(&mut hacks, &mut menu, &mut pressed);
        assert_eq!(hacks.chosen, 0);
        assert!(!hacks.open);
    }
}
