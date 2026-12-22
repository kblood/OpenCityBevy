//! Joins the rules to the game: devices into [`Pressed`] in `Phase::Input`, everything on the screen in `Phase::Show`.

use crate::{
    bindings::{Bindings, CAR, Did, FOOT, MENU, Side},
    canvas::{AMBER, Area, BLUE, Canvas, DIM, FAINT, RED, WHITE},
    city_map::{CityMap, NORTH},
    devices::Devices,
    feed::{Feed, Rank, Repeat},
    finder::FinderShown,
    gps::{Gps, Roads},
    pages::{Desk, Do, Look, MapShown, MapView, Nav, Page, Pages, Row, Sheet, draw_down, draw_loading},
    settings::{self, Settings},
    tips::{HINT, Moment, Tips},
    view::{
        self, Aim, BarShown, Dash, FlightShown, GoalShown, Gun, Icon, Mark, Places, ROUTE_GOAL, ROUTE_MARKER, Search, Shown, SmallMap,
        SmallMapInput, Stars, TipShown, Vitals, clock, dollars, map_radius, sixteenth,
    },
    wants::*,
};
use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::PrimaryWindow,
};
use oc_contract::*;
use std::collections::BTreeSet;

/// Add it after Bevy's own plugins (it makes an image) and after core has registered the contract's messages.
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SettingsFile>();
        let (settings, bindings) = match &app.world().resource::<SettingsFile>().0 {
            None => Default::default(),
            Some(path) => {
                let (settings, bindings, problems) = settings::read(path);
                for p in problems {
                    warn!("settings: {p}");
                }
                (settings, bindings)
            }
        };
        let size = UVec2::new(640, 360);
        let image = app.world_mut().resource_mut::<Assets<Image>>().add(blank(size));
        app.insert_resource(settings)
            .insert_resource(bindings)
            .insert_resource(HudPicture { image, size, dot: 1.0 })
            .init_resource::<Loading>()
            .init_resource::<AtTitle>()
            .init_resource::<SaveBook>()
            .init_resource::<Suspicion>()
            .init_resource::<Bars>()
            .init_resource::<Curtain>()
            .init_resource::<OnAir>()
            .init_resource::<Flight>()
            .init_resource::<OnPad>()
            .init_resource::<Marker>()
            .init_resource::<Swims>()
            .init_resource::<Record>()
            .init_resource::<Wheel>()
            .init_resource::<Scope>()
            .init_resource::<Veil>()
            .init_resource::<GameCard>()
            .init_resource::<Chart>()
            .init_resource::<Mirror>()
            .init_resource::<MenuPicture>()
            .init_resource::<Finder>()
            .init_resource::<PhotoMode>()
            .init_resource::<Hud>()
            .add_message::<NewGame>()
            .add_message::<LoadSlot>()
            .add_message::<SetMarker>()
            .add_systems(Update, input.in_set(Phase::Input))
            .add_systems(
                Update,
                (load_city.run_if(resource_exists::<Town>), remember, listen, set_marker, show).chain().in_set(Phase::Show),
            );
    }
}

fn blank(size: UVec2) -> Image {
    let extent = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let dots = vec![0; (size.x * size.y * 4) as usize];
    let usage = RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD;
    let mut image = Image::new(extent, TextureDimension::D2, dots, TextureFormat::Rgba8UnormSrgb, usage);
    image.sampler = bevy::image::ImageSampler::nearest();
    image
}

/// What the picture shows at the moment.
#[derive(Debug, PartialEq)]
enum Screen {
    Nothing,
    /// In dots of the bar.
    Loading(u8),
    Sheet(Sheet),
    Map(Box<MapShown>),
    Down {
        arrested: bool,
        step: u8,
    },
    /// A picture of a game's own, with its heading, its help and its hint.
    Cabinet(Drawing, [String; 3]),
    Play(Box<Shown>),
    Finder(Box<FinderShown>),
}

/// Where pain came from, how strong, and how long it still shows.
struct Pain {
    from: Vec2,
    strength: f32,
    left: f32,
}
const PAIN: f32 = 1.2;

#[derive(Resource, Default)]
struct Hud {
    pages: Pages,
    feed: Feed,
    tips: Tips,
    gps: Gps,
    city: CityMap,
    roads: Roads,

    devices: Devices,
    did: Did,
    held: Vec<&'static str>,
    was_menu: bool,
    repeat: Repeat,
    cursor: Option<(i32, i32)>,
    /// Where the mouse went down on the map, and whether it moved since.
    drag: Option<((i32, i32), bool)>,

    canvas: Canvas,
    screen: Option<Screen>,

    /// Weapons that had rounds at some time; the others show no count.
    guns: BTreeSet<String>,
    bloom: f32,
    hit: f32,
    kill: f32,
    flash: f32,
    pains: Vec<Pain>,
    arrested: f32,
    dead: f32,
    radio: OnAir,
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

// ---- input --------------------------------------------------------------------------------------------------------------

/// Radians for one pixel of the mouse and one second of the stick at normal speed.
const MOUSE: f32 = 0.0025;
const STICK: Vec2 = Vec2::new(2.6, 1.82);

#[derive(SystemParam)]
struct Hands<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    scroll: Res<'w, AccumulatedMouseScroll>,
    pads: Query<'w, 's, &'static Gamepad>,
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    mirror: Res<'w, Mirror>,
    wheel: Res<'w, Wheel>,
}

#[derive(SystemParam)]
struct Orders<'w> {
    title: ResMut<'w, AtTitle>,
    file: Res<'w, SettingsFile>,
    book: Res<'w, SaveBook>,
    record: Res<'w, Record>,
    new_game: MessageWriter<'w, NewGame>,
    slot: MessageWriter<'w, LoadSlot>,
    save: MessageWriter<'w, SaveRequest>,
    sound: MessageWriter<'w, PlaySound>,
    exit: MessageWriter<'w, AppExit>,
    photo: ResMut<'w, PhotoMode>,
    picture: Res<'w, MenuPicture>,
    real: Res<'w, Time<Real>>,
}
impl Orders<'_> {
    fn click(&mut self, name: &str) {
        self.sound.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 });
    }
}

