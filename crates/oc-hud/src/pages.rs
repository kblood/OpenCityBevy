//! The screens over the game: title, pause menu, settings, controls, the full-screen map, and the menus other systems own.
//! Which one is open and what a press does is decided here; the plugin carries it out.

use crate::{
    bindings::{Bindings, Capture, Caught, Chord, DOINGS, Doing, NONE, SIDES, Side, works_in},
    canvas::{AMBER, Area, Canvas, DARK, DIM, DIRTY, FAINT, Ink, LINE, PANEL, RED, WHITE, cut, width, wrap},
    city_map::{CityMap, Flat, NORTH},
    party::{self, Field, GIFTS, Party, PartyOrder, PartyState},
    settings::{
        ADAPTIVE, BACKS, COLOURS, FILMS, FOVS, KEY_TIMES, LIMITS, LOCKS, PICTURES, QUALITIES, SEASONS, SNOWS, STREETS, Settings,
        TEXT_SIZES, TEXTS, WOBBLES,
    },
    view::{
        EDGED, Icon, Mark, Search, draw_arrow, draw_friend, draw_friend_name, draw_icon, draw_route, draw_search, draw_wide, sixteenth,
        thin,
    },
};
use glam::Vec2;
use std::{fmt, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Title,
    Load,
    Pause,
    Settings,
    Section(Section),
    Controls,
    Record,
    /// The hints seen so far, to be read again.
    Help,
    Map,
    /// Playing together.
    Together,
    /// One of the others, by number.
    Friend(u8),
}

/// The settings by what they are about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Picture,
    Sound,
    Hands,
    Comfort,
}
pub const SECTIONS: [Section; 4] = [Section::Picture, Section::Sound, Section::Hands, Section::Comfort];
impl Section {
    fn name(self) -> &'static str {
        match self {
            Section::Picture => "Picture",
            Section::Sound => "Sound",
            Section::Hands => "Mouse and gamepad",
            Section::Comfort => "Reading and comfort",
        }
    }
}

/// A saved game as the lists show it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveSlot {
    pub id: String,
    /// `Day 3, 14:20`.
    pub text: String,
    /// `$1,200`.
    pub right: String,
    /// It can be read.
    pub good: bool,
}

/// What the player chose; the plugin does it.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Resume,
    NewGame,
    /// The newest save.
    Continue,
    Load(String),
    /// The intro once more, from the title page.
    Intro,
    /// Opens the choice of slots, which is another system's menu.
    Save,
    ToTitle,
    Quit,
    /// Settings or controls changed: write the file.
    Changed,
    /// Every hint shall come once more.
    Relearn,
    /// The free camera, while the game stands still.
    Photo,
    /// Something about playing together.
    Party(PartyOrder),
    /// The maps shall mark this friend and follow.
    GoTo(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Less,
    More,
    Accept,
    Cancel,
    Clear,
    PageUp,
    PageDown,
}

/// What the pages look at and change.
pub struct Desk<'a> {
    pub settings: &'a mut Settings,
    pub bindings: &'a mut Bindings,
    /// Newest first.
    pub saves: &'a [SaveSlot],
    /// Why the game cannot be saved now, if so.
    pub no_save: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Continue,
    NewGame,
    Load,
    Intro,
    Quit,
    Slot(usize),
    Back,
    Resume,
    Map,
    Photo,
    Save,
    Settings,
    Section(Section),
    Controls,
    Record,
    Help,
    /// A hint already seen.
    Hint(usize),
    Again,
    /// A line of the record: only to be read.
    Fact(usize),
    ToTitle,
    Set(Set),
    Bind(usize),
    Defaults,
    Together,
    Field(Field),
    OpenGame,
    JoinGame,
    Looking,
    /// Where friends find this game.
    Address(usize),
    /// How friends from elsewhere get in, line by line.
    Outside(u8),
    Player(u8),
    Rule(Rule),
    Give(u8, i64),
    GoTo(u8),
    Leave,
    Trouble,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rule {
    Purse,
    Fire,
    Mode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Set {
    Picture,
    Quality,
    Streets,
    Dither,
    Outline,
    Wobble,
    Fov,
    FullScreen,
    Limit,
    Volume,
    Effects,
    Radio,
    Voices,
    Mouse,
    Stick,
    Dead,
    Invert,
    Rumble,
    Adaptive,
    ControllerLight,
    FineVibration,
    Feel,
    ToggleRun,
    ToggleAim,
    ToggleCrouch,
    Locks,
    KeyTime,
    Text,
    Subtitles,
    Names,
    Back,
    Films,
    Contrast,
    Colours,
    Calm,
    Flashes,
    RoundMap,
    TurnMap,
    Stops,
    Tips,
    Fuel,
    Snow,
    Season,
    Replays,
}
const SETS: [Set; 44] = [
    Set::Picture,
    Set::Quality,
    Set::Streets,
    Set::Dither,
    Set::Outline,
    Set::Wobble,
    Set::Fov,
    Set::FullScreen,
    Set::Limit,
    Set::Volume,
    Set::Effects,
    Set::Radio,
    Set::Voices,
    Set::Mouse,
    Set::Stick,
    Set::Dead,
    Set::Invert,
    Set::Rumble,
    Set::Adaptive,
    Set::ControllerLight,
    Set::FineVibration,
    Set::Feel,
    Set::ToggleRun,
    Set::ToggleAim,
    Set::ToggleCrouch,
    Set::Locks,
    Set::KeyTime,
    Set::Text,
    Set::Subtitles,
    Set::Names,
    Set::Back,
    Set::Films,
    Set::Contrast,
    Set::Colours,
    Set::Calm,
    Set::Flashes,
    Set::RoundMap,
    Set::TurnMap,
    Set::Stops,
    Set::Tips,
    Set::Fuel,
    Set::Snow,
    Set::Season,
    Set::Replays,
];
fn section(set: Set) -> Section {
    use Set::*;
    match set {
        Volume | Effects | Radio | Voices => Section::Sound,
        Mouse | Stick | Dead | Invert | Rumble | Adaptive | ControllerLight | FineVibration | ToggleRun | ToggleAim | ToggleCrouch
        | Locks => Section::Hands,
        Text | Subtitles | Names | Back | Films | Contrast | Colours | Calm | Flashes | RoundMap | TurnMap | Stops | Tips | Fuel | Snow
        | Season | Replays => Section::Comfort,
        _ => Section::Picture,
    }
}
/// How many rows a page key goes.
const PAGE: usize = 8;

/// One line of a sheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub text: String,
    pub right: String,
    /// The pad's button on the controls page.
    pub third: String,
    /// 0 to 1: drawn as a slider instead of `right`.
    pub slider: Option<f32>,
    pub greyed: bool,
    pub warn: bool,
}

/// A small picture; `dots` is RGBA from the top left. What is see-through shows the panel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub wide: usize,
    pub high: usize,
    pub dots: Vec<u8>,
}

/// A picture over the rows, such as a photo on the phone.
#[derive(Clone, Default)]
pub struct Pictured {
    /// Another number for another picture.
    pub stamp: u64,
    pub width: u32,
    pub height: u32,
    /// Three bytes a dot, from the top left.
    pub rgb: Arc<[u8]>,
    /// As large as it goes.
    pub large: bool,
}
impl PartialEq for Pictured {
    fn eq(&self, o: &Pictured) -> bool {
        (self.stamp, self.large, self.width, self.height) == (o.stamp, o.large, o.width, o.height)
    }
}
impl fmt::Debug for Pictured {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Pictured({}, {} x {}, large: {})", self.stamp, self.width, self.height, self.large)
    }
}

/// A list on a panel. Also what other systems' menus are drawn as.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub title: String,
    /// The player's money, in shops.
    pub cash: String,
    /// Dirty money, in its own colour beside the cash.
    pub dirty: String,
    pub rows: Vec<Row>,
    pub chosen: usize,
    /// On the controls page: the keys or the pad column is picked.
    pub column: Option<usize>,
    pub note: String,
    /// Lines kept free for notes, so that the panel stands still from row to row.
    pub keep: usize,
    pub hint: String,
    /// In the bottom right corner of the screen, on the title page. On the phone the hour.
    pub corner: String,
    pub look: Look,
    /// On a panel of its own at the left.
    pub mirror: Option<std::sync::Arc<Picture>>,
    pub picture: Option<Pictured>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// On a panel over the dimmed game.
    #[default]
    Panel,
    /// At the left edge, and the game stays bright: something out there is looked at.
    Side,
    /// The title screen: the city at night behind it.
    Title,
    /// On the player's phone, and its first page with an icon for each row (`handset.rs`).
    Phone,
    PhoneHome,
}

/// The full-screen map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    pub centre: Vec2,
    /// Dots a metre.
    pub scale: f32,
}
impl Default for MapView {
    fn default() -> MapView {
        MapView { centre: Vec2::ZERO, scale: 0.5 }
    }
}

#[derive(Default)]
pub struct Pages {
    /// On a guest playing together: the host's season and Snow, shown greyed (see `HostShows`).
    pub host_shows: Option<(usize, usize)>,
    stack: Vec<(Page, usize)>,
    column: usize,
    pub capture: Option<Capture>,
    pub map: MapView,
    /// Whether the seasons are on in this build: the Season row is listed only then.
    pub seasons: bool,
    /// What the player has done, for the statistics page: text and number.
    pub record: Vec<(String, String)>,
    /// The hints to read again: heading and text.
    pub help: Vec<(String, String)>,
    /// The game's, for a corner of the title page.
    pub version: String,
    /// What the player uses, for the names of keys and buttons.
    pub side: Side,
    /// Who plays and on what terms, copied from the game every frame.
    pub party: Party,
    /// The text field being written, and what stands in it so far.
    pub editing: Option<(Field, String)>,
    /// The row picked in the map's list of marks, while the player is in it.
    pub legend: Option<usize>,
    /// The game was asked to save and has not answered.
    saving: bool,
    /// This row was chosen once and asked "sure?"; the next press on it does it.
    asked: Option<(Page, usize)>,
    /// One line about what just happened, until the next press.
    note: String,
}

