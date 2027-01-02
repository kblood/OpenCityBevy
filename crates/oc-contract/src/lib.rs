//! What the game's systems tell each other. A system knows this crate and `oc-city`, never another system.
//!
//! Frame: right-handed, y up, metres, seconds, `yaw = atan2(x, z)`. Each item says who writes it; everyone else only reads.
//! "Core" is the lane that moves walkers and cars and joins the plugins.

use bevy_ecs::{lifecycle::HookContext, prelude::*, world::DeferredWorld};
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

pub mod bribe;
pub use bribe::Asked;

/// The order inside a frame, in the `Update` schedule. Core configures it as a chain; it stops all but `Input` and `Show`
/// while the game is paused.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Keys and pad into [`Pressed`].
    Input,
    /// Rules and minds: set [`Walk`], [`Pedals`] and [`Act`], write request messages.
    Think,
    /// Core moves every [`Body`].
    Move,
    /// Core finds contacts and writes [`Crash`] and [`Struck`]; weapons trace shots.
    Contact,
    /// Everyone answers the messages: health, crimes, money, missions.
    React,
    /// Drawing, sound, HUD. Never changes rules.
    Show,
}

// ---- resources ----------------------------------------------------------------------------------------------------------

/// Set by core once the city is loaded. Systems that need it run with `resource_exists::<Town>`.
#[derive(Resource, Clone)]
pub struct Town {
    pub city: Arc<oc_city::export::City>,
    pub solids: Arc<oc_city::collide::World>,
    /// The export folder, for files the reader does not cover yet (graph.json, anchors.json, layout.json).
    pub folder: PathBuf,
}

/// The grounds `[min x, min z, max x, max z]` whose filling is taken out of the town, because a plot there is built. Build writes it
/// when it clears a plot and when it puts one back. Whoever picks a place to park or to stand keeps off it: see [`Cleared::holds`].
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Cleared(pub Vec<[f32; 4]>);
impl Cleared {
    /// Whether a place (`x`, `z` on the ground) lies on one of the cleared grounds.
    pub fn holds(&self, place: Vec2) -> bool {
        self.0.iter().any(|g| (g[0]..=g[2]).contains(&place.x) && (g[1]..=g[3]).contains(&place.y))
    }
}

/// Game time. Core counts `seconds` and `dt`; the day-and-weather system owns `day` and `hour`.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Clock {
    pub seconds: f64,
    /// This frame's step, 0 while paused, never over 0.1.
    pub dt: f32,
    pub day: u32,
    /// 0 to 24.
    pub hour: f32,
}

/// Written by weather.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Weather {
    pub rain: f32,
    pub fog: f32,
    pub cloud: f32,
    /// How wet the road is, 0 to 1. Core lowers tyre grip by it.
    pub wet: f32,
    pub wind: Vec2,
    /// How hard it snows. There is no `rain` then, so nothing patters and no fire goes out.
    pub snow: f32,
    /// How much snow lies on everything, 0 to 1. Core lowers tyre grip by it.
    pub cover: f32,
    /// So cold that one sees people's breath, and that they dress for it.
    pub cold: f32,
}
impl Weather {
    /// How little one wants to sit outside: in rain, in falling snow and between heaps of it.
    pub fn foul(&self) -> f32 {
        self.rain.max(self.snow).max(self.cover * 0.6)
    }
}

/// How full the city may be: 0 low, 1 middle, 2 high. Core copies the quality from the settings, and it can change at any time.
/// Whoever fills the streets, the sky or the sea keeps to it, and lets the ones too many go where nobody looks. People of missions
/// and side stories, police, rescuers and soldiers are never fewer.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plenty(pub u8);
impl Default for Plenty {
    fn default() -> Plenty {
        Plenty(1)
    }
}
impl Plenty {
    /// The one for this level, of low, middle and high.
    pub fn of<T: Copy>(self, each: [T; 3]) -> T {
        each[self.0.min(2) as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Action {
    EnterCar,
    Interact,
    Jump,
    Run,
    Crouch,
    Aim,
    Fire,
    Reload,
    NextWeapon,
    LastWeapon,
    Melee,
    Block,
    Cover,
    Handbrake,
    Horn,
    Headlights,
    RadioNext,
    Phone,
    Map,
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    Pause,
    /// Held: the picture shows what is behind.
    LookBehind,
    /// The next camera distance; the other shoulder while aiming.
    Camera,
    /// The indicators and hazard lights of the player's car.
    SignalLeft,
    SignalRight,
    Hazards,
    /// The station before this one.
    RadioLast,
    /// Held: the weapon wheel is open.
    Wheel,
    /// See the last crash or jump again.
    Replay,
    /// A number key: 1 to 8 are the fields of the weapon wheel in their order, 9 is what was in the hand before.
    Weapon(u8),
    /// On to the next of noon, dusk and midnight.
    NextHour,
    /// Out of a place one cannot leave: back to the nearest street.
    Unstick,
    /// Eats or uses something out of the pocket.
    Eat,
}

/// A menu requests the next frame's text by setting its owner here. The HUD keeps
/// letters, spaces and backspaces out of the bindings and hands them back in order.
#[derive(Resource, Default)]
pub struct Writing {
    pub owner: &'static str,
    pub typed: String,
}

/// The player's input this frame, written in `Phase::Input` by the bindings.
#[derive(Resource, Clone, Debug, Default)]
pub struct Pressed {
    pub down: Vec<Action>,
    /// Pressed this very frame.
    pub just: Vec<Action>,
    /// x to the right, y forward.
    pub step: Vec2,
    pub look: Vec2,
    /// In an aircraft: x turns it to the right, y is up or more throttle, each from -1 to 1. Zero everywhere else.
    pub fly: Vec2,
    /// Who has the keys. While it is not `Game`, core ignores steps and systems ignore game actions.
    pub focus: Focus,
}
impl Pressed {
    pub fn is(&self, action: Action) -> bool {
        self.down.contains(&action)
    }
    pub fn now(&self, action: Action) -> bool {
        self.just.contains(&action)
    }
    /// One press does one thing, the one the player has read: true if this line was shown (see [`Prompt::read`]), and then nobody
    /// else hears of the press. Offer the line first, every frame.
    pub fn takes(&mut self, action: Action, prompt: &Prompt, line: &str) -> bool {
        let ours = self.focus == Focus::Game && self.now(action) && prompt.read(line);
        if ours {
            self.just.retain(|a| *a != action);
        }
        ours
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Game,
    /// A game within the game has the keys, such as a throw at the hoop. The view still turns, and the city goes on.
    Play,
    /// A shop, the phone or another menu is open.
    Menu,
    Paused,
}

/// Where the camera looks from, written by core. Aiming goes along `forward`.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct View {
    pub eye: Vec3,
    pub forward: Vec3,
}

/// A sequence has the picture. Written by the sequences (`oc-scenes`), read by whoever draws or sounds: the game stands still then,
/// and what the city has of its own is left out of the picture, so that nobody walks through it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filming {
    pub on: bool,
    /// The last shot of a film that ends in the game: everybody is in it.
    pub live: bool,
}
impl Filming {
    /// Is somebody not in the picture? `cast` says whether they carry [`Cast`].
    pub fn hides(&self, cast: bool) -> bool {
        self.on && !self.live && !cast
    }
}

/// On the people, cars, boats and aircraft of a sequence. They are there only for the picture, and no rule minds them.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Cast;

/// On somebody with a part of their own (officer, medic, firefighter, story) for whom it is over: the crowd may take them in as a
/// passer-by. Set by whoever releases them to it; without it the crowd takes only civilians and criminals.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Strays;

/// Written by the wanted system.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Wanted {
    /// 0 to 5.
    pub stars: u8,
    /// A police officer sees the player right now.
    pub seen: bool,
    /// Where the police believe the player is.
    pub last_known: Option<Vec3>,
    /// 0 to 1 while they lose track; the stars go at 1.
    pub cooling: f32,
    /// When an officer was paid off (a bribe taken). What was done before then is squared for a while: nobody raises a star for it
    /// (see the police's `Level::square`). A crime after it counts at once.
    pub squared_at: Option<f64>,
}

/// Written by the DualSense glue each frame: a DualSense is plugged in and takes the motors itself, so the other rumble stays quiet.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DualSense {
    pub connected: bool,
}

