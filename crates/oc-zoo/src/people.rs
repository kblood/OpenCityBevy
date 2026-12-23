//! Visitors and those who work here. Each has a place to go to, a way there along the paths, and something to do when there. The
//! game moves their bodies; here is only what they want.

use crate::{
    Luck, ahead,
    day::*,
    flat,
    layout::*,
    turn,
    wants::{Hero, News, Senses},
    yaw_of,
};
use glam::Vec2;
use std::f32::consts::{FRAC_PI_2, PI};

/// So many visitors at once at the most.
pub const MOST: usize = 12;
/// Nobody appears or disappears nearer to the player than this.
const UNSEEN: f32 = 40.0;
const WALK: f32 = 1.35;
const RUN: f32 = 3.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Visitor,
    Tickets,
    Cafe,
    /// The head keeper: in the yard, or at the gate when there is trouble.
    Head,
    /// Goes from feeding to feeding.
    Feeder,
    /// The night watchman.
    Night,
}
impl Job {
    pub fn who(self) -> &'static str {
        match self {
            Job::Visitor => "Visitor",
            Job::Tickets => "Ticket office",
            Job::Cafe => "The Trough",
            Job::Head => "Head keeper",
            Job::Feeder => "Keeper",
            Job::Night => "Night watchman",
        }
    }
    fn works(self, hour: f32) -> bool {
        match self {
            Job::Visitor => is_open(hour),
            Job::Night => !(7.4..20.7).contains(&hour),
            _ => (7.5..20.4).contains(&hour),
        }
    }
}
const STAFF: [Job; 5] = [Job::Tickets, Job::Cafe, Job::Head, Job::Feeder, Job::Night];

/// Where those stand who sell something, and which way they look.
pub const COUNTER: Vec2 = v(-284.5, -706.2);
pub const SNACKS: Vec2 = v(-358.2, -730.5);
const SELLER: (Vec2, f32) = (v(-282.2, -706.8), 0.0);
const COOK: (Vec2, f32) = (v(-358.9, -727.2), FRAC_PI_2);
const IN_YARD: (Vec2, f32) = (v(-388.0, -881.0), FRAC_PI_2);
const AT_GATE: (Vec2, f32) = (v(-294.5, -702.0), 0.0);
/// Where those go who have seen enough, and where the watchman shows people to.
const PAVEMENT: [Vec2; 2] = [v(-345.0, -605.5), v(-255.0, -605.5)];
pub const SHOWN_OUT: Vec2 = v(-291.0, -701.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Stand,
    Talk,
    Film,
    Sit,
    Cower,
}
/// What somebody wants to do now.
#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub way: Vec2,
    pub speed: f32,
    pub face: Option<f32>,
    pub does: Does,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Here,
    /// Walks on in the city's crowd.
    Leaves,
    /// Is not needed any more, and not seen.
    Gone,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Pen(usize),
    Seat(usize),
    Out,
    /// Where they work.
    Post,
    /// On their round.
    Round,
}

#[derive(Clone, Debug)]
pub struct Folk {
    pub id: u32,
    pub job: Job,
    pub seed: u32,
    /// As the game says.
    pub at: Vec2,
    pub yaw: f32,
    /// Stands on their own feet and is ours.
    pub up: bool,
    pub fate: Fate,
    pub order: Order,
    spot: Spot,
    path: Vec<Vec2>,
    face: Option<f32>,
    does: Does,
    /// Seconds left here.
    left: f32,
    /// Keeps to this side of the paths.
    side: Vec2,
    /// For how long they have not got on, and where that was.
    still: f32,
    mark: Vec2,
    scared: f32,
    /// How many places they have seen, and want to see.
    seen: (u32, u32),
    /// Seconds until they speak again.
    quiet: f32,
}

/// What the people have to know about the rest of the zoo.
#[derive(Clone, Copy, Debug)]
pub struct Cast {
    /// Some animals are out.
    pub loose: bool,
    /// The player may be here.
    pub paid: bool,
    /// An animal that is out, near the player.
    pub stray: Option<Vec2>,
}

pub struct Folks {
    pub list: Vec<Folk>,
    next: u32,
    /// How many have come since the player did.
    fresh: u32,
    luck: Luck,
    /// Seconds until somebody new comes.
    wait: f32,
    /// The feeding that was announced last: day and pen.
    told: (u32, usize),
    /// For how long the watchman has been after the player.
    chase: f32,
}

