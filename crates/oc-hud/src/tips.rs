//! Short hints for a new player's first hour, each once in a saved game and at the moment it helps. Doing what a hint teaches also
//! ends it, and so does the end of what it is about. Other systems may send their own. All that were shown can be read again under Help.

use serde_json::{Value, json};
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tip<'a> {
    pub id: &'a str,
    pub title: &'a str,
    /// `{enter}` stands for the player's own key.
    pub text: &'a str,
}
/// Short enough for three lines on the smallest picture. The first that fits the moment is shown.
pub const TIPS: [Tip<'static>; 14] = [
    Tip { id: "wanted", title: "Wanted", text: "Stay unseen and out of both circles on the map." },
    Tip { id: "controls", title: "Controls", text: "{pause} opens the menu. All keys are listed under Controls." },
    Tip { id: "cars", title: "Cars", text: "{enter} at a car gets in. In traffic it throws the driver out." },
    Tip { id: "shops", title: "Shops", text: "{interact} at a counter buys. Garages repair and paint." },
    Tip { id: "weapons", title: "Weapons", text: "Hold {aim} to aim. {fire} fires, {reload} reloads." },
    Tip { id: "map", title: "Map", text: "{map} opens the map. Mark a place there and a line leads you to it." },
    Tip { id: "water", title: "Swimming", text: "{crouch} dives, {jump} comes up and climbs out at ladders and jetties." },
    Tip { id: "flying", title: "Flying", text: "{fly-up} and {fly-down}: lift or throttle. {fly-left}, {fly-right} turn." },
    Tip { id: "stealth", title: "Unseen", text: "The eye fills as somebody notices you. {crouch}: quieter steps." },
    Tip { id: "throw", title: "Throwing", text: "{aim} shows where it lands. {fire} throws." },
    Tip { id: "scope", title: "Sight", text: "Hold {run} to hold your breath for a steady aim." },
    Tip { id: "wheel", title: "Weapon wheel", text: "Hold {wheel} and point at a weapon, or press {weapon-1} to {weapon-9}." },
    Tip { id: "saving", title: "Saving", text: "The game saves itself. {pause}: save it yourself." },
    Tip { id: "phone", title: "Phone", text: "{phone} takes out the phone: messages, jobs and a cab." },
];
/// The keys of a car, for whoever sits down behind the wheel: a line each, the ones used most first, as a small picture cuts the rest.
pub const CAR_KEYS: Tip<'static> = Tip {
    id: "car-keys",
    title: "In the car",
    text: "{signal-left}, {signal-right}: indicate\n{hazards}: hazard lights\n{lights}: headlights\n{radio}, {last-radio}: radio\n\
           {horn}: horn\n{handbrake}: handbrake\n{boost}: boost, once fitted\n{camera}: camera\n{car-look-behind}: look behind\n\
           {enter}: get out\n\
           {car-keys}: this list again",
};
/// The same at the wheel of a boat. What is about sails it says too, as nothing else tells it.
pub const BOAT_KEYS: Tip<'static> = Tip {
    id: "car-keys",
    title: "At the wheel",
    text: "{forward}, {back}: more or less speed\nUnder sail {forward} hoists and hauls in, {back} eases and lowers\n{handbrake}: brake, then the anchor\n{lights}: lights\n\
           {horn}: horn\n{radio}, {last-radio}: radio\n{camera}: camera\n{car-look-behind}: look behind\n{enter}: leave the wheel\n\
           {car-keys}: this list again",
};
/// So many times it comes by itself, and for so long.
const CARDS: u8 = 3;
const CARD: f32 = 10.0;
pub const HINT: &str = "{hide-tip}: hide";

const FIRST: f32 = 3.0;
const SHOWN: f32 = 9.0;
/// What comes and goes as one walks by has its hint at least so long, and a hint that went sooner than the other was not read.
const READ: f32 = 5.0;
const GLIMPSE: f32 = 3.0;
const GAP: f32 = 12.0;
/// Play time on foot before the weapon, phone and map tips, and time in a car before the map tip.
const WEAPONS_AFTER: f32 = 45.0;
const PHONE_AFTER: f32 = 72.0;
const MAP_AFTER: f32 = 100.0;
const DRIVE_FOR: f32 = 12.0;
/// Hints of other systems that wait, and that are kept to be read again.
const WAITING: usize = 6;
const KEPT: usize = 40;

