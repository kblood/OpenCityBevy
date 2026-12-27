//! Tennis against one of the city's players: to five points, serving in turns.
//!
//! Everything is in the player's own frame of the court: `x` to the left, `z` ahead, the net at 0. The player is before it, the rival
//! behind. Both bodies are moved by others; the rules only say where the rival should run.

use crate::{Chance, Charge, Keys};
use glam::{Vec2, Vec3, vec2, vec3};

/// Whoever has so many points has won.
pub const POINTS: u32 = 5;
/// Half of the court: to the side, to the back, and to the line before which a service must come down.
pub const WIDE: f32 = 4.12;
pub const DEEP: f32 = 11.89;
pub const SHORT: f32 = 6.4;
/// The top of the net, and how far it goes to the side.
pub const NET: f32 = 1.08;
const NET_WIDE: f32 = 6.3;
/// Where one stands to serve and to wait.
pub const BASE: f32 = 12.1;
/// The ball a little larger than life, as it is drawn.
pub const BALL: f32 = 0.05;
const FALL: f32 = 9.81;
/// The ball is so far to the right of whoever strikes it, and ahead of them.
pub const RACKET: Vec2 = vec2(0.95, 0.4);
/// How far to the side the player reaches, and how high.
const REACH: f32 = 1.75;
const HIGH: f32 = 2.7;
/// A swing: how long it can meet the ball, and when it does so best.
pub const SWING: f32 = 0.42;
pub const BEST: f32 = 0.2;
/// So late one may still press.
const LATE: f32 = 0.1;
/// From the back of the rival's swing to its middle.
pub const BACK: f32 = 0.42;
/// The service: the time to full power, where the ball is struck, and what is neither too short nor too long.
const RISE: f32 = 0.95;
const TOSS: f32 = 2.35;
const RIGHT: std::ops::Range<f32> = 0.5..0.8;
/// The pause after a point.
const PAUSE: f32 = 2.4;
const STEP: f32 = 1.0 / 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Me,
    Rival,
}
use Side::*;
impl Side {
    pub fn other(self) -> Side {
        if self == Me { Rival } else { Me }
    }
    /// The sign of `z` on this side.
    fn sign(self) -> f32 {
        if self == Me { -1.0 } else { 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Before a service, for so many seconds.
    Serve(f32),
    Rally,
    /// After a point.
    Pause(f32),
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Hit(Side, Vec3),
    Bounce(Vec3),
    Net(Vec3),
    /// The first service was no good.
    Fault,
    Point(Side, &'static str),
    /// Whether the player has won.
    Over(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ball {
    pub at: Vec3,
    pub velocity: Vec3,
}
impl Ball {
    fn step(&mut self, dt: f32) -> bool {
        self.at += self.velocity * dt - Vec3::Y * (FALL * dt * dt / 2.0);
        self.velocity.y -= FALL * dt;
        let down = self.at.y < BALL && self.velocity.y < 0.0;
        if down {
            self.at.y = BALL;
            self.velocity = vec3(self.velocity.x * 0.62, -self.velocity.y * 0.76, self.velocity.z * 0.62);
        }
        down
    }
    fn flat(&self) -> Vec2 {
        vec2(self.at.x, self.at.z)
    }
}

/// Where somebody who plays from the baseline meets a ball: after it has come up, on its way down at the height of the hips.
fn meets(mut ball: Ball, side: Side) -> Option<(Vec3, f32)> {
    let mut up = false;
    for i in 1..500 {
        if ball.step(STEP) {
            if up {
                return None;
            }
            up = true;
        }
        let deep = ball.at.z * side.sign();
        if up && deep > 0.0 && (ball.velocity.y < 0.0 && ball.at.y < 1.1 || deep > DEEP + 2.6) {
            return Some((ball.at, i as f32 * STEP));
        }
    }
    None
}
/// And where they stand for it.
fn behind(ball: Vec2, side: Side) -> Vec2 {
    ball + vec2(-RACKET.x, RACKET.y) * side.sign()
}

/// From a stroke to where the ball comes down. It takes at least so long that it clears the net by `clear`.
fn lofted(from: Vec3, to: Vec2, long: f32, clear: f32) -> Ball {
    let way = to - vec2(from.x, from.z);
    let f = (-from.z / way.y).clamp(0.05, 0.95);
    let over = NET + BALL + clear - (from.y + (BALL - from.y) * f);
    let least = (over.max(0.0) / (FALL / 2.0 * f * (1.0 - f))).sqrt();
    // One that goes into the net is struck flat.
    let t = if clear < 0.0 { least.max(0.35) } else { least.max(long) };
    let up = (BALL - from.y) / t + FALL / 2.0 * t;
    Ball { at: from, velocity: vec3(way.x / t, up, way.y / t) }
}

#[derive(Clone, Debug)]
pub struct Tennis {
    pub stage: Stage,
    pub ball: Ball,
    /// The player's points and the rival's.
    pub points: [u32; 2],
    pub server: Side,
    second: bool,
    /// Who struck the ball last, whether it was the service, and how often it has met the ground since.
    by: Side,
    service: bool,
    bounces: u32,
    /// The point is given; the ball only rolls on.
    dead: bool,
    pub charge: Charge,
    /// How long ago the player began to swing, and how long ago the ball went past them.
    pub swing: Option<f32>,
    passed: Option<f32>,
    /// To the left of the player when they last met the ball.
    left: bool,
    /// How good the rival is, from 0 to 1.
    level: f32,
    /// Where the rival should be, how fast they run there, and where they meet the ball and in how many seconds.
    pub goal: Vec2,
    pub pace: f32,
    meet: Option<(Vec3, f32)>,
    /// They have not seen yet where the ball goes.
    dazed: f32,
    /// How much of their speed they need to get there, from 0.
    haste: f32,
    /// Since the rival's last stroke.
    since: f32,
    /// How often the ball has crossed the net in this point.
    pub strokes: u32,
}

impl Tennis {
    pub fn new(level: f32) -> Tennis {
        Tennis {
            stage: Stage::Serve(0.0),
            ball: Ball::default(),
            points: [0; 2],
            server: Me,
            second: false,
            by: Me,
            service: false,
            bounces: 0,
            dead: false,
            charge: Charge::default(),
            swing: None,
            passed: None,
            left: false,
            level: level.clamp(0.0, 1.0),
            goal: vec2(0.0, BASE),
            pace: 3.0,
            meet: None,
            dazed: 0.0,
            haste: 0.0,
            since: 9.0,
            strokes: 0,
        }
    }

    /// Where the player has to be for this service, while they cannot choose.
    pub fn place(&self) -> Option<Vec2> {
        (matches!(self.stage, Stage::Serve(_)) && self.server == Me).then_some(vec2(0.4, -BASE))
    }
    /// The ball is in somebody's hand.
    pub fn held(&self) -> Option<Side> {
        matches!(self.stage, Stage::Serve(_)).then_some(self.server)
    }
    /// Where the player should stand for the ball that comes.
    pub fn mark(&self) -> Option<Vec2> {
        if self.dead || self.stage != Stage::Rally || self.by == Me {
            return None;
        }
        // With the ground already behind it, only what is left of its way counts.
        let ball = match self.bounces {
            0 => meets(self.ball, Me).map(|m| m.0),
            _ => {
                let mut ball = self.ball;
                (0..200).find_map(|_| (ball.step(STEP) || ball.velocity.y < 0.0 && ball.at.y < 1.1).then_some(ball.at))
            }
        }?;
        Some(behind(vec2(ball.x, ball.z), Me))
    }
    /// The rival's arm: -1 far back, 0 at the ball, 1 past it.
    pub fn arm(&self) -> Option<f32> {
        let to = match (self.stage, self.meet) {
            (Stage::Serve(t), _) if self.server == Rival => SERVES - t,
            (_, Some((_, left))) => left,
            _ => f32::MAX,
        };
        if to < BACK { Some(-(to / BACK).clamp(0.0, 1.0)) } else { (self.since < BACK).then(|| self.since / BACK) }
    }
    /// The player's service is on its way.
    pub fn is_service(&self) -> bool {
        self.service && self.by == Me
    }
    /// The player meets the ball, or has met it, on their left.
    pub fn is_left(&self, me: Vec2) -> bool {
        if self.by == Me { self.left } else { self.mark().is_some_and(|m| m.x - RACKET.x > me.x + 0.15) }
    }
    pub fn is_right(&self) -> bool {
        RIGHT.contains(&self.charge.power())
    }

    /// `me` and `rival` are where the two stand, and `x` is to the left of the player's way of looking.
    pub fn step(&mut self, keys: &Keys, me: Vec2, rival: Vec2, dt: f32, chance: &mut Chance, news: &mut Vec<News>) {
        self.since += dt;
        if let Some(age) = &mut self.swing {
            *age += dt;
            if *age > SWING + 0.2 {
                self.swing = None;
            }
        }
        match &mut self.stage {
            Stage::Over => {}
            Stage::Pause(left) => {
                *left -= dt;
                if *left < 0.0 {
                    self.next(news);
                } else {
                    self.fly(me, rival, dt, chance, news);
                }
            }
            Stage::Serve(t) => {
                let set = |at: Vec2, home: Vec2| at.distance(home) < 0.5;
                self.goal = vec2(if self.server == Rival { -0.4 } else { 0.0 }, BASE);
                self.pace = 3.0;
                let there = set(rival, self.goal);
                if self.server == Me {
                    if there
                        && set(me, vec2(0.4, -BASE))
                        && let Some(power) = self.charge.step(keys, RISE, dt)
                    {
                        self.serve(Me, me, power, keys.aim, chance, news);
                    }
                    return;
                }
                *t = if there { *t + dt } else { 0.0 };
                if *t >= SERVES {
                    let power = if chance.unit() < 0.1 { chance.between(0.86, 0.95) } else { chance.between(0.45, 0.6 + 0.2 * self.level) };
                    let aim = chance.between(-0.17, 0.17);
                    self.serve(Rival, rival, power, aim, chance, news);
                }
            }
            Stage::Rally => {
                if keys.main_now && self.swing.is_none_or(|a| a > SWING) {
                    self.swing = Some(0.0);
                }
                self.fly(me, rival, dt, chance, news);
                self.runs(rival, dt);
                let rel = self.ball.at.z - me.y - RACKET.y;
                self.passed = match self.passed {
                    _ if self.by == Me || self.dead => None,
                    Some(t) => Some(t + dt),
                    None => (rel <= 0.0).then_some(0.0),
                };
                if let (Some(age), Some(past)) = (self.swing, self.passed)
                    && past <= LATE
                    && age <= SWING + past
                {
                    let aside = self.ball.at.x - me.x;
                    if aside.abs() <= REACH && self.ball.at.y < HIGH {
                        let off = if past > 0.0 && age <= dt { 0.75 } else { ((age - BEST) / (SWING - BEST)).powi(2) };
                        // Too close to the body, or at the end of the arm.
                        let far = ((aside.abs() - 0.9).abs() - 0.45).max(0.0) * 0.6;
                        self.left = aside > 0.15;
                        self.swing = Some(BEST);
                        self.strike(Me, (off * 0.8 + far).min(1.0), keys.aim, keys.steady, chance, news);
                    }
                }
            }
        }
    }

    fn serve(&mut self, by: Side, at: Vec2, power: f32, aim: f32, chance: &mut Chance, news: &mut Vec<News>) {
        let s = by.sign();
        let from = vec3(at.x + 0.3 * s, TOSS, at.y - 0.3 * s);
        // Just before the line when it is right, and behind it when it is too much.
        let deep = 1.8 + 5.75 * power + chance.between(-0.15, 0.15);
        let long = 1.35 - 0.5 * power;
        let aside = from.x + aim.clamp(-0.4, 0.4).tan() * (from.z.abs() + deep) + chance.between(-0.25, 0.25);
        self.ball = lofted(from, vec2(aside, -deep * s), long, 0.12);
        (self.stage, self.service, self.bounces, self.dead, self.strokes) = (Stage::Rally, true, 0, false, 0);
        (self.swing, self.left) = if by == Me { (Some(BEST), false) } else { (None, self.left) };
        self.struck(by, chance, news);
    }

    /// Who has struck, and what the other makes of it.
    fn struck(&mut self, by: Side, chance: &mut Chance, news: &mut Vec<News>) {
        (self.by, self.passed) = (by, None);
        self.strokes += 1;
        news.push(News::Hit(by, self.ball.at));
        if by == Rival {
            (self.since, self.meet) = (0.0, None);
            // Back to the middle, but not in a hurry.
            (self.goal, self.pace) = (vec2(0.0, BASE - 0.3), 3.0);
        } else {
            (self.meet, self.haste) = (meets(self.ball, Rival), 0.0);
            self.dazed = chance.between(0.2, 0.45) - 0.15 * self.level;
        }
    }

    /// `error` from 0 to 1 is how badly it was met; `aim` is the way it shall go, 0 straight over the net.
    fn strike(&mut self, by: Side, error: f32, aim: f32, soft: bool, chance: &mut Chance, news: &mut Vec<News>) {
        let s = by.sign();
        let from = self.ball.at;
        let spread = |c: &mut Chance, base: f32, more: f32| c.between(-1.0, 1.0) * (base + more * error);
        let deep = if soft { 4.4 + spread(chance, 0.5, 1.6) } else { 8.9 + spread(chance, 0.7, 3.4) };
        // Whoever aims a little beside the court is helped: they mean the line.
        let meant = from.x + aim.clamp(-0.75, 0.75).tan() * (from.z.abs() + deep);
        let meant = if meant.abs() < WIDE + 2.0 { meant.clamp(0.6 - WIDE, WIDE - 0.6) } else { meant };
        let aside = meant + spread(chance, 0.25, 1.7);
        let clear = 0.4 - 0.85 * error * chance.unit() * if soft { 1.3 } else { 1.0 };
        let long = if soft { 1.3 } else { 1.3 - 0.18 * (1.0 - error) };
        self.ball = lofted(from, vec2(aside, -deep * s), long, clear);
        (self.service, self.bounces) = (false, 0);
        self.struck(by, chance, news);
    }

    /// The rival runs for the ball and strikes it.
    fn runs(&mut self, rival: Vec2, dt: f32) {
        self.dazed -= dt;
        if let Some((at, left)) = self.meet
            && self.dazed <= 0.0
            && !self.dead
        {
            (self.goal, self.pace) = (behind(vec2(at.x, at.z), Rival), 3.7 + 0.9 * self.level);
            if self.haste == 0.0 {
                self.haste = self.goal.distance(rival) / (self.pace * left.max(0.1)) + 0.01;
            }
        } else if self.meet.is_some() {
            self.goal = rival;
        }
    }

    fn fly(&mut self, me: Vec2, rival: Vec2, dt: f32, chance: &mut Chance, news: &mut Vec<News>) {
        let mut left = dt;
        while left > 0.0 {
            let dt = left.min(STEP);
            left -= dt;
            let was = self.ball.at;
            let down = self.ball.step(dt);
            let at = self.ball.at;
            if was.z * at.z <= 0.0 && was.z != 0.0 && at.y < NET && at.x.abs() < NET_WIDE {
                self.ball.at.z = 0.12 * was.z.signum();
                self.ball.velocity *= vec3(0.1, 0.3, -0.06);
                news.push(News::Net(at));
                self.lost(self.by, "In the net", news);
                self.meet = None;
            }
            if down {
                if self.ball.velocity.y > 1.2 {
                    news.push(News::Bounce(at));
                }
                self.bounces += 1;
                let theirs = at.z * self.by.sign() < 0.0;
                let deep = if self.service { SHORT } else { DEEP };
                let inside = theirs && at.x.abs() < WIDE + 0.1 && at.z.abs() < deep + 0.1;
                match self.bounces {
                    _ if self.dead => {}
                    1 if inside => {}
                    1 => self.lost(self.by, "Out", news),
                    _ => self.lost(self.by.other(), if self.service { "An ace" } else { "Out of reach" }, news),
                }
            }
            if let Some((_, to)) = &mut self.meet {
                *to -= dt;
                if *to <= 0.0 && !self.dead {
                    self.meet = None;
                    let stands = behind(self.ball.flat(), Rival);
                    let off = stands.distance(rival);
                    if off < 1.0 {
                        // From far away it is hard, and so it is for somebody who seldom plays.
                        let ease = 0.7 - 0.4 * self.level;
                        let error =
                            (chance.unit() * ease + 0.5 * self.haste.min(1.0).powi(2) + off * 0.3 + 0.02 * self.strokes as f32).min(1.0);
                        // Mostly to where the player is not.
                        let away = if me.x > 0.0 { -1.0 } else { 1.0 };
                        let to = if chance.unit() < 0.4 + 0.4 * self.level {
                            away * chance.between(0.8, 2.4 + 0.8 * self.level)
                        } else {
                            chance.between(-2.2, 2.2)
                        };
                        let from = self.ball.at;
                        let aim = ((to - from.x) / (from.z.abs() + 8.9)).atan();
                        self.strike(Rival, error, aim, false, chance, news);
                    }
                }
            }
        }
    }

    fn lost(&mut self, by: Side, why: &'static str, news: &mut Vec<News>) {
        if std::mem::replace(&mut self.dead, true) {
            return;
        }
        self.stage = Stage::Pause(PAUSE);
        if self.service && by == self.server && !self.second {
            self.second = true;
            news.push(News::Fault);
            return;
        }
        let why = if self.service && by == self.server { "Two faults" } else { why };
        self.second = false;
        self.server = self.server.other();
        self.points[if by == Me { 1 } else { 0 }] += 1;
        news.push(News::Point(by.other(), why));
    }

    fn next(&mut self, news: &mut Vec<News>) {
        (self.swing, self.passed, self.meet) = (None, None, None);
        self.charge = Charge::default();
        if self.points.iter().any(|p| *p >= POINTS) {
            self.stage = Stage::Over;
            news.push(News::Over(self.points[0] >= POINTS));
        } else {
            self.stage = Stage::Serve(0.0);
        }
    }
}
/// Seconds the rival takes for a service.
const SERVES: f32 = 1.8;

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A whole game of a player who aims at `aim`, to the left, and presses `off` seconds beside the best moment.
    fn game(seed: u64, level: f32, off: f32, aim: impl Fn(Vec2, &mut Chance) -> f32) -> (Tennis, Vec<News>, f32) {
        let (mut t, mut chance, mut own) = (Tennis::new(level), Chance(seed), Chance(seed ^ 77));
        let (mut me, mut rival) = (vec2(0.4, -BASE), vec2(0.0, BASE));
        let (mut news, mut time, mut way) = (Vec::new(), 0.0, 0.0);
        while t.stage != Stage::Over && time < 900.0 {
            let mut keys = Keys::default();
            match t.stage {
                Stage::Serve(_) if t.server == Me => {
                    keys.main = t.charge.power() < 0.68;
                    keys.main_now = !t.charge.on();
                }
                Stage::Rally => {
                    // They press when the ball is so far off that the swing meets it.
                    let mut ball = t.ball;
                    let to = (0..300).find(|_| {
                        ball.step(STEP);
                        ball.at.z < me.y + RACKET.y
                    });
                    let to = to.map_or(9.0, |n| n as f32 * STEP);
                    keys.main_now = t.by == Rival && t.swing.is_none() && to < BEST + off;
                    if keys.main_now {
                        way = ((aim(rival, &mut own) - t.ball.at.x) / 21.0).atan();
                    }
                }
                _ => {}
            }
            keys.aim = way;
            let goal = t.place().or(t.mark()).unwrap_or(vec2(0.0, -BASE));
            let walk = |at: &mut Vec2, to: Vec2, pace: f32| *at += (to - *at).clamp_length_max(pace * DT);
            walk(&mut me, goal, 4.2);
            let (to, pace) = (t.goal, t.pace);
            walk(&mut rival, to, pace);
            t.step(&keys, me, rival, DT, &mut chance, &mut news);
            time += DT;
        }
        (t, news, time)
    }

    #[test]
    fn a_ball_clears_the_net_and_comes_down_where_it_should() {
        for (from, to) in
            [(vec3(2.0, 1.0, -12.0), vec2(-3.0, 9.0)), (vec3(0.0, 0.4, -4.0), vec2(1.0, 4.0)), (vec3(0.0, 2.3, 12.0), vec2(0.0, -6.0))]
        {
            let mut ball = lofted(from, to, 0.9, 0.3);
            let mut over = 0.0;
            loop {
                let was = ball.at.z;
                let down = ball.step(STEP);
                if was * ball.at.z <= 0.0 {
                    over = ball.at.y;
                }
                if down {
                    break;
                }
            }
            assert!(ball.flat().distance(to) < 0.4, "{} for {to}", ball.at);
            assert!(over > NET + 0.2, "{over}");
        }
    }

    #[test]
    fn a_game_goes_to_five_and_is_won_by_timing_and_place() {
        let corners = |rival: Vec2, _: &mut Chance| if rival.x > 0.0 { -3.0 } else { 3.0 };
        let middle = |_: Vec2, _: &mut Chance| 0.0;
        let play = |level: f32, off: f32, clever: bool| {
            let (mut won, mut strokes, mut long) = (0, 0, 0.0);
            for seed in 0..40 {
                let (t, news, time) = if clever { game(seed, level, off, corners) } else { game(seed, level, off, middle) };
                assert!(t.points.contains(&POINTS) && t.points != [POINTS; 2], "{:?} after {time}", t.points);
                won += (t.points[0] == POINTS) as u32;
                strokes += news.iter().filter(|n| matches!(n, News::Hit(..))).count();
                long += time;
            }
            println!("level {level} off {off} clever {clever}: won {won}/40, {} strokes and {:.0} s a game", strokes / 40, long / 40.0);
            won
        };
        let (good, clumsy) = (play(0.0, 0.08, true), play(0.0, 0.17, false));
        let (hard, best) = (play(0.8, 0.08, true), play(0.8, 0.0, true));
        assert!(good >= 28 && clumsy < good && hard < good && best > hard + 10, "{good} {clumsy} {hard} {best}");
    }

    #[test]
    fn who_does_nothing_loses_and_two_faults_are_a_point() {
        let (mut t, mut chance, mut news) = (Tennis::new(0.5), Chance(3), Vec::new());
        let me = vec2(0.4, -BASE);
        let step = |t: &mut Tennis, keys: Keys, chance: &mut Chance, news: &mut Vec<News>| {
            let at = t.goal;
            t.step(&keys, me, at, DT, chance, news);
        };
        // Full power, twice.
        for _ in 0..2 {
            while !matches!(t.stage, Stage::Rally) {
                let keys = Keys { main: t.charge.power() < 0.97, main_now: !t.charge.on(), ..Default::default() };
                step(&mut t, keys, &mut chance, &mut news);
            }
            while matches!(t.stage, Stage::Rally | Stage::Pause(_)) {
                step(&mut t, Keys::default(), &mut chance, &mut news);
            }
        }
        assert!(news.contains(&News::Fault) && news.contains(&News::Point(Rival, "Two faults")), "{news:?}");
        assert_eq!((t.points, t.server), ([0, 1], Rival));
        // Nobody answers the rival's service.
        for _ in 0..60 * 15 {
            step(&mut t, Keys::default(), &mut chance, &mut news);
        }
        assert!(t.points[1] >= 2 || t.points[0] > 0, "{:?}", t.points);
        assert!(t.server == Me, "then it is the player's turn");
        assert!(t.place().is_some() && t.held() == Some(Me));
    }
}
