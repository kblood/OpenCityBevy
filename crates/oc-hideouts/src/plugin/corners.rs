//! The corners that the groups hold. Some of them stand about there, warn the player, fight and call friends; now and then another
//! group comes to quarrel; and they have work to give. One corner at most has people, the one the player is near to.

use super::*;
use crate::{
    groups::{GROUPS, pick},
    sense::yaw_to,
    turf::{self, CORNERS, Change, Deed, FRIENDS, Look, Regard, SPOTS, Streets, TALK, Task, Why, Word},
};
use std::f32::consts::TAU;

/// Metres from a corner: its people come, and they go when nobody looks.
const NEAR: (f32, f32) = (75.0, 105.0);
/// Below the things in a hideout, above what the crowd says; and for what a job asks.
const RANK: (u8, u8) = (6, 7);
/// So near one asks for work, and does it.
const REACH: (f32, f32) = (2.2, 2.6);
/// Seconds to paint over a picture, and until there is work again.
const PAINTING: f32 = 4.0;
const REST: f64 = 60.0;
/// Friends need so many seconds, and give up when they found no way after that many more.
const COMING: (f64, f64) = (6.0, 35.0);
/// Seconds until the first quarrel and from one to the next, each with some luck on top.
const QUARRELS: [(f64, f64); 2] = [(240.0, 240.0), (600.0, 300.0)];
/// They have so many seconds to find a way there and to walk it, talk for some, and fight for some.
const ARRIVES: (f64, f64) = (60.0, 40.0);
const TALKS: f64 = 3.0;
const CLASHES: f64 = 45.0;
/// Sirens this near end a quarrel.
const SIREN: f32 = 60.0;
/// Metres from the corner at which others turn up.
const BEYOND: (f32, f32) = (28.0, 20.0);

const QUARREL: &str = "hideouts/quarrel";
const JOB: &str = "hideouts/job";
/// The crowd, for those who go their way.
pub(super) const PEOPLE: &str = "people";
const ALL: u16 = (1 << CORNERS.len()) - 1;

/// What each has at hand; the second has a gun, so that a fight is heard far enough for somebody to call the police.
const WEAPONS: [[&str; 4]; 3] =
    [["bat", "revolver", "bat", "crowbar"], ["knife", "pistol", "crowbar", "pistol"], ["bat", "pistol", "bat", "bat"]];
/// Which way they look, to the middle of their round, and where friends stay after a fight.
const TURNS: [f32; 4] = [0.5, -0.5, -0.9, 0.9];
const BESIDE: [Vec2; FRIENDS] = [Vec2::new(1.6, 0.8), Vec2::new(-1.75, 0.8)];

struct Member {
    soul: Soul,
    group: usize,
    home: Vec3,
    yaw: f32,
    down: bool,
    dead: bool,
    /// The player hurt this one before.
    hurt: bool,
    /// How long nothing moved, and the side to go round.
    stuck: (f32, f32),
}
impl Member {
    fn new(out: &mut Out, (group, k): (usize, usize), seed: u32, home: (Vec3, f32), from: (Vec3, f32), now: f64) -> Member {
        let soul = out.person(&GROUPS[group], WEAPONS[group][k % 4], seed, from.0, from.1, now);
        let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        Member { soul, group, home: home.0, yaw: home.1, down: false, dead: false, hurt: false, stuck: (0.0, side) }
    }

    /// On foot towards a place, round what is in between.
    fn go(&mut self, body: &Body, walk: &mut Walk, to: Vec3, speed: f32, dt: f32) {
        let (mut way, slow) = (flat(to - body.at).normalize_or_zero(), flat(body.velocity).length() < 0.4);
        let (still, side) = &mut self.stuck;
        *still = if slow { *still + dt } else { (*still - dt * 0.5).max(0.0) };
        if *still > 0.7 {
            *still = 0.7;
            way = (way * 0.4 + way.perp() * *side).normalize_or_zero();
        }
        *walk = Walk { way, speed, face: None, jump: false };
    }

    /// After somebody, and at them.
    fn fight(&mut self, body: &Body, walk: &mut Walk, foe: Vec3, a: &Around, out: &mut Out) {
        out.arm(&mut self.soul);
        let chest = foe + Vec3::Y * 1.1;
        let far = flat(foe - body.at).length();
        let reach = if gun(self.soul.weapon) { 17.0 } else { 1.9 };
        if far < reach && clear(a.solids(), body.at + Vec3::Y * sense::EYE, chest) {
            *walk = Walk { way: Vec2::ZERO, speed: 0.0, face: Some(yaw_to(body.at, foe)), jump: false };
            out.attack.write(Attack { who: self.soul.entity, target: chest, skill: GROUPS[self.group].skill });
        } else {
            self.go(body, walk, foe, 3.4, a.clock.dt);
        }
    }
}

