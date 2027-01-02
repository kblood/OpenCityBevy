//! Joins the robbing of shops: the staff's door, the safe behind it, the box of the alarm, the recorder and the camera over the
//! counter. What the keeper does about it is the economy's; what stands where is in `oc_economy::backroom`.
//!
//! Cost: nothing but one distance for each back room while the player is away from it.

use super::theft;
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use oc_economy::{
    backroom::{BACKS, Back, CAMERA_SEES, CAMERA_WIDE, Stand},
    dialog::Row,
    money,
    places::flat,
    wants as economy,
};
use oc_hacking::plugin::Hacks;
use oc_people::wants::Masked;
use oc_police::wants as police;
use oc_theft::{
    Dice,
    games::{Ease, Game, Keys, Word},
    plugin::Theft,
    wants::{Easier, Gear, Rehearsal, Working},
};
use serde::{Deserialize, Serialize};

const OWNER: &str = "robberies";
/// Over the counters, under the ways out of a burning car.
const RANK: u8 = 22;
/// From here on a back room is looked after.
const NEAR: f32 = 40.0;
/// So near one works at a thing, and opens a door.
const REACH: f32 = 1.1;
const AT_DOOR: f32 = 1.25;

const DRILL: i64 = 110;
const CHARGE: i64 = 90;
const MOST_CHARGES: u8 = 3;
/// Seconds of work: through the door of a safe, into the bag, over the tape.
const DRILLS: f32 = 12.0;
const PACKS: f32 = 1.5;
/// By ear: so many numbers to feel for on the dial, and then so many bolts to draw in their order.
const NUMBERS: u8 = 3;
const BOLTS: usize = 5;
const WIPES: f32 = 4.0;
const GRABS: f32 = 1.0;
/// So many stolen things one can carry, and so many more a friend takes.
const MOST_LOOT: usize = 6;
const FRIEND_TAKES: usize = 4;
pub const LADEN: &str = "YOU CAN CARRY NO MORE · A PAWNBROKER BUYS IT";
/// Seconds until a broken case with a live alarm has told the police, when nobody is there who would.
const RINGS: f32 = 8.0;
/// Seconds from the charge to the bang, how much of the money burns, and how near it hurts.
const FUSE: f32 = 5.0;
const BURNT: f32 = 0.25;
const BLAST: f32 = 4.5;
/// So long after the player has gone the shop is put in order: the safe shut, the recorder and the alarm on.
const TIDIED: f32 = 65.0;

pub struct RobJoin;
impl Plugin for RobJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Robberies>()
            .add_systems(Update, hold.after(Phase::Input).before(Phase::Think))
            .add_systems(
                Update,
                (load, doors, work, fuses, fence)
                    .chain()
                    .in_set(Phase::Think)
                    .after(oc_theft::plugin::LockWork)
                    .run_if(resource_exists::<Town>),
            )
            .add_systems(Update, (camera, told).chain().in_set(Phase::React).run_if(resource_exists::<Town>))
            .add_systems(Update, (draw.run_if(resource_exists::<Town>), save).in_set(Phase::Show).after(theft::board));
    }
}