const TALK: [&str; 16] = [
    "Which one is the keeper?",
    "He looked at me. He definitely looked at me.",
    "We came for the penguins. We have now seen the penguins four times.",
    "It says here it sleeps twenty hours. I'd pay for that.",
    "I've got forty photos of a bush.",
    "Is it real? It hasn't moved.",
    "That one reminds me of my landlord.",
    "Do you think they know it's Sunday?",
    "Fourteen dollars, and the tortoise is still where it was.",
    "Don't wave. He'll think it's food.",
    "My aunt had one of those. Smaller. It was a cat.",
    "The leaflet says it's shy. It has just burped at me.",
    "I'd stay for the seals, but they judge.",
    "Somebody should tell that flamingo about its other leg.",
    "Keep your hat on near the monkeys. Better: hold it.",
    "If I lived here I'd want the hippo's hours.",
];
const OBJECTS: [&str; 5] = [
    "What is wrong with you?",
    "Leave it alone! It lives here!",
    "Keeper! KEEPER!",
    "I filmed that. I filmed all of that.",
    "You're not a nice person. The penguins agree.",
];
const LOOSE: [&str; 5] = [
    "Is that zebra supposed to use the crossing?",
    "There's an elephant in the road. I'm not being poetic.",
    "Don't run. It's only a penguin. All right, three penguins.",
    "I'd like my money back, or a zebra.",
    "Sound your horn, they go home. It works on my brother.",
];
const TICKET: [&str; 3] = [
    "Ticket, please. The thing you don't have.",
    "I don't remember selling you one.",
    "Everybody else paid. The pensioners paid, and they have a discount.",
];
const HORN: [&str; 3] = [
    "They follow a bucket anywhere. So do I, before ten.",
    "A car behind them helps. Slowly. They have right of way, by weight.",
    "Give them the horn and they go home. The giraffe takes it personally.",
];

/// The way to a place, on one's own side of the path. In and out of the snake house one goes through its door.
fn way(at: Vec2, to: Vec2, side: Vec2) -> Vec<Vec2> {
    let house = &PENS[SNAKES];
    let (door, step) = (house.at(0.0, -2.4), house.at(0.0, 2.4));
    let mut path = Vec::new();
    if house.holds(at) {
        path.extend([step, door]);
    }
    let start = path.last().copied().unwrap_or(at);
    let end = if house.holds(to) { door } else { to };
    for p in route(start, end, false) {
        let stile = (p.x - STILE.x).abs() < 0.1 && (-717.0..-703.0).contains(&p.y);
        path.push(if stile || p == end { p } else { p + side });
    }
    if house.holds(to) {
        path.extend([step, to]);
    }
    path
}

/// A seat at a café table: where, and which way.
fn seat(i: usize) -> (Vec2, f32) {
    let a = (i % 4) as f32 * FRAC_PI_2 + 0.5;
    (TABLES[i / 4] + ahead(a), a + PI)
}

