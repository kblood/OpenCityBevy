//! Mug on the table: the player at one end of it, the card player at the other.

use super::{
    games::{Now, before},
    pool::Goal,
    *,
};
use crate::{
    mugs::{HALF, MUG, Mugs, News, START},
    places::{MUGS, MUGS_END, TOP},
    pool::Side,
    wants::{Camera, Grip},
    yaw_of,
};
use glam::vec3;

/// Seconds the rival takes aim.
const AIMS: f32 = 1.2;
/// Seconds the hand stays out after a push.
const OUT: f32 = 0.5;
/// What the drink does for one's health, and how long one takes over it.
pub(super) const DRINK: f32 = 10.0;
const SIPS: f32 = 2.6;

pub(crate) struct Bench {
    pub mugs: Mugs,
    aims: f32,
    late: f32,
    /// Seconds since each has pushed.
    pushed: [f32; 2],
    /// Seconds since the player won their drink.
    drinks: Option<f32>,
    /// Whose turn the camera has turned to: it turns when the turn changes, and otherwise stays put.
    faced: Option<bool>,
}
impl Bench {
    pub(super) fn new(skill: f32) -> Bench {
        Bench { mugs: Mugs::new(skill), aims: 0.0, late: 0.0, pushed: [9.0; 2], drinks: None, faced: None }
    }
}

/// The eye from the middle of the table's top, and what it looks at: over one's own mug, and on this end when theirs comes.
fn eye(theirs: bool) -> (Vec3, Vec3) {
    if theirs { (vec3(0.0, 0.85, 1.4), vec3(0.0, 0.0, 0.72)) } else { (vec3(0.0, 0.66, 1.34), vec3(0.0, 0.0, 0.1)) }
}
pub(super) fn view(theirs: bool) -> (f32, f32, f32) {
    let (from, to) = eye(theirs);
    let way = (to - from).normalize();
    (yaw_of(flat(way)), way.y.asin(), 1.0)
}

/// The left hand on the edge of the table, the right one behind the mug, back with the power and out after the push.
fn hands(yaw: f32, power: f32, since: f32) -> Grip {
    let ahead = MUGS_END - START.y;
    let push = if since < OUT { 0.1 } else { -0.14 * power };
    let near = if since < 1.6 || power < 0.0 { vec3(-0.24, TOP + 0.03, 0.34) } else { vec3(-START.x, TOP + 0.06, ahead - 0.05) };
    let right = if since < OUT || power > 0.0 { vec3(-START.x, TOP + 0.06, ahead - 0.05 + push) } else { near };
    Grip { at: [vec3(0.24, TOP + 0.03, 0.34), right], yaw, fists: false, bent: true }
}

