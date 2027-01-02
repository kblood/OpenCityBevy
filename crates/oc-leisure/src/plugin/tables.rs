//! The games at the tables beside the arcade. One stands on this side, whoever plays there walks to the same table on the other.

use super::{
    games::{Now, before},
    pool::Goal,
    *,
};
use crate::{
    places::{PLAYER, TABLES, THEY, TOP},
    pool::Side,
    tables::{KINDS, Kind, News, Table},
    wants::{Camera, Grip},
    yaw_of,
};
use glam::vec3;

/// Seconds the rival thinks, and that a hand takes out and back.
const THINKS: f32 = 1.0;
const REACHES: f32 = 0.7;
/// So many wins make them as good as they get.
const MASTER: f32 = 6.0;
/// How far the pointer goes over the table for each radian the mouse or the right stick turns: about as far as the eye does.
pub(super) const POINT: f32 = 0.6;
/// The keys (or the left stick) push the pointer on to the next card; each push needs the stick back to rest first.
const PUSH: f32 = 0.6;
const REST: f32 = 0.3;

/// Under these the book knows them, and so they are called.
pub(super) const GAMES: [(&str, &str); 3] = [("four", "FOUR IN A ROW"), ("pairs", "PAIRS"), ("cards", "HIGHEST CARD")];

pub(crate) struct Seat {
    pub which: usize,
    pub table: Table,
    /// Where the player's pointer is, from the middle of the table.
    pub hand: Vec2,
    since: f32,
    late: f32,
    /// What each hand last reached for, and how long ago.
    reached: [(Vec3, f32); 2],
    /// The keys are held past a push: no second card until they rest.
    pushing: bool,
    /// Whether the camera has turned to the table yet; it turns once, then stays put.
    faced: bool,
}
/// How good the regular is after so many wins of the player.
pub(super) fn skill(wins: u32) -> f32 {
    0.1 + 0.8 * (wins as f32 / MASTER).min(1.0)
}
impl Seat {
    pub(super) fn new(which: usize, skill: f32, chance: &mut Chance) -> Seat {
        Seat {
            which,
            table: Table::new(KINDS[which], skill, chance),
            hand: Vec2::ZERO,
            since: 0.0,
            late: 0.0,
            reached: [(Vec3::ZERO, 9.0); 2],
            pushing: false,
            faced: false,
        }
    }
}

/// The eye before the player's head, from the middle of the table's top, and what is in the middle of the picture.
fn eye(kind: Kind) -> (Vec3, Vec3, f32) {
    match kind {
        Kind::Four => (vec3(0.0, 0.42, 0.5), vec3(0.0, 0.29, 0.0), 70.0),
        _ => (vec3(0.0, 0.66, 0.44), vec3(0.0, 0.0, -0.05), 62.0),
    }
}
pub(super) fn view(which: usize) -> (f32, f32, f32) {
    let (from, to, _) = eye(KINDS[which]);
    let way = (to - from).normalize();
    (yaw_of(flat(way)), way.y.asin(), 1.0)
}

/// Both hands on the edge of the table, the right one out to what it chose.
fn hands(body: &Body, top: Vec3, reached: (Vec3, f32)) -> Grip {
    let rest = |side: f32| vec3(0.24 * side, TOP + 0.03, 0.36);
    let out = (std::f32::consts::PI * (reached.1 / REACHES).min(1.0)).sin();
    let own = Quat::from_rotation_y(-body.yaw) * (top + reached.0 - body.at);
    // As far as an arm goes.
    let from = vec3(-0.2, 1.4, 0.0);
    let own = from + (own - from).clamp_length_max(0.62);
    Grip { at: [rest(1.0), rest(-1.0).lerp(own, out)], yaw: body.yaw, fists: false, bent: false }
}

