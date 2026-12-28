//! Eight-ball against the regular of the pool hall: who strikes walks round the table, bends over the cue and plays; the other one
//! waits beside it.

use super::{
    games::{Now, at, before, grip, stretch},
    *,
};
use crate::{
    Charge,
    places::{KEEPERS, POOL, RIVAL},
    pool::{BALL, BALLS, HALF, HIGH, News, Pool, Side, round, stand},
    wants::{Camera, Grip},
    yaw_of,
};
use glam::{Vec4, Vec4Swizzles, vec2, vec3};

/// How far down the camera looks, from before the head of whoever strikes, and how much that can be changed.
const DOWN: f32 = -0.75;
const LEVEL: f32 = -0.6;
const STEEP: f32 = -1.15;
/// The cue is so far to the right of whoever strikes, and so much longer than what is before their hand.
const ASIDE: f32 = 0.24;
const BUTT: f32 = 0.32;
/// Seconds from no power to all of it, for the rival's aiming, and after which nobody waits for a way that is barred.
const RISE: f32 = 1.2;
const AIMS: f32 = 1.6;
const PATIENCE: f32 = 9.0;
/// The player waits here while the other one plays, from the middle of the table.
const WAITS: Vec2 = Vec2::new(0.7, 2.05);
/// After how many wins the rival is as good as they get.
const MASTER: f32 = 8.0;

/// Where the rival goes next, and which way they look.
pub(super) type Goal = (Vec2, f32);

/// A game at the table.
pub(crate) struct Table {
    pub game: Pool,
    skill: f32,
    turned: [Quat; BALLS],
    charge: Charge,
    /// The rival's next stroke: the way, the power, and since when they aim.
    plan: Option<(Vec2, f32, f32)>,
    /// The last stroke: whose, from where, along what, and how long ago.
    stroke: (Side, Vec2, Vec2, f32),
    /// Seconds that whoever strikes has been on the way.
    late: f32,
    /// Over which place the camera is, how far behind it, and how high.
    seen: Option<Vec4>,
}
impl Table {
    pub(super) fn new(chance: &mut Chance, skill: f32) -> Table {
        Table {
            game: Pool::new(chance, Side::Me),
            skill,
            turned: [Quat::IDENTITY; BALLS],
            charge: Charge::default(),
            plan: None,
            stroke: (Side::Me, Vec2::ZERO, Vec2::X, 9.0),
            late: 0.0,
            seen: None,
        }
    }
}
/// Along the table, towards the others.
pub(super) const VIEW: (f32, f32, f32) = (FRAC_PI_2, DOWN, 1.4);

impl Leisure {
    pub(super) fn skill(&self) -> f32 {
        self.against(0, 0.1 + 0.85 * (self.book.best("pool").unwrap_or(0) as f32 / MASTER).min(1.0))
    }
    /// Over the cloth at a place of the table.
    fn cloth(&self, p: Vec2, high: f32) -> Vec3 {
        over(POOL + p, self.floors.pool + HIGH + high)
    }
    /// The balls wait for a game.
    pub(super) fn racked(&mut self) {
        let game = Pool::new(&mut Chance(7), Side::Me);
        self.balls(&game, &[Quat::IDENTITY; BALLS]);
    }
    fn balls(&mut self, game: &Pool, turned: &[Quat; BALLS]) {
        for (b, p) in game.balls.iter().enumerate() {
            if let Some(p) = p {
                self.show(Prop::PoolBall(b as u8), at(self.cloth(*p, BALL)).with_rotation(turned[b]));
            }
        }
    }
}

/// How somebody holds the cue: at the ball, drawn back by so much, or upright while they wait or walk.
fn cue(body: &Body, shot: Option<(Vec3, Vec2, f32)>) -> (Grip, Transform) {
    let yaw = body.yaw;
    let Some((ball, aim, back)) = shot else {
        let (from, to) = (vec3(-0.14, 0.22, 0.33), vec3(0.0, 1.66, 0.38));
        return (grip(yaw, from, to, [0.86, 0.66], false), stretch(before(body.at, yaw, from), before(body.at, yaw, to)));
    };
    let tip = ball - over(aim, 0.0) * (BALL + 0.02 + back);
    let tip = Quat::from_rotation_y(-yaw) * (tip - body.at);
    let hand = vec3(tip.x, HIGH + 0.2, 0.04 - back);
    let way = (tip - hand).normalize_or(Vec3::Z);
    let bridge = hand + way * (hand.distance(tip) - 0.14).min(0.66 + back);
    let from = hand - way * BUTT;
    (Grip { at: [bridge, hand], yaw, fists: true, bent: true }, stretch(before(body.at, yaw, from), before(body.at, yaw, tip)))
}