/// What is left of a shop's safe, and what was done behind its counter.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Place {
    /// How much of the money is gone, 0 to 1.
    missing: f32,
    open: bool,
    alarm_off: bool,
    recorder_off: bool,
    /// The glass case is broken, and how much of its goods is gone.
    broken: bool,
    taken: f32,
    #[serde(skip)]
    now: Now,
}
/// What nobody needs to keep.
#[derive(Clone, Debug, Default, PartialEq)]
struct Now {
    /// The staff's door is meant to stand open, and how far it and that of the safe are.
    ajar: bool,
    door: f32,
    safe: f32,
    /// Seconds with nobody at the door.
    alone: f32,
    /// Seconds until the charge goes off.
    fuse: Option<f32>,
    /// Seconds the broken case still rings.
    rings: f32,
    /// The recorder has the player on it.
    picture: bool,
    /// It was told that there is a picture.
    seen: bool,
    away: f32,
    noise: bool,
    drawn: Option<[i32; 7]>,
}
impl Place {
    fn money(&self, back: &Back, dice: &mut Dice) -> i64 {
        (dice.between(back.money.0, back.money.1) * (1.0 - self.missing)).round() as i64
    }
    /// Time passes: the takings of a day come back, and with nobody there the shop is put in order.
    fn wait(&mut self, back: &Back, away: bool, dt: f32) {
        self.now.away = if away { self.now.away + dt } else { 0.0 };
        if !self.open {
            self.missing = (self.missing - dt / back.refill).max(0.0);
        }
        if !self.broken {
            self.taken = (self.taken - dt / back.refill).max(0.0);
        }
        if self.now.away > TIDIED {
            *self = Place {
                missing: self.missing,
                taken: self.taken,
                now: Now { away: self.now.away, drawn: self.now.drawn, ..default() },
                ..default()
            };
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Task {
    Dial,
    Drill,
    Pack,
    Alarm,
    Wipe,
    /// What lies in the broken case.
    Grab,
}
#[derive(Debug)]
struct Job {
    place: usize,
    task: Task,
    game: Game,
    /// Until the drill is heard again.
    noise: f32,
}

/// Something stolen that a pawnbroker pays for, once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Loot {
    id: u32,
    what: String,
    worth: i64,
}

/// What the player carries for it, and how each shop stands.
#[derive(Resource, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Robberies {
    drill: bool,
    charges: u8,
    places: Vec<Place>,
    loot: Vec<Loot>,
    /// Things stolen so far: each has its number.
    count: u32,
    #[serde(skip)]
    job: Option<Job>,
    /// The safe whose menu is open.
    #[serde(skip)]
    choosing: Option<usize>,
    /// A friend is there who carries some of it.
    #[serde(skip)]
    helped: bool,
    #[serde(skip)]
    dice: Dice,
    /// The last press must end before a new one counts.
    #[serde(skip)]
    fresh: bool,
}
impl Robberies {
    /// What the robbery is doing now, for the play's log.
    pub fn describe(&self) -> String {
        format!("{:?}", self.job)
    }

    /// The arrow that is up now, in the alarm or the bolts (the play's `sign` verb reads it).
    pub fn shown_sign(&self) -> Option<oc_theft::games::Sign> {
        match &self.job {
            Some(Job { game: Game::Signs { row, done, .. }, .. }) => row.get(*done).copied(),
            _ => None,
        }
    }

    /// What the workshops sell for it.
    pub fn for_sale(&self) -> [Row; 2] {
        [
            Row::new("rob-drill", "Safe drill", DRILL)
                .note("Goes through any safe in 12 seconds. Heard next door")
                .refused(self.drill.then_some("You already have one")),
            Row::new("rob-charge", "Charge", CHARGE)
                .note("Opens a safe at once, and burns some of what is in it")
                .refused((self.charges >= MOST_CHARGES).then_some("Your pocket is full of them")),
        ]
    }
    pub fn bought(&mut self, id: &str) {
        match id {
            "rob-drill" => self.drill = true,
            "rob-charge" => self.charges = (self.charges + 1).min(MOST_CHARGES),
            _ => {}
        }
    }
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.choosing.is_some()
    }
    pub fn laden(&self) -> bool {
        self.loot.len() >= MOST_LOOT + if self.helped { FRIEND_TAKES } else { 0 }
    }
    /// Whether a friend is there to carry; `lost` when they are gone with what they had. Tells whether that was anything.
    pub fn helped(&mut self, by: bool, lost: bool) -> bool {
        self.helped = by;
        let had = lost && self.loot.len() > MOST_LOOT;
        if had {
            self.loot.truncate(MOST_LOOT);
        }
        had
    }
    pub fn keep(&mut self, what: &str, worth: i64) {
        self.count += 1;
        self.loot.push(Loot { id: self.count, what: what.into(), worth });
    }
    /// Takes a thing away by the id of its row. Nothing is there twice.
    fn let_go(&mut self, row: &str) -> Option<Loot> {
        let i = self.loot.iter().position(|l| l.row() == row)?;
        Some(self.loot.remove(i))
    }
    fn fill(&mut self) {
        self.places.resize_with(BACKS.len(), default);
    }
    fn stop(&mut self) {
        self.job = None;
        self.choosing = None;
    }
}

impl Loot {
    fn row(&self) -> String {
        format!("loot-{}", self.id)
    }
}

/// Whether the picture shows somebody who stands there.
pub fn seen(town: &Town, view: &View, at: Vec3) -> bool {
    let to = at + Vec3::Y * 1.2 - view.eye;
    to.length() < 110.0 && view.forward.dot(to.normalize_or_zero()) > 0.35 && clear(town, view.eye, at + Vec3::Y * 1.2)
}

/// Whether nothing stands between two places.
pub fn clear(town: &Town, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length();
    far < 0.5 || town.solids.sweep(from, way / far, far, 0.02) > far - 0.3
}
pub fn floor(town: &Town, back: &Back) -> f32 {
    town.solids.ground(back.at(back.way[0]), 1.0, 0.0)
}

