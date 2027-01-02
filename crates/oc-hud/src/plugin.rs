//! Joins the rules to the game: devices into [`Pressed`] in `Phase::Input`, everything on the screen in `Phase::Show`.

use crate::{
    bindings::{AIR, Bindings, CAR, Chord, Did, FOOT, MENU, RIDE, SWIM, Side},
    canvas::{AMBER, Area, BLUE, Canvas, DIM, FAINT, LINE, Manner, Order, RED, WHITE},
    city_map::{CityMap, Level, NORTH},
    devices::{Devices, RIM},
    feed::{Feed, Rank, Repeat},
    film::{CardShown, FilmShown, RING},
    finder::FinderShown,
    gps::{Gps, Roads},
    handset::is_phone,
    latch::{Latches, Long, Way},
    pages::{Desk, Do, Kind, Look, MapShown, MapView, Nav, Page, Pages, Row, Sheet, Track, draw_down, draw_loading, kind_at},
    party::{Party, PartyOrder},
    ring,
    settings::{self, Settings},
    tips::{HINT, Moment, Tips},
    view::{
        self, Aim, BarShown, Dash, FlightShown, GoalShown, Gun, ICONS, Icon, LineShown, Mark, PartyShown, Places, ROUTE_GOAL, ROUTE_MARKER,
        Search, Shown, SmallMap, SmallMapInput, SoughtShown, Stars, TipShown, Vitals, clock, dollars, map_radius, sixteenth,
    },
    wants::*,
};
use bevy::input::keyboard::KeyboardInput;
use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::PrimaryWindow,
};
use oc_contract::*;
use std::{collections::BTreeSet, sync::Arc};

mod parts;
pub use parts::HudPartsPlugin;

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
        let mut hud = Hud::default();
        hud.pages.version = app.world().get_resource::<GameVersion>().map(|v| v.0.clone()).unwrap_or_default();
        app.insert_resource(settings)
            .insert_resource(bindings)
            .insert_resource(HudPicture { image, size, dot: 1.0 })
            .init_resource::<Loading>()
            .init_resource::<Hush>()
            .init_resource::<Writing>()
            .add_message::<KeyboardInput>()
            .init_resource::<AtTitle>()
            .init_resource::<PointAt>()
            .init_resource::<SaveBook>()
            .init_resource::<Suspicion>()
            .init_resource::<Sought>()
            .init_resource::<Calling>()
            .init_resource::<Bars>()
            .init_resource::<FuelGauge>()
            .init_resource::<BoostGauge>()
            .init_resource::<Curtain>()
            .init_resource::<OnAir>()
            .init_resource::<Fitted>()
            .init_resource::<Flight>()
            .init_resource::<OnPad>()
            .init_resource::<Marker>()
            .init_resource::<Swims>()
            .init_resource::<LooksOut>()
            .init_resource::<Record>()
            .init_resource::<Wheel>()
            .init_resource::<Scope>()
            .init_resource::<Veil>()
            .init_resource::<GameCard>()
            .init_resource::<Chart>()
            .init_resource::<MapLines>()
            .init_resource::<MapGrounds>()
            .init_resource::<MapNames>()
            .init_resource::<MapSeldom>()
            .init_resource::<PageNow>()
            .init_resource::<Mirror>()
            .init_resource::<MenuPicture>()
            .init_resource::<Finder>()
            .init_resource::<PhotoMode>()
            .init_resource::<Film>()
            .init_resource::<FilmKeys>()
            .init_resource::<Party>()
            .add_message::<PartyOrder>()
            .insert_resource(hud)
            .add_message::<NewGame>()
            .add_message::<WatchIntro>()
            .add_message::<LoadSlot>()
            .add_message::<SetMarker>()
            .add_message::<Hint>()
            .init_resource::<RingOffers>()
            .init_resource::<RingOpen>()
            .add_message::<Chose>()
            .configure_sets(
                Update,
                (Phase::Input, RingSet::Input, RingSet::Clear, RingSet::Offer, RingSet::Tidy, RingSet::Show, Phase::Show).chain(),
            )
            .add_systems(Update, input.in_set(Phase::Input))
            .add_systems(Update, one_ring_open.in_set(RingSet::Input))
            .add_systems(Update, offers_clear.in_set(RingSet::Clear))
            .add_systems(Update, offer_vehicle.in_set(RingSet::Offer).run_if(ring_open))
            .add_systems(Update, offers_tidy.in_set(RingSet::Tidy).run_if(ring_open))
            .add_systems(Update, one_ring_step.in_set(RingSet::Show))
            .add_systems(
                Update,
                (load_city.run_if(resource_exists::<Town>), remember, listen, set_marker, show).chain().in_set(Phase::Show),
            )
            .add_systems(Update, keep_views.in_set(Phase::Show));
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

/// For a renderer that paints the head-up display itself: insert this before the first frame. The display then keeps no picture
/// of its own, and leaves here what to paint, only where something changed. Whoever paints it empties `orders`.
#[derive(Resource, Default)]
pub struct HudNotes {
    pub orders: Vec<Order>,
    /// The maps `Order::Plan` means, painted with `city_map::COLOURS`.
    pub levels: Arc<Vec<Level>>,
    /// Seconds that what is shown in play stands still between two changes. 0 changes it in every frame.
    pub pause: f32,
    waited: f32,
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
    Film(FilmShown),
}

/// Where pain came from, how strong, and how long it still shows.
struct Pain {
    from: Vec2,
    strength: f32,
    left: f32,
}
const PAIN: f32 = 1.2;

struct Follow {
    number: u8,
    /// Where the marker was put last; another marker ends it.
    at: Option<Vec2>,
}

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
    /// Where the keys worked in the last frame.
    place: u8,
    was_menu: bool,
    /// A sequence had the keys in the last frame.
    was_film: bool,
    latches: Latches,
    /// How long the pad's button for "Down to the street" is held.
    long: Long,
    /// The ring of the vehicle that Tab opens.
    ring: crate::ring::Ring,
    /// The one ring (F6), only while `oc_contract::ring::trial` is on; its input of this frame, and the look of this frame.
    one: crate::one_ring::OneRing,
    one_input: crate::one_ring::Input,
    one_look: Vec2,
    repeat: Repeat,
    cursor: Option<(i32, i32)>,
    /// A pause page holds the player among friends, with the city going on.
    held_by_page: bool,
    /// The friend the player's marker goes after.
    follow: Option<Follow>,
    /// Where the mouse lay when the map was last moved without it. Until it moves, the cross in the middle points.
    laid: Option<(i32, i32)>,
    /// Where the mouse went down on the map, and whether it moved since.
    drag: Option<((i32, i32), bool)>,

    canvas: Canvas,
    screen: Option<Screen>,
    /// So long the small map has been as it is.
    map_age: f32,
    /// Somebody else paints, on a machine that may be slow.
    coarse: bool,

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
    /// For so long yet the hint about saving, and the one about the phone, fits.
    saved: f32,
    rings: f32,
}
impl Hud {
    /// Longer frames than this count as if they had not been: a tenth of a second, or a quarter on a slow machine.
    fn step(&self, seconds: f32) -> f32 {
        seconds.min(if self.coarse { 0.25 } else { 0.1 })
    }
}
/// With [`MapSeldom`] the small map stands for so many seconds at least. That makes 20 maps a second of 60 frames, and 15 of 30.
const SELDOM: f32 = 0.045;
/// How long a hint may come after what it is about.
const FRESH: f32 = 20.0;
/// A long card of a vehicle turns its page every this many seconds; each page is whole.
const CARD_PAGE: f64 = 5.0;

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
    letters: MessageReader<'w, 's, KeyboardInput>,
    writing: ResMut<'w, Writing>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    scroll: Res<'w, AccumulatedMouseScroll>,
    pads: Query<'w, 's, (Entity, &'static Gamepad)>,
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    point: Res<'w, PointAt>,
    mirror: Res<'w, Mirror>,
    wheel: Res<'w, Wheel>,
}

/// How the player gets about at the moment.
#[derive(SystemParam)]
pub struct Ways<'w, 's> {
    flight: Res<'w, Flight>,
    swims: Res<'w, Swims>,
    seat: Query<'w, 's, &'static Seated, With<Player>>,
    rides: Query<'w, 's, (&'static Vehicle, Option<&'static OffRoad>)>,
}
impl Ways<'_, '_> {
    /// One of `bindings::WAYS`.
    pub fn place(&self) -> u8 {
        match self.seat.single() {
            Ok(_) if self.flight.0.is_some() => AIR,
            Ok(seat) if self.rides.get(seat.car).is_ok_and(|(v, kind)| v.pedalled() || kind == Some(&OffRoad::Horse)) => RIDE,
            Ok(_) => CAR,
            _ if self.swims.0 => SWIM,
            _ => FOOT,
        }
    }
}

#[derive(SystemParam)]
struct Orders<'w, 's> {
    title: ResMut<'w, AtTitle>,
    file: Res<'w, SettingsFile>,
    book: Res<'w, SaveBook>,
    record: Res<'w, Record>,
    ways: Ways<'w, 's>,
    blips: Option<Res<'w, Blips>>,
    lines: Res<'w, MapLines>,
    new_game: MessageWriter<'w, NewGame>,
    slot: MessageWriter<'w, LoadSlot>,
    save: MessageWriter<'w, SaveRequest>,
    sound: MessageWriter<'w, PlaySound>,
    exit: MessageWriter<'w, AppExit>,
    photo: ResMut<'w, PhotoMode>,
    picture: Res<'w, MenuPicture>,
    film: Res<'w, Film>,
    film_keys: ResMut<'w, FilmKeys>,
    intro: MessageWriter<'w, WatchIntro>,
    party: Res<'w, Party>,
    seasons: Option<Res<'w, crate::settings::SeasonsOn>>,
    host_shows: Option<Res<'w, crate::settings::HostShows>>,
    ask: MessageWriter<'w, PartyOrder>,
    real: Res<'w, Time<Real>>,
}
impl Orders<'_, '_> {
    fn click(&mut self, name: &str) {
        self.sound.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 });
    }
}