fn input(
    hands: Hands,
    mut orders: Orders,
    picture: Res<HudPicture>,
    loading: Res<Loading>,
    player: Query<(&Body, Has<Seated>), With<Player>>,
    wallet: Option<Res<Wallet>>,
    mut menu: ResMut<Menu>,
    mut pad: ResMut<OnPad>,
    mut settings: ResMut<Settings>,
    mut bindings: ResMut<Bindings>,
    mut pressed: ResMut<Pressed>,
    mut hud: ResMut<Hud>,
) {
    let hud = &mut *hud;
    // The game's own time stands still in a pause, and held keys must not.
    let dt = orders.real.delta_secs().min(0.1);
    if let Some(side) = hud.devices.read(&hands.keys, &hands.buttons, hands.motion.delta, hands.scroll.delta.y, hands.pads.iter()) {
        pad.set_if_neq(OnPad(side == Side::Pad));
    }
    pressed.down.clear();
    pressed.just.clear();
    (pressed.step, pressed.look) = (Vec2::ZERO, Vec2::ZERO);

    if orders.record.is_changed() {
        hud.pages.record.clone_from(&orders.record.0);
    }
    let ready = loading.0 >= 1.0;
    if orders.title.0 && ready && hud.pages.open().is_none() {
        hud.pages.show(Page::Title);
    }
    if orders.photo.on && ready && !orders.title.0 {
        let photo = aim_photo(hud, &hands, &settings, dt);
        pressed.focus = Focus::Paused;
        if !photo.on {
            hud.pages.after_photo();
            hud.was_menu = false;
            orders.click("menu.choose");
        }
        orders.photo.set_if_neq(photo);
        return;
    }
    orders.photo.set_if_neq(PhotoMode::default());
    let own = hud.pages.open().is_some() || !ready;
    let theirs = !own && (pressed.focus == Focus::Menu || !menu.owner.is_empty());
    if (own || theirs) != hud.was_menu {
        hud.was_menu = own || theirs;
        hud.held = hud.devices.held();
        if hud.was_menu {
            hud.held.extend(hud.devices.stick_held());
        }
        hud.drag = None;
    }

    // The controls page waits for a key: nobody else gets it.
    if let Some(capture) = &mut hud.pages.capture {
        let caught = capture.step([&hud.devices.keys, &hud.devices.pad]);
        let mut desk = Desk {
            settings: settings.bypass_change_detection(),
            bindings: bindings.bypass_change_detection(),
            saves: &orders.book.slots,
            no_save: &orders.book.refuse,
        };
        let order = hud.pages.caught(caught, &mut desk);
        if hud.pages.capture.is_none() {
            hud.held = [hud.devices.keys.down.clone(), hud.devices.pad.down.clone()].concat();
        }
        if order.is_some() {
            bindings.set_changed();
            keep(&orders.file, &settings, &bindings);
        }
        return;
    }

    if own || theirs {
        hud.devices.stick_as_keys();
    }
    hud.devices.without(&mut hud.held);
    let (body, seated) = player.single().map_or((Body::default(), false), |(b, s)| (*b, s));
    let place = if own || theirs {
        MENU
    } else if seated {
        CAR
    } else {
        FOOT
    };
    bindings.bypass_change_detection().read(place, [&hud.devices.keys, &hud.devices.pad], &mut hud.did);
    if hud.did.now("full-screen") {
        settings.full_screen = !settings.full_screen;
        keep(&orders.file, &settings, &bindings);
    }

    let (w, h) = (picture.size.x as i32, picture.size.y as i32);
    let cursor = hands
        .window
        .single()
        .ok()
        .and_then(|w| w.physical_cursor_position())
        .map(|p| ((p.x / picture.dot.max(0.01)) as i32, (p.y / picture.dot.max(0.01)) as i32));
    let moved = cursor != hud.cursor;
    hud.cursor = cursor;

    if own || theirs {
        let held = ["up", "down", "less", "more"].into_iter().find(|id| hud.did.is(id));
        let step = if hud.repeat.step(held, dt) { held } else { None };
        let close = hud.did.now("pause") && !hud.did.now("cancel");
        if theirs {
            let sheet = menu_sheet(&menu, wallet.as_deref(), &orders.picture, &hands.mirror);
            let mut act = |a: Action| {
                pressed.down.push(a);
                pressed.just.push(a);
            };
            match step {
                Some("up") => act(Action::Up),
                Some("down") => act(Action::Down),
                Some("less") => act(Action::Left),
                Some("more") => act(Action::Right),
                _ => {}
            }
            if hud.did.now("accept") {
                act(Action::Accept);
            }
            if hud.did.now("cancel") || close {
                act(Action::Back);
            }
            // The mouse picks a row; a click is the same as the key.
            if let Some((row, _)) = cursor.and_then(|at| sheet.at(w, h, at)) {
                if moved || hud.did.now("click") {
                    menu.chosen = row;
                }
                if hud.did.now("click") {
                    act(Action::Accept);
                }
            }
            return;
        }
        pressed.focus = Focus::Paused;
        if !ready {
            return;
        }
        let mut order = None;
        if close {
            order = if hud.pages.open() == Some(Page::Title) { None } else { close_pages(&mut hud.pages, orders.title.0) };
        } else if hud.pages.open() == Some(Page::Map) {
            order = steer_map(hud, (w, h), cursor, dt);
        } else {
            let desk = &mut Desk {
                settings: settings.bypass_change_detection(),
                bindings: bindings.bypass_change_detection(),
                saves: &orders.book.slots,
                no_save: &orders.book.refuse,
            };
            let mut nav = match step {
                Some("up") => Some(Nav::Up),
                Some("down") => Some(Nav::Down),
                Some("less") => Some(Nav::Less),
                Some("more") => Some(Nav::More),
                _ if hud.did.now("accept") => Some(Nav::Accept),
                _ if hud.did.now("cancel") => Some(Nav::Cancel),
                _ if hud.did.now("clear") => Some(Nav::Clear),
                _ => None,
            };
            if let (Some(at), Some(sheet)) = (cursor, hud.pages.sheet(desk)) {
                let click = hud.did.now("click");
                if let Some((row, column, by_click)) = sheet.click(w, h, at).filter(|_| moved || click) {
                    hud.pages.point(row, column);
                    nav = if click { Some(by_click) } else { nav };
                }
            }
            if let Some(nav) = nav {
                order = hud.pages.press(nav, desk);
                let name = if matches!(nav, Nav::Up | Nav::Down) { "menu.move" } else { "menu.choose" };
                orders.click(name);
            }
            if hud.pages.open() == Some(Page::Map) {
                hud.pages.map.centre = flat(body.at);
            }
        }
        if order == Some(Do::Changed) {
            settings.set_changed();
            bindings.set_changed();
            keep(&orders.file, &settings, &bindings);
        } else if let Some(order) = order {
            carry_out(order, hud, &mut orders);
        }
        if hud.pages.open().is_none() && !orders.photo.on {
            pressed.focus = Focus::Game;
        }
        return;
    }

    if pressed.focus == Focus::Paused {
        pressed.focus = Focus::Game;
    }
    let did = &hud.did;
    for (id, action) in ACTIONS {
        if did.is(id) && !pressed.down.contains(&action) {
            pressed.down.push(action);
        }
        if did.now(id) && !pressed.just.contains(&action) {
            pressed.just.push(action);
        }
    }

    let axis = |more: &str, less: &str| did.is(more) as i8 as f32 - did.is(less) as i8 as f32;
    let mut go = Vec2::new(axis("right", "left"), axis("forward", "back"));
    if seated {
        go.x += hud.devices.stick.x;
        let pedal = |id: &str| hud.devices.depth(bindings.get(id, Side::Pad).control).unwrap_or(did.is(id) as i8 as f32);
        go.y += pedal("gas") - pedal("brake");
        go = go.clamp(Vec2::NEG_ONE, Vec2::ONE);
    } else {
        go = (go.normalize_or_zero() + hud.devices.stick).clamp_length_max(1.0);
    }
    pressed.step = go;

    pressed.look = look(&hands, hud.devices.turn, &settings, dt);
    // Pointing at the wheel is not looking.
    if settings.invert && hands.wheel.0.is_some() {
        pressed.look.y = -pressed.look.y;
    }

    if did.now("hide-tip") {
        hud.tips.hide();
    }
    if did.now("save") || did.now("load") {
        orders.save.write(SaveRequest { load: did.now("load") });
    }
    if did.now("pause") {
        hud.pages.show(Page::Pause);
        pressed.focus = Focus::Paused;
        orders.click("menu.open");
    } else if did.now("map") {
        hud.tips.done("map");
        hud.pages.map = MapView { centre: flat(body.at), scale: h as f32 / 720.0 };
        hud.pages.show(Page::Map);
        pressed.focus = Focus::Paused;
        orders.click("menu.open");
    }
}