/// Written by the economy, in whole dollars, and by the cash machines. Others send [`Pay`].
#[derive(Resource, Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Wallet {
    /// In the pocket: all that robbers, bribes, bets, bail and the hospital can get.
    pub cash: i64,
    /// In the bank. The cash machines (`oc-cash`) move it, and businesses take from it what the cash does not cover.
    pub account: i64,
    /// What the account has paid since the economy last told the player.
    pub drawn: i64,
    /// Dirty money: what crimes paid, in the purse. The laundry (`oc-laundry`) owns the rules for it. Kept out of `funds()`.
    #[serde(default)]
    pub dirty: i64,
}
impl Wallet {
    /// What a shop, a station or a cab can be paid with.
    pub fn funds(&self) -> i64 {
        self.cash.max(0).saturating_add(self.account.max(0))
    }
    /// Cash first, the rest from the account. A bill larger than both takes what there is.
    pub fn take(&mut self, amount: i64) {
        let amount = amount.max(0);
        let cash = amount.min(self.cash.max(0));
        let rest = (amount - cash).min(self.account.max(0));
        self.cash -= cash;
        self.account -= rest;
        self.drawn += rest;
    }
    /// Takes the price only when all of it is there.
    pub fn spend(&mut self, price: i64) -> bool {
        let enough = price >= 0 && self.funds() >= price;
        if enough {
            self.take(price);
        }
        enough
    }
}

/// What the player holds, written by weapons.
#[derive(Resource, Clone, Debug, Default)]
pub struct Held {
    /// Weapon id, empty for bare hands.
    pub weapon: String,
    pub name: String,
    pub loaded: u32,
    pub spare: u32,
    pub aiming: bool,
}
impl Held {
    /// Something that hurts. A smoke can or a road flare in the hand is no more than empty hands.
    pub fn harms(&self) -> bool {
        !matches!(self.weapon.as_str(), "" | "smoke" | "flare")
    }
    /// Is somebody held at the point of it? Nobody puts their hands up for a smoke can or a road flare.
    pub fn threatens(&self) -> bool {
        self.aiming && self.harms()
    }
}

/// Marks on the map. Each system replaces its own key and removes it when done.
#[derive(Resource, Clone, Debug, Default)]
pub struct Blips(pub BTreeMap<String, Blip>);
#[derive(Clone, Debug)]
pub struct Blip {
    pub at: Vec3,
    pub icon: BlipIcon,
    /// Drawn at the edge of the small map when far away.
    pub far: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlipIcon {
    Mission,
    Goal,
    Shop,
    Garage,
    Police,
    Enemy,
    Car,
    /// Something that flies stands there.
    Air,
    /// Something goes on there now that is worth a visit: a market, a concert, a fair.
    Event,
    /// A stop of a bus line, or a bus.
    Bus,
    /// Something hidden that the player has found, or knows of.
    Find,
    /// Where the player lives.
    Home,
    /// Where one can work.
    Work,
    /// A ramp to jump, or the start or next gate of a time trial.
    Sport,
    /// Bicycles for everybody stand there.
    Bicycle,
    /// A filling station.
    Fuel,
    /// A cash machine.
    Cash,
}

/// The one-line hint ("F  GET IN"). Rebuilt each frame: cleared by core before `Think`; the highest rank is shown.
/// What the use key does and what F does need not fight: when the best line of each stands before everything else, `text` is the
/// one of the use key, whatever the ranks of the two, and F's stands `beside` it. What a blow would do (V) takes nobody's place: it
/// stands behind whatever else there is, and alone only where there is nothing else. Where there is no room for all of it the HUD
/// drops parts from the end, so what is [`Prompt::URGENT`] is read first.
#[derive(Resource, Clone, Debug, Default)]
pub struct Prompt {
    pub text: String,
    pub rank: u8,
    /// F's line, where `text` is one of the use key.
    pub beside: String,
    /// The best offer so far of each kind, see [`Prompt::kind`], and the kind of the best of all.
    pub best: [Option<(u8, String)>; 3],
    pub top: usize,
    /// The best line of the key for a blow.
    pub blow: Option<(u8, String)>,
    /// `text` and `beside` as the last frame ended, so what the player had before their eyes when they pressed a key.
    pub was: Option<[String; 2]>,
}
impl Prompt {
    /// The key for a blow, as it stands before what it does.
    const BLOW: &str = "V  ";
    /// F's line of this rank or a higher one, such as the way out of a burning car, is read before the one of the use key.
    pub const URGENT: u8 = 50;
    /// Skipping a line of a talk. Above all that can wait, such as a mission to begin (30) and a medic (29).
    pub const SKIP: u8 = 31;
    /// Giving up to the police, and one higher beside a bribe. "… waits until you lose the police" (30) would hide it at the same rank.
    pub const GIVE_UP: u8 = 32;

    /// Core calls it once a frame, before `Think`: clears the line and remembers it.
    pub fn begin(&mut self) {
        let was = [std::mem::take(&mut self.text), std::mem::take(&mut self.beside)];
        *self = Self { was: Some(was), ..Self::default() };
    }
    /// The lines the player goes by. Where nobody calls [`Prompt::begin`], as in a small test, those offered so far.
    fn seen(&self) -> [&str; 2] {
        self.was.as_ref().map_or([&self.text, &self.beside], |w| [&w[0], &w[1]]).map(String::as_str)
    }
    /// Whether the player has read this line, also if somebody added a part behind it. What others offer in the same frame does not
    /// count, whoever comes first. Figures may differ: prices, litres and minutes run on while one reads.
    pub fn read(&self, line: &str) -> bool {
        let bare = |s: &str| s.chars().filter(|c| !c.is_ascii_digit() && !matches!(c, '.' | ',')).collect::<String>();
        let line = bare(line);
        let begins = |s: &str| bare(s).strip_prefix(&line).is_some_and(|rest| rest.is_empty() || rest.starts_with(" · "));
        !line.is_empty() && self.seen().into_iter().any(begins)
    }
    /// What F did as the player read it, such as `STEAL THE HALDEN SUV`. F opens doors without a line too, but not where it stood for
    /// something else.
    pub fn read_f(&self) -> Option<&str> {
        self.seen().into_iter().rev().find_map(|line| {
            let part = line.split(" · ").find_map(|p| {
                let p = p.strip_prefix("HOLD ").unwrap_or(p);
                p.strip_prefix("F  ").or_else(|| p.strip_prefix("{enter}  "))
            });
            part.map(str::trim_end)
        })
    }
    /// 0: only the use key, 1: only F, 2: both, another key, or none at all.
    fn kind(text: &str) -> usize {
        let begins = |keys: [&str; 2]| keys.iter().any(|k| text.strip_prefix("HOLD ").unwrap_or(text).starts_with(k));
        if begins(["E  ", "{interact}  "]) && !text.contains(" · F  ") && !text.contains("{enter}") {
            0
        } else if begins(["F  ", "{enter}  "]) && !text.contains(" · E  ") && !text.contains("{interact}") {
            1
        } else {
            2
        }
    }
    pub fn offer(&mut self, rank: u8, text: impl Into<String>) {
        let text = text.into();
        if text.starts_with(Self::BLOW) {
            if self.blow.as_ref().is_none_or(|b| rank > b.0) {
                if self.best.iter().all(Option::is_none) {
                    (self.rank, self.text) = (rank, text.clone());
                }
                self.blow = Some((rank, text));
            }
            return;
        }
        let kind = Self::kind(&text);
        if text.is_empty() || self.best[kind].as_ref().is_some_and(|b| rank <= b.0) {
            return;
        }
        if self.best[self.top].as_ref().is_none_or(|b| rank > b.0) {
            self.top = kind;
        }
        self.best[kind] = Some((rank, text));
        let both = self.top < 2 && self.best[0].is_some() && self.best[1].is_some();
        let shown = if both { 0 } else { self.top };
        // What somebody has added behind the line since stays there.
        if let Some((rank, text)) = &self.best[shown]
            && (self.rank != *rank || !self.text.starts_with(text.as_str()))
        {
            self.rank = *rank;
            self.text.clone_from(text);
        }
        self.beside = self.best[1].as_ref().filter(|_| both).map_or_else(String::new, |b| b.1.clone());
    }
    /// As the player reads it. Beside another line the car's name is left out: `E  TALK · F  STEAL`.
    pub fn line(&self) -> String {
        let mut line = self.text.clone();
        if !self.beside.is_empty() {
            let beside = self.beside.split_once(" THE ").map_or(self.beside.as_str(), |b| b.0);
            let urgent = self.best[1].as_ref().is_some_and(|b| b.0 >= Self::URGENT);
            line = if urgent { format!("{beside} · {line}") } else { format!("{line} · {beside}") };
        }
        if let Some((_, blow)) = self.blow.as_ref().filter(|b| !self.text.starts_with(b.1.as_str())) {
            line.push_str(" · ");
            line.push_str(blow);
        }
        line
    }
}

/// The hold from behind that puts somebody to sleep. Written by combat, which alone decides about it; whoever shows a hint or has
/// people that listen goes by this.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Takedown {
    /// Whom the key for a blow would take hold of now.
    pub would: Option<Entity>,
    /// Whom the player is taking hold of, until that is over.
    pub on: Option<Entity>,
}

