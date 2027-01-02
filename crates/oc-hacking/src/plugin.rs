//! The Hacking app on the phone, and what its hacks do. The phone's menu is the cash machine's: `Menu` with its owner, `Pressed` for
//! the keys. Each connection runs while the world goes on. Its end is written as messages: crimes, alarms, and who should come
//! (`Summon`). Only the kit is saved.
//!
//! The root crate says what is installed (`Installed`) and opens the app (`Open`); this crate needs neither the economy nor the
//! missions. Watching a camera keeps the menu open as its controls. The picture itself is not drawn yet.

use crate::{
    cameras::{Camera, Notice as CameraNotice, next_in},
    city,
    gear::{Device, Kit, PLANT_PRICE, Refusal, Short, Tool},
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
/// How near a target must be for its greyed row to show in the menu, with the reason it cannot be used yet.
const LOCKED_NEAR: f32 = 40.0;

/// How far a held installation (see [`Hacks::held`]) stays in reach while it is in sight: the far end of the handset's reach.
pub const HELD_REACH: f32 = 60.0;

/// Whether the reach holds for the target at that distance: a held installation within [`HELD_REACH`] is in reach whatever the distance.
pub fn reach(hacks: &Hacks, target: &Target, distance: f32) -> Result<(), Refusal> {
    let distance = if hacks.held.contains(&target.id) && distance <= HELD_REACH { 0.0 } else { distance };
    hacks.kit.reaches(target, distance)
}

/// Why a hack cannot be done yet, as the right-hand word of a greyed row: short, so that the row fits the menu.
pub fn why_short(why: Refusal) -> String {
    match why {
        Refusal::TooHard => "buy gear".into(),
        Refusal::NoSoftware(need) => match [Tool::Doors, Tool::Cars, Tool::City].into_iter().find(|t| t.software() == need) {
            Some(Tool::Doors) => "buy doors".into(),
            Some(Tool::Cars) => "buy cars".into(),
            Some(Tool::City) => "buy city".into(),
            None => "buy software".into(),
        },
        Refusal::TooFar => "stand nearer".into(),
    }
}

/// Why a hack cannot be done yet, in the words of the menu: said when the row is chosen, with the full list of what the software does.
pub fn why_text(why: Refusal) -> String {
    match why {
        Refusal::TooHard => "needs better gear".into(),
        Refusal::NoSoftware(need) => {
            let tool = [Tool::Doors, Tool::Cars, Tool::City].into_iter().find(|t| t.software() == need);
            tool.map_or_else(|| "needs software".into(), |t| format!("needs {}", item_label(Item::Tool(t)).0))
        }
        Refusal::TooFar => "stand nearer".into(),
    }
}

pub struct HackingPlugin;
impl Plugin for HackingPlugin {
    fn build(&self, app: &mut App) {
        let town = resource_exists::<Town>;
        app.init_resource::<Hacks>()
            .init_resource::<Installed>()
            .add_message::<Open>()
            .add_message::<Summon>()
            .add_systems(Update, serve.after(Phase::Think).before(Phase::Move).run_if(town))
            .init_resource::<view::WatchView>()
            .init_resource::<view::Screen>()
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

/// Why a thing cannot be used at all for now, whatever the gear. Its row is greyed with the short reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// A car the player is near is not on the road with its driver at the wheel, so there is nothing to stop.
    NotOnRoad,
    /// The car is on the road, but more than the stop's reach away.
    Nearer,
    /// The car on the road is not the nearest one the player can stop.
    Another,
    /// A guest: the city is the host's, and the host decides what changes in it.
    HostOnly,
}

impl Blocked {
    /// The right-hand word of the row.
    pub fn short(self) -> &'static str {
        match self {
            Blocked::NotOnRoad => "not on road",
            Blocked::Nearer => "stand nearer",
            Blocked::Another => "another car",
            Blocked::HostOnly => "host only",
        }
    }

    /// What the player is told when they choose the row.
    pub fn long(self) -> &'static str {
        match self {
            Blocked::NotOnRoad => "Only a car on the road, with somebody at the wheel, can be stopped.",
            Blocked::Nearer => "Stand nearer to it: a car on the road can be stopped from within 30 m.",
            Blocked::Another => "Another car on the road is nearer: stop that one first.",
            Blocked::HostOnly => "Only the host can do that for now.",
        }
    }
}

/// The player's hacking: the kit (saved), what is in force and cooling (not saved), the cameras and the connection in progress.
#[derive(Resource, Clone, Debug, Default)]
pub struct Hacks {
    pub kit: Kit,
    /// The installations that cannot be used for now, and why: the first reason for an installation is the one shown.
    pub blocked: Vec<(u32, Blocked)>,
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
    /// The page of the app that is open.
    pub page: Page,
    /// The things the first page lists, nearest first, with their names. Fixed while that page is open.
    pub listed: Vec<(u32, String)>,
    /// The installations the list listed when it opened, that stay in reach out to [`HELD_REACH`] while they are in sight (the root
    /// crate keeps this up to date).
    pub held: Vec<u32>,
    /// Which way the player faces, on the ground: the row of the thing they look at comes first among the ready ones.
    pub facing: Vec2,
    /// Whether each act of each installed target was ready when the menu was last drawn: the list is drawn again when one changes.
    pub ready_shown: Vec<bool>,
    /// Counts the connections, for their seeds.
    pub seeds: u64,
    /// The places whose footage was wiped since the last picture taken there: nothing of it is told to anybody.
    pub wiped: Vec<u32>,
    /// The hacks that went in since the last frame; `announce` writes them as `Hacked`.
    pub landed: Vec<Hacked>,
}