impl Folk {
    fn new(id: u32, job: Job, luck: &mut Luck) -> Folk {
        let side = Vec2::new(luck.between(-1.7, 1.7), luck.between(-1.7, 1.7));
        Folk {
            id,
            job,
            seed: luck.roll(),
            at: Vec2::ZERO,
            yaw: 0.0,
            up: true,
            fate: Fate::Here,
            order: Order { way: Vec2::ZERO, speed: 0.0, face: None, does: Does::Stand },
            spot: Spot::Post,
            path: Vec::new(),
            face: None,
            does: Does::Stand,
            left: 0.0,
            side,
            still: 0.0,
            mark: Vec2::ZERO,
            scared: 0.0,
            seen: (0, 3 + luck.below(5) as u32),
            quiet: luck.between(2.0, 16.0),
        }
    }
    fn go(&mut self, spot: Spot, to: Vec2, face: Option<f32>) {
        (self.spot, self.face, self.still, self.mark) = (spot, face, 0.0, self.at);
        self.path = if self.at.distance(to) < 0.4 { Vec::new() } else { way(self.at, to, self.side) };
    }
    /// One step on the way; true when there is none left.
    fn walks(&mut self, speed: f32, dt: f32) -> bool {
        let Some(to) = self.path.first().copied() else { return true };
        let last = self.path.len() == 1;
        let d = to - self.at;
        if d.length() < if last { 0.3 } else { 1.0 } {
            self.path.remove(0);
            return self.path.is_empty();
        }
        self.still += dt;
        if self.at.distance(self.mark) > 0.8 {
            (self.mark, self.still) = (self.at, 0.0);
        }
        let mut way = d.normalize();
        if self.still > 1.6 {
            // Round whatever it is.
            let turned = if (self.still * 0.7) as u32 % 2 == self.id % 2 { 1.2 } else { -1.2 };
            way = ahead(yaw_of(way) + turned);
        }
        if self.still > 6.0 {
            self.still = 0.0;
            self.path.remove(0);
            return self.path.is_empty();
        }
        let speed = if last { speed.min(0.4 + 2.0 * d.length()) } else { speed };
        self.order = Order { way, speed, face: None, does: Does::Stand };
        false
    }
    fn stays(&mut self, does: Does) {
        self.order = Order { way: Vec2::ZERO, speed: 0.0, face: self.face, does };
    }
    fn says(&mut self, text: &str, quiet: f32, news: &mut Vec<News>) {
        self.quiet = quiet;
        news.push(News::Say { who: self.job.who(), text: text.into() });
    }
    pub fn sits(&self) -> bool {
        self.path.is_empty() && self.does == Does::Sit
    }
}

impl Folks {
    pub fn new(seed: u64) -> Folks {
        Folks { list: Vec::new(), next: 1, fresh: 0, luck: Luck(seed), wait: 0.0, told: (u32::MAX, 0), chase: 0.0 }
    }

    /// The player has gone away, and so does everybody else. When they come back, the zoo fills again as it did the first time.
    pub fn leave(&mut self) {
        self.list.clear();
        (self.fresh, self.wait, self.chase) = (0, 0.0, 0.0);
    }

    /// What the game says about somebody: where they are, and whether they can do what they want. `None`: there is nobody.
    pub fn seen(&mut self, id: u32, now: Option<(Vec2, f32, bool)>) {
        if let Some(f) = self.list.iter_mut().find(|f| f.id == id) {
            match now {
                Some((at, yaw, up)) => (f.at, f.yaw, f.up) = (at, yaw, up),
                None => f.fate = Fate::Gone,
            }
        }
    }

    pub fn think(&mut self, s: &Senses, cast: &Cast, dt: f32, news: &mut Vec<News>) {
        let hero = s.hero.map(|h| flat(h.at));
        let far = |p: Vec2| hero.is_none_or(|h| h.distance(p) > UNSEEN);
        self.comes(s, cast, dt, far);
        for i in 0..self.list.len() {
            let f = &mut self.list[i];
            if f.fate != Fate::Here {
                continue;
            }
            f.quiet -= dt;
            f.scared = (f.scared - dt).max(0.0);
            // Whoever lies there or is in other hands is taken away when nobody looks.
            if !f.up {
                if far(f.at) {
                    f.fate = Fate::Gone;
                }
                continue;
            }
            if !f.job.works(s.hour) && f.job != Job::Visitor && far(f.at) {
                f.fate = Fate::Gone;
                continue;
            }
            match f.job {
                Job::Visitor => self.visits(i, s, cast, dt),
                Job::Night => self.watches(i, s, cast, dt, news),
                _ => self.works(i, s, cast, dt, news),
            }
            self.speaks(i, s, cast, news);
        }
    }