/// The row of photo mode in the pause menu.
const PHOTO: usize = 2;

impl Pages {
    /// Somebody else is in the player's own city.
    fn guests(&self) -> bool {
        self.party.state == PartyState::Open && self.party.players.iter().any(|p| !p.me)
    }

    pub fn open(&self) -> Option<Page> {
        self.stack.last().map(|s| s.0)
    }
    /// Whether the title page lies under whatever is open.
    pub fn titled(&self) -> bool {
        self.stack.first().is_some_and(|s| s.0 == Page::Title)
    }
    pub fn show(&mut self, page: Page) {
        self.note.clear();
        (self.legend, self.asked) = (None, None);
        if page == Page::Controls {
            self.column = self.side as usize;
        }
        self.stack.push((page, 0));
    }
    /// The pause menu again, where photo mode was chosen.
    pub fn after_photo(&mut self) {
        self.show(Page::Pause);
        self.point(PHOTO, None);
    }
    pub fn close_all(&mut self) {
        self.stack.clear();
        self.capture = None;
        self.editing = None;
        (self.legend, self.asked) = (None, None);
        self.saving = false;
        self.note.clear();
    }

    /// The pad went away: the game stops and says why.
    pub fn lost_pad(&mut self) {
        if self.open().is_none() {
            self.show(Page::Pause);
        }
        (self.capture, self.asked) = (None, None);
        self.note = "The gamepad is gone. Connect it again or go on with the keys.".into();
    }

    /// What became of saving, for the open pause page. False: there it is not wanted.
    pub fn tell(&mut self, text: &str) -> bool {
        let here = std::mem::take(&mut self.saving) && self.open() == Some(Page::Pause);
        if here {
            self.note = text.into();
        }
        here
    }

    fn items(&self, page: Page, desk: &Desk) -> Vec<Item> {
        let mut items = self.all_items(page, desk);
        // A browser's tab is closed by the browser.
        if cfg!(target_arch = "wasm32") {
            items.retain(|i| *i != Item::Quit);
        }
        items
    }

    fn all_items(&self, page: Page, desk: &Desk) -> Vec<Item> {
        match page {
            Page::Title => {
                let mut items = vec![Item::Continue, Item::NewGame, Item::Load, Item::Intro, Item::Settings, Item::Controls, Item::Quit];
                if self.party.available {
                    items.insert(3, Item::Together);
                }
                items
            }
            Page::Pause => {
                let mut items = vec![
                    Item::Resume,
                    Item::Map,
                    Item::Photo,
                    Item::Save,
                    Item::Load,
                    Item::Settings,
                    Item::Controls,
                    Item::Record,
                    Item::Help,
                    Item::ToTitle,
                    Item::Quit,
                ];
                if self.party.available {
                    items.insert(PHOTO + 1, Item::Together);
                }
                items
            }
            Page::Together => self.together(),
            Page::Friend(number) => {
                let gifts = GIFTS.iter().map(|amount| Item::Give(number, *amount));
                let gifts: Vec<Item> = if self.party.shared_purse { Vec::new() } else { gifts.collect() };
                gifts.into_iter().chain([Item::GoTo(number), Item::Back]).collect()
            }
            Page::Load => (0..desk.saves.len()).map(Item::Slot).chain([Item::Back]).collect(),
            Page::Settings => SECTIONS.iter().map(|s| Item::Section(*s)).chain([Item::Defaults, Item::Back]).collect(),
            Page::Section(s) => {
                let controls = (s == Section::Hands).then_some(Item::Controls);
                let seasons = self.seasons;
                SETS.iter()
                    .filter(|x| section(**x) == s && (**x != Set::Season || seasons))
                    .map(|x| Item::Set(*x))
                    .chain(controls)
                    .chain([Item::Back])
                    .collect()
            }
            Page::Help => {
                let seen = (0..self.help.len()).map(Item::Hint);
                [Item::Set(Set::Tips)].into_iter().chain(seen).chain([Item::Again, Item::Back]).collect()
            }
            Page::Controls => {
                (0..DOINGS.len()).filter(|i| on_page(&DOINGS[*i])).map(Item::Bind).chain([Item::Defaults, Item::Back]).collect()
            }
            Page::Record => (0..self.record.len()).map(Item::Fact).chain([Item::Back]).collect(),
            Page::Map => Vec::new(),
        }
    }

    fn together(&self) -> Vec<Item> {
        let party = &self.party;
        let rules = [Item::Rule(Rule::Purse), Item::Rule(Rule::Fire), Item::Rule(Rule::Mode)];
        let others = party.players.iter().filter(|p| !p.me).map(|p| Item::Player(p.number));
        let trouble = (!party.trouble.is_empty()).then_some(Item::Trouble);
        let mut items = Vec::new();
        match party.state {
            PartyState::Alone => {
                items.extend([Item::Field(Field::Name), Item::OpenGame, Item::Field(Field::Address), Item::JoinGame]);
                items.extend(rules);
                items.extend(trouble);
            }
            PartyState::Looking => items.extend([Item::Looking, Item::Leave]),
            PartyState::Open => {
                items.extend((0..party.addresses.len()).map(Item::Address));
                items.extend([Item::Outside(0), Item::Outside(1)]);
                items.extend(others);
                items.push(Item::Field(Field::Say));
                items.extend(rules);
                items.push(Item::Leave);
            }
            PartyState::Joined => {
                items.extend(others);
                items.push(Item::Field(Field::Say));
                items.extend(rules);
                items.push(Item::Leave);
            }
        }
        items.push(Item::Back);
        items
    }

    /// The text being written takes letters; true while it does.
    pub fn writing(&self) -> Option<Field> {
        self.editing.as_ref().map(|e| e.0)
    }

    /// A letter typed, `\u{8}` for the key that takes one back.
    pub fn type_letter(&mut self, letter: char) {
        let Some((field, text)) = &mut self.editing else { return };
        if letter == '\u{8}' {
            text.pop();
        } else if field.takes(letter) && text.chars().count() < field.long() {
            text.push(letter);
        }
    }

    /// Up and down turn the last letter, right begins another and left takes one back.
    fn write_field(&mut self, nav: Nav, desk: &mut Desk) -> Option<Do> {
        let (field, text) = self.editing.as_mut()?;
        match nav {
            Nav::Up | Nav::Down => {
                let step = if nav == Nav::Up { 1 } else { -1 };
                let last = text.pop().map_or_else(|| field.turn(' ', step), |c| field.turn(c, step));
                text.push(last);
            }
            Nav::More if text.chars().count() < field.long() => text.push('a'),
            Nav::Less | Nav::Clear => {
                text.pop();
            }
            Nav::Cancel => self.editing = None,
            Nav::Accept => {
                let (field, text) = self.editing.take()?;
                let text = text.trim().to_owned();
                match field {
                    Field::Name if !text.is_empty() => desk.settings.player_name = text,
                    Field::Name => return None,
                    Field::Address => desk.settings.join_address = text,
                    Field::Say if text.is_empty() => return None,
                    Field::Say => return Some(Do::Party(PartyOrder::Say(text))),
                }
                return Some(Do::Changed);
            }
            _ => {}
        }
        None
    }