/// The keys belong to the running work, after a pause as before it. False when somebody else has them now.
pub fn keep_keys(pressed: &mut Pressed, menu: &Menu, works: bool, ours: &mut bool) -> bool {
    let free = menu.owner.is_empty();
    let stays = match pressed.focus {
        Focus::Paused => return true,
        Focus::Game | Focus::Play => free,
        _ => false,
    };
    if works && stays {
        (pressed.focus, *ours) = (Focus::Play, true);
    } else if std::mem::take(ours) && pressed.focus == Focus::Play {
        pressed.focus = if free { Focus::Game } else { Focus::Menu };
        pressed.just.clear();
    }
    stays
}
fn hold(mut pressed: ResMut<Pressed>, menu: Res<Menu>, mut r: ResMut<Robberies>, mut ours: Local<bool>) {
    let works = r.job.is_some();
    if (works || *ours) && !keep_keys(&mut pressed, &menu, works, &mut ours) {
        r.job = None;
    }
}

type Hero = (Entity, &'static mut Body, &'static Act, Option<&'static Seated>, Has<Dead>);

#[derive(SystemParam)]
struct Out<'w> {
    notice: MessageWriter<'w, Notice>,
    sound: MessageWriter<'w, PlaySound>,
    pay: MessageWriter<'w, Pay>,
    takings: MessageWriter<'w, economy::Takings>,
    crime: MessageWriter<'w, Crime>,
}
impl Out<'_> {
    fn play(&mut self, name: &str, at: Vec3, volume: f32, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
    }
    fn note(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: true });
    }
}

/// The staff's door: the player opens and shuts it, and the keeper with a gun in the back finds it open.
fn doors(
    (town, clock): (Res<Town>, Res<Clock>),
    mut r: ResMut<Robberies>,
    hacks: Res<Hacks>,
    (mut pressed, mut prompt): (ResMut<Pressed>, ResMut<Prompt>),
    player: Query<&Body, (With<Player>, Without<Seated>, Without<Dead>)>,
    staff: Query<(&Body, &Person), (Without<Player>, Without<Dead>)>,
    who: Query<Entity, With<Player>>,
    mut calls: MessageWriter<economy::Witnessed>,
    mut out: Out,
) {
    r.fill();
    let busy = r.job.is_some();
    for (k, (back, p)) in BACKS.iter().zip(&mut r.places).enumerate() {
        let me = player.single().ok().map(|b| flat(b.at));
        let far = me.map_or(f32::MAX, |m| m.distance(back.door_at()));
        p.wait(back, far > NEAR, clock.dt);
        if far > NEAR {
            continue;
        }
        let at = back.door_at();
        let hinge = Vec3::new(at.x, floor(&town, back) + 1.0, at.y);
        // With nobody there to phone, the alarm does it.
        if p.now.rings > 0.0 {
            p.now.rings -= clock.dt;
            let counter = back.shop().counter;
            let watched = staff.iter().any(|(b, who)| who.role == Role::Shopkeeper && flat(b.at).distance(counter) < 14.0);
            if p.now.rings <= 0.0
                && !p.alarm_off
                && !crate::hacking::alarm_off(&hacks, k)
                && !watched
                && let Ok(by) = who.single()
            {
                let crime = Crime { kind: CrimeKind::Burglary, by, victim: None, at: Vec3::new(counter.x, hinge.y, counter.y) };
                calls.write(economy::Witnessed { who: by, crime, calls_in_seconds: 0.0 });
            }
        }
        let inside = staff.iter().any(|(b, who)| who.role == Role::Shopkeeper && back.holds(flat(b.at)));
        let staff = staff.iter().any(|(b, who)| matches!(who.role, Role::Shopkeeper | Role::Officer) && flat(b.at).distance(at) < 1.6);
        // It falls shut behind whoever went through, as such doors do, but not on a keeper who was sent in.
        p.now.alone = if staff || inside || far < 1.6 { 0.0 } else { p.now.alone + clock.dt };
        if staff && !p.now.ajar || p.now.ajar && p.now.alone > 0.8 {
            p.now.ajar = !p.now.ajar;
            out.play("door", hinge, 0.6, 1.0);
        }
        let clear = p.now.ajar && far < 0.75;
        if far < AT_DOOR && !clear && !busy {
            let line = if p.now.ajar { "E  SHUT THE DOOR" } else { "E  OPEN THE DOOR · STAFF ONLY" };
            prompt.offer(RANK - 2, line);
            if pressed.takes(Action::Interact, &prompt, line) {
                p.now.ajar = !p.now.ajar;
                out.play("door", hinge, 0.6, 1.0);
            }
        }
        let to = |now: f32, open: bool| (now + if open { 2.6 } else { -2.6 } * clock.dt).clamp(0.0, 1.0);
        (p.now.door, p.now.safe) = (to(p.now.door, p.now.ajar), to(p.now.safe, p.open));
    }
}

