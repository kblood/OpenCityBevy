//! The ranger's round: a camera on loan, twelve animals to find with it, and money for each new picture.

use crate::{
    creature::{Creature, Kind, flat, yaw_of},
    station::{RANGER, reads},
    wants::{Deed, Folk, Hero, News, Offer, Senses, Told, Who, between},
};
use glam::Vec3;

/// The ranger is there between these hours.
const HOURS: (f32, f32) = (6.0, 21.0);
const NEAR: f32 = 90.0;
const GONE: f32 = 120.0;
/// For the whole album, once.
pub const BONUS: i64 = 1500;
/// More than the shops and the like, less than missions; a picture less than somebody to talk to.
const TALK: u8 = 7;
const PICTURE: u8 = 6;
/// Still above a telephone that rings (4): whoever stands before the board wants to read it. The ranks below are the game's own.
const BOARD: u8 = 5;

pub struct Subject {
    pub kind: Kind,
    /// From so far away it still fills enough of the picture.
    pub near: f32,
    pub pay: i64,
    pub prompt: &'static str,
    pub done: &'static str,
    pub hint: &'static str,
}

macro_rules! subject {
    ($kind:ident, $near:expr, $pay:expr, $name:literal, $hint:literal) => {
        Subject {
            kind: Kind::$kind,
            near: $near,
            pay: $pay,
            prompt: concat!("E  PHOTOGRAPH THE ", $name),
            done: concat!("ON THE ROLL: ", $name),
            hint: $hint,
        }
    };
}

pub const SUBJECTS: [Subject; 12] = [
    subject!(Rabbit, 9.0, 40, "RABBIT", "Rabbits: mornings and evenings, in the fields behind the last houses."),
    subject!(Iguana, 7.0, 40, "IGUANA", "Iguanas warm themselves on garden walls and low on tree trunks. On a cold night they fall off."),
    subject!(Raccoon, 9.0, 40, "RACCOON", "Raccoons work the street bins after eight in the evening. Nobody has ever paid them."),
    subject!(Armadillo, 8.0, 60, "ARMADILLO", "Armadillos come out after six. Walk softly, or you get a picture of a ball."),
    subject!(Pony, 24.0, 60, "PONY", "The ponies graze far out in the fields. Walk, never run."),
    subject!(Snake, 7.0, 70, "SNAKE", "Snakes like the warm track into the wetland, by day. They were there before the track."),
    subject!(Deer, 22.0, 80, "DEER", "Deer stand in the fields all round the city. At noon they lie down, like sensible people."),
    subject!(Fox, 16.0, 100, "FOX", "Foxes hunt in the fields from dusk to dawn. Crouch in the high grass and wait."),
    subject!(Otter, 12.0, 110, "OTTER", "A family of otters has moved into the park lake. They believe it was built for them."),
    subject!(Boar, 20.0, 120, "BOAR", "Boar live towards the marsh. Keep away from the striped little ones: they have a mother."),
    subject!(Bear, 28.0, 200, "BEAR", "The bear calls at the bins of Camp Kingfisher in the evening. Long lens, short visit."),
    subject!(
        Panther,
        130.0,
        500,
        "PANTHER",
        "The panther? Far out, in the dusk. Nobody gets near. A speck will do, if the speck has a tail."
    ),
];
const ALL: u16 = (1 << SUBJECTS.len()) - 1;
const BEAR: u16 = 1 << 10;

/// What the player has of it: this is saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Album {
    /// The camera is theirs for as long as they like.
    pub lent: bool,
    /// Taken, but not yet shown to the ranger.
    pub roll: u16,
    pub paid: u16,
    pub full: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Round {
    pub album: Album,
    /// The ranger is wanted at the hut.
    pub there: bool,
    /// Whose turn it is among the hints.
    hint: usize,
}

impl Round {
    /// Without the wetland nobody can ask for the bear.
    fn missing(&self, marsh: bool) -> u16 {
        let all = if marsh { ALL } else { ALL & !BEAR };
        all & !self.album.paid
    }

    pub fn plan(&mut self, s: &Senses, stands: bool, fresh: bool, told: &mut Told) {
        let away = s.far(RANGER);
        let on = stands && between(s.hour, HOURS.0, HOURS.1);
        if !self.there && on && away < NEAR && (fresh || s.hidden(RANGER, 12.0, 60.0)) {
            self.there = true;
            told.add(News::Come { who: Who::Ranger, seed: 4417, at: RANGER, yaw: yaw_of(glam::Vec2::Y) });
        } else if self.there && (away > GONE || !on && s.hidden(RANGER, 14.0, 60.0)) {
            self.there = false;
            told.add(News::Go(Who::Ranger));
        }
    }

