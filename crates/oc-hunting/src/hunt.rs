//! All of the hunt together: what is offered, what a key does, what a shot means, and what the game has to be told.

use crate::{
    bag::{Bag, Handle, Lies, Tag, title},
    kinds::{CROP_BOAR, GAME, OLD_STAG, place},
    law::{FINE, Law, OVER, Verdict},
    lodge::{self, COUNTER, HUNTER, Hide, Places, YARD},
    model::Batch,
    tasks::{self, First, Job, Tasks, Thief},
    trail::{self, Trail},
    wants::{News, See, Told, Who},
    way::{ahead, between, flat, lift, turn, yaw_of},
};
use glam::{Vec2, Vec3};

/// The hunter's hours.
pub const HOURS: (f32, f32) = (5.0, 21.0);
/// Weapons one hunts with; with others half of the meat is lost.
pub const PROPER: [&str; 3] = ["crossbow", "marksman", "rifle"];
/// What can be lent: the id, dollars a day, and the price of a new one.
pub const LOANS: [(&str, i64, i64); 2] = [("crossbow", 20, 340), ("marksman", 60, 1_150)];

/// How strongly each thing is offered: whoever stands before two of them gets the later one. Beside a vehicle all but the tracks
/// go before the hint of its door, which is another key.
const TRACKS: u8 = 10;
const DEAD: u8 = 11;
const CLIMB: u8 = 13;
const TALK: u8 = 14;
const DRAGS: u8 = 15;
const COLLAR: u8 = 16;
const BY_A_CAR: u8 = 25;
/// So near to its side the door of a vehicle is offered.
const DOOR: f32 = 3.0;

/// Beyond this from the middle there are no more streets.
const CITY: f32 = 625.0;
/// Seconds a call works, and between two of them; more than so many in a minute and nobody believes it.
const CALLS: (f32, f64, usize) = (18.0, 3.0, 3);
const CALL_HEARD: f32 = 75.0;
/// Maize: heaps at once, seconds, and how far off it is smelt.
const HEAPS: (usize, f32, f32) = (2, 300.0, 95.0);
/// The way a smell goes in light air, by the wind, and at most.
const DRIFTS: (f32, f32, f32) = (18.0, 5.0, 70.0);
/// What the police hear of is everything that was done in so many seconds; and after so many nobody phones about it any more.
const ONE_ACT: f64 = 2.1;
const FORGOTTEN: f64 = 60.0;
/// Two frames farther apart than this are no walk.
const LEAP: f32 = 60.0;

const DEER: &[&str] = &["deer"];
const BOAR: &[&str] = &["boar"];
const EATERS: &[&str] = &["deer", "boar", "rabbit"];

/// What the key does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Talk,
    Board,
    Collar,
    Up(Hide),
    Down(Hide),
    Read,
    Game(Handle),
}

/// What is owned or lent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kit {
    pub call: bool,
    pub feed: u32,
    /// Paid until then, in days, in the order of [`LOANS`].
    pub lent: [Option<f64>; 2],
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Records {
    /// The heaviest of each kind in kilos.
    pub best: [f32; GAME.len()],
    pub sold: u32,
    /// One bit for each plaque on the wall.
    pub trophies: u8,
}

/// What of all this is saved.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kept {
    pub law: Law,
    pub kit: Kit,
    pub records: Records,
    pub tasks: Tasks,
}

#[derive(Clone, Copy, Debug)]
pub struct Bait {
    pub kinds: &'static [&'static str],
    pub at: Vec3,
    pub reach: f32,
    left: f32,
    pub heap: bool,
}

/// How the player is to a nose and an eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    pub scent: Vec2,
    pub shown: f32,
}

