//! A friend who comes along: rung from the phone, they walk up to the player, follow on foot, get into whatever the player drives
//! when a seat is free, fight whoever fights the player, keep a look-out while the player works at a lock, and go home again. Hurt
//! badly they go down, and the player can help them up. Nobody but a friend: they are of no mission, and leave when one begins.
//!
//! Cost: one person who finds their way like an officer; a few searches a second at most, and nothing while they are at home.

mod jobs;
mod locks;
mod outings;
mod piers;
mod wheel;

use super::{lifts::Lifts, rob::clear, rooms::Rooms, sitting::Sitting};
use crate::doors::Entering;
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::World as Solids;
use oc_combat::driveby::Seat;
use oc_contract::*;
use oc_economy::{
    money::dollars,
    places::{facing, flat},
};
use oc_missions::wants::{AppOpened, PhoneApp, PhoneApps, Step};
use oc_police::{Plan, nav};
use oc_theft::{Dice, wants::Working};
use oc_vehicles::facts;
use serde::{Deserialize, Serialize};
use wheel::Wheel;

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
/// Whom the player points out keeps them busy for longer.
const POINTED: f64 = 40.0;
/// They only go for an officer with somebody they know so well, or when the police are after them anyway.
const TRUSTS: i32 = 10;
/// They leave the wheel when the player has gone so far on foot, and go back to it when the player is this near.
const LEAVES_CAR: f32 = 14.0;
const TO_WHEEL: f32 = 9.0;
/// So far they walk to a car, and to cover.
const TAKES: f32 = 45.0;
const TO_COVER: f32 = 11.0;
const PARKED: &str = "economy";

/// The player stands near and turned towards them.
fn looks_at(me: &Body, them: Vec3) -> bool {
    let to = them - me.at;
    let ahead = to.x * me.yaw.sin() + to.z * me.yaw.cos();
    to.length() < TALKS && ahead > to.length() * 0.8
}

