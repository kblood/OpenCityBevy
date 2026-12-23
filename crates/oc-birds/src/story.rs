//! What there is to do with birds: Marten at the lake and the book, oats for the ducks, and a lost parrot that repeats what it
//! has heard.

use crate::{
    aviary::{Aviary, STEP},
    bird::{Bird, Pose},
    book::{Book, KeptBook, PAGES},
    frame::{Luck, ahead, flat, left, lift, yaw_of},
    kinds::Kind,
    places::{Places, ring},
    wants::{Hero, News, Senses, Told},
};
use glam::Vec3;
use serde::{Deserialize, Serialize};

pub const WATCHER: &str = "Ada Marten";
pub const PARROT: &str = "Receipt";
/// Oats in a bag.
pub const HANDFULS: u8 = 6;
const PARROT_PAY: i64 = 200;
const ENVELOPE: i64 = 120;
/// Marten is there from and to.
const HOURS: (f32, f32) = (6.0, 21.5);

/// Three things it has heard, one at each lamp. The second one is worth something.
const SECRETS: [&str; 3] = [
    "\"Do not write it down! The bird is listening.\" It flies on to the next lamp.",
    "\"Under Marten's flowers. Nobody looks under flowers.\" It flies on.",
    "\"Fine. Marten. Lake. Go.\" It sits down on your shoulder.",
];
const REPEATS: [&str; 10] = [
    "\"It was like that when I got here, officer.\"",
    "\"Of course he knows about the boat. He sank it.\"",
    "\"Two sets of books. One for the bird.\"",
    "\"Your call is important to us. Your call is important to us.\"",
    "\"She waters plastic plants. Every Sunday.\"",
    "\"The mayor cannot swim. The mayor cannot swim.\"",
    "\"No refunds without a receipt. I AM Receipt.\"",
    "\"The secret of the soup is the other soup.\"",
    "\"He says he is at work. He is on that bench.\"",
    "\"Drop it! Good. Now pick it up. Who is a good burglar?\"",
];

/// Where it sits on somebody.
fn shoulder(at: Vec3, yaw: f32) -> Vec3 {
    at + lift(left(ahead(yaw)) * 0.19 - ahead(yaw) * 0.03, 1.47)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Parrot {
    /// On the lamp of this number.
    Lamp(u8),
    Shoulder,
    /// At the lake again, on the telescope.
    Home,
}

/// What the key does here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Talk,
    Arm,
    Flowers,
    Oats,
}
impl Offer {
    pub fn text(self) -> &'static str {
        match self {
            Offer::Talk => "E  TALK TO THE BIRDWATCHER",
            Offer::Arm => "E  HOLD OUT AN ARM FOR THE PARROT",
            Offer::Flowers => "E  LOOK UNDER THE FLOWERS",
            Offer::Oats => "E  THROW OATS TO THE DUCKS",
        }
    }
}

/// What a save keeps of all this.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    book: KeptBook,
    has_book: bool,
    oats: u8,
    /// 0 to 2 the lamps, 3 at home; on a shoulder it is on the last lamp again.
    parrot: u8,
    asked: bool,
    knows: bool,
    envelope: bool,
}

#[derive(Clone, Debug)]
pub struct Birding {
    pub book: Book,
    pub has_book: bool,
    pub oats: u8,
    parrot: Parrot,
    /// Marten has asked for it.
    asked: bool,
    /// The player has heard about the flowers, and has had what was there.
    knows: bool,
    envelope: bool,
    /// The day on which Marten does not talk to the player.
    sulks: Option<u32>,
    /// Somebody without a book has been told where there is one.
    hinted: bool,
    /// Which empty page Marten speaks of next, and which line the parrot says next.
    next: usize,
    line: usize,
    quiet: f32,
    watched: f32,
    pub pet: Option<Bird>,
    luck: Luck,
}
impl Default for Birding {
    fn default() -> Birding {
        Birding {
            book: Book::default(),
            has_book: false,
            oats: 0,
            parrot: Parrot::Lamp(0),
            asked: false,
            knows: false,
            envelope: false,
            sulks: None,
            hinted: false,
            next: 0,
            line: 0,
            quiet: 3.0,
            watched: 0.0,
            pet: None,
            luck: Luck(0x7EC3_1997),
        }
    }
}

impl Birding {
    pub fn load(kept: Option<&serde_json::Value>) -> Birding {
        let k: Kept = kept.and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        Birding {
            book: Book::load(&k.book),
            has_book: k.has_book,
            oats: k.oats.min(HANDFULS),
            parrot: if k.parrot > 2 { Parrot::Home } else { Parrot::Lamp(k.parrot) },
            asked: k.asked,
            knows: k.knows,
            envelope: k.envelope,
            ..Birding::default()
        }
    }
    pub fn save(&self) -> serde_json::Value {
        let parrot = match self.parrot {
            Parrot::Lamp(i) => i,
            Parrot::Shoulder => 2,
            Parrot::Home => 3,
        };
        let (book, has_book, oats) = (self.book.kept(), self.has_book, self.oats);
        let kept = Kept { book, has_book, oats, parrot, asked: self.asked, knows: self.knows, envelope: self.envelope };
        serde_json::to_value(kept).unwrap_or_default()
    }