/// Listens, drills, blows up; empties, cuts and wipes.
fn work(
    (town, clock, easier, script, theft, key): (Res<Town>, Res<Clock>, Res<Easier>, Res<Rehearsal>, Res<Theft>, Res<KeyTime>),
    mut rob: ResMut<Robberies>,
    (mut pressed, mut menu, mut prompt): (ResMut<Pressed>, ResMut<Menu>, ResMut<Prompt>),
    mut working: ResMut<Working>,
    hacks: Res<Hacks>,
    mut player: Query<Hero, With<Player>>,
    mut opened: MessageReader<economy::SafeOpened>,
    mut out: Out,
) {
    let r = &mut *rob;
    for o in opened.read() {
        if let Some(i) = BACKS.iter().position(|b| b.shop == o.0) {
            r.places[i].open = true;
            out.play("click", BACKS[i].point(BACKS[i].safe.hands, floor(&town, &BACKS[i])), 0.9, 0.6);
        }
    }
    let Ok((me, mut body, act, seated, dead)) = player.single_mut() else { return };
    let calm = seated.is_none() && !dead && !matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::Flinch);
    let my = flat(body.at);
    let at_case = |b: &Back| b.case.as_ref().is_some_and(|c| b.at(c.stand.feet).distance(my) < REACH);
    let here = BACKS.iter().position(|b| b.holds(my) || at_case(b)).filter(|_| calm && !theft.busy());
    let menu_ours = r.choosing.is_some();
    let Some(i) = here.filter(|i| r.job.as_ref().is_none_or(|j| j.place == *i)) else {
        leave(r, &mut pressed, &mut menu, menu_ours);
        return;
    };
    let back = &BACKS[i];
    let low = floor(&town, back);
    let at = |s: &Stand| back.at(s.feet).distance(my) < REACH;
    if r.dice.0 == 0 {
        r.dice = Dice((clock.seconds * 1000.0) as u32 | 1);
    }
    if pressed.focus == Focus::Paused {
        return;
    }
    let hold_down = [Action::Jump, Action::Fire, Action::Handbrake].iter().any(|a| pressed.is(*a));
    r.fresh |= !hold_down;

    let mut begin: Option<(Task, Game)> = None;
    if r.job.is_none() && r.choosing.is_none() {
        let laden = r.laden();
        let p = &mut r.places[i];
        let mut asks = |line: &str| {
            prompt.offer(RANK, line);
            pressed.takes(Action::Interact, &prompt, line)
        };
        if at(&back.safe) && p.now.fuse.is_none() {
            if !p.open {
                if asks("E  WORK ON THE SAFE") {
                    r.choosing = Some(i);
                    *menu = Menu { owner: OWNER.into(), beside: true, title: "SAFE".into(), ..default() };
                    pressed.focus = Focus::Menu;
                    pressed.just.clear();
                    return;
                }
            } else if p.missing < 1.0 && back.goods.is_some() && laden {
                prompt.offer(RANK, LADEN);
            } else if p.missing < 1.0 && asks("E  EMPTY THE SAFE") {
                begin = Some((Task::Pack, Game::Timed { done: 0.0, all: PACKS }));
            }
        } else if at(&back.recorder) && !p.recorder_off && asks("E  WIPE THE RECORDER") {
            begin = Some((Task::Wipe, Game::Hold { done: 0.0, all: WIPES }));
        } else if at(&back.alarm) && !p.alarm_off && asks("E  CUT OFF THE ALARM") {
            begin = Some((Task::Alarm, Game::signs(&mut r.dice, 4, key.0)));
        } else if at_case(back) {
            if !p.broken {
                if asks("E  BREAK THE GLASS") {
                    (p.broken, p.now.rings) = (true, RINGS);
                    let glass = back.case.as_ref().map_or(body.at, |c| back.point(c.stand.hands, low));
                    out.play("glass", glass, 1.0, 1.0);
                    out.crime.write(Crime { kind: CrimeKind::Burglary, by: me, victim: None, at: body.at });
                    if !p.alarm_off && !crate::hacking::alarm_off(&hacks, i) {
                        out.note("THE ALARM RINGS");
                    }
                }
            } else if p.taken < 1.0 && laden {
                prompt.offer(RANK, LADEN);
            } else if p.taken < 1.0 && asks("E  TAKE WHAT IS IN IT") {
                begin = Some((Task::Grab, Game::Timed { done: 0.0, all: GRABS }));
            }
        }
    }

    if r.choosing.is_some() {
        if menu.owner != OWNER || pressed.now(Action::Back) || !at(&back.safe) {
            leave(r, &mut pressed, &mut menu, true);
            return;
        }
        let have = |n: u8| if n > 0 { format!("{n} left") } else { "you have none".into() };
        let row = |text: &str, right: String, greyed: bool| MenuRow { text: text.into(), right, greyed };
        let rows = vec![
            row("Listen at the dial", "quiet".into(), false),
            row("Drill", if r.drill { "loud".into() } else { have(0) }, !r.drill),
            row("Blow it open", have(r.charges), r.charges == 0),
        ];
        let step = usize::from(pressed.now(Action::Down)) + 2 * usize::from(pressed.now(Action::Up));
        menu.chosen = (menu.chosen.min(2) + step) % 3;
        if step > 0 {
            out.sound.write(PlaySound { name: "menu-move".into(), at: None, volume: 0.5, pitch: 1.0 });
        }
        let refused = rows[menu.chosen].greyed;
        menu.note = if refused { "The workshops sell them".into() } else { String::new() };
        menu.rows = rows;
        if !pressed.now(Action::Accept) {
            return;
        }
        if refused {
            out.sound.write(PlaySound { name: "menu-denied".into(), at: None, volume: 0.5, pitch: 1.0 });
            return;
        }
        let chosen = menu.chosen;
        leave(r, &mut pressed, &mut menu, true);
        out.crime.write(Crime { kind: CrimeKind::Burglary, by: me, victim: None, at: body.at });
        match chosen {
            0 => begin = Some((Task::Dial, Game::pick(&mut r.dice, NUMBERS))),
            1 => begin = Some((Task::Drill, Game::Hold { done: 0.0, all: DRILLS })),
            _ => {
                r.charges -= 1;
                r.places[i].now.fuse = Some(FUSE);
                out.note("GET AWAY FROM IT!");
                return;
            }
        }
    }

    if let Some((task, game)) = begin {
        let game = if easier.0 == Ease::Hold { game.held() } else { game };
        r.job = Some(Job { place: i, task, game, noise: 0.0 });
        r.fresh = false;
        pressed.focus = Focus::Play;
        pressed.just.clear();
    }
    let Some(job) = &mut r.job else { return };
    if pressed.now(Action::Interact) || pressed.now(Action::EnterCar) || pressed.now(Action::Back) {
        leave(r, &mut pressed, &mut menu, false);
        return;
    }
    let (stand, title) = match job.task {
        Task::Dial if matches!(job.game, Game::Signs { .. }) => (&back.safe, "THE BOLTS"),
        Task::Dial => (&back.safe, "THE DIAL"),
        Task::Drill => (&back.safe, "DRILL"),
        Task::Pack => (&back.safe, "THE SAFE"),
        Task::Alarm => (&back.alarm, "THE ALARM"),
        Task::Wipe => (&back.recorder, "THE RECORDER"),
        Task::Grab => (&back.case.as_ref().expect("somebody is at it").stand, "THE CASE"),
    };
    // Whoever works at something looks at it.
    let turn = (back.yaw(stand) - body.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    body.yaw += turn * (8.0 * clock.dt).min(1.0);
    let hands = back.point(stand.hands, low);
    let keys = match script.0 {
        Some(_) => job.game.answer(),
        None => Keys { x: pressed.step.x, y: pressed.step.y, hold: hold_down && r.fresh },
    };
    let wide = theft.kit.hand() * if easier.0 == Ease::Wide { 2.0 } else { 1.0 };
    let word = job.game.step(keys, clock.dt, wide, &mut r.dice);
    job.noise -= clock.dt;
    let drills = job.task == Task::Drill && keys.hold;
    r.places[i].now.noise = drills;
    if drills && job.noise <= 0.0 {
        job.noise = 0.5;
        out.play("starter", hands, 0.7, 1.6);
        out.crime.write(Crime { kind: CrimeKind::Burglary, by: me, victim: None, at: body.at });
    }
    match word {
        Word::Works => {
            *working = Working {
                title: title.into(),
                hint: format!("{} · {{interact}}: leave it", job.game.hint()),
                parts: job.game.picture(),
                gear: match job.task {
                    Task::Drill => Some(Gear::Drill),
                    Task::Alarm => Some(Gear::Cutters),
                    _ => None,
                },
                ..default()
            };
        }
        Word::Slip | Word::Twist => {
            r.fresh = false;
            out.play("click", hands, 0.7, 0.5);
        }
        Word::Done if job.task == Task::Dial && matches!(job.game, Game::Pick { .. }) => {
            job.game = Game::signs(&mut r.dice, BOLTS, key.0);
            out.play("click", hands, 1.0, 0.8);
            out.note("THE NUMBERS ARE RIGHT · NOW THE BOLTS");
        }
        Word::Done => {
            let task = job.task;
            leave(r, &mut pressed, &mut menu, false);
            // The key that did it is still down: it must not shoot.
            pressed.down.clear();
            let p = &mut r.places[i];
            p.now.noise = false;
            match task {
                Task::Dial | Task::Drill => {
                    p.open = true;
                    out.play("click", hands, 1.0, 0.6);
                    out.note("THE SAFE IS OPEN");
                }
                Task::Pack => {
                    let cash = p.money(back, &mut r.dice);
                    p.missing = 1.0;
                    if let Some(what) = back.goods {
                        r.keep(what, cash);
                        out.note(format!("{} · A pawnbroker pays {}", what.to_uppercase(), money::dollars(cash)));
                        out.play("click", hands, 0.9, 1.5);
                        return;
                    }
                    out.takings.write(economy::Takings(cash));
                    out.pay.write(Pay { amount: cash, why: format!("The safe of {}", back.shop().name) });
                    out.play("till", hands, 1.0, 1.0);
                }
                Task::Grab => {
                    let Some(case) = &back.case else { return };
                    let worth = (r.dice.between(case.money.0, case.money.1) * (1.0 - p.taken)).round() as i64;
                    p.taken = 1.0;
                    r.keep(case.what, worth);
                    out.note(format!("{} · A pawnbroker pays {}", case.what.to_uppercase(), money::dollars(worth)));
                    out.play("click", hands, 0.9, 1.5);
                }
                Task::Alarm => {
                    p.alarm_off = true;
                    out.note("THE ALARM IS DEAD");
                    out.play("click", hands, 0.9, 1.3);
                }
                Task::Wipe => {
                    (p.recorder_off, p.now.picture) = (true, false);
                    out.note("NOBODY WAS HERE");
                    out.play("click", hands, 0.9, 1.0);
                }
            }
        }
    }
}

