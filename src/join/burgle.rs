//! The homes of strangers, a house and the flats on the fifth floors downtown: the front door, what lies in it, and who lives
//! there. By day they are out and come walking home along the pavement, or up with the lift; later they sit before the television
//! with their back to the door.
//!
//! Cost: nothing but one distance while the player is away from it.

use super::{
    lifts::Lifts,
    rob::{Robberies, clear, keep_keys},
    rooms::Rooms,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use oc_economy::{
    house::{self, Does, House},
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
use std::collections::BTreeMap;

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
/// The same from the lift of a landing.
const UP: [Vec2; 5] = [Vec2::new(3.79, -5.28), Vec2::new(3.79, -3.3), Vec2::new(0.0, -1.25), WAY[3], WAY[4]];
fn way(h: &House) -> &'static [Vec2; 5] {
    if h.upstairs() { &UP } else { &WAY }
}

/// Where something may lie, what the prompt says, and how much there is; the last goes to a pawnbroker.
const SPOTS: [(Does, &str, [f32; 2]); 3] = [
    (Does::Coffee, "E  SEARCH THE KITCHEN DRAWERS", [5.0, 30.0]),
    (Does::Bed, "E  LOOK UNDER THE MATTRESS", [10.0, 40.0]),
    (Does::Wardrobe, "E  SEARCH THE WARDROBE", [15.0, 50.0]),
];
const HEIRLOOMS: [&str; 4] = ["Old necklace", "Silver spoons", "Pocket watch", "Wedding china"];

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
    /// What was done to each home, by its id.
    homes: BTreeMap<String, Kept>,
    #[serde(skip)]
    now: Now,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The day of the last theft, and what was searched then.
    day: u32,
    searched: [bool; SPOTS.len()],
    lock: Lock,
}
#[derive(Debug, Default)]
struct Now {
    /// The home the player is at, among those of strangers.
    home: usize,
    /// Its own people hold its door open.
    ajar: bool,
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

impl Stranger {
    fn home(&self) -> &'static House {
        house::strangers().nth(self.now.home).expect("it stands there")
    }
    fn kept(&mut self) -> &mut Kept {
        self.homes.entry(self.home().id.into()).or_default()
    }
    /// Whether the door of a flat lets everybody in who comes to it.
    pub fn opens(&self, id: &str) -> bool {
        self.homes.get(id).is_some_and(|k| k.lock != Lock::Shut) || self.now.ajar && self.home().id == id
    }
}
/// How far somebody is from its door; nobody is near on another storey.
fn far_from(h: &House, at: Vec3) -> f32 {
    let far = h.at(0.0, 0.0).distance(flat(at));
    if h.upstairs() && (at.y - h.floor).abs() > 2.5 { far + 200.0 } else { far }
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
    (mut lifts, rooms): (ResMut<Lifts>, Res<Rooms>),
    player: Query<&Body, With<Player>>,
    people: Query<(&Owner, Has<Dead>)>,
    mut make: MessageWriter<MakePerson>,
    mut restored: MessageReader<Restored>,
) {
    let Ok(me) = player.single() else { return };
    let s = &mut *s;
    let mut near = house::strangers().enumerate().map(|(i, h)| (i, far_from(h, me.at)));
    let first = near.next().expect("there are some");
    let (nearest, _) = near.fold(first, |a, b| if b.1 < a.1 { b } else { a });
    let moved = s.now.job.is_none() && nearest != s.now.home && far_from(s.home(), me.at) > NEAR;
    let h = s.home();
    let far = far_from(h, me.at);
    if far > NEAR && s.homes.get(h.id).is_some_and(|k| k.day != clock.day) {
        s.homes.remove(h.id);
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
                // One who was left upstairs is still there when the player comes back from the street.
                let go = h.at(0.0, 0.0).distance(flat(me.at)) > LEAVES || loaded || moved;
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
    if moved {
        (s.now.home, s.now.due, s.now.dead) = (nearest, 0.0, None);
        return;
    }
    let inside = h.has(me.at);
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
        if h.upstairs() {
            // They come in from the street down there, where nobody looks, and up with the lift.
            let landing = h.at(UP[1].x, UP[1].y);
            let up = Vec3::new(landing.x, h.floor, landing.y);
            let Some(below) = lifts.below(&rooms, up) else { return };
            let entity = commands.spawn_empty().id();
            if lifts.beside(&rooms, me.at).is_some() || !lifts.brings(&rooms, entity, below, up) {
                commands.entity(entity).despawn();
                s.now.due = 1.0;
                return;
            }
            return moves_in(s, &mut make, entity, below, h.inwards(), Mood::Comes);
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
        if inside || far < 8.0 && s.kept().lock != Lock::Shut {
            return;
        }
        let tv = h.things().into_iter().find(|t| t.does == Does::Tv).expect("there is one");
        let (at, yaw) = h.spot(&tv);
        (at, yaw, Mood::Sits)
    };
    let low = if mood == Mood::Sits { h.floor } else { town.solids.ground(at, 1.0, 0.0) };
    moves_in(s, &mut make, commands.spawn_empty().id(), Vec3::new(at.x, low, at.y), yaw, mood);
}
fn moves_in(s: &mut Stranger, make: &mut MessageWriter<MakePerson>, entity: Entity, at: Vec3, yaw: f32, mood: Mood) {
    let seed = 71_993 + s.now.home as u32 * 101 + s.now.count * 13;
    make.write(MakePerson { entity, owner: OWNER, role: Role::Civilian, seed, at, yaw });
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
    let h = s.home();
    let s = &mut *s;
    let (lock, way) = (s.kept().lock, way(h));
    s.now.ajar = false;
    let loud: Vec<Vec3> = alarms.read().filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast)).map(|a| a.at).collect();
    let Ok((me, my, does)) = player.single() else { return };
    let door = h.at(0.0, 0.0);
    let mine = flat(my.at);
    let mut open = lock == Lock::Broken || lock == Lock::Open && mine.distance(door) < 2.2;
    let who = s.now.who.and_then(|w| folk.get_mut(w).ok().map(|f| (w, f)));
    let Some((who, (body, mut act, mut walk, false))) = who else {
        ajar.set_if_neq(economy::Ajar(open && !h.upstairs()));
        return;
    };
    if h.upstairs() && (body.at.y - h.floor).abs() > 2.0 {
        // On the way with the lift, or in the street.
        *walk = Walk::default();
        ajar.set_if_neq(economy::Ajar(false));
        return;
    }
    let at = flat(body.at);
    let far = at.distance(mine);
    let (eye, chest) = (body.at + Vec3::Y * 1.5, my.at + Vec3::Y * 1.2);
    let (inside, within) = (h.has(my.at), h.has(body.at));
    let to = (mine - at).normalize_or_zero();
    let ahead = to.dot(Vec2::new(body.yaw.sin(), body.yaw.cos())) > 0.2;
    let speed = my.velocity.with_y(0.0).length();
    let hears = within && (inside && (far < 1.6 || speed > 2.4 && far < 8.0) || loud.iter().any(|l| l.distance(body.at) < 40.0));
    let kicked = lock == Lock::Broken;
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
            let next = h.at(way[n.step].x, way[n.step].y);
            let unlocks = n.step == DOORSTEP + 1 && n.waits < 1.4;
            if unlocks {
                n.waits += clock.dt;
                face = Some(h.inwards());
            } else if next.distance(at) < 0.35 {
                n.step += 1;
                if n.step == way.len() {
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
    s.now.ajar = open && lock == Lock::Shut;
    ajar.set_if_neq(economy::Ajar(open && !h.upstairs()));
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
    let (h, s) = (s.home(), &mut *s);
    let Ok((me, mut body, act, seated, dead)) = player.single_mut() else { return };
    let my = flat(body.at);
    let far = far_from(h, body.at);
    let calm = !seated && !dead && !theft.busy() && !matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::Flinch);
    if !calm || far > 14.0 || pressed.focus == Focus::Paused {
        if far > 14.0 || !calm {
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
        let kept = *s.kept();
        let task = if kept.lock == Lock::Shut && step.distance(my) < 1.0 && !h.holds(my) {
            let picks = theft.kit.picks > 0;
            let line = if picks { "E  PICK THE LOCK · SOMEBODY LIVES HERE" } else { "E  KICK THE DOOR IN · SOMEBODY LIVES HERE" };
            asks(line).then_some(if picks { Task::Pick } else { Task::Kick })
        } else if h.holds(my) {
            let at = |does| h.things().iter().find(|t| t.does == does).is_some_and(|t| h.reach(t).distance(my) < REACH);
            let spot = (0..SPOTS.len()).find(|i| !kept.searched[*i] && at(SPOTS[*i].0));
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
                    *s.kept() = Kept { day: clock.day, lock: Lock::Open, ..*s.kept() };
                    play("click", 0.8, 1.2);
                }
                Task::Kick => {
                    *s.kept() = Kept { day: clock.day, lock: Lock::Broken, ..*s.kept() };
                    play("crash", 0.6, 1.3);
                    out.crime.write(Crime { kind: CrimeKind::Damage, by: me, victim: None, at: body.at });
                }
                Task::Search(i) => {
                    let kept = s.kept();
                    (kept.searched[i], kept.day) = (true, clock.day);
                    let worth = s.now.dice.between(SPOTS[i].2[0], SPOTS[i].2[1]).round() as i64;
                    if SPOTS[i].0 == Does::Wardrobe {
                        let thing = HEIRLOOMS[s.now.home % HEIRLOOMS.len()];
                        loot.keep(thing, worth);
                        note(format!("{} · A pawnbroker pays {}", thing.to_uppercase(), money::dollars(worth)));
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
        assert_eq!(house::strangers().count(), 8);
        for h in house::strangers() {
            let way = way(h);
            assert!(!h.holds(h.at(way[DOORSTEP].x, way[DOORSTEP].y)) && h.holds(h.at(way[4].x, way[4].y)));
            assert!(SPOTS.iter().all(|p| h.things().iter().any(|t| t.does == p.0)));
            assert!(oc_economy::estate::HOMES.iter().all(|m| m.id != h.id), "nobody sells {}", h.id);
        }
        assert!(WAY[DOORSTEP].x == 0.0 && WAY[DOORSTEP + 1].x == 0.0, "straight through the doorway");
        let (low, high): (f32, f32) = SPOTS.iter().fold((0.0, 0.0), |s, p| (s.0 + p.2[0], s.1 + p.2[1]));
        assert_eq!((low, high), (30.0, 120.0));
    }

    /// From the lift's cabin, through its door, to the flat.
    #[test]
    fn upstairs_they_come_out_of_the_lift() {
        use oc_interiors::{lifts::DEEP, rooms};
        let rooms = rooms::rooms();
        for h in house::strangers().filter(|h| h.upstairs()) {
            let landing = rooms.iter().find(|r| r.kind == rooms::Kind::Landing && r.distance(h.front) < 0.5).unwrap();
            let cabin = landing.at(landing.cabin().unwrap(), landing.depth() - DEEP / 2.0);
            assert!(cabin.distance(h.at(UP[0].x, UP[0].y)) < 0.05, "{}: {cabin}", h.id);
            assert!(landing.holds(h.at(UP[1].x, UP[1].y)) && landing.holds(h.at(UP[2].x, UP[2].y)));
        }
    }

    #[test]
    fn what_was_searched_is_kept_in_a_save() {
        let kept = Kept { day: 4, searched: [true, false, true], lock: Lock::Broken };
        let s = Stranger { homes: [("flat-ibis".to_string(), kept)].into(), ..default() };
        let back: Stranger = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert!(back.homes["flat-ibis"] == kept && back.opens("flat-ibis") && !back.opens("flat-wren"));
    }
}