/// The current goal, written by missions; empty when there is none.
#[derive(Resource, Clone, Debug, Default)]
pub struct Goal {
    pub text: String,
    pub seconds_left: Option<f32>,
    pub count: Option<(u32, u32)>,
}

/// A menu drawn by the HUD, for shops, the phone and the pause menu. Its owner opens and closes it and sets [`Focus`].
#[derive(Resource, Clone, Debug, Default)]
pub struct Menu {
    /// Which system owns it, empty when closed.
    pub owner: String,
    pub title: String,
    pub rows: Vec<MenuRow>,
    pub chosen: usize,
    pub note: String,
    /// At the side of the screen, because something is shown next to it.
    pub beside: bool,
}
impl Menu {
    /// The owner of a menu that cannot be left without choosing.
    pub const MUST_CHOOSE: &str = "choice";
}
#[derive(Clone, Debug, Default)]
pub struct MenuRow {
    pub text: String,
    pub right: String,
    pub greyed: bool,
}

/// Each system's part of the save, by its own key. On [`Saving`] a system writes its part; on [`Restored`] it reads it.
#[derive(Resource, Clone, Debug, Default)]
pub struct SaveParts(pub BTreeMap<String, serde_json::Value>);

/// On another player's person while friends cannot hurt each other: a blow at them is no crime, as it does nothing. Written by the net.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Shielded;

/// What the mission says on the screen, for friends who are near: written beside its [`Notice`], as text and whether it is big.
/// Only the net adds it and empties it; without it nothing is collected.
#[derive(Resource, Clone, Debug, Default)]
pub struct Aloud(pub Vec<(String, bool)>);

/// Which part of the city this machine fills with new people and cars, when friends play together. Alone it is all of it. Written by
/// the net; whoever makes somebody out of nothing asks [`Turf::mine`] for the place first.
#[derive(Resource, Clone, Debug, Default)]
pub struct Turf {
    /// This machine's own player.
    pub me: Vec3,
    /// The other players, with how much nearer (metres) they count: whoever has a place keeps it a little longer.
    pub others: Vec<(Vec3, f32)>,
}
impl Turf {
    /// The nearest player's machine fills a place.
    pub fn mine(&self, at: Vec3) -> bool {
        let far = |p: Vec3| Vec2::new(p.x - at.x, p.z - at.z).length();
        self.others.iter().all(|&(other, bonus)| far(self.me) <= far(other) - bonus)
    }
    /// [`Turf::mine`] for those who run without the net: where there is no turf, it is all theirs.
    pub fn fills(turf: Option<&Turf>, at: Vec3) -> bool {
        turf.is_none_or(|t| t.mine(at))
    }
    /// The same for a place on the ground.
    pub fn fills_flat(turf: Option<&Turf>, at: Vec2) -> bool {
        Self::fills(turf, Vec3::new(at.x, 0.0, at.y))
    }
    /// Is another player within `reach` metres of a place on the ground? Their machine shows what stands there, so it may not be
    /// cleared away as out of sight. Alone never.
    pub fn friend_within(turf: Option<&Turf>, at: Vec2, reach: f32) -> bool {
        turf.is_some_and(|t| t.others.iter().any(|o| Vec2::new(o.0.x, o.0.z).distance_squared(at) <= reach * reach))
    }
}

/// The players whose surroundings overlap with this machine's, when friends play together: one machine of such a group, its master,
/// makes the passers-by, the traffic and the parked cars for all of it. Written by the net. With no `mates` (alone, or apart) each
/// machine fills for itself, by [`Turf`].
#[derive(Resource, Clone, Debug, Default)]
pub struct PlayGroup {
    /// Where the others of this group are.
    pub mates: Vec<Vec3>,
    /// Another of the group is its master: this machine makes nobody, and takes nobody away for being one too many.
    pub follows: bool,
    /// Which way the camera of each of the `mates` looks, as a yaw. One that is missing may be looking any way.
    pub looks: Vec<f32>,
}
impl PlayGroup {
    /// The group this machine is in, when it is not on its own.
    pub fn grouped(together: Option<&PlayGroup>) -> Option<&PlayGroup> {
        together.filter(|t| !t.mates.is_empty())
    }

    /// Does this machine make passers-by, traffic and parked cars at `at`?
    pub fn fills(together: Option<&PlayGroup>, turf: Option<&Turf>, at: Vec3) -> bool {
        let Some(group) = Self::grouped(together) else { return Turf::fills(turf, at) };
        !group.follows
            && turf.is_none_or(|turf| {
                let far = |p: Vec3| Vec2::new(p.x - at.x, p.z - at.z).length();
                let ours = group.mates.iter().fold(far(turf.me), |d, &m| d.min(far(m)));
                let mut others = turf.others.iter().filter(|o| !group.mates.contains(&o.0));
                others.all(|&(other, bonus)| ours <= far(other) - bonus)
            })
    }
    /// The same for a place on the ground.
    pub fn fills_flat(together: Option<&PlayGroup>, turf: Option<&Turf>, at: Vec2) -> bool {
        Self::fills(together, turf, Vec3::new(at.x, 0.0, at.y))
    }

    /// See [`watchers`].
    pub fn watchers(together: Option<&PlayGroup>, at: Vec2) -> impl Iterator<Item = Vec3> + '_ {
        together.into_iter().flat_map(move |t| watchers(&t.mates, &t.looks, at))
    }

    /// Metres on the ground from `at` to the nearest of the group: this machine's own player at `me`, or a mate.
    pub fn away(together: Option<&PlayGroup>, me: Vec2, at: Vec2) -> f32 {
        let mates = together.into_iter().flat_map(|t| &t.mates);
        mates.fold(me.distance(at), |d, m| d.min(Vec2::new(m.x, m.z).distance(at)))
    }
}

/// So far off a camera may still make somebody or something out with nothing in between.
pub const SEEN_BY_A_MATE: f32 = 200.0;

/// Where the cameras of those `mates` are whose picture `at` might be in, going by where they look and how far it is: whether
/// something solid stands between is for the caller to find out. The word about a camera is half a second old, so the picture
/// is taken wider than it is.
pub fn watchers<'a>(mates: &'a [Vec3], looks: &'a [f32], at: Vec2) -> impl Iterator<Item = Vec3> + 'a {
    mates.iter().enumerate().filter_map(move |(i, &m)| {
        let forward = looks.get(i).map(|yaw| Vec2::new(yaw.sin(), yaw.cos()));
        // The camera hangs behind the body.
        let eye = Vec2::new(m.x, m.z) - forward.unwrap_or_default() * 4.0;
        let to = at - eye;
        let far = to.length();
        let ahead = forward.is_none_or(|f| far < 12.0 || to.dot(f) > 0.2 * far);
        (far < SEEN_BY_A_MATE && ahead).then(|| Vec3::new(eye.x, m.y + 1.8, eye.y))
    })
}

/// How many times the surroundings of one player a group covers, each a circle of `radius`: 1 alone or all in one place, 2 for
/// two whose circles do not meet. Each further one adds what of theirs nobody before them covers.
pub fn spread(me: Vec2, mates: &[Vec3], radius: f32) -> f32 {
    // The share of two such circles that lies in both.
    let overlap = |apart: f32| {
        let half = (apart / (2.0 * radius)).min(1.0);
        (2.0 / std::f32::consts::PI) * (half.acos() - half * (1.0 - half * half).sqrt())
    };
    let mut seen = vec![me];
    let mut all = 1.0;
    for m in mates {
        let m = Vec2::new(m.x, m.z);
        all += seen.iter().map(|&p| 1.0 - overlap(p.distance(m))).fold(1.0, f32::min);
        seen.push(m);
    }
    all
}

/// On somebody at a fixed post (a shopkeeper, a ranger) whom every machine makes for itself, so that its own counter and jobs work
/// when a friend stands nearer. The net makes no mirror of such a person.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Fixture;

/// On somebody who walks a dog: what the dog looks like, for a friend's machine to draw one beside its puppet of them.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnLead {
    pub coat: u8,
    /// In per cent of the usual size.
    pub size: u8,
}

// ---- components ---------------------------------------------------------------------------------------------------------

/// The truth about where something is. Core moves it and copies it to the drawing transform. Systems that guide something
/// themselves ([`Motion::Guided`]) write it in `Phase::Move`.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Body {
    /// Feet, or the middle of a car at road height.
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    /// Half width, half height, half length.
    pub half: Vec3,
}