pub(super) fn play(l: &mut Leisure, s: &mut Session, now: &Now, rival: &Body, show: &mut Playing, out: &mut Out) -> Option<(Goal, Grip)> {
    let Game::Table(seat) = &mut s.game else { return None };
    let (dt, which) = (now.dt, seat.which);
    let top = over(TABLES[which], l.floors.tables + TOP);
    let (key, name) = GAMES[which];
    seat.reached.iter_mut().for_each(|r| r.1 += dt);

    // The rival comes along their side of the tables.
    let place = TABLES[which] + THEY;
    let way = place - flat(rival.at);
    let there = way.length() < 0.16;
    let goal = (place, if there { 0.0 } else { yaw_of(way) });
    let i_stand = flat(now.body.at).distance(TABLES[which] + PLAYER) < 0.3;
    seat.late = if there && i_stand { 0.0 } else { seat.late + dt };
    let stands = seat.late == 0.0 || seat.late > 10.0;

    let mut news = Vec::new();
    seat.table.step(dt, &mut l.chance, &mut news);
    let mine = seat.table.turn == Side::Me;
    let ready = stands && s.result.is_none() && seat.table.ready();
    // The mouse (and the right stick) moves the pointer over the table, as far as the table goes: right is right, up is away.
    let most = if seat.table.kind == Kind::High { Vec2::new(0.33, 0.1) } else { Vec2::new(0.37, 0.2) };
    seat.hand = (seat.hand + Vec2::new(now.look.x, -now.look.y) * POINT).clamp(-most, most);
    // The keys and the left stick push the pointer on to the next card in that way, once per push.
    let push = now.keys.step;
    let strong = push.x.abs().max(push.y.abs());
    if strong < REST {
        seat.pushing = false;
    } else if strong > PUSH && !seat.pushing && ready && mine {
        seat.pushing = true;
        let dir = if push.x.abs() >= push.y.abs() { Vec2::new(push.x.signum(), 0.0) } else { Vec2::new(0.0, -push.y.signum()) };
        if let Some(j) = seat.table.nearest(seat.hand).and_then(|from| seat.table.beside(from, dir)) {
            seat.hand = seat.table.spot(j);
        }
    }
    // What the pointer is on: that card is chosen by the click.
    let points = seat.table.nearest(seat.hand).filter(|_| ready && mine);
    if let Some(i) = points.filter(|_| now.keys.main_now) {
        seat.table.choose(i, &mut l.chance, &mut news);
    } else if ready && !mine {
        seat.since += dt;
        if seat.since > THINKS {
            seat.since = 0.0;
            if let Some(i) = seat.table.think(&mut l.chance) {
                seat.table.choose(i, &mut l.chance, &mut news);
            }
        }
    }

    for n in news {
        match n {
            News::Put(side, i) => {
                seat.reached[side as usize] = (seat.table.at(i), 0.0);
                let four = seat.table.kind == Kind::Four;
                out.play(if four { "step_wood" } else { "stroke" }, top, 0.5, if four { 1.5 } else { 1.8 });
            }
            News::Good(side) => {
                s.word.say(match (seat.table.kind, side) {
                    (Kind::High, Side::Me) => "Yours is higher.",
                    (Kind::High, Side::Rival) => "Theirs is higher.",
                    (_, Side::Me) => "A pair! Turn two more.",
                    (_, Side::Rival) => "They found a pair, and go on.",
                });
                out.tell(if side == Side::Me { "arcade_good" } else { "arcade_bad" }, 0.4, 1.0);
            }
            News::Nothing => s.word.say(if seat.table.kind == Kind::High { "As high as each other. Once more." } else { "Not alike." }),
            News::Turn(_) => seat.since = 0.0,
            News::Over(end) => {
                let stake = which == 2;
                s.result = Some(match end {
                    Some(side) if let Some(mate) = &l.mate => out.friendly(mate, side == Side::Me),
                    Some(Side::Me) => {
                        let wins = l.book.best(key).unwrap_or(0) + 1;
                        l.book.note(key, wins, false);
                        out.tell("won", 0.6, 1.0);
                        if stake {
                            out.pay(2 * FEE, "The highest card");
                            format!("You win ${}.", 2 * FEE)
                        } else if l.book.pays(key, now.clock.day) {
                            out.pay(FEE, "A prize");
                            format!("You win, and ${FEE} with it.")
                        } else {
                            "You win. Today's prize is yours already.".into()
                        }
                    }
                    Some(Side::Rival) => {
                        out.tell("lost", 0.6, 1.0);
                        if stake { format!("They win. Your ${FEE} are theirs.") } else { "They win this time.".into() }
                    }
                    None => "No room left, and nobody has won.".into(),
                });
            }
        }
    }

    let table = &seat.table;
    let [me, they] = table.won;
    show.title = if table.kind == Kind::Four { name.into() } else { format!("{name} · you: {me} · they: {they}") };
    show.text = match table.kind {
        _ if s.word.left > 0.4 => s.word.text.clone(),
        _ if !mine => "They think.".into(),
        Kind::Four => "Yours are the yellow ones. Point at a column with {look}, or {left} and {right}. {fire}: drop it.".into(),
        Kind::Pairs => "Find two alike. Point at a card with {look}, or {left} and {right}. {fire}: turn the card.".into(),
        Kind::High => "Two rounds win. Point at a card with {look}, or {left} and {right}. {fire}: take a card.".into(),
    };
    // The camera turns to the table once, and then stays: the mouse moves the pointer, not the view.
    if !seat.faced {
        seat.faced = true;
        s.face = Some(view(which));
    }
    show.still = true;
    let (from, to, fov) = eye(table.kind);
    let way = (to - from).normalize();
    // Fixed: the eye stands where it stands, with nothing on the table between it and the cards.
    show.camera = Some(Camera { anchor: top + from + way * 0.2, back: 0.2, fov });
    let grips = [(now.body, 0), (rival, 1)].map(|(body, i)| hands(body, top, seat.reached[i]));
    show.hands = Some(grips[0]);

    let table = seat.table.clone();
    scene(l, &table, top, points);
    // The pointer: a small gold disc lying on the table where the mouse has it.
    if table.kind != Kind::Four {
        let flat = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let at = top + vec3(seat.hand.x, 0.02, seat.hand.y);
        l.show(Prop::Disc(0), Transform::from_translation(at).with_rotation(flat).with_scale(Vec3::splat(0.7)));
    }
    // Whoever holds a disc has it in the hand until the arm goes out.
    if table.kind == Kind::Four && ready && !mine {
        let p = before(rival.at, rival.yaw, grips[1].at[1]) + Vec3::Y * 0.05;
        l.show(Prop::Disc(1), Transform::from_translation(p));
    }
    Some((goal, grips[1]))
}