pub(super) fn play(l: &mut Leisure, s: &mut Session, now: &Now, rival: &Body, show: &mut Playing, out: &mut Out) -> Option<(Goal, Grip)> {
    let Game::Mugs(bench) = &mut s.game else { return None };
    let dt = now.dt;
    let top = over(MUGS, l.floors.tables + TOP);
    bench.pushed.iter_mut().for_each(|t| *t += dt);

    let place = MUGS - Vec2::Y * MUGS_END;
    let way = place - flat(rival.at);
    let there = way.length() < 0.16;
    let goal = (place, if there { 0.0 } else { yaw_of(way) });
    let i_stand = flat(now.body.at).distance(MUGS + Vec2::Y * MUGS_END) < 0.3;
    bench.late = if there && i_stand { 0.0 } else { bench.late + dt };
    let stands = bench.late == 0.0 || bench.late > 12.0;

    let mut news = Vec::new();
    let mine = bench.mugs.turn == Side::Me;
    let ready = stands && s.result.is_none() && bench.mugs.ready();
    if ready && mine {
        let mouse = now.stick - now.keys.step;
        let turn = (now.keys.step.x * 0.2 + mouse.x * 0.35) * dt;
        bench.mugs.aside = (bench.mugs.aside + turn).clamp(-crate::mugs::ASIDE, crate::mugs::ASIDE);
    } else if ready {
        bench.aims += dt;
        if bench.aims > AIMS {
            bench.aims = 0.0;
            let (speed, aside) = bench.mugs.think(&mut l.chance);
            bench.mugs.push(speed, aside, &mut news);
        }
    }
    let keys = if ready { now.keys } else { crate::Keys::default() };
    bench.mugs.step(&keys, dt, &mut l.chance, &mut news);

    let cm = |gap: f32| ((gap * 100.0).round() as u32).max(1);
    for n in news {
        match n {
            News::Pushed(side) => {
                bench.pushed[side as usize] = 0.0;
                out.play("stroke", top, 0.6, 0.8);
            }
            News::Clink => out.play("cup", top, 0.7, 1.2),
            News::Rests(Side::Me, gap) => s.word.say(format!("{} cm from the edge.", cm(gap))),
            News::Rests(Side::Rival, gap) => s.word.say(format!("Theirs: {} cm.", cm(gap))),
            News::Fell(side) => {
                s.word.say(if side == Side::Me { "Over the edge!" } else { "Theirs went over the edge!" });
                let m = bench.mugs.mugs[side as usize];
                out.play("glass_small", over(MUGS + m.at, l.floors.tables), 0.9, 0.9);
            }
            News::Point(Some(side)) => out.tell(if side == Side::Me { "arcade_good" } else { "arcade_bad" }, 0.4, 1.0),
            News::Point(None) => s.word.say("Nobody has the point."),
            News::Over(side) if let Some(mate) = &l.mate => {
                s.result = Some(out.friendly(mate, side == Side::Me));
                if side == Side::Me {
                    bench.drinks = Some(0.0);
                    l.drink += DRINK;
                }
            }
            News::Over(Side::Me) => {
                let wins = l.book.best("mugs").unwrap_or(0) + 1;
                l.book.note("mugs", wins, false);
                out.tell("won", 0.6, 1.0);
                bench.drinks = Some(0.0);
                l.drink += DRINK;
                s.result = Some("You win. The drink is on them.".into());
            }
            News::Over(Side::Rival) => {
                out.tell("lost", 0.6, 1.0);
                s.result = Some("They win this time.".into());
            }
        }
    }

    let [me, they] = bench.mugs.points;
    show.title = format!("Mug on the table · you: {me} · they: {they}");
    let mine = bench.mugs.turn == Side::Me;
    show.text = if s.word.left > 0.4 {
        s.word.text.clone()
    } else if mine {
        "Nearest to the far edge has the point. Hold {fire}, and let go to push.".into()
    } else {
        "Their mug.".into()
    };
    let power = bench.mugs.charge.power();
    if bench.mugs.charge.on() {
        show.bar = Some(("PUSH", power, true));
    }

    // The mugs. One that has fallen lies in pieces, out of sight.
    for (i, m) in bench.mugs.mugs.iter().enumerate() {
        let sinks = m.drop();
        if sinks > TOP || (i == 0 && bench.drinks.is_some()) {
            continue;
        }
        let tips = m.falls.map_or(0.0, |t| (t * 5.0).min(1.6));
        let over_it = if m.at.y.abs() >= HALF.y { Vec3::X * m.at.y.signum() } else { Vec3::NEG_Z * m.at.x.signum() };
        let turned = Quat::from_axis_angle(over_it, tips) * Quat::from_rotation_y(if i == 0 { 0.0 } else { PI });
        l.show(Prop::Mug(i as u8), Transform::from_translation(top + vec3(m.at.x, 0.002 - sinks, m.at.y)).with_rotation(turned));
    }
    if ready && mine && !bench.mugs.mugs[0].pushed {
        let (from, a) = (top + vec3(START.x, 0.004, START.y - MUG - 0.03), bench.mugs.aside);
        l.show(Prop::Guide, games::stretch(from, from + vec3(a.sin(), 0.0, -a.cos()) * 0.5));
    }

    // The mouse aims the mug, so the camera stays where it is: it turns only when the turn changes.
    show.still = true;
    if s.result.is_none() {
        if bench.faced != Some(mine) {
            bench.faced = Some(mine);
            s.face = Some(view(!mine));
        }
        let (from, to) = eye(!mine);
        let way = (to - from).normalize();
        show.camera = Some(Camera { anchor: top + from + way * 0.2, back: 0.2, fov: 62.0 });
    }
    let mut own = hands(now.body.yaw, if mine { power } else { -1.0 }, bench.pushed[0]);
    if let Some(t) = &mut bench.drinks {
        *t += dt;
        // Up to the mouth, and down on the table again.
        let up = (PI * (*t / SIPS).min(1.0)).sin().sqrt();
        own.at[1] = vec3(-0.22, TOP + 0.08, 0.36).lerp(vec3(-0.07, 1.56, 0.2), up);
        own.bent = false;
        let tilt = Quat::from_rotation_y(now.body.yaw) * Quat::from_rotation_x(-0.9 * (up - 0.5).max(0.0));
        let held = before(now.body.at, now.body.yaw, own.at[1]) - Vec3::Y * 0.06;
        l.show(Prop::Mug(0), Transform::from_translation(held).with_rotation(tilt));
    }
    show.hands = Some(own);
    let aims = if ready && !mine { (bench.aims / AIMS).min(1.0) } else { 0.0 };
    Some((goal, hands(rival.yaw, if mine { -1.0 } else { aims }, bench.pushed[1])))
}

/// Nobody plays there: two mugs stand ready.
pub(super) fn idle(l: &mut Leisure) {
    let top = over(MUGS, l.floors.tables + TOP + 0.002);
    for (i, side) in [1.0, -1.0].into_iter().enumerate() {
        l.show(Prop::Mug(i as u8), Transform::from_translation(top + vec3(START.x * side, 0.0, START.y * side)));
    }
}

/// What they won goes down.
pub(super) fn drink(mut l: ResMut<Leisure>, mut player: Query<&mut Health, (With<Player>, Without<Dead>)>) {
    if l.drink > 0.0 {
        let by = std::mem::take(&mut l.drink);
        if let Ok(mut health) = player.single_mut() {
            health.now = (health.now + by).min(health.full).max(health.now);
        }
    }
}