/// Another group at the corner.
struct Quarrel {
    since: f64,
    /// When they stood before each other.
    met: Option<f64>,
    /// The player struck one of those who came.
    angry: bool,
}

/// A corner with its people.
struct Live {
    corner: usize,
    /// Who holds it. Everybody of another group came to quarrel.
    group: usize,
    members: Vec<Member>,
    mood: turf::Mood,
    /// When friends come, and until when they try.
    friends: Option<(f64, f64)>,
    /// Those of the group who went down here, or into a police car.
    lost: u32,
    /// Nobody comes any more until the player was away.
    over: bool,
    quarrel: Option<Quarrel>,
    speaks: f64,
}
impl Live {
    fn up(&self, theirs: bool) -> usize {
        self.members.iter().filter(|m| !m.down && (m.group == self.group) == theirs).count()
    }
    fn rival(&self) -> Option<usize> {
        self.members.iter().find(|m| !m.down && m.group != self.group).map(|m| m.group)
    }
}

/// Who speaks for a group: the first who stands there, but not `other`.
fn someone(members: &[Member], group: usize, other: Option<Entity>) -> Option<Entity> {
    members.iter().find(|m| !m.down && m.group == group && Some(m.soul.entity) != other).map(|m| m.soul.entity)
}

/// All that is not saved of the streets.
pub(super) struct Turf {
    live: Option<Live>,
    /// Corners to paint anew, one bit each.
    pub(super) stale: u16,
    /// Hideouts that were emptied, and corners that changed hands without anybody there.
    pub(super) emptied: Vec<usize>,
    pub(super) changed: Vec<Change>,
    /// What everybody thought of the player a frame ago.
    regards: Option<[Regard; 3]>,
    job: Option<turf::Job>,
    /// How long the player has painted, and when there is work again.
    painted: f32,
    rest: f64,
    /// Somebody else's picture on a corner until the next morning: the corner and whose picture.
    covered: Option<(usize, usize)>,
    next: Option<f64>,
    siren: f64,
    /// Taken along by the police, who may send them back to us.
    strays: Vec<Entity>,
    pub(super) dice: Dice,
}
impl Default for Turf {
    fn default() -> Turf {
        Turf {
            live: None,
            stale: ALL,
            emptied: Vec::new(),
            changed: Vec::new(),
            regards: None,
            job: None,
            painted: 0.0,
            rest: 0.0,
            covered: None,
            next: None,
            siren: 0.0,
            strays: Vec::new(),
            dice: Dice(0x57ee7),
        }
    }
}
impl Turf {
    /// Corners that must not change hands by themselves now.
    pub(super) fn kept(&self, corner: usize) -> bool {
        self.live.as_ref().is_some_and(|l| l.corner == corner) || self.job.is_some_and(|j| j.to == corner)
    }
    /// Overnight they paint their wall again.
    pub(super) fn morning(&mut self) {
        if let Some((corner, _)) = self.covered.take() {
            self.stale |= 1 << corner;
        }
    }
    /// Another game was loaded.
    pub(super) fn go_home(&mut self, out: &mut Out) {
        for m in self.live.take().into_iter().flat_map(|l| l.members) {
            out.commands.entity(m.soul.entity).try_despawn();
        }
    }
    fn give(&mut self, streets: &mut Streets, corner: usize, to: Option<usize>) {
        if self.covered.is_some_and(|c| c.0 == corner) {
            self.covered = None;
        }
        self.changed.push(streets.give(corner, to));
    }
}

/// The walls stand as long as the city does.
pub(super) fn walls(out: &mut Out) {
    for c in &CORNERS {
        out.blocks.write(Blocks { key: format!("hideouts/turf/{}", c.id), blocks: c.wall_blocks() });
    }
}

/// How the player is, for those at the corners.
struct Now<'a> {
    body: &'a Body,
    foot: bool,
    dead: bool,
    busy: bool,
    armed: bool,
}

type Crew = (&'static Body, &'static mut Walk, &'static mut Act, Has<Dead>, Has<Seated>, Option<&'static Owner>);
type Folks<'w, 's> = Query<'w, 's, Crew, (With<Uniform>, Without<Player>)>;