/// Pause and the map are answered here and not passed on.
const ACTIONS: [(&str, Action); 30] = [
    ("enter", Action::EnterCar),
    ("interact", Action::Interact),
    ("jump", Action::Jump),
    ("run", Action::Run),
    ("crouch", Action::Crouch),
    ("aim", Action::Aim),
    ("car-aim", Action::Aim),
    ("fire", Action::Fire),
    ("car-fire", Action::Fire),
    ("reload", Action::Reload),
    ("next-weapon", Action::NextWeapon),
    ("last-weapon", Action::LastWeapon),
    ("car-weapon", Action::NextWeapon),
    ("car-last-weapon", Action::LastWeapon),
    ("melee", Action::Melee),
    ("block", Action::Block),
    ("cover", Action::Cover),
    ("handbrake", Action::Handbrake),
    ("horn", Action::Horn),
    ("lights", Action::Headlights),
    ("radio", Action::RadioNext),
    ("phone", Action::Phone),
    ("last-radio", Action::RadioLast),
    ("signal-left", Action::SignalLeft),
    ("signal-right", Action::SignalRight),
    ("hazards", Action::Hazards),
    ("look-behind", Action::LookBehind),
    ("car-look-behind", Action::LookBehind),
    ("camera", Action::Camera),
    ("wheel", Action::Wheel),
];

fn keep(file: &SettingsFile, settings: &Settings, bindings: &Bindings) {
    if let Some(path) = &file.0
        && let Err(e) = settings::write(path, settings, bindings)
    {
        warn!("settings are not saved: {e}");
    }
}

/// The pause key leaves all pages at once; the title stays under its own pages.
fn close_pages(pages: &mut Pages, title: bool) -> Option<Do> {
    pages.close_all();
    if title {
        pages.show(Page::Title);
        return None;
    }
    Some(Do::Resume)
}