    /// Whether Marten is at the lake.
    pub fn at_work(hour: f32) -> bool {
        (HOURS.0..HOURS.1).contains(&hour)
    }
    /// Where the parrot is to be looked for, while somebody waits for it.
    pub fn wanted(&self, places: &Places) -> Option<Vec3> {
        match self.parrot {
            Parrot::Lamp(i) if self.asked => places.lost.get(usize::from(i)).map(|p| p.at),
            Parrot::Shoulder => places.watcher.map(|w| w.at),
            _ => None,
        }
    }

    fn home(&self, places: &Places) -> Option<Vec3> {
        match self.parrot {
            Parrot::Lamp(i) => places.lost.get(usize::from(i)).map(|p| p.at),
            Parrot::Home => places.telescope.map(|t| t.at + Vec3::Y * 1.42),
            Parrot::Shoulder => None,
        }
    }

    // ---- each step ------------------------------------------------------------------------------------------------------

    pub fn step(&mut self, s: &Senses, places: &Places, told: &mut Told) {
        self.quiet -= STEP;
        if self.parrot == Parrot::Shoulder {
            self.carried(s, places, told);
            return;
        }
        let Some(home) = self.home(places) else {
            self.pet = None;
            return;
        };
        // Nobody sees it on its perch from there; but one that is still on its way is not gone before their eyes.
        let on_its_way = self.pet.is_some_and(|p| p.air && s.far(p.at) < 115.0);
        if s.far(home) > 130.0 && !on_its_way {
            self.pet = None;
            return;
        }
        let luck = &mut self.luck;
        let pet = self.pet.get_or_insert_with(|| Bird { coat: 0, ground: Some(home.y), ..Bird::new(Kind::Parrot, home, 0.0, luck) });
        pet.keep();
        if pet.air || pet.at.distance_squared(home) > 0.1 {
            if !pet.air {
                pet.takes_off(s, home);
            }
            pet.wait -= STEP;
            if pet.fly(s, home, Kind::Parrot.facts().speed, STEP) {
                pet.ground = Some(home.y);
            }
            return;
        }
        pet.pose = if self.quiet > 6.5 {
            Pose::Call
        } else if Kind::Parrot.sleeps(s.hour) || s.wet() {
            Pose::Sleep
        } else {
            Pose::Stand
        };
        let Some(hero) = s.hero else { return };
        if hero.at.distance(home) < 14.0 {
            pet.face(yaw_of(flat(hero.at - home)), 4.0 * STEP);
            if !hero.busy {
                self.repeats(told);
            }
        }
    }

    /// Says the next thing it has heard, once in a while. It never sleeps when somebody listens.
    fn repeats(&mut self, told: &mut Told) {
        if self.quiet > 0.0 {
            return;
        }
        told.speak(PARROT, REPEATS[self.line % REPEATS.len()]);
        self.squawks(told, 0.7);
        self.line += 1;
        self.quiet = self.luck.between(8.0, 12.0);
    }
    fn squawks(&self, told: &mut Told, volume: f32) {
        if let Some(pet) = &self.pet {
            told.sound("squawk", pet.at, volume, 1.12);
        }
    }

    /// On the player's shoulder.
    fn carried(&mut self, s: &Senses, places: &Places, told: &mut Told) {
        let Some(hero) = s.hero else { return };
        if hero.swims {
            self.leaves("Receipt does not swim. It is back on its lamp", places, s, told);
            return;
        }
        let at = shoulder(hero.at, hero.yaw);
        let luck = &mut self.luck;
        let pet = self.pet.get_or_insert_with(|| Bird { coat: 0, ..Bird::new(Kind::Parrot, at, hero.yaw, luck) });
        pet.keep();
        // Inside a car nobody sees it, and it talks all the same.
        pet.hidden = !hero.on_foot;
        pet.ground = None;
        if pet.air && pet.at.distance(at) < 40.0 {
            if pet.fly(s, at, 9.0, STEP) || pet.at.distance(at) < 0.5 {
                pet.air = false;
            }
        } else {
            pet.air = false;
            (pet.at, pet.velocity, pet.pitch, pet.roll, pet.phase) = (at, Vec3::ZERO, 0.0, 0.0, 0.0);
            pet.face(hero.yaw, 9.0 * STEP);
            pet.pose = if self.quiet > 6.5 { Pose::Call } else { Pose::Stand };
        }
        if !hero.busy {
            self.repeats(told);
        }
    }