pub(crate) fn corners(
    mut gangs: ResMut<Gangs>,
    a: Around,
    mut folk: Folks,
    mut prompt: ResMut<Prompt>,
    mut blips: ResMut<Blips>,
    (mut grounds, mut work): (ResMut<Grounds>, ResMut<Work>),
    mut out: Out,
) {
    let g = &mut *gangs;
    let (turf, streets) = (&mut g.turf, &mut g.ledger.streets);
    // What changed hands, and what it looks like now.
    for l in std::mem::take(&mut turf.emptied) {
        turf.changed.extend(streets.emptied(&LAYOUTS[l]));
    }
    for c in std::mem::take(&mut turf.changed) {
        turf.stale |= 1 << c.corner;
        out.notice(turf::changed(&c));
    }
    if turf.stale != 0 || grounds.0.is_empty() {
        for (i, c) in CORNERS.iter().enumerate().filter(|(i, _)| turf.stale >> i & 1 == 1) {
            let shown = turf.covered.filter(|x| x.0 == i).map(|x| x.1).or(streets.holder(i));
            out.mural.write(Mural { key: format!("hideouts/turf/{}/paint", c.id), holder: shown, corners: c.face() });
        }
        turf.stale = 0;
        grounds.0 = (0..CORNERS.len()).map(|i| ground(i, streets.holder(i))).collect();
    }
    let regards = [0, 1, 2].map(|i| streets.regard(i));
    let before = turf.regards.replace(regards).unwrap_or(regards);
    for (i, (was, is)) in before.into_iter().zip(regards).enumerate().filter(|(_, (was, is))| was != is) {
        out.notice(turf::regarded(i, is, is > was));
    }

    let Ok((_, body, seated, dead)) = a.me.single() else { return };
    if a.clock.dt <= 0.0 {
        return;
    }
    let stars = a.wanted.as_ref().is_some_and(|w| w.stars > 0);
    // Whatever goal is on the screen, unless it is ours.
    let mission = |x: &Goal| !x.text.is_empty() && turf.job.as_ref().is_none_or(|j| j.text() != x.text);
    let mission = a.goal.as_ref().is_some_and(|x| mission(x));
    let foot = seated.is_none();
    let me = Now { body, foot, dead, busy: mission || stars, armed: foot && a.held.harms() };

    turf.strays.retain(|&who| {
        let Ok((.., owner)) = folk.get(who) else { return false };
        let back = owner.is_some_and(|o| o.0 == US);
        if back {
            out.release.write(Release { entity: who, to: PEOPLE });
        }
        !back
    });
    people(turf, streets, &a, &me, &folk, &mut out);
    if let Some(mut live) = turf.live.take() {
        roll(&mut live, turf, &folk, a.clock.seconds);
        feel(&mut live, turf, streets, &a, &me, &folk, &mut out);
        quarrel(&mut live, turf, streets, &a, &me, &folk, &mut out);
        act(&mut live, &a, &me, &mut folk, &mut out);
        if g.carried.is_none() {
            ask(&live, turf, streets, &a, &me, (&folk, &mut *prompt), &mut out);
        }
        turf.live = Some(live);
    }
    job(turf, streets, &a, &me, mission, &mut prompt, &mut out);

    let at = turf.live.as_ref().filter(|l| l.quarrel.is_some()).map(|l| CORNERS[l.corner].at());
    mark(&mut blips, QUARREL, at, BlipIcon::Event);
    mark(&mut blips, JOB, turf.job.map(|j| j.at()), BlipIcon::Goal);
    let left = |j: &turf::Job| (j.until - a.clock.seconds).max(0.0) as f32;
    work.set_if_neq(Work(turf.job.map(|j| Aim { text: j.text(), left: left(&j), at: j.at() })));
}

fn ground(corner: usize, holder: Option<usize>) -> Ground {
    let c = &CORNERS[corner];
    let (group, colour) = holder.map_or(("nobody", turf::QUIET), |h| (GROUPS[h].name, turf::INKS[h]));
    Ground { name: c.name, group, at: c.at(), radius: turf::GROUND, colour }
}

fn mark(blips: &mut ResMut<Blips>, key: &str, at: Option<Vec3>, icon: BlipIcon) {
    if blips.0.get(key).map(|b| b.at) != at {
        match at {
            Some(at) => blips.0.insert(key.into(), Blip { at, icon, far: icon == BlipIcon::Goal }),
            None => blips.0.remove(key),
        };
    }
}

