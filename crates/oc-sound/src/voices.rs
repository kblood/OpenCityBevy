//! What people say aloud: the recorded lines, whose voice is whose, which line goes with which words on the screen, and who may
//! speak when more want to than one can listen to.

use crate::synth::Chance;
use crate::wants::Speaks;
use glam::Vec3;
use oc_contract::Cue;
use serde::{Deserialize, Deserializer};
use std::{
    collections::{HashMap, VecDeque},
    sync::OnceLock,
};

// ---- the recordings -----------------------------------------------------------------------------------------------------

/// Not written as a reference in the structs below, so that serde does not try to borrow it.
type Text = &'static str;

fn kept<'de, D: Deserializer<'de>>(from: D) -> Result<Text, D::Error> {
    String::deserialize(from).map(|s| &*s.leak())
}

#[derive(Debug, Deserialize)]
pub struct Line {
    pub cue: Cue,
    #[serde(deserialize_with = "kept")]
    pub text: Text,
    /// Where it stands in its strip.
    pub from: usize,
    pub frames: usize,
    /// The hours of the day at which it makes sense, from and to; past midnight when the second is smaller.
    #[serde(default)]
    pub hours: Option<(f32, f32)>,
}
impl Line {
    fn fits(&self, hour: f32) -> bool {
        self.hours.is_none_or(|(from, to)| if from < to { (from..to).contains(&hour) } else { hour >= from || hour < to })
    }
}

/// One file with many lines, one after the other.
#[derive(Debug, Deserialize)]
pub struct Strip {
    /// In `assets/sound/`.
    #[serde(deserialize_with = "kept")]
    pub file: Text,
    pub lines: Vec<Line>,
}

#[derive(Debug, Deserialize)]
pub struct Voice {
    #[serde(deserialize_with = "kept")]
    pub id: Text,
    pub woman: bool,
    /// 0 young, 1 old.
    pub age: f32,
    /// -1 thin, 1 heavy.
    pub build: f32,
    /// Officers and soldiers; everybody else has another one.
    pub police: bool,
    /// The loud lines and the calm ones: who is only passed on the street needs but one of the two files.
    pub strips: [Strip; 2],
}

#[derive(Deserialize)]
struct Book {
    rate: u32,
    voices: Vec<Voice>,
}

fn book() -> &'static Book {
    static BOOK: OnceLock<Book> = OnceLock::new();
    // Written by tools/pack-voices.py.
    BOOK.get_or_init(|| serde_json::from_str(include_str!("../../../assets/sound/voices/lines.json")).expect("our own lines.json is valid"))
}

pub fn voices() -> &'static [Voice] {
    &book().voices
}

/// Samples a second of every strip.
pub fn rate() -> u32 {
    book().rate
}

// ---- whose voice --------------------------------------------------------------------------------------------------------

impl Speaks {
    /// For somebody whose figure nobody has described.
    pub fn guess(seed: u32) -> Speaks {
        let mut dice = Chance(seed as u64 ^ 0x5eed);
        Speaks { woman: dice.unit() < 0.5, old: dice.unit() < 0.15, build: dice.unit(), size: 0.95 + 0.1 * dice.unit() }
    }
}

/// The voice that fits a person, and how much higher or lower than recorded they speak. The same person has the same one for ever.
pub fn voice_of(looks: Speaks, seed: u32, police: bool) -> (&'static Voice, f32) {
    let mut dice = Chance(seed as u64);
    let heavy = looks.build > 0.7;
    let fits = |v: &&Voice| {
        let kind = if police {
            true
        } else if looks.old {
            v.age > 0.65
        } else if v.build > 0.4 {
            heavy
        } else {
            // Of women there is no heavy voice: any will do.
            v.age <= 0.65 && (!heavy || looks.woman)
        };
        v.police == police && v.woman == looks.woman && kind
    };
    let choice: Vec<_> = voices().iter().filter(fits).collect();
    let voice = choice[dice.roll() as usize % choice.len()];
    // There are only two police voices, so these are spread wider.
    let spread = if police { 0.09 } else { 0.07 };
    let body = (1.0 - looks.size) * 0.5 + (0.4 - looks.build) * 0.04;
    (voice, (1.0 + spread * (dice.unit() * 2.0 - 1.0) + body).clamp(0.88, 1.12))
}

