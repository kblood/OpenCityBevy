//! One stranger's home: its front door, what lies in it, and who lives there. By day they are out and come walking home along the
//! pavement; later they sit before the television with their back to the door.
//!
//! Cost: nothing but one distance while the player is away from it.

use super::rob::{Robberies, clear, keep_keys};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use oc_economy::{
    house::{self, Does, House, STRANGER},
    money,
    places::{facing, flat},
    wants as economy,
};
use oc_theft::{
    Dice,
    games::{Ease, Game, Keys, Word},
    plugin::{LockWork, Theft},
    wants::{Easier, Gear, Rehearsal, Working},
};
use serde::{Deserialize, Serialize};

const OWNER: &str = "stranger";
const RANK: u8 = 22;
const NEAR: f32 = 60.0;
const LEAVES: f32 = 95.0;
const REACH: f32 = 0.9;
/// Out of the house between these hours.
const OUT: [f32; 2] = [8.0, 17.5];
/// Seconds after the player came near until they turn into the street.
const COMES: [f32; 2] = [55.0, 100.0];
const SEARCHES: f32 = 3.5;
const CALLS: f32 = 6.0;
/// Nobody lives there for so long after a death.
const MOURNING: f64 = 1200.0;
/// On the way home, across and in from the front wall: from the pavement to the middle of the room. They wait at the door for the lock.
const WAY: [Vec2; 5] = [Vec2::new(-42.0, -4.55), Vec2::new(0.0, -4.55), Vec2::new(0.0, -1.25), Vec2::new(0.0, 1.2), Vec2::new(0.2, 2.4)];
const DOORSTEP: usize = 2;

/// Where something may lie, what the prompt says, and how much there is; the last goes to a pawnbroker.
const SPOTS: [(Does, &str, [f32; 2]); 3] = [
    (Does::Coffee, "E  SEARCH THE KITCHEN DRAWERS", [5.0, 30.0]),
    (Does::Bed, "E  LOOK UNDER THE MATTRESS", [10.0, 40.0]),
    (Does::Wardrobe, "E  SEARCH THE WARDROBE", [15.0, 50.0]),
];
const HEIRLOOM: &str = "Old necklace";

pub struct BurgleJoin;
impl Plugin for BurgleJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Stranger>()
            .add_systems(Update, hold.after(Phase::Input).before(Phase::Think))
            .add_systems(Update, (load, comes, lives, work).chain().in_set(Phase::Think).after(LockWork).run_if(resource_exists::<Town>))
            .add_systems(Update, save.in_set(Phase::Show));
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Mood {
    /// On the way home, at this step of it.
    #[default]
    Comes,
    Home,
    /// Before the television, with their back to the door.
    Sits,
    /// They saw somebody in there, or what was done to the door.
    Startled,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Task {
    Pick,
    Kick,
    Search(usize),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Lock {
    #[default]
    Shut,
    Open,
    Broken,
}

#[derive(Resource, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stranger {
    /// The day of the last theft, and what was searched then.
    day: u32,
    searched: [bool; SPOTS.len()],
    lock: Lock,
    #[serde(skip)]
    now: Now,
}
#[derive(Debug, Default)]
struct Now {
    job: Option<(Task, Game)>,
    fresh: bool,
    dice: Dice,
    who: Option<Entity>,
    count: u32,
    mood: Mood,
    step: usize,
    /// Seconds until they come home.
    due: f32,
    waits: f32,
    called: bool,
    /// Seconds since they were startled without a gun on them.
    since: f32,
    dead: Option<f64>,
}

fn home() -> &'static House {
    house::find(STRANGER).expect("it stands there")
}

fn hold(mut pressed: ResMut<Pressed>, menu: Res<Menu>, mut s: ResMut<Stranger>, mut ours: Local<bool>) {
    let works = s.now.job.is_some();
    if (works || *ours) && !keep_keys(&mut pressed, &menu, works, &mut ours) {
        s.now.job = None;
    }
}