/// They come when the player is near and does not see it, and go the same way.
fn people(turf: &mut Turf, streets: &Streets, a: &Around, me: &Now, folk: &Folks, out: &mut Out) {
    let far = |i: usize| CORNERS[i].wall.distance(flat(me.body.at));
    if let Some(live) = &turf.live {
        let unseen = |m: &Member| folk.get(m.soul.entity).map_or(true, |f| a.hidden(f.0.at));
        if far(live.corner) > NEAR.1 && live.members.iter().all(unseen) {
            turf.go_home(out);
        }
        return;
    }
    let Some(i) = (0..CORNERS.len()).find(|i| far(*i) < NEAR.0).filter(|_| !me.dead) else { return };
    let Some(group) = streets.holder(i) else { return };
    let c = &CORNERS[i];
    let many = a.plenty().of([2, 3, 4]);
    let spots = SPOTS.map(|s| c.place(s.x, s.y));
    if !spots[..many].iter().all(|p| p.distance(me.body.at) > 50.0 || a.hidden(*p)) {
        return;
    }
    let world = a.solids();
    let now = a.clock.seconds;
    let mut members = Vec::with_capacity(many + FRIENDS + 3);
    for (k, p) in spots.into_iter().enumerate().take(many) {
        let at = p.with_y(world.ground(flat(p), p.y + 0.4, 0.1));
        if world.slide(flat(at), 0.3, at.y + 0.35, at.y + 1.76).0.distance(flat(at)) < 0.05 {
            let (home, seed) = ((at, c.yaw + TURNS[k]), (i * 40 + k) as u32 * 977 + a.clock.day * 13);
            members.push(Member::new(out, (group, k), seed, home, home, now));
        }
    }
    let (corner, mood, speaks) = (i, turf::Mood::default(), now + 5.0);
    turf.live = Some(Live { corner, group, members, mood, friends: None, lost: 0, over: false, quarrel: None, speaks });
}

/// Who is still there.
fn roll(live: &mut Live, turf: &mut Turf, folk: &Folks, now: f64) {
    let group = live.group;
    let mut lost = 0;
    live.members.retain_mut(|m| match folk.get(m.soul.entity) {
        // The police have this one now.
        Ok((.., owner)) if owner.is_some_and(|o| o.0 != US) => {
            lost += u32::from(m.group == group && !m.down);
            turf.strays.push(m.soul.entity);
            false
        }
        Ok((_, _, _, dead, ..)) => {
            if dead && !m.down {
                m.down = true;
                lost += u32::from(m.group == group);
            }
            m.dead |= dead;
            true
        }
        Err(_) => now < m.soul.made + 1.0,
    });
    live.lost += lost;
}

/// A place out of sight from which others walk straight to a corner, and the way they look.
fn beyond(a: &Around, dice: &mut Dice, to: Vec3, me: Vec3) -> Option<(Vec3, f32)> {
    let turn = dice.unit() * TAU;
    let p = flat(to) + Vec2::new(turn.sin(), turn.cos()) * (BEYOND.0 + BEYOND.1 * dice.unit());
    let world = a.solids();
    let at = Vec3::new(p.x, world.ground(p, to.y + 1.0, 0.1), p.y);
    let stands = world.slide(p, 1.4, at.y + 0.4, at.y + 1.8).0.distance(p) < 0.01 && oc_city::collide::stay_in_world(p, 1.0) == p;
    let roof = world.ceiling(p, at.y + 1.9) < 30.0;
    let good = stands && !roof && (at.y - to.y).abs() < 1.0 && at.distance(me) > 25.0;
    let way = |to: Vec3| clear(world, at + Vec3::Y * 0.6, to + Vec3::Y * 0.6) && clear(world, at + Vec3::Y * 1.6, to + Vec3::Y * 1.6);
    (good && a.hidden(at) && way(to)).then(|| (at, yaw_to(at, to)))
}
fn aside((at, yaw): (Vec3, f32), k: usize) -> (Vec3, f32) {
    (at + Vec3::new(yaw.cos(), 0.0, -yaw.sin()) * (k as f32 - 0.5) * 1.1, yaw)
}

/// What the group at the corner makes of a player who may wear its colours.
fn regard(live: &Live, streets: &Streets, a: &Around) -> Regard {
    let ours = a.disguise.0.is_some_and(|d| d.0 == GROUPS[live.group].id && d.1 >= 0.6);
    match streets.regard(live.group) {
        Regard::Unwelcome if ours => Regard::Stranger,
        r => r,
    }
}