/// The pawnbroker buys what was stolen; the police take it, and so does a death.
fn fence(
    mut r: ResMut<Robberies>,
    mut list: ResMut<economy::Fence>,
    (mut fenced, mut arrested): (MessageReader<economy::Fenced>, MessageReader<police::Arrested>),
    player: Query<(Entity, Has<Dead>), With<Player>>,
    mut out: Out,
) {
    for f in fenced.read() {
        if let Some(l) = r.let_go(&f.0) {
            out.takings.write(economy::Takings(l.worth));
            out.pay.write(Pay { amount: l.worth, why: format!("Three Rings Pawn · {}", l.what) });
        }
    }
    let Ok((me, dead)) = player.single() else { return };
    let caught = arrested.read().filter(|a| a.who == me).count() > 0;
    if (dead || caught) && !r.loot.is_empty() {
        r.loot.clear();
        if caught {
            out.note("THE POLICE TOOK WHAT YOU STOLE");
        }
    }
    let row = |l: &Loot| Row {
        payout: true,
        ..Row::new(l.row(), format!("Sell: {}", l.what), l.worth).note("No questions. He remembers whose it was")
    };
    list.set_if_neq(economy::Fence(r.loot.iter().map(row).collect()));
}

/// The hands leave the work, and the keys go back to the game.
fn leave(r: &mut Robberies, pressed: &mut Pressed, menu: &mut Menu, ours: bool) {
    let mut had = r.job.is_some();
    if ours && menu.owner == OWNER {
        *menu = Menu::default();
        had = true;
    }
    r.stop();
    r.places.iter_mut().for_each(|p| p.now.noise = false);
    if had && matches!(pressed.focus, Focus::Play | Focus::Menu) && menu.owner.is_empty() {
        pressed.focus = Focus::Game;
        pressed.just.clear();
    }
}