/// The page of the app that is open: the things in reach, one thing's acts, or the shop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Page {
    /// The first page: the things in reach, nearest first.
    #[default]
    Things,
    /// One thing's acts, by its target id.
    Thing(u32),
    /// The gear for sale.
    Shop,
}

/// What a row of the menu does. A row names what it is by identity (a target id), never by its place in the list: the list is
/// made anew each time it is drawn, and a thing that drives by must not move the row under the cursor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    /// A thing of the first page.
    Thing {
        id: u32,
    },
    /// One act of the thing whose page is open.
    Act {
        id: u32,
        act: Act,
    },
    Buy(Item),
    /// Opens the shop's page.
    Shop,
    /// Back to the first page.
    Back,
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
        Act::Divert => "Alarm on: draw them",
        Act::LightsOut => "Lights out",
        Act::GreenFor(Axis::NorthSouth) => "Green north-south",
        Act::GreenFor(Axis::EastWest) => "Green east-west",
        Act::AllRed => "All red",
        Act::Payout => "Take the cash",
        Act::Start => "Start the engine",
        Act::Lure => "Horn and lights",
        Act::OpenBoot => "Open the boot",
        Act::Stop => "Stop it",
    }
}

/// What a shop row calls the item: short, so that the row fits the menu. `item_label` says in full what it does (the note).
fn item_short(item: Item) -> &'static str {
    match item {
        Item::Device(Device::Phone) => "Phone",
        Item::Device(Device::Handset) => "field handset",
        Item::Device(Device::Rig) => "ruggedised rig",
        Item::Tool(Tool::Doors) => "software: doors",
        Item::Tool(Tool::Cars) => "software: cars",
        Item::Tool(Tool::City) => "software: city",
        Item::Plant(_) => "network plant",
    }
}

fn item_label(item: Item) -> (&'static str, i64) {
    match item {
        Item::Device(Device::Phone) => ("Phone", 0),
        Item::Device(Device::Handset) => ("field handset, reach 25 m", Device::Handset.price()),
        Item::Device(Device::Rig) => ("ruggedised rig, reach 60 m", Device::Rig.price()),
        Item::Tool(Tool::Doors) => ("software: doors and alarms (doors, alarm boxes)", Tool::Doors.price()),
        Item::Tool(Tool::Cars) => ("software: cars (parked cars, engines, horns, boots, road stops)", Tool::Cars.price()),
        Item::Tool(Tool::City) => ("software: the city (street lamps, traffic lights, cash machines)", Tool::City.price()),
        Item::Plant(_) => ("network plant for this place", PLANT_PRICE),
    }
}

/// What the shop's software does, said under the rows (the rows say only the name).
const SHOP_NOTE: &str = "Software: doors and alarms (doors, alarm boxes). Cars: parked cars, engines, horns, boots, road stops. City: street lamps, traffic lights, cash machines.";

/// How many things the first page lists, nearest first.
const NEAREST: usize = 10;

/// How many fixtures (lamps, lights, cash machines, cameras, doors, alarms) the first page keeps, whatever the cars around them: a street
/// lamp or a crossing must not drop off the list because ten cars are nearer.
const FIXTURES: usize = 4;

/// Whether the kind is a car, which the first page lists by its nearest [`NEAREST`].
fn is_car(kind: Kind) -> bool {
    matches!(kind, Kind::ParkedCar | Kind::CarEngine | Kind::CarLure | Kind::CarBoot | Kind::CarStop)
}

/// The things near enough to be listed, nearest first, with their names: at most [`NEAREST`] cars and [`FIXTURES`] fixtures, in reach or
/// greyed.
fn near_ids(installed: &Installed, at: Vec3) -> Vec<(u32, String)> {
    let here = Vec2::new(at.x, at.z);
    let mut cars: Vec<(f32, u32)> = Vec::new();
    let mut fixtures: Vec<(f32, u32)> = Vec::new();
    for i in &installed.0 {
        let d = here.distance(Vec2::from(i.target.at));
        if d > LOCKED_NEAR {
            continue;
        }
        if is_car(i.target.kind) {
            cars.push((d, i.target.id));
        } else {
            fixtures.push((d, i.target.id));
        }
    }
    let by_distance = |a: &(f32, u32), b: &(f32, u32)| a.0.total_cmp(&b.0);
    cars.sort_by(by_distance);
    fixtures.sort_by(by_distance);
    let mut near: Vec<(f32, u32)> = cars.into_iter().take(NEAREST).chain(fixtures.into_iter().take(FIXTURES)).collect();
    near.sort_by(by_distance);
    // One row for each thing: a car is several installations (its parked acts, its horn, its boot) with one name and one place.
    let mut out: Vec<(u32, String)> = Vec::new();
    for (_, id) in near {
        let Some(inst) = thing(installed, id) else { continue };
        if out.iter().any(|(listed, _)| group_of(installed, id).contains(listed)) {
            continue;
        }
        out.push((id, inst.label.clone()));
    }
    out
}

