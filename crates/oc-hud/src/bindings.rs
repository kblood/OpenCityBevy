//! Which key, mouse button or pad button does what: defaults, the player's own choices, clashes, and the rules for two buttons
//! pressed together. No engine here; the plugin says which controls are down.

use std::collections::BTreeMap;

/// Where an action works.
pub const FOOT: u8 = 1;
pub const CAR: u8 = 2;
pub const MENU: u8 = 4;
const PLAY: u8 = FOOT | CAR;
const ALL: u8 = PLAY | MENU;
/// Between the parts of a hint.
const PARTS: &str = " · ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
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
    ("Escape", "Esc"), ("Backspace", "Bksp"), ("Tab", "Tab"), ("Comma", ","), ("Period", "."), ("Slash", "/"),
    ("Backslash", "\\"), ("Semicolon", ";"), ("Quote", "'"), ("LeftBracket", "["), ("RightBracket", "]"), ("Minus", "-"),
    ("Equals", "="), ("Backquote", "`"), ("Up", "Up"), ("Down", "Down"), ("Left", "Left"), ("Right", "Right"),
    ("PageUp", "PgUp"), ("PageDown", "PgDn"), ("Home", "Home"), ("End", "End"), ("Insert", "Ins"), ("Delete", "Del"),
    ("Mouse.Left", "Left mouse"), ("Mouse.Right", "Right mouse"), ("Mouse.Middle", "Mid mouse"),
    ("Mouse.Forward", "Mouse fwd"), ("Mouse.Back", "Mouse back"), ("Wheel.Up", "Wheel up"), ("Wheel.Down", "Wheel down"),
    ("Pad.South", "A"), ("Pad.East", "B"), ("Pad.West", "X"), ("Pad.North", "Y"), ("Pad.LB", "LB"), ("Pad.RB", "RB"),
    ("Pad.LT", "LT"), ("Pad.RT", "RT"), ("Pad.L3", "L3"), ("Pad.R3", "R3"), ("Pad.Up", "Pad up"), ("Pad.Down", "Pad down"),
    ("Pad.Left", "Pad left"), ("Pad.Right", "Pad right"), ("Pad.Start", "Start"), ("Pad.Select", "Back"),
];

/// Controls that may be held while another is pressed.
const MODIFIERS: [&str; 6] = ["Shift", "Ctrl", "Alt", "Pad.LB", "Pad.RB", "Pad.LT"];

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
        let shown = |name: &str| known(name).map_or("", |c| c.1);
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
const fn stick(id: &'static str, name: &'static str, keys: &'static str, too: &'static str) -> Doing {
    Doing { pad_fixed: true, ..act(id, name, PLAY, keys, too, "") }
}
const fn pedal(id: &'static str, name: &'static str, pad: &'static str) -> Doing {
    Doing { keys_fixed: true, ..act(id, name, CAR, "", "", pad) }
}
const fn menu(id: &'static str, name: &'static str, keys: &'static str, too: &'static str, pad: &'static str) -> Doing {
    Doing { keys_fixed: true, pad_fixed: true, ..act(id, name, MENU, keys, too, pad) }
}

