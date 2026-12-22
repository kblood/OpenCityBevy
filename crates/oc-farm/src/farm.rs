//! The whole farm in one: the animals, the gates, the work, and what the key does where. It knows nothing of the game around it:
//! the plugin tells it what is near, and passes on what it says.

use crate::{
    batch::{Batch, Eye, Shapes},
    beast::{Kind, ahead, flat, lift},
    herd::{Herds, Hero, News, Senses, WORKS, Wheels, is_night},
    jobs::{DOOR_REACH, DOORS, ENOUGH, HOURS, Job, PIECE, SQUARE, When, Who, Work, eggs},
    places::*,
    rooms::{IN_YARD, ON_ROAD},
};
use glam::{Quat, Vec2, Vec3};

/// A bucket is empty after so long.
pub const FEED_FOR: f64 = 90.0;
/// Nobody works for those who hurt animals, for so long.
const ANGRY: f64 = 240.0;
/// So far away somebody still sees what happens to an animal.
const SEES: f32 = 45.0;
/// Work ends when one goes this far away from the farm; the milk round goes to town.
const LEFT: f32 = 160.0;
/// The van counts as left behind from here on, and for so many seconds.
const VAN_FAR: f32 = 90.0;
/// A vehicle that stands so near counts as at the farm.
pub const HOME: f32 = 40.0;
/// Work can be given back after so many seconds: not with the same press of the key that took it.
const MEANT: f32 = 3.0;

/// The player.
#[derive(Clone, Copy, Debug)]
pub struct Me {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec2,
    pub on_foot: bool,
    /// Can do things with the hands: not falling, cuffed, dead.
    pub free: bool,
}
/// The game around the farm in this frame.
pub struct Now<'a> {
    pub dt: f32,
    pub when: When,
    pub hour: f32,
    pub rain: f32,
    pub me: Option<Me>,
    pub cars: &'a [Wheels],
    pub eye: Vec3,
    /// On a mission, or in other work.
    pub mission: bool,
    pub stars: u32,
    /// Which of the three are there and well.
    pub folk: [Option<Vec3>; 3],
    /// The farm's own van and tractor, while they are whole.
    pub van: Option<Wheels>,
    pub tractor: Option<Wheels>,
}
impl Now<'_> {
    /// Whether the player or a car is where a gate comes to rest.
    fn stands_in(&self, (at, half, way): (Vec2, f32, Vec2)) -> bool {
        let line = |p: Vec2| p.distance(at + way * (p - at).dot(way).clamp(-half, half));
        self.me.is_some_and(|m| line(flat(m.at)) < 0.5)
            || self.cars.iter().any(|c| {
                let (z, x) = (ahead(c.yaw), Vec2::new(c.yaw.cos(), -c.yaw.sin()));
                (-4..=4).any(|k| {
                    let d = at + way * half * k as f32 / 4.0 - c.at;
                    d.dot(x).abs() < c.half.x + 0.15 && d.dot(z).abs() < c.half.y + 0.15
                })
            })
    }
}

/// What the key does here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Talk(Who),
    Take(Job),
    GiveUp,
    Feed,
    Egg(usize),
    Unload(usize),
    Dog(bool),
    Gate(usize),
    Knock,
    Read(usize),
    Pat(usize),
}
impl Key {
    /// Beside the others that offer something, see `Prompt`.
    pub fn rank(self) -> u8 {
        match self {
            Key::Pat(_) => 2,
            Key::Read(_) => 4,
            Key::Dog(_) | Key::Gate(_) => 6,
            _ => 8,
        }
    }
}

/// What the farm wants told or done.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Herd(News),
    Say {
        who: Who,
        text: &'static str,
    },
    /// A message; the answer to a key, or not. Big ones end some work.
    Note {
        text: String,
        big: bool,
        answer: bool,
    },
    Pay {
        amount: i64,
        why: &'static str,
    },
}

/// What stands at the top of the screen while there is work.
#[derive(Clone, Debug, PartialEq)]
pub struct Aim {
    pub text: String,
    pub left: Option<f32>,
    pub count: Option<(u32, u32)>,
    /// The mark on the ground and on the map.
    pub at: Option<(Vec3, f32)>,
}

