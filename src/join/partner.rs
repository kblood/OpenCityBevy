//! A friend who comes along: rung from the phone, they walk up to the player, follow on foot, get into whatever the player drives
//! when a seat is free, fight whoever fights the player, keep a look-out while the player works at a lock, and go home again. Hurt
//! badly they go down, and the player can help them up. Nobody but a friend: they are of no mission, and leave when one begins.
//!
//! Cost: one person who finds their way like an officer; a few searches a second at most, and nothing while they are at home.

use super::{lifts::Lifts, rob::clear, rooms::Rooms};
use crate::doors::Entering;
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::World as Solids;
use oc_contract::*;
use oc_economy::places::{facing, flat};
use oc_missions::wants::{AppOpened, PhoneApp, PhoneApps, Step};
use oc_police::{Plan, nav};
use oc_theft::{Dice, wants::Working};
use oc_vehicles::facts;
use serde::{Deserialize, Serialize};

const OWNER: &str = "partner";
const APP: &str = "partner";
/// Above a chat with whoever passes, below what one does at a place; only when the player looks at them.
const RANK: u8 = 2;
const HELP_RANK: u8 = 18;
const TALKS: f32 = 3.8;
const REACH: f32 = 2.4;
/// How far behind the player they walk, and when they set off again.
const KEEPS: f32 = 2.2;
const SETS_OFF: f32 = 3.4;
/// They get in from here.
const AT_CAR: f32 = 5.0;
/// Farther than that they have lost the player, and turn up again where nobody looks.
const LOST: f32 = 70.0;
/// Where they come from: near enough for a way to be found.
const COMES: [f32; 2] = [17.0, 28.0];
const LEAVES: f32 = 55.0;
const DOWN_AT: f32 = 30.0;
const HELPS: f32 = 2.5;
/// Seconds they lie there until somebody fetches them.
const LIES: f32 = 60.0;
const GRUDGE: f64 = 14.0;
const SHOT_EVERY: f32 = 0.9;
const SHOOTS: f32 = 32.0;
const GUN: &str = "pistol";
/// Seconds between two warnings of the look-out.
const WARNS: f64 = 14.0;

/// The player stands near and turned towards them.
fn looks_at(me: &Body, them: Vec3) -> bool {
    let to = them - me.at;
    let ahead = to.x * me.yaw.sin() + to.z * me.yaw.cos();
    to.length() < TALKS && ahead > to.length() * 0.8
}