/// What a friend can do that the others cannot.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Gift {
    None,
    /// Faster at the wheel, and seldom caught there.
    Drives,
    /// Opens locks.
    Picks,
}
struct Friend {
    name: &'static str,
    seed: u32,
    about: &'static str,
    gift: Gift,
    /// How well they shoot.
    skill: f32,
    /// With cue and dart, at tennis and basketball, with the golf club, and at a table, from 0 to 1.
    games: [f32; 4],
    /// How far they see trouble coming.
    eyes: f32,
    /// Health they can take.
    full: f32,
    /// On a bench: when they sit down, after a while, and at the end.
    says: [&'static str; 3],
    /// After a game the player has won, and after one they have won.
    after: [&'static str; 2],
    /// On the big wheel, at the top and afterwards; and when they eat with the player.
    wheel: [&'static str; 2],
    eats: &'static str,
}
const FRIENDS: [Friend; 5] = [
    Friend {
        name: "Max",
        seed: 40_011,
        about: "Shoots straight.",
        gift: Gift::None,
        skill: 0.75,
        games: [0.75, 0.55, 0.5, 0.35],
        eyes: 35.0,
        full: 120.0,
        says: ["Feet up. Finally.", "I used to fix clocks, you know.", "We should do this more often."],
        after: ["Beaten. I want another go.", "Still got it."],
        wheel: ["You can see my old shop from here.", "Slow. I like slow."],
        eats: "Same for me. On my own bill.",
    },
    Friend {
        name: "Robin",
        seed: 40_122,
        about: "Sees trouble before it sees you.",
        gift: Gift::None,
        skill: 0.5,
        games: [0.45, 0.35, 0.7, 0.8],
        eyes: 75.0,
        full: 110.0,
        says: ["Nobody behind us. I checked.", "That pigeon has been here since noon.", "I sleep better since I know you."],
        after: ["I saw that coming. Too late.", "You blinked. I saw it."],
        wheel: ["Nobody can sneak up on us here.", "I counted four police cars."],
        eats: "I'll have what you have.",
    },
    Friend {
        name: "Kim",
        seed: 40_233,
        about: "Takes a lot before going down.",
        gift: Gift::None,
        skill: 0.55,
        games: [0.35, 0.75, 0.3, 0.5],
        eyes: 35.0,
        full: 200.0,
        says: ["Good bench. Holds me.", "My mother thinks I sell carpets.", "You are all right, you."],
        after: ["Good game. You buy nothing today.", "Ha! Once more?"],
        wheel: ["Does this thing carry two of me?", "Again? No? Next time."],
        eats: "One of those. No, two.",
    },
    Friend {
        name: "Jo",
        seed: 40_344,
        about: "Drives like the devil. The police rarely keep up.",
        gift: Gift::Drives,
        skill: 0.45,
        games: [0.5, 0.45, 0.6, 0.55],
        eyes: 40.0,
        full: 110.0,
        says: ["It does not even have a wheel, this bench.", "I passed my test on the ninth try.", "Good. Now I want to go fast again."],
        after: ["You were faster. Today.", "First over the line, as always."],
        wheel: ["Can we ask them to turn it up?", "I once took a corner like that."],
        eats: "The same. I'm eating it before it stands still.",
    },
    Friend {
        name: "Sami",
        seed: 40_455,
        about: "Opens cars and shops that are locked.",
        gift: Gift::Picks,
        skill: 0.4,
        games: [0.7, 0.7, 0.35, 0.4],
        eyes: 45.0,
        full: 100.0,
        says: ["Nice and quiet.", "The lock on that door over there is a joke.", "I used to be paid for getting people back in."],
        after: ["Patience is not everything, it seems.", "Steady hands. That's all it is."],
        wheel: ["The bar across us opens with a hairpin.", "I counted eleven open windows."],
        eats: "The same for me, please.",
    },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Order {
    #[default]
    Follow,
    Wait,
    /// On the way home.
    Leave,
    /// Off with a car, and the police after them.
    Lure,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Bond {
    /// How close they are, from what they went through together.
    points: i32,
    /// Hours of the game until they come again.
    away: f64,
    /// Their half of the money, which they never saw.
    owed: i64,
    /// They sit at the station until somebody pays that, or until they come out by themselves.
    bail: i64,
    /// The last day the two sat together, counted from 1; and the last one they played against each other.
    day: u32,
    played: u32,
    /// The same for the big wheel, for a meal, and for the rounds they gave away.
    rode: u32,
    ate: u32,
    gave: u32,
}

#[derive(Resource, Default)]
pub struct Partner {
    bonds: [Bond; FRIENDS.len()],
    now: Option<Now>,
    /// Somebody was rung and looks for a place to come from.
    coming: Option<usize>,
    chosen: usize,
    dice: Dice,
    /// They lead the police round far away.
    dance: Option<jobs::Dance>,
    /// They were taken away with what they carried; and who that was.
    lost: bool,
    last: usize,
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
    /// Where the game goes on that they play against the player, which way they look there, and how fast they run.
    plays: Option<(Vec2, f32, f32)>,
    /// They sit in the big wheel, which moves them.
    aboard: bool,
    /// What they are busy with, and until when.
    moment: Option<(outings::Moment, f64)>,
    /// Seconds on the ground, and how long the player has been helping.
    down: Option<(f32, Option<f32>)>,
    warned: f64,
    lost: f32,
    /// Where they stand though the player is far away, and for how long: they find no way.
    stuck: (Vec3, f32),
    since: f64,
    rode: bool,
    /// The car they drive or are to drive.
    wheel: Option<Wheel>,
    /// The car the player last drove.
    last: Option<Entity>,
    /// Told not to shoot.
    holds: bool,
    /// The place behind a car they fight from, and when it was looked for.
    cover: (Option<Vec2>, f64),
    /// No car to come after in was found before that.
    looked: f64,
    /// The keeper they hold at gunpoint.
    keeps: Option<Entity>,
    /// What the two have taken and not shared.
    take: i64,
    lure: jobs::Lure,
    /// The lock they are to open.
    job: Option<locks::Job>,
}
impl Now {
    fn new(who: Entity, friend: usize, now: f64) -> Now {
        Now {
            who,
            friend,
            order: Order::Follow,
            walker: default(),
            plays: None,
            aboard: false,
            moment: None,
            walks: true,
            asked: 0.0,
            seat: 1,
            foe: None,
            armed: false,
            shot: 0.5,
            down: None,
            warned: 0.0,
            lost: 0.0,
            stuck: default(),
            since: now,
            rode: false,
            wheel: None,
            last: None,
            holds: false,
            cover: (None, 0.0),
            looked: 0.0,
            keeps: None,
            take: 0,
            lure: default(),
            job: None,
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
        self.now.as_ref().filter(|n| n.order == Order::Follow && n.down.is_none() && n.foe.is_none() && n.job.is_none()).map(|n| n.who)
    }
    /// Whether they sit in the big wheel.
    pub fn aboard(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.aboard)
    }
    /// Whether they have the same to eat as the player.
    pub fn eats(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.moment.is_some_and(|m| m.0 == outings::Moment::Eats))
    }
    /// Whether they are after somebody.
    pub fn fights(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.foe.is_some())
    }
    /// Whether they have their hands at a lock.
    pub fn picks(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.job.as_ref().is_some_and(|j| j.begun()))
    }
    /// Whether they hold a keeper at gunpoint.
    pub fn covers(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.keeps.is_some())
    }
    /// Whether they lead the police round somewhere else.
    pub fn lures(&self) -> bool {
        self.dance.is_some() || self.now.as_ref().is_some_and(|n| n.order == Order::Lure)
    }
    fn chosen_friend(&self) -> usize {
        self.now.as_ref().map_or(self.last, |n| n.friend)
    }
    /// Whether they sit at the wheel of this car, or are to.
    pub fn drives(&self, car: Entity) -> bool {
        self.now.as_ref().and_then(|n| n.wheel.as_ref()).is_some_and(|w| w.car == car && !w.over)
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
                (
                    (load, menu, comes, grudges, points_out).chain(),
                    (
                        jobs::takings,
                        jobs::covers,
                        minds,
                        locks::opens,
                        jobs::lures,
                        wheel::drives,
                        looks_out,
                        jobs::sits_with,
                        jobs::plays_with,
                    )
                        .chain(),
                    (outings::is_there, outings::rides_with, outings::has_the_same).chain(),
                )
                    .chain()
                    .in_set(Phase::Think)
                    .run_if(resource_exists::<Town>),
            )
            .add_systems(Update, (row, mark, save).in_set(Phase::Show));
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

/// On the map: a friend who sits in a car without the player.
fn mark(
    p: Res<Partner>,
    mut blips: ResMut<Blips>,
    player: Query<Option<&Seated>, With<Player>>,
    folk: Query<(&Body, &Seated), Without<Player>>,
) {
    let mine = player.single().ok().flatten().map(|s| s.car);
    let at = p.who().and_then(|who| folk.get(who).ok()).filter(|f| Some(f.1.car) != mine).map(|f| f.0.at);
    match at {
        Some(at) => _ = blips.0.insert(OWNER.into(), Blip { at, icon: BlipIcon::Car, far: true }),
        None if blips.0.contains_key(OWNER) => _ = blips.0.remove(OWNER),
        None => {}
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pick {
    Ring(usize),
    Order(Order),
    /// Who drives: the friend, or the player.
    Drive(bool),
    Fetch,
    Hold(bool),
    /// Their half of what the two took: now, or by a messenger later.
    Split,
    Settle(usize),
    Bail(usize),
    /// The police are to follow them.
    Lure,
    /// Rounds for the player's guns.
    Rounds,
    /// The lock the player means.
    Open,
}

/// What the cars around allow. `drive` is the car they could drive, or why they cannot.
#[derive(Clone, Default)]
struct Offer {
    drive: Option<Result<Entity, &'static str>>,
    /// They sit at a wheel somewhere else.
    away: bool,
    /// What the player can pay with.
    cash: i64,
    /// The police are after the player: whether there is a car to lead them away with.
    lure: Option<bool>,
    /// Whether they can hand over rounds, or why not.
    rounds: Option<Result<(), &'static str>>,
    /// The lock they could open, and what it belongs to.
    lock: Option<(locks::Lock, String)>,
}

fn rows(p: &Partner, story: bool, hour: f64, offer: &Offer) -> Vec<(Pick, MenuRow, String)> {
    let row = |pick, text: String, right: String, why: Option<&str>, note: &str| {
        (pick, MenuRow { text, right, greyed: why.is_some() }, why.unwrap_or(note).to_string())
    };
    if let Some(n) = p.now.as_ref().filter(|n| n.order != Order::Leave) {
        let is = |o: Order| if n.order == o { "now".to_string() } else { String::new() };
        let mut rows = Vec::new();
        if offer.away {
            rows.push(row(Pick::Fetch, "Pick me up".into(), String::new(), None, "Comes to the street nearest to you."));
        }
        rows.push(row(Pick::Order(Order::Follow), "Come with me".into(), is(Order::Follow), None, "On foot, and into whatever you drive."));
        if FRIENDS[n.friend].gift == Gift::Picks {
            let (why, text, right) = match &offer.lock {
                Some((locks::Lock::Car(_), name)) => (None, "Open that car", name.clone()),
                Some((locks::Lock::Shop(_), name)) => (None, "Open that shop", name.clone()),
                None => (Some("Nothing here is locked."), "Open a lock", String::new()),
            };
            rows.push(row(Pick::Open, text.into(), right, why, "Takes a moment. Watch the street meanwhile."));
        }
        let drives = n.wheel.as_ref().is_some_and(|w| !w.own && !w.over);
        let waits = if drives { "Stays at the wheel until you come or ring." } else { "Stays, and keeps an eye open." };
        rows.push(row(Pick::Order(Order::Wait), "Wait here".into(), is(Order::Wait), None, waits));
        if drives {
            rows.push(row(Pick::Drive(false), "Let me drive".into(), String::new(), None, "They get out, and you take the wheel."));
        } else if let Some(car) = offer.drive {
            let note = "To the mark on your map, or just around.";
            rows.push(row(Pick::Drive(true), "You drive".into(), String::new(), car.err(), note));
        }
        let (text, note) =
            if n.holds { ("Shoot if you must", "They hold their fire now.") } else { ("Hold your fire", "They only take cover.") };
        rows.push(row(Pick::Hold(!n.holds), text.into(), String::new(), None, note));
        if n.take > 1 {
            let share = jobs::half(n.take);
            let why = (offer.cash < share).then_some("You don't have that much on you.");
            rows.push(row(Pick::Split, "Split the money".into(), dollars(share), why, "Their half of what the two of you took."));
        }
        if let Some(can) = offer.rounds {
            let note = "A few for each gun you carry. Once a day.";
            rows.push(row(Pick::Rounds, "Any rounds to spare?".into(), String::new(), can.err(), note));
        }
        if let Some(car) = offer.lure {
            let why = (!car).then_some("There is no car for them here.");
            rows.push(row(
                Pick::Lure,
                "Draw them off".into(),
                String::new(),
                why,
                "Drives away with the police behind. May end in a cell.",
            ));
        }
        let note = if n.take > 1 { "Without their half. They won't like it." } else { "Thanks for the help." };
        rows.push(row(Pick::Order(Order::Leave), "Go home".into(), String::new(), None, note));
        return rows;
    }
    let one = |(i, f): (usize, &Friend)| {
        let bond = &p.bonds[i];
        let poor = |much: i64| (offer.cash < much).then_some("You don't have that much on you.");
        if bond.bail > 0 && bond.away > hour {
            let note = "Out at once. Otherwise they sit for two days.";
            return row(Pick::Bail(i), format!("Bail {} out", f.name), dollars(bond.bail), poor(bond.bail), note);
        }
        if bond.owed > 0 {
            let note = "They come again when they have their half.";
            return row(Pick::Settle(i), format!("Pay {}", f.name), dollars(bond.owed), poor(bond.owed), note);
        }
        let why = match () {
            _ if story => Some("Not while you are on a job."),
            _ if p.coming.is_some() || p.now.is_some() => Some("Somebody is on the way."),
            _ if p.dance.is_some() => Some("Busy with the police."),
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
    get_out: MessageWriter<'w, GetOut>,
    pay: MessageWriter<'w, Pay>,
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
    mut commands: Commands,
    mut p: ResMut<Partner>,
    (clock, step, wanted, held): (Res<Clock>, Res<Step>, Res<Wanted>, Res<Held>),
    mut desk: Desk,
    player: Query<(Entity, &Body, Option<&Seated>, Has<Dead>), With<Player>>,
    folk: Query<(&Body, Option<&Seated>), Without<Player>>,
    cars: Cars,
    (kept, wallet, locks): (Query<(&Owner, &Motion), With<Vehicle>>, Res<Wallet>, locks::Locks),
) {
    let from_phone = desk.opened.read().filter(|o| o.id == APP).count() > 0;
    let Ok((my_id, me, my_seat, dead)) = player.single() else { return };
    let seated = my_seat.is_some();
    let ours = desk.menu.owner == OWNER;
    if !ours {
        let near = p.now.as_ref().is_some_and(|n| {
            n.order != Order::Leave
                && n.down.is_none()
                && n.foe.is_none()
                && folk.get(n.who).is_ok_and(|b| b.1.is_none() && looks_at(me, b.0.at))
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
    let mut offer = Offer { cash: wallet.cash, ..offer(&p, me, my_seat, &folk, &cars) };
    if wanted.stars > 0
        && let Some(n) = p.now.as_ref().filter(|n| n.down.is_none() && n.order != Order::Lure)
        && let Ok((b, seat)) = folk.get(n.who)
        && !(my_seat.is_some() && seat.map(|s| s.car) == my_seat.map(|s| s.car))
    {
        offer.lure = Some(n.wheel.is_some() || seat.is_none() && a_car(&kept, &cars, b.at).is_some());
    }
    if !seated {
        offer.lock = locks.near(me, clock.hour);
    }
    let day = clock.day + 1;
    if let Some(n) = p.now.as_ref().filter(|n| n.order != Order::Leave && n.down.is_none()) {
        let near = !seated && folk.get(n.who).is_ok_and(|f| f.1.is_none() && f.0.at.distance(me.at) < TALKS);
        offer.rounds = Some(match () {
            _ if p.bonds[n.friend].gave == day => Err("That was all they had today."),
            _ if !near || n.moment.is_some() || n.aboard => Err("Not from here."),
            _ => Ok(()),
        });
    }
    let rows = rows(&p, !step.mission.is_empty(), hours(&clock), &offer);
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
                    let unhappy = o == Order::Leave && unpaid(&mut p, 6);
                    if let Some(n) = &mut p.now {
                        (n.order, n.walks, n.job) = (o, true, None);
                        if let Some(w) = &mut n.wheel {
                            (w.fetch, w.came) = (false, false);
                        }
                        let text = match o {
                            Order::Follow => "Right behind you.",
                            Order::Wait => "I'll be here.",
                            Order::Leave if unhappy => "And my half? We talk when I've seen it.",
                            Order::Leave | Order::Lure => "Ring me when you need me.",
                        };
                        say(&mut desk.say, n.friend, text);
                    }
                }
                Pick::Drive(true) => {
                    if let (Some(n), Some(Ok(car))) = (&mut p.now, offer.drive) {
                        (n.wheel, n.asked) = (Some(Wheel::new(car, false, clock.seconds)), 0.0);
                        if n.order != Order::Wait || seated {
                            n.order = Order::Follow;
                        }
                        if my_seat.is_some_and(|s| s.car == car && s.seat == 0) {
                            desk.get_out.write(GetOut { who: my_id, dive: false });
                        }
                        say(&mut desk.say, n.friend, "Give me the keys, then.");
                    }
                }
                Pick::Drive(false) => {
                    if let Some(n) = &mut p.now
                        && let Some(w) = &mut n.wheel
                    {
                        (w.over, n.order) = (true, Order::Follow);
                        say(&mut desk.say, n.friend, "All yours.");
                    }
                }
                Pick::Fetch => {
                    if let Some(n) = &mut p.now
                        && let Some(w) = &mut n.wheel
                    {
                        w.fetch = true;
                        say(&mut desk.say, n.friend, "On my way. Get to the street.");
                    }
                }
                Pick::Split => {
                    let share = p.now.as_mut().map_or(0, |n| jobs::half(std::mem::take(&mut n.take)));
                    let friend = p.chosen_friend();
                    desk.pay.write(Pay { amount: -share, why: format!("{}'s half", FRIENDS[friend].name) });
                    p.bond(friend, jobs::thanks(share));
                    say(&mut desk.say, friend, "Fair is fair. Any time.");
                }
                Pick::Settle(i) => {
                    let share = std::mem::take(&mut p.bonds[i].owed);
                    desk.pay.write(Pay { amount: -share, why: format!("{}'s half", FRIENDS[i].name) });
                    p.bond(i, 4);
                    say(&mut desk.say, i, "Took you long enough. We're good.");
                }
                Pick::Bail(i) => {
                    let bail = std::mem::take(&mut p.bonds[i].bail);
                    desk.pay.write(Pay { amount: -bail, why: format!("Bail for {}", FRIENDS[i].name) });
                    p.bonds[i].away = 0.0;
                    p.bond(i, 6);
                    say(&mut desk.say, i, "You came for me. I won't forget that.");
                }
                Pick::Lure => {
                    let near = |n: &Now| folk.get(n.who).ok().and_then(|f| a_car(&kept, &cars, f.0.at));
                    if let Some(n) = &mut p.now {
                        if n.wheel.is_none()
                            && let Some(car) = near(n)
                        {
                            n.wheel = Some(Wheel::new(car, true, clock.seconds));
                        }
                        if let Some(w) = &mut n.wheel {
                            (w.fetch, w.came, w.over) = (false, false, false);
                        }
                        (n.order, n.asked, n.foe) = (Order::Lure, 0.0, None);
                        n.lure = jobs::Lure::new(clock.seconds);
                        say(&mut desk.say, n.friend, "Get your head down. I'll take them for a drive.");
                    }
                }
                Pick::Rounds => {
                    let friend = p.chosen_friend();
                    p.bonds[friend].gave = day;
                    if let Some(n) = &mut p.now {
                        n.moment = Some((outings::Moment::Hands { got: false }, clock.seconds + outings::HANDS_OVER));
                        for who in [n.who, my_id] {
                            commands.entity(who).try_insert(Pastime::Take);
                        }
                    }
                    say(&mut desk.say, friend, "Here. Don't waste them.");
                }
                Pick::Open => {
                    if let (Some(n), Some((lock, _))) = (&mut p.now, &offer.lock) {
                        (n.order, n.walker) = (Order::Follow, default());
                        n.job = Some(locks::Job::new(*lock, clock.seconds));
                        say(&mut desk.say, n.friend, "Give me a moment.");
                    }
                }
                Pick::Hold(holds) => {
                    if let Some(n) = &mut p.now {
                        n.holds = holds;
                        say(&mut desk.say, n.friend, if holds { "I won't shoot." } else { "Gladly." });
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

/// Which car the friend could drive now: the one the player sits in, or the last one they drove.
fn offer(p: &Partner, me: &Body, my_seat: Option<&Seated>, folk: &Query<(&Body, Option<&Seated>), Without<Player>>, cars: &Cars) -> Offer {
    let Some(n) = &p.now else { return Offer::default() };
    let theirs = folk.get(n.who).ok();
    let at_wheel = theirs.and_then(|f| f.1).filter(|s| s.seat == 0 && n.wheel.as_ref().is_some_and(|w| w.car == s.car));
    let away = my_seat.is_none() && at_wheel.is_some() && theirs.is_some_and(|f| f.0.at.distance(me.at) > 10.0);
    let car = my_seat.map(|s| s.car).or(n.last).and_then(|c| cars.get(c).ok());
    let drive = car.filter(|c| !c.3 && !c.2.pedalled() && c.2.shape > 0.0).and_then(|(car, b, v, _)| {
        let near = |at: Vec3| at.distance(b.at) < TAKES;
        let taken = v.seats[0].is_some() && my_seat.is_none_or(|s| s.seat != 0);
        let too_far = my_seat.is_none() && !near(me.at) || !theirs.is_some_and(|f| near(f.0.at));
        if taken || too_far {
            None
        } else if b.velocity.length() > 2.0 {
            Some(Err("Stop the car first."))
        } else {
            Some(Ok(car))
        }
    });
    Offer { drive, away, ..default() }
}

/// They go without their half, and remember it. Whether there was any.
fn unpaid(p: &mut Partner, worse: i32) -> bool {
    let Some(n) = p.now.as_mut().filter(|n| n.take > 1) else { return false };
    let (friend, share) = (n.friend, jobs::half(std::mem::take(&mut n.take)));
    p.bonds[friend].owed += share;
    p.bond(friend, -worse);
    true
}

// ---- coming and going ---------------------------------------------------------------------------------------------------

/// Whether the picture shows somebody who stands there.
fn seen(town: &Town, view: &View, at: Vec3) -> bool {
    let to = at + Vec3::Y * 1.2 - view.eye;
    to.length() < 110.0 && view.forward.dot(to.normalize_or_zero()) > 0.35 && clear(town, view.eye, at + Vec3::Y * 1.2)
}

/// A place near the player that nobody sees, from which one can walk to them. One try at a time.
fn place(town: &Town, view: &View, me: Vec3, cars: &[Plan], dice: &mut Dice) -> Option<Vec3> {
    let world: &Solids = &town.solids;
    // To somebody on a jetty they come from the shore behind it.
    let pier = piers::Pier::to(flat(me));
    let (from, least) = pier.map_or((me, COMES[0]), |a| (Vec3::new(a.root.x, world.ground(a.root, 1.0, 0.0), a.root.y), 1.0));
    let (angle, far) = (dice.between(0.0, std::f32::consts::TAU), dice.between(least, COMES[1]));
    let p = flat(from) + Vec2::from_angle(angle) * far;
    let at = Vec3::new(p.x, world.ground(p, from.y + 1.0, 0.0), p.y);
    if p.distance(flat(me)) < COMES[0] || (at.y - from.y).abs() > 1.5 || !nav::stands(world, at.y, p, cars) || seen(town, view, at) {
        return None;
    }
    let way = nav::find(world, from, p, cars);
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
    if p.now.as_ref().is_some_and(|n| n.order != Order::Leave) && !step.mission.is_empty() {
        // Nobody can help it that work comes in between.
        unpaid(p, 0);
    }
    let Some(n) = &mut p.now else { return };
    p.last = n.friend;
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
        p.lost = true;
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
    let idle = rides
        || n.aboard
        || n.plays.is_some()
        || n.moment.is_some()
        || n.foe.is_some()
        || n.wheel.is_some()
        || n.job.is_some()
        || seated.is_some();
    n.stuck = if n.order == Order::Follow && !idle && far > 9.0 && body.at.distance(n.stuck.0) < 1.5 {
        (n.stuck.0, n.stuck.1 + clock.dt)
    } else {
        (body.at, 0.0)
    };
    let astray = far > LOST || n.stuck.1 > 9.0 || (body.at.y - me.at.y).abs() > 6.0;
    n.lost = if n.order == Order::Follow && astray && !rides && !n.aboard && n.down.is_none() { n.lost + clock.dt } else { 0.0 };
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
        (n.lost, n.stuck, n.walker) = (0.0, default(), default());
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
        let until = clock.seconds + GRUDGE;
        // Whom the player pointed out is not forgotten sooner for it.
        n.foe = Some((foe, n.foe.filter(|f| f.0 == foe).map_or(until, |f| f.1.max(until))));
    }
}

/// Whether they go for somebody the player points out, or what they say to it.
fn agrees(role: Role, act: &Act, points: i32, stars: u8) -> Result<(), &'static str> {
    match (role, act) {
        (_, Act::HandsUp | Act::Cuffed | Act::Limp) => Err("They've had enough."),
        (_, Act::Aim(_) | Act::Fire(_)) | (Role::Criminal, _) => Ok(()),
        (Role::Officer, _) if stars > 0 || points >= TRUSTS => Ok(()),
        (Role::Officer, _) => Err("A cop? I don't know you that well."),
        _ => Err("They've done nothing to us."),
    }
}

/// The player aims at somebody and says: that one.
fn points_out(
    mut p: ResMut<Partner>,
    (town, clock, held, view, wanted): (Res<Town>, Res<Clock>, Res<Held>, Res<View>, Res<Wanted>),
    (mut pressed, mut prompt): (ResMut<Pressed>, ResMut<Prompt>),
    player: Query<(&Body, Has<Dead>), With<Player>>,
    folk: Query<(Entity, &Person, &Body, &Act), (Without<Player>, Without<Dead>)>,
    mut talk: MessageWriter<Say>,
) {
    let Ok((me, false)) = player.single() else { return };
    let points = p.now.as_ref().map_or(0, |n| p.bonds[n.friend].points);
    let Some(n) = p.now.as_mut().filter(|n| n.order != Order::Leave && n.down.is_none()) else { return };
    if !held.aiming || !held.harms() || pressed.focus != Focus::Game {
        return;
    }
    let near = folk.iter().filter(|f| f.0 != n.who && n.foe.is_none_or(|o| o.0 != f.0)).filter_map(|f| {
        let to = f.2.at + Vec3::Y * 1.1 - view.eye;
        let along = to.dot(view.forward);
        let off = (to - view.forward * along).length();
        (along > 1.0 && f.2.at.distance(me.at) < 45.0 && off < 0.5 + along * 0.02).then_some((off, f))
    });
    let Some((_, (them, person, body, act))) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else { return };
    if !clear(&town, view.eye, body.at + Vec3::Y * 1.3) {
        return;
    }
    let line = format!("E  {}: THAT ONE", FRIENDS[n.friend].name.to_uppercase());
    prompt.offer(RANK, line.clone());
    if pressed.takes(Action::Interact, &prompt, &line) {
        match agrees(person.role, act, points, wanted.stars) {
            Ok(()) => {
                (n.foe, n.holds) = (Some((them, clock.seconds + POINTED)), false);
                say(&mut talk, n.friend, "I've got them.");
            }
            Err(no) => say(&mut talk, n.friend, no),
        }
    }
}

/// The nearest place beside a car that keeps the car between them and whoever shoots.
fn cover(world: &Solids, cars: &[Plan], feet: Vec3, foe: Vec2) -> Option<Vec2> {
    let at = flat(feet);
    let spots = cars.iter().flat_map(|c| {
        let (side, front) = (oc_police::right(c.yaw) * (c.half.x + 0.6), oc_police::ahead(c.yaw) * c.half.y * 0.6);
        [side + front, side - front, front - side, -side - front].map(|s| (c, c.at + s))
    });
    let good = spots
        .filter(|(c, q)| q.distance(at) < TO_COVER && q.distance(foe) > 6.0 && c.cuts(*q, foe, 0.0) && nav::stands(world, feet.y, *q, &[]));
    good.map(|(_, q)| q).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
}

/// A parked car near them that nobody uses, to come after the player in.
fn a_car(kept: &Query<(&Owner, &Motion), With<Vehicle>>, all: &Cars, at: Vec3) -> Option<Entity> {
    let near = all.iter().filter(|(e, b, v, off)| {
        !off && !v.pedalled()
            && v.shape > 0.5
            && v.keeper == Keeper::Civilian
            && v.seats.iter().all(Option::is_none)
            && b.half.x > 0.6
            && (b.at.y - at.y).abs() < 1.5
            && b.at.distance(at) < TAKES
            && kept.get(*e).is_ok_and(|c| c.0.0 == PARKED && *c.1 == Motion::Still)
    });
    near.min_by(|a, b| a.1.at.distance(at).total_cmp(&b.1.at.distance(at))).map(|c| c.0)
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
    (kept, sitting): (Query<(&Owner, &Motion), With<Vehicle>>, Res<Sitting>),
) {
    let Ok((_, my, my_seat, dead)) = player.single() else { return };
    let p = &mut *p;
    let Some(n) = &mut p.now else { return };
    let now = clock.seconds;
    let foe = n.foe.filter(|f| now < f.1 && n.order != Order::Lure).and_then(|(f, _)| {
        let (b, act, .., gone, _) = folk.get(f).ok()?;
        let over = gone || matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp) || b.at.distance(my.at) > 60.0;
        (!over).then_some(b.at + Vec3::Y * 1.2)
    });
    if foe.is_none() && n.foe.take().is_some() && !dead {
        // They came through it together.
        p.bonds[n.friend].points = (p.bonds[n.friend].points + 1).min(100);
    }
    let keeps = n.keeps.and_then(|k| folk.get(k).ok()).map(|k| k.0.at + Vec3::Y * 1.3);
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
        n.wheel = None;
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
            p.lost = true;
            commands.entity(p.now.take().expect("they lie there").who).despawn();
        }
        return;
    }
    // Between fights they get their breath back.
    if foe.is_none() {
        health.now = (health.now + 2.0 * clock.dt).min(health.full);
    }

    // ---- the gun
    let armed = foe.is_some() || keeps.is_some();
    if armed && !n.armed {
        n.armed = true;
        out.give.write(GiveWeapon { who: n.who, weapon: GUN.into(), rounds: 72 });
    } else if !armed && std::mem::take(&mut n.armed) {
        out.take.write(TakeWeapon { who: n.who, weapon: GUN });
    }

    // ---- in a car: whoever shoots at it is answered by `fight::fire_back`
    let follows = n.order == Order::Follow;
    if let Some(s) = my_seat.filter(|s| s.seat == 0) {
        n.last = Some(s.car);
    }
    n.shot -= clock.dt;
    if let Some(s) = seated {
        n.rode = true;
        if let (Some(chest), Ok((_, b, ..))) = (foe.filter(|_| s.seat > 0 && !n.holds && n.shot <= 0.0), cars.get(s.car)) {
            let along = (body.at - b.at).dot(Quat::from_rotation_y(b.yaw) * Vec3::Z).clamp(-b.half.z, b.half.z);
            let seat = Seat { at: b.at, yaw: b.yaw, half: b.half, seat: s.seat, along };
            if seat.reaches(chest) && chest.distance(seat.muzzle()) < SHOOTS && clear(&town, seat.muzzle(), chest) {
                n.shot = SHOT_EVERY;
                out.attack.write(Attack { who: n.who, target: chest, skill: f.skill * 0.8 });
            }
        }
        if let Some(w) = n.wheel.as_ref().filter(|w| w.car == s.car) {
            let stands = cars.get(s.car).is_ok_and(|c| c.1.velocity.length() < 1.0);
            // Beside the wheel they get out to change seats; at it they stay as long as the player is about.
            let done = match () {
                _ if s.seat != 0 || w.over => true,
                _ if w.fetch || w.came || !follows || my_seat.is_some() => false,
                _ if w.own => far < 40.0,
                _ => far > LEAVES_CAR,
            };
            if done && stands && now - n.asked > 1.0 {
                n.asked = now;
                if w.over || w.own {
                    n.wheel = None;
                }
                out.get_out.write(GetOut { who: n.who, dive: false });
            }
            return;
        }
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

    if sitting.has(n.who) || n.aboard {
        return;
    }
    // Eating, or handing something over.
    if n.moment.is_some() && foe.is_none() {
        act.set_if_neq(Act::Move);
        *walk = Walk { way: Vec2::ZERO, speed: 0.0, face: Some(facing(at, mine)), jump: false };
        return;
    }

    // ---- at a lock: `locks::opens`
    if n.job.is_some() && foe.is_none() {
        return;
    }

    // ---- in a game against the player
    if let Some((to, face, most)) = n.plays {
        let off = to - at;
        let gap = off.length();
        let speed = if gap > 0.04 { (gap * 5.0).min(if gap > 3.0 { most.max(3.6) } else { most.clamp(1.7, 3.6) }) } else { 0.0 };
        // Straight there, or round what is between.
        let near = plans(&cars, body.at);
        let way = if gap < 0.8 || nav::clear(&town.solids, body.at, to, &near) {
            off.normalize_or_zero()
        } else {
            n.walker.way(&town.solids, &near, body.at, to, now, clock.dt, &mut 1)
        };
        act.set_if_neq(Act::Move);
        *walk = Walk { way, speed: if way == Vec2::ZERO { 0.0 } else { speed }, face: Some(face), jump: false };
        return;
    }

    // ---- to the car
    let ride = my_seat.filter(|_| follows).and_then(|s| cars.get(s.car).ok());
    // A car of their own, when the player's is full.
    let full = ride.is_some_and(|(_, b, v, off)| !off && free_seat(v, off, 1).is_none() && b.velocity.length() > 2.0);
    if full && n.wheel.is_none() && now > n.looked {
        n.looked = now + 3.0;
        if let Some(car) = a_car(&kept, &cars, body.at) {
            n.wheel = Some(Wheel::new(car, true, now));
            say(&mut out.say, n.friend, "Go on, I'll follow you.");
        }
    }
    let wheel = n.wheel.as_ref().map(|w| (w.car, w.own, w.over)).filter(|_| n.order != Order::Leave);
    let wheel = wheel.and_then(|(car, own, over)| {
        let (_, b, v, _) = cars.get(car).ok().filter(|_| !over)?;
        // On foot beside the player until they go back to the car, or at once when told to wait there.
        let wanted = v.seats[0].is_none() && body.at.distance(b.at) < TAKES * 1.5;
        (wanted && (own || !follows || my_seat.is_some_and(|s| s.car == car) || my.at.distance(b.at) < TO_WHEEL)).then_some((car, b, own))
    });
    if wheel.is_none() && n.wheel.as_ref().is_some_and(|w| w.over || w.own) {
        n.wheel = None;
    }
    let mut goal: Option<(Vec2, f32)> = None;
    if let Some((car, b, own)) = wheel {
        let plan = Plan { at: flat(b.at), yaw: b.yaw, half: Vec2::new(b.half.x, b.half.z) };
        let gap = (plan.local(at).abs() - plan.half).max(Vec2::ZERO).length();
        if gap < AT_CAR && b.velocity.length() < 1.0 && now - n.asked > 1.2 {
            n.asked = now;
            out.get_in.write(GetIn { who: n.who, car, seat: 0, force: own });
        }
        // To the driver's door.
        let door = plan.at - oc_police::right(b.yaw) * (b.half.x + 0.7) + oc_police::ahead(b.yaw) * 0.3;
        goal = Some((door, if own { 5.0 } else { 3.2 }));
    } else if let Some((car, b, v, off_road)) = ride {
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
    if let Some(chest) = keeps.filter(|_| foe.is_none()) {
        // The gun on the keeper, from where they see them.
        let eye = body.at + Vec3::Y * 1.5;
        if chest.distance(eye) < 9.0 && clear(&town, eye, chest) {
            (goal, face) = (None, Some(facing(at, flat(chest))));
            pose = Act::Aim(((chest.y - eye.y) / chest.distance(eye).max(0.5)).asin());
        } else {
            goal = Some((flat(chest), 3.2));
        }
    }
    if foe.is_none() || wheel.is_some() || ride.is_some() {
        n.cover = (None, 0.0);
    } else if let Some(chest) = foe.filter(|_| now - n.cover.1 > 1.5) {
        let place = cover(&town.solids, &plans(&cars, body.at), body.at, flat(chest));
        // Not so far away that the player stands alone.
        n.cover = (place.filter(|q| !follows || q.distance(mine) < 16.0), now);
    }
    let mut ducks = false;
    if let Some(q) = n.cover.0 {
        // Up to shoot, and down again.
        let there = q.distance(at) < 0.5;
        ducks = there && (n.holds || (now + f64::from(f.seed % 7)) % 3.4 < 1.5);
        goal = (!there).then_some((q, 4.4));
    }
    if ducks {
        (pose, face) = (Act::Cover, foe.map(|chest| facing(at, flat(chest))));
    } else if let Some(chest) = foe.filter(|_| !n.holds) {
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
            if far < 14.0 && n.cover.0.is_none() && wheel.is_none() {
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
            let way = match piers::next(at, to) {
                piers::Next::Land(to) => n.walker.way(&town.solids, &near, body.at, to, now, clock.dt, &mut 1),
                piers::Next::Straight(to) if to.distance(at) < 0.15 => Vec2::ZERO,
                piers::Next::Straight(to) => (to - at).normalize_or_zero(),
            };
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
    // Whoever knows the player well keeps their eyes open wider.
    let better = p.now.as_ref().map_or(0.0, |n| p.bonds[n.friend].points.max(0) as f32 * 0.4);
    let Some(n) = &mut p.now else { return };
    let Ok(body) = folk.get(n.who) else { return };
    if n.down.is_some() || n.order == Order::Leave || n.foe.is_some() || clock.seconds - n.warned < WARNS {
        return;
    }
    let (eye, sees) = (body.at + Vec3::Y * 1.6, FRIENDS[n.friend].eyes + better);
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
    (p.coming, p.dance, p.lost) = (None, None, false);
    p.bonds = parts.0.get(OWNER).map(bonds).unwrap_or_default();
}
/// Each friend as they were kept; whoever was not known then is new.
fn bonds(kept: &serde_json::Value) -> [Bond; FRIENDS.len()] {
    let kept: Vec<Bond> = serde_json::from_value(kept.clone()).unwrap_or_default();
    std::array::from_fn(|i| kept.get(i).copied().unwrap_or_default())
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

    const NONE: Offer = Offer { drive: None, away: false, cash: 0, lure: None, rounds: None, lock: None };

    /// They have a mind of their own about whom to shoot.
    #[test]
    fn a_friend_does_not_shoot_whoever_only_stands_there() {
        assert!(agrees(Role::Civilian, &Act::Move, 100, 5).is_err());
        assert!(agrees(Role::Civilian, &Act::Aim(0.0), 0, 0).is_ok());
        assert!(agrees(Role::Criminal, &Act::Move, 0, 0).is_ok());
        assert!(agrees(Role::Criminal, &Act::HandsUp, 50, 0).is_err());
        assert!(agrees(Role::Officer, &Act::Move, 0, 0).is_err());
        assert!(agrees(Role::Officer, &Act::Move, TRUSTS, 0).is_ok() && agrees(Role::Officer, &Act::Move, 0, 1).is_ok());
    }

    #[test]
    fn cover_is_behind_the_car_and_not_before_it() {
        let car = Plan { at: Vec2::new(0.0, 5.0), yaw: std::f32::consts::FRAC_PI_2, half: Vec2::new(1.0, 2.2) };
        let world = Solids::from_boxes(vec![]);
        let q = cover(&world, &[car], Vec3::ZERO, Vec2::new(0.0, 20.0)).expect("a place");
        assert!(q.y < 4.0 && q.distance(car.at) < 3.0, "{q}");
        assert!(cover(&world, &[], Vec3::ZERO, Vec2::new(0.0, 20.0)).is_none());
    }

    /// The wheel is only offered with a car at hand, and only one who sits in a car elsewhere can fetch somebody.
    #[test]
    fn the_wheel_is_in_the_menu_when_there_is_a_car() {
        let mut p = Partner { now: Some(Now::new(Entity::PLACEHOLDER, 0, 0.0)), ..default() };
        let has = |p: &Partner, o: Offer, pick: Pick| rows(p, false, 0.0, &o).iter().any(|r| r.0 == pick && !r.1.greyed);
        assert!(!has(&p, NONE, Pick::Drive(true)));
        assert!(!has(&p, Offer { drive: Some(Err("no")), ..NONE }, Pick::Drive(true)));
        assert!(has(&p, Offer { drive: Some(Ok(Entity::PLACEHOLDER)), ..NONE }, Pick::Drive(true)));
        p.now.as_mut().unwrap().wheel = Some(Wheel::new(Entity::PLACEHOLDER, false, 0.0));
        assert!(has(&p, NONE, Pick::Drive(false)) && !has(&p, NONE, Pick::Fetch));
        assert!(has(&p, Offer { away: true, ..NONE }, Pick::Fetch));
    }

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
        assert!(rows(&p, false, 10.0, &NONE).iter().all(|r| !r.1.greyed));
        assert!(rows(&p, true, 10.0, &NONE).iter().all(|r| r.1.greyed));
        p.bonds[1].away = 30.0;
        assert_eq!(rows(&p, false, 10.0, &NONE).iter().map(|r| r.1.greyed).collect::<Vec<_>>(), [false, true, false, false, false]);
        p.now = Some(Now::new(Entity::PLACEHOLDER, 0, 0.0));
        assert!(rows(&p, false, 10.0, &NONE).iter().all(|r| !matches!(r.0, Pick::Ring(_))));
    }

    /// Only the one who can do it offers it, and only with a lock at hand.
    #[test]
    fn only_a_friend_with_the_gift_opens_locks() {
        let with = |friend: usize, lock| {
            let p = Partner { now: Some(Now::new(Entity::PLACEHOLDER, friend, 0.0)), ..default() };
            rows(&p, false, 0.0, &Offer { lock, ..NONE }).iter().find(|r| r.0 == Pick::Open).map(|r| r.1.greyed)
        };
        let shop = || Some((locks::Lock::Shop(3), "The shop".to_string()));
        for (i, f) in FRIENDS.iter().enumerate() {
            assert_eq!(with(i, shop()), (f.gift == Gift::Picks).then_some(false));
            assert_eq!(with(i, None), (f.gift == Gift::Picks).then_some(true));
        }
    }

    /// A day kept when there were fewer friends is not forgotten.
    #[test]
    fn an_older_save_keeps_its_friends() {
        let old = [Bond { points: 12, ..default() }, Bond { owed: 90, ..default() }, default()];
        let new = bonds(&serde_json::to_value(old).unwrap());
        assert_eq!((new[0].points, new[1].owed, new[FRIENDS.len() - 1]), (12, 90, default()));
        assert_eq!(bonds(&serde_json::to_value(new).unwrap()), new);
        assert_eq!(bonds(&serde_json::Value::Null), <[Bond; FRIENDS.len()]>::default());
    }
}