fn scene(l: &mut Leisure, t: &Table, top: Vec3, points: Option<usize>) {
    if t.kind == Kind::Four {
        let line = t.over.and_then(|_| t.four.line()).map(|w| w.1);
        for (side, column, row, since) in t.discs.iter().copied() {
            let (to, from) = (Table::hole(column, row), t.at(column));
            let y = (from.y - 4.9 * since * since).max(to.y);
            // The four that won come forward a little.
            let out = if line.is_some_and(|w| w.contains(&(column, row))) { 0.03 } else { 0.0 };
            l.show(Prop::Disc(side as u8), Transform::from_translation(top + vec3(to.x, y, out)));
        }
        if let Some(i) = points {
            l.show(Prop::Disc(0), Transform::from_translation(top + t.at(i)));
        }
        return;
    }
    let mut piles = [0; 2];
    for (i, c) in t.cards.iter().enumerate() {
        let mut at = t.at(i);
        if let Some(side) = c.taken {
            let k = side as usize;
            let s = if k == 0 { 1.0 } else { -1.0 };
            at = vec3(0.52 * s, 0.003 * piles[k] as f32, 0.2 * s);
            piles[k] += 1;
        }
        let lift = 0.06 * (std::f32::consts::PI * c.turned).sin();
        let turned = Quat::from_rotation_z(std::f32::consts::PI * (1.0 - c.turned));
        l.show(Prop::Card(c.face), Transform::from_translation(top + at + Vec3::Y * (0.004 + lift)).with_rotation(turned));
    }
    // The frame round the card the pointer is on: the card stays flat, so that the mark can be read from the eye.
    if let Some(i) = points.filter(|_| t.kind != Kind::Four) {
        l.show(Prop::Mark, Transform::from_translation(top + t.at(i)));
    }
}

/// Nobody plays there: the pack lies ready.
pub(super) fn idle(l: &mut Leisure, busy: Option<usize>) {
    let y = l.floors.tables + TOP;
    for (which, back) in [(1, 20u8), (2, 50)] {
        if busy != Some(which) {
            for i in 0..4 {
                let at = over(TABLES[which], y + 0.003 + 0.004 * i as f32);
                l.show(Prop::Card(back), Transform::from_translation(at).with_rotation(Quat::from_rotation_z(std::f32::consts::PI)));
            }
        }
    }
}