struct Friend {
    name: &'static str,
    seed: u32,
    about: &'static str,
    /// How well they shoot.
    skill: f32,
    /// How far they see trouble coming.
    eyes: f32,
    /// Health they can take.
    full: f32,
}
const FRIENDS: [Friend; 3] = [
    Friend { name: "Max", seed: 40_011, about: "Shoots straight.", skill: 0.75, eyes: 35.0, full: 120.0 },
    Friend { name: "Robin", seed: 40_122, about: "Sees trouble before it sees you.", skill: 0.5, eyes: 75.0, full: 110.0 },
    Friend { name: "Kim", seed: 40_233, about: "Takes a lot before going down.", skill: 0.55, eyes: 35.0, full: 200.0 },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Order {
    #[default]
    Follow,
    Wait,
    /// On the way home.
    Leave,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Bond {
    /// How close they are, from what they went through together.
    points: i32,
    /// Hours of the game until they come again.
    away: f64,
}

#[derive(Resource, Default)]
pub struct Partner {
    bonds: [Bond; FRIENDS.len()],
    now: Option<Now>,
    /// Somebody was rung and looks for a place to come from.
    coming: Option<usize>,
    chosen: usize,
    dice: Dice,
}
struct Now {
    who: Entity,
    friend: usize,
    order: Order,
    walker: nav::Walker,
    walks: bool,
    /// Asked for a seat: when, and which.
    asked: f64,
    seat: u8,
    foe: Option<(Entity, f64)>,
    armed: bool,
    shot: f32,
    /// Seconds on the ground, and how long the player has been helping.
    down: Option<(f32, Option<f32>)>,
    warned: f64,
    lost: f32,
    since: f64,
    rode: bool,
}
impl Now {
    fn new(who: Entity, friend: usize, now: f64) -> Now {
        Now {
            who,
            friend,
            order: Order::Follow,
            walker: default(),
            walks: true,
            asked: 0.0,
            seat: 1,
            foe: None,
            armed: false,
            shot: 0.5,
            down: None,
            warned: 0.0,
            lost: 0.0,
            since: now,
            rode: false,
        }
    }
}
impl Partner {
    /// The friend who is there, for play scripts.
    pub fn who(&self) -> Option<Entity> {
        self.now.as_ref().map(|n| n.who)
    }
    /// Whoever comes along with the player right now, and has nothing else to do.
    pub fn follows(&self) -> Option<Entity> {
        self.now.as_ref().filter(|n| n.order == Order::Follow && n.down.is_none() && n.foe.is_none()).map(|n| n.who)
    }
    fn bond(&mut self, friend: usize, more: i32) {
        let points = &mut self.bonds[friend].points;
        *points = (*points + more).clamp(-20, 100);
    }
}
fn hours(clock: &Clock) -> f64 {
    clock.day as f64 * 24.0 + clock.hour as f64
}

pub struct PartnerJoin;
impl Plugin for PartnerJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Partner>()
            .add_systems(
                Update,
                (load, menu, comes, grudges, minds, looks_out).chain().in_set(Phase::Think).run_if(resource_exists::<Town>),
            )
            .add_systems(Update, (row, save).in_set(Phase::Show));
    }
}

// ---- the phone and the talk ---------------------------------------------------------------------------------------------