/// The charges on the safes burn down.
fn fuses(
    (town, clock): (Res<Town>, Res<Clock>),
    mut r: ResMut<Robberies>,
    people: Query<(Entity, &Body), Without<Dead>>,
    player: Query<Entity, With<Player>>,
    (mut effect, mut alarm, mut hurt): (MessageWriter<Effect>, MessageWriter<Alarm>, MessageWriter<Hurt>),
    mut out: Out,
) {
    let by = player.single().ok();
    for (back, p) in BACKS.iter().zip(&mut r.places) {
        let Some(left) = &mut p.now.fuse else { continue };
        let at = back.point(back.safe.hands, floor(&town, back));
        let was = left.ceil();
        *left -= clock.dt;
        if left.ceil() < was {
            out.play("click", at, 0.9, 1.8);
        }
        if *left > 0.0 {
            continue;
        }
        p.now.fuse = None;
        p.open = true;
        p.missing = 1.0 - (1.0 - p.missing) * (1.0 - BURNT);
        effect.write(Effect { kind: Fx::Blast, at, way: Vec3::Y, size: 0.6 });
        alarm.write(Alarm { at, kind: AlarmKind::Blast, by, reach: 90.0 });
        for (who, body) in &people {
            let way = body.at + Vec3::Y - at;
            let far = way.length();
            if far < BLAST && clear(&town, at + way.normalize_or_zero() * 0.4, body.at + Vec3::Y) {
                let share = 1.0 - far / BLAST;
                let push = way.normalize_or_zero() * 6.0 * share;
                hurt.write(Hurt { who, by, amount: 90.0 * share, how: Harm::Blast, at: body.at + Vec3::Y, push });
            }
        }
    }
}