pub struct Farm {
    pub herds: Herds,
    pub work: Work,
    /// Open, and how far, for each gate.
    pub gates: [(bool, f32); 6],
    /// Until when there is feed in the bucket.
    feed: f64,
    /// After the vet has been the sheep go back.
    vet: f64,
    /// How long the van is left behind.
    alone: f32,
    /// What the animals said since the last frame.
    pub news: Vec<News>,
}

impl Farm {
    pub fn new(seed: u64) -> Farm {
        Farm {
            herds: Herds::new(seed),
            work: Work::new(seed ^ 0x5EED),
            gates: [(false, 0.0); 6],
            feed: -1.0,
            vet: -1.0,
            alone: 0.0,
            news: Vec::new(),
        }
    }
    /// Whether the player carries a bucket.
    pub fn feeds(&self, seconds: f64) -> bool {
        seconds < self.feed
    }
    /// The van may be driven without stealing it.
    pub fn lends_van(&self) -> bool {
        self.work.on(Job::Milk).is_some()
    }

    /// Whether the van (0) or the tractor (1) is lent for work.
    pub fn lends(&self, which: usize) -> bool {
        self.work.on([Job::Milk, Job::Field][which]).is_some()
    }

    /// How far a place is from the farm or its road.
    pub fn gap(at: Vec2) -> f32 {
        gap(at, &LAND).min(gap(at, &ROAD))
    }

    // ---- every frame ----------------------------------------------------------------------------------------------------

    pub fn step(&mut self, now: &Now, out: &mut Vec<Word>) {
        let seconds = now.when.seconds;
        if now.me.is_none_or(|m| !m.on_foot || !m.free) && self.feeds(seconds) {
            self.feed = -1.0;
        }
        let far = Farm::gap(flat(now.eye));
        // The shepherd's gate is open while sheep go through it, in or out.
        let kept = if self.herds.driving { seconds > self.vet } else { self.herds.penned().0 > 0 };
        // It shuts nobody in, though: not while somebody is in the pen or its door.
        let held = now.me.is_some_and(|m| gap(flat(m.at), &PEN) < 1.0) || now.cars.iter().any(|c| gap(c.at, &PEN) < c.half.y);
        for (i, gate) in GATES.iter().enumerate() {
            let (open, before) = self.gates[i];
            let open = if gate.kept { kept || open && held } else { open };
            let turned = before + (f32::from(u8::from(open)) - before).clamp(-now.dt * 1.3, now.dt * 1.3);
            self.gates[i] = (open, turned);
            // At rest it is solid; before that it waits for whoever stands there.
            if turned != before && (turned == 0.0 || turned == 1.0) && now.stands_in(self.wing(i)) {
                self.gates[i].1 = before;
            }
        }
        let away = |w: Option<Wheels>| w.is_none_or(|w| Farm::gap(w.at) > HOME);
        self.work.missing[Job::Milk as usize] = away(now.van);
        self.work.missing[Job::Field as usize] = away(now.tractor);
        // The vet has seen them: the gate opens, and they go where they were.
        if self.vet > 0.0 && seconds > self.vet {
            (self.vet, self.herds.driving) = (-1.0, false);
        }

        let feed = self.feeds(seconds);
        let hero = now.me.map(|m| Hero { at: flat(m.at), velocity: m.velocity, on_foot: m.on_foot, free: m.free, feed });
        let senses = Senses { hour: now.hour, rain: now.rain, hero, cars: now.cars, eye: now.eye };
        let mut news = std::mem::take(&mut self.news);
        self.herds.advance(&senses, now.dt, far, &mut news);
        self.pass_on(&mut news, now, out);
        self.news = news;
        self.work_goes_on(now, out);
    }

    /// Tells what happened to the animals; somebody may have seen it.
    fn pass_on(&mut self, news: &mut Vec<News>, now: &Now, out: &mut Vec<Word>) {
        for n in news.drain(..) {
            if let News::Harmed { at, player: true } = n {
                let seen = Who::ALL.into_iter().filter_map(|w| Some((w, flat(now.folk[w as usize]?).distance(at))));
                let near = seen.min_by(|a, b| a.1.total_cmp(&b.1)).filter(|s| s.1 < SEES);
                if let Some((who, _)) = near {
                    if now.when.seconds >= self.work.angry {
                        let text = match who {
                            Who::Agda => "Hey! That is a living thing! Get away from it!",
                            Who::Pim => "What is wrong with you? She only stood there!",
                            Who::Lowell => "Leave them be! They have done nothing. They never do anything.",
                        };
                        out.push(Word::Say { who, text });
                    }
                    self.work.angry = now.when.seconds + ANGRY;
                    if self.work.task.is_some() {
                        self.lose(now, "NOBODY WORKS HERE WHO HURTS ANIMALS.", out);
                    }
                }
            }
            out.push(Word::Herd(n));
        }
    }