/// The nose-up angle of a car on a slope, in radians: uphill positive. Whoever guides a car (traffic, police) keeps it
/// up to date; the drawing tilts the car by it when it is there, and draws the car level when it is not.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Pitch(pub f32);

impl Pitch {
    /// The rotation of a car that faces `yaw` and is tilted nose-up by `pitch`. With no pitch it is the flat rotation.
    pub fn rotation(yaw: f32, pitch: f32) -> Quat {
        let flat = Quat::from_rotation_y(yaw);
        if pitch == 0.0 { flat } else { flat * Quat::from_rotation_x(-pitch) }
    }
}

#[cfg(test)]
mod pitch_tests {
    use super::Pitch;
    use glam::{Quat, Vec3};

    #[test]
    fn a_climbing_car_points_its_nose_up_and_a_flat_one_is_drawn_as_before() {
        let yaw = 0.7;
        assert_eq!(Pitch::rotation(yaw, 0.0), Quat::from_rotation_y(yaw));
        let nose = Pitch::rotation(yaw, 0.08) * Vec3::Z;
        assert!((nose.y - 0.08f32.sin()).abs() < 1e-5, "{nose}");
        let level = Vec3::new(nose.x, 0.0, nose.z).normalize();
        assert!((level - Quat::from_rotation_y(yaw) * Vec3::Z).length() < 1e-5);
        assert!((Pitch::rotation(yaw, -0.08) * Vec3::Z).y < 0.0, "downhill the nose goes down");
    }
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    /// Core moves it with collisions.
    #[default]
    Free,
    /// Its owner writes [`Body`]; core still finds its contacts. A hard hit turns it `Free` ([`Crash`]).
    Guided,
    /// Asleep until something hits it.
    Still,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Player;

#[derive(Component, Clone, Debug)]
pub struct Person {
    pub role: Role,
    /// Seed for looks, name and temper.
    pub seed: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    Player,
    Civilian,
    Officer,
    Criminal,
    Medic,
    Firefighter,
    Shopkeeper,
    /// Builds on a plot: hard hat and hi-vis vest.
    Builder,
    /// Belongs to a mission; crowd and police leave it alone.
    Story,
}

/// How a person wants to walk. Written by its owner in `Think`.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Walk {
    /// World direction on the ground, length 0 to 1.
    pub way: Vec2,
    pub speed: f32,
    /// Look here instead of along the way.
    pub face: Option<f32>,
    pub jump: bool,
}

/// What a person's body does, for the figure. `Move` lets the legs follow the speed.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Act {
    #[default]
    Move,
    /// Pitch of the aim.
    Aim(f32),
    Fire(f32),
    Reload,
    Punch(u8),
    Swing(u8),
    Block,
    Flinch,
    Cower,
    HandsUp,
    /// Face down on the floor with the hands beside the head, as told. The head is ahead.
    Lie,
    Cuffed,
    Talk,
    CallPhone,
    Cover,
    Sit,
    GetIn,
    GetOut,
    /// Down and limp. The figures system plays the fall from the body's velocity.
    Limp,
}

/// What somebody passes the time with, on a person beside their [`Act`]. Anyone adds it, and takes it away again. It shows while
/// the act is `Move`, `Talk` or `CallPhone`, a `Meal` while it is `Sit`; any other act hides it with all its things. The figures
/// system draws it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pastime {
    /// Films what is ahead of the body with a raised phone, in both hands or in one.
    Film { both: bool },
    /// Under an open umbrella, standing or walking. The colour is 0 to 3.
    Umbrella { colour: u8 },
    /// Stands and plays the guitar.
    Guitar,
    /// Eats and drinks: at a table, whose top is 0.74 m high and begins 0.30 m ahead of the body, or out of the hand. Whoever does it
    /// while the act is `Move` eats on their feet.
    Meal { table: bool },
    /// Takes something small from ahead, at the height of the chest, and puts it into a pocket: 0.9 seconds.
    Take,
    /// Dresses a wound with both hands.
    Bandage,
    /// Runs for sport, best at 2.4 to 3.2 m/s, only while the act is `Move`. Whoever has it from the start wears running clothes.
    Jog,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Health {
    pub now: f32,
    pub full: f32,
    pub armour: f32,
}

/// Added by the health system at zero health. The body stays where it is.
#[derive(Component, Clone, Copy, Debug)]
pub struct Dead {
    pub since: f64,
    pub by: Option<Entity>,
}

/// How many vehicles were made since the program started. A new game or a loaded one counts on, as the numbers of entities do: the same
/// run is only asked of the same game played from the start of the program.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct VehiclesMade(pub u32);

/// Gives a new vehicle its own number. Without the resource, as in small tests, it stays 0.
fn number(mut world: DeferredWorld, new: HookContext) {
    if world.get::<Vehicle>(new.entity).is_none_or(|v| v.own != 0) {
        return;
    }
    let Some(mut made) = world.get_resource_mut::<VehiclesMade>() else { return };
    made.0 += 1;
    let own = made.0;
    if let Some(mut vehicle) = world.get_mut::<Vehicle>(new.entity) {
        vehicle.own = own;
    }
}

#[derive(Component, Clone, Debug, Default)]
#[component(on_insert = number)]
pub struct Vehicle {
    /// Model id, such as `mote_hatch`.
    pub model: String,
    pub paint: u32,
    /// Seat 0 drives.
    pub seats: [Option<Entity>; 4],
    pub keeper: Keeper,
    /// 1 new, 0 wrecked.
    pub shape: f32,
    pub on_fire: bool,
    pub lights: bool,
    pub siren: bool,
    pub horn: bool,
    /// -1 left, 1 right, 2 hazard.
    pub blinker: i8,
    /// Vehicles are counted as they are made, and this one keeps its number as long as it is there. Never draw lots with the number
    /// of an entity: that is another one as soon as anything else in the world is made before it.
    pub own: u32,
}
impl Vehicle {
    /// To draw lots with, always the same ones for the same vehicle.
    pub fn seed(&self) -> u32 {
        self.own ^ self.paint
    }
    /// A taxi with nobody in it but the driver: its sign is lit.
    pub fn for_hire(&self) -> bool {
        self.model == "city_taxi" && self.shape > 0.0 && self.seats[0].is_some() && self.seats[1..].iter().all(Option::is_none)
    }
    /// A bicycle: no engine, no fuel, no plate.
    pub fn pedalled(&self) -> bool {
        self.model.starts_with("tallow_")
    }
}
/// On a [`Vehicle`] that is neither a car nor a bike. Its own system moves it, and answers who gets in and out.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OffRoad {
    Boat,
    Aircraft,
    Horse,
}
/// On a car whose engine does not run just now because it has no fuel. Written by the fuel system; it rolls, and is quiet.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Stalled;
/// On a car whose engine nobody has turned a key for yet: it can be braked and steered, it rolls, and is quiet. Written by the
/// theft system and by core.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unstarted;
/// On one of the last vehicles the player took: whoever clears away what is left behind leaves it there. Written beside the systems.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Spared;
/// On a car that is not to change hands just now: it crosses a junction, or is too near one to be taken into a lane where it
/// goes. Written by traffic, and only in a game with friends.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Crossing;
/// In a query of vehicles: only those on wheels, for engines, tyres, skids and lamps.
pub type OnRoad = Without<OffRoad>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Keeper {
    #[default]
    Nobody,
    Player,
    Civilian,
    Police,
    Story,
}

/// Written by whoever drives. Core turns it into motion for a `Free` car.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Pedals {
    /// 1 full throttle, -1 brake, then reverse.
    pub drive: f32,
    /// 1 left.
    pub steer: f32,
    pub handbrake: bool,
}

/// On a person in a car. Written by core.
#[derive(Component, Clone, Copy, Debug)]
pub struct Seated {
    pub car: Entity,
    pub seat: u8,
}

