//! Darts in the pool hall against its regular: one throws from the line, and the other one waits behind.

use super::{
    games::{Now, before, stretch},
    pool::Goal,
    *,
};
use crate::{
    darts::{Darts, FLIES, FROM, News, field, wants},
    places::{BOARD, OCHE, POOL},
    pool::{Side, round},
    turn_to,
    wants::{Camera, Grip},
    yaw_of,
};
use glam::vec3;

/// Who waits stands here.
const WAITS: Vec2 = Vec2::new(-0.75, 2.75);
/// The eye beside the head of whoever throws.
const EYE: Vec3 = vec3(0.1, 1.66, -0.42);
/// Seconds one can hold their breath.
const BREATH: f32 = 2.5;
/// How far the rival's aiming takes, in seconds.
const AIMS: f32 = 0.9;
const MASTER: f32 = 8.0;
/// Seconds after a turn starts in which the camera settles on the field asked for, unless the player moves the look first.
const SETTLE: f32 = 1.5;
/// Seconds after a throw in which the look is held where it was: the arm that throws moves the head for about this long.
const HOLDS: f32 = 1.0;

pub(crate) struct Match {
    pub game: Darts,
    skill: f32,
    /// Seconds the rival has stood at the line, that the aim is held steady, and that somebody has been on the way.
    since: f32,
    steady: f32,
    late: f32,
    /// Since the last throw of each.
    threw: [f32; 2],
    /// A click that is kept until the dart can go: the camera is still turning back, or the last dart is in the air.
    pending: bool,
    /// Whether the player has moved the look this turn, and for how long the camera still settles on the field asked for.
    moved: bool,
    settling: f32,
    /// The way the look pointed at the last throw, and for how long it is held there while the arm comes back.
    held: Option<Vec3>,
    holding: f32,
}
impl Match {
    pub(super) fn new(skill: f32) -> Match {
        Match {
            game: Darts::default(),
            skill,
            since: 0.0,
            steady: 0.0,
            late: 0.0,
            threw: [9.0; 2],
            pending: false,
            moved: false,
            settling: SETTLE,
            held: None,
            holding: 0.0,
        }
    }
}

fn spot(p: Vec2, floor: f32) -> Vec3 {
    // The board hangs on the west wall: right is north.
    BOARD + vec3(0.0, floor + p.y, -p.x)
}
fn eye(floor: f32) -> Vec3 {
    over(POOL + OCHE, floor) + EYE
}
/// Where to look to see a place of the board: the way, and how far up.
fn look(p: Vec2, floor: f32) -> (f32, f32, f32) {
    towards(eye(floor), spot(p, floor))
}
fn towards(from: Vec3, to: Vec3) -> (f32, f32, f32) {
    let way = (to - from).normalize();
    (yaw_of(flat(way)), way.y.asin(), 0.8)
}
/// Where a dart lands when the crosshair is on the board: the look from the eye the camera has, to the board's plane, as a place
/// of the board. None while the look does not go towards the board.
pub(super) fn aimed(eye: Vec3, forward: Vec3, floor: f32) -> Option<Vec2> {
    (forward.x < -0.3).then(|| {
        let p = eye + forward * ((BOARD.x - eye.x) / forward.x);
        Vec2::new(BOARD.z - p.z, p.y - BOARD.y - floor)
    })
}
/// From where one watches the other throw, and what is in the middle then.
fn aside(floor: f32) -> (Vec3, Vec3) {
    (over(POOL + Vec2::new(0.5, 1.2), floor + 1.75), over(POOL + Vec2::new(-2.7, 2.15), floor + 1.45))
}

impl Leisure {
    pub(super) fn darts_skill(&self) -> f32 {
        self.against(0, 0.1 + 0.85 * (self.book.best("darts").unwrap_or(0) as f32 / MASTER).min(1.0))
    }
    pub(super) fn first_look(&self) -> (f32, f32, f32) {
        look(field(20, 3), self.floors.pool)
    }
}

/// A dart by the ear, or the arm stretched out after it; the left hand hangs.
fn arm(body: &Body, ago: f32) -> Grip {
    let out = 1.0 - ((ago - 0.12) / 0.5).clamp(0.0, 1.0);
    let right = vec3(-0.2, 1.52, 0.2).lerp(vec3(-0.16, 1.42, 0.62), if ago < 0.12 { ago / 0.12 } else { out });
    Grip { at: [vec3(0.27, 0.86, 0.08), right], yaw: body.yaw, fists: true, bent: false }
}
/// Both hands down, as one waits.
fn rests(body: &Body) -> Grip {
    Grip { at: [vec3(0.27, 0.86, 0.06), vec3(-0.27, 0.86, 0.06)], yaw: body.yaw, fists: true, bent: false }
}