    /// The parrot as it is drawn: on a shoulder it is wherever the player is in this very frame. `player` is their place, their yaw
    /// and whether they are on foot; nothing when they are dead.
    pub fn drawn(&self, share: f32, player: Option<(Vec3, f32, bool)>) -> Option<Bird> {
        let pet = self.pet.as_ref()?;
        if self.parrot != Parrot::Shoulder || pet.air {
            return Some(pet.between(share));
        }
        let (at, yaw, _) = player.filter(|p| p.2)?;
        Some(Bird { at: shoulder(at, yaw), yaw, hidden: false, ..*pet })
    }

    /// Off the shoulder and back to the last lamp.
    fn leaves(&mut self, why: &str, places: &Places, s: &Senses, told: &mut Told) {
        self.parrot = Parrot::Lamp(2);
        if let (Some(pet), Some(lamp)) = (&mut self.pet, places.lost.get(2)) {
            pet.takes_off(s, lamp.at);
        }
        // Whoever has lost it once is to find it again.
        self.asked = true;
        told.tell(why, false);
        self.squawks(told, 1.0);
    }

    /// A shot or a blast near the player.
    pub fn bang(&mut self, at: Vec3, s: &Senses, places: &Places, told: &mut Told) {
        if self.parrot == Parrot::Shoulder && s.hero.is_some_and(|h| h.at.distance(at) < 45.0) {
            self.leaves("Receipt has heard enough shooting. It is back on its lamp", places, s, told);
        }
    }

    /// The player has shot a bird. Marten does not talk to them today, if near enough to see it.
    pub fn shot_a_bird(&mut self, at: Vec3, places: &Places, s: &Senses, told: &mut Told) {
        let there = places.watcher.is_some_and(|w| w.at.distance(at) < 75.0) && Birding::at_work(s.hour);
        if there && self.sulks != Some(s.day) {
            self.sulks = Some(s.day);
            told.speak(WATCHER, "That bird had plans today. We are not talking until tomorrow.");
        }
    }

    // ---- the book -------------------------------------------------------------------------------------------------------

    /// The player looks somewhere, a few times a second.
    pub fn watch(&mut self, s: &Senses, birds: impl Iterator<Item = (usize, Vec3)>, dt: f32, told: &mut Told) {
        self.watched += dt;
        if self.watched < 0.2 {
            return;
        }
        let passed = std::mem::take(&mut self.watched).min(0.5);
        let gaze = crate::book::Gaze { eye: s.eye, forward: s.forward };
        if self.has_book {
            if let Some(page) = self.book.watch(&gaze, s.solids, birds, passed) {
                self.filled(page, "", told);
            }
        } else if !self.hinted && self.book.watch(&gaze, s.solids, birds, passed).is_some() {
            // It goes into no book yet.
            (self.hinted, self.book) = (true, Book::default());
            told.tell("Somebody at the lake, west of the jetty, would write that bird down", false);
        }
    }

    fn filled(&self, page: usize, how: &str, told: &mut Told) {
        let count = self.book.seen.count();
        told.tell(format!("Bird book: {}{how}, {count} of {}", PAGES[page].id, PAGES.len()), false);
        if count == PAGES.len() {
            told.tell("The bird book is full. Marten at the lake will want to see that", false);
        }
    }

    pub fn picture(&mut self, eye: Vec3, forward: Vec3, fov: f32, s: &Senses, birds: impl Iterator<Item = (usize, Vec3)>, told: &mut Told) {
        if self.has_book {
            let gaze = crate::book::Gaze { eye, forward };
            for page in self.book.picture(&gaze, fov, s.solids, birds) {
                self.filled(page, ", with a picture", told);
            }
        }
    }

    // ---- the key --------------------------------------------------------------------------------------------------------

    /// What the key would do here. `watcher` is where Marten stands, if there and well.
    pub fn offer(&self, hero: &Hero, watcher: Option<Vec3>, places: &Places, aviary: &Aviary) -> Option<Offer> {
        if !hero.on_foot || hero.swims || hero.busy {
            return None;
        }
        let near = |at: Vec3, far: f32| flat(at).distance(flat(hero.at)) < far && (at.y - hero.at.y).abs() < 7.0;
        let tub = places.tubs.first().filter(|at| self.knows && !self.envelope && near(**at, 1.7));
        if let Some(at) = watcher.filter(|at| near(*at, 2.2)) {
            // The flowers are Marten's, and an arm's length away: what is nearer counts.
            let away = |at: Vec3| flat(at).distance(flat(hero.at));
            return Some(if tub.is_some_and(|tub| away(*tub) < away(at)) { Offer::Flowers } else { Offer::Talk });
        }
        let waits = self.pet.is_some_and(|p| !p.air && p.velocity == Vec3::ZERO);
        if matches!(self.parrot, Parrot::Lamp(_)) && waits && self.home(places).is_some_and(|at| near(at, 3.4)) {
            return Some(Offer::Arm);
        }
        if tub.is_some() {
            return Some(Offer::Flowers);
        }
        let bank = (1.0..1.4).contains(&ring(flat(hero.at)));
        (self.oats > 0 && bank && aviary.feeding(flat(hero.at)).is_some()).then_some(Offer::Oats)
    }

