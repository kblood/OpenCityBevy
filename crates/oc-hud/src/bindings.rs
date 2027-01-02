//! Which key, mouse button or pad button does what: defaults, the player's own choices, clashes, and the rules for two buttons
//! pressed together. No engine here; the plugin says which controls are down.

use std::collections::BTreeMap;

/// Where an action works.
pub const FOOT: u8 = 1;
pub const CAR: u8 = 2;
pub const MENU: u8 = 4;
/// At the controls of an aircraft.
pub const AIR: u8 = 8;
/// On a bicycle or a horse: a pad works there as on foot, and the stick also gives the pace.
pub const RIDE: u8 = 16;
/// In the water without a boat.
pub const SWIM: u8 = 32;
/// The places outside the menus; exactly one of them holds at a time.
pub const WAYS: [(u8, &str); 5] =
    [(FOOT, "on foot"), (SWIM, "in the water"), (RIDE, "on a bicycle or horse"), (CAR, "in a car or boat"), (AIR, "in the air")];
const PLAY: u8 = FOOT | CAR | AIR | RIDE | SWIM;
const ALL: u8 = PLAY | MENU;
/// Where the player has both hands free for a weapon.
const HANDS: u8 = FOOT | RIDE | SWIM;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Keys,
    Pad,
}
pub const SIDES: [Side; 2] = [Side::Keys, Side::Pad];

/// Every control's name in the settings file, and how it is shown.
#[rustfmt::skip]
const CONTROLS: &[(&str, &str)] = &[
    ("A", "A"), ("B", "B"), ("C", "C"), ("D", "D"), ("E", "E"), ("F", "F"), ("G", "G"), ("H", "H"), ("I", "I"), ("J", "J"),
    ("K", "K"), ("L", "L"), ("M", "M"), ("N", "N"), ("O", "O"), ("P", "P"), ("Q", "Q"), ("R", "R"), ("S", "S"), ("T", "T"),
    ("U", "U"), ("V", "V"), ("W", "W"), ("X", "X"), ("Y", "Y"), ("Z", "Z"),
    ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6"), ("7", "7"), ("8", "8"), ("9", "9"),
    ("F1", "F1"), ("F2", "F2"), ("F3", "F3"), ("F4", "F4"), ("F5", "F5"), ("F6", "F6"), ("F7", "F7"), ("F8", "F8"),
    ("F9", "F9"), ("F10", "F10"), ("F11", "F11"), ("F12", "F12"),
    ("Shift", "Shift"), ("Ctrl", "Ctrl"), ("Alt", "Alt"), ("CapsLock", "Caps"), ("Space", "Space"), ("Enter", "Enter"),
    ("Escape", "Esc"), ("Backspace", "Bksp"), ("Tab", "Tab"), ("Comma", "Comma"), ("Period", "Period"), ("Slash", "/"),
    ("Backslash", "\\"), ("Semicolon", ";"), ("Quote", "'"), ("LeftBracket", "["), ("RightBracket", "]"), ("Minus", "-"),
    ("Equals", "="), ("Backquote", "`"), ("Up", "Up"), ("Down", "Down"), ("Left", "Left"), ("Right", "Right"),
    ("PageUp", "PgUp"), ("PageDown", "PgDn"), ("Home", "Home"), ("End", "End"), ("Insert", "Ins"), ("Delete", "Del"),
    ("Mouse.Left", "Left mouse"), ("Mouse.Right", "Right mouse"), ("Mouse.Middle", "Mid mouse"),
    ("Mouse.Forward", "Mouse fwd"), ("Mouse.Back", "Mouse back"), ("Wheel.Up", "Wheel up"), ("Wheel.Down", "Wheel down"),
    ("Pad.South", "A"), ("Pad.East", "B"), ("Pad.West", "X"), ("Pad.North", "Y"), ("Pad.LB", "LB"), ("Pad.RB", "RB"),
    ("Pad.LT", "LT"), ("Pad.RT", "RT"), ("Pad.L3", "L3"), ("Pad.R3", "R3"), ("Pad.Up", "Pad up"), ("Pad.Down", "Pad down"),
    ("Pad.Left", "Pad left"), ("Pad.Right", "Pad right"), ("Pad.Start", "Start"), ("Pad.Select", "Back"),
];