    /// New ones, one after the other.
    fn comes(&mut self, s: &Senses, cast: &Cast, dt: f32, far: impl Fn(Vec2) -> bool) {
        self.wait -= dt;
        if self.wait > 0.0 {
            return;
        }
        self.wait = 0.2;
        for job in STAFF {
            if job.works(s.hour) && !self.list.iter().any(|f| f.job == job) {
                let mut f = Folk::new(self.next, job, &mut self.luck);
                (f.at, f.yaw) = post(job, s.hour, cast.loose);
                f.mark = f.at;
                f.face = Some(f.yaw);
                // Nobody is made in front of the player, except in the first moments. Later they come on foot.
                if !far(f.at) && self.fresh >= STAFF.len() as u32 {
                    let Some(from) = [IN_YARD.0, PAVEMENT[0], PAVEMENT[1]]
                        .into_iter()
                        .filter(|p| far(*p))
                        .min_by(|a, b| a.distance(f.at).total_cmp(&b.distance(f.at)))
                    else {
                        continue;
                    };
                    (f.at, f.mark) = (from, from);
                }
                (self.next, self.fresh) = (self.next + 1, self.fresh + 1);
                self.list.push(f);
                return;
            }
        }
        let many = self.list.iter().filter(|f| f.job == Job::Visitor).count();
        let most = if s.rain > 0.35 { MOST / 2 } else { MOST };
        if !(OPENS..LAST_CALL - 0.7).contains(&s.hour) || many >= most {
            return;
        }
        let mut f = Folk::new(self.next, Job::Visitor, &mut self.luck);
        let pen = self.luck.below(PENS.len());
        let (at, face) = view(pen, false, &mut self.luck);
        let street = PAVEMENT[self.luck.below(2)];
        if far(at) {
            (f.at, f.yaw, f.spot, f.face, f.left) = (at, face, Spot::Pen(pen), Some(face), self.luck.between(2.0, 14.0));
        } else if far(street) {
            (f.at, f.left) = (street, 0.0);
        } else {
            return;
        }
        f.mark = f.at;
        (self.next, self.fresh) = (self.next + 1, self.fresh + 1);
        self.list.push(f);
        // In the first moments the zoo fills; later they come one by one.
        self.wait = if self.fresh < 19 { 0.1 } else { 6.0 };
    }

    fn visits(&mut self, i: usize, s: &Senses, cast: &Cast, dt: f32) {
        let closing = !(OPENS..LAST_CALL).contains(&s.hour);
        let taken = |list: &[Folk], n: usize| list.iter().any(|f| f.spot == Spot::Seat(n));
        if closing && self.list[i].spot != Spot::Out || self.list[i].scared > 0.0 && self.list[i].spot != Spot::Out {
            let f = &mut self.list[i];
            f.does = Does::Stand;
            f.go(Spot::Out, PAVEMENT[f.id as usize % 2], None);
        }
        let f = &mut self.list[i];
        if f.spot == Spot::Out && f.path.is_empty() {
            f.fate = Fate::Leaves;
            return;
        }
        if !f.path.is_empty() {
            let speed = if f.scared > 0.0 { RUN } else { WALK + 0.1 * (f.id % 4) as f32 };
            if f.walks(speed, dt) {
                f.stays(Does::Stand);
                if f.spot == Spot::Out {
                    f.fate = Fate::Leaves;
                }
            }
            return;
        }
        f.left -= dt;
        // Something with four legs walks past: that has to be filmed.
        if let Some(p) = cast.stray.filter(|p| p.distance(f.at) < 14.0 && f.does != Does::Sit) {
            f.face = Some(yaw_of(p - f.at));
            f.stays(Does::Film);
            return;
        }
        f.stays(f.does);
        if f.left > 0.0 {
            return;
        }
        f.seen.0 += 1;
        if f.seen.0 > f.seen.1 {
            f.does = Does::Stand;
            f.go(Spot::Out, PAVEMENT[f.id as usize % 2], None);
            return;
        }
        let luck = &mut self.luck;
        let meal = coming(s.hour).filter(|_| luck.unit() < 0.8);
        let free = luck.below(TABLES.len() * 4);
        if meal.is_none() && luck.unit() < 0.14 && s.rain < 0.35 && !taken(&self.list, free) {
            let (at, face) = seat(free);
            let f = &mut self.list[i];
            (f.does, f.left) = (Does::Sit, luck.between(25.0, 60.0));
            f.go(Spot::Seat(free), at, Some(face));
            return;
        }
        let from = self.list[i].at;
        // Not all across the zoo each time.
        let mut near = |_| luck.below(PENS.len());
        let any = (0..3).map(&mut near).min_by(|a, b| PENS[*a].mid().distance(from).total_cmp(&PENS[*b].mid().distance(from)));
        let pen = meal.map_or(any.unwrap_or(0), |m| m.pen);
        let (at, face) = view(pen, meal.is_some(), luck);
        let f = &mut self.list[i];
        let roll = luck.unit();
        f.does = match roll {
            r if r < if meal.is_some() { 0.5 } else { 0.25 } => Does::Film,
            r if r < 0.6 => Does::Talk,
            _ => Does::Stand,
        };
        f.left = if meal.is_some() { luck.between(45.0, 70.0) } else { luck.between(9.0, 24.0) };
        f.go(Spot::Pen(pen), at, Some(face));
    }

