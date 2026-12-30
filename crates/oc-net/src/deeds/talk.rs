//! What is seen and heard near another player, shown there without tracing or harm; the mission's words, stars and chat.

use super::*;
use crate::seam::{Came, Friends, Went};

/// Heard or seen this far, in metres.
const SHOT: f32 = 200.0;
const BIG: f32 = 300.0;
const SEEN: f32 = 150.0;
const SOUND: f32 = 70.0;
const VOICE: f32 = 40.0;
/// The host's mission speaks to friends this near.
const MISSION: f32 = 150.0;
/// So many a second to one player, and so many at once.
const RATE: f32 = 40.0;
const BURST: f32 = 8.0;
/// Both machines often make the same noise of the same thing: theirs is left out if ours was this near and this lately.
const SAME_PLACE: f32 = 3.0;
const SAME_TIME: f64 = 0.3;

/// Say something to everybody.
#[derive(Message, Clone, Debug)]
pub struct Chat(pub String);
/// Somebody else said something.
#[derive(Message, Clone, Debug)]
pub struct Chatted {
    pub from: u8,
    pub name: String,
    pub text: String,
}

/// What this machine has lately made itself, to leave out the same from others.
#[derive(Resource, Default)]
pub(super) struct Heard {
    made: Vec<(String, Vec3, f64)>,
    /// What each player can still be sent just now.
    budget: [f32; 4],
}
impl Heard {
    fn lately(&self, what: &str, at: Vec3, now: f64) -> bool {
        self.made.iter().any(|m| m.0 == what && (now - m.2).abs() < SAME_TIME && m.1.distance(at) < SAME_PLACE)
    }
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    a.xz().distance(b.xz())
}

#[derive(SystemParam)]
pub(super) struct Shown<'w> {
    fired: MessageWriter<'w, Fired>,
    effect: MessageWriter<'w, Effect>,
    sound: MessageWriter<'w, PlaySound>,
    voice: MessageWriter<'w, Utter>,
    say: MessageWriter<'w, Say>,
    notice: MessageWriter<'w, Notice>,
    chat: MessageWriter<'w, Chatted>,
}

pub(super) fn hear(
    mut words: MessageReader<HeardWord>,
    names: Names,
    clock: Res<Clock>,
    heard: Res<Heard>,
    friends: Res<Friends>,
    mut echo: ResMut<Echo>,
    mut stars: ResMut<TheirStars>,
    mut gone: MessageReader<Went>,
    mut out: Shown,
) {
    let now = clock.seconds;
    for w in gone.read() {
        stars.0.remove(&w.number);
    }
    for h in words.read() {
        match &h.what {
            &Word::Shot { by, from, to, hit } => {
                if let Some(by) = names.entity(by) {
                    let hit = hit.and_then(|h| names.entity(h));
                    echo.shot.insert(out.fired.write(Fired { by, from, to, hit }).id);
                }
            }
            &Word::Effect { kind, at, way, size } => {
                if !heard.lately(&format!("{kind:?}"), at, now) {
                    echo.effect.insert(out.effect.write(Effect { kind, at, way, size }).id);
                }
            }
            Word::Sound { name, at, volume, pitch } => {
                if at.is_none_or(|at| !heard.lately(name, at, now)) {
                    let sound = PlaySound { name: name.clone(), at: *at, volume: *volume, pitch: *pitch };
                    echo.sound.insert(out.sound.write(sound).id);
                }
            }
            &Word::Voice { who, what } => {
                if let Some(who) = names.entity(who) {
                    echo.voice.insert(out.voice.write(Utter { who, what }).id);
                }
            }
            Word::Say { who, text, seconds } => {
                let say = Say { who: who.clone(), text: text.clone(), seconds: *seconds, kind: Spoken::Mission };
                echo.say.insert(out.say.write(say).id);
            }
            Word::Notice { text, big } => {
                out.notice.write(Notice { text: text.clone(), big: *big, answer: false });
            }
            &Word::Stars(n) => {
                if n == 0 {
                    stars.0.remove(&h.from);
                } else {
                    stars.0.insert(h.from, n);
                }
            }
            Word::Chat(text) => {
                let name =
                    friends.0.iter().find(|f| f.number == h.from).map_or_else(|| format!("Player {}", h.from + 1), |f| f.name.clone());
                out.notice.write(Notice { text: format!("{name}: {text}"), big: false, answer: false });
                out.chat.write(Chatted { from: h.from, name, text: text.clone() });
            }
            _ => {}
        }
    }
}

/// Something that could be shown to friends: how far it carries, how loud it is, and where.
struct Carry {
    at: Vec3,
    reach: f32,
    loud: f32,
    what: Word,
}

#[derive(SystemParam)]
pub(super) struct Made<'w, 's> {
    fired: MessageReader<'w, 's, Fired>,
    effect: MessageReader<'w, 's, Effect>,
    sound: MessageReader<'w, 's, PlaySound>,
    voice: MessageReader<'w, 's, Utter>,
    quiet: Query<'w, 's, &'static Muffled>,
    bodies: Query<'w, 's, &'static Body>,
}