fn row(p: Res<Partner>, mut phone: ResMut<PhoneApps>) {
    let right = match (&p.now, p.coming) {
        (Some(n), _) if n.order != Order::Leave => format!("{} is here", FRIENDS[n.friend].name),
        (_, Some(i)) => format!("{} is coming", FRIENDS[i].name),
        _ => String::new(),
    };
    let row = PhoneApp {
        id: APP.into(),
        name: "Friends".into(),
        right,
        note: "Somebody to come along, and what they should do.".into(),
        why: None,
    };
    match phone.0.iter().position(|r| r.id == APP) {
        Some(i) if phone.0[i] == row => {}
        Some(i) => phone.0[i] = row,
        None => phone.0.push(row),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Ring(usize),
    Order(Order),
}

fn rows(p: &Partner, story: bool, hour: f64) -> Vec<(Pick, MenuRow, String)> {
    let row = |pick, text: String, right: String, why: Option<&str>, note: &str| {
        (pick, MenuRow { text, right, greyed: why.is_some() }, why.unwrap_or(note).to_string())
    };
    if let Some(n) = p.now.as_ref().filter(|n| n.order != Order::Leave) {
        let is = |o: Order| if n.order == o { "now".to_string() } else { String::new() };
        return vec![
            row(Pick::Order(Order::Follow), "Come with me".into(), is(Order::Follow), None, "On foot, and into whatever you drive."),
            row(Pick::Order(Order::Wait), "Wait here".into(), is(Order::Wait), None, "Stays, and keeps an eye open."),
            row(Pick::Order(Order::Leave), "Go home".into(), String::new(), None, "Thanks for the help."),
        ];
    }
    let one = |(i, f): (usize, &Friend)| {
        let bond = &p.bonds[i];
        let why = match () {
            _ if story => Some("Not while you are on a job."),
            _ if p.coming.is_some() || p.now.is_some() => Some("Somebody is on the way."),
            _ if bond.away > hour => Some("In hospital. Try tomorrow."),
            _ => None,
        };
        let right = if bond.points >= 30 {
            "close"
        } else if bond.points >= 10 {
            "good friend"
        } else {
            ""
        };
        row(Pick::Ring(i), format!("Ring {}", f.name), right.into(), why, f.about)
    };
    FRIENDS.iter().enumerate().map(one).collect()
}

#[derive(SystemParam)]
struct Desk<'w, 's> {
    menu: ResMut<'w, Menu>,
    pressed: ResMut<'w, Pressed>,
    prompt: ResMut<'w, Prompt>,
    opened: MessageReader<'w, 's, AppOpened>,
    say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
}
impl Desk<'_, '_> {
    fn click(&mut self, name: &str) {
        self.sound.write(PlaySound { name: name.into(), at: None, volume: 0.5, pitch: 1.0 });
    }
}
fn say(out: &mut MessageWriter<Say>, friend: usize, text: &str) {
    out.write(Say { who: FRIENDS[friend].name.into(), text: text.into(), seconds: 2.8, kind: Spoken::Street });
}

fn menu(
    mut p: ResMut<Partner>,
    (clock, step, wanted, held): (Res<Clock>, Res<Step>, Res<Wanted>, Res<Held>),
    mut desk: Desk,
    player: Query<(&Body, Has<Seated>, Has<Dead>), With<Player>>,
    folk: Query<&Body, Without<Player>>,
) {
    let from_phone = desk.opened.read().filter(|o| o.id == APP).count() > 0;
    let Ok((me, seated, dead)) = player.single() else { return };
    let ours = desk.menu.owner == OWNER;
    if !ours {
        let near = p.now.as_ref().is_some_and(|n| {
            n.order != Order::Leave && n.down.is_none() && n.foe.is_none() && folk.get(n.who).is_ok_and(|b| looks_at(me, b.at))
        });
        let calm = !seated && !held.aiming && wanted.stars == 0 && desk.menu.owner.is_empty() && desk.pressed.focus == Focus::Game;
        let mut talks = false;
        if let Some(n) = p.now.as_ref().filter(|_| near && calm && me.velocity.length() < 0.9) {
            let line = format!("E  TALK TO {}", FRIENDS[n.friend].name.to_uppercase());
            desk.prompt.offer(RANK, line.clone());
            talks = desk.pressed.takes(Action::Interact, &desk.prompt, &line);
        }
        if dead || !(from_phone || talks) {
            return;
        }
        p.chosen = 0;
        desk.pressed.focus = Focus::Menu;
        desk.pressed.just.clear();
    }
    let rows = rows(&p, !step.mission.is_empty(), hours(&clock));
    let mut chosen = if ours { desk.menu.chosen.min(rows.len() - 1) } else { p.chosen };
    let by = usize::from(desk.pressed.now(Action::Down)) + (rows.len() - 1) * usize::from(desk.pressed.now(Action::Up));
    if by > 0 {
        chosen = (chosen + by) % rows.len();
        desk.click("menu-move");
    }
    let mut over = dead || desk.pressed.now(Action::Back);
    if ours && desk.pressed.now(Action::Accept) {
        let (pick, row, _) = &rows[chosen];
        if row.greyed {
            desk.click("menu-denied");
        } else {
            desk.click("menu-choose");
            over = true;
            match *pick {
                Pick::Ring(i) => {
                    p.coming = Some(i);
                    say(&mut desk.say, i, "Stay where you are. I'll come to you.");
                }
                Pick::Order(o) => {
                    if let Some(n) = &mut p.now {
                        (n.order, n.walks) = (o, true);
                        let text = match o {
                            Order::Follow => "Right behind you.",
                            Order::Wait => "I'll be here.",
                            Order::Leave => "Ring me when you need me.",
                        };
                        say(&mut desk.say, n.friend, text);
                    }
                }
            }
        }
    }
    if over {
        *desk.menu = Menu::default();
        desk.pressed.focus = Focus::Game;
        desk.pressed.just.clear();
        return;
    }
    let note = rows[chosen].2.clone();
    let rows = rows.into_iter().map(|r| r.1).collect();
    *desk.menu = Menu { owner: OWNER.into(), title: "Friends".into(), rows, chosen, note, beside: false };
}

// ---- coming and going ---------------------------------------------------------------------------------------------------

/// Whether the picture shows somebody who stands there.
fn seen(town: &Town, view: &View, at: Vec3) -> bool {
    let to = at + Vec3::Y * 1.2 - view.eye;
    to.length() < 110.0 && view.forward.dot(to.normalize_or_zero()) > 0.35 && clear(town, view.eye, at + Vec3::Y * 1.2)
}

/// A place near the player that nobody sees, from which one can walk to them. One try at a time.
fn place(town: &Town, view: &View, me: Vec3, cars: &[Plan], dice: &mut Dice) -> Option<Vec3> {
    let (angle, far) = (dice.between(0.0, std::f32::consts::TAU), dice.between(COMES[0], COMES[1]));
    let p = flat(me) + Vec2::from_angle(angle) * far;
    let world: &Solids = &town.solids;
    let at = Vec3::new(p.x, world.ground(p, me.y + 1.0, me.y), p.y);
    if (at.y - me.y).abs() > 1.5 || !nav::stands(world, at.y, p, cars) || seen(town, view, at) {
        return None;
    }
    let way = nav::find(world, me, p, cars);
    way.last().is_some_and(|q| q.distance(p) < 1.0).then_some(at)
}

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Vehicle, Has<OffRoad>)>;
fn plans(cars: &Cars, at: Vec3) -> Vec<Plan> {
    let near = cars.iter().filter(|(_, b, ..)| b.at.distance_squared(at) < 40.0 * 40.0);
    near.map(|(_, b, ..)| Plan { at: flat(b.at), yaw: b.yaw, half: Vec2::new(b.half.x, b.half.z) }).collect()
}