    fn row(&self, page: Page, item: Item, desk: &Desk) -> Row {
        let plain = |text: &str| Row { text: text.into(), ..Default::default() };
        let any = desk.saves.iter().any(|s| s.good);
        match item {
            Item::Continue => Row {
                right: desk.saves.iter().find(|s| s.good).map_or(String::new(), |s| s.text.clone()),
                greyed: !any,
                ..plain("Continue")
            },
            Item::NewGame => plain("New game"),
            Item::Load => Row { greyed: !any || self.party.state == PartyState::Joined || self.guests(), ..plain("Load game") },
            Item::Intro => plain("Watch the intro"),
            Item::Quit => plain("Quit"),
            Item::Slot(i) => {
                let s = &desk.saves[i];
                Row { text: s.text.clone(), right: s.right.clone(), greyed: !s.good, ..Default::default() }
            }
            Item::Back => plain("Back"),
            Item::Resume => plain("Resume"),
            Item::Map => plain("Map"),
            // The camera stops the city, and friends are walking about in it.
            Item::Photo => Row { greyed: self.party.live(), ..plain("Photo mode") },
            Item::Save => Row { greyed: !desk.no_save.is_empty() || self.party.state == PartyState::Joined, ..plain("Save game") },
            Item::Together => {
                let right = match self.party.state {
                    PartyState::Alone => String::new(),
                    PartyState::Looking => "joining".into(),
                    _ => format!("{} players", self.party.players.len()),
                };
                Row { right, ..plain("Play together") }
            }
            Item::Field(field) => {
                let (text, saved) = match field {
                    Field::Name => ("Your name", &desk.settings.player_name),
                    Field::Address => ("Friend's address", &desk.settings.join_address),
                    Field::Say => ("Say something", &String::new()),
                };
                let right = match &self.editing {
                    Some((f, draft)) if *f == field => format!("{draft}_"),
                    _ if saved.is_empty() => "-".into(),
                    _ => saved.clone(),
                };
                Row { right, ..plain(text) }
            }
            Item::OpenGame => plain("Open my game"),
            Item::JoinGame => Row { greyed: desk.settings.join_address.is_empty(), ..plain("Join") },
            Item::Looking => Row { right: desk.settings.join_address.clone(), greyed: true, ..plain("Looking for the game...") },
            Item::Address(i) => {
                let text = if i == 0 { "Friends join at" } else { "or" };
                Row { right: format!("{}:{}", self.party.addresses[i], self.party.port), greyed: true, ..plain(text) }
            }
            Item::Outside(line) => {
                let text = if line == 0 {
                    format!("Over the internet, open UDP port {}", self.party.port)
                } else {
                    "or use a VPN. IPv4 only for now.".into()
                };
                Row { greyed: true, ..plain(&text) }
            }
            Item::Player(n) => match self.party.player(n) {
                Some(p) => {
                    let wanted = if p.stars == 0 { String::new() } else { format!("wanted {} · ", p.stars) };
                    Row { right: format!("{wanted}{} ms", p.ping), ..plain(&p.name) }
                }
                None => Row { greyed: true, ..plain("-") },
            },
            Item::Rule(rule) => {
                let (text, right) = match rule {
                    Rule::Purse => ("Money", if self.party.shared_purse { "One shared purse" } else { "Each their own" }),
                    Rule::Fire => ("Friends can hurt each other", if self.party.friendly_fire { "On" } else { "Off" }),
                    Rule::Mode => ("Game", if self.party.mode.is_empty() { "Free" } else { &self.party.mode }),
                };
                Row { right: right.into(), greyed: !self.party.may_choose(), ..plain(text) }
            }
            Item::Give(_, amount) => plain(&format!("Give ${amount}")),
            Item::GoTo(_) => plain("Mark on the map"),
            Item::Leave => match self.party.state {
                PartyState::Looking => plain("Stop"),
                PartyState::Open => plain("Close to friends"),
                _ => plain("Leave the game"),
            },
            Item::Trouble => Row { greyed: true, ..plain(&self.party.trouble) },
            Item::Settings => plain("Settings"),
            Item::Section(s) => plain(s.name()),
            Item::Controls => plain("Controls"),
            Item::Record => plain("Statistics"),
            Item::Help => plain("Help"),
            Item::Hint(i) => plain(&self.help[i].0),
            Item::Again => Row { greyed: self.help.is_empty(), ..plain("Show all hints again") },
            Item::Fact(i) => Row { text: self.record[i].0.clone(), right: self.record[i].1.clone(), ..Default::default() },
            Item::ToTitle => plain("Main menu"),
            Item::Defaults if page == Page::Settings => plain("All back to normal"),
            Item::Defaults => Row { greyed: !desk.bindings.changed(), ..plain("All back to normal") },
            Item::Set(set @ (Set::Season | Set::Snow)) if self.host_shows.is_some() => {
                let (season, snow) = self.host_shows.unwrap_or((0, 0));
                let mut shown = desk.settings.clone();
                (shown.season, shown.snow) = (season, snow);
                Row { greyed: true, ..set_row(set, &shown) }
            }
            Item::Set(set) => set_row(set, desk.settings),
            Item::Bind(i) => {
                let d = &DOINGS[i];
                let cell = |side: Side| match &self.capture {
                    Some(c) if c.id == d.id && c.side == side => "press...".into(),
                    _ if d.fixed(side) && d.first(side).is_none() => "stick".into(),
                    _ => {
                        let label = desk.bindings.label(d.id, side);
                        if label.is_empty() {
                            "-".into()
                        } else if desk.bindings.clashes(d.id, side).is_empty() {
                            label
                        } else {
                            format!("! {label}")
                        }
                    }
                };
                Row {
                    text: d.name.into(),
                    // Gas and brake lie on the keys one walks with.
                    right: match d.id {
                        "gas" => desk.bindings.label("forward", Side::Keys),
                        "brake" => desk.bindings.label("back", Side::Keys),
                        _ => cell(Side::Keys),
                    },
                    third: cell(Side::Pad),
                    warn: SIDES.iter().any(|s| !desk.bindings.clashes(d.id, *s).is_empty()),
                    ..Default::default()
                }
            }
        }
    }

    fn note(&self, item: Option<&Item>, desk: &Desk) -> String {
        if let Some(c) = &self.capture {
            let what = if c.side == Side::Keys { "a key or mouse button" } else { "a pad button" };
            let name = DOINGS.iter().find(|d| d.id == c.id).map_or("", |d| d.name);
            let stop = if self.side == Side::Pad { desk.bindings.label("pause", Side::Pad) } else { "Esc".into() };
            return format!("Press {what} for \"{name}\". {stop} stops.");
        }
        if !self.note.is_empty() {
            return self.note.clone();
        }
        if self.open() == Some(Page::Title) && !self.party.trouble.is_empty() {
            return self.party.trouble.clone();
        }
        match item {
            Some(Item::Photo) if self.party.live() => "Not while friends are playing.".into(),
            Some(Item::Photo) => "The city stands still for your picture.".into(),
            Some(Item::Field(_)) if self.editing.is_some() => "Type, or turn letters with up and down. Right adds one.".into(),
            Some(Item::Save | Item::Load) if self.party.state == PartyState::Joined => "The host keeps the saved game.".into(),
            Some(Item::Load) if self.guests() => "No loading while friends are in. Close to friends first.".into(),
            Some(Item::Rule(_)) if !self.party.may_choose() => "The host chooses.".into(),
            Some(Item::Save) => desk.no_save.into(),
            Some(Item::Set(Set::Season | Set::Snow)) if self.party.state == PartyState::Joined => {
                "The host decides while you play together. Your own choice comes back when you leave.".into()
            }
            Some(Item::Set(set)) => set_note(*set).into(),
            Some(Item::Hint(i)) => self.help[*i].1.clone(),
            Some(Item::Bind(i)) => {
                // The other column's clashes are told too, or its mark would be a riddle.
                [(self.column, "Also used for"), (1 - self.column, ["On the keys also", "On the pad also"][1 - self.column])]
                    .into_iter()
                    .map(|(column, what)| (what, desk.bindings.clashes(DOINGS[*i].id, SIDES[column])))
                    .find(|(_, clash)| !clash.is_empty())
                    .map_or_else(|| bind_note(&DOINGS[*i]), |(what, clash)| format!("{what}: {}.", clash.join(", ")))
            }
            _ => String::new(),
        }
    }

    /// The open page and its chosen row. A page opens at its first row, or where that cannot be chosen at the first one that can.
    fn top(&self, desk: &Desk) -> Option<(Page, usize)> {
        let &(page, chosen) = self.stack.last()?;
        let first = || self.items(page, desk).iter().position(|i| !self.row(page, *i, desk).greyed).unwrap_or(0);
        Some((page, if chosen == 0 { first() } else { chosen }))
    }

    /// The open page as a list; `None` for the map and when nothing is open.
    pub fn sheet(&self, desk: &Desk) -> Option<Sheet> {
        let (page, chosen) = self.top(desk).filter(|s| s.0 != Page::Map)?;
        let items = self.items(page, desk);
        let title = match page {
            Page::Title => "",
            Page::Load => "Load game",
            Page::Pause => "Paused",
            Page::Settings => "Settings",
            Page::Section(s) => s.name(),
            Page::Controls => "Controls",
            Page::Record => "Statistics",
            Page::Help => "Help",
            Page::Map => "Map",
            Page::Together => "Play together",
            Page::Friend(n) => self.party.player(n).map_or("Gone", |p| p.name.as_str()),
        };
        let pad = self.side == Side::Pad;
        let hint = match page {
            Page::Controls if pad => "{accept}: change  {clear}: clear  {cancel}: back  {page-up}, {page-down}: page",
            Page::Controls => "{accept}: change  {clear}: clear  {cancel}: back",
            Page::Section(_) => "Left, right: change  {cancel}: back",
            Page::Title => "",
            Page::Record => "{cancel}: back",
            _ => "{accept}: choose  {cancel}: back",
        };
        Some(Sheet {
            title: title.into(),
            cash: String::new(),
            dirty: String::new(),
            rows: items.iter().map(|i| self.row(page, *i, desk)).collect(),
            chosen,
            column: (page == Page::Controls && matches!(items.get(chosen), Some(Item::Bind(_)))).then_some(self.column),
            note: self.note(items.get(chosen), desk),
            keep: if matches!(page, Page::Section(_) | Page::Controls | Page::Help) { 2 } else { 0 },
            hint: desk.bindings.say(hint, self.side),
            corner: if page == Page::Title { self.version.clone() } else { String::new() },
            look: if page == Page::Title { Look::Title } else { Look::Panel },
            mirror: None,
            picture: None,
        })
    }

    /// Picks a row by the mouse; true when it can be clicked.
    pub fn point(&mut self, row: usize, column: Option<usize>) -> bool {
        if self.capture.is_some() {
            return false;
        }
        // Going elsewhere is a no.
        if self.asked.is_some_and(|a| a.1 != row) {
            self.asked = None;
            self.note.clear();
        }
        if let Some(top) = self.stack.last_mut() {
            top.1 = row;
        }
        if let Some(column) = column {
            self.column = column;
        }
        true
    }