// ---- from words on the screen to a voice --------------------------------------------------------------------------------

/// What the words of an officer or a soldier mean. Kept in their order: the first that is found counts.
const ORDERS: &[(&[&str], Cue)] = &[
    (&["get inside", "off the street", "out of this road", "turn round", "step back", "clear the street"], Cue::MoveAlong),
    (&["or we", "or i let", "last chance", "come out with", "come down!"], Cue::LastWarning),
    (&["drop ", "weapon down"], Cue::Drop),
    (&["behind your back"], Cue::Arrest),
    (&["hands"], Cue::Hands),
    (&["on the ground"], Cue::Ground),
    (&["stay where you are", "stop", "halt", "pull over", "land your aircraft"], Cue::Stop),
];

/// The same for everybody else.
const WORDS: &[(&[&str], Cue)] = &[
    (&["take it! just", "don't shoot", "hanging up"], Cue::Surrenders),
    (&["robbing me"], Cue::Help),
    (&["leave me alone"], Cue::LeaveMe),
    (&["not today!", "the wrong one", "the wrong pavement"], Cue::Defies),
    (&["your cash. now", "should have kept walking", "come here!"], Cue::Threat),
    (&["following me", "walking on my shadow", "do we know each other", "getting weird"], Cue::Followed),
    (&["the police want"], Cue::Wanted),
    (&["after what you just said", "talking any more", "i saw nothing"], Cue::Refuses),
    (&["say that again", "listen to that", "how rude", "who hurt you", "no need for that"], Cue::Insulted),
    (&["saved my skin", "thank", "that is kind", "very kind", "made my day", "how nice of you"], Cue::Thanks),
    (&["no idea", "couldn't say", "that's all i know", "nothing more"], Cue::NoIdea),
    (&["watch it!", "eyes open", "excuse you", "in a hurry", "i'm walking here"], Cue::Bumped),
    (&["did you see that"], Cue::Shocked),
    (&["are you blind", "who taught you to drive"], Cue::NearMiss),
    (&["pleasure doing business", "see you around", "goodbye", "good day."], Cue::Goodbye),
    (&["not worth it", "i'm gone", "i'm off", "crossing the street"], Cue::Leaves),
];

/// What somebody means who has these words on the screen; `None` when no recording says about the same, and the words stay words.
pub fn caption(police: bool, text: &str) -> Option<Cue> {
    // "[To a crook] Drop the weapon!"
    let text = text.rsplit(']').next().unwrap_or(text).to_lowercase();
    let table = if police { ORDERS } else { WORDS };
    table.iter().find(|(words, _)| words.iter().any(|w| text.contains(w))).map(|(_, cue)| *cue)
}

/// The same for those who guard a place. No recording has their words, but it is heard whether they ask or are sure.
pub fn guard(text: &str) -> Option<Cue> {
    caption(false, text).or(match text.chars().next_back() {
        Some('!') => Some(Cue::Threat),
        Some('?') => Some(Cue::Stare),
        _ => None,
    })
}

/// What else to say, in this order, when somebody has just said it, or their voice has no line for it.
fn instead(cue: Cue) -> &'static [Cue] {
    match cue {
        Cue::Stop => &[Cue::Hands, Cue::Ground, Cue::LastWarning],
        Cue::Drop => &[Cue::Hands, Cue::Ground, Cue::LastWarning],
        Cue::Hands => &[Cue::Ground, Cue::Stop, Cue::Arrest],
        Cue::Ground => &[Cue::Hands, Cue::Stop, Cue::Arrest],
        Cue::LastWarning => &[Cue::Hands, Cue::Ground, Cue::Stop],
        Cue::Arrest => &[Cue::Hands, Cue::Ground],
        Cue::Help => &[Cue::LeaveMe, Cue::Panic],
        Cue::LeaveMe => &[Cue::Help],
        _ => &[],
    }
}

// ---- who may speak ------------------------------------------------------------------------------------------------------

