//! The shops outside their hours: the front door is locked until somebody picks the lock or breaks the glass, which wakes the alarm,
//! and then there is what they left in the till. From inside every door opens. Hours are the economy's, the doors are in `doors`.
//!
//! Cost: a look at the few dozen doors once per update while the player is on foot; nothing otherwise.

use super::{
    doors::Doors,
    rob::{Robberies, keep_keys},
    rooms::Rooms,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use oc_economy::{
    places::{facing, flat},
    shops::{self, SHOPS, Shop},
    wants as economy,
};
use oc_interiors::{Room, doors::Door};
use oc_theft::{
    Dice,
    games::{Ease, Game, Keys, Word},
    plugin::{LockWork, Theft},
    wants::{Easier, Gear, Rehearsal, Working},
};
use std::collections::HashMap;

/// Below the staff's door and the safe, which stand in the same rooms.
const RANK: u8 = 19;
const REACH: f32 = 1.3;
/// Seconds of ringing until the police know.
const RINGS: f32 = 12.0;
const EMPTIES: f32 = 1.0;
/// So much of what a stickup brings is left in the till over night.
const LEFT: f32 = 0.4;

pub struct ClosedJoin;
impl Plugin for ClosedJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Closed>()
            .add_systems(Update, hold.after(Phase::Input).before(Phase::Think))
            .add_systems(Update, (opens, work).chain().in_set(Phase::Think).after(LockWork).run_if(resource_exists::<Town>));
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Entry {
    pub smashed: bool,
    emptied: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Task {
    Pick(usize),
    Till(usize),
}
#[derive(Resource, Debug, Default)]
pub struct Closed {
    /// The rooms somebody broke into since they shut.
    entered: HashMap<usize, Entry>,
    job: Option<(Task, Game)>,
    fresh: bool,
    dice: Dice,
    /// The alarm: how long it still rings unheard, and where.
    rings: Option<(f32, Vec3)>,
}

/// The shops whose counters stand in a room.
pub fn shops_in(room: &Room) -> impl Iterator<Item = &'static Shop> + '_ {
    SHOPS.iter().filter(|s| room.holds(s.counter))
}
/// When it opens again, when nobody serves in this room now.
fn shut_until(room: &Room, hour: f32) -> Option<f32> {
    let mut all = shops_in(room).peekable();
    all.peek()?;
    let mut from = None;
    for shop in all {
        if shop.open(hour) {
            return None;
        }
        from.get_or_insert(shop.kind.hours().0);
    }
    from
}

impl Closed {
    /// Whether the front door of a room is locked. Where the story leads through it, somebody has left it open.
    pub fn locked(&self, i: usize, room: &Room, hour: f32, goals: &[Vec2]) -> bool {
        shut_until(room, hour).is_some() && !self.entered.contains_key(&i) && !goals.iter().any(|g| room.holds(*g))
    }
    /// Somebody has opened the lock of this room without a sound.
    pub fn pick(&mut self, room: usize) {
        self.entered.entry(room).or_default();
    }
    pub fn smashed(&self, room: usize) -> bool {
        self.entered.get(&room).is_some_and(|e| e.smashed)
    }
}

/// The marks of the running mission.
#[derive(SystemParam)]
pub struct Goals<'w> {
    rings: Option<Res<'w, oc_missions::wants::Rings>>,
}
impl Goals<'_> {
    pub fn all(&self) -> Vec<Vec2> {
        self.rings.iter().flat_map(|r| &r.0).map(|r| flat(r.at)).collect()
    }
}

fn hold(mut pressed: ResMut<Pressed>, menu: Res<Menu>, mut s: ResMut<Closed>, mut ours: Local<bool>) {
    let works = s.job.is_some();
    if (works || *ours) && !keep_keys(&mut pressed, &menu, works, &mut ours) {
        s.job = None;
    }
}