#[derive(Default)]
pub struct Hunting {
    pub places: Places,
    pub law: Law,
    pub kit: Kit,
    pub records: Records,
    pub tasks: Tasks,
    pub bag: Bag,
    pub trail: Trail,
    pub baits: Vec<Bait>,
    calls: Vec<f64>,
    /// When something was shot at that is not covered by the licence, and nobody has told the police yet: one too many of its kind,
    /// or `None` for something protected.
    offences: Vec<(f64, Option<Tag>)>,
    /// Those too many that were fined, and the day. Nobody pays twice for the same animal.
    fined: Vec<(Tag, u32)>,
    /// The hunter is there, and how long there has been no sign of them all the same.
    hunter: bool,
    gone: f32,
    /// Not today: something happened to them.
    shut: Option<u32>,
    /// The player has just come here by no ordinary way: people may stand there at once.
    fresh: f32,
    was: Option<Vec3>,
    /// Seconds that something lent was not among the weapons.
    missing: [f32; 2],
    /// Told once in a game: where a licence is to be had, and how to bring big game home.
    hints: [bool; 2],
}

fn outside(p: Vec2) -> bool {
    p.abs().max_element() > CITY
}

impl Hunting {
    pub fn new(places: Places) -> Hunting {
        Hunting { places, fresh: 3.0, ..Hunting::default() }
    }
    pub fn keep(&self) -> Kept {
        Kept { law: self.law, kit: self.kit, records: self.records, tasks: self.tasks }
    }
    /// Another game is loaded: nothing that lies about belongs to it.
    pub fn load(&mut self, kept: Kept, told: &mut Told) {
        self.bag.clear(told);
        self.tasks.send_off(told);
        (self.law, self.kit, self.records, self.tasks) = (kept.law, kept.kit, kept.records, kept.tasks);
        (self.trail, self.baits, self.fresh, self.missing) = (Trail::default(), Vec::new(), 3.0, [0.0; 2]);
        self.offences.clear();
        self.fined.clear();
    }

    pub fn licensed(&self, s: &See) -> bool {
        self.law.licensed(s.now())
    }