    /// What cannot be undone is asked first. The title page has no game that could be lost.
    fn asks(&self, page: Page, item: Item) -> Option<&'static str> {
        let playing = self.stack.first().is_some_and(|s| s.0 != Page::Title);
        match item {
            Item::ToTitle | Item::Quit if playing => Some("What is not saved is lost. Press again to leave."),
            Item::Slot(_) if playing => Some("What is not saved is lost. Press again to load."),
            Item::Defaults if page == Page::Settings => Some("Every setting goes back to normal? Press again."),
            Item::Defaults => Some("Every key and button goes back to normal? Press again."),
            _ => None,
        }
    }

    pub fn press(&mut self, nav: Nav, desk: &mut Desk) -> Option<Do> {
        let (page, chosen) = self.top(desk)?;
        if page == Page::Map || self.capture.is_some() {
            return None;
        }
        if self.editing.is_some() {
            return self.write_field(nav, desk);
        }
        let items = self.items(page, desk);
        let item = items[chosen.min(items.len() - 1)];
        self.note.clear();
        let asked = self.asked.take();
        match nav {
            Nav::Up | Nav::Down => {
                let step = if nav == Nav::Up { items.len() - 1 } else { 1 };
                let mut at = chosen;
                for _ in 0..items.len() {
                    at = (at + step) % items.len();
                    if !self.row(page, items[at], desk).greyed {
                        break;
                    }
                }
                self.stack.last_mut()?.1 = at;
                None
            }
            Nav::PageUp | Nav::PageDown => {
                let last = items.len() - 1;
                let open = |i: &usize| !self.row(page, items[*i], desk).greyed;
                let at = if nav == Nav::PageUp {
                    let to = chosen.saturating_sub(PAGE);
                    (0..=to).rev().find(open).or_else(|| (to..=last).find(open))
                } else {
                    let to = (chosen + PAGE).min(last);
                    (to..=last).find(open).or_else(|| (0..=to).rev().find(open))
                };
                self.stack.last_mut()?.1 = at.unwrap_or(chosen);
                None
            }
            Nav::Cancel if asked.is_some() => None,
            Nav::Cancel => self.back(),
            Nav::Less | Nav::More => {
                let step = if nav == Nav::More { 1 } else { -1 };
                match item {
                    Item::Rule(rule) if self.party.may_choose() => self.choose(rule, step > 0),
                    Item::Set(set) => change(set, desk.settings, step).then_some(Do::Changed),
                    Item::Bind(i) => {
                        let column = (step == 1) as usize;
                        if !DOINGS[i].fixed(SIDES[column]) {
                            self.column = column;
                        }
                        None
                    }
                    _ => None,
                }
            }
            Nav::Clear => match item {
                Item::Bind(i) => desk.bindings.set(DOINGS[i].id, self.side_for(i), NONE).then_some(Do::Changed),
                _ => None,
            },
            Nav::Accept => {
                if self.row(page, item, desk).greyed {
                    return None;
                }
                if let Some(question) = self.asks(page, item).filter(|_| asked != Some((page, chosen))) {
                    (self.note, self.asked) = (question.into(), Some((page, chosen)));
                    return None;
                }
                match item {
                    Item::Continue => Some(Do::Continue),
                    Item::NewGame => Some(Do::NewGame),
                    Item::Intro => Some(Do::Intro),
                    Item::Quit => Some(Do::Quit),
                    Item::Resume => {
                        self.close_all();
                        Some(Do::Resume)
                    }
                    Item::Photo => {
                        self.close_all();
                        Some(Do::Photo)
                    }
                    Item::Save => {
                        // The answer takes its place: it may have failed.
                        (self.note, self.saving) = ("Saving...".into(), true);
                        Some(Do::Save)
                    }
                    Item::ToTitle => Some(Do::ToTitle),
                    Item::Slot(i) => Some(Do::Load(desk.saves[i].id.clone())),
                    Item::Back => self.back(),
                    Item::Set(set) => {
                        // Round and round, so that one button is enough. From the last one straight to the first: what lies between
                        // is not chosen on the way.
                        if !change(set, desk.settings, 1) {
                            change(set, desk.settings, -1000);
                        }
                        Some(Do::Changed)
                    }
                    Item::Bind(i) => {
                        self.capture = Some(Capture::new(DOINGS[i].id, self.side_for(i)));
                        None
                    }
                    Item::Defaults => {
                        if page == Page::Settings {
                            *desk.settings = Settings::default();
                        } else {
                            desk.bindings.reset();
                        }
                        Some(Do::Changed)
                    }
                    Item::Fact(_) | Item::Hint(_) => None,
                    Item::Looking | Item::Address(_) | Item::Outside(_) | Item::Trouble => None,
                    Item::Together => {
                        self.show(Page::Together);
                        None
                    }
                    Item::Field(field) => {
                        let saved = match field {
                            Field::Name => &desk.settings.player_name,
                            Field::Address => &desk.settings.join_address,
                            Field::Say => &String::new(),
                        };
                        self.editing = Some((field, saved.clone()));
                        None
                    }
                    Item::OpenGame => Some(Do::Party(PartyOrder::Open)),
                    Item::JoinGame => Some(Do::Party(PartyOrder::Join)),
                    Item::Leave => Some(Do::Party(PartyOrder::Leave)),
                    Item::Player(n) => {
                        self.show(Page::Friend(n));
                        None
                    }
                    Item::Rule(rule) => {
                        let on = match rule {
                            Rule::Purse => !self.party.shared_purse,
                            Rule::Fire => !self.party.friendly_fire,
                            Rule::Mode => true,
                        };
                        self.choose(rule, on)
                    }
                    Item::Give(to, amount) => {
                        self.note = "Sent.".into();
                        Some(Do::Party(PartyOrder::Give { to, amount }))
                    }
                    Item::GoTo(n) => {
                        self.note = "Marked on the map.".into();
                        Some(Do::GoTo(n))
                    }
                    Item::Again => {
                        self.note = "Every hint comes once more.".into();
                        self.help.clear();
                        desk.settings.tips = true;
                        self.stack.last_mut()?.1 = 0;
                        Some(Do::Relearn)
                    }
                    Item::Section(s) => {
                        self.show(Page::Section(s));
                        None
                    }
                    Item::Load | Item::Settings | Item::Controls | Item::Record | Item::Help | Item::Map => {
                        self.show(match item {
                            Item::Load => Page::Load,
                            Item::Settings => Page::Settings,
                            Item::Controls => Page::Controls,
                            Item::Record => Page::Record,
                            Item::Help => Page::Help,
                            _ => Page::Map,
                        });
                        None
                    }
                }
            }
        }
    }

    /// A rule of the game, set on (the shared purse, hurting each other) or off; the next game mode either way.
    fn choose(&self, rule: Rule, on: bool) -> Option<Do> {
        match rule {
            Rule::Purse if on != self.party.shared_purse => Some(Do::Party(PartyOrder::SharedPurse(on))),
            Rule::Fire if on != self.party.friendly_fire => Some(Do::Party(PartyOrder::FriendlyFire(on))),
            Rule::Mode => Some(Do::Party(PartyOrder::NextMode)),
            _ => None,
        }
    }

    fn side_for(&self, i: usize) -> Side {
        let side = SIDES[self.column];
        if DOINGS[i].fixed(side) { SIDES[1 - self.column] } else { side }
    }

    /// One page back. The title stays; from the pause menu it goes on with the game.
    pub fn back(&mut self) -> Option<Do> {
        self.note.clear();
        self.asked = None;
        if self.stack.len() == 1 && self.stack[0].0 == Page::Title {
            return None;
        }
        self.stack.pop();
        self.stack.is_empty().then_some(Do::Resume)
    }

    /// The press the controls page waited for.
    pub fn caught(&mut self, caught: Caught, desk: &mut Desk) -> Option<Do> {
        let chord: Chord = match caught {
            Caught::Waiting => return None,
            Caught::Cancelled => {
                self.capture = None;
                return None;
            }
            Caught::Chord(chord) => chord,
        };
        let c = self.capture.take()?;
        desk.bindings.set(c.id, c.side, chord).then_some(Do::Changed)
    }
}

/// Menu keys are the same for everybody and are not listed.
fn on_page(d: &Doing) -> bool {
    !(d.fixed(Side::Keys) && d.fixed(Side::Pad))
}

/// Where a key works, or how a pad does without a button for it.
fn bind_note(d: &Doing) -> String {
    match d.id {
        "wheel" => "On a pad: hold the button for the next weapon.".into(),
        "ring" => "On a pad: hold the button for the next weapon in a vehicle, and point.".into(),
        "save" | "load" => "The pause menu does the same.".into(),
        "full-screen" => "Also under Settings, Picture.".into(),
        "air-unstick" => format!("{} On a pad: hold the button for half a second.", works_in(d)),
        _ => works_in(d),
    }
}

fn set_note(set: Set) -> &'static str {
    match set {
        Set::Quality => "How fine the light and how full the city is. Auto goes by how smoothly it runs.",
        Set::Streets => "Fewer is easier on a slow processor. Automatic goes by the quality, and by how smoothly it runs.",
        Set::Outline => "Dark lines round houses and cars.",
        Set::Wobble => "How much corners snap to the picture's dots.",
        Set::Limit => "Fewer frames a second keep the PC cool. Off follows the screen.",
        Set::Dead => "How far a stick leans before it counts. More helps against a stick that drifts.",
        Set::ToggleRun | Set::ToggleAim | Set::ToggleCrouch => "Hold the key, or press once to start and once to end.",
        Set::Locks => "The small games at a car's lock: with more room to hit, or a key to hold instead.",
        Set::KeyTime => "How long to press each arrow that is shown, in a sequence. A late or wrong one is a slip.",
        Set::Text => "How large all letters are.",
        Set::Names => "Who speaks, before what is said.",
        Set::Back => "What lies behind the words.",
        Set::Films => "The scenes that tell the story: all of them, only their heart, or none.",
        Set::Contrast => "Bright letters on black, and marks on the maps with a white edge.",
        Set::Colours => "For eyes that mix up two colours: marks, bars and warnings take others.",
        Set::Calm => "Less shaking, blinking and wobble.",
        Set::Flashes => "Lightning and sirens light up less, and nothing on the screen blinks.",
        Set::Stops => "A patrol that sees you drive wildly stops you for a fine.",
        Set::Tips => "Short hints, each once, when something is new.",
        Set::Fuel => "Engines use fuel. Filling stations sell it.",
        Set::Snow => {
            "Snow falls only in winter. Rare turns a rain to snow now and then; Winter turns all of them, and it stays. Roads get slippery."
        }
        Set::Season => "Automatic follows the calendar: a season is seven game days. Pick one to keep it.",
        Set::Replays => "Says for a few seconds that a crash or a big jump can be seen again. The key works without it.",
        _ => "",
    }
}