    fn work_goes_on(&mut self, now: &Now, out: &mut Vec<Word>) {
        let Some(me) = now.me else {
            // Dead, or not there yet.
            if self.work.task.is_some() {
                self.lose(now, "THE FARM WILL HAVE TO DO WITHOUT YOU.", out);
            }
            return;
        };
        let Some(task) = &mut self.work.task else {
            // She finds her way when nobody fetches her.
            self.herds.stray = None;
            return;
        };
        task.spent += now.dt;
        let (job, late) = (task.job, task.left() == Some(0.0));
        if now.mission {
            return self.lose(now, "THE FARM WORK HAS TO WAIT.", out);
        }
        if late {
            let why = match job {
                Job::Sheep => "TOO SLOW: THE VET HAS LEFT, AND THE SHEEP ARE PLEASED.",
                Job::Milk => "TOO LATE: THAT IS CHEESE NOW.",
                _ => "TOO LATE: PIM DOES IT HIMSELF AFTER ALL.",
            };
            return self.lose(now, why, out);
        }
        if job != Job::Milk && Farm::gap(flat(me.at)) > LEFT {
            return self.lose(now, "YOU LEFT THE FARM, AND THE WORK WITH IT.", out);
        }
        match job {
            Job::Sheep => {
                let (penned, all) = self.herds.penned();
                if penned == all {
                    // The gate falls shut behind them; the vet comes, and later they go home.
                    self.vet = now.when.seconds + 45.0;
                    self.herds.works = 0.0;
                    self.win(now, "ALL NINE ARE IN", out);
                }
            }
            Job::Stray => {
                if let Some(i) = self.herds.stray
                    && self.herds.list[i].room == IN_YARD
                    && self.herds.list[i].at().x < YARD.1.x - 5.0
                {
                    self.herds.stray = None;
                    self.win(now, "SHE IS HOME, AND PRETENDS SHE NEVER LEFT", out);
                }
            }
            Job::Eggs => {
                if task.done.count_ones() as usize == NESTS.len() {
                    self.win(now, "EIGHT EGGS, NONE BROKEN", out);
                }
            }
            Job::Milk => {
                let Some(van) = now.van else {
                    self.lose(now, "THE VAN IS GONE. PIM WANTED A NEW ONE ANYWAY.", out);
                    self.work.again[Job::Milk as usize] = now.when.hours + HOURS;
                    return;
                };
                task.under_way |= van.player;
                let far = flat(me.at).distance(van.at) > VAN_FAR && task.under_way;
                self.alone = if far { self.alone + now.dt } else { 0.0 };
                if self.alone > 20.0 {
                    return self.lose(now, "YOU LEFT THE VAN. THE MILK WAITS FOR NOBODY.", out);
                }
                if task.done.count_ones() as usize == DOORS.len() {
                    self.win(now, "THREE DOORS, NO COMPLAINTS. LEAVE THE VAN, PIM FETCHES IT", out);
                }
            }
            Job::Field => {
                // Burnt, sold, or left where it does not belong.
                self.alone = if now.tractor.is_none() { self.alone + now.dt } else { 0.0 };
                if self.alone > 3.0 {
                    self.lose(now, "THE TRACTOR IS GONE. THE FIELD IS STILL THERE.", out);
                    self.work.again[Job::Field as usize] = now.when.hours + HOURS;
                    return;
                }
                if let Some(t) = now.tractor.filter(|t| t.player && t.velocity.length() > 0.4) {
                    // The harrow hangs behind, as wide as the tractor and a bit.
                    let (way, side) = (ahead(t.yaw), ahead(t.yaw).perp());
                    for k in [-1.3, 0.0, 1.3] {
                        if let Some(n) = task.square(t.at - way * 2.0 + side * k) {
                            task.done |= 1 << n;
                        }
                    }
                }
                if task.done.count_ones() >= ENOUGH {
                    self.win(now, "THE FIELD IS DONE. EVEN THE CROWS APPROVE", out);
                }
            }
        }
    }