/// Whose pad it is. The names of the buttons come from it; the places of the buttons are the same on all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brand {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
}
impl Brand {
    /// By the maker's number that a pad tells over USB and Bluetooth.
    pub fn of(vendor: Option<u16>) -> Brand {
        match vendor {
            Some(0x054c) => Brand::PlayStation,
            Some(0x057e) => Brand::Nintendo,
            _ => Brand::Xbox,
        }
    }
    /// The button's own name where it differs from [`CONTROLS`].
    fn name(self, control: &str) -> Option<&'static str> {
        let k = match self {
            Brand::Xbox => return None,
            Brand::PlayStation => 0,
            Brand::Nintendo => 1,
        };
        BRANDS.iter().find(|b| b.0 == control).map(|b| [b.1, b.2][k])
    }
}
/// PlayStation, then Nintendo.
const BRANDS: [(&str, &str, &str); 10] = [
    ("Pad.South", "Cross", "B"),
    ("Pad.East", "Circle", "A"),
    ("Pad.West", "Square", "Y"),
    ("Pad.North", "Triangle", "X"),
    ("Pad.LB", "L1", "L"),
    ("Pad.RB", "R1", "R"),
    ("Pad.LT", "L2", "ZL"),
    ("Pad.RT", "R2", "ZR"),
    ("Pad.Start", "Options", "+"),
    ("Pad.Select", "Share", "-"),
];

/// Controls that may be held while another is pressed.
const MODIFIERS: [&str; 7] = ["Shift", "Ctrl", "Alt", "Pad.LB", "Pad.RB", "Pad.LT", "Pad.West"];

fn known(name: &str) -> Option<&'static (&'static str, &'static str)> {
    CONTROLS.iter().find(|c| c.0 == name)
}

/// One control, or a modifier held and then a control. Both empty: nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chord {
    pub control: &'static str,
    pub with: &'static str,
}
pub const NONE: Chord = Chord { control: "", with: "" };

const fn one(control: &'static str) -> Chord {
    Chord { control, with: "" }
}

impl Chord {
    pub fn is_none(&self) -> bool {
        self.control.is_empty()
    }

    /// Reads `F`, `Shift+F` or nothing at all.
    pub fn parse(text: &str) -> Result<Chord, String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(NONE);
        }
        let find = |name: &str| known(name.trim()).map(|c| c.0).ok_or(format!("no control is called '{}'", name.trim()));
        match text.rsplit_once('+') {
            None => Ok(one(find(text)?)),
            Some((with, control)) => {
                let chord = Chord { control: find(control)?, with: find(with)? };
                Ok(if chord.control == chord.with { one(chord.control) } else { chord })
            }
        }
    }

    pub fn label(&self) -> String {
        self.label_on(Brand::Xbox)
    }

    pub fn label_on(&self, brand: Brand) -> String {
        let shown = |name: &str| brand.name(name).or(known(name).map(|c| c.1)).unwrap_or("");
        if self.with.is_empty() { shown(self.control).into() } else { format!("{}+{}", shown(self.with), shown(self.control)) }
    }
}
impl std::fmt::Display for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.with.is_empty() { f.write_str(self.control) } else { write!(f, "{}+{}", self.with, self.control) }
    }
}

/// One thing the player does.
#[derive(Clone, Copy, Debug)]
pub struct Doing {
    pub id: &'static str,
    pub name: &'static str,
    pub place: u8,
    keys: Chord,
    /// A second key that always works.
    keys_too: Chord,
    pad: Chord,
    /// The player cannot change it: movement keys on the stick, and everything inside menus.
    keys_fixed: bool,
    pad_fixed: bool,
}
impl Doing {
    pub fn first(&self, side: Side) -> Chord {
        if side == Side::Keys { self.keys } else { self.pad }
    }
    pub fn fixed(&self, side: Side) -> bool {
        if side == Side::Keys { self.keys_fixed } else { self.pad_fixed }
    }
    fn too(&self, side: Side) -> Chord {
        if side == Side::Keys { self.keys_too } else { NONE }
    }
}