/// They warn, fight, call friends and calm down.
fn feel(live: &mut Live, turf: &mut Turf, streets: &Streets, a: &Around, me: &Now, folk: &Folks, out: &mut Out) {
    let now = a.clock.seconds;
    let c = &CORNERS[live.corner];
    // With another group before them they have no eyes for the player, unless they fight them already.
    if live.up(true) > 0 && (live.quarrel.is_none() || live.mood.fights()) {
        let far = c.wall.distance(flat(me.body.at));
        let chest = me.body.at + Vec3::Y * 1.2;
        let sees = |m: &Member| folk.get(m.soul.entity).is_ok_and(|f| clear(a.solids(), f.0.at + Vec3::Y * sense::EYE, chest));
        // Whoever only drives past is nobody's business.
        let stays = me.foot || flat(me.body.velocity).length() < 2.5;
        let seen = stays && far < 50.0 && live.members.iter().filter(|m| !m.down && m.group == live.group).any(sees);
        let paints = turf.painted > 0.0 && turf.job.is_some_and(|j| j.to == live.corner && j.group != live.group);
        let regard = regard(live, streets, a);
        let look = Look { now, far, seen, armed: me.armed, paints, regard, busy: me.busy, down: me.dead };
        let talk = &TALK[live.group];
        let or = |what: &str| format!("{what} OR {} YOU", turf::verb(live.group, "fights", "fight")).to_uppercase();
        let who = someone(&live.members, live.group, None);
        match live.mood.think(&look) {
            Some(Word::Warned(why)) => {
                let (lines, what) = match why {
                    Why::Weapon => (talk.weapon, "PUT THE WEAPON AWAY"),
                    Why::Paint => (talk.paint, "LEAVE THE WALL ALONE"),
                    Why::Grudge => (talk.grudge, "LEAVE THIS CORNER"),
                };
                out.speak(live.group, pick(lines, turf.dice.roll()), Spoken::Warning);
                out.voice(who, Cue::Threat);
                out.answer(or(what));
                out.lesson();
            }
            Some(Word::Again(n)) => {
                out.speak(live.group, pick(talk.again, n - 1), Spoken::Warning);
                out.voice(who, Cue::Threat);
            }
            Some(Word::Fight) => {
                out.speak(live.group, pick(talk.fight, turf.dice.roll()), Spoken::Warning);
                out.voice(who, Cue::Threat);
            }
            Some(Word::Content) if !me.dead => out.speak(live.group, pick(talk.content, turf.dice.roll()), Spoken::Street),
            Some(Word::Call) => {
                live.friends = Some((now + COMING.0, now + COMING.0 + COMING.1));
                out.speak(live.group, pick(talk.call, 0), Spoken::Warning);
            }
            Some(Word::Content | Word::GaveUp) => live.friends = None,
            None => {}
        }
    }
    if let Some((_, until)) = live.friends.filter(|f| now > f.0) {
        if now > until || !live.mood.fights() {
            live.friends = None;
        } else if let Some(from) = beyond(a, &mut turf.dice, c.at(), me.body.at) {
            live.friends = None;
            for (k, s) in BESIDE.iter().enumerate() {
                let home = (c.place(s.x, s.y), c.yaw);
                live.members.push(Member::new(out, (live.group, k), turf.dice.roll(), home, aside(from, k), now));
            }
        }
    }
    let calm = live.mood.temper == turf::Temper::Easy && live.quarrel.is_none() && live.up(true) > 0;
    if calm && now > live.speaks {
        live.speaks = now + 14.0 + 11.0 * f64::from(turf.dice.unit());
        if !me.dead && c.wall.distance(flat(me.body.at)) < 11.0 {
            let talk = &TALK[live.group];
            let friend = streets.regard(live.group) == Regard::Friend && turf.dice.unit() < 0.5;
            out.speak(live.group, pick(if friend { talk.friend } else { talk.idle }, turf.dice.roll()), Spoken::Street);
            if friend {
                out.voice(someone(&live.members, live.group, None), Cue::Hello);
            }
        }
    }
}