/// Whoever was rung comes round a corner; whoever lost the player does too; and at home they are gone.
fn comes(
    mut commands: Commands,
    mut p: ResMut<Partner>,
    (town, clock, view, step): (Res<Town>, Res<Clock>, Res<View>, Res<Step>),
    player: Query<(&Body, Option<&Seated>, Has<Dead>), With<Player>>,
    folk: Query<(&Body, &Owner, Has<Dead>, Has<Seated>), (With<Person>, Without<Player>)>,
    cars: Cars,
    (mut make, mut teleport, mut talk): (MessageWriter<MakePerson>, MessageWriter<Teleport>, MessageWriter<Say>),
    mut get_out: MessageWriter<GetOut>,
    (mut lifts, rooms): (ResMut<Lifts>, Res<Rooms>),
) {
    let Ok((me, seated, dead)) = player.single() else { return };
    let p = &mut *p;
    if p.dice.0 == 0 {
        p.dice = Dice((clock.seconds * 1000.0) as u32 | 1);
    }
    let speed = seated.and_then(|s| cars.get(s.car).ok()).map_or(me.velocity, |c| c.1.velocity).length();
    if let Some(i) = p.coming.filter(|_| p.now.is_none() && !dead && speed < 4.0) {
        if !step.mission.is_empty() {
            p.coming = None;
            return;
        }
        if let Some(at) = place(&town, &view, me.at, &plans(&cars, me.at), &mut p.dice) {
            let who = commands.spawn_empty().id();
            let yaw = facing(flat(at), flat(me.at));
            make.write(MakePerson { entity: who, owner: OWNER, role: Role::Story, seed: FRIENDS[i].seed, at, yaw });
            (p.now, p.coming) = (Some(Now::new(who, i, clock.seconds)), None);
        }
        return;
    }
    let Some(n) = &mut p.now else { return };
    let (body, owner, gone, rides) = match folk.get(n.who) {
        Ok(f) => f,
        Err(_) => {
            // Core makes them in a step or two; or somebody took them away.
            if commands.get_entity(n.who).is_err() || clock.seconds - n.since > 5.0 {
                p.now = None;
            }
            return;
        }
    };
    if !step.mission.is_empty() && n.order != Order::Leave {
        n.order = Order::Leave;
        say(&mut talk, n.friend, "This one is yours. Ring me when it's over.");
    }
    if gone {
        let friend = n.friend;
        p.bonds[friend].away = hours(&clock) + 24.0;
        p.bond(friend, -3);
        commands.entity(p.now.take().expect("they were there").who).try_insert(Owner("core"));
        return;
    }
    let far = body.at.distance(me.at);
    if n.order == Order::Leave {
        if rides {
            if clock.seconds - n.asked > 1.0 {
                n.asked = clock.seconds;
                get_out.write(GetOut { who: n.who, dive: false });
            }
        } else if (far > LEAVES || far > 14.0 && !seen(&town, &view, body.at)) && owner.0 == OWNER {
            commands.entity(n.who).despawn();
            p.now = None;
        }
        return;
    }
    // They lost each other: they come after, and are there again when the player has stopped somewhere.
    let astray = far > LOST || (body.at.y - me.at.y).abs() > 6.0;
    n.lost = if n.order == Order::Follow && astray && !rides && n.down.is_none() { n.lost + clock.dt } else { 0.0 };
    if n.lost > 3.0 && !dead && (body.at.y - me.at.y).abs() > 6.0 && lifts.brings(&rooms, n.who, body.at, me.at) {
        // A minute, if need be: the towers are high.
        (n.lost, n.walker) = (-25.0, default());
        return;
    }
    if n.lost > 4.0
        && speed < 4.0
        && !dead
        && !seen(&town, &view, body.at)
        && let Some(at) = place(&town, &view, me.at, &plans(&cars, me.at), &mut p.dice)
    {
        teleport.write(Teleport { who: n.who, at, yaw: facing(flat(at), flat(me.at)) });
        (n.lost, n.walker) = (0.0, default());
        say(&mut talk, n.friend, "There you are. I had to take a cab.");
    }
}

