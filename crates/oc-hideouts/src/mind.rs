//! What the guards of one hideout think, together. The caller tells where everybody is, [`Squad::think`] says what each wants to do.
//!
//! Calm, curious, searching, alarmed, and calm again after a while. Only what they see, hear or are told counts: nobody knows where
//! the player is without a reason.

use crate::{
    dice::Dice,
    groups::pick,
    layout::{Doing, Layout},
    nav::Nav,
    sense::{self, Noise, NoiseKind, Prey, clear, flat, glimpse, hears, yaw_to},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{World, clouded};

const STROLL: f32 = 1.4;
const LOOK: f32 = 1.6;
const HURRY: f32 = 2.6;
const RUN: f32 = 4.1;
/// So much doubt sends a guard to look.
const CURIOUS: f32 = 0.4;
/// Seconds from the first sight to the shout that everybody hears. Who is quick stops it.
const SHOUT: f64 = 1.3;
/// They stop fighting and start looking after so long without a sight.
const LOST: f64 = 4.0;
/// How long the alarm lasts before one of them calls for more people, and how long that takes.
const CALL: (f64, f64) = (5.0, 7.0);
/// Somebody knocked out wakes up by himself after this.
pub const ASLEEP: f64 = 240.0;
/// They follow this far out of the fence.
const LEASH: f32 = 14.0;
/// So long the lift takes from floor to floor.
const LIFT: f64 = 5.0;
/// Ways worked out at most in one go.
const PATHS: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    #[default]
    Move,
    Sit,
    Talk,
    Phone,
    Work,
    Aim,
}
/// What a guard wants to do now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    /// Length 0 or 1.
    pub way: Vec2,
    pub speed: f32,
    pub face: Option<f32>,
    pub pose: Pose,
    /// Shoot or strike at this.
    pub attack: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mind {
    Routine,
    /// Goes to see what that was.
    Look {
        at: Vec3,
        since: f64,
        there: Option<f64>,
        fast: bool,
    },
    /// Talks to a stranger.
    Warn {
        since: f64,
        said: usize,
    },
    Fight,
    Search {
        spot: Option<Vec3>,
        there: Option<f64>,
    },
    /// Calls for more people.
    Call {
        since: f64,
    },
    /// Wakes a comrade.
    Wake {
        who: usize,
        there: Option<f64>,
    },
    /// Goes to the switch.
    Switch {
        there: Option<f64>,
    },
}