/// The keys of a field on the pages of this crate: letters go to it, and only the arrows, Enter and Escape keep their other job.
fn write_field(hands: &mut Hands, pages: &mut Pages, keys: &mut crate::bindings::Controls) {
    if pages.writing().is_none() {
        return;
    }
    for key in hands.letters.read().filter(|k| k.state.is_pressed()) {
        match key.key_code {
            KeyCode::Backspace => pages.type_letter('\u{8}'),
            KeyCode::Space => pages.type_letter(' '),
            code => {
                // Scripts and some platforms only supply the physical key.
                let physical = match code {
                    KeyCode::Period | KeyCode::NumpadDecimal => Some("."),
                    KeyCode::Minus | KeyCode::NumpadSubtract => Some("-"),
                    _ => crate::devices::key(code).filter(|s| s.len() == 1),
                };
                for c in key.text.as_deref().or(physical).into_iter().flat_map(str::chars) {
                    pages.type_letter(c);
                }
            }
        }
    }
    for list in [&mut keys.down, &mut keys.just, &mut keys.up] {
        list.retain(|&s| {
            matches!(s, "Up" | "Down" | "Left" | "Right" | "Enter" | "Escape") || s.starts_with("Mouse.") || s.starts_with("Wheel.")
        });
    }
}

/// The keyboard belongs to a text field. Retain the arrows, Enter and Escape,
/// together with the mouse and pad. In particular P and Space have no second job.
fn write_letters(hands: &mut Hands, menu: &Menu, keys: &mut crate::bindings::Controls) {
    let writing = &mut hands.writing;
    if !writing.typed.is_empty() {
        writing.typed.clear();
    }
    if writing.owner.is_empty() || writing.owner != menu.owner {
        hands.letters.clear();
        return;
    }
    for key in hands.letters.read().filter(|k| k.state.is_pressed()) {
        match key.key_code {
            KeyCode::Backspace => writing.typed.push('\u{8}'),
            KeyCode::Space => writing.typed.push(' '),
            _ => {
                // Scripts and some platforms only supply the physical key.
                let text = key.text.as_deref().or_else(|| crate::devices::key(key.key_code).filter(|s| s.len() == 1));
                if let Some(text) = text {
                    writing.typed.extend(text.chars().filter(char::is_ascii_alphanumeric));
                }
            }
        }
    }
    for list in [&mut keys.down, &mut keys.just, &mut keys.up] {
        list.retain(|&s| {
            matches!(s, "Up" | "Down" | "Left" | "Right" | "Enter" | "Escape") || s.starts_with("Mouse.") || s.starts_with("Wheel.")
        });
    }
}