/// The installations that are one thing on the phone: the same name at the same place (a car's parked acts, its horn and its boot).
fn group_of(installed: &Installed, id: u32) -> Vec<u32> {
    let Some(me) = thing(installed, id) else { return vec![id] };
    // The labels say what each installation is doing (`parked`, `engine off`), so the name is compared, not the whole label.
    let name = short_name(&me.label);
    installed.0.iter().filter(|i| short_name(&i.label) == name && i.target.at == me.target.at).map(|i| i.target.id).collect()
}

fn thing(installed: &Installed, id: u32) -> Option<&Installation> {
    installed.0.iter().find(|i| i.target.id == id)
}

/// The name of a thing: its own while it is installed, else the one it had when the page was opened.
fn name_of(hacks: &Hacks, installed: &Installed, id: u32) -> String {
    thing(installed, id)
        .map(|i| i.label.clone())
        .or_else(|| hacks.listed.iter().find(|(l, _)| *l == id).map(|(_, n)| n.clone()))
        .unwrap_or_default()
}

/// The longest name of a thing in reach on the first page, with its distance after it: a row holds about 38 characters of text and
/// right-hand column together at 960 by 540, and a row in reach has no reason in its right-hand column.
const LABEL_MAX: usize = 26;
/// The longest name of a thing out of reach: its reason sits in the right-hand column, which takes up to about 18 characters.
const LABEL_GREYED_MAX: usize = 20;
/// Widest text plus right-hand column of any row at 960x540 (see the width tests).
const MENU_WIDTH: usize = 38;

/// A greyed thing row: its name shortened so that name and reason together fit the menu width.
fn greyed_name(name: &str, right: &str) -> MenuRow {
    let room = MENU_WIDTH.saturating_sub(right.chars().count() + 1).clamp(8, LABEL_GREYED_MAX);
    MenuRow { text: fit(name, room), right: right.to_string(), greyed: true }
}

/// The short name of a thing for a row: its label before the first comma ("Bobbin city, on the road" is "Bobbin city").
/// The whole label is in the note when the row is chosen.
fn short_name(name: &str) -> &str {
    name.split(',').next().unwrap_or(name).trim()
}

/// The name cut to `max` characters, with an ellipsis when it is longer.
fn fit(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        name.to_string()
    } else {
        let head: String = name.chars().take(max - 1).collect();
        format!("{head}…")
    }
}

/// The gear the shop has for sale: the devices and software not yet bought, and a plant for each place near by.
fn shop_items(hacks: &Hacks, installed: &Installed, at: Vec3) -> Vec<Item> {
    let here = Vec2::new(at.x, at.z);
    let mut out = Vec::new();
    for device in [Device::Handset, Device::Rig] {
        let rig_ready = device != Device::Rig || hacks.kit.device == Some(Device::Handset);
        if device > hacks.kit.best() && rig_ready {
            out.push(Item::Device(device));
        }
    }
    for tool in [Tool::Doors, Tool::Cars, Tool::City] {
        if !hacks.kit.tools.contains(&tool) {
            out.push(Item::Tool(tool));
        }
    }
    for inst in &installed.0 {
        if let Some(place) = inst.target.place
            && here.distance(Vec2::from(inst.target.at)) <= PLANT_NEAR
            && !hacks.kit.plants.contains(&place)
            && !out.contains(&Item::Plant(place))
        {
            out.push(Item::Plant(place));
        }
    }
    out
}

/// The menu of the page that is open, as the phone draws it (for the HUD's measuring test).
pub fn menu_of(hacks: &mut Hacks, installed: &Installed, at: Vec3) -> Menu {
    let mut menu = Menu::default();
    draw(hacks, installed, at, &mut menu, String::new());
    menu
}

/// The rows of the page that is open. The first page lists the things it listed when it was opened, so nothing moves under
/// the cursor; a thing that has gone out of reach is still there, greyed.
pub fn rows(hacks: &Hacks, installed: &Installed, at: Vec3) -> Vec<Row> {
    let mut out = Vec::new();
    match hacks.page {
        Page::Things => {
            out.extend(hacks.listed.iter().map(|(id, _)| Row::Thing { id: *id }));
            out.push(Row::Shop);
        }
        Page::Thing(id) => {
            // The acts of every installation that is this thing, each act by the installation that takes it.
            for member in group_of(installed, id) {
                if let Some(inst) = thing(installed, member) {
                    out.extend(inst.target.kind.acts().iter().map(|&act| Row::Act { id: member, act }));
                }
            }
            out.push(Row::Back);
        }
        Page::Shop => {
            out.extend(shop_items(hacks, installed, at).into_iter().map(Row::Buy));
            out.push(Row::Back);
        }
    }
    out.push(Row::Close);
    out
}

/// Why the installation cannot be used at all, if it cannot.
pub fn blocked_by(hacks: &Hacks, id: u32) -> Option<Blocked> {
    hacks.blocked.iter().find(|(i, _)| *i == id).map(|(_, b)| *b)
}