/// How much a line matters. Between two of a kind the nearer one does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// The street would not be the poorer without it.
    Small,
    /// Said to the player, or to somebody beside them.
    Talk,
    Shout,
    Fright,
    /// The player has to act on it.
    Order,
    /// The last word before force.
    Force,
}
impl Rank {
    pub fn of(cue: Cue) -> Rank {
        use Cue::*;
        match cue {
            Hello | ShopHello | Rain | Stare => Rank::Small,
            Yes | Thanks | NoIdea | Refuses | Goodbye | Leaves | Insulted | Followed | Wanted | CallsPolice => Rank::Talk,
            Bumped | NearMiss | Armed | Shocked | Threat | Defies | Surrenders | LeaveMe | MoveAlong => Rank::Shout,
            Help | Panic | Carjacked | Pain | OfficerDown => Rank::Fright,
            Stop | Hands | Ground | Drop | Arrest => Rank::Order,
            LastWarning => Rank::Force,
        }
    }

    /// Seconds a person is silent after a line, before one of this rank.
    fn pause(self) -> f64 {
        match self {
            Rank::Small => 20.0,
            Rank::Talk => 0.4,
            Rank::Shout => 4.0,
            Rank::Fright => 2.5,
            Rank::Order => 1.2,
            Rank::Force => 0.2,
        }
    }

    /// Seconds a line may wait for its file, or for others to finish; later it no longer fits what happens.
    pub fn patience(self) -> f64 {
        match self {
            Rank::Order | Rank::Force => 2.5,
            _ => 1.0,
        }
    }
}

/// Up to where a voice is at its full strength, and how far it carries.
pub fn reach(cue: Cue, loudspeaker: bool) -> (f32, f32) {
    match Rank::of(cue) {
        _ if loudspeaker => (15.0, 180.0),
        Rank::Small | Rank::Talk => (2.0, 22.0),
        Rank::Shout => (3.0, 50.0),
        Rank::Fright => (3.0, 60.0),
        Rank::Order | Rank::Force => (6.0, 90.0),
    }
}

/// Somebody has something to say.
#[derive(Clone, Copy, Debug)]
pub struct Wish {
    /// An entity's bits.
    pub who: u64,
    pub cue: Cue,
    pub rank: Rank,
    pub at: Vec3,
    pub loudspeaker: bool,
    pub voice: &'static Voice,
    pub pitch: f32,
    /// Soldiers borrow the voices of the police, but are not the police.
    pub soldier: bool,
    pub until: f64,
}

/// A line that is being said.
#[derive(Clone, Copy, Debug)]
pub struct Speech {
    pub wish: Wish,
    pub strip: &'static Strip,
    /// Which of the strip's.
    pub line: usize,
    pub since: f64,
    ends: f64,
}
impl Speech {
    pub fn text(&self) -> &'static str {
        self.strip.lines[self.line].text
    }
}

/// So many voices at once, and so many of them that give orders: more, and one understands none of them.
pub const MOST: usize = 3;
const MOST_ORDERS: usize = 2;
/// Seconds without a greeting or the like after one.
const CALM: f64 = 6.0;
/// So many of the last lines are not said again by anybody, as long as there is another.
const REMEMBERED: usize = 6;
/// So many wait at most.
const QUEUE: usize = 16;

/// Those who speak and those who want to.
#[derive(Default)]
pub struct Floor {
    pub speeches: Vec<Speech>,
    wishes: Vec<Wish>,
    /// Each person's last line, and when it ended.
    told: HashMap<u64, (&'static str, f64)>,
    recent: VecDeque<&'static str>,
    small: f64,
}

/// What is so for everybody in this frame.
pub struct Moment {
    pub now: f64,
    pub hour: f32,
    pub ear: Vec3,
    /// Only what matters at least this much may be said.
    pub least: Rank,
}

impl Floor {
    pub fn ask(&mut self, wish: Wish) {
        if let Some(old) = self.wishes.iter_mut().find(|w| w.who == wish.who) {
            if wish.rank >= old.rank {
                *old = wish;
            }
        } else if self.wishes.len() < QUEUE {
            self.wishes.push(wish);
        } else if let Some(least) = self.wishes.iter_mut().min_by_key(|w| w.rank).filter(|w| w.rank < wish.rank) {
            *least = wish;
        }
    }

    /// Nobody says anything any more, or wants to.
    pub fn hush(&mut self) {
        self.speeches.clear();
        self.wishes.clear();
    }