fn input(
    mut hands: Hands,
    mut orders: Orders,
    picture: Res<HudPicture>,
    loading: Res<Loading>,
    player: Query<(&Body, Has<Seated>, Has<Dead>), With<Player>>,
    wallet: Option<Res<Wallet>>,
    mut menu: ResMut<Menu>,
    mut pad: ResMut<OnPad>,
    mut settings: ResMut<Settings>,
    mut bindings: ResMut<Bindings>,
    mut pressed: ResMut<Pressed>,
    mut hud: ResMut<Hud>,
    fitted: Res<Fitted>,
) {
    let hud = &mut *hud;
    // The game's own time stands still in a pause, and held keys must not.
    let dt = hud.step(orders.real.delta_secs());
    let dead_zone = settings.dead as f32 * settings::DEAD;
    let used = hud.devices.read(&hands.keys, &hands.buttons, hands.motion.delta, hands.scroll.delta.y, hands.pads.iter(), dead_zone);
    write_field(&mut hands, &mut hud.pages, &mut hud.devices.keys);
    if hud.pages.party != *orders.party {
        hud.pages.party = orders.party.clone();
    }
    hud.pages.seasons = orders.seasons.as_ref().is_some_and(|on| on.0);
    hud.pages.host_shows = orders.host_shows.as_ref().and_then(|h| h.0);
    write_letters(&mut hands, &menu, &mut hud.devices.keys);
    if let Some(side) = used {
        pad.set_if_neq(OnPad(side == Side::Pad));
    }
    bindings.bypass_change_detection().brand = hud.devices.brand;
    pressed.down.clear();
    pressed.just.clear();
    (pressed.step, pressed.look, pressed.fly) = (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO);

    if orders.record.is_changed() {
        hud.pages.record.clone_from(&orders.record.0);
    }
    let ready = loading.0 >= 1.0;
    if orders.film.on && ready && (orders.title.0 || hud.pages.open().is_none()) {
        hud.ring.close();
        // Without a pad nobody could skip it, and the game after it would find the player with empty hands.
        if hud.devices.lost && pad.0 && !orders.title.0 {
            hud.pages.lost_pad();
            pad.set_if_neq(OnPad(false));
        }
        let drives = player.single().is_ok_and(|p| p.1);
        let keys = film_keys(hud, &mut bindings, &orders, drives, orders.real.elapsed_secs());
        pressed.focus = if orders.film.runs { Focus::Menu } else { Focus::Paused };
        orders.film_keys.set_if_neq(keys);
        return;
    }
    orders.film_keys.set_if_neq(FilmKeys { skip: false, paused: orders.film.on });
    if std::mem::take(&mut hud.was_film) && pressed.focus == Focus::Menu && menu.owner.is_empty() {
        pressed.focus = Focus::Game;
    }
    // Somebody else may send the player to the title page, over a page that is open: a host who closes the game.
    if orders.title.0 && ready && !hud.pages.titled() {
        hud.pages.close_all();
        hud.pages.show(Page::Title);
    } else if !orders.title.0 && hud.pages.titled() {
        // Whoever wrote that the title is over, as a script does, closes its page too.
        hud.pages.close_all();
    }
    if orders.photo.on && ready && !orders.title.0 {
        hud.ring.close();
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
    let busy = pressed.focus == Focus::Menu || !menu.owner.is_empty();
    // An empty battery must not cost a life.
    if hud.devices.lost && pad.0 && ready && !busy {
        hud.pages.lost_pad();
        pad.set_if_neq(OnPad(false));
    }
    let side = if pad.0 { Side::Pad } else { Side::Keys };
    hud.pages.side = side;
    let own = hud.pages.open().is_some() || !ready;
    let theirs = !own && busy;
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
        hud.ring.close();
    }
    hud.devices.without(&mut hud.held);
    let (body, seated, dead) = player.single().map_or((Body::default(), false, false), |(b, s, d)| (*b, s, d));
    let place = if own || theirs { MENU } else { orders.ways.place() };
    let before = std::mem::replace(&mut hud.place, place);
    if before != place && (before | place) & MENU == 0 {
        hud.held.extend(bindings.surprises(&hud.devices.held(), before, place));
        hud.devices.without(&mut hud.held);
    }
    bindings.bypass_change_detection().read(place, [&hud.devices.keys, &hud.devices.pad], &mut hud.did, orders.real.elapsed_secs());
    let shrunk = oc_platform::shrunk();
    if hud.did.now("full-screen") || shrunk && settings.full_screen {
        settings.full_screen = !settings.full_screen;
        keep(&orders.file, &settings, &bindings);
    }

    let (w, h) = (picture.size.x as i32, picture.size.y as i32);
    let real = || {
        let at = hands.window.single().ok()?.physical_cursor_position()?;
        Some(((at.x / picture.dot.max(0.01)) as i32, (at.y / picture.dot.max(0.01)) as i32))
    };
    let mut cursor = if hands.point.0.is_some() { hud.cursor } else { real() };
    let mut moved = cursor != hud.cursor;
    let aim = hands.point.0.as_deref().filter(|_| hands.point.is_changed());
    hud.cursor = cursor;

    if own || theirs {
        let held = ["up", "down", "less", "more"].into_iter().find(|id| hud.did.is(id));
        let step = if hud.repeat.step(held, dt) { held } else { None };
        let close = hud.did.now("pause") && !hud.did.now("cancel");
        if theirs {
            let sheet = their_sheet(&menu, wallet.as_deref(), &orders.picture, &hands.mirror, &bindings, side);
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
            // The key that takes the phone out puts it away, and leads back from a page of somebody else's. No list uses it otherwise.
            let phone = bindings.get("phone", Side::Keys);
            if crate::handset::is_phone(&menu.owner) && phone.with.is_empty() && hud.devices.keys.just.contains(&phone.control) {
                act(if menu.owner == "phone" { Action::Phone } else { Action::Back });
            }
            if let Some(dot) = aim.and_then(|words| sheet.dot_of(w, h, words)) {
                (cursor, moved, hud.cursor) = (Some(dot), true, Some(dot));
            }
            // The mouse picks a row; a click is the same as the key.
            if let Some(at) = cursor
                && let Some((row, _)) = sheet.at(w, h, at)
            {
                if moved || hud.did.now("click") {
                    menu.chosen = row;
                }
                if hud.did.now("click") {
                    let right = &menu.rows[row].right;
                    let action =
                        if matches!(menu.owner.as_str(), "workshop" | "boat-name") && right.starts_with("< ") && right.ends_with(" >") {
                            let p = sheet.places(w, h);
                            let end = p.panel.x + 7 + p.text_room();
                            let x = at.0;
                            if x < end - crate::canvas::width(right) / 2 { Action::Left } else { Action::Right }
                        } else {
                            Action::Accept
                        };
                    act(action);
                }
            }
            return;
        }
        // Among friends the city goes on behind the page; the player only stands.
        pressed.focus = if orders.party.live() { Focus::Menu } else { Focus::Paused };
        hud.held_by_page = true;
        if !ready {
            return;
        }
        let mut order = None;
        if close {
            order = if hud.pages.open() == Some(Page::Title) { None } else { close_pages(&mut hud.pages, orders.title.0) };
        } else if hud.pages.open() == Some(Page::Map) {
            let here = flat(body.at);
            order = steer_map(hud, settings.bypass_change_detection(), &orders, here, (w, h), step, dt);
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
                _ if hud.did.now("page-up") => Some(Nav::PageUp),
                _ if hud.did.now("page-down") => Some(Nav::PageDown),
                _ => None,
            };
            let sheet = hud.pages.sheet(desk);
            if let Some(dot) = sheet.as_ref().zip(aim).and_then(|(sheet, words)| sheet.dot_of(w, h, words)) {
                (cursor, moved, hud.cursor) = (Some(dot), true, Some(dot));
            }
            if let (Some(at), Some(sheet)) = (cursor, sheet) {
                let click = hud.did.now("click");
                if let Some((row, column, by_click)) = sheet.click(w, h, at).filter(|_| moved || click) {
                    hud.pages.point(row, column);
                    nav = if click { Some(by_click) } else { nav };
                }
            }
            if let Some(nav) = nav {
                order = hud.pages.press(nav, desk);
                let moves = matches!(nav, Nav::Up | Nav::Down | Nav::PageUp | Nav::PageDown);
                orders.click(if moves { "menu.move" } else { "menu.choose" });
                if order == Some(Do::Relearn) {
                    hud.tips.again();
                }
                if nav == Nav::Accept && hud.pages.open() == Some(Page::Help) {
                    let learnt = hud.tips.learnt().map(|t| (t.title.to_owned(), bindings.say(t.text, side)));
                    hud.pages.help = learnt.collect();
                }
            }
            if hud.pages.open() == Some(Page::Map) {
                hud.pages.map.centre = flat(body.at);
            }
        }
        // The choice of slots comes this frame, over a game that is still paused.
        let choosing = order == Some(Do::Save);
        if matches!(order, Some(Do::Changed | Do::Relearn)) {
            settings.set_changed();
            bindings.set_changed();
            keep(&orders.file, &settings, &bindings);
        } else if let Some(order) = order {
            carry_out(order, hud, &mut orders);
        }
        if hud.pages.open().is_none() && !choosing && !orders.photo.on && !orders.film.on {
            pressed.focus = Focus::Game;
        }
        return;
    }

    if pressed.focus == Focus::Paused || std::mem::take(&mut hud.held_by_page) && pressed.focus == Focus::Menu && menu.owner.is_empty() {
        pressed.focus = Focus::Game;
    }
    let walks = ["forward", "back", "left", "right"].iter().any(|id| hud.did.is(id)) || hud.devices.stick != Vec2::ZERO;
    let way = Way { place, moves: walks, lets_go: dead || place == SWIM };
    hud.latches.step(&mut hud.did, way, [settings.toggle_run, settings.toggle_aim, settings.toggle_crouch]);
    // In the air a thumb that slips must not end the flight. The key is out of the way and works at once.
    let key = bindings.get("air-unstick", Side::Keys).control;
    hud.long.step(&mut hud.did, "air-unstick", !hud.devices.keys.down.contains(&key), dt);
    // The ring of the vehicle. Its pointer is the look, and the camera stands still while it is open.
    let look_now = look(&hands, hud.devices.turn, &settings, dt);
    let riding = seated && !dead && ring::place(fitted.craft) & place != 0 && pressed.focus == Focus::Game;
    let pad_side = pad.0;
    let pad_south =
        |down: bool| if down { hud.devices.pad.down.contains(&"Pad.South") } else { hud.devices.pad.just.contains(&"Pad.South") };
    let act = (hud.did.now("car-fire") || pad_south(false), hud.did.is("car-fire") || pad_south(true));
    let wanted = !oc_contract::ring::trial()
        && riding
        && (hud.ring.open || hud.did.is("ring") || hud.ring.pad_held > 0.0 || pad_side && hud.did.is("car-weapon"));
    let fields = if wanted { ring::fields(fitted.craft, &fitted) } else { Vec::new() };
    let frame = ring::Frame { able: riding && !fields.is_empty(), pad: pad_side, dt, look: look_now, fields: &fields, act };
    hud.ring.step(&mut hud.did, frame);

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
    // As far as the trigger is pulled, or all the way for a key. One that is still held from a menu, or that belongs to two buttons
    // pressed together, gives nothing; one that is only touched is not a press yet.
    let pull = |id: &str| {
        let Chord { control, with } = bindings.get(id, Side::Pad);
        let touched = with.is_empty() && !hud.held.contains(&control) && !hud.devices.pad.down.contains(&control);
        let depth = hud.devices.depth(control).filter(|d| *d > 0.0 && (did.is(id) || touched));
        depth.unwrap_or(did.is(id) as i8 as f32)
    };
    let stick = hud.devices.stick;
    if place == AIR {
        go = (go + stick).clamp(Vec2::NEG_ONE, Vec2::ONE);
        pressed.fly = Vec2::new(axis("fly-right", "fly-left"), pull("fly-up") - pull("fly-down"));
    } else if place == CAR {
        go.x += stick.x;
        go.y += pull("gas") - pull("brake");
        go = go.clamp(Vec2::NEG_ONE, Vec2::ONE);
    } else if place == RIDE {
        // Pushed into a corner a stick gives all of both: whoever turns need not go slower.
        go += stick * stick.length() / stick.abs().max_element().max(1e-3);
        go = go.clamp(Vec2::NEG_ONE, Vec2::ONE);
    } else {
        go = (go.normalize_or_zero() + stick).clamp_length_max(1.0);
    }
    pressed.step = go;

    // While the ring is open the look points at it, and the camera stands still.
    hud.one_look = look_now;
    pressed.look = if hud.ring.open { Vec2::ZERO } else { look_now };
    // Pointing at the wheel is not looking.
    if settings.invert && hands.wheel.0.is_some() {
        pressed.look.y = -pressed.look.y;
    }

    if did.now("hide-tip") {
        hud.tips.hide();
    }
    if did.now("car-keys") {
        hud.tips.keys();
    }
    if did.now("phone") {
        hud.tips.done("phone");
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
const ACTIONS: [(&str, Action); 51] = [
    ("enter", Action::EnterCar),
    ("interact", Action::Interact),
    ("jump", Action::Jump),
    ("run", Action::Run),
    ("sprint", Action::Run),
    ("boost", Action::Run),
    ("crouch", Action::Crouch),
    ("dive", Action::Crouch),
    ("aim", Action::Aim),
    ("car-aim", Action::Aim),
    ("fire", Action::Fire),
    ("car-fire", Action::Fire),
    ("air-aim", Action::Aim),
    ("air-fire", Action::Fire),
    ("air-interact", Action::Interact),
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
    ("replay", Action::Replay),
    ("next-hour", Action::NextHour),
    ("eat", Action::Eat),
    ("unstick", Action::Unstick),
    ("air-unstick", Action::Unstick),
    ("weapon-1", Action::Weapon(1)),
    ("weapon-2", Action::Weapon(2)),
    ("weapon-3", Action::Weapon(3)),
    ("weapon-4", Action::Weapon(4)),
    ("weapon-5", Action::Weapon(5)),
    ("weapon-6", Action::Weapon(6)),
    ("weapon-7", Action::Weapon(7)),
    ("weapon-8", Action::Weapon(8)),
    ("weapon-9", Action::Weapon(9)),
    // On foot; in a car the same key has its headlights.
    ("gun-lamp", Action::Headlights),
];

/// The keys of the wheel's fields.
const WEAPON_KEYS: [&str; 8] = ["weapon-1", "weapon-2", "weapon-3", "weapon-4", "weapon-5", "weapon-6", "weapon-7", "weapon-8"];

fn keep(file: &SettingsFile, settings: &Settings, bindings: &Bindings) {
    if let Some(path) = &file.0
        && let Err(e) = settings::write(path, settings, bindings)
    {
        warn!("settings are not saved: {e}");
    }
}

/// The camera's places are chosen while one plays, and no page closes over them.
fn keep_views(file: Res<SettingsFile>, settings: Res<Settings>, bindings: Res<Bindings>, mut kept: Local<Option<(usize, usize)>>) {
    let now = (settings.foot_view, settings.car_view);
    if kept.replace(now).is_some_and(|k| k != now) {
        keep(&file, &settings, &bindings);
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
    let (mouse, stick) = (settings.mouse as f32 / 10.0, settings.stick as f32 / 10.0);
    let look = hands.motion.delta * Vec2::new(MOUSE, -MOUSE) * mouse + turn * turn.length() * STICK * dt * stick;
    if settings.invert { look * Vec2::new(1.0, -1.0) } else { look }
}

/// How the right stick leans to turn the view this far, in radians, in a frame of `dt` seconds: what `look` does, the other way round.
/// For scripts that play with a pad.
pub fn lean_for(look: Vec2, settings: &Settings, dt: f32) -> Vec2 {
    let speed = look / (STICK * dt.max(1e-4) * settings.stick.max(1) as f32 / 10.0);
    if speed == Vec2::ZERO {
        return Vec2::ZERO;
    }
    let dead = settings.dead as f32 * settings::DEAD;
    speed.normalize_or_zero() * (dead + speed.length().sqrt().min(1.0) * (RIM - dead))
}

/// These skip a sequence when they are held, whatever else the player has them for.
const SKIPS: [&str; 4] = ["Space", "Enter", "E", "Pad.South"];

/// A sequence has the screen: only what skips it and what opens the pause menu counts.
fn film_keys(hud: &mut Hud, bindings: &mut ResMut<Bindings>, orders: &Orders, drives: bool, now: f32) -> FilmKeys {
    hud.was_film = true;
    bindings.bypass_change_detection().read(MENU, [&hud.devices.keys, &hud.devices.pad], &mut hud.did, now);
    let down = |key: &str| hud.devices.keys.down.contains(&key) || hud.devices.pad.down.contains(&key);
    let skip = hud.did.is("accept") || SKIPS.into_iter().any(down);
    if hud.did.now("pause") && !orders.title.0 {
        hud.pages.show(Page::Pause);
        hud.was_menu = false;
    }
    // What is down when it ends does nothing in the game until it was let go. Only whoever walks or drives on already may.
    hud.held = [hud.devices.keys.down.clone(), hud.devices.pad.down.clone()].concat();
    let ways = if drives { &["forward", "back", "left", "right", "gas", "brake"][..] } else { &["forward", "back", "left", "right"][..] };
    let mut go = vec!["Up", "Down", "Left", "Right"];
    go.extend(ways.iter().flat_map(|way| [Side::Keys, Side::Pad].map(|side| bindings.get(way, side).control)));
    hud.held.retain(|key| SKIPS.contains(key) || !go.contains(key));
    FilmKeys { skip, paused: hud.pages.open().is_some() && !orders.title.0 }
}

fn carry_out(order: Do, hud: &mut Hud, orders: &mut Orders) {
    let starts = match order {
        Do::Resume | Do::Changed | Do::Relearn => false,
        // Somebody else has the camera.
        Do::Photo if orders.film.on => false,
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
        Do::Intro => {
            orders.intro.write(WatchIntro);
            false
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
            // Else the choice of slots would wait unseen behind the page. A sequence has no room for it.
            if !orders.film.on {
                hud.pages.close_all();
            }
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
        Do::Party(order) => {
            // Opening from the title page starts the game first: the newest save, or else a new one.
            let starts = order == PartyOrder::Open && orders.title.0;
            if starts && orders.book.slots.iter().any(|s| s.good) {
                orders.save.write(SaveRequest { load: true });
            } else if starts {
                orders.new_game.write(NewGame);
            }
            orders.ask.write(order);
            starts
        }
        Do::GoTo(number) => {
            hud.follow = Some(Follow { number, at: None });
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

/// Keys, pad and mouse on the full-screen map; `step` is the menu key that counts this frame. The player is `here`.
fn steer_map(
    hud: &mut Hud,
    settings: &mut Settings,
    orders: &Orders,
    here: Vec2,
    (w, h): (i32, i32),
    step: Option<&str>,
    dt: f32,
) -> Option<Do> {
    let kinds = kinds(orders.blips.as_deref(), &orders.lines, &hud.city, settings);
    let mut spots = marks(hud, orders.blips.as_deref(), settings);
    spots.retain(|m| m.icon != Icon::Marker);
    let cursor = hud.cursor;
    let did = &hud.did;
    let map = &mut hud.pages.map;
    let mut order = None;
    // The list of marks beside the map has the keys while the player is in it.
    if did.now("legend") {
        hud.pages.legend = if hud.pages.legend.is_some() { None } else { Some(0) };
    }
    let in_list = hud.pages.legend.is_some();
    let mut flip = |row: usize| {
        if turn_kind(settings, kinds[row].icon) {
            order = Some(Do::Changed);
        }
    };
    if let Some(row) = &mut hud.pages.legend {
        let count = kinds.len();
        *row = (*row).min(count - 1);
        match step {
            Some("up") => *row = (*row + count - 1) % count,
            Some("down") => *row = (*row + 1) % count,
            // Left hides and right shows, or a held key would turn it over and over.
            Some(way) if kinds[*row].shown == (way == "less") => flip(*row),
            Some(_) => {}
            None if did.now("accept") => flip(*row),
            None => {}
        }
    }
    if let Some(at) = cursor.filter(|_| did.now("click"))
        && let Some(row) = kind_at(kinds.len(), at, w, h)
    {
        flip(row);
    }
    if in_list && did.now("clear") && !settings.hidden.is_empty() {
        settings.hidden.clear();
        order = Some(Do::Changed);
    }
    let axis = |more: &str, less: &str| did.is(more) as i8 as f32 - did.is(less) as i8 as f32;
    let keys = if in_list { Vec2::ZERO } else { Vec2::new(axis("more", "less"), axis("down", "up")) };
    let stick = hud.devices.turn * Vec2::new(1.0, -1.0);
    map.pan((keys + stick).clamp_length_max(1.0) * PAN * dt);
    let steps = did.now("mark-before") || did.now("mark-after");
    if steps || keys + stick != Vec2::ZERO {
        hud.laid = cursor;
    }
    // From mark to mark, the nearest to the player first; in the list only those of the kind that is picked.
    if steps {
        let picked = hud.pages.legend.and_then(|row| kinds.get(row)).map(|k| k.icon);
        let spot = |at: Vec2, icon| Mark { at, icon, far: false };
        match picked {
            Some(Icon::Marker) => spots = hud.gps.marker.iter().map(|at| spot(*at, Icon::Marker)).collect(),
            Some(Icon::Pad) => spots = hud.city.pads.iter().map(|at| spot(*at, Icon::Pad)).collect(),
            Some(icon) => spots.retain(|m| m.icon == icon),
            None => {}
        }
        spots.sort_by(|a, b| a.at.distance_squared(here).total_cmp(&b.at.distance_squared(here)));
        // Every mark is a place to centre on, even one beyond the chart's reach. The map settles its centre inside `reach`, so a
        // mark beyond it would never be found again: the cycle would start over at the nearest mark. So the reach takes in the marks.
        // Two marks on one spot (a shop and a pad, say) are one place: the centre finds its place by position, so a second one
        // would be found again at once and the cycle would stay on that spot.
        let mut places: Vec<Vec2> = Vec::new();
        for m in &spots {
            if !places.iter().any(|p| p.distance(m.at) < 1.0) {
                places.push(m.at);
            }
        }
        for p in &places {
            hud.city.reach = (hud.city.reach.0.min(*p), hud.city.reach.1.max(*p));
        }
        let now = places.iter().position(|p| p.distance(map.centre) < 1.0);
        let next = match now {
            Some(i) if did.now("mark-after") => (i + 1) % places.len(),
            Some(i) => (i + places.len() - 1) % places.len(),
            None => 0,
        };
        if let Some(place) = places.get(next) {
            map.centre = *place;
        }
    }
    // The marker goes right onto a mark that is under the cross or the mouse.
    let mark = |map: &MapView, marker: &mut Option<Vec2>, dot: (i32, i32)| {
        map.mark(marker, dot, w, h);
        if marker.is_some()
            && let Some(m) = map.mark_at(&spots, dot, w, h)
        {
            *marker = Some(m.at);
        }
    };
    map.zoom(4f32.powf(axis("zoom-in", "zoom-out") * dt), None, w, h);
    let wheel = did.now("wheel-up") as i8 - did.now("wheel-down") as i8;
    if wheel != 0 {
        map.zoom(1.25f32.powi(wheel as i32), cursor, w, h);
    }
    if did.now("accept") && !in_list {
        mark(map, &mut hud.gps.marker, MapView::middle(w, h));
    }
    if did.now("clear") && !in_list {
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
                mark(map, &mut hud.gps.marker, *at);
            }
            hud.drag = None;
        }
        _ => {}
    }
    map.settle(&hud.city, w, h);
    if did.now("cancel") && in_list {
        hud.pages.legend = None;
    } else if did.now("cancel") || did.now("map") {
        return hud.pages.back();
    }
    order
}

/// Shows or hides a kind of marks on both maps; false for those that stay.
fn turn_kind(settings: &mut Settings, icon: Icon) -> bool {
    if icon.stays() {
        return false;
    }
    if settings.hides(icon.name()) {
        settings.hidden.retain(|h| h != icon.name());
    } else {
        settings.hidden.push(icon.name().into());
    }
    true
}

/// The list beside the map: every kind there is at the moment, those the player hides too.
fn kinds(blips: Option<&Blips>, lines: &MapLines, city: &CityMap, settings: &Settings) -> Vec<Kind> {
    let there = |icon: Icon| match icon {
        Icon::Marker => true,
        Icon::Pad => !city.pads.is_empty(),
        Icon::Bus if !lines.0.is_empty() => true,
        _ => blips.is_some_and(|b| b.0.values().any(|b| icon_of(b.icon) == icon)),
    };
    let shown = |icon: Icon| !settings.hides(icon.name());
    ICONS.iter().filter(|(i, _)| there(*i) || !shown(*i)).map(|(i, _)| Kind { icon: *i, shown: shown(*i) }).collect()
}

/// Another system's menu, with the keys or buttons for it.
fn their_sheet(menu: &Menu, wallet: Option<&Wallet>, picture: &MenuPicture, mirror: &Mirror, bindings: &Bindings, side: Side) -> Sheet {
    let mut sheet = menu_sheet(menu, wallet, picture, mirror);
    let leave = if menu.owner == Menu::MUST_CHOOSE { "" } else { "  {cancel}: back" };
    sheet.hint = bindings.say(&format!("{{accept}}: choose{leave}"), side);
    sheet.note = commas(&bindings.say(&sheet.note, side));
    sheet
}

/// `$1150` as `$1,150`, as the player's own money stands above it. Not every system writes it like that.
fn commas(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        let (before, after) = rest.split_at(at + 1);
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        out += before;
        for (i, digit) in after[..digits].chars().enumerate() {
            if i > 0 && (digits - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(digit);
        }
        rest = &after[digits..];
    }
    out + rest
}

fn menu_sheet(menu: &Menu, wallet: Option<&Wallet>, picture: &MenuPicture, mirror: &Mirror) -> Sheet {
    let row = |r: &MenuRow| Row { text: r.text.clone(), right: commas(&r.right), greyed: r.greyed, ..Default::default() };
    let shown = picture.shown.clone().filter(|_| picture.owner == menu.owner);
    Sheet {
        title: menu.title.clone(),
        cash: match wallet {
            Some(w) if w.account > 0 => format!("{} · BANK {}", dollars(w.cash), dollars(w.account)),
            Some(w) => dollars(w.cash),
            None => String::new(),
        },
        dirty: wallet.filter(|w| w.dirty > 0).map(|w| dollars(w.dirty)).unwrap_or_default(),
        rows: menu.rows.iter().map(row).collect(),
        chosen: menu.chosen.min(menu.rows.len().saturating_sub(1)),
        note: menu.note.clone(),
        // The workshop shows the car beside its list.
        look: match menu.owner.as_str() {
            "workshop" => Look::Side,
            _ if menu.beside => Look::Side,
            // A large picture has the whole screen.
            owner if is_phone(owner) && !shown.as_ref().is_some_and(|p| p.large) => {
                if owner == "phone" && menu.title == "Phone" {
                    Look::PhoneHome
                } else {
                    Look::Phone
                }
            }
            _ => Look::Panel,
        },
        mirror: mirror.0.clone(),
        picture: shown,
        ..Default::default()
    }
}

// ---- facts --------------------------------------------------------------------------------------------------------------

fn load_city(town: Res<Town>, chart: Res<Chart>, mut hud: ResMut<Hud>, notes: Option<ResMut<HudNotes>>) {
    if !town.is_changed() && !chart.is_changed() {
        return;
    }
    hud.city = CityMap::of(&town.city, &chart);
    hud.city.read_districts(&town.folder);
    if let Some(mut notes) = notes {
        notes.levels = hud.city.levels.clone();
    }
    hud.roads = Roads::read(&town.folder).unwrap_or_else(|e| {
        warn!("no route lines: {e}");
        Roads::default()
    });
}

fn listen(
    time: Res<Time>,
    settings: Res<Settings>,
    (bindings, pad, ways, looks_out): (Res<Bindings>, Res<OnPad>, Ways, Res<LooksOut>),
    hush: Option<Res<Hush>>,
    on_air: Res<OnAir>,
    wallet: Option<Res<Wallet>>,
    player: Query<(Entity, &Body, Has<Dead>), With<Player>>,
    others: Query<(&Body, Has<Health>), Without<Player>>,
    (mut notices, mut lines, mut hints): (MessageReader<Notice>, MessageReader<Say>, MessageReader<Hint>),
    (mut fired, mut hurts, mut died, mut setbacks): (
        MessageReader<Fired>,
        MessageReader<Hurt>,
        MessageReader<Died>,
        MessageReader<Setback>,
    ),
    mut hud: ResMut<Hud>,
) {
    let hud = &mut *hud;
    let dt = hud.step(time.delta_secs());
    for left in [&mut hud.hit, &mut hud.kill, &mut hud.flash, &mut hud.arrested] {
        *left = (*left - dt).max(0.0);
    }
    // While a screen is open no hint can come, so the time for one stands still.
    if hud.pages.open().is_none() {
        hud.saved = (hud.saved - dt).max(0.0);
        hud.rings = (hud.rings - dt).max(0.0);
    }
    let place = ways.place();
    let side = if pad.0 { Side::Pad } else { Side::Keys };
    let places = Places::of(hud.canvas.width.max(320) as i32, hud.canvas.height.max(180) as i32);
    let lines_at = match &hud.screen {
        _ if !looks_out.0 => places.lines,
        Some(Screen::Play(s)) => places.said(s),
        _ => places.beside(),
    };
    hud.feed.room(lines_at.w - 8, ((lines_at.h - 3) / LINE) as usize);
    hud.bloom *= (-6.0 * dt).exp();
    hud.pains.retain_mut(|p| {
        p.left -= dt;
        p.left > 0.0
    });
    for n in notices.read() {
        // Held back while a play's pictures are taken: only the notices that answer the player's own choice are still shown.
        if hush.as_deref().is_some_and(|h| h.0) && !n.answer {
            continue;
        }
        let text = bindings.rekey(&n.text, side, place);
        if text.starts_with("Autosaved") || text.starts_with("Game saved") {
            hud.saved = FRESH;
        }
        if text.contains("phone") || text.contains("message") {
            hud.rings = FRESH;
        }
        // The pause page says itself what became of saving.
        if n.answer && hud.pages.tell(&text) {
            continue;
        }
        if n.answer { hud.feed.answer(&text, n.big) } else { hud.feed.notice(&text, n.big) }
    }
    for h in hints.read() {
        hud.tips.send(&h.id, &h.title, &h.text, settings.tips);
    }
    for l in lines.read().filter(|_| settings.subtitles) {
        let rank = match l.kind {
            Spoken::Mission => Rank::Mission,
            Spoken::Force => Rank::Force,
            Spoken::Warning => Rank::Warning,
            Spoken::Street => Rank::Street,
        };
        hud.feed.say(if settings.names { &l.who } else { "" }, &l.text, l.seconds, rank);
    }
    if hud.radio != *on_air {
        let text = |r: &OnAir| format!("{}{}{}", r.station, if r.title.is_empty() { "" } else { " - " }, r.title);
        // Whoever looks for a station does not want to read afterwards which ones they passed.
        hud.feed.forget(&text(&hud.radio));
        hud.radio = on_air.clone();
        if !on_air.station.is_empty() {
            hud.feed.notice(&text(&hud.radio), false);
        }
    }
    if let Some(w) = wallet {
        hud.feed.cash(w.cash);
        hud.feed.dirty(w.dirty);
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
    clock: Option<Res<'w, Clock>>,
    mirror: Res<'w, Mirror>,
    suspicion: Res<'w, Suspicion>,
    sought: Res<'w, Sought>,
    calling: Res<'w, Calling>,
    ways: Ways<'w, 's>,
    bars: Res<'w, Bars>,
    fuel: Res<'w, FuelGauge>,
    boost: Res<'w, BoostGauge>,
    curtain: Res<'w, Curtain>,
    loading: Res<'w, Loading>,
    title: Res<'w, AtTitle>,
    book: Res<'w, SaveBook>,
    pad: Res<'w, OnPad>,
    looks_out: Res<'w, LooksOut>,
    party: Res<'w, Party>,
    eyes: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<Camera3d>>,
    lines: Res<'w, MapLines>,
    grounds: Res<'w, MapGrounds>,
    names: Res<'w, MapNames>,
    map_seldom: Res<'w, MapSeldom>,
    wheel: Res<'w, Wheel>,
    scope: Res<'w, Scope>,
    picture: Res<'w, MenuPicture>,
    finder: Res<'w, Finder>,
    photo: Res<'w, PhotoMode>,
    film: Res<'w, Film>,
    veil: Res<'w, Veil>,
    card: Res<'w, GameCard>,
    fitted: Res<'w, Fitted>,
    player: Query<'w, 's, PlayerParts, With<Player>>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle, Option<&'static Gear>, Has<OffRoad>)>,
}

fn show(
    time: Res<Time>,
    game: Around,
    mut settings: ResMut<Settings>,
    mut bindings: ResMut<Bindings>,
    mut picture: ResMut<HudPicture>,
    mut images: ResMut<Assets<Image>>,
    mut hud: ResMut<Hud>,
    mut marker: ResMut<Marker>,
    mut page: ResMut<PageNow>,
    mut notes: Option<ResMut<HudNotes>>,
    parts: Option<ResMut<parts::Parts>>,
    offers: Res<RingOffers>,
) {
    let hud = &mut *hud;
    marker.set_if_neq(Marker(hud.gps.marker));
    hud.coarse = notes.is_some();
    let mut dt = hud.step(time.delta_secs());
    if let Some(n) = &mut notes {
        n.waited += dt;
        let playing = matches!(hud.screen, Some(Screen::Play(_))) && hud.pages.open().is_none() && game.menu.owner.is_empty();
        if playing && n.waited < n.pause {
            return;
        }
        dt = std::mem::take(&mut n.waited);
    }
    let size = picture.size.max(UVec2::new(320, 180));
    if (hud.canvas.width, hud.canvas.height) != (size.x as usize, size.y as usize) {
        let new = if notes.is_some() { Canvas::noting } else { Canvas::new };
        hud.canvas = new(size.x as usize, size.y as usize);
        hud.screen = None;
        // A new one, as the graphics card would go on showing the old size under the same handle.
        let size = if notes.is_some() { UVec2::ONE } else { size };
        if images.get(&picture.image).is_none_or(|i| i.size() != size) {
            picture.image = images.add(blank(size));
        }
    }
    let manner = Manner { contrast: settings.contrast, colours: settings.colours, back: settings.back };
    if hud.canvas.manner != manner {
        hud.canvas.manner = manner;
        hud.screen = None;
    }
    let now = time.elapsed_secs_f64();
    let side = if game.pad.0 { Side::Pad } else { Side::Keys };

    follow_friend(hud, &game.party);
    // The route is kept up while a screen is open too, so that a new marker shows its line at once.
    let car = game.player.single().ok().and_then(|p| Some((game.cars.get(p.3?.car).ok()?, p.3?.seat)));
    if let Ok((body, ..)) = game.player.single() {
        let facing = car.map(|((b, ..), _)| Vec2::new(b.yaw.sin(), b.yaw.cos()));
        let mission = game.blips.iter().flat_map(|b| b.0.values()).find(|b| b.icon == BlipIcon::Goal).map(|b| flat(b.at));
        hud.gps.on_map = hud.pages.open() == Some(Page::Map);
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
    } else if (game.film.on || game.film.black > 0.0) && (game.title.0 || hud.pages.open().is_none()) {
        Screen::Film(film_shown(&game.film, &*desk.settings, desk.bindings, side))
    } else if hud.pages.open() == Some(Page::Map) {
        Screen::Map(Box::new(map_shown(hud, &game, &*desk.settings, desk.bindings, side)))
    } else if let Some(sheet) = hud.pages.sheet(&desk) {
        Screen::Sheet(sheet)
    } else if !game.menu.owner.is_empty() {
        let mut sheet = their_sheet(&game.menu, game.wallet.as_deref(), &game.picture, &game.mirror, desk.bindings, side);
        if is_phone(&game.menu.owner)
            && let Some(clock) = &game.clock
        {
            sheet.corner = format!("{:02}:{:02}", clock.hour as u32, (clock.hour.fract() * 60.0) as u32);
        }
        Screen::Sheet(sheet)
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
        Screen::Play(Box::new(play_shown(hud, &game, &*desk.settings, desk.bindings, side, dt, now, &offers)))
    };
    // A shop, the phone or the black after a death: the city goes on behind it.
    if matches!(next, Screen::Sheet(_) | Screen::Down { .. } | Screen::Cabinet(..)) && hud.pages.open().is_none() {
        hud.feed.hidden(dt);
    }
    if hud.screen.as_ref() == Some(&next) {
        return;
    }
    let places = Places::of(hud.canvas.width as i32, hud.canvas.height as i32);
    page.set_if_neq(page_now(&next, &places, hud.pages.open().is_some()));
    let c = &mut hud.canvas;
    match &next {
        Screen::Nothing => c.wipe(c.whole()),
        Screen::Loading(part) => draw_loading(c, *part as f32 / 160.0),
        Screen::Sheet(sheet) => sheet.draw(c),
        Screen::Map(map) => map.draw(c, &hud.city),
        Screen::Down { arrested, step } => draw_down(c, *arrested, *step),
        Screen::Finder(finder) => finder.draw(c),
        Screen::Film(film) => film.draw(c),
        Screen::Cabinet(drawing, words) => draw_cabinet(c, drawing, words),
        Screen::Play(shown) => {
            let last = if let Some(Screen::Play(last)) = &hud.screen { Some(&**last) } else { None };
            view::draw(c, &hud.city, shown, last);
        }
    }
    hud.screen = Some(next);
    if let (Some(mut notes), Some(orders)) = (notes, &mut c.orders) {
        notes.orders.append(orders);
        return;
    }
    let Some((from, to)) = c.dirty.take() else { return };
    if let Some(mut parts) = parts {
        // Bevy is told nothing of it, or it would send the whole.
        if let Some(data) = images.get_mut_untracked(&picture.image).and_then(|i| i.data.as_mut()) {
            parts.note(picture.image.id(), data, &c.dots, c.width, from..to);
        }
    } else if let Some(mut image) = images.get_mut(&picture.image)
        && let Some(data) = &mut image.data
    {
        let row = c.width * 4;
        data[from * row..to * row].copy_from_slice(&c.dots[from * row..to * row]);
    }
}

/// `own`: a page of the HUD is open, and not another system's menu.
fn page_now(screen: &Screen, places: &Places, own: bool) -> PageNow {
    match screen {
        Screen::Sheet(sheet) if own => PageNow {
            title: if sheet.look == Look::Title { "Title".into() } else { sheet.title.clone() },
            rows: sheet.rows.iter().map(|r| (r.text.clone(), format!("{} {}", r.right, r.third).trim().into())).collect(),
            chosen: sheet.chosen,
            note: sheet.note.clone(),
            tip: String::new(),
        },
        Screen::Map(map) => {
            let row = |k: &Kind| (k.icon.name().to_owned(), if k.shown { "shown" } else { "hidden" }.to_owned());
            PageNow {
                title: "Map".into(),
                rows: map.focus.iter().flat_map(|_| &map.kinds).map(row).collect(),
                chosen: map.focus.unwrap_or(0),
                note: map.status.clone(),
                tip: String::new(),
            }
        }
        Screen::Play(shown) if !shown.over_the_tip(places) => PageNow { tip: shown.tip.title.clone(), ..Default::default() },
        _ => PageNow::default(),
    }
}

fn film_shown(film: &Film, settings: &Settings, bindings: &Bindings, side: Side) -> FilmShown {
    let part = |v: f32, steps: u8| (v.clamp(0.0, 1.0) * steps as f32).round() as u8;
    let (who, text) = film.line.split_once(": ").unwrap_or(("", &film.line));
    let line = LineShown { who: if settings.names { who.into() } else { String::new() }, text: text.into() };
    let key = if side == Side::Pad { bindings.label("accept", side) } else { "Space".into() };
    FilmShown {
        bars: part(film.bars, 16),
        black: part(film.black, 32),
        line: if settings.subtitles { line } else { LineShown::default() },
        card: film.card.as_ref().map(|c| CardShown {
            text: c.text.clone(),
            under: c.under.clone(),
            title: c.title,
            there: part(c.there, 16),
        }),
        ring: part(film.ring, RING),
        hint: match (film.hint, film.tap) {
            (false, _) => String::new(),
            (true, false) => format!("Hold {key} to skip"),
            (true, true) => format!("{key}: back to the game"),
        },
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
            if let Some(&[r, g, b, cover]) = d.dots.get(from..from + 4) {
                c.put(x as usize, y as usize, [r, g, b, cover]);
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

fn icon_of(icon: BlipIcon) -> Icon {
    match icon {
        BlipIcon::Mission => Icon::Mission,
        BlipIcon::Goal => Icon::Goal,
        BlipIcon::Shop => Icon::Shop,
        BlipIcon::Garage => Icon::Garage,
        BlipIcon::Police => Icon::Police,
        BlipIcon::Enemy => Icon::Enemy,
        BlipIcon::Car => Icon::Car,
        BlipIcon::Air => Icon::Air,
        BlipIcon::Event => Icon::Event,
        BlipIcon::Bus => Icon::Bus,
        BlipIcon::Find => Icon::Find,
        BlipIcon::Home => Icon::Home,
        BlipIcon::Work => Icon::Work,
        BlipIcon::Sport => Icon::Sport,
        BlipIcon::Bicycle => Icon::Bicycle,
        BlipIcon::Fuel => Icon::Fuel,
        BlipIcon::Cash => Icon::Cash,
    }
}

/// What both maps show, without the kinds the player hides.
fn marks(hud: &Hud, blips: Option<&Blips>, settings: &Settings) -> Vec<Mark> {
    let own = hud.gps.marker.map(|at| Mark { at, icon: Icon::Marker, far: true });
    let all = blips.iter().flat_map(|b| b.0.values()).map(|b| Mark { at: flat(b.at), icon: icon_of(b.icon), far: b.far });
    all.filter(|m| settings.hidden.is_empty() || !settings.hides(m.icon.name())).chain(own).collect()
}

fn search(game: &Around, steady: bool, now: f64) -> Option<Search> {
    let wanted = game.wanted.as_deref().filter(|w| w.stars > 0)?;
    let told = &game.suspicion;
    let known = flat(wanted.last_known?);
    let (at, radius) = if told.radius > 0.0 { (told.middle, told.radius) } else { (known, 40.0 + 20.0 * wanted.stars as f32) };
    let ink = if wanted.seen {
        RED
    } else if steady || (now * 2.8) as i64 % 2 == 0 {
        BLUE
    } else {
        DIM
    };
    Some(Search { at, radius, wide: told.wide, ink })
}

fn grounds(all: &MapGrounds) -> Vec<Search> {
    all.0.iter().map(|g| Search { at: g.at, radius: g.radius, wide: 0.0, ink: [g.ink[0], g.ink[1], g.ink[2], 255] }).collect()
}
/// Whose ground a place is.
fn ground_at(all: &MapGrounds, at: Vec2) -> &str {
    all.0.iter().find(|g| g.at.distance(at) < g.radius).map_or("", |g| &g.name)
}

fn route_ink(gps: &Gps) -> crate::canvas::Ink {
    if gps.to_marker() { ROUTE_MARKER } else { ROUTE_GOAL }
}

/// What the player is told of a mark: its own name, or else its kind.
fn name_of<'a>(m: &Mark, blips: Option<&Blips>, names: &'a MapNames) -> &'a str {
    let same = |b: &Blip| flat(b.at) == m.at && icon_of(b.icon) == m.icon;
    let mut there = blips.iter().flat_map(|b| &b.0).filter(|(_, b)| same(b));
    there.find_map(|(key, _)| names.0.get(key)).map_or(m.icon.name(), String::as_str)
}

fn map_shown(hud: &Hud, game: &Around, settings: &Settings, bindings: &Bindings, side: Side) -> MapShown {
    let body = game.player.single().map_or(Body::default(), |p| *p.0);
    let place = hud.city.district(hud.pages.map.centre).map_or("", |d| d.name());
    let to = hud.gps.describe();
    let hint = match (side, hud.pages.legend) {
        (_, Some(_)) => "{accept}: show, hide  {mark-after}: next  {clear}: show all  {cancel}: back",
        (Side::Keys, _) => "Click: mark  Wheel: zoom  {legend}: list  {mark-after}: next  {cancel}: back",
        (Side::Pad, _) => "{accept}: mark  {legend}: list  {zoom-out} {zoom-in}: zoom  {mark-before} {mark-after}: next  {cancel}: back",
    };
    let marks = marks(hud, game.blips.as_deref(), settings);
    let track = |l: &MapLine| Track { name: l.name.clone(), ink: [l.ink[0], l.ink[1], l.ink[2], 255], path: l.path.clone() };
    let most = if settings.hides(Icon::Bus.name()) { 0 } else { MOST_LINES };
    let lines: Vec<Track> = game.lines.0.values().take(most).map(track).collect();
    // What the mouse or the cross is on.
    let (w, h) = (hud.canvas.width as i32, hud.canvas.height as i32);
    let on_map = |at: &(i32, i32)| crate::pages::map_places(w, h).0.holds(at.0, at.1);
    let dot = hud.cursor.filter(|at| side == Side::Keys && hud.laid != Some(*at)).filter(on_map).unwrap_or(MapView::middle(w, h));
    let map = &hud.pages.map;
    let thing = match map.mark_at(&marks, dot, w, h) {
        Some(m) => name_of(m, game.blips.as_deref(), &game.names),
        None => map.line_at(&lines, dot, w, h).map_or_else(|| ground_at(&game.grounds, map.world(dot, w, h)), |l| l.name.as_str()),
    };
    let status = [thing, place, &to].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  -  ");
    let others = game.party.players.iter().filter(|p| !p.me);
    MapShown {
        friends: others.map(|p| (flat(p.at), p.number, p.name.clone())).collect(),
        view: hud.pages.map,
        player: flat(body.at),
        face: Vec2::new(body.yaw.sin(), body.yaw.cos()),
        marks,
        route: hud.gps.route.iter().flat_map(|r| r.ahead()).collect(),
        route_ink: route_ink(&hud.gps),
        search: search(game, true, 0.0),
        grounds: grounds(&game.grounds),
        lines,
        kinds: kinds(game.blips.as_deref(), &game.lines, &hud.city, settings),
        focus: hud.pages.legend,
        status,
        hint: bindings.say(hint, side),
        contrast: settings.contrast,
    }
}

/// How far off a friend's name is still written over them.
const NAMED: f32 = 150.0;

/// Names over the others and the score of the game between them.
fn party_shown(game: &Around, (w, h): (i32, i32)) -> PartyShown {
    let party = &*game.party;
    if !party.live() {
        return PartyShown::default();
    }
    let eye = game.eyes.iter().find(|(camera, _)| camera.is_active);
    let names = party.players.iter().filter(|p| !p.me).filter_map(|p| {
        let (camera, place) = eye?;
        let head = p.at + Vec3::Y * 2.2;
        if place.translation().distance(head) > NAMED {
            return None;
        }
        let ndc = camera.world_to_ndc(place, head)?;
        if ndc.x.abs() > 1.0 || ndc.y.abs() > 1.0 || !(0.0..=1.0).contains(&ndc.z) {
            return None;
        }
        let (x, y) = ((ndc.x + 1.0) / 2.0 * w as f32, (1.0 - ndc.y) / 2.0 * h as f32);
        Some((x.round() as i32, y.round() as i32, p.number, p.name.clone()))
    });
    PartyShown { names: names.collect(), scores: party.scores.clone(), seconds_left: party.seconds_left }
}

/// The player's marker goes after the friend it was put on, until somebody puts it elsewhere or takes it away.
fn follow_friend(hud: &mut Hud, party: &Party) {
    let Some(follow) = &mut hud.follow else { return };
    let Some(friend) = party.player(follow.number) else {
        hud.follow = None;
        return;
    };
    let at = flat(friend.at);
    if follow.at.is_some_and(|last| hud.gps.marker != Some(last)) {
        hud.follow = None;
    } else if follow.at.is_none_or(|last| last.distance(at) > 25.0) {
        (follow.at, hud.gps.marker) = (Some(at), Some(at));
    }
}

fn play_shown(
    hud: &mut Hud,
    game: &Around,
    settings: &Settings,
    bindings: &Bindings,
    side: Side,
    dt: f32,
    now: f64,
    offers: &RingOffers,
) -> Shown {
    let Ok((body, health, act, seated)) = game.player.single() else { return Shown::default() };
    let car = seated.and_then(|s| Some((game.cars.get(s.car).ok()?, s.seat)));
    let places = Places::of(hud.canvas.width as i32, hud.canvas.height as i32);
    let (at, velocity, yaw) = car.map_or((body.at, body.velocity, body.yaw), |((b, ..), _)| (b.at, b.velocity, b.yaw));
    let speed = flat(velocity).length();
    let face = Vec2::new(yaw.sin(), yaw.cos());
    let look = game.view.as_deref().map(|v| flat(v.forward)).filter(|l| l.length_squared() > 1e-4).unwrap_or(face).normalize_or(NORTH);
    let wanted = game.wanted.as_deref().copied().unwrap_or_default();
    let steady = settings.steady();
    let search = search(game, steady, now);

    // On a slow processor it stays for a few frames as it is, with everything on it.
    hud.map_age += dt;
    let last = match &hud.screen {
        Some(Screen::Play(last)) if game.map_seldom.0 && hud.map_age < SELDOM => last.map.clone(),
        _ => None,
    };
    if last.is_none() {
        hud.map_age = 0.0;
    }
    let others: Vec<(Vec2, u8, &str)> =
        game.party.players.iter().filter(|p| !p.me).map(|p| (flat(p.at), p.number, p.name.as_str())).collect();
    let map = last.unwrap_or_else(|| {
        SmallMap::new(
            places.map,
            SmallMapInput {
                at: flat(at),
                look,
                face,
                radius: map_radius(speed, flat(at), search),
                round: settings.round_map,
                turning: settings.turn_map,
                contrast: settings.contrast,
                marks: &marks(hud, game.blips.as_deref(), settings),
                route: &mut hud.gps.route.iter().flat_map(|r| r.ahead()),
                route_ink: route_ink(&hud.gps),
                search,
                grounds: &grounds(&game.grounds),
            },
        )
        .with_friends(places.map, &others)
    });
    let part = |v: f32, full: f32| (v / full.max(1.0) * 100.0).ceil().clamp(0.0, 100.0) as u8;
    let vitals = Vitals { health: part(health.now, health.full), armour: part(health.armour, 100.0), flash: hud.flash > 0.0 && !steady };

    let cooling = wanted.stars > 0 && wanted.cooling > 0.0 && !wanted.seen;
    let notice = if wanted.seen { 1.0 } else { game.suspicion.notice };
    let stars = Stars {
        lit: wanted.stars.min(5),
        dark: cooling && !steady && (now * 4.0) as i64 % 2 == 1,
        grey: cooling && steady,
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

    let place = game.ways.place();
    let goal = game.goal.as_deref().filter(|g| !g.text.is_empty()).map_or(GoalShown::default(), |g| GoalShown {
        text: bindings.say_in(&g.text, side, place),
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

    // A game within the game has all the keys: no prompt of others counts meanwhile.
    let hint = game.prompt.as_deref().filter(|_| game.card.title.is_empty() || game.card.beside).map_or_else(String::new, |p| p.line());
    // The ring of a vehicle has the keys on its plates: the line about the keys stays away while it is open.
    let prompt = if hud.ring.open { String::new() } else { bindings.rekey(&hint, side, place) };
    let notice = hud.feed.first_notice();
    let line = hud.feed.first_line();
    let small = hint.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| small.contains(w));
    let places = Places::of(hud.canvas.width as i32, hud.canvas.height as i32);
    let covered = matches!(&hud.screen, Some(Screen::Play(s)) if s.over_the_tip(&places));
    let moment = Moment {
        // At the dials the words are where the tip is, and sometimes the bar.
        quiet: notice.big || game.looks_out.0 && (covered || !line.text.is_empty()),
        driving: car.is_some(),
        wanted: wanted.stars > 0,
        by_car: says(&["get in", "get on", "steal", "jack"]),
        by_shop: says(&["shop", "buy", "browse", "garage", "counter"]),
        swims: place == SWIM,
        flies: place == AIR,
        sneaks: wanted.stars == 0 && game.suspicion.notice > 0.05 || says(&["take down"]),
        saved: hud.saved > 0.0,
        rings: hud.rings > 0.0,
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
    let tip = if !card.text.is_empty() || !card.board.is_empty() {
        let say = |text: &str| bindings.say_in(text, side, place);
        TipShown {
            title: card.title.clone(),
            text: say(&card.text),
            hint: say(&card.hint),
            tall: card.beside,
            board: card.board.clone(),
            page: 0,
        }
    } else {
        // The card of the vehicle lists what it has, as the ring does: the same fields, each with its key.
        let craft = game.fitted.craft;
        let driving = car.is_some() && game.fitted.driving && craft != Craft::Nothing;
        let keys = hud.tips.card(dt, driving, settings.tips, moment.quiet).then(|| {
            let (title, lines) = ring::card(craft, &ring::fields(craft, &game.fitted));
            (title, bindings.say_in(&lines, side, place))
        });
        let hint = || if bindings.label("hide-tip", side).is_empty() { String::new() } else { bindings.say(HINT, side) };
        if let Some((title, text)) = keys {
            TipShown { title: title.into(), text, tall: true, board: Vec::new(), hint: hint(), page: (now / CARD_PAGE) as usize }
        } else {
            let tip = if settings.tips { hud.tips.step(dt, &moment) } else { None };
            tip.map_or(TipShown::default(), |t| TipShown {
                title: t.title.into(),
                text: bindings.say_in(t.text, side, place),
                tall: false,
                board: Vec::new(),
                hint: hint(),
                page: 0,
            })
        }
    };

    let shown = Shown {
        party: party_shown(game, (hud.canvas.width as i32, hud.canvas.height as i32)),
        map: Some(map),
        vitals: Some(vitals),
        stars,
        money: hud.feed.money(),
        gun,
        sought: SoughtShown {
            signs: if wanted.stars > 0 { game.sought.signs.clone() } else { Vec::new() },
            known: game.sought.known,
            call: game.calling.0.clone().map(|who| (who, bindings.label("phone", side).to_string())),
        },
        goal,
        notice,
        aim,
        tip,
        flight: game.ways.flight.0.as_ref().map(|f| FlightShown {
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
        line,
        dials: game.looks_out.0,
        dash: car.map(|((b, v, gear, off_road), _)| Dash {
            speed: (speed * 3.6).round() as u32,
            gear: if off_road { ' ' } else { gear_letter(gear.map_or_else(|| guess_gear(flat(b.velocity).dot(face)), |g| g.0)) },
            shape: (v.shape * 100.0).ceil().clamp(0.0, 100.0) as u8,
            fuel: game.fuel.0.map(|f| (f * 100.0).ceil().clamp(0.0, 100.0) as u8),
            boost: game.boost.0.map(|b| (b * 100.0).round().clamp(0.0, 100.0) as u8),
            arrows: match v.blinker {
                _ if !steady && (now * 3.0) as i64 % 2 == 1 => (false, false),
                b => (b == -1 || b == 2, b == 1 || b == 2),
            },
            radio: hud.radio.station.clone(),
        }),
        wheel: None,
        ring: None,
        veil: (game.veil.0.clamp(0.0, 1.0) * 5.0).round() as u8,
    };
    // The ring of the vehicle lies over the tip and the notices, as the weapon wheel does.
    let shown = match ring_shown(hud, game, car.map(|(c, _)| c.1), &shown.gun, bindings, side) {
        Some(ring) => {
            Shown { ring: Some(ring), notice: Default::default(), aim: Default::default(), tip: Default::default(), bar: None, ..shown }
        }
        None => shown,
    };
    // The one ring (F6), while the trial is on, is the only ring: it stands where the wheel and the vehicle ring stood.
    if let Some(one) = one_ring_picture(hud, offers, bindings, side) {
        return Shown {
            ring: Some(one),
            wheel: None,
            notice: Default::default(),
            aim: Default::default(),
            tip: Default::default(),
            bar: None,
            ..shown
        };
    }
    // What lies under the wheel waits.
    match &game.wheel.0 {
        Some(w) => Shown {
            wheel: Some(crate::view::WheelShown {
                hint: bindings.say_in(&w.hint, side, place),
                // A pad has no such buttons.
                keys: if side == Side::Keys { WEAPON_KEYS.map(|id| bindings.label(id, side)) } else { Default::default() },
                ..w.clone()
            }),
            notice: Default::default(),
            aim: Default::default(),
            tip: Default::default(),
            bar: None,
            ..shown
        },
        None => shown,
    }
}

/// The systems of the one ring (F6). `one_ring_open` runs in `RingSet::Input`, after the keys are read; providers fill `RingOffers` in
/// `RingSet::Offer`; `one_ring_step` moves the ring in `RingSet::Show`, after the offers are tidied, and hands back what was chosen.
fn one_ring_open(mut hud: ResMut<Hud>, mut pressed: ResMut<Pressed>, mut open: ResMut<RingOpen>, mut chose: MessageReader<Chose>) {
    // A choice made last frame is what its key presses now, as the old ring pressed it (see `one_ring::doing_of`).
    let chosen: Vec<&'static str> = chose.read().filter_map(|c| crate::one_ring::doing_of(&c.key)).collect();
    if !oc_contract::ring::trial() {
        open.0 = false;
        return;
    }
    let tab = hud.did.now("wheel") || hud.did.now("ring");
    if !hud.one.open && tab && pressed.focus == Focus::Game {
        hud.one.open();
    } else if hud.one.open && tab {
        hud.one.close();
    }
    if !hud.one.open {
        open.0 = false;
        press(&mut hud, &mut pressed, &chosen);
        return;
    }
    // The ring takes the keys while it is open: nothing walks, fires or turns the camera. Pause stays.
    let did = &hud.did;
    let back = did.now("aim") || did.now("car-aim") || did.now("cancel") || did.now("pause");
    let pad_south = hud.devices.pad.just.contains(&"Pad.South");
    let act = !back && (did.now("fire") || did.now("car-fire") || did.now("interact") || pad_south);
    let step = did.now("forward") as i32 + did.now("right") as i32 - did.now("back") as i32 - did.now("left") as i32;
    let input = crate::one_ring::Input { look: hud.one_look, step, act, back };
    // The number keys and the wheel of the mouse keep working: they choose weapons, and the ring shows them.
    let kept = |a: &Action| matches!(a, Action::Pause | Action::Weapon(_) | Action::NextWeapon | Action::LastWeapon);
    pressed.down.retain(kept);
    pressed.just.retain(kept);
    pressed.step = Vec2::ZERO;
    pressed.look = Vec2::ZERO;
    hud.one_input = input;
    open.0 = true;
    press(&mut hud, &mut pressed, &chosen);
}

/// Presses the doings of the choices: into the keys and into the actions, for this frame.
fn press(hud: &mut Hud, pressed: &mut Pressed, chosen: &[&'static str]) {
    for &id in chosen {
        hud.did.just.push(id);
        hud.did.down.push(id);
        for (doing, action) in ACTIONS {
            if doing == id {
                pressed.just.push(action);
                pressed.down.push(action);
            }
        }
    }
}

/// What the one ring (F6) offers for the vehicle the player sits in, and the phone for everybody: the controls of the vehicle (grouped
/// when there are more than four), the radio of the vehicle, and the phone.
fn offer_vehicle(game: Around, hud: Res<Hud>, mut offers: ResMut<RingOffers>) {
    offers.offer(Entry::top(oc_contract::ring::PHONE, "Phone"));
    let Some(((_, v, _, _), _)) = game.player.single().ok().and_then(|p| Some((game.cars.get(p.3?.car).ok()?, p.3?.seat))) else {
        return;
    };
    let fitted = &game.fitted;
    let gun = Gun::default();
    let controls: Vec<ring::Field> =
        ring::fields(fitted.craft, fitted).into_iter().filter(|f| !matches!(f.id, "radio" | "last-radio" | "car-weapon")).collect();
    let place = if controls.len() > 4 { oc_contract::ring::GROUP_CONTROLS } else { oc_contract::ring::TOP };
    for f in &controls {
        let (state, lit) = field_fact(&hud, &game, Some(v), &gun, f.id);
        offers.offer(Entry::within(place, format!("car:{}", f.id), f.name).state(state).lit(lit));
    }
    if fitted.radio {
        let cold = fitted.cold;
        let station = hud.radio.station.clone();
        let state = if cold {
            "no current".to_string()
        } else if station.is_empty() {
            "off".to_string()
        } else {
            station
        };
        let lit = !cold && state != "off";
        for (key, name) in [("radio:next", "Next station"), ("radio:back", "Last station")] {
            let e = Entry::within(oc_contract::ring::GROUP_RADIO, key, name).state(state.clone()).lit(lit);
            offers.offer(if cold { e.disabled() } else { e });
        }
    }
}

/// Empties the offers of the last frame, every frame.
fn offers_clear(mut offers: ResMut<RingOffers>) {
    offers.0.clear();
}

/// Sorts the offers and adds the standard groups, only while the ring is open.
fn offers_tidy(mut offers: ResMut<RingOffers>) {
    offers.tidy();
}

/// Moves the one ring by this frame's input, over what the providers offered, and sends the choice out as a `Chose`.
fn one_ring_step(mut hud: ResMut<Hud>, offers: Res<RingOffers>, mut chose: MessageWriter<Chose>, mut open: ResMut<RingOpen>) {
    let input = std::mem::take(&mut hud.one_input);
    if !hud.one.open {
        open.0 = false;
        return;
    }
    if let crate::one_ring::Outcome::Chose(c) = hud.one.step(input, &offers) {
        chose.write(c);
    }
    open.0 = hud.one.open;
}

/// The one ring's picture, while it is open and the trial is on: it replaces the old weapon wheel and the vehicle ring.
fn one_ring_picture(hud: &Hud, offers: &RingOffers, bindings: &Bindings, side: Side) -> Option<view::RingShown> {
    (hud.one.open && oc_contract::ring::trial()).then(|| crate::one_ring::picture(offers, &hud.one, |k| bindings.label(k, side)))
}

/// What a field of the vehicle says of itself: its state in words, and whether it is on, which shows on its plate without pointing.
fn field_fact(hud: &Hud, game: &Around, car: Option<&Vehicle>, gun: &Gun, id: &str) -> (String, bool) {
    let radio = hud.radio.station.clone();
    match id {
        "radio" | "last-radio" if game.fitted.cold => ("no current".into(), false),
        "radio" | "last-radio" if radio.is_empty() => ("off".into(), false),
        "radio" | "last-radio" => (radio, true),
        "lights" => car.map_or((String::new(), false), |v| (if v.lights { "on" } else { "off" }.into(), v.lights)),
        "signal-left" => car.map_or((String::new(), false), |v| (if v.blinker == -1 { "on" } else { "off" }.into(), v.blinker == -1)),
        "signal-right" => car.map_or((String::new(), false), |v| (if v.blinker == 1 { "on" } else { "off" }.into(), v.blinker == 1)),
        "hazards" => car.map_or((String::new(), false), |v| (if v.blinker == 2 { "on" } else { "off" }.into(), v.blinker == 2)),
        "boost" => (game.boost.0.map_or(String::new(), |b| format!("{:.0}%", (b * 100.0).clamp(0.0, 100.0))), false),
        "car-weapon" if gun.name.is_empty() => ("hands".into(), false),
        "car-weapon" => (gun.name.clone(), false),
        _ => (String::new(), false),
    }
}

/// The ring of the vehicle while it is open: its fields round the middle, and what the one pointed at is called, what it is in, and
/// the key for it.
fn ring_shown(hud: &Hud, game: &Around, car: Option<&Vehicle>, gun: &Gun, bindings: &Bindings, side: Side) -> Option<view::RingShown> {
    if !hud.ring.open {
        return None;
    }
    let fields = ring::fields(game.fitted.craft, &game.fitted);
    let fact = |id: &str| field_fact(hud, game, car, gun, id);
    let at = hud.ring.at.filter(|i| *i < fields.len());
    let (name, state, key) = match at {
        Some(i) => {
            let f = fields[i];
            (f.name.to_string(), fact(f.id).0, bindings.label(f.id, side))
        }
        None => Default::default(),
    };
    // Each plate has its labels in the order the picture takes them: the key with the short name, the key with the tiny name, the short
    // name, the tiny name. So a plate shows its key whenever the key and a word fit it, and the word without the key when they do not.
    let plates = fields
        .iter()
        .map(|f| {
            let key = bindings.label(f.id, side);
            let tiny = ring::tiny(f);
            let mut labels = Vec::new();
            if !key.is_empty() {
                labels.push(format!("{key} {}", f.short));
                labels.push(format!("{key} {tiny}"));
            }
            labels.push(f.short.to_string());
            labels.push(tiny.to_string());
            view::RingPlate { labels, lit: fact(f.id).1, off: false }
        })
        .collect();
    let name_short = at.map(|i| fields[i].short.to_string()).unwrap_or_default();
    Some(view::RingShown { plates, at, name, name_short, state, key, acting: hud.ring.acting.is_some() })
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

#[cfg(test)]
mod one_ring_tests {
    use super::*;
    use oc_contract::ring::{GROUP_GUNS, PHONE};

    /// What the test has seen chosen, in order.
    #[derive(Resource, Default)]
    struct Taken(Vec<String>);

    fn provide(mut offers: ResMut<RingOffers>) {
        offers.offer(Entry::top("car:lights", "Lights").lit(true));
        offers.offer(Entry::within(GROUP_GUNS, "weapon:pistol", "Pistol").state("12 rounds"));
        offers.offer(Entry::within(GROUP_GUNS, "weapon:rifle", "Rifle").disabled());
        offers.offer(Entry::top(PHONE, "Phone"));
    }

    fn take(mut chose: MessageReader<Chose>, mut taken: ResMut<Taken>) {
        for c in chose.read() {
            taken.0.push(c.key.clone());
        }
    }

    /// One frame with these keys just pressed, and the pointer at `at` in the plates as they stand now.
    fn frame(app: &mut App, just: &[&'static str], at: Option<&str>) {
        {
            let world = app.world_mut();
            let plates = {
                let hud = world.resource::<Hud>();
                let offers = world.resource::<RingOffers>();
                at.map(|key| crate::one_ring::Plates::of(offers, &hud.one.path, 0).index_of(key))
            };
            let mut hud = world.resource_mut::<Hud>();
            hud.did.just = just.to_vec();
            hud.did.down = Vec::new();
            if let Some(plate) = plates {
                hud.one.at = plate;
            }
        }
        app.update();
    }

    #[test]
    fn tab_opens_the_one_ring_the_keys_take_a_group_then_a_leaf_and_back_closes_it() {
        // Set before anything reads the gate, which is read once for the whole test binary.
        unsafe { std::env::set_var("OC_ONE_RING", "1") };
        let mut app = App::new();
        app.init_resource::<Hud>()
            .init_resource::<Pressed>()
            .init_resource::<RingOffers>()
            .init_resource::<RingOpen>()
            .init_resource::<Taken>()
            .add_message::<Chose>();
        app.configure_sets(Update, (RingSet::Input, RingSet::Clear, RingSet::Offer, RingSet::Tidy, RingSet::Show).chain());
        app.add_systems(Update, one_ring_open.in_set(RingSet::Input))
            .add_systems(Update, offers_clear.in_set(RingSet::Clear))
            .add_systems(Update, provide.in_set(RingSet::Offer).run_if(ring_open))
            .add_systems(Update, offers_tidy.in_set(RingSet::Tidy).run_if(ring_open))
            .add_systems(Update, (one_ring_step, take).chain().in_set(RingSet::Show));
        app.world_mut().resource_mut::<Pressed>().focus = Focus::Game;

        // Tab opens it, and the same frame the providers are filled.
        frame(&mut app, &["wheel"], None);
        assert!(app.world().resource::<RingOpen>().0, "opened this frame");
        let offers = app.world().resource::<RingOffers>().clone();
        assert!(offers.find(GROUP_GUNS).is_some_and(|g| g.opens), "the group of guns is on the ring");
        assert!(offers.find("weapon:pistol").is_some(), "the pistol is offered");

        // Pointing at the group of guns and clicking opens it, with nothing chosen yet.
        frame(&mut app, &["fire"], Some(GROUP_GUNS));
        assert_eq!(app.world().resource::<Hud>().one.path, [GROUP_GUNS.to_string()]);
        assert!(app.world().resource::<Taken>().0.is_empty());

        // The disabled rifle cannot be taken.
        frame(&mut app, &["fire"], Some("weapon:rifle"));
        assert!(app.world().resource::<Taken>().0.is_empty(), "a disabled leaf gives no choice");

        // Right mouse goes back out of the group; Tab closes the ring; Tab opens it again.
        frame(&mut app, &["aim"], None);
        assert!(app.world().resource::<Hud>().one.path.is_empty());
        assert!(app.world().resource::<Hud>().one.open);
        frame(&mut app, &["wheel"], None);
        assert!(!app.world().resource::<Hud>().one.open, "Tab closes it");
        frame(&mut app, &["wheel"], None);
        assert!(app.world().resource::<Hud>().one.open);

        // Back in the group, the pistol is taken: the choice is handed out, and the ring closes.
        frame(&mut app, &["fire"], Some(GROUP_GUNS));
        frame(&mut app, &["fire"], Some("weapon:pistol"));
        assert_eq!(app.world().resource::<Taken>().0, ["weapon:pistol"]);
        assert!(!app.world().resource::<Hud>().one.open);
        assert!(!app.world().resource::<RingOpen>().0);
    }
}