fn set_row(set: Set, s: &Settings) -> Row {
    let on = |b: bool| if b { "On" } else { "Off" }.to_owned();
    let toggle = |b: bool| if b { "Toggle" } else { "Hold" }.to_owned();
    let (text, right, slider) = match set {
        Set::Picture => ("Picture", format!("{} x {}", PICTURES[s.picture] * 16 / 9, PICTURES[s.picture]), None),
        Set::Quality if s.auto => ("Quality", format!("Automatic ({})", QUALITIES[s.quality]), None),
        Set::Quality => ("Quality", QUALITIES[s.quality].into(), None),
        Set::Streets if s.streets == 0 && s.auto && s.thin => ("People and cars", "Automatic (Fewer)".into(), None),
        Set::Streets => ("People and cars", STREETS[s.streets].into(), None),
        Set::Dither => ("Dithering", on(s.dither), None),
        Set::Outline => ("Outlines", on(s.outline), None),
        Set::Wobble => ("Wobble", WOBBLES[s.wobble].into(), None),
        Set::Fov => ("Field of view", s.fov.to_string(), None),
        Set::FullScreen => ("Full screen", on(s.full_screen), None),
        Set::Limit => ("Frame limit", if LIMITS[s.limit] == 0 { "Off".into() } else { LIMITS[s.limit].to_string() }, None),
        Set::Volume => ("Volume", String::new(), Some(s.volume as f32 / 10.0)),
        Set::Effects => ("  Effects", String::new(), Some(s.effects as f32 / 10.0)),
        Set::Radio => ("  Radio", String::new(), Some(s.radio as f32 / 10.0)),
        Set::Voices => ("  Voices", String::new(), Some(s.voices as f32 / 10.0)),
        Set::Mouse => ("Mouse speed", String::new(), Some((s.mouse - 1) as f32 / 19.0)),
        Set::Stick => ("Stick speed", String::new(), Some((s.stick - 1) as f32 / 19.0)),
        Set::Dead => ("Stick dead zone", String::new(), Some((s.dead - 1) as f32 / 9.0)),
        Set::Invert => ("Look up is down", on(s.invert), None),
        Set::Rumble => ("Gamepad shakes", on(s.rumble), None),
        Set::Adaptive => ("Adaptive triggers", ADAPTIVE[s.adaptive].into(), None),
        Set::ControllerLight => ("Controller light", on(s.controller_light), None),
        Set::FineVibration => ("Fine vibration", on(s.fine), None),
        Set::Feel => ("Controller feel", String::new(), Some(s.feel as f32 / 10.0)),
        Set::ToggleRun => ("Run", toggle(s.toggle_run), None),
        Set::ToggleAim => ("Aim", toggle(s.toggle_aim), None),
        Set::ToggleCrouch => ("Crouch", toggle(s.toggle_crouch), None),
        Set::Text => ("Text size", TEXT_SIZES[s.text].into(), None),
        Set::Subtitles => ("Subtitles", on(s.subtitles), None),
        Set::Names => ("  Names", on(s.names), None),
        Set::Back => ("  Background", BACKS[s.back].into(), None),
        Set::Locks => ("Locks", LOCKS[s.locks].into(), None),
        Set::KeyTime => ("Time per arrow", KEY_TIMES[s.key_time].into(), None),
        Set::Films => ("Sequences", FILMS[s.films].into(), None),
        Set::Contrast => ("High contrast", on(s.contrast), None),
        Set::Colours => ("Colour help", COLOURS[s.colours].into(), None),
        Set::Calm => ("Reduced motion", on(s.calm), None),
        Set::Flashes => ("Less flashing", on(s.no_flash), None),
        Set::RoundMap => ("Small map", if s.round_map { "Round" } else { "Square" }.into(), None),
        Set::TurnMap => ("Map turns with you", on(s.turn_map), None),
        Set::Stops => ("Traffic stops", on(s.traffic_stops), None),
        Set::Tips => ("Hints", on(s.tips), None),
        Set::Fuel => ("Cars need fuel", on(s.fuel), None),
        Set::Snow => ("Snow", SNOWS[s.snow].into(), None),
        Set::Season => ("Season", SEASONS[s.season].into(), None),
        Set::Replays => ("Offer crash replays", on(s.replays), None),
    };
    Row { text: text.into(), right, slider, ..Default::default() }
}

/// One step up or down; false at the end of the range.
fn change(set: Set, s: &mut Settings, step: i32) -> bool {
    fn flip(b: &mut bool, step: i32) -> bool {
        std::mem::replace(b, step > 0) != (step > 0)
    }
    fn pick(v: &mut usize, step: i32, count: usize) -> bool {
        let next = (*v as i32 + step).clamp(0, count as i32 - 1) as usize;
        std::mem::replace(v, next) != next
    }
    fn slide(v: &mut u8, step: i32, low: i32, high: i32) -> bool {
        let next = (*v as i32 + step).clamp(low, high) as u8;
        std::mem::replace(v, next) != next
    }
    match set {
        Set::Picture => pick(&mut s.picture, step, PICTURES.len()),
        Set::Quality => {
            // Automatic comes first and starts measuring at the current quality.
            let mut at = if s.auto { 0 } else { s.quality + 1 };
            let new = pick(&mut at, step, QUALITIES.len() + 1);
            if new {
                s.auto = at == 0;
                if let Some(level) = at.checked_sub(1) {
                    s.quality = level;
                }
            }
            new
        }
        Set::Streets => pick(&mut s.streets, step, STREETS.len()),
        Set::Dither => flip(&mut s.dither, step),
        Set::Outline => flip(&mut s.outline, step),
        Set::Wobble => pick(&mut s.wobble, step, WOBBLES.len()),
        Set::Fov => slide(&mut s.fov, step * 5, FOVS.0 as i32, FOVS.1 as i32),
        Set::FullScreen => flip(&mut s.full_screen, step),
        Set::Limit => pick(&mut s.limit, step, LIMITS.len()),
        Set::Volume => slide(&mut s.volume, step, 0, 10),
        Set::Effects => slide(&mut s.effects, step, 0, 10),
        Set::Radio => slide(&mut s.radio, step, 0, 10),
        Set::Voices => slide(&mut s.voices, step, 0, 10),
        Set::Mouse => slide(&mut s.mouse, step, 1, 20),
        Set::Stick => slide(&mut s.stick, step, 1, 20),
        Set::Dead => slide(&mut s.dead, step, 1, 10),
        Set::Invert => flip(&mut s.invert, step),
        Set::Rumble => flip(&mut s.rumble, step),
        Set::Adaptive => pick(&mut s.adaptive, step, ADAPTIVE.len()),
        Set::ControllerLight => flip(&mut s.controller_light, step),
        Set::FineVibration => flip(&mut s.fine, step),
        Set::Feel => slide(&mut s.feel, step, 0, 10),
        Set::ToggleRun => flip(&mut s.toggle_run, step),
        Set::ToggleAim => flip(&mut s.toggle_aim, step),
        Set::ToggleCrouch => flip(&mut s.toggle_crouch, step),
        Set::Text => pick(&mut s.text, step, TEXTS.len()),
        Set::Subtitles => flip(&mut s.subtitles, step),
        Set::Names => flip(&mut s.names, step),
        Set::Back => pick(&mut s.back, step, BACKS.len()),
        Set::Locks => pick(&mut s.locks, step, LOCKS.len()),
        Set::KeyTime => pick(&mut s.key_time, step, KEY_TIMES.len()),
        Set::Films => pick(&mut s.films, step, FILMS.len()),
        Set::Contrast => flip(&mut s.contrast, step),
        Set::Colours => pick(&mut s.colours, step, COLOURS.len()),
        Set::Calm => flip(&mut s.calm, step),
        Set::Flashes => flip(&mut s.no_flash, step),
        Set::RoundMap => flip(&mut s.round_map, step),
        Set::TurnMap => flip(&mut s.turn_map, step),
        Set::Stops => flip(&mut s.traffic_stops, step),
        Set::Tips => flip(&mut s.tips, step),
        Set::Fuel => flip(&mut s.fuel, step),
        Set::Snow => pick(&mut s.snow, step, SNOWS.len()),
        Set::Season => pick(&mut s.season, step, SEASONS.len()),
        Set::Replays => flip(&mut s.replays, step),
    }
}

// ---- drawing a sheet ----------------------------------------------------------------------------------------------------

const ROW: i32 = 11;
/// The most lines of a note under the rows. A contact's longest description of a job takes four.
const NOTE: usize = 4;
/// How long a slider is.
const SLIDER: i32 = 62;

/// Where a sheet's parts stand, for drawing and for the mouse.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetPlaces {
    pub panel: Area,
    pub title: Area,
    /// The first row shown, and the places of those that fit.
    pub first: usize,
    pub rows: Vec<Area>,
    /// Nothing wide without one.
    pub picture: Area,
    pub note: Area,
    pub hint: Area,
    /// Left edges of the keys and pad columns.
    pub columns: [i32; 2],
    pub mirror: Option<Area>,
}

impl Pictured {
    /// Fills an area; every dot is the mean of what lies under it.
    pub(crate) fn draw(&self, c: &mut Canvas, a: Area) {
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 || self.rgb.len() < w * h * 3 {
            return;
        }
        let span = |i: i32, of: i32, all: usize| {
            let from = i as usize * all / of as usize;
            from..((i as usize + 1) * all / of as usize).max(from + 1).min(all)
        };
        for y in 0..a.h {
            for x in 0..a.w {
                let (mut sum, mut n) = ([0u32; 3], 0);
                for v in span(y, a.h, h) {
                    for u in span(x, a.w, w) {
                        let at = (v * w + u) * 3;
                        (0..3).for_each(|k| sum[k] += u32::from(self.rgb[at + k]));
                        n += 1;
                    }
                }
                let [r, g, b] = sum.map(|s| (s / n) as u8);
                c.dot(a.x + x, a.y + y, [r, g, b, 255]);
            }
        }
    }
}