fn row_text(row: &Row, hacks: &Hacks, installed: &Installed, at: Vec3) -> MenuRow {
    let here = Vec2::new(at.x, at.z);
    let plain = |text: String| MenuRow { text, right: String::new(), greyed: false };
    match *row {
        Row::Thing { id } => {
            let name = short_name(&name_of(hacks, installed, id)).to_string();
            match thing(installed, id) {
                Some(inst) => {
                    let dist = here.distance(Vec2::from(inst.target.at));
                    if let Some(b) = blocked_by(hacks, id) {
                        return greyed_name(&name, b.short());
                    }
                    match reach(hacks, &inst.target, dist) {
                        Ok(()) => {
                            MenuRow { text: format!("{} · {:.0} m", fit(&name, LABEL_MAX), dist), right: String::new(), greyed: false }
                        }
                        Err(Refusal::TooFar) => greyed_name(&name, "out of reach"),
                        Err(why) => greyed_name(&name, &why_short(why)),
                    }
                }
                // It has driven out of the list's reach: still listed, under its own name, greyed.
                None => greyed_name(&name, "out of reach"),
            }
        }
        Row::Act { id, act } => {
            let label = act_label(act).to_string();
            let Some(inst) = thing(installed, id) else {
                return MenuRow { text: label, right: "out of reach".into(), greyed: true };
            };
            if let Some(b) = blocked_by(hacks, id) {
                return greyed_name(&label, b.short());
            }
            match reach(hacks, &inst.target, here.distance(Vec2::from(inst.target.at))) {
                Err(Refusal::TooFar) => MenuRow { text: label, right: "out of reach".into(), greyed: true },
                Err(why) => greyed_name(&label, &why_short(why)),
                Ok(()) if !hacks.world.ready(&inst.target, act) => MenuRow { text: label, right: "cooling".into(), greyed: true },
                Ok(()) => plain(label),
            }
        }
        Row::Buy(item) => {
            let (_, price) = item_label(item);
            MenuRow { text: format!("Buy {}", item_short(item)), right: format!("${price}"), greyed: false }
        }
        Row::Shop => plain("Shop".into()),
        Row::Back => plain("Back".into()),
        Row::Close => plain("Put the phone away".into()),
    }
}

/// Fills the menu with the rows of the page that is open, and the note under them.
fn draw(hacks: &mut Hacks, installed: &Installed, at: Vec3, menu: &mut Menu, note: String) {
    hacks.rows = rows(hacks, installed, at);
    hacks.chosen = hacks.chosen.min(hacks.rows.len().saturating_sub(1));
    let (title, default_note) = match hacks.page {
        Page::Things => (
            "Hacking".to_string(),
            match hacks.rows.get(hacks.chosen) {
                _ if hacks.listed.is_empty() => "Nothing in reach from here. Stand nearer, or plant a box at a place.".to_string(),
                // The whole label of the row that is chosen, as its row shows only the short name.
                Some(Row::Thing { id }) => name_of(hacks, installed, *id),
                _ => String::new(),
            },
        ),
        Page::Thing(id) => (name_of(hacks, installed, id), String::new()),
        Page::Shop => ("Shop".to_string(), SHOP_NOTE.to_string()),
    };
    let note = if note.is_empty() { default_note } else { note };
    hacks.ready_shown = ready_now(hacks, installed);
    *menu = Menu {
        owner: KEY.into(),
        title,
        rows: hacks.rows.iter().map(|r| row_text(r, hacks, installed, at)).collect(),
        chosen: hacks.chosen,
        note,
        beside: false,
    };
}