const fn act(id: &'static str, name: &'static str, place: u8, keys: &'static str, too: &'static str, pad: &'static str) -> Doing {
    Doing { id, name, place, keys: one(keys), keys_too: one(too), pad: one(pad), keys_fixed: false, pad_fixed: false }
}
/// Held X and a press of the left thumb: for what a player does now and then.
const fn with_x(doing: Doing, control: &'static str) -> Doing {
    Doing { pad: Chord { control, with: "Pad.West" }, ..doing }
}
const fn stick(id: &'static str, name: &'static str, keys: &'static str, too: &'static str) -> Doing {
    Doing { pad_fixed: true, ..act(id, name, PLAY, keys, too, "") }
}
const fn pedal(id: &'static str, name: &'static str, pad: &'static str) -> Doing {
    Doing { keys_fixed: true, ..act(id, name, CAR, "", "", pad) }
}
const fn menu(id: &'static str, name: &'static str, keys: &'static str, too: &'static str, pad: &'static str) -> Doing {
    Doing { keys_fixed: true, pad_fixed: true, ..act(id, name, MENU, keys, too, pad) }
}

pub const DOINGS: [Doing; 86] = [
    stick("forward", "Forward", "W", "Up"),
    stick("back", "Backward", "S", "Down"),
    stick("left", "Left", "A", "Left"),
    stick("right", "Right", "D", "Right"),
    act("run", "Run", FOOT | SWIM, "Shift", "", "Pad.LB"),
    act("jump", "Jump, climb, rise", FOOT | SWIM, "Space", "", "Pad.South"),
    act("crouch", "Crouch", FOOT, "C", "", "Pad.L3"),
    // The thumb that steers cannot hold its stick down as well.
    act("dive", "Dive", SWIM, "C", "", "Pad.RB"),
    act("cover", "Take cover", FOOT, "Q", "", "Pad.Down"),
    act("enter", "Get in or out", PLAY, "F", "", "Pad.North"),
    act("interact", "Use, talk", HANDS | CAR, "E", "", "Pad.East"),
    with_x(act("eat", "Eat, use from the pocket", FOOT, "G", "", ""), "Pad.L3"),
    act("aim", "Aim", HANDS, "Mouse.Right", "", "Pad.LT"),
    act("fire", "Fire, hit", HANDS, "Mouse.Left", "", "Pad.RT"),
    act("reload", "Reload", HANDS | CAR, "R", "", "Pad.West"),
    act("melee", "Punch, swing", FOOT | SWIM, "V", "", "Pad.R3"),
    act("block", "Block", FOOT, "B", "", "Pad.RB"),
    act("next-weapon", "Next weapon", HANDS, "Wheel.Down", "", "Pad.Right"),
    act("last-weapon", "Last weapon", HANDS, "Wheel.Up", "", "Pad.Left"),
    act("wheel", "The ring: what you can do now", FOOT | SWIM, "Tab", "", ""),
    // In the order of the wheel's fields. A pad has the wheel.
    act("weapon-1", "Bare hands", PLAY, "1", "", ""),
    act("weapon-2", "Melee weapon", PLAY, "2", "", ""),
    act("weapon-3", "Handgun", PLAY, "3", "", ""),
    act("weapon-4", "Automatic", PLAY, "4", "", ""),
    act("weapon-5", "Shotgun", PLAY, "5", "", ""),
    act("weapon-6", "Rifle", PLAY, "6", "", ""),
    act("weapon-7", "Heavy weapon", PLAY, "7", "", ""),
    act("weapon-8", "Thrown weapon", PLAY, "8", "", ""),
    act("weapon-9", "The weapon before", PLAY, "9", "", ""),
    with_x(act("gun-lamp", "Lamp on the gun", FOOT | SWIM, "L", "", ""), "Pad.Left"),
    // In a vehicle the same key opens its ring: what it has, and the keys for each. It comes first of the vehicle's rows.
    act("ring", "The ring: what you can do in this vehicle", CAR | RIDE | AIR, "Tab", "", ""),
    pedal("gas", "Throttle", "Pad.RT"),
    pedal("brake", "Brake, reverse", "Pad.LT"),
    act("handbrake", "Handbrake, hop", CAR | RIDE, "Space", "", "Pad.South"),
    // The thumb that lets go of nothing: X and A lie side by side.
    with_x(act("boost", "Boost, once fitted", CAR, "Shift", "", ""), "Pad.South"),
    act("sprint", "Bicycle: sprint", RIDE, "Shift", "", "Pad.LB"),
    act("horn", "Horn", CAR | RIDE, "H", "", "Pad.L3"),
    act("lights", "Headlights", CAR | RIDE, "L", "", "Pad.Down"),
    with_x(act("signal-left", "Indicate left", CAR, "Q", "", ""), "Pad.Left"),
    with_x(act("signal-right", "Indicate right", CAR, "C", "", ""), "Pad.Right"),
    with_x(act("hazards", "Hazard lights", CAR, "V", "", ""), "Pad.Down"),
    act("radio", "Next station", CAR | AIR, "Period", "", "Pad.Right"),
    with_x(act("last-radio", "Last station", CAR | AIR, "Comma", "", ""), "Pad.L3"),
    act("car-aim", "Aim from car", CAR, "Mouse.Right", "", "Pad.LB"),
    act("car-fire", "Fire from car", CAR, "Mouse.Left", "", "Pad.RB"),
    act("car-weapon", "Next weapon in car", CAR | AIR, "Wheel.Down", "", "Pad.Left"),
    act("car-last-weapon", "Last weapon in car", CAR | AIR, "Wheel.Up", "", ""),
    with_x(act("look-behind", "Look behind", HANDS, "X", "", ""), "Pad.Down"),
    act("car-look-behind", "Look behind in car", CAR | AIR, "X", "", "Pad.R3"),
    with_x(act("camera", "Camera, shoulder", PLAY, "Z", "", ""), "Pad.Up"),
    act("fly-up", "Fly: up, throttle", AIR, "Space", "", "Pad.RT"),
    act("fly-down", "Fly: down, brake", AIR, "Shift", "", "Pad.LT"),
    act("fly-left", "Fly: turn left", AIR, "Q", "", "Pad.LB"),
    act("fly-right", "Fly: turn right", AIR, "E", "", "Pad.RB"),
    act("air-aim", "Aim in the air", AIR, "Mouse.Right", "", "Pad.West"),
    act("air-fire", "Fire in the air", AIR, "Mouse.Left", "", "Pad.South"),
    // E turns the craft there.
    act("air-interact", "Use in the air", AIR, "R", "", "Pad.East"),
    act("phone", "Phone", PLAY, "T", "", "Pad.Up"),
    with_x(act("replay", "See it again", HANDS | CAR, "J", "", ""), "Pad.Select"),
    act("map", "Map", ALL, "M", "", "Pad.Select"),
    Doing { pad_fixed: true, ..act("pause", "Pause", ALL, "P", "Escape", "Pad.Start") },
    with_x(act("next-hour", "Noon, dusk, night", PLAY, "N", "", ""), "Pad.R3"),
    with_x(act("unstick", "Back to the street", HANDS | CAR, "U", "", ""), "Pad.Start"),
    // X aims up there, and Start must go on to pause, so it has a button of its own, to be held (`latch::Long`).
    act("air-unstick", "Down to the street", AIR, "U", "", "Pad.Down"),
    act("save", "Quick save", PLAY, "F5", "", ""),
    act("load", "Quick load", PLAY, "F9", "", ""),
    act("full-screen", "Full screen", ALL, "F11", "", ""),
    with_x(act("hide-tip", "Hide a tip", PLAY, "Backspace", "", ""), "Pad.East"),
    with_x(act("car-keys", "Show the car's keys", CAR, "K", "", ""), "Pad.North"),
    menu("up", "Up", "Up", "W", "Pad.Up"),
    menu("down", "Down", "Down", "S", "Pad.Down"),
    menu("less", "Left", "Left", "A", "Pad.Left"),
    menu("more", "Right", "Right", "D", "Pad.Right"),
    menu("accept", "Choose", "Enter", "Space", "Pad.South"),
    menu("cancel", "Back", "Escape", "Backspace", "Pad.East"),
    menu("zoom-in", "Zoom in", "E", "PageUp", "Pad.RT"),
    menu("zoom-out", "Zoom out", "Q", "PageDown", "Pad.LT"),
    menu("wheel-up", "Zoom in", "Wheel.Up", "", ""),
    menu("wheel-down", "Zoom out", "Wheel.Down", "", ""),
    menu("click", "Click", "Mouse.Left", "", ""),
    menu("clear", "Clear", "Delete", "", "Pad.West"),
    menu("legend", "List of marks", "Tab", "", "Pad.North"),
    menu("page-up", "A page up", "PageUp", "", "Pad.LB"),
    menu("page-down", "A page down", "PageDown", "", "Pad.RB"),
    menu("mark-before", "Nearer mark", "Comma", "", "Pad.LB"),
    menu("mark-after", "Further mark", "Period", "", "Pad.RB"),
];