/// They come home, or are there already when the player comes; and the next day everything is in its place again.
fn comes(
    mut commands: Commands,
    (mut s, clock, view, town): (ResMut<Stranger>, Res<Clock>, Res<View>, Res<Town>),
    player: Query<&Body, With<Player>>,
    people: Query<(&Owner, Has<Dead>)>,
    mut make: MessageWriter<MakePerson>,
    mut restored: MessageReader<Restored>,
) {
    let Ok(me) = player.single() else { return };
    let (h, s) = (home(), &mut *s);
    let far = h.at(0.0, 0.0).distance(flat(me.at));
    if far > NEAR && s.day != clock.day {
        (s.day, s.searched, s.lock) = (clock.day, default(), Lock::Shut);
    }
    let loaded = restored.read().count() > 0;
    if loaded {
        s.now.dead = None;
    }
    if let Some(who) = s.now.who {
        let gone = match people.get(who) {
            Err(_) if commands.get_entity(who).is_err() => {
                s.now.dead.get_or_insert(clock.seconds);
                true
            }
            Err(_) => false,
            Ok((owner, dead)) => {
                if dead {
                    s.now.dead.get_or_insert(clock.seconds);
                }
                let go = far > LEAVES || loaded;
                if go && owner.0 == OWNER {
                    commands.entity(who).despawn();
                }
                go
            }
        };
        if gone {
            s.now.who = None;
        }
        return;
    }
    let inside = h.holds(flat(me.at));
    if far > NEAR {
        s.now.due = 0.0;
        return;
    }
    if s.now.dead.is_some_and(|t| clock.seconds - t < MOURNING) {
        return;
    }
    if s.now.dice.0 == 0 {
        s.now.dice = Dice((clock.seconds * 1000.0) as u32 | 1);
    }
    let away = (OUT[0]..OUT[1]).contains(&clock.hour);
    let (at, yaw, mood) = if away {
        if s.now.due <= 0.0 {
            s.now.due = s.now.dice.between(COMES[0], COMES[1]);
        }
        s.now.due -= clock.dt;
        if s.now.due > 0.0 {
            return;
        }
        // Not out of the air before the player's eyes.
        let at = h.at(WAY[0].x, WAY[0].y);
        let there = Vec3::new(at.x, town.solids.ground(at, 1.0, 0.0) + 1.2, at.y);
        let to = there - view.eye;
        let looks = view.forward.dot(to.normalize_or_zero()) > 0.4;
        if !inside && looks && to.length() < 90.0 && clear(&town, view.eye, there) || to.length() < 12.0 {
            s.now.due = 1.0;
            return;
        }
        (at, facing(at, h.at(WAY[1].x, WAY[1].y)), Mood::Comes)
    } else {
        // The door is shut, so nobody sees them appear.
        if inside || far < 8.0 && s.lock != Lock::Shut {
            return;
        }
        let tv = h.things().into_iter().find(|t| t.does == Does::Tv).expect("there is one");
        let (at, yaw) = h.spot(&tv);
        (at, yaw, Mood::Sits)
    };
    let low = if mood == Mood::Sits { h.floor } else { town.solids.ground(at, 1.0, 0.0) };
    let entity = commands.spawn_empty().id();
    let seed = 71_993 + s.now.count * 13;
    make.write(MakePerson { entity, owner: OWNER, role: Role::Civilian, seed, at: Vec3::new(at.x, low, at.y), yaw });
    s.now.who = Some(entity);
    (s.now.count, s.now.mood, s.now.step) = (s.now.count + 1, mood, 1);
    (s.now.called, s.now.waits, s.now.since, s.now.due) = (false, 0.0, 0.0, 0.0);
}