// ---- what they do -------------------------------------------------------------------------------------------------------

type Folk<'w, 's> = Query<
    'w,
    's,
    (&'static Body, &'static mut Act, &'static mut Walk, &'static mut Health, Option<&'static Seated>, Has<Dead>, Has<Entering>),
    Without<Player>,
>;

/// Who hurts or shoots at one of the two is the enemy of both.
fn grudges(
    mut p: ResMut<Partner>,
    clock: Res<Clock>,
    (mut hurt, mut fired): (MessageReader<Hurt>, MessageReader<Fired>),
    player: Query<(Entity, &Body), With<Player>>,
    folk: Query<(&Person, &Body), (Without<Player>, Without<Dead>)>,
    mut talk: MessageWriter<Say>,
) {
    let (Ok((me, my)), Some(n)) = (player.single(), &mut p.now) else {
        hurt.clear();
        fired.clear();
        return;
    };
    let friend = n.who;
    let mut foe = None;
    for h in hurt.read() {
        let Some(by) = h.by else { continue };
        match (by, h.who) {
            (by, who) if by == me && who == friend => say(&mut talk, n.friend, "Hey! It's me!"),
            // Whom the player fights, unless it is somebody who only stands there.
            (by, who) if by == me && folk.get(who).is_ok_and(|(p, _)| p.role == Role::Criminal) => foe = Some(who),
            (by, who) if (who == me || who == friend) && by != friend && folk.contains(by) => foe = Some(by),
            _ => {}
        }
    }
    let theirs = folk.get(friend).map(|(_, b)| b.at).unwrap_or(my.at);
    for f in fired.read().filter(|f| f.by != me && f.by != friend && folk.contains(f.by)) {
        let way = (f.to - f.from).normalize_or_zero();
        let near = |at: Vec3| {
            let to = at + Vec3::Y - f.from;
            let along = to.dot(way);
            along > 0.0 && along < f.from.distance(f.to) + 2.0 && (to - way * along).length() < 1.6
        };
        if near(my.at) || near(theirs) {
            foe = Some(f.by);
        }
    }
    if let Some(foe) = foe {
        n.foe = Some((foe, clock.seconds + GRUDGE));
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    say: MessageWriter<'w, Say>,
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    give: MessageWriter<'w, GiveWeapon>,
    take: MessageWriter<'w, TakeWeapon>,
    attack: MessageWriter<'w, Attack>,
}

/// The next seat of a vehicle that is free, beginning at `from`; never the one of whoever steers.
fn free_seat(v: &Vehicle, off_road: bool, from: u8) -> Option<u8> {
    let seats = if off_road { 4 } else { facts::of(&v.model).seats.len().min(4) } as u8;
    if v.pedalled() || v.shape <= 0.0 {
        return None;
    }
    (0..seats).map(|k| (from + k) % seats.max(1)).find(|s| *s > 0 && v.seats[*s as usize].is_none())
}

fn minds(
    mut p: ResMut<Partner>,
    (town, clock): (Res<Town>, Res<Clock>),
    (mut pressed, mut prompt): (ResMut<Pressed>, ResMut<Prompt>),
    player: Query<(Entity, &Body, Option<&Seated>, Has<Dead>), With<Player>>,
    mut folk: Folk,
    cars: Cars,
    mut commands: Commands,
    mut out: Out,
    (lifts, rooms): (Res<Lifts>, Res<Rooms>),
) {
    let Ok((_, my, my_seat, dead)) = player.single() else { return };
    let p = &mut *p;
    let Some(n) = &mut p.now else { return };
    let now = clock.seconds;
    let foe = n.foe.filter(|f| now < f.1).and_then(|(f, _)| {
        let (b, act, .., gone, _) = folk.get(f).ok()?;
        let over = gone || matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp) || b.at.distance(my.at) > 60.0;
        (!over).then_some(b.at + Vec3::Y * 1.2)
    });
    if foe.is_none() && n.foe.take().is_some() && !dead {
        // They came through it together.
        p.bonds[n.friend].points = (p.bonds[n.friend].points + 1).min(100);
    }
    let Ok((body, mut act, mut walk, mut health, seated, gone, enters)) = folk.get_mut(n.who) else { return };
    if gone || enters || matches!(*act, Act::GetIn | Act::GetOut) {
        return;
    }
    let f = &FRIENDS[n.friend];
    if health.full != f.full {
        (health.full, health.now) = (f.full, f.full);
    }
    let (at, mine) = (flat(body.at), flat(my.at));
    let far = at.distance(mine);

    // ---- on the ground
    if n.down.is_none() && health.now < DOWN_AT && seated.is_none() {
        n.down = Some((0.0, None));
        say(&mut out.say, n.friend, "I'm hit! Help me up!");
    }
    if let Some((lies, helps)) = &mut n.down {
        *lies += clock.dt;
        *walk = Walk::default();
        act.set_if_neq(Act::Limp);
        let near = body.at.distance(my.at) < REACH && my_seat.is_none() && !dead;
        let line = format!("E  HELP {} UP", f.name.to_uppercase());
        if near && helps.is_none() {
            prompt.offer(HELP_RANK, line.clone());
            if pressed.takes(Action::Interact, &prompt, &line) {
                *helps = Some(0.0);
            }
        }
        *helps = helps.filter(|_| near).map(|h| h + clock.dt);
        if helps.is_some_and(|h| h > HELPS) {
            n.down = None;
            health.now = f.full * 0.6;
            *act = Act::Move;
            say(&mut out.say, n.friend, "Thanks. I owe you one.");
            p.bond(p.now.as_ref().map_or(0, |n| n.friend), 5);
        } else if *lies > LIES {
            // An ambulance took them, and they remember who did not come.
            let friend = n.friend;
            p.bonds[friend].away = hours(&clock) + 24.0;
            p.bond(friend, -5);
            commands.entity(p.now.take().expect("they lie there").who).despawn();
        }
        return;
    }
    // Between fights they get their breath back.
    if foe.is_none() {
        health.now = (health.now + 2.0 * clock.dt).min(health.full);
    }

    // ---- the gun
    if foe.is_some() && !n.armed {
        n.armed = true;
        out.give.write(GiveWeapon { who: n.who, weapon: GUN.into(), rounds: 72 });
    } else if foe.is_none() && std::mem::take(&mut n.armed) {
        out.take.write(TakeWeapon { who: n.who, weapon: GUN });
    }

    // ---- with the player in the car: whoever shoots at it is answered by `fight::fire_back`
    let follows = n.order == Order::Follow;
    if let Some(s) = seated {
        n.rode = true;
        let same = my_seat.is_some_and(|m| m.car == s.car);
        let slow = cars.get(s.car).is_ok_and(|c| c.1.velocity.length() < 2.5);
        if (!same || !follows) && slow && now - n.asked > 1.0 {
            n.asked = now;
            out.get_out.write(GetOut { who: n.who, dive: false });
        }
        return;
    }
    if std::mem::take(&mut n.rode) {
        (n.walker, n.asked) = (default(), 0.0);
    }

    // ---- to the car
    let ride = my_seat.filter(|_| follows).and_then(|s| cars.get(s.car).ok());
    let mut goal: Option<(Vec2, f32)> = None;
    if let Some((car, b, v, off_road)) = ride {
        let plan = Plan { at: flat(b.at), yaw: b.yaw, half: Vec2::new(b.half.x, b.half.z) };
        let local = plan.local(at).abs() - plan.half;
        let gap = local.max(Vec2::ZERO).length();
        match free_seat(v, off_road, n.seat) {
            Some(seat) if gap < AT_CAR => {
                if b.velocity.length() < 1.0 && now - n.asked > 1.2 {
                    // Who built it knows best which seats there are: the next one is tried when nothing comes of it.
                    n.asked = now;
                    out.get_in.write(GetIn { who: n.who, car, seat, force: false });
                    n.seat = seat % 3 + 1;
                }
                if gap > 1.2 {
                    goal = Some((plan.at, 3.2));
                }
            }
            Some(_) => goal = Some((plan.at, 5.0)),
            // No room: they stand there until the player gets out, or is out of sight.
            None => {}
        }
    } else if n.order == Order::Leave {
        let away = (at - mine).normalize_or(Vec2::X);
        goal = Some((at + away * 12.0, 1.5));
    } else if follows {
        n.seat = 1;
        n.walks = far > if n.walks { KEEPS } else { SETS_OFF };
        let beside = lifts.beside(&rooms, my.at).filter(|_| (body.at.y - my.at.y).abs() < 2.0);
        if let Some(spot) = beside {
            // Into the lift with them.
            if spot.distance(at) > 0.3 {
                goal = Some((spot, 2.4));
            }
        } else if n.walks {
            let pace = my.velocity.with_y(0.0).length();
            goal = Some((mine, (pace + (far - KEEPS) * 0.6).clamp(1.3, 5.6)));
        }
    }

    // ---- whoever attacks
    let (mut pose, mut face) = (Act::Move, None);
    n.shot -= clock.dt;
    if let Some(chest) = foe {
        let eye = body.at + Vec3::Y * 1.5;
        let to = chest - eye;
        let sees = to.length() < SHOOTS && clear(&town, eye, chest);
        // Never through the player.
        let past = {
            let (way, me) = (to.normalize_or_zero(), my.at + Vec3::Y * 1.1 - eye);
            let along = me.dot(way);
            along < 0.0 || along > to.length() || (me - way * along).length() > 0.7
        };
        if sees {
            face = Some(facing(at, flat(chest)));
            if far < 14.0 {
                goal = None;
            }
            if goal.is_none() {
                pose = Act::Aim((to.y / to.length().max(0.5)).asin());
            }
            if n.shot <= 0.0 && past {
                n.shot = SHOT_EVERY;
                let bonus = p.bonds[n.friend].points.max(0) as f32 * 0.002;
                out.attack.write(Attack { who: n.who, target: chest, skill: f.skill + bonus });
            }
        } else if follows && goal.is_none() && ride.is_none() {
            goal = Some((flat(chest), 3.5));
        }
    }
    if *act != pose && !matches!(*act, Act::Flinch | Act::Fire(_) | Act::Reload | Act::Limp) {
        *act = pose;
    }
    *walk = match goal {
        Some((to, speed)) => {
            let near = plans(&cars, body.at);
            let way = n.walker.way(&town.solids, &near, body.at, to, now, clock.dt, &mut 1);
            Walk { way, speed: if way == Vec2::ZERO { 0.0 } else { speed }, face, jump: false }
        }
        None => Walk { way: Vec2::ZERO, speed: 0.0, face: face.or((far < 6.0).then(|| facing(at, mine))), jump: false },
    };
}

/// While the player works at a lock or a safe, they say when the police come.
fn looks_out(
    mut p: ResMut<Partner>,
    (town, clock, working): (Res<Town>, Res<Clock>, Res<Working>),
    folk: Query<&Body, (With<Person>, Without<Dead>)>,
    officers: Query<(&Body, &Person), (Without<Player>, Without<Dead>)>,
    mut talk: MessageWriter<Say>,
) {
    if working.title.is_empty() {
        return;
    }
    let Some(n) = &mut p.now else { return };
    let Ok(body) = folk.get(n.who) else { return };
    if n.down.is_some() || n.order == Order::Leave || n.foe.is_some() || clock.seconds - n.warned < WARNS {
        return;
    }
    let (eye, sees) = (body.at + Vec3::Y * 1.6, FRIENDS[n.friend].eyes);
    let comes = |b: &Body| b.at.distance(body.at) < sees && clear(&town, eye, b.at + Vec3::Y * 1.4);
    if officers.iter().any(|(b, who)| who.role == Role::Officer && comes(b)) {
        n.warned = clock.seconds;
        say(&mut talk, n.friend, "Police! Leave it and look innocent.");
    }
}

// ---- the save -----------------------------------------------------------------------------------------------------------

/// Whoever is loaded into another day finds them at home.
fn load(mut commands: Commands, mut restored: MessageReader<Restored>, parts: Res<SaveParts>, mut p: ResMut<Partner>, ours: Query<&Owner>) {
    if restored.read().count() == 0 {
        return;
    }
    if let Some(n) = p.now.take()
        && ours.get(n.who).is_ok_and(|o| o.0 == OWNER)
    {
        commands.entity(n.who).despawn();
    }
    p.coming = None;
    p.bonds = parts.0.get(OWNER).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
}
fn save(mut saving: MessageReader<Saving>, mut parts: ResMut<SaveParts>, p: Res<Partner>) {
    if saving.read().count() > 0
        && let Ok(kept) = serde_json::to_value(p.bonds)
    {
        parts.0.insert(OWNER.into(), kept);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_friend_takes_a_seat_that_is_free_and_never_the_wheel() {
        let mut v = Vehicle { model: "mote_hatch".into(), shape: 1.0, ..default() };
        assert_eq!(free_seat(&v, false, 1), Some(1));
        v.seats[1] = Some(Entity::PLACEHOLDER);
        assert_eq!(free_seat(&v, false, 1), Some(2));
        v.seats = [None, Some(Entity::PLACEHOLDER), Some(Entity::PLACEHOLDER), Some(Entity::PLACEHOLDER)];
        assert_eq!(free_seat(&v, false, 3), None);
        v.shape = 0.0;
        v.seats = default();
        assert_eq!(free_seat(&v, false, 1), None);
    }

    /// Who is there gets orders, who is not gets a call, and nobody comes along to a mission or out of the hospital.
    #[test]
    fn the_phone_offers_what_can_be_done() {
        let mut p = Partner::default();
        assert!(rows(&p, false, 10.0).iter().all(|r| !r.1.greyed));
        assert!(rows(&p, true, 10.0).iter().all(|r| r.1.greyed));
        p.bonds[1].away = 30.0;
        assert_eq!(rows(&p, false, 10.0).iter().map(|r| r.1.greyed).collect::<Vec<_>>(), [false, true, false]);
        p.now = Some(Now::new(Entity::PLACEHOLDER, 0, 0.0));
        assert!(rows(&p, false, 10.0).iter().all(|r| matches!(r.0, Pick::Order(_))));
    }
}