/// Whether each act of each installed target is ready now, in the order of `installed`.
fn ready_now(hacks: &Hacks, installed: &Installed) -> Vec<bool> {
    installed.0.iter().flat_map(|i| i.target.kind.acts().iter().map(|&act| hacks.world.ready(&i.target, act))).collect()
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
) {
    let opened = opens.read().count() > 0;
    let Ok((who, body, act, seated, dead)) = player.single() else { return };
    let able = !seated && !dead && !matches!(act, oc_contract::Act::Cuffed | oc_contract::Act::HandsUp | oc_contract::Act::Limp);
    let at = body.at;
    let dt = time.dt;

    // The cooldowns run on while the phone is away, so the clock goes on before the early return.
    hacks.world.tick(dt);
    // Nothing hacked and nothing open: this is all the work of a frame.
    if !opened && !hacks.open && hacks.session.is_none() && hacks.watching.is_none() && hacks.world.live.is_empty() {
        return;
    }
    if opened && able && !hacks.open && pressed.focus == Focus::Game && menu.owner.is_empty() {
        open_app(&mut hacks, &installed, at, &mut menu, &mut pressed);
        return;
    }
    if !able {
        // Falling down or being taken ends the watch and any connection, which is carried out as it stands.
        hacks.watching = None;
        if let Some(mut session) = hacks.session.take() {
            let _ = session.leave();
            if let Some(report) = session.report() {
                carry_out(&report, &mut hacks, who, at, &mut wallet, &mut crimes, &mut alarms, &mut summons, &mut notice);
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
            &mut wallet,
            &mut crimes,
            &mut alarms,
            &mut summons,
            &mut notice,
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
        return;
    }
    // A cooldown that ran out, or began, while the list is open: the list is drawn again without a key.
    if ready_now(&hacks, &installed) != hacks.ready_shown {
        draw(&mut hacks, &installed, at, &mut menu, String::new());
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
    wallet: &mut Wallet,
    crimes: &mut MessageWriter<Crime>,
    alarms: &mut MessageWriter<Alarm>,
    summons: &mut MessageWriter<Summon>,
    notice: &mut MessageWriter<Notice>,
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
            carry_out(&report, hacks, who, at, wallet, crimes, alarms, summons, notice);
        }
        // A finished hack closes the app, so that its effect can be seen.
        if hacks.open {
            close(hacks, menu, pressed);
        } else {
            pressed.focus = Focus::Game;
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

/// The app's menu: Up and Down choose, Accept does the row, Back goes to the first page, and from there puts the phone away.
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
        if hacks.page == Page::Things {
            close(hacks, menu, pressed);
        } else {
            go(hacks, Page::Things, installed, at, menu);
        }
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
            Row::Back => go(hacks, Page::Things, installed, at, menu),
            Row::Shop => go(hacks, Page::Shop, installed, at, menu),
            Row::Thing { id } => go(hacks, Page::Thing(id), installed, at, menu),
            Row::Buy(item) => {
                buy(hacks, item, wallet, notice);
                draw(hacks, installed, at, menu, String::new());
            }
            Row::Act { id, act } => {
                let Some(inst) = thing(installed, id) else {
                    notice.write(Notice { text: "Out of reach.".into(), big: false, answer: true });
                    return;
                };
                let target = inst.target;
                if let Some(b) = blocked_by(hacks, id) {
                    notice.write(Notice { text: b.long().into(), big: false, answer: true });
                    return;
                }
                if let Err(why) = reach(hacks, &target, at_distance(&target, at)) {
                    let text = if why == Refusal::TooFar { "Out of reach.".to_string() } else { format!("Not yet: {}.", why_text(why)) };
                    notice.write(Notice { text, big: false, answer: true });
                    return;
                }
                if !hacks.world.ready(&target, act) {
                    notice.write(Notice { text: "That is still cooling down.".into(), big: false, answer: true });
                    return;
                }
                start_session(hacks, target, act, pressed);
            }
        }
    }
}

fn at_distance(target: &Target, at: Vec3) -> f32 {
    Vec2::new(at.x, at.z).distance(Vec2::from(target.at))
}

/// The things in reach as the first page lists them: those the player can act on now first, then the greyed ones, each nearest first.
fn listed_now(hacks: &Hacks, installed: &Installed, at: Vec3) -> Vec<(u32, String)> {
    let mut out = near_ids(installed, at);
    let here = Vec2::new(at.x, at.z);
    let ready = |id: u32| {
        blocked_by(hacks, id).is_none()
            && thing(installed, id).is_some_and(|inst| reach(hacks, &inst.target, here.distance(Vec2::from(inst.target.at))).is_ok())
    };
    // How squarely the thing is in front of the player: 1 is straight ahead, and a thing on the spot counts as straight ahead.
    let looked_at = |id: u32| {
        thing(installed, id).map_or(-1.0, |inst| {
            let to = Vec2::from(inst.target.at) - here;
            if to.length_squared() < 1e-6 { 1.0 } else { to.normalize().dot(hacks.facing.normalize_or_zero()) }
        })
    };
    // Stable, so that the nearest still comes first among those that are equally ready and looked at.
    out.sort_by(|(a, _), (b, _)| (!ready(*a)).cmp(&!ready(*b)).then(looked_at(*b).total_cmp(&looked_at(*a))));
    out
}

/// Shows a page of the app. The first page lists the things in reach again, nearest first.
fn go(hacks: &mut Hacks, page: Page, installed: &Installed, at: Vec3, menu: &mut Menu) {
    if page == Page::Things {
        hacks.listed = listed_now(hacks, installed, at);
    }
    hacks.page = page;
    hacks.chosen = 0;
    draw(hacks, installed, at, menu, String::new());
}

/// Opens the app: the cameras are copied once, and the first page lists the things in reach.
fn open_app(hacks: &mut Hacks, installed: &Installed, at: Vec3, menu: &mut Menu, pressed: &mut Pressed) {
    hacks.open = true;
    if hacks.cameras.is_empty() {
        hacks.cameras = installed.0.iter().filter_map(|i| i.camera.clone()).collect();
    }
    hacks.page = Page::Things;
    hacks.listed = listed_now(hacks, installed, at);
    hacks.chosen = 0;
    pressed.focus = Focus::Menu;
    pressed.just.clear();
    draw(hacks, installed, at, menu, String::new());
}

fn close(hacks: &mut Hacks, menu: &mut Menu, pressed: &mut Pressed) {
    hacks.open = false;
    hacks.page = Page::Things;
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
    if !hacks.world.ready(&target, act) {
        notice.write(Notice { text: "That camera is still cooling down.".into(), big: false, answer: true });
        return;
    }
    if reach(hacks, &target, Vec2::new(at.x, at.z).distance(Vec2::from(target.at))).is_err() {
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
    wallet: &mut Wallet,
    crimes: &mut MessageWriter<Crime>,
    alarms: &mut MessageWriter<Alarm>,
    summons: &mut MessageWriter<Summon>,
    notice: &mut MessageWriter<Notice>,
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
        apply(hacks, &target, report.act, wallet);
        hacks.landed.push(Hacked { target: target.id, act: act_name(report.act) });
        // An alarm set off on purpose draws the police to the box, as a tripped one would.
        if report.act == Act::Divert {
            alarms.write(Alarm { at: spot, kind: AlarmKind::Siren, by: None, reach: 60.0 });
        }
        if report.act == Act::Watch {
            hacks.watching = hacks.cameras.iter().position(|c| c.id == target.id).map(|i| (i, WATCH));
        }
        world::land(&mut hacks.world, &target, report.act);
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
    };
    for &told in &report.told {
        if told == Told::Police {
            alarms.write(Alarm { at: spot, kind: AlarmKind::Siren, by: None, reach: 60.0 });
        } else {
            summons.write(Summon { told, at: spot, target: target.id });
        }
    }
}

/// What a finished act does to the player's own things: the cameras' footage, a door that locks again, the cash machine's money.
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

/// Writes the hacks that went in as messages, in the frame they were carried out: `landed` in the glue reads them after this.
pub fn announce(mut hacks: ResMut<Hacks>, mut hacked: MessageWriter<Hacked>) {
    for h in std::mem::take(&mut hacks.landed) {
        hacked.write(h);
    }
}

fn apply(hacks: &mut Hacks, target: &Target, act: Act, wallet: &mut Wallet) {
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
        Act::Payout => wallet.cash += city::payout(),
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
mod menu_tests {
    use super::*;
    fn thing_at(id: u32, kind: Kind, x: f32) -> Installation {
        Installation { target: Target::new(id, kind, 1, None, [x, 0.0]), label: format!("Thing {id}"), camera: None }
    }

    fn installed(n: u32) -> Installed {
        Installed((1..=n).map(|i| thing_at(i, Kind::Lights, i as f32)).collect())
    }

    #[test]
    fn the_first_page_lists_the_nearest_ten_cars_and_four_fixtures() {
        let inst = installed(25);
        let ids: Vec<u32> = near_ids(&inst, Vec3::ZERO).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids.len(), FIXTURES, "these are fixtures: only four of them");
        assert_eq!(ids[0], 1, "nearest first");
        assert!(ids.windows(2).all(|w| w[0] < w[1]), "ordered by distance");
        let cars = Installed((1..=25).map(|i| thing_at(i, Kind::ParkedCar, i as f32)).collect());
        assert_eq!(near_ids(&cars, Vec3::ZERO).len(), NEAREST);
    }

    #[test]
    fn a_car_is_one_row_with_the_acts_of_all_its_installations() {
        let mut hacks = Hacks::default();
        let car = |id: u32, kind: Kind| Installation {
            target: Target::new(id, kind, 1, None, [5.0, 0.0]),
            label: "Mote hatch, parked".into(),
            camera: None,
        };
        let inst = Installed(vec![car(10, Kind::ParkedCar), car(11, Kind::CarLure), car(12, Kind::CarBoot)]);
        assert_eq!(near_ids(&inst, Vec3::ZERO).len(), 1, "one row for the car");
        hacks.page = Page::Thing(10);
        let rows = rows(&hacks, &inst, Vec3::ZERO);
        assert!(rows.contains(&Row::Act { id: 11, act: Act::Lure }), "the horn is on the car's page");
        assert!(rows.contains(&Row::Act { id: 12, act: Act::OpenBoot }), "the boot is on the car's page");
        assert!(rows.contains(&Row::Act { id: 10, act: Act::Unlock }), "the unlock is on the car's page");
    }

    #[test]
    fn a_lamp_behind_ten_cars_is_still_listed() {
        let mut things: Vec<Installation> = (1..=12).map(|i| thing_at(i, Kind::ParkedCar, i as f32)).collect();
        things.push(thing_at(99, Kind::Lamps, 20.0));
        let ids: Vec<u32> = near_ids(&Installed(things), Vec3::ZERO).into_iter().map(|(id, _)| id).collect();
        assert!(ids.contains(&99), "the street lamp is listed: {ids:?}");
        assert_eq!(ids.len(), NEAREST + 1);
    }

    #[test]
    fn a_cars_engine_is_on_its_own_page_with_its_parked_acts() {
        // One car, with its parked acts and its engine: one row, and the page of that row offers the engine's start.
        let car = |id: u32, label: &str| Installation {
            target: Target::new(id, Kind::ParkedCar, 1, None, [5.0, 0.0]),
            label: label.into(),
            camera: None,
        };
        let mut engine = car(2, "Mote hatch, engine off");
        engine.target.kind = Kind::CarEngine;
        let inst = Installed(vec![car(1, "Mote hatch, parked"), engine]);
        assert_eq!(group_of(&inst, 1), vec![1, 2], "the engine belongs to the car");
        let listed: Vec<u32> = near_ids(&inst, Vec3::ZERO).into_iter().map(|(id, _)| id).collect();
        assert_eq!(listed, vec![1], "one row for the car");
    }

    #[test]
    fn a_car_listed_at_open_stays_in_reach_out_to_sixty_metres_while_it_is_in_sight() {
        let mut hacks = Hacks { kit: crate::gear::Kit::new(), ..Hacks::default() };
        let car = Target::new(7, Kind::Lights, 1, None, [45.0, 0.0]);
        // The phone reaches eight metres: a car at 45 m is out of reach unless it is held.
        assert_eq!(reach(&hacks, &car, 45.0), Err(Refusal::TooFar));
        hacks.held = vec![7];
        assert_eq!(reach(&hacks, &car, 45.0), Ok(()), "held and in sight: in reach");
        assert_eq!(reach(&hacks, &car, HELD_REACH + 1.0), Err(Refusal::TooFar), "past sixty metres it is not");
        hacks.held.clear();
        assert_eq!(reach(&hacks, &car, 45.0), Err(Refusal::TooFar), "not held any more: out of reach again");
    }

    #[test]
    fn the_thing_the_player_looks_at_is_listed_first_among_the_ready() {
        let hacks = Hacks { kit: crate::gear::Kit::new(), facing: Vec2::new(0.0, 1.0), ..Hacks::default() };
        // Thing 2 is nearer, at the side; thing 1 is further, straight ahead. Both are in reach.
        let inst = Installed(vec![
            Installation { target: Target::new(1, Kind::Lights, 1, None, [0.0, 6.0]), label: "Ahead".into(), camera: None },
            Installation { target: Target::new(2, Kind::Lights, 1, None, [5.0, 0.0]), label: "Side".into(), camera: None },
        ]);
        let order: Vec<u32> = listed_now(&hacks, &inst, Vec3::ZERO).into_iter().map(|(id, _)| id).collect();
        assert_eq!(order, vec![1, 2], "the one looked at comes first");
    }

    #[test]
    fn a_thing_out_of_reach_is_greyed_and_the_rows_do_not_move() {
        let mut hacks = Hacks::default();
        let mut inst = installed(3);
        open_for_test(&mut hacks, &inst);
        let before: Vec<u32> = hacks.listed.iter().map(|(id, _)| *id).collect();
        // Thing 1 drives away: it must stay on the list, greyed, and the other rows keep their order.
        inst.0[0].target.at = [500.0, 0.0];
        draw(&mut hacks, &inst, Vec3::ZERO, &mut Menu::default(), String::new());
        let now: Vec<u32> = hacks.listed.iter().map(|(id, _)| *id).collect();
        assert_eq!(now, before, "the list is fixed while the page is open");
        assert_eq!(hacks.rows[0], Row::Thing { id: 1 });
    }

    #[test]
    fn a_blocked_thing_is_greyed_with_its_reason_and_its_acts_say_so() {
        let mut hacks = Hacks::default();
        let inst = installed(2);
        open_for_test(&mut hacks, &inst);
        hacks.blocked = vec![(1, Blocked::HostOnly), (2, Blocked::NotOnRoad)];
        let act = Kind::Lights.acts()[0];
        let first = row_text(&Row::Thing { id: 1 }, &hacks, &inst, Vec3::ZERO);
        assert!(first.greyed && first.right == "host only", "a guest sees why: {first:?}");
        let second = row_text(&Row::Act { id: 2, act }, &hacks, &inst, Vec3::ZERO);
        assert!(second.greyed && second.right == "not on road", "{second:?}");
        assert_eq!(blocked_by(&hacks, 1), Some(Blocked::HostOnly));
        assert_eq!(blocked_by(&hacks, 3), None, "only the listed things are blocked");
        // Blocked is said in full when the row is chosen, and is never the gear or the reach.
        assert!(Blocked::HostOnly.long().contains("host"));
        assert!(Blocked::NotOnRoad.long().contains("on the road"));
    }

    #[test]
    fn the_thing_page_lists_its_acts_by_id() {
        let mut hacks = Hacks::default();
        let inst = installed(2);
        hacks.page = Page::Thing(2);
        let rows = rows(&hacks, &inst, Vec3::ZERO);
        assert!(rows.iter().any(|r| matches!(r, Row::Act { id: 2, .. })));
        assert!(rows.iter().all(|r| !matches!(r, Row::Act { id: 1, .. })));
        assert_eq!(rows.last(), Some(&Row::Close));
    }

    /// Every row of every page: its text and its right-hand column together fit one row at 960 by 540 (about 38 characters).
    #[test]
    fn no_row_of_any_page_is_wider_than_the_menu() {
        let mut hacks = Hacks::default();
        let mut things: Vec<Installation> = (1..=12)
            .map(|i| Installation {
                target: Target::new(i, Kind::ParkedCar, 1, None, [i as f32 * 3.0, 0.0]),
                label: format!("Very long car name number {i}, parked on the road"),
                camera: None,
            })
            .collect();
        things.push(Installation {
            target: Target::new(40, Kind::Alarm, 2, Some(1), [1.0, 0.0]),
            label: "Quay Credit Bank alarm box with a long name".into(),
            camera: None,
        });
        let inst = Installed(things);
        open_for_test(&mut hacks, &inst);
        for page in [Page::Things, Page::Thing(1), Page::Thing(40), Page::Shop] {
            hacks.page = page;
            let mut menu = Menu::default();
            draw(&mut hacks, &inst, Vec3::ZERO, &mut menu, String::new());
            for row in &menu.rows {
                let width = row.text.chars().count() + row.right.chars().count();
                assert!(width <= 38, "{page:?}: '{}' + '{}' is {width} characters", row.text, row.right);
            }
        }
    }

    #[test]
    fn every_label_fits_the_page_at_960_by_540() {
        // The menu is about 300 px wide at 960x540: about 36 characters of text and 20 of the right-hand column.
        let mut hacks = Hacks::default();
        let inst = Installed(vec![Installation {
            target: Target::new(9, Kind::Lights, 1, None, [1.0, 0.0]),
            label: "Traffic lights at the very long junction by the quay".into(),
            camera: None,
        }]);
        hacks.listed = vec![(9, "Traffic lights at the very long junction by the quay".into())];
        draw(&mut hacks, &inst, Vec3::ZERO, &mut Menu::default(), String::new());
        let mut menu = Menu::default();
        draw(&mut hacks, &inst, Vec3::ZERO, &mut menu, String::new());
        for row in &menu.rows {
            assert!(row.text.chars().count() + row.right.chars().count() <= 38, "row too long: {} {}", row.text, row.right);
        }
    }

    #[test]
    fn a_thing_that_leaves_the_list_keeps_its_name_and_is_greyed() {
        let mut hacks = Hacks::default();
        let mut inst = installed(2);
        open_for_test(&mut hacks, &inst);
        inst.0.remove(0);
        draw(&mut hacks, &inst, Vec3::ZERO, &mut Menu::default(), String::new());
        let mut menu = Menu::default();
        draw(&mut hacks, &inst, Vec3::ZERO, &mut menu, String::new());
        assert!(menu.rows[0].text.starts_with("Thing 1"), "name kept: {}", menu.rows[0].text);
        assert!(menu.rows[0].greyed);
    }

    fn open_for_test(hacks: &mut Hacks, inst: &Installed) {
        hacks.page = Page::Things;
        hacks.listed = near_ids(inst, Vec3::ZERO);
        hacks.chosen = 0;
        let mut menu = Menu::default();
        draw(hacks, inst, Vec3::ZERO, &mut menu, String::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::target::Kind;

    /// The systems of this plugin alone, with the messages and resources that `serve` reads and writes, and one player who walks.
    fn app(target: Target) -> App {
        let mut app = App::new();
        app.init_resource::<Hacks>()
            .insert_resource(Installed(vec![Installation { target, label: "bank alarm".into(), camera: None }]))
            .insert_resource(Clock { dt: 0.1, ..default() })
            .init_resource::<Menu>()
            .init_resource::<Pressed>()
            .init_resource::<Wallet>()
            .add_message::<Open>()
            .add_message::<Summon>()
            .add_message::<Crime>()
            .add_message::<Alarm>()
            .add_message::<Notice>()
            .add_systems(Update, serve);
        app.world_mut().spawn((Player, Body::default(), oc_contract::Act::Move));
        app
    }

    fn alarm() -> Target {
        Target::new(7, Kind::Alarm, 1, Some(1), [0.0, 0.0])
    }

    /// A finished connection puts the phone away with nobody pressing anything, so that its effect can be seen.
    #[test]
    fn a_finished_connection_puts_the_phone_away() {
        let mut app = app(alarm());
        {
            let mut hacks = app.world_mut().resource_mut::<Hacks>();
            hacks.open = true;
            hacks.session = Session::new(alarm(), Act::AlarmOff, 1);
        }
        app.world_mut().resource_mut::<Pressed>().focus = Focus::Menu;
        app.world_mut().resource_mut::<Pressed>().just = vec![Action::Back];
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
        app.update();
        let hacks = app.world().resource::<Hacks>();
        assert!(hacks.session.is_none());
        assert!(!hacks.open, "the app is closed");
        assert!(app.world().resource::<Menu>().owner.is_empty(), "the phone is put away");
    }

    /// The cooldown counts while the phone is away: once it is over, the target is ready, with the app closed.
    #[test]
    fn a_cooldown_runs_on_while_the_phone_is_away() {
        let mut app = app(alarm());
        app.world_mut().resource_mut::<Hacks>().world.ready_at.insert(crate::world::cooling_key(&alarm(), Act::AlarmOff), 5.0);
        for _ in 0..60 {
            app.update();
        }
        assert!(app.world().resource::<Hacks>().world.ready(&alarm(), Act::AlarmOff));
    }

    /// A cooldown that runs out while the list is open is drawn without a key: the list's shown states change to ready.
    #[test]
    fn the_list_is_drawn_again_when_a_cooldown_runs_out_while_it_is_open() {
        let mut app = app(alarm());
        {
            let mut hacks = app.world_mut().resource_mut::<Hacks>();
            hacks.open = true;
            hacks.world.ready_at.insert(crate::world::cooling_key(&alarm(), Act::AlarmOff), 2.0);
        }
        app.world_mut().resource_mut::<Menu>().owner = KEY.into();
        app.world_mut().resource_mut::<Pressed>().focus = Focus::Menu;
        app.update();
        assert!(app.world().resource::<Hacks>().ready_shown.contains(&false));
        for _ in 0..30 {
            app.update();
        }
        assert!(!app.world().resource::<Hacks>().ready_shown.contains(&false));
    }
}