/// What they do, and what they notice.
#[allow(clippy::type_complexity)]
fn lives(
    (mut s, town, clock): (ResMut<Stranger>, Res<Town>, Res<Clock>),
    player: Query<(Entity, &Body, &Act), With<Player>>,
    mut folk: Query<(&Body, &mut Act, &mut Walk, Has<Dead>), Without<Player>>,
    mut alarms: MessageReader<Alarm>,
    (mut say, mut call): (MessageWriter<Say>, MessageWriter<economy::Witnessed>),
    mut ajar: ResMut<economy::Ajar>,
) {
    let h = home();
    let s = &mut *s;
    let loud: Vec<Vec3> = alarms.read().filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast)).map(|a| a.at).collect();
    let Ok((me, my, does)) = player.single() else { return };
    let door = h.at(0.0, 0.0);
    let mine = flat(my.at);
    let mut open = s.lock == Lock::Broken || s.lock == Lock::Open && mine.distance(door) < 2.2;
    let who = s.now.who.and_then(|w| folk.get_mut(w).ok().map(|f| (w, f)));
    let Some((who, (body, mut act, mut walk, false))) = who else {
        ajar.set_if_neq(economy::Ajar(open));
        return;
    };
    let at = flat(body.at);
    let far = at.distance(mine);
    let (eye, chest) = (body.at + Vec3::Y * 1.5, my.at + Vec3::Y * 1.2);
    let inside = h.holds(mine);
    let within = h.holds(at);
    let to = (mine - at).normalize_or_zero();
    let ahead = to.dot(Vec2::new(body.yaw.sin(), body.yaw.cos())) > 0.2;
    let speed = my.velocity.with_y(0.0).length();
    let hears = within && (inside && (far < 1.6 || speed > 2.4 && far < 8.0) || loud.iter().any(|l| l.distance(body.at) < 40.0));
    let kicked = s.lock == Lock::Broken;
    let sees = inside && ahead && far < 12.0 && clear(&town, eye, chest);
    let aimed = matches!(does, Act::Aim(_) | Act::Fire(_)) && far < 12.0 && clear(&town, eye, chest);
    let mut speak = |text: &str| {
        say.write(Say { who: "Resident".into(), text: text.into(), seconds: 2.6, kind: Spoken::Street });
    };
    let n = &mut s.now;
    if n.mood != Mood::Startled {
        let at_door = n.mood == Mood::Comes && kicked && at.distance(door) < 3.5;
        if sees || hears || aimed || kicked && within || at_door {
            (n.mood, n.since) = (Mood::Startled, 0.0);
            speak(if inside { "Who are you? Get out of my house!" } else { "My door! Who did that?" });
        }
    }
    let (mut pose, mut goal, mut face) = (Act::Move, None, None);
    match n.mood {
        Mood::Comes => {
            let next = h.at(WAY[n.step].x, WAY[n.step].y);
            let unlocks = n.step == DOORSTEP + 1 && n.waits < 1.4;
            if unlocks {
                n.waits += clock.dt;
                face = Some(h.inwards());
            } else if next.distance(at) < 0.35 {
                n.step += 1;
                if n.step == WAY.len() {
                    n.mood = Mood::Home;
                }
            } else {
                goal = Some((next, if n.step > DOORSTEP { 0.9 } else { 1.35 }));
            }
            // The key turns, and the door falls shut behind them.
            open |= n.step > DOORSTEP && n.waits > 0.7 && at.distance(door) < 1.9;
        }
        Mood::Home => {
            // Looks at the news from where they stand, and about the room now and then.
            n.waits += clock.dt;
            let back = h.at(0.0, if n.waits % 14.0 < 10.0 { h.deep } else { 0.0 });
            face = Some(facing(at, back));
        }
        Mood::Sits => pose = Act::Sit,
        Mood::Startled => {
            n.since = if aimed { 0.0 } else { n.since + clock.dt };
            face = Some(facing(at, mine));
            pose = match () {
                _ if aimed => Act::HandsUp,
                _ if n.since < 1.2 => Act::Move,
                _ if n.since < CALLS + 2.0 => Act::CallPhone,
                _ if inside && far < 6.0 => Act::Cower,
                _ => Act::Move,
            };
            if n.since > 1.2 && !std::mem::replace(&mut n.called, true) {
                speak("Police? There is somebody in my house!");
                let crime = Crime { kind: CrimeKind::Burglary, by: me, victim: None, at: my.at };
                call.write(economy::Witnessed { who, crime, calls_in_seconds: CALLS });
            }
            open |= at.distance(door) < 1.9 && !within;
        }
    }
    if *act != pose && !matches!(*act, Act::Flinch | Act::Limp) {
        *act = pose;
    }
    *walk = match goal {
        Some((to, speed)) => {
            let way = (to - at).normalize_or_zero();
            Walk { way, speed, face: Some(way.x.atan2(way.y)), jump: false }
        }
        None => Walk { way: Vec2::ZERO, speed: 0.0, face, jump: false },
    };
    ajar.set_if_neq(economy::Ajar(open));
}