/// What goes on right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// A screen, a menu, a big notice or the hospital: nothing is shown and no time counts.
    pub quiet: bool,
    pub driving: bool,
    pub wanted: bool,
    pub by_car: bool,
    pub by_shop: bool,
    pub swims: bool,
    pub flies: bool,
    /// Somebody begins to notice the player, or stands there to be taken from behind.
    pub sneaks: bool,
    /// The game was saved.
    pub saved: bool,
    /// The phone rings.
    pub rings: bool,
    /// Several weapons are carried; something to throw is in the hand.
    pub armed: bool,
    pub throws: bool,
    /// Looks through the glass on a gun.
    pub scope: bool,
}

/// A hint another system sent.
#[derive(Clone, Debug, PartialEq)]
struct Sent {
    id: String,
    title: String,
    text: String,
}
impl Sent {
    fn tip(&self) -> Tip<'_> {
        Tip { id: &self.id, title: &self.title, text: &self.text }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Now {
    Own(usize),
    /// The last of those that were told.
    Told,
}

#[derive(Clone, Debug)]
pub struct Tips {
    seen: BTreeSet<&'static str>,
    waits: VecDeque<Sent>,
    /// Shown, oldest first.
    told: VecDeque<Sent>,
    now: Option<(Now, f32)>,
    wait: f32,
    walked: f32,
    drove: f32,
    /// The keys of the car: how often they came by themselves, whether the player sits at the wheel, and for how long they are shown.
    cards: u8,
    at_wheel: bool,
    card: f32,
}
impl Default for Tips {
    fn default() -> Tips {
        Tips {
            seen: BTreeSet::new(),
            waits: VecDeque::new(),
            told: VecDeque::new(),
            now: None,
            wait: FIRST,
            walked: 0.0,
            drove: 0.0,
            cards: 0,
            at_wheel: false,
            card: 0.0,
        }
    }
}

/// Whether what a hint is about is over, so many seconds after it came.
fn over(id: &str, m: &Moment, since: f32) -> bool {
    let walks = !m.driving && !m.swims && !m.flies;
    match id {
        "wanted" => !m.wanted,
        "water" => !m.swims,
        "flying" => !m.flies,
        "scope" => !m.scope,
        "throw" => !m.throws || !walks,
        "weapons" | "wheel" => !walks,
        "cars" => !walks || !m.by_car && since >= READ,
        "stealth" => !walks || !m.sneaks && since >= READ,
        "shops" => !m.by_shop && since >= READ,
        // The keys, the map, the phone and saving are there at all times.
        _ => false,
    }
}

impl Tips {
    /// Whether the keys of the car are shown now. They come by themselves the first times somebody sits down at the wheel, if `offers`.
    pub fn card(&mut self, dt: f32, at_wheel: bool, offers: bool, quiet: bool) -> bool {
        if at_wheel && !self.at_wheel && offers && self.cards < CARDS {
            (self.cards, self.card) = (self.cards + 1, CARD);
        }
        self.at_wheel = at_wheel;
        if !at_wheel {
            self.card = 0.0;
        }
        if quiet || self.card <= 0.0 {
            return false;
        }
        self.card -= dt;
        true
    }
    /// The player asks for them, or has seen enough.
    pub fn keys(&mut self) {
        self.card = if self.card > 0.0 { 0.0 } else { CARD };
    }