    fn win(&mut self, now: &Now, text: &str, out: &mut Vec<Word>) {
        let Some(job) = self.work.task.as_ref().map(|t| t.job) else { return };
        if let Some(amount) = self.work.end(true, now.when) {
            out.push(Word::Note { text: format!("{text}: ${amount}"), big: true, answer: false });
            out.push(Word::Pay { amount, why: job.name() });
        }
    }
    fn lose(&mut self, now: &Now, text: &str, out: &mut Vec<Word>) {
        self.work.end(false, now.when);
        self.clear();
        out.push(Word::Note { text: text.into(), big: false, answer: false });
    }
    /// The animals go back to what they did.
    fn clear(&mut self) {
        (self.herds.stray, self.herds.driving, self.herds.works, self.vet, self.alone) = (None, false, 0.0, -1.0, 0.0);
    }
    /// Another game, or a mission: nothing is taken, nothing is lost.
    pub fn forget(&mut self) {
        (self.work.task, self.work.offer, self.work.angry, self.feed) = (None, None, -1.0, -1.0);
        self.clear();
    }

    /// The van was knocked.
    pub fn knocked(&mut self, speed: f32, out: &mut Vec<Word>) {
        if let Some(t) = self.work.task.as_mut().filter(|t| t.job == Job::Milk && t.under_way && speed > 4.5) {
            t.knocks += 1;
            let text = if t.knocks == 1 { "THAT WAS A CHURN: $6 LESS" } else { "ANOTHER CHURN: $6 LESS" };
            out.push(Word::Note { text: text.into(), big: false, answer: false });
        }
    }

    // ---- the key --------------------------------------------------------------------------------------------------------