/// The keys of photo mode are the same for everybody. A press that opened it does nothing until it is let go.
fn aim_photo(hud: &mut Hud, hands: &Hands, settings: &Settings, dt: f32) -> PhotoMode {
    hud.devices.without(&mut hud.held);
    let d = &hud.devices;
    let is = |names: &[&'static str]| names.iter().any(|n| d.keys.down.contains(n) || d.pad.down.contains(n));
    let now = |names: &[&'static str]| names.iter().any(|n| d.keys.just.contains(n) || d.pad.just.contains(n));
    if now(&["Escape", "Backspace", "P", "Pad.East", "Pad.Start"]) {
        return PhotoMode::default();
    }
    let axis = |more, less| is(&[more]) as i8 as f32 - is(&[less]) as i8 as f32;
    let depth = |trigger| d.depth(trigger).unwrap_or(0.0);
    let (left, right) = (["Left", "Pad.Left"], ["Right", "Pad.Right"]);
    let look = look(hands, d.turn, settings, dt);
    PhotoMode {
        on: true,
        go: (Vec2::new(axis("D", "A"), axis("W", "S")) + d.stick).clamp_length_max(1.0),
        up: (axis("E", "Q") + depth("Pad.RT") - depth("Pad.LT")).clamp(-1.0, 1.0),
        look,
        fast: is(&["Shift", "Pad.LB", "Pad.RB"]),
        wheel: now(&["Wheel.Up"]) as i32 - now(&["Wheel.Down"]) as i32,
        row: now(&["Down", "Pad.Down"]) as i32 - now(&["Up", "Pad.Up"]) as i32,
        held: is(&right) as i32 - is(&left) as i32,
        tap: now(&right) as i32 - now(&left) as i32,
        shoot: now(&["Space", "Enter", "Mouse.Left", "Pad.South"]),
        hide: now(&["H", "Pad.West"]),
        reset: now(&["R", "Pad.North"]),
    }
}

/// What the mouse and the right stick turn the view by, in radians.
fn look(hands: &Hands, turn: Vec2, settings: &Settings, dt: f32) -> Vec2 {
    let speed = settings.mouse as f32 / 10.0;
    let look = (hands.motion.delta * Vec2::new(MOUSE, -MOUSE) + turn * turn.length() * STICK * dt) * speed;
    if settings.invert { look * Vec2::new(1.0, -1.0) } else { look }
}

fn carry_out(order: Do, hud: &mut Hud, orders: &mut Orders) {
    let starts = match order {
        Do::Resume | Do::Changed => false,
        Do::Photo => {
            *orders.photo = PhotoMode { on: true, ..Default::default() };
            hud.held = [hud.devices.keys.down.clone(), hud.devices.pad.down.clone()].concat();
            false
        }
        Do::NewGame => {
            orders.new_game.write(NewGame);
            (hud.tips, hud.feed, hud.gps) = Default::default();
            true
        }
        Do::Continue => {
            orders.save.write(SaveRequest { load: true });
            true
        }
        Do::Load(id) => {
            orders.slot.write(LoadSlot(id));
            true
        }
        Do::Save => {
            orders.save.write(SaveRequest { load: false });
            false
        }
        Do::ToTitle => {
            orders.title.0 = true;
            hud.pages.close_all();
            hud.pages.show(Page::Title);
            false
        }
        Do::Quit => {
            orders.exit.write(AppExit::Success);
            false
        }
    };
    if starts {
        orders.title.0 = false;
        hud.pages.close_all();
    }
}

/// Dots a second the keys and the stick move the map.
const PAN: f32 = 170.0;

fn steer_map(hud: &mut Hud, (w, h): (i32, i32), cursor: Option<(i32, i32)>, dt: f32) -> Option<Do> {
    let did = &hud.did;
    let map = &mut hud.pages.map;
    let axis = |more: &str, less: &str| did.is(more) as i8 as f32 - did.is(less) as i8 as f32;
    let stick = hud.devices.turn * Vec2::new(1.0, -1.0);
    map.pan((Vec2::new(axis("more", "less"), axis("down", "up")) + stick).clamp_length_max(1.0) * PAN * dt);
    map.zoom(4f32.powf(axis("zoom-in", "zoom-out") * dt), None, w, h);
    let wheel = did.now("wheel-up") as i8 - did.now("wheel-down") as i8;
    if wheel != 0 {
        map.zoom(1.25f32.powi(wheel as i32), cursor, w, h);
    }
    if did.now("accept") {
        map.mark(&mut hud.gps.marker, MapView::middle(w, h), w, h);
    }
    if did.now("clear") {
        hud.gps.marker = None;
    }
    let area = crate::pages::map_places(w, h).0;
    match (cursor, &mut hud.drag) {
        (Some(at), None) if did.now("click") && area.holds(at.0, at.1) => hud.drag = Some((at, false)),
        (Some(at), Some((from, moved))) if did.is("click") => {
            let by = Vec2::new((from.0 - at.0) as f32, (from.1 - at.1) as f32);
            if *moved || by.length() > 3.0 {
                map.pan(by);
                (*from, *moved) = (at, true);
            }
        }
        (_, Some((at, moved))) => {
            if !*moved {
                map.mark(&mut hud.gps.marker, *at, w, h);
            }
            hud.drag = None;
        }
        _ => {}
    }
    map.settle(&hud.city, w, h);
    (did.now("cancel") || did.now("map")).then(|| hud.pages.back()).flatten()
}

fn menu_sheet(menu: &Menu, wallet: Option<&Wallet>, picture: &MenuPicture, mirror: &Mirror) -> Sheet {
    let row = |r: &MenuRow| Row { text: r.text.clone(), right: r.right.clone(), greyed: r.greyed, ..Default::default() };
    Sheet {
        title: menu.title.clone(),
        cash: wallet.map_or(String::new(), |w| dollars(w.cash)),
        rows: menu.rows.iter().map(row).collect(),
        chosen: menu.chosen.min(menu.rows.len().saturating_sub(1)),
        note: menu.note.clone(),
        look: Look::Panel,
        mirror: mirror.0.clone(),
        picture: picture.shown.clone().filter(|_| picture.owner == menu.owner),
        ..Default::default()
    }
}

// ---- facts --------------------------------------------------------------------------------------------------------------

fn load_city(town: Res<Town>, chart: Res<Chart>, mut hud: ResMut<Hud>) {
    if !town.is_changed() && !chart.is_changed() {
        return;
    }
    hud.city = CityMap::of(&town.city, &chart);
    hud.city.read_districts(&town.folder);
    hud.roads = Roads::read(&town.folder).unwrap_or_else(|e| {
        warn!("no route lines: {e}");
        Roads::default()
    });
}

fn listen(
    time: Res<Time>,
    settings: Res<Settings>,
    on_air: Res<OnAir>,
    wallet: Option<Res<Wallet>>,
    player: Query<(Entity, &Body, Has<Dead>), With<Player>>,
    others: Query<(&Body, Has<Health>), Without<Player>>,
    (mut notices, mut lines): (MessageReader<Notice>, MessageReader<Say>),
    (mut fired, mut hurts, mut died, mut setbacks): (
        MessageReader<Fired>,
        MessageReader<Hurt>,
        MessageReader<Died>,
        MessageReader<Setback>,
    ),
    mut hud: ResMut<Hud>,
) {
    let hud = &mut *hud;
    let dt = time.delta_secs().min(0.1);
    for left in [&mut hud.hit, &mut hud.kill, &mut hud.flash, &mut hud.arrested] {
        *left = (*left - dt).max(0.0);
    }
    hud.bloom *= (-6.0 * dt).exp();
    hud.pains.retain_mut(|p| {
        p.left -= dt;
        p.left > 0.0
    });
    for n in notices.read() {
        if n.answer { hud.feed.answer(&n.text, n.big) } else { hud.feed.notice(&n.text, n.big) }
    }
    for l in lines.read().filter(|_| settings.subtitles) {
        let rank = match l.kind {
            Spoken::Mission => Rank::Mission,
            Spoken::Warning => Rank::Warning,
            Spoken::Street => Rank::Street,
        };
        hud.feed.say(&l.who, &l.text, l.seconds, rank);
    }
    if hud.radio != *on_air {
        hud.radio = on_air.clone();
        if !on_air.station.is_empty() {
            let dash = if on_air.title.is_empty() { "" } else { " - " };
            hud.feed.notice(&format!("{}{dash}{}", on_air.station, on_air.title), false);
        }
    }
    if let Some(w) = wallet {
        hud.feed.cash(w.cash);
    }
    if setbacks.read().any(|s| s.arrested) {
        hud.arrested = 3.5;
    }
    let Ok((me, body, dead)) = player.single() else { return };
    hud.dead = if dead { hud.dead + dt } else { 0.0 };
    for f in fired.read().filter(|f| f.by == me) {
        hud.bloom = (hud.bloom + 5.0).min(12.0);
        // A person, not a wall or a car.
        if f.hit.is_some_and(|e| others.get(e).is_ok_and(|o| o.1)) {
            hud.hit = 0.25;
        }
    }
    if died.read().any(|d| d.by == Some(me) && d.who != me) {
        (hud.hit, hud.kill) = (0.35, 0.35);
    }
    for h in hurts.read().filter(|h| h.who == me && h.amount > 0.0) {
        hud.flash = 0.15;
        let from = match h.by.and_then(|b| others.get(b).ok()) {
            Some((b, _)) => flat(b.at - body.at),
            None => -flat(h.push),
        };
        if from.length_squared() > 0.01 {
            if hud.pains.len() == 4 {
                hud.pains.remove(0);
            }
            hud.pains.push(Pain { from, strength: (h.amount / 12.0).clamp(1.0, 3.0), left: PAIN });
        }
    }
}

/// Somebody told the player of a place.
fn set_marker(mut asked: MessageReader<SetMarker>, mut hud: ResMut<Hud>) {
    if let Some(m) = asked.read().last() {
        hud.gps.marker = m.0;
    }
}

/// The tips the player has seen are all the HUD keeps in a saved game. In `Show`, because saving also happens while
/// paused, and before `listen`, or "Loaded" would be wiped with the rest.
fn remember(mut saving: MessageReader<Saving>, mut restored: MessageReader<Restored>, mut parts: ResMut<SaveParts>, mut hud: ResMut<Hud>) {
    if saving.read().count() > 0 {
        parts.0.insert("hud".into(), hud.tips.to_json());
    }
    if restored.read().count() > 0 {
        hud.tips = parts.0.get("hud").map_or(Tips::default(), Tips::from_json);
        (hud.feed, hud.gps) = Default::default();
        hud.pains.clear();
        hud.arrested = 0.0;
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

type PlayerParts = (&'static Body, &'static Health, Option<&'static Act>, Option<&'static Seated>);

#[derive(SystemParam)]
struct Around<'w, 's> {
    town: Option<Res<'w, Town>>,
    view: Option<Res<'w, View>>,
    wanted: Option<Res<'w, Wanted>>,
    held: Option<Res<'w, Held>>,
    blips: Option<Res<'w, Blips>>,
    prompt: Option<Res<'w, Prompt>>,
    goal: Option<Res<'w, Goal>>,
    wallet: Option<Res<'w, Wallet>>,
    menu: Res<'w, Menu>,
    mirror: Res<'w, Mirror>,
    suspicion: Res<'w, Suspicion>,
    flight: Res<'w, Flight>,
    bars: Res<'w, Bars>,
    curtain: Res<'w, Curtain>,
    loading: Res<'w, Loading>,
    book: Res<'w, SaveBook>,
    pad: Res<'w, OnPad>,
    swims: Res<'w, Swims>,
    wheel: Res<'w, Wheel>,
    scope: Res<'w, Scope>,
    picture: Res<'w, MenuPicture>,
    finder: Res<'w, Finder>,
    photo: Res<'w, PhotoMode>,
    veil: Res<'w, Veil>,
    card: Res<'w, GameCard>,
    player: Query<'w, 's, PlayerParts, With<Player>>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle, Option<&'static Gear>, Has<OffRoad>)>,
}

fn show(
    time: Res<Time>,
    game: Around,
    mut settings: ResMut<Settings>,
    mut bindings: ResMut<Bindings>,
    picture: Res<HudPicture>,
    mut images: ResMut<Assets<Image>>,
    mut hud: ResMut<Hud>,
    mut marker: ResMut<Marker>,
) {
    let hud = &mut *hud;
    marker.set_if_neq(Marker(hud.gps.marker));
    let size = picture.size.max(UVec2::new(320, 180));
    if (hud.canvas.width, hud.canvas.height) != (size.x as usize, size.y as usize) {
        hud.canvas = Canvas::new(size.x as usize, size.y as usize);
        hud.screen = None;
        if images.get(&picture.image).is_none_or(|i| i.size() != size) {
            let _ = images.insert(picture.image.id(), blank(size));
        }
    }
    let dt = time.delta_secs().min(0.1);
    let now = time.elapsed_secs_f64();
    let side = if game.pad.0 { Side::Pad } else { Side::Keys };

    // The route is kept up while a screen is open too, so that a new marker shows its line at once.
    let car = game.player.single().ok().and_then(|p| Some((game.cars.get(p.3?.car).ok()?, p.3?.seat)));
    if let Ok((body, ..)) = game.player.single() {
        let facing = car.map(|((b, ..), _)| Vec2::new(b.yaw.sin(), b.yaw.cos()));
        let mission = game.blips.iter().flat_map(|b| b.0.values()).find(|b| b.icon == BlipIcon::Goal).map(|b| flat(b.at));
        if hud.gps.step(&hud.roads, flat(body.at), facing, mission, now) {
            hud.feed.notice("You reached your marker", false);
        }
    }

    let desk = Desk {
        settings: settings.bypass_change_detection(),
        bindings: bindings.bypass_change_detection(),
        saves: &game.book.slots,
        no_save: &game.book.refuse,
    };
    let next = if game.loading.0 < 1.0 {
        Screen::Loading((game.loading.0.max(0.0) * 160.0) as u8)
    } else if hud.pages.open() == Some(Page::Map) {
        Screen::Map(Box::new(map_shown(hud, &game, desk.bindings, side)))
    } else if let Some(sheet) = hud.pages.sheet(&desk) {
        Screen::Sheet(sheet)
    } else if !game.menu.owner.is_empty() {
        Screen::Sheet(menu_sheet(&game.menu, game.wallet.as_deref(), &game.picture, &game.mirror))
    } else if !game.photo.on
        && let Some((arrested, step)) = down(hud, &game.curtain)
    {
        Screen::Down { arrested, step }
    } else if game.player.is_empty() || game.town.is_none() {
        Screen::Nothing
    } else if let Some(framed) = &game.finder.0 {
        hud.feed.step(dt);
        Screen::Finder(Box::new(finder_shown(hud, framed, desk.bindings, side, game.photo.on)))
    } else if game.photo.on {
        // The camera answers in the next frame.
        Screen::Nothing
    } else if let Some(drawing) = &game.card.picture {
        let card = &game.card;
        Screen::Cabinet(drawing.clone(), [&card.title, &card.text, &card.hint].map(|t| desk.bindings.say(t, side)))
    } else {
        hud.feed.step(dt);
        Screen::Play(Box::new(play_shown(hud, &game, &*desk.settings, desk.bindings, side, dt, now)))
    };
    // A shop, the phone or the black after a death: the city goes on behind it.
    if matches!(next, Screen::Sheet(_) | Screen::Down { .. } | Screen::Cabinet(..)) && hud.pages.open().is_none() {
        hud.feed.hidden(dt);
    }
    if hud.screen.as_ref() == Some(&next) {
        return;
    }
    let c = &mut hud.canvas;
    match &next {
        Screen::Nothing => c.wipe(c.whole()),
        Screen::Loading(part) => draw_loading(c, *part as f32 / 160.0),
        Screen::Sheet(sheet) => sheet.draw(c),
        Screen::Map(map) => map.draw(c, &hud.city),
        Screen::Down { arrested, step } => draw_down(c, *arrested, *step),
        Screen::Finder(finder) => finder.draw(c),
        Screen::Cabinet(drawing, words) => draw_cabinet(c, drawing, words),
        Screen::Play(shown) => {
            let last = if let Some(Screen::Play(last)) = &hud.screen { Some(&**last) } else { None };
            view::draw(c, &hud.city, shown, last);
        }
    }
    hud.screen = Some(next);
    if let Some((from, to)) = c.dirty.take()
        && let Some(mut image) = images.get_mut(&picture.image)
        && let Some(data) = &mut image.data
    {
        let row = c.width * 4;
        data[from * row..to * row].copy_from_slice(&c.dots[from * row..to * row]);
    }
}

fn finder_shown(hud: &Hud, f: &Framed, bindings: &Bindings, side: Side, still: bool) -> FinderShown {
    // In photo mode time stands still, and what is being said would stand before the list all the while. It goes on afterwards.
    FinderShown {
        title: f.title.clone(),
        right: f.right.clone(),
        rows: f.rows.clone(),
        chosen: f.chosen,
        hint: bindings.say(&f.hint[(side == Side::Pad) as usize], side),
        note: f.note.clone(),
        flash: f.flash,
        bare: f.bare,
        line: if still { Default::default() } else { hud.feed.first_line() },
        notice: if still { Default::default() } else { hud.feed.first_notice() },
    }
}

/// A game's own picture in the middle, as big as whole dots allow, on black.
fn draw_cabinet(c: &mut Canvas, d: &Drawing, [title, text, hint]: &[String; 3]) {
    let all = c.whole();
    c.wipe(all);
    c.rect(all, [8, 7, 12, 255]);
    let (wide, high) = (d.width.max(1) as i32, d.height.max(1) as i32);
    let scale = ((all.w - 8) / wide).min((all.h - 36) / high).max(1);
    let area = Area::new((all.w - wide * scale) / 2, 13 + (all.h - 36 - high * scale).max(0) / 2, wide * scale, high * scale);
    let seen = c.touch(area);
    for y in seen.y..seen.y + seen.h {
        for x in seen.x..seen.x + seen.w {
            let from = (((y - area.y) / scale * wide + (x - area.x) / scale) * 4) as usize;
            let to = (y as usize * c.width + x as usize) * 4;
            if let Some(ink) = d.dots.get(from..from + 4) {
                c.dots[to..to + 4].copy_from_slice(ink);
            }
        }
    }
    let foot = area.y + area.h;
    c.edged_mid(all.w / 2, area.y - 11, title, 1, AMBER);
    c.edged_mid(all.w / 2, foot + 4, text, 1, WHITE);
    c.edged_mid(all.w / 2, foot + 14, hint, 1, FAINT);
}

/// Dead or arrested: which, and how dark.
fn down(hud: &Hud, curtain: &Curtain) -> Option<(bool, u8)> {
    if curtain.dark > 0.02 {
        Some((curtain.arrested, (curtain.dark.min(1.0) * 12.0) as u8))
    } else if hud.dead > 0.6 {
        Some((false, ((hud.dead - 0.6) * 4.0).min(8.0) as u8))
    } else {
        (hud.arrested > 0.0).then(|| (true, (hud.arrested * 5.0).min(8.0) as u8))
    }
}

fn marks(hud: &Hud, blips: Option<&Blips>) -> Vec<Mark> {
    let icon = |i| match i {
        BlipIcon::Mission => Icon::Mission,
        BlipIcon::Goal => Icon::Goal,
        BlipIcon::Shop => Icon::Shop,
        BlipIcon::Garage => Icon::Garage,
        BlipIcon::Police => Icon::Police,
        BlipIcon::Enemy => Icon::Enemy,
        BlipIcon::Car => Icon::Car,
        BlipIcon::Air => Icon::Air,
        BlipIcon::Event => Icon::Event,
    };
    let own = hud.gps.marker.map(|at| Mark { at, icon: Icon::Marker, far: true });
    let mut marks: Vec<Mark> =
        blips.iter().flat_map(|b| b.0.values()).map(|b| Mark { at: flat(b.at), icon: icon(b.icon), far: b.far }).chain(own).collect();
    // Where the player has to go lies on top.
    marks.sort_by_key(|m| matches!(m.icon, Icon::Goal | Icon::Marker));
    marks
}

fn search(game: &Around, calm: bool, now: f64) -> Option<Search> {
    let wanted = game.wanted.as_deref().filter(|w| w.stars > 0)?;
    let radius = if game.suspicion.radius > 0.0 { game.suspicion.radius } else { 40.0 + 20.0 * wanted.stars as f32 };
    let ink = if wanted.seen {
        RED
    } else if calm || (now * 2.8) as i64 % 2 == 0 {
        BLUE
    } else {
        DIM
    };
    Some(Search { at: flat(wanted.last_known?), radius, ink })
}

fn route_ink(gps: &Gps) -> crate::canvas::Ink {
    if gps.to_marker() { ROUTE_MARKER } else { ROUTE_GOAL }
}

fn map_shown(hud: &Hud, game: &Around, bindings: &Bindings, side: Side) -> MapShown {
    let body = game.player.single().map_or(Body::default(), |p| *p.0);
    let place = hud.city.district(hud.pages.map.centre).map_or("", |d| d.name());
    let to = hud.gps.describe();
    let hint = match side {
        Side::Keys => "Click: marker  Wheel: zoom  Drag: move  {map}: back",
        Side::Pad => "{accept}: marker  LT, RT: zoom  Stick: move  {cancel}: back",
    };
    MapShown {
        view: hud.pages.map,
        player: flat(body.at),
        face: Vec2::new(body.yaw.sin(), body.yaw.cos()),
        marks: marks(hud, game.blips.as_deref()),
        route: hud.gps.route.iter().flat_map(|r| r.ahead()).collect(),
        route_ink: route_ink(&hud.gps),
        search: search(game, true, 0.0),
        status: [place, &to].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  -  "),
        hint: bindings.say(hint, side),
    }
}

fn play_shown(hud: &mut Hud, game: &Around, settings: &Settings, bindings: &Bindings, side: Side, dt: f32, now: f64) -> Shown {
    let Ok((body, health, act, seated)) = game.player.single() else { return Shown::default() };
    let car = seated.and_then(|s| Some((game.cars.get(s.car).ok()?, s.seat)));
    let places = Places::of(hud.canvas.width as i32, hud.canvas.height as i32);
    let (at, velocity, yaw) = car.map_or((body.at, body.velocity, body.yaw), |((b, ..), _)| (b.at, b.velocity, b.yaw));
    let speed = flat(velocity).length();
    let face = Vec2::new(yaw.sin(), yaw.cos());
    let look = game.view.as_deref().map(|v| flat(v.forward)).filter(|l| l.length_squared() > 1e-4).unwrap_or(face).normalize_or(NORTH);
    let wanted = game.wanted.as_deref().copied().unwrap_or_default();
    let search = search(game, settings.calm, now);

    let map = SmallMap::new(
        places.map,
        SmallMapInput {
            at: flat(at),
            look,
            face,
            radius: map_radius(speed, flat(at), search),
            round: settings.round_map,
            turning: settings.turn_map,
            marks: &marks(hud, game.blips.as_deref()),
            route: &mut hud.gps.route.iter().flat_map(|r| r.ahead()),
            route_ink: route_ink(&hud.gps),
            search,
        },
    );
    let part = |v: f32, full: f32| (v / full.max(1.0) * 100.0).ceil().clamp(0.0, 100.0) as u8;
    let vitals =
        Vitals { health: part(health.now, health.full), armour: part(health.armour, 100.0), flash: hud.flash > 0.0 && !settings.calm };

    let cooling = wanted.stars > 0 && wanted.cooling > 0.0 && !wanted.seen;
    let notice = if wanted.seen { 1.0 } else { game.suspicion.notice };
    let stars = Stars {
        lit: wanted.stars.min(5),
        dark: cooling && !settings.calm && (now * 4.0) as i64 % 2 == 1,
        grey: cooling && settings.calm,
        eye: (notice > 0.02).then(|| (notice.min(1.0) * 11.0).ceil() as u8),
        seen: wanted.seen,
    };

    let mut gun = Gun::default();
    let mut aiming = false;
    let mut throws = false;
    if let Some(held) = game.held.as_deref().filter(|h| !h.weapon.is_empty()) {
        if held.loaded + held.spare > 0 && !hud.guns.contains(&held.weapon) {
            hud.guns.insert(held.weapon.clone());
        }
        gun.name.clone_from(&held.name);
        if hud.guns.contains(&held.weapon) {
            gun.count = if act == Some(&Act::Reload) { "Reloading".into() } else { format!("{} / {}", held.loaded, held.spare) };
            gun.warn = held.loaded == 0 && act != Some(&Act::Reload);
            aiming = held.aiming;
        }
        if oc_contract::Hands::of(&held.weapon) == oc_contract::Hands::Thrown {
            throws = true;
            gun.count = format!("x{}", held.loaded);
        }
        if held.aiming {
            hud.tips.done("weapons");
        }
    }

    let goal = game.goal.as_deref().filter(|g| !g.text.is_empty()).map_or(GoalShown::default(), |g| GoalShown {
        text: bindings.say(&g.text, side),
        time: g.seconds_left.map_or(String::new(), clock),
        hurry: g.seconds_left.is_some_and(|s| s <= 10.0),
        count: g.count.map_or(String::new(), |(have, of)| format!("{have} / {of}")),
    });

    let grow = hud.canvas.height as f32 / 180.0;
    let aim = Aim {
        gap: (aiming || game.card.cross).then_some(((3.0 + hud.bloom) * grow.sqrt()) as i32),
        hit: hud.hit > 0.0,
        kill: hud.kill > 0.0,
        scope: game.scope.0,
        hurt: hud.pains.iter().map(|p| (sixteenth(p.from, look), (p.strength * (p.left / PAIN * 2.0).min(1.0)).ceil() as u8)).collect(),
    };

    let place = if car.is_some() { CAR } else { FOOT };
    let hint = game.prompt.as_deref().map_or("", |p| &p.text);
    let prompt = bindings.rekey(hint, side, place);
    let notice = hud.feed.first_notice();
    let small = hint.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| small.contains(w));
    let moment = Moment {
        quiet: notice.big,
        driving: car.is_some(),
        wanted: wanted.stars > 0,
        by_car: says(&["get in", "get on", "steal", "jack"]),
        by_shop: says(&["shop", "buy", "browse", "garage", "counter"]),
        swims: game.swims.0,
        armed: hud.guns.len() >= 3,
        throws,
        scope: game.scope.0,
    };
    if game.wheel.0.is_some() {
        hud.tips.done("wheel");
    }
    if game.bars.0.get("breath").is_some_and(|b| b.good) {
        hud.tips.done("scope");
    }
    let card = &*game.card;
    let tip = if !card.text.is_empty() {
        TipShown { title: card.title.clone(), text: bindings.say(&card.text, side), hint: bindings.say(&card.hint, side) }
    } else {
        let tip = if settings.tips { hud.tips.step(dt, &moment) } else { None };
        tip.map_or(TipShown::default(), |t| TipShown {
            title: t.title.into(),
            text: bindings.say(t.text, side),
            hint: bindings.say(HINT, side),
        })
    };

    let shown = Shown {
        map: Some(map),
        vitals: Some(vitals),
        stars,
        money: hud.feed.money(),
        gun,
        goal,
        notice,
        aim,
        tip,
        flight: game.flight.0.as_ref().map(|f| FlightShown {
            height: f.height.round() as i32,
            climb: (f.climb * 5.0).round() as i32 * 2,
            heading: f.heading.round() as u16 % 360,
            power: f.power.map(|p| (p.clamp(0.0, 1.0) * 58.0).round() as u8),
            word: f.word,
            alarm: f.alarm,
        }),
        bar: game.bars.0.values().next().map(|b| BarShown {
            text: b.text.clone(),
            fill: (b.fill * 100.0).clamp(0.0, 100.0) as u8,
            good: b.good,
        }),
        prompt,
        line: hud.feed.first_line(),
        dash: car.map(|((b, v, gear, off_road), _)| Dash {
            speed: (speed * 3.6).round() as u32,
            gear: if off_road { ' ' } else { gear_letter(gear.map_or_else(|| guess_gear(flat(b.velocity).dot(face)), |g| g.0)) },
            shape: (v.shape * 100.0).ceil().clamp(0.0, 100.0) as u8,
        }),
        wheel: None,
        veil: (game.veil.0.clamp(0.0, 1.0) * 5.0).round() as u8,
    };
    // What lies under the wheel waits.
    match &game.wheel.0 {
        Some(w) => Shown {
            wheel: Some(crate::view::WheelShown { hint: bindings.say(&w.hint, side), ..w.clone() }),
            notice: Default::default(),
            aim: Default::default(),
            tip: Default::default(),
            bar: None,
            ..shown
        },
        None => shown,
    }
}

fn gear_letter(gear: i8) -> char {
    match gear {
        ..0 => 'R',
        0 => 'N',
        g => (b'0' + g.min(9) as u8) as char,
    }
}

/// By the speed forward, in metres a second.
fn guess_gear(ahead: f32) -> i8 {
    if ahead < -0.5 {
        return -1;
    }
    1 + [7.0, 14.0, 22.0, 31.0].iter().filter(|s| ahead > **s).count() as i8
}

#[cfg(test)]
mod tests;