pub const DOINGS: [Doing; 54] = [
    stick("forward", "Forward", "W", "Up"),
    stick("back", "Backward", "S", "Down"),
    stick("left", "Left", "A", "Left"),
    stick("right", "Right", "D", "Right"),
    act("run", "Run", FOOT, "Shift", "", "Pad.LB"),
    act("jump", "Jump", FOOT, "Space", "", "Pad.South"),
    act("crouch", "Crouch", FOOT, "C", "", "Pad.L3"),
    act("cover", "Take cover", FOOT, "Q", "", "Pad.Down"),
    act("enter", "Get in or out", PLAY, "F", "", "Pad.North"),
    act("interact", "Use, talk", PLAY, "E", "", "Pad.East"),
    act("aim", "Aim", FOOT, "Mouse.Right", "", "Pad.LT"),
    act("fire", "Fire, hit", FOOT, "Mouse.Left", "", "Pad.RT"),
    act("reload", "Reload", PLAY, "R", "", "Pad.West"),
    act("melee", "Punch, swing", FOOT, "V", "", "Pad.R3"),
    act("block", "Block", FOOT, "B", "", "Pad.RB"),
    act("next-weapon", "Next weapon", FOOT, "Wheel.Down", "", "Pad.Right"),
    act("last-weapon", "Last weapon", FOOT, "Wheel.Up", "", "Pad.Left"),
    act("wheel", "Weapon wheel", PLAY, "Tab", "", ""),
    pedal("gas", "Throttle", "Pad.RT"),
    pedal("brake", "Brake, reverse", "Pad.LT"),
    act("handbrake", "Handbrake", CAR, "Space", "", "Pad.South"),
    act("horn", "Horn", CAR, "H", "", "Pad.L3"),
    act("lights", "Headlights", CAR, "L", "", "Pad.Down"),
    act("signal-left", "Indicate left", CAR, "Q", "", ""),
    act("signal-right", "Indicate right", CAR, "C", "", ""),
    act("hazards", "Hazard lights", CAR, "V", "", ""),
    act("radio", "Next station", CAR, "Period", "", "Pad.Right"),
    act("last-radio", "Last station", CAR, "Comma", "", ""),
    act("car-aim", "Aim from car", CAR, "Mouse.Right", "", "Pad.LB"),
    act("car-fire", "Fire from car", CAR, "Mouse.Left", "", "Pad.RB"),
    act("car-weapon", "Next weapon in car", CAR, "Wheel.Down", "", "Pad.Left"),
    act("car-last-weapon", "Last weapon in car", CAR, "Wheel.Up", "", ""),
    act("look-behind", "Look behind", FOOT, "X", "", ""),
    act("car-look-behind", "Look behind in car", CAR, "X", "", "Pad.R3"),
    act("camera", "Camera, shoulder", PLAY, "Z", "", ""),
    act("phone", "Phone", PLAY, "T", "", "Pad.Up"),
    act("map", "Map", ALL, "M", "", "Pad.Select"),
    Doing { pad_fixed: true, ..act("pause", "Pause", ALL, "P", "Escape", "Pad.Start") },
    act("save", "Quick save", PLAY, "F5", "", ""),
    act("load", "Quick load", PLAY, "F9", "", ""),
    act("full-screen", "Full screen", ALL, "F11", "", ""),
    act("hide-tip", "Hide a tip", PLAY, "Backspace", "", ""),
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
];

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
}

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
        self.get(id, side).label()
    }

    /// Puts key names into a text: `{enter}` becomes `F`, or `Y` for a player with a pad.
    pub fn say(&self, text: &str, side: Side) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            out += before;
            match after.split_once('}') {
                Some((id, tail)) => {
                    let mut label = self.label(id, side);
                    if label.is_empty() {
                        label = self.label(id, if side == Side::Keys { Side::Pad } else { Side::Keys });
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

    /// Other systems write their hints with the first keys, such as `F  GET IN` or `HOLD F  JACK THE CAR`. This puts the
    /// player's own key there, in each part of a hint such as `E  RIDE ALONG · F  STEAL`.
    pub fn rekey(&self, text: &str, side: Side, place: u8) -> String {
        if text.contains('{') {
            return self.say(text, side);
        }
        if text.contains(PARTS) {
            return text.split(PARTS).map(|part| self.rekey(part, side, place)).collect::<Vec<_>>().join(PARTS);
        }
        let (hold, rest) = ["HOLD ", "Hold "].iter().find_map(|h| Some((*h, text.strip_prefix(h)?))).unwrap_or(("", text));
        let own = rest.split_once("  ").and_then(|(key, tail)| {
            let d = DOINGS.iter().find(|d| d.place & place & PLAY != 0 && !key.is_empty() && d.keys.label() == key)?;
            Some(format!("{hold}{}  {tail}", self.say(&format!("{{{}}}", d.id), side)))
        });
        own.unwrap_or_else(|| text.into())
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

    /// What is done in `place` with these controls. A plain press gives way to a chord on the same control whose modifier is
    /// held; a control that is also a modifier counts when it is let go, unless a chord used it.
    pub fn read(&mut self, place: u8, sides: [&Controls; 2], did: &mut Did) {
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
            for d in here() {
                for x in [get(d), d.too(side)] {
                    if x.is_none() {
                        continue;
                    }
                    let (down, just) = if !x.with.is_empty() {
                        let held = c.down.contains(&x.with);
                        (held && c.down.contains(&x.control), held && c.just.contains(&x.control))
                    } else if chords.iter().any(|o| o.with == x.control) {
                        let tapped = c.up.contains(&x.control) && !self.used.contains(&x.control);
                        // Held things, such as running, still work while the modifier is down.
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
        (out, problems)
    }
}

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
        for &control in &c.just {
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