    /// Why nobody gives work now.
    fn busy(now: &Now) -> Option<&'static str> {
        if now.mission {
            Some("You look like somebody with another job. Finish that one.")
        } else if now.stars > 0 {
            Some("I hear sirens, and they are not for the cows. Come back without them.")
        } else if is_night(now.hour) {
            Some("It is night. The animals sleep, and so should you.")
        } else {
            None
        }
    }

    /// What the key does here, and the words for it. The first that fits.
    pub fn offer(&self, now: &Now) -> Option<(Key, String)> {
        let me = now.me.filter(|m| m.free)?;
        let (at, slow) = (flat(me.at), me.velocity.length() < 1.6);
        if let Some(t) = self.work.on(Job::Milk)
            && now.van.is_some_and(|v| v.velocity.length() < 1.2 && (v.player || v.at.distance(at) < 6.0))
        {
            let door = |(i, d): (usize, &(&str, Vec3))| ((t.done >> i) & 1 == 0 && flat(d.1).distance(at) < DOOR_REACH).then_some(i);
            if let Some(i) = DOORS.iter().enumerate().find_map(door) {
                return Some((Key::Unload(i), "E  UNLOAD THE MILK".into()));
            }
        }
        if !me.on_foot || Farm::gap(at) > 5.0 {
            return None;
        }
        let near = |p: Vec2, reach: f32| p.distance(at) < reach;
        if let Some(t) = self.work.on(Job::Eggs)
            && let Some((i, _)) = eggs(t).find(|e| near(flat(e.1), 1.7))
        {
            return Some((Key::Egg(i), "E  TAKE THE EGG".into()));
        }
        let person = Who::ALL.into_iter().filter(|w| now.folk[*w as usize].is_some_and(|p| near(flat(p), 2.3)));
        if let Some(who) = person.min_by(|a, b| {
            let far = |w: &Who| now.folk[*w as usize].map_or(9.0, |p| flat(p).distance(at));
            far(a).total_cmp(&far(b))
        }) {
            if let Some(t) = self.work.task.as_ref().filter(|t| t.job.who() == who) {
                return (t.spent > MEANT).then(|| (Key::GiveUp, "E  GIVE UP THE JOB".into()));
            }
            if let Some(job) = self.work.offered(who, now.when) {
                return Some((Key::Take(job), format!("E  TAKE THE JOB: {}, ${}", job.name(), job.pays())));
            }
            let name = who.name().split(' ').next().unwrap_or_default().to_uppercase();
            return Some((Key::Talk(who), format!("E  TALK TO {name}")));
        }
        if near(flat(FEED), 1.9) && !self.feeds(now.when.seconds) {
            return Some((Key::Feed, "E  TAKE A BUCKET OF FEED".into()));
        }
        for (i, g) in GATES.iter().enumerate().filter(|(_, g)| !g.kept) {
            let line = g.end - g.post;
            let t = ((at - g.post).dot(line) / line.length_squared()).clamp(0.0, 1.0);
            // An open gate is shut from its post.
            if near(if self.gates[i].0 { g.post } else { g.post + line * t }, 1.7) {
                return Some((Key::Gate(i), if self.gates[i].0 { "E  SHUT THE GATE" } else { "E  OPEN THE GATE" }.into()));
            }
        }
        if self.work.on(Job::Sheep).is_some() {
            let on = self.herds.time < self.herds.works;
            return Some((Key::Dog(!on), if on { "E  CALL THE DOG DOWN" } else { "E  SEND THE DOG" }.into()));
        }
        if near(DOORSTEP, 1.6) {
            return Some((Key::Knock, "E  KNOCK".into()));
        }
        if let Some(i) = NOTES.iter().position(|n| near(n.0, 1.9)) {
            return Some((Key::Read(i), "E  READ THE BOARD".into()));
        }
        let i = self.herds.in_reach(at, me.yaw).filter(|_| slow)?;
        Some((Key::Pat(i), format!("E  PAT THE {}", self.herds.list[i].f.kind.name().to_uppercase())))
    }

    /// The key was pressed for this.
    pub fn press(&mut self, key: Key, now: &Now, out: &mut Vec<Word>) {
        let mut note = |text: &str| out.push(Word::Note { text: text.into(), big: false, answer: true });
        match key {
            Key::Talk(who) => {
                let text = self.work.talk(who, now.when, Farm::busy(now));
                out.push(Word::Say { who, text });
            }
            Key::Take(job) => {
                let text = self.work.take(job);
                out.push(Word::Say { who: job.who(), text });
                self.clear();
                match job {
                    Job::Sheep => self.herds.driving = true,
                    Job::Stray => {
                        self.herds.let_out(Vec2::new(-650.0, 420.4));
                        self.feed = now.when.seconds + FEED_FOR * 3.0;
                    }
                    _ => {}
                }
            }
            Key::GiveUp => {
                if let Some(job) = self.work.task.as_ref().map(|t| t.job) {
                    let text = self.work.talk(job.who(), now.when, None);
                    out.push(Word::Say { who: job.who(), text });
                    self.work.end(false, now.when);
                    self.clear();
                }
            }
            Key::Feed => {
                self.feed = now.when.seconds + FEED_FOR;
                note("A BUCKET OF FEED. EVERYBODY LOVES YOU FOR A MINUTE AND A HALF");
            }
            Key::Egg(i) => {
                if let Some(t) = self.work.task.as_mut().filter(|t| t.job == Job::Eggs) {
                    t.done |= 1 << i;
                    self.news.push(News::Sound { name: "cluck", at: NESTS[i], volume: 0.6, pitch: 1.1 });
                }
            }
            Key::Unload(i) => {
                if let Some(t) = self.work.task.as_mut().filter(|t| t.job == Job::Milk) {
                    t.done |= 1 << i;
                    let left = DOORS.len() as u32 - t.done.count_ones();
                    if left > 0 {
                        note(&format!("{} HAS ITS MILK. {left} TO GO", DOORS[i].0));
                    }
                    self.news.push(News::Sound { name: "door", at: DOORS[i].1, volume: 0.6, pitch: 0.8 });
                }
            }
            Key::Dog(go) => self.herds.works = if go { self.herds.time + WORKS } else { 0.0 },
            Key::Gate(i) => {
                let me = now.me.map_or(Vec2::MAX, |m| flat(m.at));
                let g = GATES[i];
                let line = g.end - g.post;
                let t = ((me - g.post).dot(line) / line.length_squared()).clamp(0.0, 1.0);
                if self.gates[i].0 && me.distance(g.post + line * t) < 0.75 && t > 0.2 {
                    note("NOT WHILE YOU STAND IN IT");
                } else {
                    self.gates[i].0 = !self.gates[i].0;
                    let at = lift(g.post, 1.0);
                    self.news.push(News::Sound { name: "door", at, volume: 0.45, pitch: 0.7 });
                }
            }
            Key::Knock => note(if is_night(now.hour) {
                "A VOICE: \"WHOEVER IS AWAKE NOW HAS TO MILK. STILL THERE?\""
            } else {
                "NOBODY IN. EVERYBODY IS OUT WITH SOMETHING THAT WANTS FEEDING"
            }),
            Key::Read(i) => note(NOTES[i].1),
            Key::Pat(i) => {
                let kind = self.herds.list[i].f.kind;
                let mut news = Vec::new();
                self.herds.pat(i, &mut news);
                self.news.extend(news);
                note(match kind {
                    Kind::Cow => "SHE HAS BEEN PATTED BEFORE. SHE COMPARES",
                    Kind::Calf => "IT LICKS YOUR SLEEVE. THAT SLEEVE IS ITS SLEEVE NOW",
                    Kind::Sheep => "WARM, GREASY, AND NOT INTERESTED",
                    Kind::Goat => "IT WAS AFTER YOUR POCKET ALL ALONG",
                    Kind::Pig => "THE PIG KNOWS MORE THAN IT SAYS",
                    Kind::Donkey => "THE DONKEY ALLOWS IT. ONCE",
                    Kind::Dog => "HE IS WORKING. BUT ALL RIGHT",
                    _ => "THE CAT LETS YOU FINISH, THEN LEAVES",
                });
            }
        }
    }

    // ---- what is shown --------------------------------------------------------------------------------------------------

    /// The goal of the work, for the screen and the map.
    pub fn aim(&self, now: &Now) -> Option<Aim> {
        let t = self.work.task.as_ref()?;
        let done = t.done.count_ones();
        let (text, count, at): (String, _, _) = match t.job {
            Job::Sheep => {
                let door = Vec3::new(PEN.0.x - 2.0, 0.05, PEN_DOOR[0] - 4.5);
                ("STAND HERE AND SEND THE DOG: SHEEP INTO THE PEN".into(), Some(self.herds.penned()), Some((door, 1.6)))
            }
            Job::Stray => {
                let cow = self.herds.stray.map(|i| &self.herds.list[i])?;
                let led = now.me.is_some_and(|m| flat(m.at).distance(cow.at()) < 14.0);
                let (text, at) = if led && cow.room == ON_ROAD {
                    ("LEAD THE COW INTO THE YARD", (Vec3::new(YARD.1.x - 8.0, 0.06, 420.0), 3.0))
                } else {
                    ("FETCH THE COW FROM THE ROAD", (cow.f.at, 2.2))
                };
                let text = if now.me.is_some_and(|m| m.on_foot) && self.feeds(now.when.seconds) {
                    text.into()
                } else {
                    format!("{text}: WALK BEHIND HER, OR GET A BUCKET")
                };
                (text, None, Some(at))
            }
            Job::Eggs => ("FIND THE EGGS IN THE NESTS".into(), Some((done, NESTS.len() as u32)), None),
            Job::Milk => {
                let van = now.van?;
                let left = DOORS.iter().enumerate().filter(|(i, _)| (t.done >> i) & 1 == 0).map(|(_, d)| d);
                let next = left.min_by(|a, b| flat(a.1).distance(van.at).total_cmp(&flat(b.1).distance(van.at)))?;
                if van.player || flat(next.1).distance(van.at) < DOOR_REACH {
                    (format!("MILK TO {}, GENTLY", next.0), Some((done, DOORS.len() as u32)), Some((next.1, 3.0)))
                } else {
                    ("GET INTO THE MILK VAN".into(), None, Some((lift(van.at, 0.0), 2.5)))
                }
            }
            Job::Field => {
                let tractor = now.tractor.filter(|t| !t.player);
                if let Some(t) = tractor {
                    ("GET ON THE TRACTOR".into(), None, Some((lift(t.at, 0.0), 2.5)))
                } else {
                    let half = Vec2::new(PIECE[0] as f32, PIECE[1] as f32) * SQUARE / 2.0;
                    ("DRIVE OVER THE MARKED PIECE".into(), Some((done.min(ENOUGH), ENOUGH)), Some((lift(t.corner + half, 0.05), 2.0)))
                }
            }
        };
        Some(Aim { text, left: t.left(), count, at })
    }

    /// The wing of a gate as it hangs now: its middle, half as long as it is, and the way from its post.
    pub fn wing(&self, i: usize) -> (Vec2, f32, Vec2) {
        let g = GATES[i];
        let long = g.post.distance(g.end) - 0.12;
        let turn = self.gates[i].1 * 1.62 * if g.left { 1.0 } else { -1.0 };
        let way = Vec2::from_angle(turn).rotate((g.end - g.post).normalize_or(Vec2::X));
        (g.post + way * (long / 2.0 + 0.06), long / 2.0, way)
    }

    /// Everything that moves, and what is marked for the work.
    pub fn draw(&self, shapes: &Shapes, eye: &Eye, me: Option<Me>, seconds: f64, out: &mut Batch) {
        for b in self.herds.list.iter().filter(|b| b.doing != crate::herd::Doing::Away) {
            shapes.draw(&b.f, b.f.at.y - 0.02, eye, out);
        }
        for i in 0..GATES.len() {
            let (at, half, way) = self.wing(i);
            if eye.sees(lift(at, 0.7), 140.0).is_none() {
                continue;
            }
            let turn = Quat::from_rotation_y(way.x.atan2(way.y));
            for y in [0.3, 0.7, 1.1] {
                out.block(lift(at, y), Vec3::new(0.035, 0.06, half), turn, 0xb9b3a4, 0);
            }
            for end in [-1.0, 1.0] {
                out.block(lift(at + way * (half - 0.06) * end, 0.68), Vec3::new(0.045, 0.52, 0.06), turn, 0xb9b3a4, 0);
            }
            let lean = turn * Quat::from_rotation_x(-(0.8f32.atan2(half * 1.9)));
            out.block(lift(at, 0.7), Vec3::new(0.025, 0.05, half * 1.02), lean, 0xa39d8e, 0);
        }
        if let Some(t) = self.work.on(Job::Eggs) {
            for (_, nest) in eggs(t).filter(|e| eye.sees(e.1, 45.0).is_some()) {
                out.block(nest + Vec3::Y * 0.17, Vec3::new(0.07, 0.09, 0.07), Quat::from_rotation_y(0.6), 0xf3e3cc, 0);
            }
        }
        let field = self.work.on(Job::Field).map(|t| (t.corner, t.done, true));
        if let Some((corner, done, on)) = field.or(self.work.harrowed.map(|h| (h.0, h.1, false)))
            && eye.sees(lift(corner + Vec2::new(12.0, 20.0), 0.0), 190.0).is_some()
        {
            for n in 0..PIECE[0] * PIECE[1] {
                let low = corner + Vec2::new((n % PIECE[0]) as f32, (n / PIECE[0]) as f32) * SQUARE;
                let ready = (done >> n) & 1 == 1;
                if ready {
                    out.floor(low, low + SQUARE, 0.04, 0x4d3826);
                } else if on {
                    out.floor(low + 0.25, low + SQUARE - 0.25, 0.04, 0xa98a58);
                }
            }
            for k in 0..4u32 {
                let far = Vec2::new((k % 2) as f32 * PIECE[0] as f32, (k / 2) as f32 * PIECE[1] as f32) * SQUARE;
                out.block(lift(corner + far, 0.8), Vec3::new(0.04, 0.8, 0.04), Quat::IDENTITY, if on { 0xe5662c } else { 0x7a6248 }, 0);
            }
        }
        if let Some(m) = me.filter(|m| m.on_foot && self.feeds(seconds)) {
            // At the end of the left arm.
            let side = Vec2::new(m.yaw.cos(), -m.yaw.sin());
            let at = m.at + lift(side * 0.36 + ahead(m.yaw) * 0.08, 0.55);
            out.block(at, Vec3::new(0.13, 0.14, 0.13), Quat::from_rotation_y(m.yaw), 0x8f999d, 0);
            out.block(at + Vec3::Y * 0.135, Vec3::new(0.115, 0.02, 0.115), Quat::from_rotation_y(m.yaw), 0xc2a55a, 0);
        }
    }
}