#[derive(SystemParam)]
struct Out<'w> {
    notice: MessageWriter<'w, Notice>,
    sound: MessageWriter<'w, PlaySound>,
    pay: MessageWriter<'w, Pay>,
    crime: MessageWriter<'w, Crime>,
}
type Hero = (Entity, &'static mut Body, &'static Act, Has<Seated>, Has<Dead>);

/// The lock, the boot against the door, and the drawers.
fn work(
    (clock, easier, script): (Res<Clock>, Res<Easier>, Res<Rehearsal>),
    (mut s, mut loot, mut theft): (ResMut<Stranger>, ResMut<Robberies>, ResMut<Theft>),
    (mut pressed, menu, mut prompt): (ResMut<Pressed>, Res<Menu>, ResMut<Prompt>),
    mut working: ResMut<Working>,
    mut player: Query<Hero, With<Player>>,
    mut out: Out,
) {
    let (h, s) = (home(), &mut *s);
    let Ok((me, mut body, act, seated, dead)) = player.single_mut() else { return };
    let my = flat(body.at);
    let door = h.at(0.0, 0.0);
    let calm = !seated && !dead && !theft.busy() && !matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::Flinch);
    if !calm || door.distance(my) > 14.0 || pressed.focus == Focus::Paused {
        if door.distance(my) > 14.0 || !calm {
            leave(s, &mut pressed);
        }
        return;
    }
    let hold_down = [Action::Jump, Action::Fire, Action::Handbrake].iter().any(|a| pressed.is(*a));
    s.now.fresh |= !hold_down;
    if s.now.job.is_none() {
        if !menu.owner.is_empty() {
            return;
        }
        let step = h.at(0.0, -0.9);
        let mut asks = |line: &str| {
            prompt.offer(RANK, line);
            pressed.takes(Action::Interact, &prompt, line)
        };
        let task = if s.lock == Lock::Shut && step.distance(my) < 1.0 && !h.holds(my) {
            let picks = theft.kit.picks > 0;
            let line = if picks { "E  PICK THE LOCK · SOMEBODY LIVES HERE" } else { "E  KICK THE DOOR IN · SOMEBODY LIVES HERE" };
            asks(line).then_some(if picks { Task::Pick } else { Task::Kick })
        } else if h.holds(my) {
            let at = |does| h.things().iter().find(|t| t.does == does).is_some_and(|t| h.reach(t).distance(my) < REACH);
            let spot = (0..SPOTS.len()).find(|i| !s.searched[*i] && at(SPOTS[*i].0));
            match spot {
                Some(2) if loot.laden() => {
                    prompt.offer(RANK, super::rob::LADEN);
                    None
                }
                Some(i) => asks(SPOTS[i].1).then_some(Task::Search(i)),
                None => None,
            }
        } else {
            None
        };
        let Some(task) = task else { return };
        let game = match task {
            Task::Pick => Game::pick(&mut s.now.dice, 1),
            Task::Kick => Game::Blow { up: 0.0 },
            Task::Search(_) => Game::Hold { done: 0.0, all: SEARCHES },
        };
        let game = if easier.0 == Ease::Hold { game.held() } else { game };
        (s.now.job, s.now.fresh) = (Some((task, game)), false);
        pressed.focus = Focus::Play;
        pressed.just.clear();
        if !matches!(task, Task::Search(_)) {
            out.crime.write(Crime { kind: CrimeKind::Burglary, by: me, victim: None, at: body.at });
        }
    }
    if [Action::Interact, Action::EnterCar, Action::Back].iter().any(|a| pressed.now(*a)) {
        return leave(s, &mut pressed);
    }
    let now = &mut s.now;
    let Some((task, game)) = &mut now.job else { return };
    let (task, title) = (*task, if matches!(task, Task::Search(_)) { "LOOKING" } else { "THE DOOR" });
    let look = match task {
        Task::Search(i) => {
            let t = h.things().into_iter().find(|t| t.does == SPOTS[i].0).expect("every house has one");
            h.at(t.at.x, t.at.y)
        }
        _ => h.at(0.0, 0.2),
    };
    let turn = (facing(my, look) - body.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    body.yaw += turn * (8.0 * clock.dt).min(1.0);
    let hands = body.at + Vec3::Y + Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()) * 0.5;
    let mut play = |name: &str, volume: f32, pitch: f32| {
        out.sound.write(PlaySound { name: name.into(), at: Some(hands), volume, pitch });
    };
    let keys = match script.0 {
        Some(_) => game.answer(),
        None => Keys { x: pressed.step.x, y: pressed.step.y, hold: hold_down && now.fresh },
    };
    let wide = theft.kit.hand() * if easier.0 == Ease::Wide { 2.0 } else { 1.0 };
    let word = game.step(keys, clock.dt, wide, &mut now.dice);
    match word {
        Word::Works => {
            let hint = format!("{} · {{interact}}: leave it", game.hint());
            let gear = (task == Task::Pick).then_some(Gear::Pick);
            *working = Working { title: title.into(), hint, parts: game.picture(), gear, ..default() };
        }
        Word::Slip | Word::Twist => {
            now.fresh = false;
            play("click", 0.7, 0.5);
            if word == Word::Twist && task == Task::Pick && theft.kit.twist() && theft.kit.picks == 0 {
                leave(s, &mut pressed);
            }
        }
        Word::Done => {
            leave(s, &mut pressed);
            pressed.down.clear();
            let mut note = |text: String| {
                out.notice.write(Notice { text, big: false, answer: true });
            };
            match task {
                Task::Pick => {
                    s.lock = Lock::Open;
                    play("click", 0.8, 1.2);
                }
                Task::Kick => {
                    s.lock = Lock::Broken;
                    play("crash", 0.6, 1.3);
                    out.crime.write(Crime { kind: CrimeKind::Damage, by: me, victim: None, at: body.at });
                }
                Task::Search(i) => {
                    s.searched[i] = true;
                    s.day = clock.day;
                    let worth = s.now.dice.between(SPOTS[i].2[0], SPOTS[i].2[1]).round() as i64;
                    if SPOTS[i].0 == Does::Wardrobe {
                        loot.keep(HEIRLOOM, worth);
                        note(format!("{} · A pawnbroker pays {}", HEIRLOOM.to_uppercase(), money::dollars(worth)));
                        play("click", 0.8, 1.5);
                    } else {
                        out.pay.write(Pay { amount: worth, why: "Somebody's savings".into() });
                        play("till", 0.6, 1.2);
                    }
                }
            }
        }
    }
}