/// Which system made this entity and may remove it. A system never despawns another system's entity: it sends [`Release`].
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Owner(pub &'static str);
/// The [`Owner`] of the people and vehicles that another player's machine keeps, when friends play together. This machine only shows
/// them: it takes nothing off their health, and at the wheel of such a car nobody sits down before it has changed hands.
pub const AFAR: &str = "net";

// ---- requests: anyone writes, one system answers ------------------------------------------------------------------------

/// Answered by core with a finished entity on `entity` (spawn an empty one first, so that you know it).
#[derive(Message, Clone, Debug)]
pub struct MakePerson {
    pub entity: Entity,
    pub owner: &'static str,
    pub role: Role,
    pub seed: u32,
    pub at: Vec3,
    pub yaw: f32,
}
#[derive(Message, Clone, Debug)]
pub struct MakeCar {
    pub entity: Entity,
    pub owner: &'static str,
    pub model: String,
    pub paint: u32,
    pub keeper: Keeper,
    pub at: Vec3,
    pub yaw: f32,
    pub motion: Motion,
}
/// Take over an entity, for example a stolen traffic car. Core changes [`Owner`]; the old owner forgets it.
#[derive(Message, Clone, Copy, Debug)]
pub struct Release {
    pub entity: Entity,
    pub to: &'static str,
}
/// Answered by core with [`GotIn`] or nothing. `force` pulls the present driver out.
#[derive(Message, Clone, Copy, Debug)]
pub struct GetIn {
    pub who: Entity,
    pub car: Entity,
    pub seat: u8,
    pub force: bool,
}
#[derive(Message, Clone, Copy, Debug)]
pub struct GetOut {
    pub who: Entity,
    /// Roll out at speed.
    pub dive: bool,
}
#[derive(Message, Clone, Copy, Debug)]
pub struct Teleport {
    pub who: Entity,
    pub at: Vec3,
    pub yaw: f32,
}
/// Answered by the economy; `amount` may be negative. Check [`Wallet`] first: `funds()` for a business, `cash` for who takes only
/// cash. What the cash does not cover comes from the account.
#[derive(Message, Clone, Debug)]
pub struct Pay {
    pub amount: i64,
    pub why: String,
}
/// Answered by weapons.
#[derive(Message, Clone, Debug)]
pub struct GiveWeapon {
    pub who: Entity,
    pub weapon: String,
    pub rounds: u32,
}
/// What was lent goes back, with whatever is left in it. Answered by weapons.
#[derive(Message, Clone, Copy, Debug)]
pub struct TakeWeapon {
    pub who: Entity,
    pub weapon: &'static str,
}
/// A person wants to use what it holds at `target`. Answered by weapons and melee.
#[derive(Message, Clone, Copy, Debug)]
pub struct Attack {
    pub who: Entity,
    pub target: Vec3,
    /// 0 to 1.
    pub skill: f32,
}
/// Answered by health. Everything that hurts sends this: shots, fists, cars, falls, fire.
#[derive(Message, Clone, Copy, Debug)]
pub struct Hurt {
    pub who: Entity,
    pub by: Option<Entity>,
    pub amount: f32,
    pub how: Harm,
    pub at: Vec3,
    pub push: Vec3,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Harm {
    Shot,
    Fist,
    Blunt,
    Blade,
    Car,
    Fall,
    Fire,
    Blast,
}
/// An officer was paid to look away (the laundry bribe). oc-police sends their car back for them and it drives off.
#[derive(Message, Clone, Copy, Debug)]
pub struct Bribed {
    pub who: Entity,
}
/// An officer who was paid and has not been given a new reason since: no chase for what was done before.
/// Taken away when the player gets a star again (a new crime in front of them).
#[derive(Component, Clone, Copy, Debug)]
pub struct PaidOff;
/// Answered by the HUD.
#[derive(Message, Clone, Debug)]
pub struct Notice {
    pub text: String,
    pub big: bool,
    /// The answer to what the player just did, such as saving or buying: shown at once, in place of the one on the screen.
    /// Others wait for their turn.
    pub answer: bool,
}
/// A short lesson for a new player, for when something happens for the first time. The HUD shows each `id` once in a saved game, when
/// there is room, and keeps it to be read again under Help. Write it whenever it fits; it is no trouble to write it again.
#[derive(Message, Clone, Debug)]
pub struct Hint {
    pub id: String,
    /// One or two words.
    pub title: String,
    /// At most about sixty letters. `{interact}` stands for the player's own key; the names are in `oc-hud`'s `DOINGS`.
    pub text: String,
}
/// A spoken line, shown as a subtitle.
#[derive(Message, Clone, Debug)]
pub struct Say {
    pub who: String,
    pub text: String,
    pub seconds: f32,
    pub kind: Spoken,
}
/// What becomes of a spoken line that has to wait for others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spoken {
    /// Part of a mission or a job: always shown, in the order it was sent.
    Mission,
    /// The last word before force, such as "Come down! Stunner!": shown before every other order, and none takes its place.
    Force,
    /// The player has to act on it at once, such as "Stop or we open fire": shown before `Street`, forgotten when late.
    Warning,
    /// Everybody else, and the radio: forgotten when late.
    Street,
}
/// Somebody says something with their voice. Answered by sound, which has a few recorded lines for each [`Cue`] and picks one that
/// the person has not just said; what cannot be heard is left out. A caption, if there is to be one, is a [`Say`] beside it in the
/// same frame. Without this message sound looks for the speaker of a `Say` by itself, and may take the wrong one of two. A vehicle or
/// an aircraft speaks through its loudspeaker.
#[derive(Message, Clone, Copy, Debug)]
pub struct Utter {
    pub who: Entity,
    pub what: Cue,
}
/// What a voice means to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Cue {
    // Calm.
    Hello,
    ShopHello,
    /// To somebody who begins to talk: "Yes? What is it?"
    Yes,
    Rain,
    Thanks,
    NoIdea,
    /// Does not want to talk.
    Refuses,
    Goodbye,
    /// Goes, and not as a friend.
    Leaves,
    Insulted,
    /// "What are you looking at?"
    Stare,
    /// "Are you following me?"
    Followed,
    /// "Aren't you the one they're looking for?"
    Wanted,
    CallsPolice,
    // Loud.
    Bumped,
    /// A car has just missed them.
    NearMiss,
    /// Sees a weapon in somebody's hand.
    Armed,
    /// Has seen a crime.
    Shocked,
    Threat,
    Defies,
    /// Gives what is asked for.
    Surrenders,
    LeaveMe,
    Help,
    Panic,
    Carjacked,
    Pain,
    // Orders.
    MoveAlong,
    Stop,
    Hands,
    Ground,
    Drop,
    Arrest,
    LastWarning,
    OfficerDown,
}
/// Answered by sound. `at` is `None` for sounds in the player's head, such as menu clicks.
#[derive(Message, Clone, Debug)]
pub struct PlaySound {
    pub name: String,
    pub at: Option<Vec3>,
    pub volume: f32,
    pub pitch: f32,
}
/// A short effect. Answered by the effects system.
#[derive(Message, Clone, Copy, Debug)]
pub struct Effect {
    pub kind: Fx,
    pub at: Vec3,
    pub way: Vec3,
    pub size: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fx {
    Muzzle,
    Tracer,
    Dust,
    Spark,
    Glass,
    Smoke,
    Flame,
    Splash,
    Skid,
    Blast,
}
/// The player wants to save now, or to load. Saves after a mission come by themselves. Answered by saves with [`Saving`] or [`Restored`].
#[derive(Message, Clone, Copy, Debug)]
pub struct SaveRequest {
    pub load: bool,
}

// ---- facts: one system writes, anyone reads -----------------------------------------------------------------------------

#[derive(Message, Clone, Copy, Debug)]
pub struct GotIn {
    pub who: Entity,
    pub car: Entity,
    pub seat: u8,
    pub pulled_out: Option<Entity>,
}
#[derive(Message, Clone, Copy, Debug)]
pub struct GotOut {
    pub who: Entity,
    pub car: Entity,
}
/// Core found room and put this person out of a road vehicle in a dive.
#[derive(Message, Clone, Copy, Debug)]
pub struct DivedOut {
    pub who: Entity,
    /// Vehicle speed at the exit, in metres per second.
    pub speed: f32,
    pub bike: bool,
}
/// A car hit something solid or another car. From core.
#[derive(Message, Clone, Copy, Debug)]
pub struct Crash {
    pub car: Entity,
    pub other: Option<Entity>,
    /// Metres a second into the obstacle.
    pub speed: f32,
    pub at: Vec3,
}
/// A car hit a person. From core; health turns it into [`Hurt`].
#[derive(Message, Clone, Copy, Debug)]
pub struct Struck {
    pub who: Entity,
    pub car: Entity,
    pub speed: f32,
    pub at: Vec3,
}
/// A shot was fired. From weapons.
#[derive(Message, Clone, Copy, Debug)]
pub struct Fired {
    pub by: Entity,
    pub from: Vec3,
    pub to: Vec3,
    pub hit: Option<Entity>,
}
/// A rocket flew from `from` to `to` in this frame. From weapons: a helicopter of the police that the segment runs through is
/// brought down by it, and whoever fired it answers for that.
#[derive(Message, Clone, Copy, Debug)]
pub struct Rocket {
    pub by: Entity,
    pub from: Vec3,
    pub to: Vec3,
}
/// The police helicopters in the air this frame: where each is and how fast it goes. A rocket steers for one of them and leads it,
/// as a helicopter 45 m off moves some metres in the second and a rocket takes about one to get there.
#[derive(Resource, Default, Clone, Debug)]
pub struct Aircraft(pub Vec<Rotorcraft>);
/// One of them: where it is, how fast it goes, and its hull as spheres (middle and radius) in the world.
#[derive(Clone, Debug)]
pub struct Rotorcraft {
    pub at: Vec3,
    pub velocity: Vec3,
    pub hull: Vec<(Vec3, f32)>,
}
/// From health.
#[derive(Message, Clone, Copy, Debug)]
pub struct Died {
    pub who: Entity,
    pub by: Option<Entity>,
    pub how: Harm,
}
/// A hack went in on a target of the city, by the Hacking app. `act` is the act's name, one of [`HACK_ACTS`]. **Written by the
/// hacking app**; the missions read it for their `hack` goals.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hacked {
    pub target: u32,
    pub act: &'static str,
}