    fn works(&mut self, i: usize, s: &Senses, cast: &Cast, dt: f32, news: &mut Vec<News>) {
        let f = &mut self.list[i];
        if f.scared > 0.0 {
            f.path.clear();
            f.stays(Does::Cower);
            return;
        }
        let (at, face) = post(f.job, s.hour, cast.loose);
        if f.path.is_empty() && f.at.distance(at) > 0.9 {
            f.go(Spot::Post, at, Some(face));
        }
        if !f.path.is_empty() {
            // Where they are wanted may have changed on the way.
            if f.path.last() != Some(&at) {
                f.go(Spot::Post, at, Some(face));
            }
            let speed = if f.job == Job::Feeder { 1.9 } else { WALK };
            if !f.walks(speed, dt) {
                return;
            }
        }
        f.face = Some(face);
        let near = s.hero.filter(|h| h.on_foot).map(|h| flat(h.at) - f.at).filter(|d| d.length() < 5.0);
        if let Some(d) = near
            && f.job != Job::Feeder
        {
            // Looks at whoever comes, but does not turn the back to the shop.
            f.face = Some(face + turn(face, yaw_of(d)).clamp(-1.3, 1.3));
        }
        let serves = serving(s.hour).filter(|_| f.job == Job::Feeder);
        f.stays(if serves.is_some() || near.is_some() && f.job != Job::Feeder { Does::Talk } else { Does::Stand });
        if let Some(m) = serves
            && self.told != (s.day, m.pen)
            && s.hero.is_some_and(|h| flat(h.at).distance(f.at) < 25.0)
        {
            self.told = (s.day, m.pen);
            f.says(m.says, 12.0, news);
        }
    }

    /// Round and round, and after whoever should not be here.
    fn watches(&mut self, i: usize, s: &Senses, cast: &Cast, dt: f32, news: &mut Vec<News>) {
        const ROUND: [usize; 9] = [9, 0, 1, 8, 5, 4, 3, 8, 7];
        let f = &mut self.list[i];
        if f.scared > 0.0 {
            f.path.clear();
            f.stays(Does::Cower);
            return;
        }
        // Whoever helps here, or has other business and other people after them, he leaves alone.
        let his = |h: &Hero| !h.seated && !h.busy && !h.hunted && !h.bucket && !cast.loose;
        let hero = s.hero.filter(|h| his(h) && inside(GROUNDS, flat(h.at), 0.0));
        let to = hero.map(|h| flat(h.at) - f.at);
        let sees = to.is_some_and(|d| {
            let far = d.length();
            far < 5.0 || far < 17.0 && (self.chase > 0.0 || d.dot(ahead(f.yaw)) > 0.35 * far)
        });
        if let Some(d) = to.filter(|_| sees && (0.0..25.0).contains(&self.chase)) {
            if self.chase <= 0.0 {
                f.says("Oi! We're closed. So are they.", 6.0, news);
            }
            self.chase += dt;
            if d.length() < 1.7 {
                f.says("Tickets from eight. Mind the step.", 20.0, news);
                news.push(News::Lead(SHOWN_OUT, 0.0));
                self.chase = -10.0;
                f.path.clear();
                return;
            }
            f.path.clear();
            // Only just slower than somebody who runs.
            f.order = Order { way: d.normalize_or_zero(), speed: 3.9, face: None, does: Does::Stand };
            return;
        }
        // He gets his breath back.
        if self.chase > 0.0 {
            self.chase = -12.0;
        } else {
            self.chase = (self.chase + dt).min(0.0);
        }
        if f.path.is_empty() {
            f.left -= dt;
            f.stays(Does::Stand);
            if f.left <= 0.0 {
                f.left = self.luck.between(3.0, 8.0);
                f.seen.0 += 1;
                let to = NODES[ROUND[f.seen.0 as usize % ROUND.len()]];
                f.go(Spot::Round, to, None);
            }
        } else {
            f.walks(1.2, dt);
        }
    }