fn leave(s: &mut Stranger, pressed: &mut Pressed) {
    if s.now.job.take().is_some() && pressed.focus == Focus::Play {
        pressed.focus = Focus::Game;
        pressed.just.clear();
    }
}

fn load(mut restored: MessageReader<Restored>, parts: Res<SaveParts>, mut s: ResMut<Stranger>) {
    if restored.read().count() > 0 {
        let now = std::mem::take(&mut s.now);
        *s = parts.0.get(OWNER).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        s.now = Now { job: None, ..now };
    }
}
fn save(mut saving: MessageReader<Saving>, mut parts: ResMut<SaveParts>, s: Res<Stranger>) {
    if saving.read().count() > 0
        && let Ok(kept) = serde_json::to_value(&*s)
    {
        parts.0.insert(OWNER.into(), kept);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_home_leads_through_the_door_to_a_free_place() {
        let h = home();
        assert!(!h.holds(h.at(WAY[DOORSTEP].x, WAY[DOORSTEP].y)) && h.holds(h.at(WAY[4].x, WAY[4].y)));
        assert!(WAY[DOORSTEP].x == 0.0 && WAY[DOORSTEP + 1].x == 0.0, "straight through the doorway");
        // It is nobody's home for sale, and nobody of the story lives there.
        assert!(oc_economy::estate::HOMES.iter().all(|m| m.id != STRANGER));
        let (low, high): (f32, f32) = SPOTS.iter().fold((0.0, 0.0), |s, p| (s.0 + p.2[0], s.1 + p.2[1]));
        assert_eq!((low, high), (30.0, 120.0));
        assert!(SPOTS.iter().all(|p| h.things().iter().any(|t| t.does == p.0)));
    }

    #[test]
    fn what_was_searched_is_kept_in_a_save() {
        let s = Stranger { day: 4, searched: [true, false, true], lock: Lock::Broken, ..default() };
        let back: Stranger = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!((back.day, back.searched, back.lock), (4, [true, false, true], Lock::Broken));
    }
}