/// In the morning the glass is whole again; and the alarm calls the police.
fn opens(
    (clock, rooms): (Res<Clock>, Res<Rooms>),
    mut s: ResMut<Closed>,
    mut restored: MessageReader<Restored>,
    player: Query<Entity, With<Player>>,
    mut calls: MessageWriter<economy::Witnessed>,
) {
    if restored.read().count() > 0 {
        *s = Closed::default();
    }
    if !s.entered.is_empty() {
        s.entered.retain(|i, _| shut_until(&rooms.0[*i], clock.hour).is_some());
    }
    if let Some((left, at)) = s.rings {
        s.rings = (left > clock.dt).then_some((left - clock.dt, at));
        if s.rings.is_none()
            && let Ok(by) = player.single()
        {
            let crime = Crime { kind: CrimeKind::Burglary, by, victim: None, at };
            calls.write(economy::Witnessed { who: by, crime, calls_in_seconds: 0.0 });
        }
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    notice: MessageWriter<'w, Notice>,
    sound: MessageWriter<'w, PlaySound>,
    pay: MessageWriter<'w, Pay>,
    takings: MessageWriter<'w, economy::Takings>,
    crime: MessageWriter<'w, Crime>,
}
type Hero = (Entity, &'static mut Body, &'static Act, Has<Seated>, Has<Dead>);

/// The locked door that somebody stands before, outside.
fn before(doors: &Doors, at: Vec3) -> Option<&Door> {
    // A home's street door belongs to no room: the shut lock and glass are the interiors' only.
    doors.all().find(|d| {
        if d.is_street() {
            return false;
        }
        let p = d.from(flat(at));
        (at.y - d.low).abs() < 1.2 && p.x.abs() < d.half + 0.3 && (0.0..REACH).contains(&p.y)
    })
}

/// The lock, the glass and the till.
#[allow(clippy::too_many_arguments)]
fn work(
    (clock, easier, script): (Res<Clock>, Res<Easier>, Res<Rehearsal>),
    (rooms, doors, goals): (Res<Rooms>, Res<Doors>, Goals),
    (mut s, mut theft, rob): (ResMut<Closed>, ResMut<Theft>, Res<Robberies>),
    (mut pressed, menu, mut prompt): (ResMut<Pressed>, Res<Menu>, ResMut<Prompt>),
    mut working: ResMut<Working>,
    mut player: Query<Hero, With<Player>>,
    mut out: Out,
) {
    let Ok((me, mut body, act, seated, dead)) = player.single_mut() else { return };
    let calm = !seated && !dead && !theft.busy() && !rob.busy() && !matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::Flinch);
    if !calm {
        return leave(&mut s, &mut pressed);
    }
    if pressed.focus == Focus::Paused {
        return;
    }
    let s = &mut *s;
    let my = flat(body.at);
    let hold_down = [Action::Jump, Action::Fire, Action::Handbrake].iter().any(|a| pressed.is(*a));
    s.fresh |= !hold_down;
    if s.job.is_none() {
        if !menu.owner.is_empty() {
            return;
        }
        if s.dice.0 == 0 {
            s.dice = Dice((clock.seconds * 1000.0) as u32 | 1);
        }
        let mut asks = |line: &str| {
            prompt.offer(RANK, line);
            pressed.takes(Action::Interact, &prompt, line)
        };
        let mut begin = None;
        let locked = |d: &&Door| s.locked(d.room, &rooms.0[d.room], clock.hour, &goals.all());
        if let Some(door) = before(&doors, body.at).filter(locked) {
            let until = shops::clock(shut_until(&rooms.0[door.room], clock.hour).unwrap_or_default());
            let picks = theft.kit.picks > 0;
            let what = if picks { "PICK THE LOCK" } else { "BREAK THE GLASS" };
            if !asks(&format!("E  {what} · CLOSED UNTIL {until}")) {
                return;
            }
            out.crime.write(Crime { kind: CrimeKind::Burglary, by: me, victim: None, at: body.at });
            if picks {
                begin = Some((Task::Pick(door.room), Game::pick(&mut s.dice, 2)));
            } else {
                let at = Vec3::new(door.middle.x, door.low + 1.0, door.middle.y);
                s.entered.insert(door.room, Entry { smashed: true, emptied: false });
                s.rings = Some((RINGS, at));
                body.yaw = facing(my, door.middle);
                out.sound.write(PlaySound { name: "glass".into(), at: Some(at), volume: 1.0, pitch: 0.8 });
                out.crime.write(Crime { kind: CrimeKind::Damage, by: me, victim: None, at: body.at });
                out.notice.write(Notice { text: "THE ALARM RINGS".into(), big: false, answer: true });
            }
        } else if let Some((&i, _)) = s.entered.iter().find(|(i, e)| !e.emptied && rooms.0[**i].holds(my)) {
            let at_till = shops_in(&rooms.0[i]).any(|c| c.counter.distance(my) < shops::REACH);
            if at_till && asks("E  EMPTY THE TILL") {
                begin = Some((Task::Till(i), Game::Timed { done: 0.0, all: EMPTIES }));
            }
        }
        let Some((task, game)) = begin else { return };
        let game = if easier.0 == Ease::Hold { game.held() } else { game };
        (s.job, s.fresh) = (Some((task, game)), false);
        pressed.focus = Focus::Play;
        pressed.just.clear();
    }
    if [Action::Interact, Action::EnterCar, Action::Back].iter().any(|a| pressed.now(*a)) {
        return leave(s, &mut pressed);
    }
    let Some((task, game)) = &mut s.job else { return };
    let task = *task;
    let (title, look) = match task {
        Task::Pick(i) => {
            ("THE DOOR", doors.all().filter(|d| d.room == i).map(|d| d.middle).min_by(|a, b| a.distance(my).total_cmp(&b.distance(my))))
        }
        Task::Till(i) => ("THE TILL", shops_in(&rooms.0[i]).map(|c| c.keeper).next()),
    };
    let turn = (facing(my, look.unwrap_or(my + Vec2::Y)) - body.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
    body.yaw += (turn - std::f32::consts::PI) * (8.0 * clock.dt).min(1.0);
    let hands = body.at + Vec3::Y + Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()) * 0.5;
    let mut play = |name: &str, volume: f32, pitch: f32| {
        out.sound.write(PlaySound { name: name.into(), at: Some(hands), volume, pitch });
    };
    let keys = match script.0 {
        Some(_) => game.answer(),
        None => Keys { x: pressed.step.x, y: pressed.step.y, hold: hold_down && s.fresh },
    };
    let wide = theft.kit.hand() * if easier.0 == Ease::Wide { 2.0 } else { 1.0 };
    let word = game.step(keys, clock.dt, wide, &mut s.dice);
    match word {
        Word::Works => {
            let hint = format!("{} · {{interact}}: leave it", game.hint());
            let gear = matches!(task, Task::Pick(_)).then_some(Gear::Pick);
            *working = Working { title: title.into(), hint, parts: game.picture(), gear, ..default() };
        }
        Word::Slip | Word::Twist => {
            s.fresh = false;
            play("click", 0.7, 0.5);
            if word == Word::Twist && matches!(task, Task::Pick(_)) && theft.kit.twist() && theft.kit.picks == 0 {
                leave(s, &mut pressed);
            }
        }
        Word::Done => {
            leave(s, &mut pressed);
            pressed.down.clear();
            match task {
                Task::Pick(i) => {
                    s.entered.insert(i, Entry::default());
                    play("click", 0.8, 1.2);
                }
                Task::Till(i) => {
                    s.entered.entry(i).or_default().emptied = true;
                    let Some(shop) = shops_in(&rooms.0[i]).next() else { return };
                    let (low, high) = shop.kind.till().payout;
                    let amount = (s.dice.between(low, high) * LEFT).round() as i64;
                    out.takings.write(economy::Takings(amount));
                    out.pay.write(Pay { amount, why: format!("The till of {}", shop.name) });
                    play("till", 0.9, 1.0);
                }
            }
        }
    }
}