    /// What may be shot now.
    pub fn season(&self, s: &See) -> Vec<&'static str> {
        if !self.licensed(s) {
            return Vec::new();
        }
        let wanted = self.special(s);
        let open = |k: &usize| self.law.left(*k) > 0 || wanted.iter().any(|w| w.0 == GAME[*k].name);
        (0..GAME.len()).filter(open).map(|k| GAME[k].name).collect()
    }

    /// Only whoever hunts smells of it: somebody with a camera has it as easy as ever.
    pub fn feel(&self, s: &See) -> Feel {
        let plain = Feel { scent: Vec2::ZERO, shown: 1.0 };
        let Some(h) = s.hero.filter(|h| h.on_foot && self.licensed(s) && outside(flat(h.at))) else { return plain };
        let hide = self.places.inside(h.at);
        let wind = s.wind.length();
        let far = if wind < 0.3 { 0.0 } else { (DRIFTS.0 + DRIFTS.1 * wind).min(DRIFTS.2) * (1.0 - 0.4 * s.rain) };
        // Up in a seat it goes over their heads.
        let far = if hide.is_some_and(|h| h.high) { far * 0.4 } else { far };
        Feel { scent: s.wind.normalize_or_zero() * far, shown: hide.map_or(1.0, |hide| hide.shows(h.low)) }
    }

    /// For the HUD, while somebody is out with a weapon for it: where the smell goes, and how easily they are noticed.
    pub fn sign(&self, s: &See) -> Option<(&'static str, f32)> {
        let h = s.hero.filter(|h| h.on_foot && !h.busy && outside(flat(h.at)))?;
        if !self.licensed(s) || !PROPER.contains(&s.held) {
            return None;
        }
        let feel = self.feel(s);
        let text = if feel.scent == Vec2::ZERO {
            "NO WIND"
        } else {
            match turn(h.yaw, yaw_of(feel.scent)) {
                a if a.abs() < 0.79 => "YOUR SMELL DRIFTS AHEAD",
                a if a.abs() > 2.36 => "YOUR SMELL DRIFTS BEHIND YOU",
                // To the left of a way is the way turned to a greater yaw.
                a if a > 0.0 => "YOUR SMELL DRIFTS LEFT",
                _ => "YOUR SMELL DRIFTS RIGHT",
            }
        };
        let speed = flat(h.velocity).length();
        let seen = feel.shown * if h.low { 0.45 } else { 1.0 } * (0.5 + 0.13 * speed);
        Some((text, seen.clamp(0.04, 1.0)))
    }

    pub fn special(&self, s: &See) -> Vec<(&'static str, u32, f32, Vec3)> {
        self.tasks.special(s, self.records.sold, self.licensed(s))
    }
    /// The last boar of the fields is not sold yet: another one would have the same number.
    pub fn boar_lies(&self) -> bool {
        self.bag.get(("boar", CROP_BOAR)).is_some()
    }

    /// Where the map has something of ours: the lodge, and what is to be done.
    pub fn marks(&self, s: &See) -> [(&'static str, Option<Vec3>); 2] {
        // What is carried or driven already is no place to go to.
        let lies = self.bag.all.iter().find(|c| c.lies == Lies::Ground && !c.over).map(|c| c.at);
        let job = if self.places.lodge { self.tasks.mark(&self.places, s, lies, self.licensed(s)) } else { None };
        [("hunting/lodge", self.places.lodge.then_some(COUNTER)), ("hunting/job", job)]
    }

    // ---- what happens -------------------------------------------------------------------------------------------------------

    /// The player hit an animal.
    pub fn hit(&mut self, kind: &str, id: u32, at: Vec3, s: &See, told: &mut Told) {
        let wanted = place(kind).is_some() && matches!(id, CROP_BOAR | OLD_STAG);
        // To end what was begun by the rules is no new mistake.
        let begun = self.bag.wounded(kind, id, s.seconds);
        let verdict = if begun { Verdict::Fair } else { self.law.judge(kind, wanted, s.now(), s.seconds) };
        let licensed = self.licensed(s);
        let extra = place(kind).filter(|k| licensed && !begun && !wanted && self.law.left(*k) == 0).map(|k| (GAME[k].name, id));
        if place(kind).is_none() || extra.is_some() {
            // Each shot may be the one that somebody sees.
            told.add(News::Crime(at));
            if licensed {
                self.offences.retain(|o| (0.0..FORGOTTEN).contains(&(s.seconds - o.0)));
                self.offences.push((s.seconds, extra));
            }
        }
        match verdict {
            Verdict::Fair => self.bag.hit(kind, id, PROPER.contains(&s.held), s.seconds),
            Verdict::Known => {}
            Verdict::Poached => {
                told.add(News::Crime(at));
                if !std::mem::replace(&mut self.hints[0], true) {
                    told.tell("Not without a licence. The hunters' lodge north of town sells one.");
                }
            }
            Verdict::OneTooMany => {
                told.tell(format!("That is enough {} for one day. If anybody reports it, you pay a fine.", plural(kind)));
            }
            Verdict::Protected { licensed } => {
                if licensed {
                    told.tell(format!("Protected: no {}. If anybody reports it, your licence is gone.", plural(kind)));
                }
            }
        }
    }

    /// The police know now what the player did when an act of theirs `began`.
    pub fn reported(&mut self, began: f64, s: &See, told: &mut Told) {
        // The police write it down a frame later than it was done.
        let known = self.offences.iter().filter(|o| (-0.2..ONE_ACT).contains(&(o.0 - began)));
        let known: Vec<_> = known.map(|o| o.1).collect();
        if known.contains(&None) {
            self.offences.retain(|o| o.1.is_some());
            self.law.lose(s.now());
            told.tell("You were reported for what you shot at. Your licence is gone for three days.");
            fine(FINE, "Shot at something protected", s, told);
        }
        self.fined.retain(|f| f.1 == s.day);
        for tag in known.into_iter().flatten() {
            if self.fined.iter().any(|f| f.0 == tag) {
                continue;
            }
            self.fined.push((tag, s.day));
            told.tell(format!("You were reported for one {} too many. That costs a fine.", tag.0));
            fine(OVER, "One too many", s, told);
        }
    }

    /// The player was cuffed, and is somewhere else by now. To be told before [`Hunting::advance`], which looks where they are.
    pub fn arrested(&mut self, told: &mut Told) {
        if self.bag.seized(self.was, told) > 0 {
            told.tell("The police keep the game you had with you.");
        }
    }

    /// One of them is dead.
    pub fn fell(&mut self, kind: &str, id: u32, long: f32, at: Vec3, s: &See, told: &mut Told) {
        let Some(k) = place(kind) else { return };
        let wanted = matches!(id, CROP_BOAR | OLD_STAG);
        let over = !wanted && self.law.left(k) == 0;
        let Some(c) = self.bag.fell(kind, id, long, at, over, s.seconds) else { return };
        let (shot, kilos, small) = (c.shot, c.kilos, c.game.small);
        told.tell(format!("{}, {}: {}.", title(kind), kilo(kilos), shot.says()));
        if !wanted {
            self.law.count(k);
        }
        if !small && !std::mem::replace(&mut self.hints[1], true) {
            told.tell("Hold {interact} and drag it to the back of a car with a boot.");
        }
        if !over && matches!(self.tasks.first, First::Wait | First::Weapon) {
            self.tasks.first = First::Bring;
        }
        match id {
            CROP_BOAR if self.tasks.on == Some(Job::Boar) => {
                (self.tasks.on, self.tasks.done[Job::Boar as usize]) = (None, Some(s.now()));
                self.records.trophies |= 1 << 5;
                told.pay(tasks::BOAR_PAYS, "The farmer's thanks");
            }
            OLD_STAG if !self.tasks.stag => {
                self.tasks.stag = true;
                self.records.trophies |= 1 << 4;
                told.pay(tasks::STAG_PAYS, "Prize for the old stag");
                told.speak(Who::Hunter, "So it was real. I owe my brother forty dollars.");
            }
            _ => {}
        }
    }

    /// Everything the hunter can see is weighed and paid.
    pub fn sell(&mut self, s: &See, told: &mut Told) -> i64 {
        let all = self.bag.at(COUNTER, YARD, s.cars);
        let (mut sum, mut record) = (0, None);
        for c in &all {
            self.bag.hand_in(c.tag(), told);
            if c.over {
                continue;
            }
            sum += c.worth();
            self.records.sold += 1;
            let k = place(c.game.name).unwrap_or(0);
            // The first one of a kind is no record yet, but it gets its plaque.
            if c.kilos > self.records.best[k] {
                if self.records.best[k] > 0.0 {
                    record = Some((c.game.name, c.kilos));
                }
                self.records.best[k] = c.kilos;
            }
            self.records.trophies |= 1 << k;
        }
        if sum > 0 {
            told.pay(sum, "Game sold");
            told.sound("till", COUNTER + Vec3::Y, 0.7);
        }
        let last = all.last().map(|c| (c.shot, c.torn));
        if let Some((kind, kilos)) = record {
            told.speak(Who::Hunter, format!("{}! That goes on the board: your best {kind}.", title(&kilo(kilos))));
        } else if all.iter().any(|c| c.over) {
            told.speak(Who::Hunter, "I can count, you know. The one too many goes to the soup kitchen.");
        } else if let Some((shot, torn)) = last {
            use crate::bag::Shot::*;
            told.speak(
                Who::Hunter,
                match (torn, shot) {
                    (true, _) => "What did you do, throw a kitchen at it? Half price.",
                    (_, Clean) => "One clean shot. It never knew. That is how it is done.",
                    (_, Second) => "It ran a bit, did it? Aim behind the shoulder, and wait.",
                    (_, Many) => "Next time leave some of it for me.",
                },
            );
        }
        if sum > 0 && self.tasks.first == First::Bring {
            self.tasks.first = First::Done;
            told.pay(tasks::FIRST_PAYS, "First hunt");
            told.tell("First hunt done. Bigger work waits at the counter.");
        }
        sum
    }

    // ---- what the player can do ---------------------------------------------------------------------------------------------

    /// What the prompt offers: how strongly, the words, and what the key does.
    pub fn offer(&self, s: &See) -> Option<(u8, String, Deed)> {
        let (rank, text, deed) = self.finds(s)?;
        let at = flat(s.hero?.at);
        let car = s.cars.iter().any(|c| flat(c.at).distance(at) < c.half.x.max(c.half.z) + DOOR);
        Some((if car && rank != TRACKS { BY_A_CAR } else { rank }, text, deed))
    }
    fn finds(&self, s: &See) -> Option<(u8, String, Deed)> {
        let h = s.hero.filter(|h| h.on_foot && !h.busy)?;
        let handle = self.bag.offers(&h, s.cars);
        if self.bag.dragged().is_some() {
            return handle.map(|(what, text)| (DRAGS, text, Deed::Game(what)));
        }
        if self.tasks.collar(s) {
            return Some((COLLAR, "E  STOP THE POACHER".into(), Deed::Collar));
        }
        if s.folk[Who::Hunter as usize].is_some() && flat(h.at - COUNTER).length() < 1.9 && h.at.z > HUNTER.z {
            return Some((TALK, "E  OLD MARTEN'S COUNTER".into(), Deed::Talk));
        }
        if self.places.reads(h.at, h.yaw) {
            return Some((CLIMB, "E  THE BOARD OF RECORDS".into(), Deed::Board));
        }
        for hide in self.places.hides.iter().filter(|h| h.high) {
            if hide.holds(h.at) {
                return Some((CLIMB, "E  CLIMB DOWN".into(), Deed::Down(*hide)));
            }
            if flat(h.at - hide.foot()).length() < 1.1 && h.at.y < 1.0 {
                return Some((CLIMB, "E  CLIMB UP".into(), Deed::Up(*hide)));
            }
        }
        if let Some((what, text)) = handle {
            return Some((DEAD, text, Deed::Game(what)));
        }
        let reads = self.licensed(s) && self.trail.here(h.at).is_some();
        reads.then(|| (TRACKS, "E  READ THE TRACKS".into(), Deed::Read))
    }

    /// Does it. True when the counter opens.
    pub fn act(&mut self, deed: Deed, s: &See, told: &mut Told) -> bool {
        match deed {
            Deed::Talk if s.stars > 0 => told.speak(Who::Hunter, "Lose the police first. They scare the customers."),
            Deed::Talk => {
                self.greet(s, told);
                return true;
            }
            Deed::Board => told.reply(self.board()),
            Deed::Collar => self.tasks.catch(s.now(), told),
            Deed::Up(hide) => {
                told.add(News::Place { at: hide.top() + Vec3::Y * 0.02, yaw: hide.yaw });
                told.sound("step_wood", hide.at + Vec3::Y, 0.5);
            }
            Deed::Down(hide) => {
                told.add(News::Place { at: hide.foot(), yaw: hide.yaw });
                told.sound("step_wood", hide.at + Vec3::Y, 0.5);
            }
            Deed::Read => {
                if let Some(text) = s.hero.and_then(|h| self.trail.read(h.at)) {
                    told.reply(text);
                }
            }
            Deed::Game(what) => self.bag.handle(what, told),
        }
        false
    }

    /// The key is not held any more.
    pub fn let_go(&mut self, s: &See, told: &mut Told) {
        let offer = s.hero.and_then(|h| Some((h, self.bag.offers(&h, s.cars)?.0)));
        match offer {
            Some((h, what @ (Handle::Load(_) | Handle::LetGo))) => {
                if what == Handle::LetGo && self.bag.no_room(&h, s.cars) {
                    told.reply("No room in there.");
                }
                self.bag.handle(what, told);
            }
            _ => self.bag.handle(Handle::LetGo, told),
        }
    }

    fn greet(&self, s: &See, told: &mut Told) {
        let text = match self.tasks.first {
            First::Unasked if self.law.banned(s.now()) => "Your name is on a list. Come back when it is not.",
            First::Unasked => "First the licence, then something to shoot with, then patience. I sell two of the three.",
            First::Weapon => "Borrow the crossbow. It is quiet, and it forgives nothing.",
            First::Wait => "The high seat is north of here. Go slowly for the last bit.",
            First::Bring => "Something in your car for me?",
            First::Done => match s.hour {
                h if between(h, 5.0, 8.5) => "Good hour. They are on their feet.",
                h if between(h, 17.0, 21.0) => "Now they come out. Mind the wind.",
                _ => "They sleep now. So would I, if you let me.",
            },
        };
        told.speak(Who::Hunter, text);
    }

    /// The records in one line.
    pub fn board(&self) -> String {
        let of = |k: usize| match self.records.best[k] {
            0.0 => format!("{} -", GAME[k].name),
            kilos => format!("{} {}", GAME[k].name, kilo(kilos)),
        };
        format!("Your best: {}.", (0..GAME.len()).map(of).collect::<Vec<_>>().join(", "))
    }

    /// The key for calls: with a hunting weapon in hand, a call; crouched, maize on the ground.
    pub fn lure(&mut self, s: &See, told: &mut Told) {
        let Some(h) = s.hero.filter(|h| h.on_foot && !h.busy && outside(flat(h.at))) else { return };
        if !PROPER.contains(&s.held) || !self.licensed(s) {
            return;
        }
        if h.low {
            if self.kit.feed > 0 {
                self.kit.feed -= 1;
                if self.baits.iter().filter(|b| b.heap).count() >= HEAPS.0
                    && let Some(old) = self.baits.iter().position(|b| b.heap)
                {
                    self.baits.remove(old);
                }
                let p = flat(h.at) + ahead(h.yaw) * 0.8;
                let at = lift(p, s.solids.ground(p, h.at.y + 0.5, 0.0));
                self.baits.push(Bait { kinds: EATERS, at, reach: HEAPS.2, left: HEAPS.1, heap: true });
                told.sound("maize", at, 0.7);
                told.reply(format!("Maize is out. Bags left: {}.", self.kit.feed));
            } else {
                told.reply("No maize left. The lodge sells it.");
            }
            return;
        }
        self.calls.retain(|t| (0.0..60.0).contains(&(s.seconds - t)));
        if !self.kit.call || self.calls.last().is_some_and(|t| s.seconds - t < CALLS.1) {
            return;
        }
        self.calls.push(s.seconds);
        // One answers those whose tracks one has read.
        let boar = self.trail.read.is_some_and(|r| r.0 == "boar");
        let (kinds, name) = if boar { (BOAR, "boar_call") } else { (DEER, "deer_call") };
        told.sound(name, h.at + Vec3::Y * 1.5, 0.9);
        self.baits.retain(|b| b.heap);
        if self.calls.len() > CALLS.2 {
            told.reply("Nobody out there believes that any more. Wait a minute.");
        } else {
            self.baits.push(Bait { kinds, at: h.at, reach: CALL_HEARD, left: CALLS.0, heap: false });
        }
    }

    // ---- time ---------------------------------------------------------------------------------------------------------------

    /// One frame, before anybody moves. Says how the poacher wants to walk.
    pub fn advance(&mut self, s: &See, told: &mut Told) -> Option<(Vec2, f32, Option<f32>)> {
        self.law.dawn(s.day);
        self.trail.advance(s.dt);
        self.baits.iter_mut().for_each(|b| b.left -= s.dt);
        self.baits.retain(|b| b.left > 0.0);
        self.fresh = (self.fresh - s.dt).max(0.0);
        let at = s.hero.map(|h| h.at);
        if let (Some(a), Some(b)) = (at, self.was)
            && a.distance(b) > LEAP
        {
            self.fresh = 1.5;
        }
        self.was = at.or(self.was);
        if !self.places.lodge {
            return None;
        }
        self.wait_there(s, told);
        self.loans(s, told);
        self.tasks.advise(&self.places, s, told);
        if self.tasks.first == First::Bring && self.bag.all.iter().all(|c| c.over) {
            // Lost with a car, or left lying: the next one will do as well.
            self.tasks.first = First::Wait;
            told.tell("Nothing left to bring to the lodge. Try again from the high seat.");
        }
        if self.tasks.first == First::Weapon && PROPER.iter().any(|w| s.has(w)) && !self.places.hides.is_empty() {
            self.tasks.first = First::Wait;
            told.tell("Go to the high seat on your map. Dawn and dusk are best.");
        }
        self.tasks.poach(&self.places, s, told)
    }

    /// The hunter comes and goes while nobody looks.
    fn wait_there(&mut self, s: &See, told: &mut Told) {
        let Some(h) = s.hero else { return };
        let far = flat(h.at - COUNTER).length();
        let open = between(s.hour, HOURS.0, HOURS.1) && self.shut != Some(s.day);
        let unseen = s.hidden(HUNTER) || self.fresh > 0.0;
        if !self.hunter {
            if open && far < 130.0 && unseen {
                (self.hunter, self.gone) = (true, 0.0);
                told.add(News::Come { who: Who::Hunter, seed: 4_711, at: HUNTER, yaw: 0.0 });
            }
        } else if s.folk[Who::Hunter as usize].is_none() {
            self.gone += s.dt;
            if self.gone > 2.0 {
                (self.hunter, self.shut) = (false, Some(s.day));
                told.add(News::Go(Who::Hunter));
            }
        } else {
            self.gone = 0.0;
            if far > 160.0 || !open && unseen {
                self.hunter = false;
                told.add(News::Go(Who::Hunter));
            }
        }
    }

    /// Whatever is lent costs something every day, and is asked for when nobody pays.
    fn loans(&mut self, s: &See, told: &mut Told) {
        for (i, (id, a_day, new)) in LOANS.into_iter().enumerate() {
            let Some(until) = self.kit.lent[i] else {
                self.missing[i] = 0.0;
                continue;
            };
            self.missing[i] = if s.arms.is_some() && !s.has(id) { self.missing[i] + s.dt } else { 0.0 };
            if self.missing[i] > 6.0 {
                self.kit.lent[i] = None;
                told.tell(format!("The lodge bills you for the {} you have lost.", crate::shop::name(i)));
                fine(new, "Lost loan", s, told);
            } else if s.now() >= until {
                if s.cash >= a_day {
                    self.kit.lent[i] = Some(if until + 1.0 > s.now() { until } else { s.now() } + 1.0);
                    told.pay(-a_day, "Lent by the lodge, one more day");
                } else {
                    self.kit.lent[i] = None;
                    told.add(News::TakeBack(id));
                    told.tell("Marten's cousin came by and took back what was lent. No hard feelings.");
                }
            }
        }
    }

    // ---- the picture --------------------------------------------------------------------------------------------------------

    /// Everything that stands and lies: it changes seldom.
    pub fn draw(&self, shapes: &(lodge::Shapes, trail::Shapes), eye: Vec3, out: &mut Batch) {
        shapes.0.draw(&self.places, self.records.trophies, eye, out);
        self.trail.draw(&shapes.1, eye, out);
        for b in self.heaps().filter(|b| b.at.distance_squared(eye) < 45.0 * 45.0) {
            shapes.1.maize(b.at, out);
        }
    }
    /// The seeds on the wind, for whoever has a use for them.
    pub fn draw_air(&self, shapes: &trail::Shapes, s: &See, out: &mut Batch) {
        if s.wind.length() > 0.3 && self.sign(s).is_some() {
            shapes.seeds(s.eye, s.wind, (s.seconds % 3600.0) as f32, out);
        }
    }
    /// Two numbers that differ mean that [`Hunting::draw`] draws something else.
    pub fn look(&self, eye: Vec3, seconds: f64) -> [i32; 5] {
        let mut look = [self.places.sight(eye) as i32, i32::from(self.records.trophies), 0, 0, 0];
        if self.trail.seen(eye) || self.heaps().any(|b| b.at.distance_squared(eye) < 50.0 * 50.0) {
            // Prints fade slowly, and are drawn a little farther than one goes in the meantime.
            let cell = (flat(eye) / 3.0).round().as_ivec2();
            look[2..].copy_from_slice(&[cell.x, cell.y, (seconds * 2.0) as i32]);
        }
        look
    }
    fn heaps(&self) -> impl Iterator<Item = &Bait> {
        self.baits.iter().filter(|b| b.heap)
    }

    pub fn thief(&self) -> Option<Thief> {
        self.tasks.thief
    }
}

/// Nobody is fined into debt, not even by two bills at once.
fn fine(amount: i64, why: &'static str, s: &See, told: &mut Told) {
    let paid: i64 = told.0.iter().map(|n| if let News::Pay { amount, .. } = n { *amount } else { 0 }).sum();
    let amount = amount.min((s.cash + paid).max(0));
    if amount > 0 {
        told.pay(-amount, why);
    }
}

pub fn kilo(kilos: f32) -> String {
    if kilos < 10.0 { format!("{kilos:.1} kilos") } else { format!("{kilos:.0} kilos") }
}

fn plural(kind: &str) -> String {
    match kind {
        "deer" | "boar" | "fox" => kind.into(),
        "pony" => "ponies".into(),
        _ => format!("{kind}s"),
    }
}