/// Where whoever strikes goes next to stand behind the ball, a little to the left of the cue, and whether they are there.
fn behind(from: Vec2, ball: Vec2, aim: Vec2) -> (Vec2, bool) {
    let left = vec2(aim.y, -aim.x);
    let to = stand(ball + left * ASIDE, aim);
    let there = from.distance(to) < 0.16;
    (if there { to } else { round(from, to) }, there)
}
/// On the way they look where they go, and there to where they shall.
fn goal(from: Vec2, next: Vec2, there: bool, face: f32) -> Goal {
    (POOL + next, if there || from.distance(next) < 0.1 { face } else { yaw_of(next - from) })
}

pub(super) fn play(l: &mut Leisure, s: &mut Session, now: &Now, rival: &Body, show: &mut Playing, out: &mut Out) -> Option<(Goal, Grip)> {
    let Game::Pool(table) = &mut s.game else { return None };
    let dt = now.dt;
    let (me, other) = (flat(now.body.at) - POOL, flat(rival.at) - POOL);
    let aim = ahead(now.keys.aim);
    table.stroke.3 += dt;

    let old = table.game.balls;
    let had = table.game.mine;
    let mut news = Vec::new();
    table.game.step(dt, &mut news);
    for ((turned, was), is) in table.turned.iter_mut().zip(old).zip(table.game.balls) {
        if let (Some(was), Some(is)) = (was, is)
            && was != is
        {
            let way = is - was;
            // One that is put back does not roll there.
            let far = way.length().min(0.3);
            *turned = (Quat::from_axis_angle(vec3(way.y, 0.0, -way.x).normalize_or(Vec3::X), far / BALL) * *turned).normalize();
        }
    }

    // Of all that knock together in a frame only the loudest is heard.
    let mut knock: Option<(Vec2, f32, bool)> = None;
    for n in news {
        match n {
            News::Clack(p, hard) if knock.is_none_or(|k| hard > k.1) => knock = Some((p, hard, true)),
            News::Cushion(p, hard) if knock.is_none_or(|k| hard > k.1) => knock = Some((p, hard, false)),
            News::Clack(..) | News::Cushion(..) => {}
            News::Potted(b) => {
                let p = old[b].unwrap_or_default();
                out.play("cup", l.cloth(p, 0.0), 0.9, if b == 0 { 0.7 } else { 0.9 });
            }
            News::Next(side, why) => {
                let whose = match (had, table.game.mine) {
                    (None, Some(g)) => format!("Yours are the {} ones. ", g.name()),
                    _ => String::new(),
                };
                let why = if why.is_empty() { String::new() } else { format!("{why}. ") };
                let turn = match (side, table.stroke.0 == side) {
                    (Side::Me, false) => "Your turn.",
                    (Side::Me, true) => "You play on.",
                    (Side::Rival, false) => "They play.",
                    (Side::Rival, true) => "They play on.",
                };
                s.word.say(format!("{why}{whose}{turn}"));
                s.word.left = 3.0;
                table.late = 0.0;
                if side == Side::Me {
                    let ball = table.game.balls[0].unwrap_or_default();
                    let near = (1..BALLS).filter(|b| table.game.allowed(side, *b)).filter_map(|b| table.game.balls[b]);
                    let near = near.min_by(|a, b| a.distance(ball).total_cmp(&b.distance(ball)));
                    s.face = Some((yaw_of(near.unwrap_or_default() - ball), DOWN, 1.2));
                }
            }
            News::Over(winner, why) => {
                let end = if let Some(mate) = &l.mate {
                    out.friendly(mate, winner == Side::Me)
                } else if winner == Side::Me {
                    let wins = l.book.best("pool").unwrap_or(0) + 1;
                    l.book.note("pool", wins, false);
                    out.pay(2 * STAKE, "A win at pool");
                    out.tell("won", 0.6, 1.0);
                    format!("You win ${}.", 2 * STAKE)
                } else {
                    out.tell("lost", 0.6, 1.0);
                    format!("Your ${STAKE} are theirs.")
                };
                s.result = Some(format!("{why}. {end}"));
            }
        }
    }
    if let Some((p, hard, balls)) = knock.filter(|k| k.1 > 0.08) {
        let (name, pitch) = if balls { ("putt", 1.7) } else { ("step_wood", 0.9) };
        out.play(name, l.cloth(p, 0.0), (hard * 0.3).clamp(0.08, 1.0), pitch);
    }

    let still = !table.game.rolling && table.game.over.is_none();
    let (mine, theirs) = (still && table.game.turn == Side::Me, still && table.game.turn == Side::Rival);
    let ball = table.game.balls[0].unwrap_or_default();
    if still {
        table.late += dt;
    }

    // The player.
    let mut ready = false;
    let mut strikes = None;
    if mine {
        let (next, there) = behind(me, ball, aim);
        s.spot = Some(goal(me, next, there, now.keys.aim));
        ready = there || table.late > PATIENCE;
        if ready && let Some(power) = table.charge.step(&now.keys, RISE, dt) {
            strikes = Some((Side::Me, aim, power.max(0.03)));
        }
        if now.keys.steady && s.face.is_none() {
            show.turn.x *= 0.2;
        }
    } else {
        table.charge = Charge::default();
        s.spot = Some(if theirs || table.stroke.0 == Side::Rival {
            let next = round(me, WAITS);
            goal(me, next, me.distance(WAITS) < 0.2, yaw_of(-WAITS))
        } else {
            (flat(now.body.at), yaw_of(table.stroke.2))
        });
    }

    // And the rival.
    let home = KEEPERS[RIVAL].at - POOL;
    let mut aims = None;
    let goes = if theirs {
        let (way, power, since) = table.plan.get_or_insert_with(|| {
            let (way, power) = table.game.think(Side::Rival, table.skill, &mut l.chance);
            (way, power, 0.0)
        });
        let (next, there) = behind(other, ball, *way);
        if there || table.late > PATIENCE {
            *since += dt;
            // To and fro, and once far back.
            let back = 0.05 + 0.04 * (*since * 7.0).sin() + 0.12 * *power * (*since / AIMS).powi(4);
            aims = Some((*way, back));
            if *since > AIMS {
                strikes = Some((Side::Rival, *way, *power));
            }
        }
        goal(other, next, there, yaw_of(*way))
    } else if mine || table.stroke.0 == Side::Me {
        goal(other, round(other, home), other.distance(home) < 0.2, KEEPERS[RIVAL].yaw)
    } else {
        (flat(rival.at), yaw_of(table.stroke.2))
    };

    let power = table.charge.power();
    let high = |p: Vec2| over(POOL + p, l.floors.pool + HIGH + BALL);
    let through = |side: Side| {
        let (who, from, way, ago) = table.stroke;
        (who == side && ago < 0.5).then(|| (high(from), way, -0.12 * (ago / 0.08).min(1.0)))
    };
    let shot = through(Side::Me).or_else(|| ready.then(|| (high(ball), aim, 0.03 + 0.2 * power)));
    let (hands, stick) = cue(now.body, shot);
    let shot = through(Side::Rival).or_else(|| aims.map(|(way, back)| (high(ball), way, back)));
    let (their_hands, their_stick) = cue(rival, shot);
    show.hands = Some(hands);

    if let Some((who, way, power)) = strikes {
        table.game.strike(way, power);
        (table.stroke, table.plan, table.late) = ((who, ball, way, 0.0), None, 0.0);
        out.play("putt", high(ball), 0.3 + 0.7 * power, 1.3);
    }

    // The camera is over the head of whoever strikes, or shows the whole table.
    let pitch = now.view.forward.y.clamp(-1.0, 1.0).asin();
    if s.face.is_none() {
        show.turn.y = (pitch.clamp(STEEP, LEVEL) - pitch) * (6.0 * dt).min(1.0);
    }
    let looks = if mine { ball.extend(0.62).extend(1.05) } else { Vec2::ZERO.extend(2.1).extend(2.1) };
    let seen = table.seen.get_or_insert(looks);
    *seen = seen.lerp(looks, 1.0 - (-5.0 * dt).exp());
    // The eye goes round this place with the look, and what it looks at is a metre before it.
    let eye = high(seen.xy() - aim * seen.z) + Vec3::Y * seen.w;
    show.camera = Some(Camera { anchor: eye + now.view.forward.normalize_or(Vec3::Z), back: 1.0, fov: 52.0 });

    let game = &table.game;
    let tells = |side: Side| match game.group(side) {
        Some(_) if game.left(side) == 0 => "the black one".to_owned(),
        Some(g) => format!("{} {}", game.left(side), g.name()),
        None => "any".to_owned(),
    };
    show.title = format!("Pool · you: {} · they: {}", tells(Side::Me), tells(Side::Rival));
    show.text = match () {
        _ if s.word.left > 0.0 => s.word.text.clone(),
        _ if mine => "Look along the line. Hold {fire}, let go to strike. {left}, {right}: a little, with {aim} even less.".into(),
        _ if theirs => "They look at the balls.".into(),
        _ => String::new(),
    };
    if table.charge.on() {
        show.bar = Some(("POWER", power, true));
    }

    let mut lines = Vec::new();
    if mine {
        let thin = |t: Transform| t.with_scale(vec3(0.8, 0.8, t.scale.z));
        let (hit, ghost) = game.sight(aim);
        lines.push(thin(stretch(high(ball + aim * BALL * 1.3), high(ghost))));
        if let Some((b, way)) = hit {
            let from = game.balls[b].unwrap_or(ghost) + way * BALL * 1.3;
            let to = (from + way * 0.35).clamp(-HALF, HALF);
            // A line that is all but nothing would point anywhere.
            if from.distance(to) > 0.05 {
                lines.push(thin(stretch(high(from), high(to))));
            }
        }
    }
    let (game, turned) = (game.clone(), table.turned);
    l.balls(&game, &turned);
    l.show(Prop::Cue, stick);
    l.show(Prop::Cue, their_stick);
    lines.into_iter().for_each(|t| l.show(Prop::Guide, t));
    Some((goes, their_hands))
}