/// Another group comes, and how that ends; and what becomes of a corner where nobody stands any more.
fn quarrel(live: &mut Live, turf: &mut Turf, streets: &mut Streets, a: &Around, me: &Now, folk: &Folks, out: &mut Out) {
    let now = a.clock.seconds;
    let c = &CORNERS[live.corner];
    if turf.next.is_none() {
        turf.next = Some(now + QUARRELS[0].0 + QUARRELS[0].1 * f64::from(turf.dice.unit()));
    }
    let due = turf.next.unwrap_or(now);
    let far = c.wall.distance(flat(me.body.at));
    let calm = live.mood.temper == turf::Temper::Easy && !me.busy && !me.dead && turf.job.is_none();
    if live.quarrel.is_none() && live.up(true) > 1 && calm && now > due && (8.0..NEAR.0).contains(&far) {
        let rival = streets.rival(live.corner);
        let from = rival.and_then(|r| Some((r, beyond(a, &mut turf.dice, c.at(), me.body.at)?)));
        if let Some((rival, from)) = from {
            let many = live.up(true).min(a.plenty().of([2, 3, 3]));
            for k in 0..many {
                let home = (c.place(SPOTS[k].x, SPOTS[k].y), c.yaw + TURNS[k]);
                live.members.push(Member::new(out, (rival, k), turf.dice.roll(), home, aside(from, k), now));
            }
            live.quarrel = Some(Quarrel { since: now, met: None, angry: false });
            turf.next = Some(now + QUARRELS[1].0 + QUARRELS[1].1 * f64::from(turf.dice.unit()));
            out.notice(format!("{} AND {} QUARREL AT {}", GROUPS[rival].name, GROUPS[live.group].name, c.name).to_uppercase());
        } else if now > due + ARRIVES.0 {
            turf.next = Some(now + 120.0);
        }
    }

    let (ours, theirs) = (live.up(true), live.up(false));
    if let Some(q) = &mut live.quarrel {
        if q.met.is_none() {
            let place = |m: &Member| folk.get(m.soul.entity).ok().map(|f| f.0.at);
            let near = |m: &Member, n: &Member| place(m).zip(place(n)).is_some_and(|(p, o)| p.distance(o) < 7.0);
            let up = || live.members.iter().filter(|m| !m.down);
            let met = up().filter(|m| m.group != live.group).find(|m| up().any(|n| n.group == live.group && near(m, n)));
            if let Some(rival) = met.map(|m| m.group) {
                q.met = Some(now);
                for group in [rival, live.group] {
                    out.speak(group, pick(TALK[group].rival, turf.dice.roll()), Spoken::Street);
                    out.voice(someone(&live.members, group, None), Cue::Threat);
                }
            }
        }
        let sirens = q.met.is_some_and(|t| turf.siren > t);
        let late = q.met.map_or(now > q.since + ARRIVES.1, |t| now > t + TALKS + CLASHES);
        let angry = q.angry;
        if theirs == 0 {
            live.quarrel = None;
            out.notice(turf::verb(live.group, &format!("keeps {}", c.name), &format!("keep {}", c.name)).to_uppercase());
        } else if ours == 0
            && let Some(rival) = live.rival()
        {
            // Those who came stay, and it is theirs.
            (live.group, live.quarrel, live.friends, live.lost, live.mood) = (rival, None, None, 0, turf::Mood::default());
            if angry && !me.dead {
                live.mood.struck(now);
            }
            turf.give(streets, live.corner, Some(rival));
        } else if sirens || late {
            live.quarrel = None;
            out.notice(if sirens { "SIRENS. EVERYBODY GOES THEIR WAY" } else { "THE QUARREL IS OVER. NOBODY WON" });
            let group = live.group;
            live.members.retain(|m| {
                let goes = m.group != group && !m.down;
                if goes {
                    out.part(&m.soul);
                }
                !goes
            });
        }
    }

    if live.up(true) == 0 && live.quarrel.is_none() && live.friends.is_none() && !live.over {
        live.over = true;
        if live.lost > 0 && streets.holder(live.corner) == Some(live.group) {
            turf.give(streets, live.corner, None);
        }
    }
    // Their hideout was emptied, and they let go of this one.
    if !live.over && streets.holder(live.corner) != Some(live.group) {
        (live.over, live.quarrel, live.friends) = (true, None, None);
        for m in live.members.extract_if(.., |m| !m.down) {
            out.part(&m.soul);
        }
    }
}

/// What they want goes to their legs and hands.
fn act(live: &mut Live, a: &Around, me: &Now, folk: &mut Folks, out: &mut Out) {
    let now = a.clock.seconds;
    let (group, angry) = (live.group, live.quarrel.as_ref().is_some_and(|q| q.angry));
    let clash = live.quarrel.as_ref().is_some_and(|q| q.met.is_some_and(|t| now > t + TALKS));
    let (fights, comes) = (live.mood.fights(), live.quarrel.is_some());
    let warns = matches!(live.mood.temper, turf::Temper::Warns { .. });
    // At most four, two friends and three others.
    let mut up: [Option<(usize, Vec3)>; 12] = [None; 12];
    for (place, m) in up.iter_mut().zip(live.members.iter().filter(|m| !m.down)) {
        *place = folk.get(m.soul.entity).ok().map(|f| (m.group, f.0.at));
    }
    for (k, m) in live.members.iter_mut().enumerate() {
        let Ok((body, mut walk, mut act, dead, seated, _)) = folk.get_mut(m.soul.entity) else { continue };
        if dead || seated {
            continue;
        }
        if m.down {
            *walk = Walk::default();
            act.set_if_neq(Act::Limp);
            if now > m.soul.slept + 1.0 {
                m.soul.slept = now;
                out.sleep.write(Sleep { who: m.soul.entity, seconds: 3.0 });
            }
            continue;
        }
        // Squared.
        let far = |p: &Vec3| p.distance_squared(body.at);
        let others = up.iter().flatten().filter(|o| comes && o.0 != m.group).map(|o| o.1);
        let other = others.min_by(|x, y| far(x).total_cmp(&far(y)));
        let player = (!me.dead && if m.group == group { fights } else { angry }).then_some(me.body.at);
        let foe = other.filter(|_| clash).into_iter().chain(player).min_by(|x, y| far(x).total_cmp(&far(y)));
        let mut pose = Act::Move;
        if let Some(foe) = foe {
            m.fight(body, &mut walk, foe, a, out);
            // Combat says how they swing and shoot.
            if *act != Act::Talk {
                continue;
            }
        } else if let Some(other) = other.filter(|o| m.group != group && far(o) > 4.0 * 4.0) {
            m.go(body, &mut walk, other, 2.4, a.clock.dt);
        } else {
            let home = flat(m.home - body.at);
            let looks = other.or((warns || k == 0 && far(&me.body.at) < 9.0).then_some(me.body.at));
            if home.length() > 0.5 && other.is_none() {
                m.go(body, &mut walk, m.home, 1.5, a.clock.dt);
            } else {
                m.stuck.0 = 0.0;
                *walk = Walk { way: Vec2::ZERO, speed: 0.0, face: Some(looks.map_or(m.yaw, |p| yaw_to(body.at, p))), jump: false };
                // One of them has the word, and it goes round.
                if looks.is_none() && (now / 6.0) as usize % 3 == k {
                    pose = Act::Talk;
                }
            }
        }
        act.set_if_neq(pose);
    }
}