    /// The animal in the middle of the picture that is not on the roll yet.
    fn aim<'a>(&self, s: &Senses, hero: &Hero, animals: impl Iterator<Item = &'a Creature>) -> Option<usize> {
        if !self.album.lent {
            return None;
        }
        let have = self.album.roll | self.album.paid;
        let look = s.forward.normalize_or(Vec3::Z);
        let mut best: Option<(f32, usize)> = None;
        for a in animals {
            let Some(i) = SUBJECTS.iter().position(|j| j.kind == a.kind).filter(|i| have & 1 << i == 0) else { continue };
            let (middle, wide) = (a.middle(), a.kind.girth().0 * a.size);
            let to = middle - s.eye;
            let (along, long) = (to.dot(look), to.length());
            let off = (long * long - along * along).max(0.0).sqrt();
            let near = middle.distance(hero.at) < SUBJECTS[i].near;
            if !near || along <= 0.0 || off > wide + 0.11 * long || best.is_some_and(|b| b.0 < off / long.max(0.1)) {
                continue;
            }
            // Nothing in between.
            let open = s.solids.sweep(s.eye, to / long.max(1e-3), long, 0.0);
            if open > long - wide - 0.4 {
                best = Some((off / long.max(0.1), i));
            }
        }
        best.map(|b| b.1)
    }

    pub fn offer<'a>(
        &self,
        s: &Senses,
        hero: &Hero,
        folk: &Folk,
        board: bool,
        animals: impl Iterator<Item = &'a Creature>,
    ) -> Option<Offer> {
        if folk.beside(Who::Ranger, hero) {
            return Some(match self.album {
                Album { lent: false, .. } => (TALK, "E  BORROW THE RANGER'S CAMERA", Deed::Borrow),
                Album { roll: 1.., .. } => (TALK, "E  HAND IN THE PICTURES", Deed::HandIn),
                _ => (TALK, "E  ASK WHAT IS MISSING", Deed::Ask),
            });
        }
        if let Some(i) = self.aim(s, hero, animals) {
            return Some((PICTURE, SUBJECTS[i].prompt, Deed::Snap(i)));
        }
        (board && reads(hero)).then_some((BOARD, "E  READ THE RANGER'S BOARD", Deed::Board))
    }

    pub fn act(&mut self, deed: Deed, hero: &Hero, marsh: bool, told: &mut Told) {
        match deed {
            Deed::Board => {
                let open = self.missing(marsh).count_ones();
                let all = if marsh { 12 } else { 11 };
                let loan = if self.album.lent { "" } else { " Cameras on loan at the counter, 6 to 21." };
                told.reply(&format!("WILDLIFE ROUND: {} of {all} animals in the album. Look, do not feed.{loan}", all - open));
            }
            Deed::Borrow => {
                self.album.lent = true;
                told.sound("shutter", hero.at, 0.5, 1.1);
                told.reply("You have the ranger's camera. Bring an animal into the middle of the picture.");
                told.speak(Who::Ranger, "One roll, twelve animals. No flash, no snacks, and nobody hugs the bear.");
            }
            Deed::Ask => self.ask(marsh, told),
            Deed::HandIn => {
                let new = self.album.roll & !self.album.paid;
                let amount = (0..SUBJECTS.len()).filter(|i| new & 1 << i != 0).map(|i| SUBJECTS[i].pay).sum();
                self.album.paid |= new;
                self.album.roll = 0;
                told.add(News::Pay { amount, why: "Wildlife pictures" });
                if self.missing(marsh) == 0 && !self.album.full {
                    self.album.full = true;
                    told.add(News::Pay { amount: BONUS, why: "The whole album" });
                    told.speak(Who::Ranger, "That is all of them. Even the panther. I will need a bigger wall, and a chair.");
                } else {
                    self.ask(marsh, told);
                }
            }
            Deed::Snap(i) => {
                self.album.roll |= 1 << i;
                told.sound("shutter", hero.at + Vec3::Y * 1.5, 0.8, 1.0);
                let many = (self.album.roll | self.album.paid).count_ones();
                told.reply(&format!("{}. {many} so far; the ranger pays for them.", SUBJECTS[i].done));
            }
            _ => {}
        }
    }

    /// One hint after the other.
    fn ask(&mut self, marsh: bool, told: &mut Told) {
        let missing = self.missing(marsh) & !self.album.roll;
        let next = (1..=SUBJECTS.len()).map(|i| (self.hint + i) % SUBJECTS.len()).find(|i| missing & 1 << i != 0);
        if let Some(i) = next {
            self.hint = i;
            told.speak(Who::Ranger, SUBJECTS[i].hint);
        } else {
            told.speak(Who::Ranger, "Nothing is missing. Keep the camera, and go for a walk with it.");
        }
    }

    /// Another game: the ranger comes anew.
    pub fn load(&mut self, album: Album, told: &mut Told) {
        if self.there {
            told.add(News::Go(Who::Ranger));
        }
        *self = Round { album, ..Round::default() };
    }
    pub fn mark(&self, stands: bool) -> Option<Vec3> {
        stands.then_some(RANGER)
    }
    /// Whether the ranger looks up: somebody is near.
    pub fn greets(hero: Option<Hero>, at: Vec3) -> Option<f32> {
        let to = hero?.here() - flat(at);
        (to.length() < 6.0).then(|| yaw_of(to))
    }
}