/// The names of the acts of the Hacking app, as the missions write them in `hack` goals.
pub const HACK_ACTS: [&str; 15] = [
    "watch",
    "loop",
    "wipe",
    "unlock",
    "lock",
    "alarm off",
    "divert",
    "lights out",
    "green",
    "all red",
    "payout",
    "start",
    "lure",
    "open boot",
    "stop",
];

/// Something people nearby notice.
#[derive(Message, Clone, Copy, Debug)]
pub struct Alarm {
    pub at: Vec3,
    pub kind: AlarmKind,
    pub by: Option<Entity>,
    /// Heard this far.
    pub reach: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlarmKind {
    Gunshot,
    WeaponDrawn,
    Fight,
    Crash,
    Body,
    Blast,
    Siren,
    /// Once for each time a horn is blown. For one at the wheel `by` is the car, not the driver.
    Horn,
}
/// The player whistled, on foot. A dog or a horse of theirs comes, others look up. From the game, once for each whistle.
#[derive(Message, Clone, Copy, Debug)]
pub struct Whistled {
    pub by: Entity,
    pub at: Vec3,
    /// Heard this far.
    pub reach: f32,
}
/// Somebody broke the law. The police system decides whether anyone saw it; a crime nobody saw gives no stars.
#[derive(Message, Clone, Copy, Debug)]
pub struct Crime {
    pub kind: CrimeKind,
    pub by: Entity,
    pub victim: Option<Entity>,
    pub at: Vec3,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CrimeKind {
    CarTheft,
    CarJacking,
    Assault,
    Murder,
    OfficerHurt,
    OfficerKilled,
    ShotFired,
    WeaponShown,
    HitAndRun,
    Robbery,
    Damage,
    Burglary,
    /// Out of a shop with goods that are not paid for.
    Shoplifting,
}
/// The player was cuffed or died, and comes back at a station or hospital. From the health system.
#[derive(Message, Clone, Copy, Debug)]
pub struct Setback {
    pub arrested: bool,
}
#[derive(Message, Clone, Debug)]
pub struct MissionStarted {
    pub id: String,
}
#[derive(Message, Clone, Debug)]
pub struct MissionEnded {
    pub id: String,
    pub won: bool,
}
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct Saving;
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct Restored;

/// On a person whose shots are quiet, such as those through a silencer: they are heard this far, in metres, instead of as far as
/// a shot usually is. Written by weapons beside every change of what is in hand. Whoever reads [`Fired`] and has a hearing distance
/// of its own takes the smaller one.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Muffled(pub f32);
impl Muffled {
    /// How far a shot is heard that would usually carry `usual` metres.
    pub fn reach(quiet: Option<&Muffled>, usual: f32) -> f32 {
        quiet.map_or(usual, |q| usual.min(q.0))
    }
}

/// On the player while the lamp on their gun burns. Whoever sees less far by night sees them as by day. Written by weapons.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shines;

/// Which big game the player may shoot just now, by [`Quarry::kind`]: with a licence, and below the limit. Written by hunting. While
/// a kind is not in it, a shot only drives such an animal off. Whoever wants it inserts it with `init_resource`.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Season(pub Vec<&'static str>);
impl Season {
    pub fn is_open(&self, kind: &str) -> bool {
        self.0.contains(&kind)
    }
}
/// Something happened to big game that one system moves and another counts. `Hit` and `Dead` come from the animal's own system,
/// `Taken` from hunting: then the animal's system takes the body away.
#[derive(Message, Clone, Copy, Debug)]
pub struct Quarry {
    /// Such as `alligator`, or `crocodile`, which is protected.
    pub kind: &'static str,
    /// The same animal has the same number for as long as it lives.
    pub id: u32,
    /// Its length in metres.
    pub size: f32,
    pub at: Vec3,
    pub by: Option<Entity>,
    pub state: Bag,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bag {
    Hit,
    Dead,
    Taken,
}

/// What a weapon id stands for, for everybody who has to look at somebody's hands without knowing the weapons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    Empty,
    /// Struck or stabbed with.
    Melee,
    /// A gun for one hand.
    Short,
    /// A gun for two hands.
    Long,
    /// Grenades and the like: nobody waits until it flies.
    Thrown,
}
impl Hands {
    /// An id nobody knows is a gun for one hand, to be careful.
    pub fn of(weapon: &str) -> Hands {
        match weapon {
            "" => Hands::Empty,
            "knife" | "bat" | "crowbar" | "hammer" | "golf" => Hands::Melee,
            "shotgun" | "rifle" | "marksman" | "launcher" | "crossbow" => Hands::Long,
            "grenade" | "firebottle" | "smoke" | "flare" => Hands::Thrown,
            _ => Hands::Short,
        }
    }
    pub fn is_gun(self) -> bool {
        matches!(self, Hands::Short | Hands::Long)
    }
}

/// Small seeded chance, so that a run can be repeated. Not for secrets.
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub u64);
impl Dice {
    pub fn roll(&mut self) -> u32 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }
    /// From 0 up to, but not including, 1.
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

// ---- hunting ------------------------------------------------------------------------------------------------------------

/// What the hunting system tells those who own wild animals, beside [`Season`]. It writes this before `Phase::Think`; they read it
/// when their animals look, listen and smell. Without it nothing is different from a walk in the country.
#[derive(Resource, Clone, Debug)]
pub struct Hunt {
    /// The way the player's smell drifts with the wind, as long as it is far, in metres.
    pub scent: Vec2,
    /// How much of the player there is to see: 1 in the open, little in a blind or up in a high seat.
    pub shown: f32,
    /// Calls and feed: who is calm and near enough comes to have a look.
    pub lures: Vec<Lure>,
    /// Single animals for a task. The owner of the kind keeps each of them near its place for as long as it stands here.
    pub special: Vec<Special>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lure {
    pub kinds: &'static [&'static str],
    pub at: Vec3,
    pub reach: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Special {
    pub kind: &'static str,
    /// Comes back as [`Quarry::id`]; ordinary animals have numbers from 1000 on.
    pub id: u32,
    /// 1 is an ordinary one.
    pub scale: f32,
    pub at: Vec3,
}
impl Default for Hunt {
    fn default() -> Hunt {
        Hunt { scent: Vec2::ZERO, shown: 1.0, lures: Vec::new(), special: Vec::new() }
    }
}
impl Hunt {
    /// How strongly somebody at `at` smells to a nose at `nose`, 0 to 1. It drifts in a cone with the wind.
    pub fn smells(&self, at: Vec2, nose: Vec2) -> f32 {
        let (far, to) = (self.scent.length(), nose - at);
        let long = to.length();
        if far < 1.0 || long >= far || to.dot(self.scent) < 0.86 * long * far { 0.0 } else { 1.0 - long / far }
    }
}

/// Dead game is dragged, carried or lies in a car: from hunting, whenever it moves. The animal's system draws it there, limp, until
/// it is [`Bag::Taken`]; `hidden` is in a boot with the lid shut.
#[derive(Message, Clone, Copy, Debug)]
pub struct DeadGame {
    pub kind: &'static str,
    pub id: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub hidden: bool,
}

/// An animal set its feet there: every few metres, by its owner, near the player only. Hunting draws the tracks and lets them fade.
#[derive(Message, Clone, Copy, Debug)]
pub struct Trod {
    pub kind: &'static str,
    pub at: Vec3,
    pub yaw: f32,
    /// It was hit, and will fall before long.
    pub hurt: bool,
    /// So many seconds ago: 0, or more for the tracks somebody finds who comes there later.
    pub age: f32,
}

/// Dirty money that a crime pays: it goes into the dirty purse (`Wallet.dirty`), where no shop takes it. **Answered by oc-laundry.** The
/// play script sends it as `dirty <amount>`.
#[derive(Message, Clone, Debug)]
pub struct Dirty {
    pub amount: i64,
    pub why: String,
}

/// Heat put on the criminal place that is hottest already, as a crime or a neighbour's complaint does. **Answered by oc-laundry.** The
/// play script sends it as `heat <amount>`; the rules then decide what the heat brings (a letter, a watch, a warrant, a raid).
#[derive(Message, Clone, Debug)]
pub struct Heat {
    pub amount: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vehicle_keeps_its_own_number_whatever_else_is_made() {
        let numbers = |others: usize| {
            let mut world = World::new();
            world.init_resource::<VehiclesMade>();
            (0..others).for_each(|_| _ = world.spawn_empty());
            let all: Vec<Entity> = (0..3).map(|paint| world.spawn(Vehicle { paint, ..Vehicle::default() }).id()).collect();
            let of = |world: &World| all.iter().map(|e| world.get::<Vehicle>(*e).unwrap().own).collect::<Vec<_>>();
            let first = of(&world);
            // One goes, and another comes in its place.
            world.despawn(all[1]);
            let next = world.spawn(Vehicle::default()).id();
            assert_eq!(world.get::<Vehicle>(next).unwrap().own, 4);
            // Its stand-in in a replay is the same car.
            let copy = world.get::<Vehicle>(all[2]).unwrap().clone();
            let copy = world.spawn(copy).id();
            assert_eq!(world.get::<Vehicle>(copy).unwrap().own, 3);
            first
        };
        assert_eq!(numbers(0), [1, 2, 3]);
        assert_eq!(numbers(5), [1, 2, 3]);
    }