    pub fn takes(&mut self, offer: Offer, hero: &Hero, s: &Senses, places: &Places, aviary: &mut Aviary, told: &mut Told) {
        match offer {
            Offer::Talk => self.talk(s, told),
            Offer::Arm => self.arm(hero, s, places, told),
            Offer::Flowers => {
                self.envelope = true;
                told.tell("An envelope with $120, and a note: \"Nobody looks here\"", true);
                told.add(News::Pay { amount: ENVELOPE, why: "Under the flowers" });
            }
            Offer::Oats => {
                let Some(at) = aviary.feeding(flat(hero.at)) else { return };
                aviary.throw(at);
                self.oats -= 1;
                let water = lift(at, crate::places::POND);
                told.add(News::Splash { at: water, size: 0.25 });
                match self.oats {
                    0 => told.tell("That was the last of the oats. Marten has more", true),
                    left => told.tell(format!("Oats for {left} more"), true),
                }
            }
        }
    }

    fn arm(&mut self, hero: &Hero, s: &Senses, places: &Places, told: &mut Told) {
        let (Parrot::Lamp(i), Some(pet)) = (self.parrot, &mut self.pet) else { return };
        let i = usize::from(i).min(2);
        told.speak(PARROT, SECRETS[i]);
        self.knows |= i >= 1;
        self.quiet = 7.0;
        let to = match places.lost.get(i + 1) {
            Some(next) => {
                self.parrot = Parrot::Lamp(i as u8 + 1);
                next.at
            }
            None => {
                self.parrot = Parrot::Shoulder;
                told.tell("Bring Receipt to Marten at the lake. No shooting, no swimming", true);
                hero.at + Vec3::Y * 1.5
            }
        };
        // Somebody who has begun with it may find it on the map from now on.
        self.asked = true;
        pet.takes_off(s, to);
        self.squawks(told, 1.0);
    }

    /// One thing at a time, the most important one first.
    fn talk(&mut self, s: &Senses, told: &mut Told) {
        if self.sulks == Some(s.day) {
            told.speak(WATCHER, "I saw that. Come back tomorrow, and come ashamed.");
            return;
        }
        if !self.has_book {
            (self.has_book, self.oats) = (true, HANDFULS);
            told.speak(
                WATCHER,
                "Marten. Like the animal, not the bird. Take a book: look at a bird until you are sure of it, or take its picture.",
            );
            told.tell("You have a BIRD BOOK, on your phone, and OATS for the ducks", true);
            return;
        }
        if self.parrot == Parrot::Shoulder {
            self.parrot = Parrot::Home;
            told.speak(WATCHER, "Receipt! Whatever he told you about me: it was cheaper than that. Here, for your trouble.");
            told.add(News::Pay { amount: PARROT_PAY, why: "Brought the parrot back" });
            return;
        }
        let owed = self.book.settle();
        if owed > 0 {
            let line = match self.book.seen.count() {
                n if n == PAGES.len() => "All of them. I have nothing left to teach you. It is very quiet in here now.",
                10.. => "Now that is a proper list. Do not tell anybody where the owl sleeps.",
                _ => "Let me see. Yes. Yes. That one winked at you, I think.",
            };
            told.speak(WATCHER, line);
            told.add(News::Pay { amount: owed, why: "The bird book" });
            return;
        }
        if !self.asked && self.parrot != Parrot::Home {
            self.asked = true;
            told.speak(WATCHER, "My parrot is out. Green, called Receipt. He repeats what he hears, so half the town looks for him too.");
            told.tell("Receipt was last seen on a street lamp north of the lake. It is on your map", true);
            return;
        }
        if self.oats < HANDFULS / 2 {
            self.oats = HANDFULS;
            told.speak(WATCHER, "Oats, not bread. Bread is for people who hate ducks.");
            told.tell("You have OATS for the ducks", true);
            return;
        }
        match self.book.missing(self.next) {
            Some(page) => {
                self.next = page + 1;
                told.speak(WATCHER, format!("You have no {} yet. {}.", PAGES[page].id, PAGES[page].place));
            }
            None => told.speak(WATCHER, "I dreamt of a new one last night. It was a pigeon."),
        }
    }
}