fn leave(s: &mut Closed, pressed: &mut Pressed) {
    if s.job.take().is_some() && pressed.focus == Focus::Play {
        pressed.focus = Focus::Game;
        pressed.just.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_interiors::doors::doors;

    /// A shop is locked outside its hours, a stairwell and a petrol station never, and not where a mission goes.
    #[test]
    fn shops_lock_outside_their_hours() {
        let (rooms, mut s) = (Rooms::default().0, Closed::default());
        let find = |name: &str| rooms.iter().position(|r| r.name == name).unwrap();
        let bank = find("bank-1");
        assert!(!s.locked(bank, &rooms[bank], 12.0, &[]));
        assert!(s.locked(bank, &rooms[bank], 3.0, &[]) && shut_until(&rooms[bank], 3.0) == Some(9.0));
        let inside = (rooms[bank].low + rooms[bank].high) / 2.0;
        assert!(!s.locked(bank, &rooms[bank], 3.0, &[inside]));
        s.entered.insert(bank, Entry::default());
        assert!(!s.locked(bank, &rooms[bank], 3.0, &[]));
        let police = find("police");
        assert!((0..24).all(|h| !s.locked(police, &rooms[police], h as f32, &[])));
    }

    /// Who breaks the glass can: every door that locks has some.
    #[test]
    fn every_locked_door_has_glass() {
        let rooms = Rooms::default().0;
        let all: Vec<Door> = doors(&rooms).into_iter().filter(|d| shut_until(&rooms[d.room], 3.0).is_some()).collect();
        assert!(all.len() > 15, "{}", all.len());
        assert!(all.iter().all(|d| d.boxes().iter().any(|b| b.3)));
    }
}