pub(super) fn tell(
    names: Names,
    (clock, time): (Res<Clock>, Res<Time<Real>>),
    friends: Res<Friends>,
    mut echo: ResMut<Echo>,
    mut heard: ResMut<Heard>,
    mut made: Made,
    mut chat: MessageReader<Chat>,
    mut send: MessageWriter<SendWord>,
) {
    let now = clock.seconds;
    heard.made.retain(|m| (now - m.2).abs() < SAME_TIME);
    let mut all: Vec<Carry> = Vec::new();
    for (f, id) in made.fired.read_with_id() {
        // Only the shots of what is kept here: the others come from their keepers.
        if echo.shot.remove(&id.id) || names.afar(f.by) {
            continue;
        }
        let Some(by) = names.id(f.by) else { continue };
        let what = Word::Shot { by, from: f.from, to: f.to, hit: f.hit.and_then(|h| names.id(h)) };
        all.push(Carry { at: f.from, reach: Muffled::reach(made.quiet.get(f.by).ok(), SHOT), loud: 3.0, what });
    }
    for (e, id) in made.effect.read_with_id() {
        if echo.effect.remove(&id.id) {
            continue;
        }
        heard.made.push((format!("{:?}", e.kind), e.at, now));
        let (reach, loud) = match e.kind {
            Fx::Blast => (BIG, 3.0),
            Fx::Flame | Fx::Smoke => (BIG, 1.0),
            _ => (SEEN, 0.5 * e.size.clamp(0.2, 2.0)),
        };
        all.push(Carry { at: e.at, reach, loud, what: Word::Effect { kind: e.kind, at: e.at, way: e.way, size: e.size } });
    }
    for (s, id) in made.sound.read_with_id() {
        if echo.sound.remove(&id.id) {
            continue;
        }
        // Without a place it is in the player's own head.
        let Some(at) = s.at else { continue };
        heard.made.push((s.name.clone(), at, now));
        let what = Word::Sound { name: s.name.clone(), at: s.at, volume: s.volume, pitch: s.pitch };
        all.push(Carry { at, reach: SOUND, loud: s.volume, what });
    }
    for (v, id) in made.voice.read_with_id() {
        if echo.voice.remove(&id.id) || names.afar(v.who) {
            continue;
        }
        let (Some(who), Ok(body)) = (names.id(v.who), made.bodies.get(v.who)) else { continue };
        all.push(Carry { at: body.at, reach: VOICE, loud: 1.5, what: Word::Voice { who, what: v.what } });
    }
    for text in chat.read() {
        word(&mut send, None, Word::Chat(text.0.clone()));
    }

    let me = names.number();
    for budget in &mut heard.budget {
        *budget = (*budget + RATE * time.delta_secs()).min(BURST);
    }
    for friend in friends.0.iter().filter(|f| f.number != me) {
        let mut near: Vec<(f32, &Carry)> = all
            .iter()
            .map(|c| (flat(c.at, friend.at), c))
            .filter(|(far, c)| *far <= c.reach)
            .map(|(far, c)| (c.loud / (1.0 + far / 20.0), c))
            .collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        let budget = &mut heard.budget[usize::from(friend.number.min(3))];
        for (_, c) in near {
            if *budget < 1.0 {
                break;
            }
            *budget -= 1.0;
            word(&mut send, Some(friend.number), c.what.clone());
        }
    }
}

/// Everybody hears how many stars I have, when it changes and when somebody comes.
pub(super) fn stars(wanted: Option<Res<Wanted>>, mut told: Local<u8>, mut came: MessageReader<Came>, mut send: MessageWriter<SendWord>) {
    let stars = wanted.map_or(0, |w| w.stars);
    let newcomer = came.read().count() > 0 && stars > 0;
    if stars != *told || newcomer {
        *told = stars;
        word(&mut send, None, Word::Stars(stars));
    }
}

/// What the host's mission says reaches the guests who stand near.
pub(super) fn host_says(
    names: Names,
    friends: Res<Friends>,
    mut echo: ResMut<Echo>,
    mut aloud: ResMut<Aloud>,
    mut says: MessageReader<Say>,
    bodies: Query<&Body>,
    mut send: MessageWriter<SendWord>,
) {
    let mut words: Vec<Word> = aloud.0.drain(..).map(|(text, big)| Word::Notice { text, big }).collect();
    for (s, id) in says.read_with_id() {
        if !echo.say.remove(&id.id) && s.kind == Spoken::Mission {
            words.push(Word::Say { who: s.who.clone(), text: s.text.clone(), seconds: s.seconds });
        }
    }
    let Some(here) = names.me().and_then(|me| bodies.get(me).ok()).map(|b| b.at) else { return };
    if *names.side != Side::Host {
        return;
    }
    for friend in friends.0.iter().filter(|f| f.number != 0 && flat(f.at, here) <= MISSION) {
        words.iter().for_each(|w| word(&mut send, Some(friend.number), w.clone()));
    }
}