    #[test]
    fn cash_goes_first_and_the_account_pays_the_rest() {
        let mut w = Wallet { cash: 100, account: 50, drawn: 0, dirty: 0 };
        assert!(!w.spend(151) && !w.spend(-5) && w.funds() == 150);
        assert!(w.spend(80) && (w.cash, w.account, w.drawn) == (20, 50, 0));
        assert!(w.spend(30) && (w.cash, w.account, w.drawn) == (0, 40, 10));
        w.take(1000);
        assert_eq!((w.cash, w.account, w.drawn), (0, 0, 50));
    }

    #[test]
    fn dice_repeat_and_stay_in_range() {
        let (mut a, mut b) = (Dice(7), Dice(7));
        for _ in 0..1000 {
            let x = a.unit();
            assert_eq!(x, b.unit());
            assert!((0.0..1.0).contains(&x));
        }
    }

    #[test]
    fn only_what_does_harm_threatens() {
        let held = |weapon: &str, aiming| Held { weapon: weapon.into(), aiming, ..Held::default() };
        assert!(["pistol", "flaregun", "taser", "knife", "grenade", "firebottle"].iter().all(|w| held(w, true).threatens()));
        assert!(["", "smoke", "flare"].iter().all(|w| !held(w, true).threatens()));
        assert!(!held("pistol", false).threatens() && held("pistol", false).harms() && !held("flare", false).harms());
    }

    #[test]
    fn the_highest_prompt_wins() {
        let mut p = Prompt::default();
        p.offer(1, "low");
        p.offer(5, "high");
        p.offer(3, "middle");
        assert_eq!(p.text, "high");
    }

    #[test]
    fn a_car_at_hand_does_not_take_the_use_key_away() {
        let shown = |offers: &[(u8, &str)]| {
            let mut p = Prompt::default();
            offers.iter().for_each(|o| p.offer(o.0, o.1));
            (p.rank, p.text.clone(), p.line())
        };
        let is = |rank: u8, text: &str, line: &str| (rank, text.to_string(), line.to_string());
        let (talk, car) = ((1, "E  TALK TO PELL"), (20, "F  STEAL THE HALDEN SUV"));
        let both = is(1, "E  TALK TO PELL", "E  TALK TO PELL · F  STEAL");
        assert_eq!(shown(&[talk, car]), both);
        assert_eq!(shown(&[car, talk]), both);
        assert_eq!(shown(&[car]), is(20, car.1, car.1));
        // The better one of the use key's stands, and what is not on a key only hides both when it ranks before both.
        assert_eq!(shown(&[talk, car, (5, "E  SHOP")]), is(5, "E  SHOP", "E  SHOP · F  STEAL"));
        assert_eq!(
            shown(&[(4, "Bertrand is calling"), talk, (20, "HOLD F  JACK THE VAN")]),
            is(1, talk.1, "E  TALK TO PELL · HOLD F  JACK")
        );
        let cuffs = "PRESS E FAST TO BREAK FREE  0 %";
        assert_eq!(shown(&[talk, (90, cuffs), car]), is(90, cuffs, cuffs));
        // Whoever needs both keys stands alone.
        let along = "F  STEAL · E  RIDE ALONG";
        assert_eq!(shown(&[car, (21, along), talk]), is(21, along, along));
        // The wardrobe adds its key to the line of the boot, before or after the car's own door offers.
        let mut p = Prompt::default();
        p.offer(22, "E  OPEN THE BOOT");
        p.text.push_str(" · R  CLOTHES");
        p.offer(20, "F  GET IN THE HALDEN SUV");
        assert_eq!(p.line(), "E  OPEN THE BOOT · R  CLOTHES · F  GET IN");
    }

    #[test]
    fn what_cannot_wait_is_read_first_and_the_keys_stay_as_they_are() {
        let start = (3, "E  START THE LONG WAY HOME");
        for (rank, line) in [
            (Prompt::URGENT, "F  GET OUT, IT IS BURNING · E  START THE LONG WAY HOME · V  HIT"),
            (Prompt::URGENT - 1, "E  START THE LONG WAY HOME · F  GET OUT, IT IS BURNING · V  HIT"),
        ] {
            let out = (rank, "F  GET OUT, IT IS BURNING");
            for offers in [[start, out], [out, start]] {
                let mut p = Prompt::default();
                p.offer(1, "V  HIT");
                offers.iter().for_each(|o| p.offer(o.0, o.1));
                // Who goes by the text and the rank to see whether a key is theirs finds the same as ever.
                assert_eq!((p.rank, p.text.as_str(), p.beside.as_str()), (3, start.1, out.1));
                assert_eq!(p.line(), line);
            }
        }
    }

    #[test]
    fn a_key_goes_by_the_line_that_was_read_before_it() {
        let shop = "E  SHOP, $1,250.50";
        let mut p = Prompt::default();
        p.offer(5, shop);
        assert!(p.read(shop), "where nobody begins a frame, what is offered counts");
        p.begin();
        assert_eq!((p.text.as_str(), p.rank, p.line()), ("", 0, String::new()));
        // Somebody else is more urgent from this frame on: the press was still for the shop, whoever offers first.
        p.offer(60, "E  STOP CALL");
        assert!(p.read(shop) && p.read("E  SHOP, $990") && !p.read("E  STOP CALL"));
        assert!(!p.read("E  SHOE, $990") && !p.read("E  SH") && !p.read(""));
        p.offer(5, shop);
        p.begin();
        assert!(p.read("E  STOP CALL") && !p.read(shop), "now it is hidden");
        p.begin();
        assert!(!p.read("E  STOP CALL") && !p.read(""), "and here nothing was shown");
        // Somebody adds a part to the line of the boot, and the car's door stands beside it.
        p.offer(22, "E  OPEN THE BOOT");
        p.text.push_str(" · R  CLOTHES");
        p.offer(20, "F  GET IN THE VAN");
        p.begin();
        assert!(p.read("E  OPEN THE BOOT") && p.read("F  GET IN THE VAN") && !p.read("R  CLOTHES"));
    }

    #[test]
    fn a_press_is_taken_once_and_only_by_its_own_line() {
        let mut prompt = Prompt::default();
        prompt.offer(5, "E  SHOP");
        prompt.begin();
        let mut keys = Pressed { just: vec![Action::Interact, Action::Jump], ..Pressed::default() };
        keys.focus = Focus::Menu;
        assert!(!keys.takes(Action::Interact, &prompt, "E  SHOP"), "a menu has the keys");
        keys.focus = Focus::Game;
        assert!(!keys.takes(Action::Interact, &prompt, "E  TALK") && !keys.takes(Action::Reload, &prompt, "E  SHOP"));
        assert!(keys.takes(Action::Interact, &prompt, "E  SHOP"));
        assert!(!keys.takes(Action::Interact, &prompt, "E  SHOP") && keys.just == [Action::Jump]);
    }