impl SheetPlaces {
    /// Dots for the text of a row; the arrows that say there is more stand at its right end.
    pub fn text_room(&self) -> i32 {
        self.panel.w - 20
    }
}

impl Sheet {
    /// On the phone.
    fn handset(&self) -> bool {
        matches!(self.look, Look::Phone | Look::PhoneHome)
    }

    pub fn places(&self, w: i32, h: i32) -> SheetPlaces {
        if self.handset() {
            return crate::handset::places(self, w, h);
        }
        let title_look = self.look == Look::Title;
        let wide = match (title_look, self.rows.iter().any(|r| !r.third.is_empty())) {
            (true, _) => 170,
            (false, true) => 300,
            (false, false) if self.look == Look::Side => 200,
            // A large picture may be as wide as the screen.
            (false, false) if self.picture.as_ref().is_some_and(|p| p.large) => 520,
            (false, false) => 240,
        }
        .min(w - 8);
        // With a mirror the list is a little narrower and the two stand side by side.
        let (glass, high) = self.mirror.as_ref().map_or((0, 0), |m| (m.wide as i32 + 4, m.high as i32));
        let wide = if glass > 0 { 216.min(w - 8 - glass) } else { wide };
        let head = if title_look { 0 } else { 25 };
        let lines = if self.note.is_empty() { 0 } else { wrap(&self.note, wide - 12).len().min(NOTE) };
        let note = if lines + self.keep == 0 { 0 } else { lines.max(self.keep) as i32 * LINE + 3 };
        let hint = if self.hint.is_empty() { 0 } else { LINE + 2 };
        let top = if title_look { h * 45 / 100 } else { 4 };
        // A picture keeps its shape, and leaves room for some rows unless it is to be large.
        let free = h - 4 - top - head - note - hint - 6;
        let (across, down) = self.picture.as_ref().map_or((0, 0), |p| {
            let high = match (p.large, h) {
                (true, _) => free - self.rows.len().min(1) as i32 * ROW - 4,
                (false, ..240) => 54,
                (false, ..300) => 72,
                _ => 108,
            };
            let (wide_, high_) = (p.width.max(1) as i32, p.height.max(1) as i32);
            let high = high.min((wide - 12) * high_ / wide_).max(1);
            (high * wide_ / high_, high)
        });
        let above = if down > 0 { down + 4 } else { 0 };
        let room = ((free - above) / ROW).max(1);
        let shown = room.min(self.rows.len() as i32);
        let tall = head + above + shown * ROW + note + hint + 6;
        let y = if title_look { top } else { (h - tall) / 2 };
        let panel = Area::new(if self.look == Look::Side { 8.min(w - wide) } else { (w - wide + glass) / 2 }, y, wide, tall);
        // The chosen row stays in the middle of a long list.
        let first = (self.chosen as i32 - shown / 2).clamp(0, (self.rows.len() as i32 - shown).max(0));
        let rows = (0..shown).map(|i| Area::new(panel.x + 4, y + head + above + 2 + i * ROW, wide - 8, ROW)).collect();
        let after = y + head + above + 2 + shown * ROW;
        SheetPlaces {
            panel,
            title: Area::new(panel.x + 4, y + 3, wide - 8, head - 4),
            first: first as usize,
            rows,
            picture: Area::new(panel.x + (wide - across) / 2, y + head + 1, across, down),
            note: Area::new(panel.x + 6, after + 2, wide - 12, note),
            hint: Area::new(panel.x + 6, after + note + 2, wide - 12, hint),
            columns: [panel.x + wide * 46 / 100, panel.x + wide * 76 / 100],
            mirror: (glass > 0).then(|| Area::new(panel.x - glass, (h - high) / 2, glass - 4, high)),
        }
    }

    /// The middle of the row with just these words, in lower case, or of the first one that has them, if it is on the screen.
    pub fn dot_of(&self, w: i32, h: i32, words: &str) -> Option<(i32, i32)> {
        let named =
            |just: bool| self.rows.iter().map(|r| r.text.to_lowercase()).position(|t| if just { t == words } else { t.contains(words) });
        let row = named(true).or_else(|| named(false))?;
        let p = self.places(w, h);
        p.rows.get(row.checked_sub(p.first)?).map(|a| (a.x + a.w / 2, a.y + a.h / 2))
    }

    /// The row under a dot, and the column on the controls page.
    pub fn at(&self, w: i32, h: i32, dot: (i32, i32)) -> Option<(usize, Option<usize>)> {
        let p = self.places(w, h);
        let i = p.rows.iter().position(|r| r.holds(dot.0, dot.1))?;
        let row = p.first + i;
        let column = (!self.rows[row].third.is_empty()).then_some((dot.0 >= p.columns[1] - 3) as usize);
        (!self.rows[row].greyed).then_some((row, column))
    }

    /// What a click on a dot means: the row, its column, and the key that does the same. Left of a slider's end is less.
    pub fn click(&self, w: i32, h: i32, dot: (i32, i32)) -> Option<(usize, Option<usize>, Nav)> {
        let (row, column) = self.at(w, h, dot)?;
        let a = self.places(w, h).panel;
        let nav = match self.rows[row].slider {
            Some(part) if dot.0 < a.x + a.w - 13 - SLIDER + (SLIDER as f32 * part) as i32 => Nav::Less,
            Some(_) => Nav::More,
            None => Nav::Accept,
        };
        Some((row, column, nav))
    }

    pub fn draw(&self, c: &mut Canvas) {
        if self.handset() {
            return crate::handset::draw(self, c);
        }
        let p = self.places(c.width as i32, c.height as i32);
        c.wipe(c.whole());
        if self.look == Look::Title {
            skyline(c);
            let size = if c.height < 240 { 4 } else { 6 };
            c.edged_mid(c.width as i32 / 2, c.height as i32 * 16 / 100, "OPENCITY", size, AMBER);
            c.text(c.width as i32 - 4 - width(&self.corner), c.height as i32 - LINE, &self.corner, 1, DIM);
        } else if self.look == Look::Panel {
            c.rect(c.whole(), [10, 12, 24, 130]);
        }
        c.rect(p.panel, PANEL);
        if let (Some(area), Some(m)) = (p.mirror, &self.mirror) {
            c.rect(area, PANEL);
            c.rect(Area::new(area.x + 6, area.y + area.h - 9, area.w - 12, 5), [60, 64, 84, 255]);
            c.picture(area.x, area.y, m);
        }
        if !self.title.is_empty() {
            let money = width(&self.cash) + if self.dirty.is_empty() { 0 } else { width(&self.dirty) + 6 };
            let room = p.title.w - if self.cash.is_empty() { 2 } else { money + 10 };
            let size = if width(&self.title) * 2 <= room { 2 } else { 1 };
            c.text(p.title.x + 2, p.title.y, &cut(&self.title, room), size, AMBER);
            c.rect(Area::new(p.title.x, p.title.y + p.title.h - 1, p.title.w, 1), FAINT);
        }
        if !self.cash.is_empty() {
            let at = p.title.x + p.title.w - 2 - width(&self.cash);
            c.text(at, p.title.y + 3, &self.cash, 1, WHITE);
            if !self.dirty.is_empty() {
                c.text(at - 6 - width(&self.dirty), p.title.y + 3, &self.dirty, 1, DIRTY);
            }
        }
        if let Some(picture) = &self.picture {
            c.frame(Area::new(p.picture.x - 1, p.picture.y - 1, p.picture.w + 2, p.picture.h + 2), FAINT);
            picture.draw(c, p.picture);
        }
        for (i, a) in p.rows.iter().enumerate() {
            let n = p.first + i;
            self.draw_row(c, *a, &self.rows[n], n == self.chosen, &p);
        }
        // More above or below.
        if let (Some(top), Some(bottom)) = (p.rows.first(), p.rows.last()) {
            if p.first > 0 {
                c.text(top.x + top.w - 5, top.y - 1, "↑", 1, DIM);
            }
            if p.first + p.rows.len() < self.rows.len() {
                c.text(bottom.x + bottom.w - 5, bottom.y + 2, "↓", 1, DIM);
            }
        }
        for (i, line) in wrap(&self.note, p.note.w).iter().take(NOTE).enumerate() {
            c.text(p.note.x, p.note.y + i as i32 * LINE, line, 1, WHITE);
        }
        c.text(p.hint.x, p.hint.y, &cut(&self.hint, p.hint.w), 1, DIM);
    }

    fn draw_row(&self, c: &mut Canvas, a: Area, row: &Row, chosen: bool, p: &SheetPlaces) {
        let table = !row.third.is_empty();
        let on: Ink = [20, 20, 24, 255];
        if chosen {
            let cell = match self.column {
                Some(0) => Area::new(p.columns[0] - 3, a.y, p.columns[1] - p.columns[0], a.h),
                Some(_) => Area::new(p.columns[1] - 3, a.y, a.x + a.w - p.columns[1] - 5, a.h),
                None => a,
            };
            c.rect(a, [60, 64, 84, 255]);
            c.rect(cell, AMBER);
        }
        let (whole, y) = (chosen && self.column.is_none(), a.y + 2);
        // Grey on amber cannot be read in the smallest picture.
        let faint = if whole { [112, 78, 30, 255] } else { FAINT };
        let ink = if row.greyed {
            faint
        } else if whole {
            on
        } else {
            WHITE
        };
        if table {
            c.text(a.x + 3, y, &cut(&row.text, p.columns[0] - a.x - 8), 1, if row.warn { RED } else { ink });
            for (k, text) in [&row.right, &row.third].into_iter().enumerate() {
                let end = if k == 0 { p.columns[1] - 6 } else { a.x + a.w - 9 };
                let ink = if chosen && self.column == Some(k) { on } else { DIM };
                c.text(p.columns[k], y, &cut(text, end - p.columns[k]), 1, ink);
            }
            return;
        }
        let end = a.x + 3 + p.text_room();
        let indent = row.text.chars().take_while(|c| *c == ' ').count() as i32 * 4;
        if let Some(part) = row.slider {
            let bar = Area::new(end - SLIDER, a.y + 3, SLIDER, 5);
            c.rect(bar, DARK);
            c.rect(Area::new(bar.x + 1, bar.y + 1, ((SLIDER - 2) as f32 * part) as i32, 3), if whole { WHITE } else { AMBER });
            c.text(a.x + 3 + indent, y, &cut(row.text.trim_start(), p.text_room() - SLIDER - 6 - indent), 1, ink);
            return;
        }
        let (text, right) = list_shown(row, p.text_room());
        if !right.is_empty() {
            let color = if row.greyed {
                faint
            } else if whole {
                on
            } else {
                AMBER
            };
            c.text(end - width(&right), y, &right, 1, color);
        }
        c.text(a.x + 3 + indent, y, &text, 1, ink);
    }
}