/// Whether somebody at `other` could catch what is shot from one place at another; further off it spreads.
fn in_line(from: Vec3, to: Vec3, other: Vec3) -> bool {
    let (way, d) = (flat(to - from), flat(other - from));
    let far = way.length();
    let along = d.dot(way / far.max(0.01));
    let beside = d.perp_dot(way / far.max(0.01)).abs();
    let height = from.y + (to.y - from.y) * along / far.max(0.01);
    along > 0.3 && along < far - 0.3 && beside < 0.5 + 0.03 * along && (other.y - height).abs() < 1.6
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Down {
    pub dead: bool,
    pub until: f64,
    pub found: bool,
}

#[derive(Clone, Debug)]
pub struct Guard {
    /// Of the layout's posts; `None` for those who came later.
    pub post: Option<usize>,
    pub gun: bool,
    pub boss: bool,
    /// Written by the caller.
    pub at: Vec3,
    pub yaw: f32,
    /// Still on the way here, in a car.
    pub away: bool,

    pub down: Option<Down>,
    pub mind: Mind,
    /// 0 unaware to 1 sure.
    pub notice: f32,
    /// Has the prey in view right now.
    pub sees: bool,
    pub order: Order,
    stop: usize,
    waited: f32,
    path: Vec<Vec3>,
    leg: usize,
    goal: Option<Vec3>,
    stuck: f32,
    dodge: f32,
    /// Where he got stuck, and how often there.
    snag: (Vec3, u8),
    was: Vec3,
    /// At the door of a lift since then.
    lift: Option<f64>,
    /// The lift is up: he steps out there, looking that way. The caller sets him there and takes this away.
    pub steps_out: Option<(Vec3, f32)>,
}
impl Guard {
    pub fn new(post: Option<usize>, gun: bool, boss: bool, at: Vec3, yaw: f32) -> Guard {
        Guard {
            post,
            gun,
            boss,
            at,
            yaw,
            away: false,
            down: None,
            mind: Mind::Routine,
            notice: 0.0,
            sees: false,
            order: Order::default(),
            stop: 0,
            waited: 0.0,
            path: Vec::new(),
            leg: 0,
            goal: None,
            stuck: 0.0,
            dodge: 0.0,
            snag: (at, 0),
            was: at,
            lift: None,
            steps_out: None,
        }
    }
    pub fn up(&self) -> bool {
        self.down.is_none() && !self.away
    }
    fn set(&mut self, mind: Mind) {
        self.mind = mind;
        self.path.clear();
        (self.goal, self.waited) = (None, 0.0);
    }
    /// Begins the round at another stop.
    pub fn from_stop(mut self, stop: usize) -> Guard {
        self.stop = stop;
        self
    }
}

/// What is so in this moment.
pub struct Scene<'a> {
    pub world: &'a World,
    pub nav: &'a Nav,
    pub layout: &'a Layout,
    pub now: f64,
    pub dt: f32,
    pub prey: Option<Prey>,
    /// The prey has a weapon out, has hurt one of them or took something before their eyes.
    pub hostile: bool,
    pub fog: f32,
    /// Clouds nobody sees through: middle and radius.
    pub smokes: &'a [(Vec3, f32)],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// One is sure for the first time since they were calm.
    Seen,
    Alarm,
    Calm,
    /// Guard number so-and-so says it.
    Say(usize, &'static str),
    /// The call for more people went through.
    Called,
    LightsOn,
    /// A comrade woke this one, or he woke by himself.
    Woke(usize),
}

#[derive(Clone, Debug)]
pub struct Squad {
    pub guards: Vec<Guard>,
    /// Everybody knows.
    pub alarm: bool,
    seen: bool,
    pub last_known: Option<Vec3>,
    last_seen: f64,
    shout_at: Option<f64>,
    alarm_since: f64,
    pub called: bool,
    pub lights_out: bool,
    /// They were alarmed once and look twice from now on.
    wary: bool,
    said_at: f64,
    dice: Dice,
    paths: u32,
    /// Who thinks first this time.
    first: usize,
    /// Whom the player is taking hold of from behind. The step that takes is no warning to them.
    pub grabbed: Option<usize>,
}

impl Squad {
    pub fn new(guards: Vec<Guard>, seed: u64) -> Squad {
        Squad {
            guards,
            alarm: false,
            seen: false,
            last_known: None,
            last_seen: f64::NEG_INFINITY,
            shout_at: None,
            alarm_since: 0.0,
            called: false,
            lights_out: false,
            wary: false,
            said_at: f64::NEG_INFINITY,
            dice: Dice(seed),
            paths: 0,
            first: 0,
            grabbed: None,
        }
    }

    pub fn standing(&self) -> usize {
        self.guards.iter().filter(|g| g.down.is_none()).count()
    }
    /// 0 calm, 1 curious, 2 searching, 3 alarmed.
    pub fn mood(&self, now: f64) -> u8 {
        if self.alarm {
            return if now - self.last_seen < LOST { 3 } else { 2 };
        }
        u8::from(self.guards.iter().any(|g| g.up() && !matches!(g.mind, Mind::Routine)))
    }

    fn say(&mut self, who: usize, lines: &[&'static str], now: f64, news: &mut Vec<News>) {
        if now - self.said_at < 1.6 {
            return;
        }
        if let Some(line) = pick(lines, self.dice.roll()) {
            self.said_at = now;
            news.push(News::Say(who, line));
        }
    }

    /// Everybody is called to arms.
    pub fn raise(&mut self, at: Option<Vec3>, now: f64, news: &mut Vec<News>) {
        if let Some(at) = at {
            (self.last_known, self.last_seen) = (Some(at), now);
        }
        // Told without a place, they begin with a search.
        self.last_seen = self.last_seen.max(now - LOST);
        self.shout_at = None;
        if self.standing() == 0 {
            return;
        }
        if !self.alarm {
            (self.alarm, self.wary, self.alarm_since) = (true, true, now);
            news.push(News::Alarm);
        }
        for g in self.guards.iter_mut().filter(|g| g.up() && !matches!(g.mind, Mind::Fight | Mind::Call { .. })) {
            g.set(Mind::Fight);
        }
    }

    /// Back to their posts.
    pub fn calm(&mut self, news: &mut Vec<News>) {
        if self.alarm || self.seen {
            news.push(News::Calm);
        }
        (self.alarm, self.seen, self.shout_at, self.last_known) = (false, false, None, None);
        for g in self.guards.iter_mut().filter(|g| g.up()) {
            g.set(Mind::Routine);
            g.notice = 0.0;
        }
    }

    /// One was hurt and is still on his feet. `from` is who did it.
    pub fn struck(&mut self, who: usize, from: Vec3, now: f64, news: &mut Vec<News>) {
        let Some(g) = self.guards.get_mut(who).filter(|g| g.up()) else { return };
        // From far away he only knows that he was hit.
        let known = g.at.distance(from) < 40.0;
        let at = if known { from } else { g.at };
        (g.notice, g.yaw) = (1.0, yaw_to(g.at, from));
        if !matches!(g.mind, Mind::Fight) {
            g.set(Mind::Fight);
        }
        (self.last_known, self.last_seen) = (Some(at), if known { now } else { now - LOST });
        if known && !self.seen {
            self.seen = true;
            news.push(News::Seen);
        }
        if !self.alarm {
            self.shout_at.get_or_insert(now + SHOUT);
        }
    }

    /// People from outside, still in their car.
    pub fn join(&mut self, gun: bool, at: Vec3, yaw: f32) {
        let mut g = Guard::new(None, gun, false, at, yaw);
        g.away = true;
        self.guards.push(g);
    }
    /// One of them is out of the car.
    pub fn arrived(&mut self, who: usize, now: f64) {
        let mind = match self.last_known {
            _ if self.alarm => Mind::Fight,
            Some(at) => Mind::Look { at, since: now, there: None, fast: true },
            None => Mind::Routine,
        };
        if let Some(g) = self.guards.get_mut(who).filter(|g| g.away) {
            g.away = false;
            g.set(mind);
        }
    }

    pub fn fell(&mut self, who: usize, dead: bool, now: f64) {
        if let Some(g) = self.guards.get_mut(who) {
            let found = g.down.is_some_and(|d| d.found);
            g.down = Some(Down { dead, until: now + ASLEEP, found });
            (g.order, g.notice, g.sees) = (Order::default(), 0.0, false);
            (g.lift, g.steps_out) = (None, None);
            g.set(Mind::Routine);
        }
    }

    pub fn hear(&mut self, s: &Scene, noise: &Noise, news: &mut Vec<News>) {
        // Whoever knows already goes by every sound.
        let deaf = self.grabbed.filter(|_| noise.kind == NoiseKind::Step && !self.alarm);
        let mut ears: Vec<(f32, usize)> = self
            .guards
            .iter()
            .enumerate()
            .filter(|(i, g)| g.up() && (deaf != Some(*i) || g.sees) && hears(s.world, g.at, noise))
            .map(|(i, g)| (g.at.distance(noise.at), i))
            .collect();
        ears.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&(_, first)) = ears.first() else { return };
        if self.alarm {
            // They look where it came from.
            for &(_, i) in ears.iter().take(3) {
                if let Mind::Search { spot, there } = &mut self.guards[i].mind {
                    (*spot, *there) = (Some(noise.at), None);
                }
            }
            return;
        }
        if noise.kind == NoiseKind::Shot && s.layout.holds(noise.at, 12.0) {
            self.say(first, s.layout.group.lines.seen, s.now, news);
            return self.raise(Some(noise.at), s.now, news);
        }
        let many = match noise.kind {
            NoiseKind::Step | NoiseKind::Whistle => 1,
            NoiseKind::Thud | NoiseKind::Glass => 2,
            _ => 3,
        };
        let fast = matches!(noise.kind, NoiseKind::Fight | NoiseKind::Shot | NoiseKind::Glass | NoiseKind::Crash);
        let mut turned = false;
        for &(_, i) in ears.iter().take(many) {
            let g = &mut self.guards[i];
            match &mut g.mind {
                Mind::Routine | Mind::Switch { .. } => {
                    turned = true;
                    g.set(Mind::Look { at: noise.at, since: s.now, there: None, fast });
                }
                Mind::Look { at, there, .. } => {
                    // Steps nearby only turn the head of one who is looking already.
                    if at.distance(noise.at) > 1.0 {
                        (*at, *there) = (noise.at, None);
                        (g.goal, g.path) = (None, Vec::new());
                    }
                }
                _ => continue,
            }
            if noise.kind == NoiseKind::Step {
                g.notice = g.notice.max(CURIOUS);
            }
        }
        if turned {
            self.say(first, s.layout.group.lines.curious, s.now, news);
        }
    }

    pub fn think(&mut self, s: &Scene, news: &mut Vec<News>) {
        self.paths = PATHS;
        self.look(s, news);
        self.find_bodies(s, news);
        self.agree(s, news);
        // In turns, so that nobody waits for a way for ever because others always ask before him.
        self.first += 1;
        for k in 0..self.guards.len() {
            let i = (self.first + k) % self.guards.len();
            if self.guards[i].up() && self.guards[i].steps_out.is_none() {
                self.act(i, s, news);
            }
        }
        self.keep_apart();
    }

    // ---- eyes ------------------------------------------------------------------------------------------------------------

    fn look(&mut self, s: &Scene, news: &mut Vec<News>) {
        let stranger = s.prey.is_some_and(|p| s.layout.holds(p.at, 1.0));
        for i in 0..self.guards.len() {
            let g = &mut self.guards[i];
            if let Some(d) = g.down {
                if !d.dead && s.now > d.until {
                    g.down = None;
                    g.set(Mind::Look { at: g.at, since: s.now, there: None, fast: false });
                    news.push(News::Woke(i));
                }
                continue;
            }
            if g.away {
                continue;
            }
            let keen = match (self.alarm, self.wary, g.order.pose) {
                (true, ..) => 1.3,
                (_, _, Pose::Sit | Pose::Phone | Pose::Work) => 0.75,
                (_, true, _) => 1.15,
                _ => 1.0,
            };
            let rate = s
                .prey
                .filter(|p| !clouded(s.smokes, g.at + Vec3::Y * sense::EYE, p.at + Vec3::Y))
                .map_or(0.0, |p| glimpse(s.world, g.at, g.yaw, &p, keen, s.fog));
            g.notice = if rate > 0.0 { g.notice + rate * s.dt } else { g.notice - sense::FADE * s.dt }.clamp(0.0, 1.0);
            if !stranger && !self.alarm && !s.hostile {
                // Everybody may walk past.
                g.notice = g.notice.min(CURIOUS - 0.1);
            }
            g.sees = rate > 0.0 && (g.notice >= 1.0 || (self.alarm && g.notice > 0.3));
            let Some(prey) = s.prey else { continue };
            if g.sees {
                g.notice = 1.0;
                (self.last_known, self.last_seen) = (Some(prey.at), s.now);
                if !self.seen {
                    self.seen = true;
                    news.push(News::Seen);
                }
                if matches!(g.mind, Mind::Routine | Mind::Look { .. } | Mind::Switch { .. } | Mind::Wake { .. }) {
                    let talks = s.layout.group.patience > 0.0 && !s.hostile && !self.alarm && !self.wary;
                    g.set(if talks { Mind::Warn { since: s.now, said: 0 } } else { Mind::Fight });
                    if !talks {
                        self.shout_at.get_or_insert(s.now + SHOUT);
                        self.say(i, s.layout.group.lines.seen, s.now, news);
                    }
                } else if matches!(g.mind, Mind::Search { .. }) {
                    g.set(Mind::Fight);
                }
            } else if g.notice > CURIOUS && rate > 0.0 {
                match &mut g.mind {
                    Mind::Routine => {
                        g.set(Mind::Look { at: prey.at, since: s.now, there: None, fast: false });
                        self.say(i, s.layout.group.lines.curious, s.now, news);
                    }
                    Mind::Look { at, .. } => *at = prey.at,
                    _ => {}
                }
            }
        }
    }

    fn find_bodies(&mut self, s: &Scene, news: &mut Vec<News>) {
        for b in 0..self.guards.len() {
            let Some(down) = self.guards[b].down.filter(|d| !d.found) else { continue };
            let at = self.guards[b].at;
            let sees = |g: &Guard| {
                let far = flat(at - g.at).length();
                let ahead = sense::wrap(yaw_to(g.at, at) - g.yaw).abs() < 1.0;
                let busy = matches!(g.mind, Mind::Fight | Mind::Warn { .. });
                g.up() && !busy && far < 11.0 && (ahead || far < 1.0) && clear(s.world, g.at + Vec3::Y * sense::EYE, at + Vec3::Y * 0.4)
            };
            let Some(finder) = self.guards.iter().position(sees) else { continue };
            if let Some(d) = &mut self.guards[b].down {
                d.found = true;
            }
            self.say(finder, s.layout.group.lines.body, s.now, news);
            let known = self.last_known.filter(|_| s.now - self.last_seen < LOST);
            self.raise(None, s.now, news);
            if known.is_none() {
                // Nobody knows who did it: they start here.
                (self.last_known, self.last_seen) = (Some(at), s.now - LOST);
                self.start_search(s, news);
            }
            if !down.dead {
                self.guards[finder].set(Mind::Wake { who: b, there: None });
            }
        }
    }

    // ---- together --------------------------------------------------------------------------------------------------------

    fn start_search(&mut self, s: &Scene, news: &mut Vec<News>) {
        for g in self.guards.iter_mut().filter(|g| g.up() && matches!(g.mind, Mind::Fight | Mind::Warn { .. })) {
            g.set(Mind::Search { spot: None, there: None });
        }
        // The first two go where the prey was last.
        if let Some(at) = self.last_known {
            let mut near: Vec<usize> = (0..self.guards.len()).filter(|i| self.guards[*i].up()).collect();
            near.sort_by(|a, b| self.guards[*a].at.distance(at).total_cmp(&self.guards[*b].at.distance(at)));
            for i in near.iter().take(2) {
                if let Mind::Search { spot, .. } = &mut self.guards[*i].mind {
                    *spot = Some(at);
                }
            }
            if let Some(&i) = near.first() {
                self.say(i, s.layout.group.lines.lost, s.now, news);
            }
        }
    }

    fn agree(&mut self, s: &Scene, news: &mut Vec<News>) {
        if self.shout_at.is_some_and(|t| s.now >= t) {
            // Who was to shout may be on the ground by now.
            let able = self.guards.iter().any(|g| g.up() && matches!(g.mind, Mind::Fight));
            self.shout_at = None;
            if able {
                self.raise(None, s.now, news);
            }
        }
        if !self.alarm {
            // One who fights alone and lost the prey looks on, and then lets it be.
            for g in self.guards.iter_mut().filter(|g| g.up() && matches!(g.mind, Mind::Fight)) {
                if self.shout_at.is_none() && s.now - self.last_seen > LOST {
                    g.set(Mind::Look { at: self.last_known.unwrap_or(g.at), since: s.now, there: None, fast: false });
                }
            }
            if self.seen && s.now - self.last_seen > 20.0 {
                self.calm(news);
            }
            if self.lights_out && !self.guards.iter().any(|g| g.up() && matches!(g.mind, Mind::Switch { .. })) {
                let at = s.layout.fuse;
                let idle = |g: &Guard| g.up() && matches!(g.mind, Mind::Routine) && (g.at.y - at.y).abs() < 12.0;
                let next = (0..self.guards.len())
                    .filter(|i| idle(&self.guards[*i]))
                    .min_by(|a, b| self.guards[*a].at.distance(at).total_cmp(&self.guards[*b].at.distance(at)));
                if let Some(i) = next {
                    self.guards[i].set(Mind::Switch { there: None });
                    self.say(i, s.layout.group.lines.dark, s.now, news);
                }
            }
            return;
        }
        let unseen = s.now - self.last_seen;
        if unseen > LOST && self.guards.iter().any(|g| g.up() && matches!(g.mind, Mind::Fight)) {
            self.start_search(s, news);
        }
        if unseen > LOST + f64::from(s.layout.group.search) {
            if let Some(i) = self.guards.iter().position(Guard::up) {
                self.say(i, s.layout.group.lines.nothing, s.now, news);
            }
            return self.calm(news);
        }
        if !self.called && s.now - self.alarm_since > CALL.0 && !s.layout.drive.is_empty() {
            // The boss, or else somebody who does not see the prey.
            let free = |g: &Guard| g.up() && g.post.is_some() && !g.sees;
            let caller = self.guards.iter().position(|g| free(g) && g.boss).or(self.guards.iter().position(free));
            if let Some(i) = caller {
                self.called = true;
                self.guards[i].set(Mind::Call { since: s.now });
                self.say(i, s.layout.group.lines.call, s.now, news);
            }
        }
    }

    /// They do not walk into each other.
    fn keep_apart(&mut self) {
        let places: Vec<Option<Vec3>> = self.guards.iter().map(|g| g.up().then_some(g.at)).collect();
        for (i, g) in self.guards.iter_mut().enumerate().filter(|(_, g)| g.up() && g.order.speed > 0.0) {
            for other in places.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, p)| *p) {
                let d = flat(g.at - other);
                let far = d.length();
                if far < 0.9 && far > 0.01 && (g.at.y - other.y).abs() < 1.0 {
                    g.order.way = (g.order.way + d / far * 0.7 + (d / far).perp() * 0.4).normalize_or_zero();
                }
            }
        }
    }

    // ---- one ---------------------------------------------------------------------------------------------------------------

    /// Get there. True when there, or as near as one gets. Those from outside take the lift, the others mind their own floor.
    fn go(&mut self, i: usize, s: &Scene, to: Vec3, speed: f32) -> bool {
        let g = &self.guards[i];
        let ride = if g.post.is_none() { s.nav.lift(s.layout, g.at, to) } else { None };
        let Some((door, out, yaw)) = ride else {
            self.guards[i].lift = None;
            return self.walk(i, s, to, speed);
        };
        // Three do not fit in front of the door, so near is there.
        if flat(door - g.at).length() > 1.5 && !self.walk(i, s, door, speed) {
            return false;
        }
        let g = &mut self.guards[i];
        let since = *g.lift.get_or_insert(s.now);
        g.order = Order { face: Some(yaw_to(g.at, door)), ..Order::default() };
        if s.now - since > LIFT {
            // Side by side.
            let side = (i % 3) as f32 - 1.0;
            g.steps_out = Some((out + Vec3::new(yaw.cos(), 0.0, -yaw.sin()) * side * 0.8, yaw));
            (g.lift, g.goal) = (None, None);
        }
        false
    }

    /// Walk there. True when there, or as near as one gets.
    fn walk(&mut self, i: usize, s: &Scene, to: Vec3, speed: f32) -> bool {
        let g = &mut self.guards[i];
        let gap = to - g.at;
        if flat(gap).length() < 0.4 && gap.y.abs() < 1.0 {
            (g.goal, g.stuck) = (None, 0.0);
            return true;
        }
        let anew = g.goal.is_none_or(|old| old.distance(to) > 1.2);
        if anew && s.nav.apart(g.at, to) {
            // As near as he gets. That costs no search, and leaves the ways to those who have one.
            return true;
        }
        // Until it is his turn he keeps to the old way.
        let waits = anew && self.paths == 0;
        if waits && g.goal.is_none() {
            return false;
        }
        if anew && !waits {
            self.paths -= 1;
            let knee = Vec3::Y * 0.5;
            let path = match s.nav.path(s.world, g.at, to, false).or_else(|| s.nav.outside(s.world, g.at, to)) {
                Some(path) => path,
                // He is in the street himself.
                None if s.nav.nearest(g.at, 2.0).is_none() && clear(s.world, g.at + knee, to + knee) => vec![g.at, to],
                // From the street, where the grid does not go: the way the car takes, and in by the first way.
                None if s.layout.away(g.at) > 4.0 => s.layout.from_the_street(s.world, g.at),
                None => return true,
            };
            (g.path, g.leg, g.goal) = (path, 1, Some(to));
        }
        let next = loop {
            match g.path.get(g.leg) {
                Some(p) if flat(*p - g.at).length() < 0.3 && (p.y - g.at.y).abs() < 0.8 => g.leg += 1,
                Some(p) => break *p,
                None => {
                    g.goal = None;
                    return !waits;
                }
            }
        };
        // Held up by something that was not there before: a step aside, then a new way.
        let moved = flat(g.at - g.was).length();
        g.was = g.at;
        g.stuck = if moved < speed * s.dt * 0.2 { g.stuck + s.dt } else { (g.stuck - s.dt * 2.0).max(0.0) };
        if g.stuck > 0.9 {
            // Longer every time, for something as long as a car; then to the other side.
            let again = if g.snag.0.distance(g.at) < 6.0 { g.snag.1 % 8 + 1 } else { 1 };
            (g.snag, g.stuck, g.dodge, g.goal) = ((g.at, again), 0.0, 0.6 * f32::from((again - 1) % 4 + 1), None);
        }
        let mut way = flat(next - g.at).normalize_or_zero();
        if g.dodge > 0.0 {
            g.dodge -= s.dt;
            let side = if g.snag.1 > 4 { -1.0 } else { 1.0 };
            way = (way * 0.3 + way.perp() * side).normalize_or_zero();
        }
        g.order = Order { way, speed, ..Order::default() };
        false
    }

    /// Looks left and right.
    fn gaze(&mut self, i: usize, since: f64, s: &Scene, middle: f32) {
        let turn = ((s.now - since) as f32 * 1.7).sin() * 1.1;
        self.guards[i].order = Order { face: Some(middle + turn), ..Order::default() };
    }

    fn act(&mut self, i: usize, s: &Scene, news: &mut Vec<News>) {
        self.guards[i].order = Order { face: self.guards[i].order.face, ..Order::default() };
        let at = self.guards[i].at;
        match self.guards[i].mind {
            Mind::Routine => self.routine(i, s),
            Mind::Look { at: spot, since, there, fast } => {
                if s.now - since < 0.8 {
                    // A moment to wonder.
                    self.guards[i].order.face = Some(yaw_to(at, spot));
                    return;
                }
                match there {
                    None => {
                        if self.go(i, s, spot, if fast { HURRY } else { LOOK }) {
                            self.guards[i].mind = Mind::Look { at: spot, since, there: Some(s.now), fast };
                            if flat(spot - at).length() > 0.5 {
                                self.guards[i].order.face = Some(yaw_to(at, spot));
                            }
                        }
                    }
                    Some(t) if s.now - t < 4.0 => {
                        let middle = if flat(spot - at).length() > 0.5 { yaw_to(at, spot) } else { (t as f32 * 7.0).sin() * 3.0 };
                        self.gaze(i, t, s, middle);
                    }
                    Some(_) => {
                        self.guards[i].set(Mind::Routine);
                        self.guards[i].notice = 0.0;
                        self.say(i, s.layout.group.lines.nothing, s.now, news);
                    }
                }
            }
            Mind::Warn { since, said } => self.warn(i, since, said, s, news),
            Mind::Fight => self.fight(i, s),
            Mind::Search { spot, there } => {
                let Some(goal) = spot else {
                    // Help from outside goes up to where the prey was.
                    let other = self.last_known.filter(|p| self.guards[i].post.is_none() && s.nav.lift(s.layout, at, *p).is_some());
                    let spot = other.or_else(|| self.somewhere(at, s));
                    self.guards[i].mind = Mind::Search { spot: Some(spot.unwrap_or(at)), there: None };
                    return;
                };
                match there {
                    None => {
                        if self.go(i, s, goal, LOOK + 0.4) {
                            self.guards[i].mind = Mind::Search { spot, there: Some(s.now) };
                        }
                    }
                    Some(t) if s.now - t < 2.6 => self.gaze(i, t, s, (t as f32 * 5.0).sin() * 3.0),
                    Some(_) => self.guards[i].set(Mind::Search { spot: None, there: None }),
                }
            }
            Mind::Call { since } => {
                self.guards[i].order = Order { pose: Pose::Phone, ..Order::default() };
                if s.now - since > CALL.1 {
                    news.push(News::Called);
                    self.guards[i].set(if self.alarm { Mind::Fight } else { Mind::Routine });
                }
            }
            Mind::Wake { who, there } => {
                let Some(body) = self.guards.get(who).filter(|g| g.down.is_some_and(|d| !d.dead)).map(|g| g.at) else {
                    let next = if self.alarm { Mind::Search { spot: None, there: None } } else { Mind::Routine };
                    return self.guards[i].set(next);
                };
                let near = flat(body - at).length() < 1.4;
                match there {
                    None if near || self.go(i, s, body, HURRY) => self.guards[i].mind = Mind::Wake { who, there: Some(s.now) },
                    None => {}
                    Some(t) => {
                        self.guards[i].order = Order { face: Some(yaw_to(at, body)), pose: Pose::Work, ..Order::default() };
                        if s.now - t > 3.0 {
                            if near && let Some(d) = &mut self.guards[who].down {
                                d.until = s.now;
                            }
                            self.guards[i].set(Mind::Search { spot: None, there: None });
                        }
                    }
                }
            }
            Mind::Switch { there } => match there {
                _ if !self.lights_out => self.guards[i].set(Mind::Routine),
                None => {
                    if self.go(i, s, s.layout.fuse, LOOK) {
                        self.guards[i].mind = Mind::Switch { there: Some(s.now) };
                    }
                }
                Some(t) => {
                    self.guards[i].order = Order { pose: Pose::Work, ..Order::default() };
                    if s.now - t > 2.5 {
                        self.lights_out = false;
                        news.push(News::LightsOn);
                        self.guards[i].set(Mind::Routine);
                    }
                }
            },
        }
    }

    fn routine(&mut self, i: usize, s: &Scene) {
        let g = &self.guards[i];
        let stop = match g.post {
            Some(p) => {
                let stops = &s.layout.guards[p].stops;
                stops[g.stop % stops.len()]
            }
            // Those who came later stand in the middle of the place.
            None => crate::layout::Stop { at: s.layout.guards[0].stops[0].at, yaw: g.yaw, seconds: 60.0, doing: Doing::Stand },
        };
        if g.waited == 0.0 && !self.go(i, s, stop.at, STROLL) {
            return;
        }
        let g = &mut self.guards[i];
        g.waited += s.dt.max(1e-4);
        let pose = match stop.doing {
            Doing::Stand => Pose::Move,
            Doing::Sit => Pose::Sit,
            Doing::Talk => Pose::Talk,
            Doing::Phone => Pose::Phone,
            Doing::Work => Pose::Work,
        };
        g.order = Order { face: Some(stop.yaw), pose, ..Order::default() };
        if g.waited >= stop.seconds {
            (g.stop, g.waited) = (g.stop + 1, 0.0);
        }
    }

    fn warn(&mut self, i: usize, since: f64, said: usize, s: &Scene, news: &mut Vec<News>) {
        let group = s.layout.group;
        let at = self.guards[i].at;
        let Some(prey) = s.prey.filter(|p| s.layout.holds(p.at, 1.0)) else {
            // The stranger went. Good.
            self.guards[i].notice = 0.0;
            return self.guards[i].set(Mind::Routine);
        };
        if !self.guards[i].sees && s.now - self.last_seen > 1.5 {
            return self.guards[i].set(Mind::Look { at: self.last_known.unwrap_or(at), since: s.now, there: None, fast: true });
        }
        let lines = group.lines.warn;
        let each = f64::from(group.patience) / lines.len().max(1) as f64;
        if said < lines.len() && s.now - since >= each * said as f64 {
            self.guards[i].mind = Mind::Warn { since, said: said + 1 };
            news.push(News::Say(i, lines[said]));
            self.said_at = s.now;
        }
        let near = prey.at.distance(s.layout.heart) < 2.5;
        if s.hostile || near || s.now - since > f64::from(group.patience) {
            self.guards[i].set(Mind::Fight);
            self.shout_at.get_or_insert(s.now + SHOUT);
            self.say(i, group.lines.seen, s.now, news);
            return;
        }
        self.guards[i].order = Order { face: Some(yaw_to(at, prey.at)), pose: Pose::Talk, ..Order::default() };
    }

    fn fight(&mut self, i: usize, s: &Scene) {
        let Some(goal) = self.last_known else { return };
        let g = &self.guards[i];
        let (at, gun, sees) = (g.at, g.gun, g.sees);
        let face = Some(yaw_to(at, goal));
        let far = flat(goal - at).length();
        let Some(prey) = s.prey.filter(|_| sees) else {
            if s.layout.holds(goal, LEASH) {
                self.go(i, s, goal, RUN);
            }
            if self.guards[i].order.speed == 0.0 {
                self.guards[i].order.face = face;
            }
            return;
        };
        let aim = prey.at + Vec3::Y * if prey.crouched { 0.7 } else { 1.1 };
        let may_follow = s.layout.holds(prey.at, LEASH);
        if gun {
            let (mut way, mut speed) = (Vec2::ZERO, 0.0);
            let friend = self.guards.iter().enumerate().find(|(j, o)| *j != i && o.up() && in_line(at, prey.at, o.at)).map(|f| f.1.at);
            if let Some(friend) = friend {
                // One of his own is before the barrel: he steps out from behind him first.
                let across = flat(prey.at - at).normalize_or_zero().perp();
                let side = if flat(friend - at).dot(across) > 0.0 { -1.0 } else { 1.0 };
                self.guards[i].order = Order { way: across * side, speed: 1.6, face, pose: Pose::Aim, attack: None };
                return;
            }
            if far > 13.0 && may_follow {
                self.go(i, s, prey.at, HURRY);
                (way, speed) = (self.guards[i].order.way, self.guards[i].order.speed);
            } else if far < 3.5 {
                (way, speed) = (flat(at - prey.at).normalize_or_zero(), 1.6);
            } else {
                // From side to side, each in his own time.
                let beat = (s.now as f32 * 0.7 + i as f32 * 2.1).sin();
                if beat.abs() > 0.6 {
                    (way, speed) = (flat(prey.at - at).normalize_or_zero().perp() * beat.signum(), 1.3);
                }
            }
            self.guards[i].order = Order { way, speed, face, pose: Pose::Aim, attack: Some(aim) };
        } else {
            if far > 1.2 && may_follow {
                self.go(i, s, prey.at, RUN);
            }
            let o = &mut self.guards[i].order;
            if far < 2.4 {
                (o.attack, o.face) = (Some(aim), face);
            }
            if far <= 1.2 {
                (o.way, o.speed) = (Vec2::ZERO, 0.0);
            }
        }
    }

    /// A place for the one at `me` to look at, near where the prey was last. Each searches his own floor.
    fn somewhere(&mut self, me: Vec3, s: &Scene) -> Option<Vec3> {
        let floor = s.layout.floor(me.y);
        let here = |p: &Vec3| s.layout.floor(p.y) == floor;
        let around = self.last_known.filter(here).unwrap_or(if s.layout.floors.len() > 1 { me } else { s.layout.at });
        if s.nav.nodes.is_empty() {
            return None;
        }
        (0..40).map(|_| s.nav.nodes[self.dice.roll() as usize % s.nav.nodes.len()].at).find(|p| {
            let far = flat(*p - around).length();
            s.layout.holds(*p, -0.6) && !s.nav.on_pad(*p) && far > 2.0 && far < 17.0 && (p.y - floor).abs() < 0.4
        })
    }
}