pub(super) fn play(l: &mut Leisure, s: &mut Session, now: &Now, rival: &Body, show: &mut Playing, out: &mut Out) -> Option<(Goal, Grip)> {
    let Game::Darts(m) = &mut s.game else { return None };
    let (dt, floor) = (now.dt, l.floors.pool);
    m.threw.iter_mut().for_each(|t| *t += dt);
    let mut news = Vec::new();
    m.game.step(dt, &mut news);
    for n in news {
        match n {
            News::Hit(p, n, times) => {
                bevy::log::info!(
                    "dart hit: board point {p:?} (metres from the middle) = {n} x{times}; left {} you, {} they",
                    m.game.left_of(Side::Me),
                    m.game.left_of(Side::Rival)
                );
                out.play("step_wood", spot(p, floor), 0.7, if n > 0 { 1.7 } else { 1.1 });
                s.word.say(match (n, times) {
                    (0, _) => "Beside it.".to_owned(),
                    (25, 2) => "Bull! Fifty.".to_owned(),
                    (1, 1) => "1 point.".to_owned(),
                    (n, 1) => format!("{n} points."),
                    (n, 2) => format!("Double {n}: {}.", 2 * n),
                    (n, _) => format!("Triple {n}: {}.", 3 * n),
                });
                if times == 3 || n == 25 {
                    out.tell("arcade_good", 0.4, 1.0);
                }
            }
            News::Short(side, got, left) => {
                // More than what is left: this dart counts nothing, nothing is taken back, and the turn goes on.
                bevy::log::info!("dart short: {got} is more than the {left} left ({side:?}); no points for that dart, the turn goes on");
                let said = if side == Side::Me {
                    format!("{got} is more than the {left} left: no points for that dart.")
                } else {
                    format!("They threw {got}, more than the {left} left: no points for that dart.")
                };
                s.word.say(said);
                out.tell("menu-denied", 0.5, 1.0);
            }
            News::Next(side, brought) => {
                s.word.say(if side == Side::Me {
                    format!("They got {brought}. Your turn.")
                } else {
                    format!("You got {brought}. They throw.")
                });
                (m.since, m.late) = (0.0, 0.0);
                (m.moved, m.settling) = (false, SETTLE);
                s.face = Some(if side == Side::Me {
                    let (n, times) = wants(m.game.left_of(side));
                    look(field(n, times), floor)
                } else {
                    let (from, to) = aside(floor);
                    towards(from, to)
                });
            }
            News::Over(winner) => {
                let end = if let Some(mate) = &l.mate {
                    format!("Down to nothing. {}", out.friendly(mate, winner == Side::Me))
                } else if winner == Side::Me {
                    let wins = l.book.best("darts").unwrap_or(0) + 1;
                    l.book.note("darts", wins, false);
                    out.pay(2 * FEE, "A win at darts");
                    out.tell("won", 0.6, 1.0);
                    format!("Down to nothing. You win ${}.", 2 * FEE)
                } else {
                    out.tell("lost", 0.6, 1.0);
                    format!("They are down to nothing. Your ${FEE} are theirs.")
                };
                s.result = Some(end);
            }
        }
    }

    let (me, other) = (flat(now.body.at) - POOL, flat(rival.at) - POOL);
    let west = -FRAC_PI_2;
    let mine = m.game.turn == Side::Me;
    let goal = |from: Vec2, to: Vec2, face: f32| {
        let next = round(from, to);
        let there = from.distance(to) < 0.16;
        ((POOL + next, if there { face } else { yaw_of(next - from) }), there)
    };
    let (own, i_stand) = goal(me, if mine { OCHE } else { WAITS }, west);
    let (goes, they_stand) = goal(other, if mine { WAITS + Vec2::X * 0.1 } else { OCHE }, west);
    s.spot = Some(own);
    m.late = if if mine { i_stand } else { they_stand } { 0.0 } else { m.late + dt };
    let stands = m.late == 0.0 || m.late > 8.0;

    // Nobody holds their breath for ever.
    m.steady = if now.keys.steady { m.steady + dt } else { (m.steady - 2.0 * dt).max(0.0) };
    let calm = if now.keys.steady { 0.25 + 0.5 * (m.steady - BREATH).max(0.0) } else { 1.0 };
    let sway = Vec2::new((s.time * 1.4).sin() + 0.5 * (s.time * 3.1).sin(), (s.time * 1.9 + 2.0).sin()) * 0.011 * calm.min(1.4);
    if !mine || s.result.is_some() {
        m.pending = false;
    }
    m.settling = (m.settling - dt).max(0.0);
    m.holding = (m.holding - dt).max(0.0);
    if now.look.length() > 0.0005 {
        m.moved = true;
        m.held = None;
    }
    if mine && s.result.is_none() {
        show.turn += sway - s.sway;
        s.sway = sway;
        show.turn.x += if now.keys.steady { now.keys.step.x * 0.3 * dt } else { 0.0 };
        // Until the player moves the look, and for a moment after the turn starts, the camera settles on the field that wants() asks
        // for: the game's own turn stops within about a degree, which is some 5 cm on the board.
        let settle = (m.settling > 0.0 && !m.moved && s.face.is_none() && m.game.stuck.is_empty()).then(|| {
            let (n, times) = wants(m.game.left_of(Side::Me).max(1));
            let (yaw, up, _) = look(field(n, times), floor);
            Vec2::new(turn_to(yaw_of(flat(now.view.forward)), yaw), up - now.view.forward.y.clamp(-1.0, 1.0).asin())
        });
        // After a throw the arm comes back and moves the head: the look is held where it was, as long as nobody moves it.
        let held = m.held.filter(|_| m.holding > 0.0 && s.face.is_none()).map(|way| {
            let up = |v: Vec3| v.normalize_or(Vec3::NEG_X).y.clamp(-1.0, 1.0).asin();
            Vec2::new(turn_to(yaw_of(flat(now.view.forward)), yaw_of(flat(way))), up(way) - up(now.view.forward))
        });
        if let Some(off) = settle.or(held) {
            show.turn += off * (6.0 * dt).min(1.0);
        }
        let settled = settle.is_none_or(|off| off.length() < 0.004);
        // A click is kept, and only the last one counts once: it goes when the camera stands on the board and the last dart has landed.
        let turning = s.face.is_some();
        if now.keys.main_now && (turning || !stands || !m.game.ready()) {
            // Kept for later: where the picture and the nominal eye look at the board now, while the camera is still on its way.
            let (drawn, way) = (now.view.eye, now.view.forward);
            bevy::log::info!(
                "dart click kept: turning {turning}, standing {stands}, dart in the air {}; picture eye {drawn:?} nominal eye {:?}; aim {:?}",
                !m.game.ready(),
                eye(floor),
                aimed(drawn, way, floor)
            );
        }
        m.pending |= now.keys.main_now;
        if m.pending && stands && m.game.ready() && !turning && settled {
            m.pending = false;
            // The dart goes where the crosshair is: from the eye the picture was drawn from (the camera's own place), along the way it
            // looks. The nominal eye, where the throw stood before the camera moved about, is logged beside it to show the difference.
            let (drawn, way) = (now.view.eye, now.view.forward);
            let nominal = eye(floor);
            let (at, was) = (aimed(drawn, way, floor), aimed(nominal, way, floor));
            bevy::log::info!(
                "dart throw: picture eye {drawn:?} look {way:?}; nominal eye {nominal:?}; aim {at:?} (nominal {was:?}, {mm:.1} mm apart); \
                 steady {steady} calm {calm:.2} sway {sway:?}; left {me} you, {they} they; darts this turn {thrown}",
                mm = match (at, was) {
                    (Some(a), Some(b)) => (a - b).length() * 1000.0,
                    _ => -1.0,
                },
                steady = now.keys.steady,
                me = m.game.left_of(Side::Me),
                they = m.game.left_of(Side::Rival),
                thrown = m.game.stuck.len()
            );
            match at {
                Some(at) => {
                    m.game.own(at, &mut l.chance);
                    (m.held, m.holding) = (Some(way), HOLDS);
                    m.threw[0] = 0.0;
                    out.play("stroke", drawn, 0.35, 1.6);
                }
                None => s.word.say("Turn to face the board first."),
            }
        }
    } else if !mine && stands && m.game.ready() {
        m.since += dt;
        if m.since > AIMS {
            m.game.rival(m.skill, &mut l.chance);
            (m.since, m.threw[1]) = (0.35, 0.0);
            out.play("stroke", rival.at + Vec3::Y * 1.5, 0.35, 1.6);
        }
    }

    let (left_me, left_they) = (m.game.left_of(Side::Me), m.game.left_of(Side::Rival));
    // Short, so that "E: leave" fits beside it on the title row, on the player's turn too.
    show.title = format!("Darts · you: {left_me} · they: {left_they}");
    let (n, times) = wants(left_me.max(1));
    let what = match (n, times) {
        (n, 1) => format!("single {n}"),
        (n, _) => format!("triple {n}"),
    };
    // Two lines at most: what to aim at and how to throw, and the turn so far with the darts left.
    let left_darts = 3usize.saturating_sub(m.game.stuck.len());
    let darts = if left_darts == 1 { "1 dart left".to_owned() } else { format!("{left_darts} darts left") };
    // The rules, once, at the start.
    let opening = left_me == FROM && left_they == FROM && m.game.stuck.is_empty();
    show.text = match () {
        _ if s.word.left > 0.6 => s.word.text.clone(),
        _ if !mine => format!("They throw. Left: you {left_me}, they {left_they}."),
        _ if opening => format!("{FROM} to nothing, 3 darts. Over what is left: nothing counts. Aim: {what}. {{fire}}: throw."),
        _ if m.game.stuck.is_empty() => format!("Aim: {what}. {{fire}}: throw. {darts}."),
        _ => format!("Aim: {what}. {{fire}}: throw. This turn: {}. {darts}.", m.game.brought),
    };
    show.hint = "{interact}: leave".into();
    show.cross = mine && s.result.is_none();
    // The whole board, and closer while one aims.
    let (from, fov) = match mine {
        true if now.keys.steady => (eye(floor), 17.0),
        true => (eye(floor), 26.0),
        false => (aside(floor).0, 42.0),
    };
    show.camera = Some(Camera { anchor: from + now.view.forward.normalize_or(Vec3::NEG_X), back: 1.0, fov });

    let hands = [(now.body, mine, m.threw[0]), (rival, !mine, m.threw[1])]
        .map(|(body, throws, ago)| if throws || ago < 0.6 { arm(body, ago) } else { rests(body) });
    show.hands = Some(hands[0]);
    let darts = m.game.stuck.clone();
    let ready = m.game.ready() && stands;
    let hand = |body: &Body, g: &Grip| before(body.at, body.yaw, g.at[1]);
    let from = if mine { hand(now.body, &hands[0]) } else { hand(rival, &hands[1]) };
    for (p, t) in darts {
        let to = spot(p, floor);
        let far = (t / FLIES).min(1.0);
        let rises = |k: f32| from.lerp(to, k) + Vec3::Y * 0.12 * (4.0 * k * (1.0 - k));
        // It sticks a little downwards.
        let way = if far < 1.0 { (rises(far + 0.01) - rises(far)).normalize_or(Vec3::NEG_X) } else { vec3(-1.0, -0.06, 0.0).normalize() };
        l.show(Prop::Dart, stretch(rises(far) - way, rises(far)).with_translation(rises(far)));
    }
    if ready {
        let way = vec3(-1.0, 0.1, 0.0).normalize();
        l.show(Prop::Dart, stretch(from - way, from).with_translation(from + way * 0.07));
    }
    Some((goes, hands[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::darts::points;

    #[test]
    fn the_crosshair_on_a_field_is_the_field_the_dart_takes() {
        let floor = 0.0;
        for (n, times) in [(20, 3), (20, 1), (5, 2), (11, 3), (25, 2), (1, 1)] {
            let at = field(n, times);
            let from = eye(floor);
            // The camera looks at the field; the dart goes where the look meets the board.
            let forward = (spot(at, floor) - from).normalize();
            let hit = aimed(from, forward, floor).expect("the look goes to the board");
            assert!((hit - at).length() < 1e-4, "{n} x{times}: aimed {at} but the dart went to {hit}");
            assert_eq!(points(hit), (n, times));
        }
        assert!(aimed(eye(floor), vec3(1.0, 0.0, 0.0), floor).is_none(), "a look away from the board throws nothing");
    }
}