/// What a list row shows at a text room: its text and its right-hand part, cut exactly as the drawing cuts them.
pub fn list_shown(row: &Row, room: i32) -> (String, String) {
    let right = if row.right.is_empty() { String::new() } else { cut(&row.right, room * 6 / 10) };
    let left = room - if right.is_empty() { 0 } else { width(&right) + 6 };
    let indent = row.text.chars().take_while(|c| *c == ' ').count() as i32 * 4;
    (cut(row.text.trim_start(), left - indent), right)
}

/// The city at night: three rows of houses with lit windows, the same every time.
fn skyline(c: &mut Canvas) {
    let (w, h) = (c.width as i32, c.height as i32);
    for y in 0..h {
        let t = y as f32 / h as f32;
        let band = (t * 9.0).floor() / 9.0;
        let mix = |a: f32, b: f32| (a + (b - a) * band) as u8;
        c.rect(Area::new(0, y, w, 1), [mix(12.0, 92.0), mix(14.0, 52.0), mix(38.0, 74.0), 255]);
    }
    let mut seed = 1704u32;
    let mut roll = |n: i32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as i32 % n
    };
    for _ in 0..w / 6 {
        let (x, y) = (roll(w), roll(h * 4 / 10));
        c.dot(x, y, [200, 200, 220, 160]);
    }
    for (layer, wall) in [[44, 34, 62, 255], [30, 26, 50, 255], [17, 17, 34, 255]].into_iter().enumerate() {
        let layer = layer as i32;
        let mut x = -roll(12);
        while x < w {
            let wide = 14 + roll(16) + layer * 3;
            let tall = h * (52 - layer * 10) / 100 - roll(h / 5);
            let top = h - tall;
            c.rect(Area::new(x, top, wide, tall), wall);
            if roll(3) == 0 {
                c.rect(Area::new(x + wide / 2, top - 7, 1, 7), wall);
            }
            for j in 0..tall / 6 {
                for i in 0..(wide - 4) / 4 {
                    if roll(7 - layer) == 0 {
                        let warm = if roll(4) == 0 { [130, 170, 190, 255] } else { [226, 172, 84, 255] };
                        c.rect(Area::new(x + 3 + i * 4, top + 4 + j * 6, 2, 2 + layer / 2), warm);
                    }
                }
            }
            x += wide + roll(3) * layer;
        }
    }
}

pub fn draw_loading(c: &mut Canvas, part: f32) {
    c.wipe(c.whole());
    skyline(c);
    let (w, h) = (c.width as i32, c.height as i32);
    c.edged_mid(w / 2, h * 16 / 100, "OPENCITY", if h < 240 { 4 } else { 6 }, AMBER);
    let doing = if part < 0.95 { "Building the city" } else { "Getting the graphics card ready" };
    c.edged_mid(w / 2, h * 72 / 100, doing, 1, WHITE);
    let bar = Area::new(w / 2 - 82, h * 80 / 100, 164, 7);
    c.rect(bar, DARK);
    c.frame(bar, DIM);
    c.rect(Area::new(bar.x + 2, bar.y + 2, (160.0 * part.clamp(0.0, 1.0)) as i32, 3), AMBER);
}

/// The player is down or in cuffs. `step` goes from 0 to 12 while the picture darkens; 12 is black.
pub fn draw_down(c: &mut Canvas, arrested: bool, step: u8) {
    c.wipe(c.whole());
    let (w, h) = (c.width as i32, c.height as i32);
    let cover = 20 * step.min(12) + 15;
    c.rect(c.whole(), if arrested { [10, 16, 44, cover] } else { [40, 8, 8, cover] });
    let band = Area::new(0, h / 2 - 27, w, 54);
    c.rect(band, [8, 8, 14, 190]);
    let (title, below, ink) = if arrested {
        ("ARRESTED", "The police have you. You walk out of the station poorer.", [130, 170, 255, 255])
    } else {
        ("YOU ARE DOWN", "An ambulance is on its way. You wake up at the hospital.", RED)
    };
    c.edged_mid(w / 2, h / 2 - 18, title, 3, ink);
    c.edged_mid(w / 2, h / 2 + 11, below, 1, WHITE);
}

// ---- the full-screen map ------------------------------------------------------------------------------------------------

/// One kind of marks in the list beside the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub icon: Icon,
    pub shown: bool,
}

/// A line over the map, such as a bus line.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub ink: Ink,
    pub path: Vec<Vec2>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapShown {
    pub view: MapView,
    pub player: Vec2,
    /// Which way the player faces.
    pub face: Vec2,
    pub marks: Vec<Mark>,
    pub route: Vec<Vec2>,
    pub route_ink: Ink,
    pub lines: Vec<Track>,
    pub kinds: Vec<Kind>,
    /// The row of the list that is picked, while the player is in it.
    pub focus: Option<usize>,
    pub search: Option<Search>,
    /// Ground that belongs to somebody.
    pub grounds: Vec<Search>,
    /// The others: where, their number and name.
    pub friends: Vec<(Vec2, u8, String)>,
    /// `Marker, 640 m`.
    pub status: String,
    pub hint: String,
    /// Marks have a white edge, and need more room.
    pub contrast: bool,
}

/// The map itself and the list of marks beside it.
pub fn map_places(w: i32, h: i32) -> (Area, Area) {
    // As wide as the longest name in the list.
    let side = 87;
    (Area::new(0, 13, w - side, h - 13 - 12), Area::new(w - side, 13, side, h - 13 - 12))
}

impl MapView {
    fn flat(&self, a: Area) -> Flat {
        Flat { centre: self.centre, mid: (a.x as f32 + a.w as f32 / 2.0, a.y as f32 + a.h as f32 / 2.0), scale: self.scale, up: NORTH }
    }

    /// Never past the edge of the world, never smaller than the whole city or larger than four dots a metre.
    pub fn settle(&mut self, city: &CityMap, w: i32, h: i32) {
        let a = map_places(w, h).0;
        let whole = (a.w as f32 / city.size.x.max(1.0)).min(a.h as f32 / city.size.y.max(1.0));
        self.scale = self.scale.clamp(whole.min(4.0), 4.0);
        self.centre = self.centre.clamp(city.reach.0, city.reach.1);
    }

    /// Dots to the right and down.
    pub fn pan(&mut self, by: Vec2) {
        self.centre += by / self.scale;
    }

    /// Zooms so that the world point under `dot` stays there.
    pub fn zoom(&mut self, factor: f32, dot: Option<(i32, i32)>, w: i32, h: i32) {
        let a = map_places(w, h).0;
        let dot = dot.map(|d| (d.0 as f32, d.1 as f32));
        let before = dot.map(|d| self.flat(a).world(d));
        self.scale *= factor;
        if let (Some(d), Some(p)) = (dot, before) {
            self.centre += p - self.flat(a).world(d);
        }
    }

    pub fn world(&self, dot: (i32, i32), w: i32, h: i32) -> Vec2 {
        self.flat(map_places(w, h).0).world((dot.0 as f32, dot.1 as f32))
    }

    pub fn middle(w: i32, h: i32) -> (i32, i32) {
        let a = map_places(w, h).0;
        (a.x + a.w / 2, a.y + a.h / 2)
    }

    /// Sets the marker at a dot, or takes away the one already there.
    pub fn mark(&self, marker: &mut Option<Vec2>, dot: (i32, i32), w: i32, h: i32) {
        let near = marker.is_some_and(|m| {
            let p = self.flat(map_places(w, h).0).dot(m);
            (p.0 - dot.0 as f32).hypot(p.1 - dot.1 as f32) <= 6.0
        });
        *marker = (!near).then(|| self.world(dot, w, h));
    }

    /// The mark under a dot, or almost.
    pub fn mark_at<'a>(&self, marks: &'a [Mark], dot: (i32, i32), w: i32, h: i32) -> Option<&'a Mark> {
        let flat = self.flat(map_places(w, h).0);
        let off = |m: &Mark| {
            let p = flat.dot(m.at);
            (p.0 - dot.0 as f32).hypot(p.1 - dot.1 as f32)
        };
        marks.iter().filter(|m| off(m) <= 6.0).min_by(|a, b| off(a).total_cmp(&off(b)))
    }

    /// The line under a dot, or almost.
    pub fn line_at<'a>(&self, lines: &'a [Track], dot: (i32, i32), w: i32, h: i32) -> Option<&'a Track> {
        let at = self.world(dot, w, h);
        let off = |a: Vec2, b: Vec2| {
            let way = b - a;
            let t = ((at - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + way * t).distance(at)
        };
        lines.iter().find(|l| l.path.windows(2).any(|p| off(p[0], p[1]) * self.scale <= 3.0))
    }
}