/// The camera over the counter keeps what it sees of a crime, as long as the recorder runs.
fn camera(
    town: Res<Town>,
    mut r: ResMut<Robberies>,
    mut hacks: ResMut<Hacks>,
    mut crimes: MessageReader<Crime>,
    player: Query<(Entity, &Body), With<Player>>,
) {
    let Ok((me, body)) = player.single() else { return crimes.clear() };
    let mine = crimes.read().filter(|c| c.by == me).count() > 0;
    if !mine {
        return;
    }
    for (k, (back, p)) in BACKS.iter().zip(&mut r.places).enumerate() {
        // A camera on loop, by the hacking app, keeps nothing of the player.
        if p.recorder_off || p.now.picture || crate::hacking::looped(&hacks, k) {
            continue;
        }
        let eye = back.point(back.camera, floor(&town, back));
        let to = body.at + Vec3::Y * 1.3 - eye;
        let looks = (back.shop().counter - flat(eye)).normalize_or_zero();
        p.now.picture = to.length() < CAMERA_SEES
            && flat(to).normalize_or_zero().dot(looks) > CAMERA_WIDE
            && clear(&town, eye + to.normalize_or_zero() * 0.4, body.at + Vec3::Y * 1.3);
        if p.now.picture {
            // Fresh footage: what was wiped before is gone, and this is kept.
            hacks.wiped.retain(|&w| w != k as u32 + 1);
        }
    }
}

/// The keeper's call is over. With a picture the police know more than the keeper could tell.
fn told(
    mut r: ResMut<Robberies>,
    hacks: Res<Hacks>,
    mut calls: MessageReader<economy::Witnessed>,
    masked: Option<Res<Masked>>,
    looks: Res<police::Appearance>,
    mut pictured: MessageWriter<police::Pictured>,
    mut notice: MessageWriter<Notice>,
    mut soon: Local<Vec<(f32, police::Pictured)>>,
    clock: Res<Clock>,
) {
    for c in calls.read() {
        for (k, (back, p)) in BACKS.iter().zip(&mut r.places).enumerate() {
            // The keeper tells where the robber went, which may be out in the street. Footage wiped since is told of as nothing.
            let blank = crate::hacking::wiped(&hacks, k);
            if !p.now.picture || blank || back.shop().counter.distance(flat(c.crime.at)) > 45.0 || masked.as_ref().is_some_and(|m| m.0) {
                continue;
            }
            if let Some(wears) = looks.0
                && !std::mem::replace(&mut p.now.seen, true)
            {
                soon.push((c.calls_in_seconds + 4.0, police::Pictured(wears)));
            }
        }
    }
    soon.retain_mut(|(left, picture)| {
        *left -= clock.dt;
        if *left <= 0.0 {
            pictured.write(*picture);
            notice.write(Notice { text: "THE POLICE HAVE YOUR PICTURE".into(), big: false, answer: false });
        }
        *left > 0.0
    });
}