    pub fn step(&mut self, dt: f32, m: &Moment) -> Option<Tip<'_>> {
        if m.driving {
            self.done("cars");
        }
        if m.quiet {
            return None;
        }
        *(if m.driving { &mut self.drove } else { &mut self.walked }) += dt;
        if let Some((which, left)) = self.now {
            let left = left - dt;
            self.now = Some((which, left));
            let own = if let Now::Own(i) = which { Some(TIPS[i].id) } else { None };
            if let Some(id) = own.filter(|id| over(id, m, SHOWN - left)) {
                self.hide();
                if SHOWN - left < GLIMPSE {
                    self.seen.remove(id);
                }
            } else if left <= 0.0 {
                self.hide();
            }
        } else {
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.next(m);
            }
        }
        match self.now?.0 {
            Now::Own(i) => Some(TIPS[i]),
            Now::Told => self.told.back().map(Sent::tip),
        }
    }

    fn next(&mut self, m: &Moment) {
        // What was sent belongs to this very moment.
        if let Some(sent) = self.waits.pop_front() {
            self.keep(sent);
            self.now = Some((Now::Told, SHOWN));
        } else if let Some(i) = TIPS.iter().position(|t| !self.seen.contains(t.id) && self.fits(t.id, m) && !over(t.id, m, 0.0)) {
            self.seen.insert(TIPS[i].id);
            self.now = Some((Now::Own(i), SHOWN));
        }
    }

    fn fits(&self, id: &str, m: &Moment) -> bool {
        let calm = !m.wanted && !m.driving && !m.swims && !m.flies;
        match id {
            "wanted" => m.wanted,
            "controls" => true,
            "cars" => m.by_car && !m.driving && !m.swims,
            "water" => m.swims,
            "shops" => m.by_shop,
            "flying" => m.flies,
            "stealth" => m.sneaks && !m.driving && !m.swims,
            "saving" => m.saved,
            "wheel" => m.armed && calm,
            "scope" => m.scope,
            "throw" => m.throws && !m.driving && !m.swims,
            // The rest waits for a calm moment.
            "phone" => calm && (m.rings || self.walked >= PHONE_AFTER),
            "weapons" => calm && self.walked >= WEAPONS_AFTER,
            _ => !m.wanted && !m.flies && (self.walked >= MAP_AFTER || self.drove >= DRIVE_FOR),
        }
    }

    /// Another system's hint. With `show` off it is only kept to be read under Help.
    pub fn send(&mut self, id: &str, title: &str, text: &str, show: bool) {
        let known = |list: &VecDeque<Sent>| list.iter().any(|s| s.id == id);
        if id.is_empty() || text.is_empty() || known(&self.waits) || known(&self.told) || self.seen.contains(id) {
            return;
        }
        let sent = Sent { id: id.into(), title: title.into(), text: text.into() };
        if !show {
            self.keep(sent);
        } else if self.waits.len() < WAITING {
            self.waits.push_back(sent);
        }
    }

    fn keep(&mut self, sent: Sent) {
        self.told.push_back(sent);
        if self.told.len() > KEPT {
            self.told.pop_front();
        }
    }

    /// The player did what the tip teaches.
    pub fn done(&mut self, id: &str) {
        let Some(i) = TIPS.iter().position(|t| t.id == id) else { return };
        self.seen.insert(TIPS[i].id);
        if self.now.is_some_and(|n| n.0 == Now::Own(i)) {
            self.hide();
        }
    }

    pub fn hide(&mut self) {
        (self.now, self.wait, self.card) = (None, GAP, 0.0);
    }

    /// All that were shown or are known by doing, to be read again.
    pub fn learnt(&self) -> impl Iterator<Item = Tip<'_>> {
        TIPS.iter().copied().filter(|t| self.seen.contains(t.id)).chain(self.told.iter().map(Sent::tip))
    }

    /// Every hint comes once more.
    pub fn again(&mut self) {
        *self = Tips::default();
    }

    /// The HUD's own by name, those of others whole.
    pub fn to_json(&self) -> Value {
        let told = self.told.iter().map(|s| json!([s.id, s.title, s.text]));
        let cards = (self.cards > 0).then(|| json!(self.cards));
        self.seen.iter().map(|id| json!(id)).chain(told).chain(cards).collect()
    }
    pub fn from_json(value: &Value) -> Tips {
        let mut tips = Tips::default();
        for v in value.as_array().into_iter().flatten() {
            if let Some(n) = v.as_u64() {
                tips.cards = n.min(CARDS as u64) as u8;
            } else if let Some(t) = TIPS.iter().find(|t| v == t.id) {
                tips.seen.insert(t.id);
            } else if let [Some(id), Some(title), Some(text)] = [0, 1, 2].map(|i| v[i].as_str()) {
                tips.send(id, title, text, false);
            }
        }
        tips
    }
}