    /// Where a speaker is by now; `None` ends their line. What waits keeps its place.
    pub fn follow(&mut self, mut place: impl FnMut(&Speech) -> Option<Vec3>) {
        self.speeches.retain_mut(|s| {
            let at = place(s);
            s.wish.at = at.unwrap_or(s.wish.at);
            at.is_some()
        });
    }

    /// Ends what is over and lets the next ones begin. `ready` says whether the file of a strip is there.
    pub fn step(&mut self, m: &Moment, dice: &mut Chance, mut ready: impl FnMut(&'static Strip) -> bool) {
        let far = |at: Vec3| at.distance(m.ear);
        self.speeches.retain(|s| s.ends > m.now && s.wish.rank >= m.least);
        self.wishes.retain(|w| w.until >= m.now && w.rank >= m.least && far(w.at) < reach(w.cue, w.loudspeaker).1);
        self.wishes.sort_by(|a, b| b.rank.cmp(&a.rank).then(far(a.at).total_cmp(&far(b.at))));
        if self.told.len() > 100 {
            self.told.retain(|_, (_, ended)| m.now - *ended < 60.0);
        }
        let mut i = 0;
        while i < self.wishes.len() {
            let wish = self.wishes[i];
            let Some(gives_way) = self.room(&wish, m) else {
                i += 1;
                continue;
            };
            let Some((strip, line)) = self.pick(&wish, m.hour, dice) else {
                // Their voice has no such line.
                self.wishes.remove(i);
                continue;
            };
            if !ready(strip) {
                i += 1;
                continue;
            }
            self.wishes.remove(i);
            if let Some(gives_way) = gives_way {
                self.speeches.remove(gives_way);
            }
            let said = &strip.lines[line];
            let ends = m.now + (said.frames as f32 / rate() as f32 / wish.pitch) as f64;
            self.speeches.push(Speech { wish, strip, line, since: m.now, ends });
            self.told.insert(wish.who, (said.text, ends));
            self.recent.push_front(said.text);
            self.recent.truncate(REMEMBERED);
            if wish.rank == Rank::Small {
                self.small = ends + CALM;
            }
        }
    }

    /// Whether somebody may begin now, and which of the speeches ends for it.
    fn room(&self, wish: &Wish, m: &Moment) -> Option<Option<usize>> {
        if let Some(own) = self.speeches.iter().position(|s| s.wish.who == wish.who) {
            // A blow takes the word out of one's mouth, and whoever is asked the next thing leaves the last answer.
            let saying = self.speeches[own].wish.rank;
            return (wish.rank > saying || wish.rank == Rank::Talk && saying == Rank::Talk).then_some(Some(own));
        }
        if self.told.get(&wish.who).is_some_and(|(_, ended)| m.now < ended + wish.rank.pause()) {
            return None;
        }
        let orders = self.speeches.iter().filter(|s| s.wish.rank >= Rank::Order).count();
        if wish.rank == Rank::Small && (m.now < self.small || orders > 0) {
            return None;
        }
        let too_many_orders = wish.rank >= Rank::Order && orders >= MOST_ORDERS;
        if self.speeches.len() < MOST && !too_many_orders {
            return Some(None);
        }
        let far = |at: Vec3| at.distance(m.ear);
        let others = self.speeches.iter().enumerate().filter(|(_, s)| !too_many_orders || s.wish.rank >= Rank::Order);
        let (i, least) = others.min_by(|(_, a), (_, b)| a.wish.rank.cmp(&b.wish.rank).then(far(b.wish.at).total_cmp(&far(a.wish.at))))?;
        let least = &least.wish;
        let first = wish.rank > least.rank || wish.rank == least.rank && far(wish.at) * 2.0 < far(least.at);
        first.then_some(Some(i))
    }

    /// A line for a wish: never the one that was said last, nor this person's last one, and if possible none of the last few.
    fn pick(&self, wish: &Wish, hour: f32, dice: &mut Chance) -> Option<(&'static Strip, usize)> {
        let own = self.told.get(&wish.who).map(|(text, _)| *text);
        let last = self.recent.front().copied();
        for cue in [wish.cue].iter().chain(instead(wish.cue)) {
            let suits = |l: &Line| {
                let theirs = !wish.soldier || !["Police", "Officer"].iter().any(|w| l.text.contains(w));
                l.cue == *cue && l.fits(hour) && theirs && Some(l.text) != own && Some(l.text) != last
            };
            let lines = wish.voice.strips.iter().flat_map(|s| (0..s.lines.len()).map(move |i| (s, i)));
            let all: Vec<_> = lines.filter(|(s, i)| suits(&s.lines[*i])).collect();
            let new: Vec<_> = all.iter().copied().filter(|(s, i)| !self.recent.contains(&s.lines[*i].text)).collect();
            let choice = if new.is_empty() { all } else { new };
            if !choice.is_empty() {
                return Some(choice[dice.roll() as usize % choice.len()]);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Somebody `z` metres away with something to say.
    fn wish(who: u64, cue: Cue, z: f32, now: f64) -> Wish {
        let rank = Rank::of(cue);
        let police = rank >= Rank::Order || cue == Cue::OfficerDown;
        let looks = Speaks { woman: who.is_multiple_of(2), old: false, build: 0.4, size: 1.0 };
        let (voice, pitch) = voice_of(looks, who as u32, police);
        let at = Vec3::Z * z;
        Wish { who, cue, rank, at, loudspeaker: false, voice, pitch, soldier: false, until: now + rank.patience() }
    }
    fn moment(now: f64, least: Rank) -> Moment {
        Moment { now, hour: 14.0, ear: Vec3::ZERO, least }
    }

    #[test]
    fn everybody_can_say_what_they_may_be_asked_to() {
        use Cue::*;
        let calm = [Hello, ShopHello, Yes, Rain, Thanks, NoIdea, Refuses, Goodbye, Leaves, Insulted, Stare, Followed, Wanted, CallsPolice];
        let loud = [Bumped, NearMiss, Armed, Shocked, Threat, Defies, Surrenders, LeaveMe, Help, Panic, Carjacked, Pain];
        let orders = [MoveAlong, Stop, Hands, Ground, Drop, Arrest, LastWarning, OfficerDown, Pain];
        assert_eq!(voices().len(), 11);
        for v in voices() {
            let cues = if v.police { orders.to_vec() } else { [&calm[..], &loud[..]].concat() };
            for cue in &cues {
                let has = |cue: &Cue| v.strips.iter().any(|s| s.lines.iter().any(|l| l.cue == *cue));
                assert!(has(cue) || instead(*cue).iter().any(has), "{} has nothing for {cue:?}", v.id);
            }
            // The police here give orders only.
            for hour in (0..24).filter(|_| !v.police) {
                let hello = v.strips.iter().flat_map(|s| &s.lines).any(|l| l.cue == Hello && l.fits(hour as f32));
                assert!(hello, "{} cannot greet at {hour}", v.id);
            }
            assert!(v.strips.iter().flat_map(|s| &s.lines).all(|l| l.frames as f32 / (rate() as f32) < 6.0), "{}", v.id);
        }
    }

    #[test]
    fn a_person_keeps_a_voice_that_fits_and_few_voices_sound_like_many() {
        let mut heard = HashSet::new();
        for seed in 0..2000u32 {
            let looks = Speaks::guess(seed);
            let (voice, pitch) = voice_of(looks, seed, false);
            assert_eq!((voice.id, pitch), (voice_of(looks, seed, false).0.id, voice_of(looks, seed, false).1));
            assert!(voice.woman == looks.woman && !voice.police && (voice.age > 0.65) == looks.old, "{seed} {}", voice.id);
            assert!((0.88..=1.12).contains(&pitch), "{pitch}");
            heard.insert((voice.id, (pitch * 50.0) as i32));
            assert!(voice_of(looks, seed, true).0.police);
        }
        assert!(heard.len() > 50, "{}", heard.len());
        let giant = Speaks { woman: false, old: false, build: 0.9, size: 1.1 };
        assert!((0..50).all(|seed| voice_of(giant, seed, false).0.id == "m_adult_heavy"));
    }

    #[test]
    fn the_words_on_the_screen_find_their_voice() {
        use Cue::*;
        // As the police, the army and the people of the city write them.
        for (text, cue) in [
            ("Drop the weapon!", Some(Drop)),
            ("[To a crook] Get on the ground!", Some(Ground)),
            ("Police! Stay where you are!", Some(Stop)),
            ("Police! Pull over!", Some(Stop)),
            ("This is the police! Stop your boat!", Some(Stop)),
            ("This is the police! Stay where you are and raise your hands!", Some(Hands)),
            ("Out of the car! Hands where I can see them!", Some(Hands)),
            ("Got you! Hands behind your back!", Some(Arrest)),
            ("Stop now, or we will open fire!", Some(LastWarning)),
            ("Stop, or I let the dog go!", Some(LastWarning)),
            ("Come down! Stunner!", Some(LastWarning)),
            ("Come down slowly! Hands where I can see them!", Some(Hands)),
            ("Army! Weapon down, on the ground, now!", Some(Drop)),
            ("Coastal Reserve ground. Turn round and walk away.", Some(MoveAlong)),
            ("Smoke! Move up!", None),
            ("Man down! Hold your ground!", None),
            ("We are hit! Returning to base.", None),
        ] {
            assert_eq!(caption(true, text), cue, "{text}");
        }
        for (text, cue) in [
            ("Your cash. Now. Nice and slow.", Some(Threat)),
            ("Take it! Just don't hurt me!", Some(Surrenders)),
            ("Don't shoot! Take it, take it all!", Some(Surrenders)),
            ("Help! Somebody! He's robbing me!", Some(Help)),
            ("Hey! Watch it!", Some(Bumped)),
            ("Who taught you to drive?", Some(NearMiss)),
            ("Excuse me, are you following me?", Some(Followed)),
            ("You're the one the police want! Stay away!", Some(Wanted)),
            ("No idea. I only came here for the parking.", Some(NoIdea)),
            ("Oh, how nice of you! People are nicer than the news says.", Some(Thanks)),
            ("Please, just leave me alone!", Some(LeaveMe)),
            ("See you around!", Some(Goodbye)),
            ("Forget it. You're not worth it.", Some(Leaves)),
            ("My landlord raised the rent and painted the door. I liked the old door.", None),
            ("Nice tune.", None),
        ] {
            assert_eq!(caption(false, text), cue, "{text}");
        }
        assert_eq!([guard("Trespasser! Section four!"), guard("Is that a customer?"), guard("Quiet.")], [Some(Threat), Some(Stare), None]);
    }

    #[test]
    fn few_speak_at_once_and_the_important_and_near_go_first() {
        let (mut floor, mut dice) = (Floor::default(), Chance(1));
        let who = |floor: &Floor| {
            let mut them: Vec<u64> = floor.speeches.iter().map(|s| s.wish.who).collect();
            them.sort();
            them
        };
        // Ten people scream, and one far away does.
        (1..=10).for_each(|i| floor.ask(wish(i, Cue::Panic, i as f32 * 3.0, 0.0)));
        floor.ask(wish(11, Cue::Panic, 500.0, 0.0));
        floor.step(&moment(0.0, Rank::Small), &mut dice, |_| true);
        assert_eq!(who(&floor), [1, 2, 3]);
        assert_eq!(floor.speeches.iter().map(Speech::text).collect::<HashSet<_>>().len(), 3, "each says something else");
        // An order takes the place of the farthest of them, a greeting takes none.
        floor.ask(wish(20, Cue::Stop, 40.0, 0.1));
        floor.ask(wish(21, Cue::Hello, 1.0, 0.1));
        floor.step(&moment(0.1, Rank::Small), &mut dice, |_| true);
        assert_eq!(who(&floor), [1, 2, 20]);
        // Two officers may speak at once; a third waits, and is heard when one of them is done.
        floor.ask(wish(22, Cue::Hands, 30.0, 0.2));
        floor.ask(wish(23, Cue::Ground, 35.0, 0.2));
        floor.step(&moment(0.2, Rank::Small), &mut dice, |_| true);
        assert_eq!(who(&floor), [1, 20, 22]);
        let heard = (3..27).any(|i| {
            floor.step(&moment(i as f64 * 0.1, Rank::Small), &mut dice, |_| true);
            who(&floor).contains(&23)
        });
        assert!(heard);
        // On the phone nobody but an order is heard, and what had begun ends.
        floor.ask(wish(24, Cue::Pain, 2.0, 2.7));
        floor.step(&moment(2.7, Rank::Order), &mut dice, |_| true);
        assert!(floor.speeches.iter().all(|s| s.wish.rank >= Rank::Order));
        floor.hush();
        floor.step(&moment(2.8, Rank::Small), &mut dice, |_| true);
        assert!(floor.speeches.is_empty());
    }

    #[test]
    fn nobody_repeats_themselves_or_talks_without_a_pause() {
        let (mut floor, mut dice) = (Floor::default(), Chance(2));
        let (mut last, mut said, mut ended) = (String::new(), 0, -10.0);
        for i in 0..6000 {
            let now = i as f64 * 0.02;
            // The same officer wants to say the same all the time.
            floor.ask(wish(7, Cue::Drop, 5.0, now));
            let before = floor.speeches.first().map(|s| s.since);
            floor.step(&moment(now, Rank::Small), &mut dice, |_| true);
            if let Some(s) = floor.speeches.first().filter(|s| Some(s.since) != before) {
                assert_ne!(s.text(), last);
                assert!(now - ended >= Rank::Order.pause() - 0.001, "{now} {ended}");
                (last, ended) = (s.text().into(), s.ends);
                said += 1;
            }
        }
        // Every few seconds in these two minutes.
        assert!((25..60).contains(&said), "{said}");
    }

    #[test]
    fn a_line_waits_for_its_file_but_not_for_ever_and_a_blow_interrupts() {
        let (mut floor, mut dice) = (Floor::default(), Chance(3));
        floor.ask(wish(1, Cue::Bumped, 3.0, 0.0));
        floor.step(&moment(0.0, Rank::Small), &mut dice, |_| false);
        assert!(floor.speeches.is_empty());
        floor.step(&moment(0.5, Rank::Small), &mut dice, |_| true);
        assert_eq!(floor.speeches[0].wish.cue, Cue::Bumped);
        floor.ask(wish(1, Cue::Pain, 3.0, 0.6));
        floor.ask(wish(2, Cue::Shocked, 3.0, 0.6));
        floor.step(&moment(0.6, Rank::Small), &mut dice, |s| s.lines.iter().any(|l| l.cue == Cue::Pain) && s.file.contains(voice_of_one()));
        assert_eq!(floor.speeches.iter().map(|s| s.wish.cue).collect::<Vec<_>>(), [Cue::Pain]);
        // The other one's file came too late.
        floor.step(&moment(1.7, Rank::Small), &mut dice, |_| true);
        assert!(floor.speeches.iter().all(|s| s.wish.who == 1));
        // The speaker is gone, and so is the voice.
        floor.follow(|_| None);
        assert!(floor.speeches.is_empty());
    }
    fn voice_of_one() -> &'static str {
        wish(1, Cue::Pain, 0.0, 0.0).voice.id
    }

    #[test]
    fn words_fit_the_hour_and_the_uniform() {
        let (floor, mut dice) = (Floor::default(), Chance(4));
        let mut say = |w: &Wish, hour: f32| floor.pick(w, hour, &mut dice).map(|(s, i)| s.lines[i].text);
        for who in 0..60 {
            let hello = wish(who, Cue::Hello, 1.0, 0.0);
            let words = [8.0, 14.0, 20.0, 2.0].map(|hour| say(&hello, hour).unwrap());
            assert!(!["Afternoon.", "Evening."].contains(&words[0]) && !["Morning.", "Evening."].contains(&words[1]), "{words:?}");
            assert!(!["Morning.", "Afternoon."].contains(&words[2]), "{words:?}");
            for cue in [Cue::Stop, Cue::Hands, Cue::Ground, Cue::Drop, Cue::LastWarning, Cue::MoveAlong, Cue::OfficerDown] {
                let order = Wish { soldier: true, ..wish(who, cue, 1.0, 0.0) };
                let words = say(&Wish { voice: voice_of(Speaks::guess(who as u32), who as u32, true).0, ..order }, 12.0);
                assert_eq!(words.is_none(), cue == Cue::OfficerDown, "{cue:?}");
                assert!(words.is_none_or(|w| !w.contains("Police") && !w.contains("Officer")), "{words:?}");
            }
        }
    }
}