/// The middle of the first row of the list, which is the player's own, and from row to row.
fn list(side: Area, kinds: usize) -> (i32, i32) {
    (side.y + 6, (side.h / (kinds as i32 + 1)).clamp(9, 13))
}

/// The kind whose row in the list is under a dot.
pub fn kind_at(kinds: usize, dot: (i32, i32), w: i32, h: i32) -> Option<usize> {
    let side = map_places(w, h).1;
    let (top, step) = list(side, kinds);
    let row = (dot.1 - top + step / 2).div_euclid(step) - 1;
    (side.holds(dot.0, dot.1) && (0..kinds as i32).contains(&row)).then_some(row as usize)
}

impl MapShown {
    /// What has an icon on the map, and where: the helipads lie under the rest.
    fn icons(&self, city: &CityMap, a: Area) -> Vec<(i32, i32, Icon)> {
        let flat = self.view.flat(a);
        let pads = city.pads.iter().map(|at| Mark { at: *at, icon: Icon::Pad, far: false });
        let place = |m: Mark| {
            let p = flat.dot(m.at);
            let (mut x, mut y) = (p.0.floor() as i32, p.1.floor() as i32);
            if m.far {
                (x, y) = (x.clamp(a.x + 4, a.x + a.w - 5), y.clamp(a.y + 4, a.y + a.h - 5));
            }
            let half = 3 + self.contrast as i32;
            (a.holds(x - half, y - half) && a.holds(x + half, y + half)).then_some((x, y, m.icon))
        };
        let pads = pads.filter(|_| self.kinds.iter().any(|k| k.icon == Icon::Pad && k.shown));
        let placed = pads.chain(self.marks.iter().copied()).filter_map(|m| {
            let (x, y, icon) = place(m)?;
            Some((x, y, icon, false, m.at.distance_squared(self.player)))
        });
        // From far away they would cover each other: the more important ones stay.
        thin(placed.collect(), self.gap(), usize::MAX, usize::MAX)
    }
    fn gap(&self) -> i32 {
        if self.contrast { EDGED } else { 6 }
    }
    /// All that is drawn: the mark under the cross is there to see, also where it gave way to another, and then the other gives way.
    pub fn drawn(&self, city: &CityMap, w: i32, h: i32) -> Vec<(i32, i32, Icon)> {
        let a = map_places(w, h).0;
        let mut icons = self.icons(city, a);
        if let Some(m) = self.view.mark_at(&self.marks, MapView::middle(w, h), w, h) {
            let p = self.view.flat(a).dot(m.at);
            let (x, y, gap) = (p.0.floor() as i32, p.1.floor() as i32, self.gap());
            icons.retain(|i| (i.0 - x).abs() >= gap || (i.1 - y).abs() >= gap || i.2.stays() && *i != (x, y, m.icon));
            icons.push((x, y, m.icon));
        }
        icons
    }

    /// Where the names of places stand: as near to their place as they can without lying on an icon, the player or each other.
    pub fn names<'a>(&self, city: &'a CityMap, w: i32, h: i32) -> Vec<(&'a str, Area)> {
        let a = map_places(w, h).0;
        let flat = self.view.flat(a);
        let round = |x: i32, y: i32, r: i32| Area::new(x - r, y - r, 2 * r + 1, 2 * r + 1);
        let mut taken: Vec<Area> = self.icons(city, a).iter().map(|i| round(i.0, i.1, 4)).collect();
        // With room for the cross, which is on the player when the map opens.
        let p = flat.dot(self.player);
        taken.push(round(p.0 as i32, p.1 as i32, 8));
        // Nearest first.
        let mut steps: Vec<(i32, i32)> = (-20..=20).flat_map(|y| (-20..=20).map(move |x| (x * 3, y * 2))).collect();
        steps.sort_by_key(|(x, y)| x * x + y * y);
        let mut names = Vec::new();
        for (name, at) in city.names.iter().copied().chain(city.districts.iter().map(|d| (d.name(), d.middle()))) {
            let (x, y) = flat.dot(at);
            let half = width(name) / 2 + 2;
            let mut places = steps.iter().map(|(dx, dy)| Area::new(x as i32 - half + dx, y as i32 - 2 + dy, 2 * half, LINE + 2));
            let free = |place: &Area| place.inside(&a) && !taken.iter().any(|t| place.meets(t));
            if a.holds(x as i32, y as i32)
                && let Some(place) = places.find(free)
            {
                taken.push(place);
                names.push((name, place));
            }
        }
        names
    }

    pub fn draw(&self, c: &mut Canvas, city: &CityMap) {
        let (w, h) = (c.width as i32, c.height as i32);
        let (a, side) = map_places(w, h);
        c.wipe(c.whole());
        c.rect(c.whole(), [12, 14, 24, 255]);
        c.text(4, 3, "Map", 1, AMBER);
        c.text(28, 3, &cut(&self.status, w - 32), 1, WHITE);
        c.text(4, h - 10, &cut(&self.hint, w - 8), 1, DIM);

        let flat = self.view.flat(a);
        let inside = |x: i32, y: i32| a.holds(x, y);
        city.draw(c, a, &flat, |_, _| true);
        for s in &self.grounds {
            draw_search(c, flat.dot(s.at), s.radius * flat.scale, s.ink, a, |_, _| true);
        }
        if let Some(s) = self.search {
            let (x, y) = flat.dot(s.at);
            draw_search(c, (x, y), s.radius * flat.scale, s.ink, a, |_, _| true);
            draw_wide(c, (x, y), s.wide * flat.scale, s.ink, inside);
        }
        for line in &self.lines {
            for p in line.path.windows(2) {
                c.line(flat.dot(p[0]), flat.dot(p[1]), 1 + c.manner.contrast as i32, line.ink, inside);
            }
        }
        let route: Vec<(i32, i32)> = self.route.iter().map(|p| flat.dot(*p)).map(|p| (p.0.round() as i32, p.1.round() as i32)).collect();
        draw_route(c, &route, self.route_ink, inside);
        for (name, place) in self.names(city, w, h) {
            c.edged_mid(place.x + place.w / 2, place.y + 2, name, 1, DIM);
        }
        for (x, y, icon) in self.drawn(city, w, h) {
            draw_icon(c, x, y, icon);
        }
        for (at, number, name) in &self.friends {
            let p = flat.dot(*at);
            let (x, y) = (p.0.round() as i32, p.1.round() as i32);
            // One who is off what is shown waits at its edge.
            let (edge_x, edge_y) = (x.clamp(a.x + 4, a.x + a.w - 5), y.clamp(a.y + 4, a.y + a.h - 5));
            draw_friend(c, edge_x, edge_y, *number);
            if (edge_x, edge_y) == (x, y) && inside(x, y - 11) {
                c.edged_mid(x, y - 11, name, 1, party::ink(*number));
            } else {
                draw_friend_name(c, a, false, edge_x, edge_y, *number, name);
            }
        }
        let p = flat.dot(self.player);
        if inside(p.0 as i32 - 6, p.1 as i32 - 6) && inside(p.0 as i32 + 6, p.1 as i32 + 6) {
            draw_arrow(c, p.0 as i32, p.1 as i32, sixteenth(self.face, NORTH));
        }
        // The cross the Enter key marks at.
        let (x, y) = MapView::middle(w, h);
        for (grow, ink) in [(1, DARK), (0, WHITE)] {
            for (dx, dy, bw, bh) in [(-7, 0, 4, 1), (4, 0, 4, 1), (0, -7, 1, 4), (0, 4, 1, 4)] {
                c.rect(Area::new(x + dx - grow, y + dy - grow, bw + 2 * grow, bh + 2 * grow), ink);
            }
        }

        let (mut y, step) = list(side, self.kinds.len());
        draw_arrow(c, side.x + 8, y, 0);
        c.text(side.x + 16, y - 3, "You", 1, WHITE);
        for (i, kind) in self.kinds.iter().enumerate() {
            y += step;
            let (x, picked) = (side.x + 16, self.focus == Some(i));
            if picked {
                c.rect(Area::new(x - 2, y - step / 2, side.w - 15, step), AMBER);
            }
            let ink = match (picked, kind.shown) {
                (true, _) => [20, 20, 24, 255],
                (_, true) => WHITE,
                _ => FAINT,
            };
            let name = cut(kind.icon.name(), side.w - 18);
            if kind.shown {
                draw_icon(c, side.x + 8, y, kind.icon);
            } else {
                // Struck out rather than only paler.
                c.rect(Area::new(x, y, width(&name), 1), ink);
            }
            c.text(x, y - 3, &name, 1, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn while_playing_together_season_and_snow_show_the_hosts_greyed() {
        let mut settings = Settings { season: 1, snow: 0, ..Default::default() };
        let mut bindings = Bindings::default();
        let desk = Desk { settings: &mut settings, bindings: &mut bindings, saves: &[], no_save: "" };
        let mut pages = Pages::default();
        let own = pages.row(Page::Settings, Item::Set(Set::Season), &desk);
        assert!(!own.greyed);
        assert_eq!(own.right, SEASONS[1]);
        // The host's season is Autumn (index 3) and its Snow is Winter (index 2).
        pages.host_shows = Some((3, 2));
        let season = pages.row(Page::Settings, Item::Set(Set::Season), &desk);
        let snow = pages.row(Page::Settings, Item::Set(Set::Snow), &desk);
        assert!(season.greyed && snow.greyed);
        assert_eq!((season.right.as_str(), snow.right.as_str()), (SEASONS[3], SNOWS[2]));
        // The guest's own settings are still the ones in the file.
        assert_eq!(desk.settings.season, 1);
        // Left: its own values again, not greyed.
        pages.host_shows = None;
        let back = pages.row(Page::Settings, Item::Set(Set::Season), &desk);
        assert!(!back.greyed && back.right == SEASONS[1]);
    }
}