    #[test]
    fn one_can_ask_what_f_stood_for() {
        for (lines, f) in [
            (&[(20, "F  STEAL THE VAN")][..], Some("STEAL THE VAN")),
            (&[(20, "HOLD F  JACK THE VAN"), (1, "E  TALK")], Some("JACK THE VAN")),
            (&[(24, "E  RIDE, $2 · F  TAKE THE BUS")], Some("TAKE THE BUS")),
            (&[(23, "F  TAKE OVER · E  RIDE ALONG")], Some("TAKE OVER")),
            (&[(50, "{enter}  GET OUT, IT IS BURNING")], Some("GET OUT, IT IS BURNING")),
            (&[(1, "E  TALK")], None),
            (&[], None),
        ] {
            let mut p = Prompt::default();
            lines.iter().for_each(|l| p.offer(l.0, l.1));
            p.begin();
            assert_eq!(p.read_f(), f, "{lines:?}");
        }
    }

    #[test]
    fn a_takedown_stands_beside_what_the_other_keys_do() {
        let blow = (6, "V  TAKE DOWN");
        let shown = |offers: &[(u8, &str)]| {
            let mut p = Prompt::default();
            offers.iter().for_each(|o| p.offer(o.0, o.1));
            (p.rank, p.line())
        };
        assert_eq!(shown(&[blow]), (6, blow.1.to_string()));
        // Better or worse, sooner or later: both are there, and the use key's line keeps its own rank.
        for (rank, line) in [(7, "E  TAKE THE LEDGER"), (1, "E  TALK"), (20, "F  STEAL THE VAN"), (7, "CRACKING THE SAFE  40 %")] {
            let both = (rank, format!("{line} · V  TAKE DOWN"));
            assert_eq!(shown(&[blow, (rank, line)]), both);
            assert_eq!(shown(&[(rank, line), blow]), both);
        }
        let all = "E  TALK · F  STEAL · V  TAKE DOWN";
        assert_eq!(shown(&[(20, "F  STEAL THE VAN"), blow, (1, "E  TALK")]), (1, all.to_string()));
    }

    #[test]
    fn smell_goes_with_the_wind_and_no_farther() {
        let hunt = Hunt { scent: Vec2::new(0.0, 60.0), ..Hunt::default() };
        let smells = |x: f32, z: f32| hunt.smells(Vec2::ZERO, Vec2::new(x, z));
        assert!(smells(0.0, 10.0) > smells(0.0, 40.0) && smells(0.0, 40.0) > 0.0);
        // Against the wind, across it, and too far off.
        assert_eq!([smells(0.0, -5.0), smells(20.0, 0.0), smells(0.0, 61.0)], [0.0; 3]);
        assert_eq!(Hunt::default().smells(Vec2::ZERO, Vec2::Y), 0.0);
    }
}

/// What the world did to a courier's bag: it arrived at its front, lies on the ground where the courier was knocked down, was picked up
/// by the player, or a stranger got away with it. **Answered by oc-laundry** (`Laundry::deliver`, `drop_bag`, `pick_up`, `lose_bag`).
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BagAction {
    pub bag: u32,
    pub what: BagWhat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagWhat {
    Delivered,
    Ground,
    PickedUp,
    Lost,
    /// The courier gave up before the front: the bag goes back to its place, undelivered, and nothing is washed.
    Returned,
}

/// After a raid, the officers inside have found dirty money on the player: they are to arrest them. **Laundry writes it** (once per
/// raid); **oc-police answers** by making the player wanted for one star, which its officers arrest on sight as on any arrest.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrestWish {
    pub officer: Entity,
    pub who: Entity,
}

/// Laundry writes it when an officer it wished to arrest is to stop: oc-police takes his `Cop` away, so he is a person again and
/// walks where the raid sends him. **Laundry writes it**; **oc-police answers**.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrestEnd {
    pub officer: Entity,
}

/// Laundry hands a police car and its crew to the police once they are all seated: oc-police makes them police, and the car drives away
/// as a police car leaving (`Duty::Leave`). Refused, with a log line, when the car is wrecked, on fire, or nobody is at its wheel.
/// **Laundry writes it**; **oc-police answers**.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct TakeOver {
    pub car: Entity,
    pub crew: Vec<Entity>,
}

#[cfg(test)]
mod cleared_tests {
    use super::*;

    #[test]
    fn a_place_on_a_cleared_ground_is_held_and_one_off_it_is_not() {
        let none = Cleared::default();
        assert!(!none.holds(Vec2::new(30.0, 220.0)), "nothing is held without a cleared ground");
        let held = Cleared(vec![[16.0, 206.0, 56.0, 236.0]]);
        assert!(held.holds(Vec2::new(30.0, 220.0)), "inside");
        assert!(held.holds(Vec2::new(16.0, 236.0)), "on the edge counts as on it");
        assert!(!held.holds(Vec2::new(60.0, 220.0)), "off the east side");
        assert!(!held.holds(Vec2::new(30.0, 205.0)), "off the south side");
    }
}

#[cfg(test)]
mod together_tests {
    use super::*;

    #[test]
    fn apart_the_turf_decides_and_in_a_group_only_its_master_fills() {
        let x = |x: f32| Vec3::new(x, 0.0, 0.0);
        let turf = Turf { me: x(0.0), others: vec![(x(100.0), 0.0), (x(1000.0), 0.0)] };
        let mates = |follows| PlayGroup { mates: vec![x(100.0)], follows, looks: Vec::new() };
        for (place, apart, master) in [(10.0, true, true), (90.0, false, true), (400.0, false, true), (900.0, false, false)] {
            assert_eq!(PlayGroup::fills(None, Some(&turf), x(place)), apart, "{place}");
            assert_eq!(PlayGroup::fills(Some(&PlayGroup::default()), Some(&turf), x(place)), apart, "{place}");
            assert_eq!(PlayGroup::fills(Some(&mates(false)), Some(&turf), x(place)), master, "{place}");
            assert!(!PlayGroup::fills(Some(&mates(true)), Some(&turf), x(place)), "{place}");
        }
        assert!((spread(Vec2::ZERO, &[], 100.0) - 1.0).abs() < 1e-6);
        assert!((spread(Vec2::ZERO, &[x(0.0)], 100.0) - 1.0).abs() < 1e-6);
        assert!((spread(Vec2::ZERO, &[x(200.0), x(400.0)], 100.0) - 3.0).abs() < 1e-6);
        assert!((1.3..1.9).contains(&spread(Vec2::ZERO, &[x(100.0)], 100.0)));
        let sees = |looks: &[f32], to: f32| watchers(&[x(0.0)], looks, Vec2::new(to, 0.0)).count() == 1;
        let (east, west) = (std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2);
        assert!(sees(&[east], 60.0) && !sees(&[west], 60.0) && sees(&[], 60.0) && sees(&[west], 2.0));
        assert!(!sees(&[east], SEEN_BY_A_MATE + 10.0));
        assert!(PlayGroup::fills(None, None, x(5.0)));
        assert_eq!(PlayGroup::away(Some(&mates(false)), Vec2::ZERO, Vec2::new(130.0, 0.0)), 30.0);
        assert_eq!(PlayGroup::away(None, Vec2::ZERO, Vec2::new(130.0, 0.0)), 130.0);
    }
}

#[cfg(test)]
mod sign_prompt_tests {
    use super::*;

    /// At a plot's sign the buy line (rank 4) is the one shown, and not the edge prompt (rank 2) of a ledge the player stands on: a
    /// player at the sign who is on a ledge is still offered the sign's buy.
    #[test]
    fn the_sign_line_wins_over_the_edge_prompt_on_a_ledge() {
        let mut prompt = Prompt::default();
        prompt.begin();
        prompt.offer(2, "{jump}  CATCH THE EDGE");
        prompt.offer(4, "E  BUY CELLAR STREET PLOT - $2,500");
        assert_eq!(prompt.line(), "E  BUY CELLAR STREET PLOT - $2,500");
        prompt.begin();
        prompt.offer(4, "E  BUY CELLAR STREET PLOT - $2,500");
        prompt.offer(2, "{jump}  CATCH THE EDGE");
        assert_eq!(prompt.line(), "E  BUY CELLAR STREET PLOT - $2,500", "the order of the offers does not matter");
    }
}

/// How long the player has to press each arrow of a key sequence, in seconds: the next one is shown, and a late or wrong key is a slip.
/// `f32::INFINITY` is no limit. **Core** copies it from the settings every frame; the default is 1.5 s.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct KeyTime(pub f32);
impl Default for KeyTime {
    fn default() -> KeyTime {
        KeyTime(1.5)
    }
}