/// Whoever is no enemy may ask for work.
fn ask(live: &Live, turf: &mut Turf, streets: &Streets, a: &Around, me: &Now, (folk, prompt): (&Folks, &mut Prompt), out: &mut Out) {
    const ASK: &str = "E  ASK FOR WORK";
    let now = a.clock.seconds;
    let calm = live.mood.temper == turf::Temper::Easy && live.quarrel.is_none() && regard(live, streets, a) >= Regard::Stranger;
    if !calm || me.busy || me.dead || me.armed || !me.foot || !a.free() || turf.job.is_some() || now < turf.rest {
        return;
    }
    let near = |m: &Member| !m.down && folk.get(m.soul.entity).is_ok_and(|f| f.0.at.distance(me.body.at) < REACH.0);
    if !live.members.iter().any(near) {
        return;
    }
    prompt.offer(RANK.0, ASK);
    out.lesson();
    if !prompt.read(ASK) || !a.pressed.now(Action::Interact) {
        return;
    }
    let talk = &TALK[live.group];
    turf.painted = 0.0;
    turf.job = streets.job(live.corner, now, &mut turf.dice);
    let Some(job) = turf.job else {
        turf.rest = now + REST;
        out.speak(live.group, Some(talk.nothing), Spoken::Mission);
        return;
    };
    let line = if job.task == Task::Carry { talk.carries } else { talk.paints };
    let who = GROUPS[live.group].name.into();
    out.say.write(Say { who, text: line.replace("{}", CORNERS[job.to].name), seconds: 4.0, kind: Spoken::Mission });
    out.answer(format!("{}   +${}", job.text(), job.pays).to_uppercase());
    out.sound("pickup", me.body.at + Vec3::Y, 0.6);
}

/// The player does what a group asked for, or does not.
fn job(turf: &mut Turf, streets: &mut Streets, a: &Around, me: &Now, mission: bool, prompt: &mut Prompt, out: &mut Out) {
    let Some(job) = turf.job else { return };
    let now = a.clock.seconds;
    let holder = streets.holder(job.to);
    let fits = match job.task {
        Task::Carry => holder == Some(job.group),
        Task::Paint => holder.is_some_and(|h| h != job.group),
    };
    if mission || !fits || now > job.until {
        (turf.job, turf.painted) = (None, 0.0);
        out.notice(if mission {
            "THE GROUP'S WORK CAN WAIT"
        } else if !fits {
            "THAT CORNER HAS OTHER HOLDERS NOW. THE JOB IS OFF"
        } else {
            streets.did(job.group, Deed::Failed);
            "TOO LATE. THE JOB IS GONE"
        });
        return;
    }
    if !me.foot || me.dead || !a.free() || job.at().distance(me.body.at) > REACH.1 {
        turf.painted = 0.0;
        return;
    }
    let use_it = a.pressed.now(Action::Interact);
    if job.task == Task::Carry {
        prompt.offer(RANK.1, "E  LEAVE THE PARCEL");
        if !use_it || !prompt.read("E  LEAVE THE PARCEL") {
            return;
        }
        out.sound("pickup", job.at(), 0.7);
    } else {
        let held = a.pressed.is(Action::Interact) && (use_it || turf.painted > 0.0) && prompt.rank <= RANK.1;
        let before = turf.painted;
        turf.painted = if held { before + a.clock.dt } else { 0.0 };
        if !held {
            prompt.offer(RANK.1, "HOLD E  PAINT IT OVER");
            return;
        }
        prompt.offer(RANK.1, format!("PAINTING  {:.0} %", (turf.painted / PAINTING * 100.0).min(99.0)));
        if use_it || (before / 0.8) as u32 != (turf.painted / 0.8) as u32 {
            out.sound("spray", job.at() + Vec3::Y, 0.6);
        }
        if turf.painted < PAINTING {
            return;
        }
        turf.covered = Some((job.to, job.group));
        turf.stale |= 1 << job.to;
        if let Some(theirs) = holder {
            streets.did(theirs, Deed::Painted);
        }
        if let Some(live) = turf.live.as_mut().filter(|l| l.corner == job.to && l.up(true) > 0)
            && live.mood.struck(now)
        {
            out.speak(live.group, pick(TALK[live.group].fight, turf.dice.roll()), Spoken::Warning);
            out.voice(someone(&live.members, live.group, None), Cue::Threat);
        }
    }
    (turf.job, turf.painted, turf.rest) = (None, 0.0, now + REST);
    streets.did(job.group, Deed::Job);
    out.pay(job.pays, format!("Work for {}", GROUPS[job.group].name));
    out.answer(format!("JOB DONE   +${}", job.pays));
}