/// The doors and the lamps, as they are now; and what the keepers may know.
fn draw(
    town: Res<Town>,
    mut r: ResMut<Robberies>,
    hacks: Res<Hacks>,
    mut blocks: MessageWriter<economy::Blocks>,
    mut rooms: ResMut<economy::BackRooms>,
) {
    let now = r.places.iter().enumerate().map(|(k, p)| economy::BackRoom {
        open: p.open || p.missing > 0.95,
        hushed: p.alarm_off || crate::hacking::alarm_off(&hacks, k),
        noise: p.now.noise || p.now.rings > RINGS - 1.0 || p.now.fuse.is_some_and(|f| f < 0.1),
    });
    rooms.set_if_neq(economy::BackRooms(now.collect()));
    let r = r.bypass_change_detection();
    for (k, (back, p)) in BACKS.iter().zip(&mut r.places).enumerate() {
        let quiet = p.alarm_off || crate::hacking::alarm_off(&hacks, k);
        let on = [!quiet, !p.recorder_off].map(i32::from);
        let lit = p.now.fuse.is_some_and(|f| f % 0.5 > 0.25);
        let look = [
            (p.now.door * 40.0) as i32,
            (p.now.safe * 40.0) as i32,
            on[0],
            on[1],
            i32::from(lit) + 2 * i32::from(p.now.fuse.is_some()),
            i32::from(p.broken),
            (p.taken * 10.0) as i32,
        ];
        if p.now.drawn == Some(look) {
            continue;
        }
        p.now.drawn = Some(look);
        let low = floor(&town, back);
        let mut list = back.leaf(p.now.door, low);
        list.extend(back.safe_door(p.now.safe, low));
        list.push(back.lamp(back.alarm.hands + Vec3::new(0.0, 0.15, 0.09), !quiet, low));
        list.push(back.lamp(back.recorder.hands + Vec3::new(0.15, -0.09, -0.06), !p.recorder_off, low));
        list.push(back.lamp(back.camera + Vec3::new(0.0, -0.09, -0.08), !p.recorder_off, low));
        list.extend(back.goods(p.broken, 1.0 - p.taken, low));
        if p.now.fuse.is_some() {
            list.push(back.lamp(back.safe.hands + Vec3::new(0.12, 0.0, -0.1), lit, low));
        }
        blocks.write(economy::Blocks { key: format!("robbery/leaf/{}", back.shop), blocks: list });
    }
}

fn load(mut restored: MessageReader<Restored>, parts: Res<SaveParts>, mut r: ResMut<Robberies>) {
    if restored.read().count() > 0 {
        *r = parts.0.get(OWNER).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        r.fill();
    }
}
fn save(mut saving: MessageReader<Saving>, mut parts: ResMut<SaveParts>, r: Res<Robberies>) {
    if saving.read().count() > 0
        && let Ok(kept) = serde_json::to_value(&*r)
    {
        parts.0.insert(OWNER.into(), kept);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_safe_fills_again_when_it_is_shut_and_the_shop_is_tidied_when_nobody_is_there() {
        let back = &BACKS[0];
        let mut p = Place { missing: 1.0, open: true, recorder_off: true, ..default() };
        p.wait(back, false, 100.0);
        assert!(p.open && p.missing == 1.0);
        p.wait(back, true, TIDIED + 1.0);
        assert!(!p.open && !p.recorder_off);
        p.wait(back, true, back.refill / 2.0);
        assert!((p.missing - 0.5).abs() < 0.01);
        let half = p.money(back, &mut Dice(1)) as f32;
        assert!(half >= back.money.0 * 0.45 && half <= back.money.1 * 0.55);
    }

    #[test]
    fn a_stolen_thing_is_kept_in_a_save_and_sold_once() {
        let mut r = Robberies::default();
        r.keep("Tray of rings", 200);
        r.keep("Handful of watches", 120);
        let mut r: Robberies = serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
        let row = r.loot[0].row();
        assert_eq!(r.let_go(&row).map(|l| l.worth), Some(200));
        assert!(r.let_go(&row).is_none() && r.loot.len() == 1);
        // A new one does not take the number of an old one.
        r.keep("Tray of rings", 90);
        assert!(r.loot.iter().all(|l| l.row() != row));
    }

    #[test]
    fn a_robbery_is_kept_in_a_save_but_not_the_door() {
        let mut r = Robberies { drill: true, charges: 2, ..default() };
        r.fill();
        (r.places[0].missing, r.places[0].now.door) = (0.4, 1.0);
        let back: Robberies = serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
        assert!(back.drill && back.charges == 2 && back.places[0].missing == 0.4 && back.places[0].now.door == 0.0);
    }
}