/// Where something works, in words: `On foot, in the water.` Empty for what works everywhere.
pub fn works_in(d: &Doing) -> String {
    if d.place & PLAY == PLAY {
        return String::new();
    }
    let words: Vec<&str> = WAYS.iter().filter(|w| d.place & w.0 != 0).map(|w| w.1).collect();
    let text = words.join(", ");
    let first = text.chars().next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(text.chars().skip(1)).chain(['.']).collect()
}

pub fn doing(id: &str) -> Option<&'static Doing> {
    DOINGS.iter().find(|d| d.id == id)
}

/// The controls of one side this frame.
#[derive(Clone, Debug, Default)]
pub struct Controls {
    pub down: Vec<&'static str>,
    /// Went down, and went up, this very frame.
    pub just: Vec<&'static str>,
    pub up: Vec<&'static str>,
}
impl Controls {
    pub fn clear(&mut self) {
        self.down.clear();
        self.just.clear();
        self.up.clear();
    }
}

/// What the player does this frame, by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Did {
    pub down: Vec<&'static str>,
    pub just: Vec<&'static str>,
}
impl Did {
    pub fn is(&self, id: &str) -> bool {
        self.down.contains(&id)
    }
    pub fn now(&self, id: &str) -> bool {
        self.just.contains(&id)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Bindings {
    /// Only what differs from the defaults: keys, then pad.
    own: [BTreeMap<&'static str, Chord>; 2],
    /// Modifiers that took part in a chord since they went down; letting go of one does nothing more.
    used: Vec<&'static str>,
    /// Buttons a chord also uses, per side: when they went down, and whether they were already said.
    waiting: [BTreeMap<&'static str, (f32, bool)>; 2],
    /// Whose pad was used last. Not kept.
    pub brand: Brand,
}

/// The same deed under another name where something else is steered: whoever writes `{crouch}` means diving in the water.
const KIN: [&[&str]; 9] = [
    &["interact", "air-interact"],
    &["aim", "car-aim", "air-aim"],
    &["fire", "car-fire", "air-fire"],
    &["crouch", "dive"],
    &["run", "sprint"],
    &["next-weapon", "car-weapon"],
    &["last-weapon", "car-last-weapon"],
    &["look-behind", "car-look-behind"],
    &["unstick", "air-unstick"],
];
/// These had fixed keys once, which gave way to whatever the player put on them. They still do.
const GIVE_WAY: [&str; 3] = ["next-hour", "unstick", "air-unstick"];

/// What `id` is called in `place`.
fn kin(id: &str, side: Side, place: u8) -> &str {
    let here = |id: &str| doing(id).is_some_and(|d| d.place & place != 0);
    match id {
        // In a car the stick only steers.
        "forward" if side == Side::Pad && place == CAR => "gas",
        "back" if side == Side::Pad && place == CAR => "brake",
        _ if here(id) => id,
        _ => KIN.iter().find(|k| k.contains(&id)).and_then(|k| k.iter().find(|o| here(o))).copied().unwrap_or(id),
    }
}

/// Words other systems write for a key they mean.
const WORDS: [(&str, &str); 3] = [("CROUCH: ", "crouch"), ("RUN: ", "run"), ("JUMP: ", "jump")];
/// What stands before a key in a hint.
const BEFORE: [&str; 4] = ["HOLD ", "Hold ", "PRESS ", "Press "];
const WIDE: &str = "     ";

impl Bindings {
    pub fn get(&self, id: &str, side: Side) -> Chord {
        self.own[side as usize].get(id).copied().or_else(|| doing(id).map(|d| d.first(side))).unwrap_or(NONE)
    }

    /// Refuses unknown ids and fixed sides.
    pub fn set(&mut self, id: &str, side: Side, chord: Chord) -> bool {
        let Some(d) = doing(id).filter(|d| !d.fixed(side)) else { return false };
        if chord == d.first(side) {
            self.own[side as usize].remove(d.id);
        } else {
            self.own[side as usize].insert(d.id, chord);
        }
        true
    }

    pub fn reset(&mut self) {
        self.own = Default::default();
    }

    pub fn changed(&self) -> bool {
        self.own.iter().any(|m| !m.is_empty())
    }

    /// The name of the keys for a hint, such as `F` or `Shift+F`.
    pub fn label(&self, id: &str, side: Side) -> String {
        self.get(id, side).label_on(self.brand)
    }

    /// Any name for what `id` is on, for a text: the four keys to move with, or the stick.
    fn called(&self, id: &str, side: Side, place: u8) -> String {
        let id = kin(id, side, place);
        let four = || ["forward", "left", "back", "right"].map(|id| self.label(id, Side::Keys));
        let fixed = match (id, side) {
            ("move", Side::Keys) if four().iter().all(|k| k.chars().count() == 1) => return four().concat(),
            ("move", Side::Keys) => return four().join(", "),
            ("look", Side::Keys) => "Mouse",
            ("move", Side::Pad) => "Left stick",
            ("look", Side::Pad) => "Right stick",
            ("forward", Side::Pad) => "Stick up",
            ("back", Side::Pad) => "Stick down",
            ("left", Side::Pad) => "Stick left",
            ("right", Side::Pad) => "Stick right",
            // Without a button of its own it opens while the one for the next weapon is held.
            ("wheel", Side::Pad) if self.get(id, side) == NONE => return self.label(kin("next-weapon", side, place), side),
            _ => return self.label(id, side),
        };
        fixed.into()
    }

    /// Puts key names into a text: `{enter}` becomes `F`, or `Y` for a player with a pad. `{move}` and `{look}` name what one walks
    /// and looks with.
    pub fn say(&self, text: &str, side: Side) -> String {
        self.say_in(text, side, ALL)
    }

    /// The same for a text about what the player does right now, in `place`: gas is the trigger there and not the stick.
    pub fn say_in(&self, text: &str, side: Side, place: u8) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            out += before;
            match after.split_once('}') {
                Some((id, tail)) => {
                    let mut label = self.called(id, side, place);
                    if label.is_empty() {
                        let other = if side == Side::Keys { Side::Pad } else { Side::Keys };
                        label = self.called(id, other, place);
                    }
                    out += &label;
                    rest = tail;
                }
                None => {
                    out.push('{');
                    rest = after;
                }
            }
        }
        out + rest
    }

    /// Other systems write their hints with the first keys, such as `F  GET IN`, `HOLD F  JACK THE CAR` or `F  TAKE OVER · E  RIDE
    /// ALONG`. This puts the player's own keys there.
    pub fn rekey(&self, text: &str, side: Side, place: u8) -> String {
        // Some write a second key behind a wide gap: `PRESS E FAST TO BREAK FREE  30 %     R  GIVE UP`.
        let parts = |half: &str| half.split(" · ").map(|part| self.rekey_part(part, side, place)).collect::<Vec<_>>().join(" · ");
        text.split(WIDE).map(parts).collect::<Vec<_>>().join(WIDE)
    }

    fn rekey_part(&self, text: &str, side: Side, place: u8) -> String {
        // One system may write `{enter}` and another E in the same line.
        if text.contains('{') {
            return self.say_in(text, side, place);
        }
        let name = |id: &str| self.say_in(&format!("{{{id}}}"), side, place);
        if let Some((tail, id)) = WORDS.iter().find_map(|(word, id)| Some((text.strip_prefix(word)?, id))) {
            return format!("{}  {tail}", name(id).to_uppercase());
        }
        let (before, rest) = BEFORE.iter().find_map(|h| Some((*h, text.strip_prefix(h)?))).unwrap_or(("", text));
        let own = |gap: &str, moves: bool| {
            let (key, tail) = rest.split_once(gap).filter(|(key, _)| !key.is_empty())?;
            let here = |d: &&Doing| d.place & place & PLAY != 0 && (moves || !d.pad_fixed);
            // Whoever writes E means using something, also where another key does that.
            let uses = doing("air-interact").filter(|_| place == AIR && key == "E");
            let d = uses.or_else(|| DOINGS.iter().filter(here).find(|d| d.keys.label().eq_ignore_ascii_case(key)))?;
            // `SPACE  CLIMB OUT` is written in capitals throughout.
            let shouts = key.len() > 1 && !key.contains(char::is_lowercase);
            let new = if shouts { name(d.id).to_uppercase() } else { name(d.id) };
            Some(format!("{before}{new}{gap}{tail}"))
        };
        // `PRESS E FAST` has no gap after the key.
        own("  ", true).or_else(|| if before.is_empty() { None } else { own(" ", false) }).unwrap_or_else(|| text.into())
    }

    /// What a key or mouse button does in `place`, and the pad's way to do the same: its buttons, or none for what lies on the stick.
    /// For scripts that play with a pad.
    pub fn on_pad(&self, control: &str, place: u8) -> Option<(&'static str, Chord)> {
        let on = |d: &Doing| [self.get(d.id, Side::Keys), d.keys_too].iter().any(|c| c.control == control && c.with.is_empty());
        // Escape pauses, but in a menu it goes back.
        let d = DOINGS.iter().filter(|d| d.place & place != 0 && on(d)).max_by_key(|d| d.place == MENU)?;
        let id = kin(d.id, Side::Pad, place);
        let chord = self.get(id, Side::Pad);
        // Held, the button for the next weapon opens the wheel.
        if id == "wheel" && chord.is_none() {
            return Some((id, self.get(kin("next-weapon", Side::Pad, place), Side::Pad)));
        }
        Some((id, chord))
    }

    /// Controls among `held` that would aim or shoot in the place `to`, and did something else in `from`: whoever gets out of a car
    /// with the throttle still pulled does not mean to fire.
    pub fn surprises(&self, held: &[&'static str], from: u8, to: u8) -> Vec<&'static str> {
        let on = |ids: &[&str], place: u8, control: &str| {
            let mut there = ids.iter().filter(|id| doing(id).is_some_and(|d| d.place & place != 0));
            there.any(|id| SIDES.iter().any(|side| self.get(id, *side).control == control))
        };
        let arms = || KIN.iter().filter(|k| ["aim", "fire"].contains(&k[0]));
        held.iter().filter(|c| arms().any(|ids| on(ids, to, c) && !on(ids, from, c))).copied().collect()
    }

    /// Other actions on the same control in a place both work. Two that are both fixed are meant that way.
    pub fn clashes(&self, id: &str, side: Side) -> Vec<&'static str> {
        let Some(a) = doing(id) else { return Vec::new() };
        let chords = |d: &Doing| [(self.get(d.id, side), d.fixed(side)), (d.too(side), true)];
        DOINGS
            .iter()
            .filter(|b| b.id != a.id && b.place & a.place != 0)
            .filter(|b| {
                chords(a).iter().any(|(x, x_fixed)| !x.is_none() && chords(b).iter().any(|(y, y_fixed)| x == y && !(*x_fixed && *y_fixed)))
            })
            .map(|b| b.name)
            .collect()
    }

    /// What is done in `place` with these controls, at `now` seconds on the real clock. A plain press gives way to a chord on the same
    /// control whose modifier is held. A control that a chord also uses is said once it is let go, or after [`SHARED_WAIT`], unless a
    /// chord used it first.
    pub fn read(&mut self, place: u8, sides: [&Controls; 2], did: &mut Did, now: f32) {
        did.down.clear();
        did.just.clear();
        for side in SIDES {
            let c = sides[side as usize];
            let here = || DOINGS.iter().filter(move |d| d.place & place != 0);
            let own = &self.own[side as usize];
            let get = |d: &Doing| own.get(d.id).copied().unwrap_or(d.first(side));
            let chords: Vec<Chord> = here().map(get).filter(|x| !x.with.is_empty()).collect();
            for x in &chords {
                if c.down.contains(&x.with) && c.down.contains(&x.control) && !self.used.contains(&x.with) {
                    self.used.push(x.with);
                }
            }
            let shared: Vec<&'static str> = chords.iter().map(|o| o.with).collect();
            let waiting = &mut self.waiting[side as usize];
            for &m in &shared {
                if c.down.contains(&m) {
                    waiting.entry(m).or_insert((now, false));
                }
            }
            // Said now: let go before any chord came, or held for the wait without one. Once.
            let mut ready: Vec<&'static str> = Vec::new();
            for &m in &shared {
                if let Some((since, said)) = waiting.get_mut(m) {
                    let over = now - *since >= SHARED_WAIT - 1e-4;
                    if (c.up.contains(&m) || over) && !*said && !self.used.contains(&m) {
                        *said = true;
                        ready.push(m);
                    }
                }
            }
            for d in here() {
                for x in [get(d), d.too(side)] {
                    if x.is_none() {
                        continue;
                    }
                    let (down, just) = if !x.with.is_empty() {
                        let held = c.down.contains(&x.with);
                        (held && c.down.contains(&x.control), held && c.just.contains(&x.control))
                    } else if shared.contains(&x.control) {
                        let tapped = ready.contains(&x.control);
                        // Held things, such as aiming, start on the press and still work while the modifier is down.
                        (tapped || c.down.contains(&x.control) && !self.used.contains(&x.control), tapped)
                    } else if chords.iter().any(|o| o.control == x.control && c.down.contains(&o.with)) {
                        (false, false)
                    } else {
                        (c.down.contains(&x.control), c.just.contains(&x.control))
                    };
                    if (down || just) && !did.down.contains(&d.id) {
                        did.down.push(d.id);
                    }
                    if just && !did.just.contains(&d.id) {
                        did.just.push(d.id);
                    }
                }
            }
            self.used.retain(|m| !c.up.contains(m));
            waiting.retain(|m, _| !c.up.contains(m));
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        let map = |side: Side| -> serde_json::Map<String, serde_json::Value> {
            self.own[side as usize].iter().map(|(id, c)| (id.to_string(), c.to_string().into())).collect()
        };
        serde_json::json!({ "keys": map(Side::Keys), "pad": map(Side::Pad) })
    }

    /// Never fails: what cannot be read stays at its default and is named in the list.
    pub fn from_json(value: &serde_json::Value) -> (Bindings, Vec<String>) {
        let (mut out, mut problems) = (Bindings::default(), Vec::new());
        for (side, name) in [(Side::Keys, "keys"), (Side::Pad, "pad")] {
            for (id, chord) in value[name].as_object().into_iter().flatten() {
                match chord.as_str().ok_or("not a text".to_owned()).and_then(Chord::parse) {
                    Ok(chord) if belongs(chord, side) => {
                        if !out.set(id, side, chord) {
                            problems.push(format!("{name}: '{id}' cannot be changed"));
                        }
                    }
                    Ok(chord) => problems.push(format!("{name}: '{chord}' is on the other side")),
                    Err(e) => problems.push(format!("{name}: {id}: {e}")),
                }
            }
        }
        for id in GIVE_WAY {
            if !out.own[0].contains_key(id) && !out.clashes(id, Side::Keys).is_empty() {
                out.set(id, Side::Keys, NONE);
            }
        }
        (out, problems)
    }
}

/// How long a press of a button that a chord also uses waits for the chord, in seconds: a chord is never said as a plain press
/// as well. A hold is said at once, as `down`; only the `just` of a plain press waits, and it is said at the release or after this.
pub const SHARED_WAIT: f32 = 0.1;

/// Pad buttons on the pad side only, everything else on the keys side.
fn belongs(chord: Chord, side: Side) -> bool {
    [chord.control, chord.with].iter().all(|c| c.is_empty() || c.starts_with("Pad.") == (side == Side::Pad))
}

/// Waits for the player to press what an action should be on.
#[derive(Clone, Debug, PartialEq)]
pub struct Capture {
    pub id: &'static str,
    pub side: Side,
    held: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caught {
    Waiting,
    Cancelled,
    Chord(Chord),
}

impl Capture {
    pub fn new(id: &'static str, side: Side) -> Capture {
        Capture { id, side, held: None }
    }

    pub fn step(&mut self, sides: [&Controls; 2]) -> Caught {
        // Escape stops it for a pad player too.
        if sides[0].just.contains(&"Escape") || sides[1].just.contains(&"Pad.Start") {
            return Caught::Cancelled;
        }
        let c = sides[self.side as usize];
        // Of two that go down in the very same moment the one to hold comes first.
        let holds = |x: &&&str| MODIFIERS.contains(x);
        for &control in c.just.iter().filter(holds).chain(c.just.iter().filter(|x| !holds(x))) {
            match self.held {
                None if MODIFIERS.contains(&control) => self.held = Some(control),
                Some(with) if with == control => {}
                with => return Caught::Chord(Chord { control, with: with.unwrap_or("") }),
            }
        }
        match self.held {
            Some(control) if c.up.contains(&control) => Caught::Chord(one(control)),
            _ => Caught::Waiting,
        }
    }
}