    fn speaks(&mut self, i: usize, s: &Senses, cast: &Cast, news: &mut Vec<News>) {
        let f = &mut self.list[i];
        let near = s.hero.filter(|h| h.on_foot && !h.busy && flat(h.at).distance(f.at) < 6.0);
        if near.is_none() || f.quiet > 0.0 || f.scared > 0.0 || f.job == Job::Night {
            return;
        }
        let luck = &mut self.luck;
        let staff = f.job != Job::Visitor;
        let inside = near.is_some_and(|h| inside(GROUNDS, flat(h.at), 0.5));
        if staff && inside && !cast.paid && is_open(s.hour) {
            f.says(TICKET[luck.below(TICKET.len())], 22.0, news);
        } else if cast.loose && staff {
            f.says(HORN[luck.below(HORN.len())], 25.0, news);
        } else if cast.loose {
            f.says(LOOSE[luck.below(LOOSE.len())], 40.0, news);
        } else if !staff && f.path.is_empty() {
            f.says(TALK[luck.below(TALK.len())], 45.0, news);
        } else {
            return;
        }
        // One at a time.
        self.list.iter_mut().for_each(|f| f.quiet = f.quiet.max(9.0));
    }

    /// Something loud: whoever is near takes cover or leaves.
    pub fn bang(&mut self, at: Vec2, reach: f32) {
        for f in self.list.iter_mut().filter(|f| f.at.distance(at) < reach) {
            f.scared = 14.0;
        }
    }
    /// Somebody hurts an animal: the nearest one says what everybody thinks.
    pub fn object(&mut self, at: Vec2, news: &mut Vec<News>) {
        let text = OBJECTS[self.luck.below(OBJECTS.len())];
        let near = self.list.iter_mut().filter(|f| f.up && f.fate == Fate::Here && f.at.distance(at) < 30.0);
        if let Some(f) = near.min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at))) {
            f.says(text, 12.0, news);
        }
    }
    /// Whether one of those who work here is so near to a place.
    pub fn staff_near(&self, at: Vec2, reach: f32) -> bool {
        let serves = |f: &Folk| !matches!(f.job, Job::Visitor | Job::Night) && f.up && f.scared <= 0.0 && f.fate == Fate::Here;
        self.list.iter().any(|f| serves(f) && f.at.distance(at) < reach)
    }
    /// Whether whoever has this job stands where they work and has a hand free.
    pub fn serves(&self, job: Job) -> bool {
        self.list.iter().any(|f| f.job == job && f.up && f.scared <= 0.0 && f.fate == Fate::Here && f.path.is_empty())
    }
    /// Whether somebody of ours is about to go through the turnstile.
    pub fn at_stile(&self) -> bool {
        self.list.iter().any(|f| f.fate == Fate::Here && !f.path.is_empty() && f.at.distance(STILE) < 2.6)
    }
    /// The keeper who throws food now, for the picture.
    pub fn thrower(&self) -> Option<&Folk> {
        self.list.iter().find(|f| f.job == Job::Feeder && f.up && f.path.is_empty())
    }
}

/// Where somebody works at an hour.
fn post(job: Job, hour: f32, loose: bool) -> (Vec2, f32) {
    match job {
        Job::Tickets => SELLER,
        Job::Cafe => COOK,
        Job::Head if loose => AT_GATE,
        Job::Night => (NODES[0], 0.0),
        Job::Feeder => {
            // Already on the way to the next one, once the last is over.
            let next = MEALS.iter().find(|m| hour < m.hour + LASTS);
            next.map_or((IN_YARD.0 + v(3.0, 3.0), IN_YARD.1), |m| (PENS[m.pen].server(), PENS[m.pen].yaw() + PI))
        }
        _ => IN_YARD,
    }
}

/// A place in front of a pen, and the way one looks from there.
fn view(pen: usize, meal: bool, luck: &mut Luck) -> (Vec2, f32) {
    let p = &PENS[pen];
    if pen == SNAKES {
        let along = luck.between(-4.4, 4.4);
        return (p.at(along, luck.between(4.0, 17.0)), yaw_of(p.at(along.signum(), 0.0) - p.at(0.0, 0.0)));
    }
    let along = if meal {
        // The keeper needs room.
        let side = if luck.unit() < 0.5 { 1.0 } else { -1.0 };
        p.gate * 0.5 + side * luck.between(1.8, 7.5)
    } else {
        luck.between(-0.42, 0.42) * p.wide()
    };
    (p.at(along, -luck.between(1.0, 2.5)), p.yaw() + PI)
}