/// Who was struck there and by whom, sirens, and the player's own misfortune.
pub(crate) fn blows(
    mut gangs: ResMut<Gangs>,
    a: Around,
    mut hurts: MessageReader<Hurt>,
    mut deaths: MessageReader<Died>,
    mut alarms: MessageReader<Alarm>,
    mut setbacks: MessageReader<Setback>,
    mut out: Out,
) {
    let g = &mut *gangs;
    let (turf, streets) = (&mut g.turf, &mut g.ledger.streets);
    let now = a.clock.seconds;
    let me = a.me.single().ok().map(|m| m.0);
    let mine = |by: Option<Entity>| by.is_some() && by == me;
    if setbacks.read().count() > 0 {
        if let Some(job) = turf.job.take() {
            streets.did(job.group, Deed::Failed);
        }
        if let Some(live) = &mut turf.live {
            (live.mood.temper, live.friends) = (turf::Temper::Easy, None);
        }
    }
    let Some(live) = &mut turf.live else {
        // Nobody is there to be hurt.
        hurts.clear();
        deaths.clear();
        alarms.clear();
        return;
    };
    let at = CORNERS[live.corner].at();
    if alarms.read().any(|x| x.kind == AlarmKind::Siren && x.at.distance(at) < SIREN) {
        turf.siren = now;
    }
    // Who, whether they go down, whether for good, and whether it was the player.
    let struck = hurts.read().map(|h| (h.who, h.amount == 0.0 && h.how == Harm::Fist, false, mine(h.by)));
    for (who, falls, dead, by_player) in struck.chain(deaths.read().map(|d| (d.who, true, true, mine(d.by)))) {
        // The one who was struck only cries out.
        let other = someone(&live.members, live.group, Some(who));
        let Some(m) = live.members.iter_mut().find(|m| m.soul.entity == who) else { continue };
        let theirs = m.group;
        if by_player {
            if !std::mem::replace(&mut m.hurt, true) {
                streets.did(theirs, Deed::Hurt);
            }
            if theirs != live.group {
                live.quarrel.iter_mut().for_each(|q| q.angry = true);
            } else if live.mood.struck(now) {
                out.speak(theirs, pick(TALK[theirs].fight, turf.dice.roll()), Spoken::Warning);
                out.voice(other, Cue::Threat);
            }
            if turf.job.is_some_and(|j| j.group == theirs) {
                (turf.job, turf.painted) = (None, 0.0);
                out.notice("NOBODY WORKS FOR THOSE THEY STRIKE. THE JOB IS OFF");
            }
            if dead && !m.dead {
                streets.did(theirs, Deed::Killed);
            }
        }
        m.dead |= dead;
        if falls && !std::mem::replace(&mut m.down, true) {
            if theirs == live.group {
                live.lost += 1;
            } else if by_player && live.quarrel.is_some() {
                streets.did(live.group, Deed::Helped);
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    //! What the tests of the plugin look at.
    use super::*;

    impl Turf {
        pub(crate) fn crew(&self) -> Vec<(Entity, usize, bool)> {
            self.live.iter().flat_map(|l| &l.members).map(|m| (m.soul.entity, m.group, m.down)).collect()
        }
        pub(crate) fn fights(&self) -> bool {
            self.live.as_ref().is_some_and(|l| l.mood.fights())
        }
        pub(crate) fn quarrels(&self) -> bool {
            self.live.as_ref().is_some_and(|l| l.quarrel.is_some())
        }
        pub(crate) fn quarrel_now(&mut self) {
            self.next = Some(0.0);
        }
        pub(crate) fn take_job(&mut self, job: turf::Job) {
            self.job = Some(job);
        }
        pub(crate) fn given(&self) -> Option<turf::Job> {
            self.job
        }
        pub(crate) fn covered(&self) -> Option<(usize, usize)> {
            self.covered
        }
    }
}
