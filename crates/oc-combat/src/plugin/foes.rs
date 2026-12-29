//! Lets the police, the soldiers and the gangs use gas, grenades, fire bottles and the stunner against the player, by the rules in
//! [`crate::foes`]. They themselves know nothing of it: whoever is chosen drops what they do for a second or two and then goes on.
//!
//! Cheap: people are looked at four times a second, one throw is tried a look, and at most one ploy of a side is under way.

use super::*;
use crate::{
    foes::{self as rules, Ploy, SIDES, Side, Siege},
    throw::{self as flight, STEEP, Thing},
    trace::{CHEST, Scene, flat},
    wants::{GasCloud, GasOut, OutOfReach, TeamSmoke},
};

/// Between two looks round.
const LOOKS: f64 = 0.25;
/// What the thrower's arm does at the very end.
const SWINGS: f64 = 0.24;
/// Whoever is farther than this from where they shouted does not throw: the arm was meant for that place.
const STAYS: f32 = 1.2;
/// The gas is this high over the ground, and so are the player's eyes.
const EYES: f32 = 1.6;

#[derive(Clone, Copy)]
enum Doing {
    Throw {
        ploy: Ploy,
        from: Vec3,
        velocity: Vec3,
        to: Vec3,
    },
    /// `up`: at somebody who stands out of reach, and not at one who runs.
    Stun {
        fired: bool,
        still: f64,
        up: bool,
    },
}

/// Somebody at work with it. `at` is when it leaves the hand or the barrel, or when all is over.
struct Work {
    who: Entity,
    side: Side,
    /// What they had in hand before.
    had: Option<&'static str>,
    at: f64,
    doing: Doing,
}

impl Work {
    fn is_gas(&self) -> bool {
        matches!(&self.doing, Doing::Throw { ploy, .. } if ploy.thing == Thing::Gas)
    }
    /// Puts away what it was done with, or what is left of it, and takes up again what was in the hand before.
    fn done(&self, f: &mut Combatant, now: f64) {
        f.arms.lose(if let Doing::Throw { ploy, .. } = &self.doing { ploy.hand } else { "taser" });
        (f.wind, f.raised) = (None, 0.0);
        f.arms.draw(self.had, now);
    }
}

#[derive(Resource, Default)]
pub struct Foes {
    sieges: [Siege; SIDES.len()],
    works: Vec<Work>,
    look_at: f64,
    /// Since when the player runs.
    runs: Option<f64>,
    stun_at: f64,
    /// How much gas the player has breathed, and when they cough next.
    choke: f32,
    cough_at: f64,
}

impl Foes {
    /// Another game was loaded, maybe while this one was paused and [`plan`] did not run: it calls everything off when it next does.
    pub fn start_anew(&mut self) {
        self.look_at = f64::INFINITY;
    }
}

/// One of a side, as seen in a look round.
struct Member {
    id: Entity,
    side: Side,
    at: Vec3,
    /// Has nothing in the way of using both hands.
    free: bool,
}

/// On their feet and master of themselves.
fn able(p: &OneReadOnlyItem, now: f64) -> bool {
    p.dead.is_none()
        && p.seated.is_none()
        && !p.busy
        && !p.fight.down(now)
        && !p.fight.staggered(now)
        && !matches!(*p.act, Act::GetIn | Act::GetOut | Act::Cuffed | Act::HandsUp | Act::Limp)
}

fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(to.z - from.z)
}

pub fn plan(
    clock: Res<Clock>,
    keys: Res<Pressed>,
    town: Res<Town>,
    away: Res<trip::Away>,
    (smoke, high): (Res<TeamSmoke>, Res<OutOfReach>),
    wanted: Option<Res<Wanted>>,
    mut foes: ResMut<Foes>,
    mut folk: Folk,
    owners: Query<&Owner>,
    mut restored: MessageReader<Restored>,
    cars: Cars,
    mut luck: ResMut<Luck>,
    (mut say, mut utter): (MessageWriter<Say>, MessageWriter<Utter>),
    mut out: Out,
) {
    let (now, dt) = (clock.seconds, clock.dt);
    let foes = &mut *foes;
    let other_game = restored.read().count() > 0 || foes.look_at > now + 1.0;
    let looks = other_game || now >= foes.look_at;
    if !looks && foes.works.is_empty() {
        return;
    }
    let Some(me) = folk.iter().find(|p| p.player) else { return };
    if other_game || me.dead.is_some() || away.is_away() {
        // Nobody goes on with what was meant for who is gone, nor waits at the old place until they are back.
        for w in std::mem::take(&mut foes.works) {
            if let Ok(mut p) = folk.get_mut(w.who) {
                w.done(&mut p.fight, now);
            }
        }
        *foes = Foes { look_at: now + LOOKS, ..Foes::default() };
        return;
    }
    let fair = keys.focus == Focus::Game && able(&me, now) && !away.is_away();
    let (player, at, speed, covered) = (me.id, me.body.at, flat(me.body.velocity).length(), me.fight.cover.is_some());
    let wanted = wanted.map_or(Wanted::default(), |w| *w);

    let bodies = all_cars(&cars);
    let people = everybody(&folk, &bodies, now);
    let scene = Scene { solids: &town.solids, people: &people, cars: &bodies };
    let side_of = |who: Entity| owners.get(who).ok().and_then(|o| Side::of(o.0));
    let chest = people.iter().find(|p| p.id == player).map_or(at + Vec3::Y, Someone::chest);
    let alive = |folk: &Folk, who: Entity| folk.get(who).is_ok_and(|p| p.dead.is_none());

    // Who is at it already.
    let mut works = std::mem::take(&mut foes.works);
    works.retain_mut(|w| {
        // Both began in the same moment: the smoke stays, the gas does not.
        let ready = folk.get(w.who).is_ok_and(|p| able(&p, now)) && !(smoke.0 && w.is_gas());
        // The last word before it goes: somebody may have walked up meanwhile.
        let due = now >= w.at;
        let safe = due
            && match &w.doing {
                Doing::Throw { ploy, to, .. } => {
                    let others = people.iter().filter(|s| s.id != player && s.id != w.who && alive(&folk, s.id));
                    rules::nobody_near(*to, ploy.danger, others.map(|s| (s.at, side_of(s.id) == Some(w.side))))
                }
                Doing::Stun { .. } => {
                    folk.get(w.who).is_ok_and(|p| lane(&scene, p.id, p.body.at, player, chest, rules::STUN_RANGE.1, &|id| alive(&folk, id)))
                }
            };
        let Ok(mut p) = folk.get_mut(w.who) else { return false };
        let here = p.body.at;
        let f = &mut *p.fight;
        if !ready {
            // The dead as well: medics may bring them round, and then they want their gun.
            w.done(f, now);
            return false;
        }
        (f.order, f.trigger) = (None, None);
        match &mut w.doing {
            Doing::Throw { ploy, from, velocity, to } => {
                *p.walk = Walk { face: Some(yaw_to(here, *to)), ..Walk::default() };
                if !due {
                    f.raised = (f.raised + dt / 0.25).min(1.0);
                    f.aim_at = Some(*to + Vec3::Y * 4.0);
                    if now >= w.at - SWINGS && f.wind.is_none() {
                        f.wind = Some(w.at);
                        out.sound("whoosh", here, 0.6);
                    }
                    return true;
                }
                if safe && (here + Vec3::Y * CHEST).distance(*from) < STAYS {
                    let launch = throw::Launch {
                        thing: ploy.thing,
                        at: *from,
                        velocity: *velocity,
                        by: w.who,
                        own: None,
                        harm: 0.0,
                        fuse: ploy.fuse,
                        mark: Some(*to),
                    };
                    out.launch.write(launch);
                    f.threw = now;
                }
                w.done(f, now);
                false
            }
            Doing::Stun { fired, still, up } => {
                *still = if speed < 1.0 { *still + f64::from(dt) } else { 0.0 };
                let over = if *fired { due } else { now > w.at + 1.0 || !fair || if *up { !high.0 } else { *still > rules::GIVES_IN } };
                if over {
                    w.done(f, now);
                    return false;
                }
                // They run on after the player with the arm out.
                p.walk.face = Some(yaw_to(here, at));
                f.raised = (f.raised + dt / 0.3).min(1.0);
                (f.aim_at, f.foe) = (Some(chest), Some(player));
                if !*fired && safe && now >= f.arms.ready_at {
                    f.order = Some(Order { target: chest, skill: 1.0, until: now, struck: false });
                    f.trigger = Some(true);
                    (*fired, w.at) = (true, now + 0.4);
                }
                true
            }
        }
    });
    foes.works = works;
    if !looks {
        return;
    }
    foes.look_at = now + LOOKS;

    // Who is there, and which side sees the player.
    foes.runs = if fair && speed > rules::RUNS { foes.runs.or(Some(now)) } else { None };
    let mut members: Vec<Member> = vec![];
    let mut sees = [wanted.stars > 0 && wanted.seen, false, false];
    let mut shoots = false;
    for p in folk.iter().filter(|p| !p.player && p.dead.is_none()) {
        let Some(side) = side_of(p.id) else { continue };
        let fights = p.fight.order.is_some_and(|o| now < o.until && flat(o.target - at).length() < 2.5);
        sees[side as usize] |= fights;
        shoots |= fights && side == Side::Police;
        let free = able(&p, now) && p.fight.arms.thrown().is_none() && foes.works.iter().all(|w| w.who != p.id);
        members.push(Member { id: p.id, side, at: p.body.at, free });
    }
    for (siege, sees) in foes.sieges.iter_mut().zip(sees) {
        siege.watch((sees && fair).then_some(at), now);
    }
    if !fair || members.is_empty() {
        return;
    }

    for side in SIDES {
        let ploy = side.ploy();
        let siege = &mut foes.sieges[side as usize];
        if smoke.0 && ploy.thing == Thing::Gas {
            continue;
        }
        if wanted.stars < ploy.stars || !siege.due(&ploy, now) || foes.works.iter().any(|w| w.side == side) {
            continue;
        }
        let to = siege.seen;
        let fits = |m: &&Member| {
            let far = flat(m.at - to).length();
            m.side == side && m.free && (ploy.range.0..ploy.range.1).contains(&far) && (m.at.y - to.y).abs() < 9.0
        };
        let count = members.iter().filter(fits).count();
        if count == 0 {
            continue;
        }
        let others = people.iter().filter(|s| s.id != player && alive(&folk, s.id));
        if !rules::nobody_near(to, ploy.danger, others.map(|s| (s.at, side_of(s.id) == Some(side)))) {
            continue;
        }
        let turn = siege.turn;
        siege.turn = turn.wrapping_add(1);
        let Some(who) = members.iter().filter(fits).nth(turn / STEEP.len() % count) else { continue };
        if ploy.hidden && !covered && scene.clear(&[who.id], who.at + Vec3::Y * CHEST, chest, Some(player)) {
            // They can see each other very well. The next one may not.
            siege.turn = turn - turn % STEEP.len() + STEEP.len();
            continue;
        }
        let ways = ploy.thing.ways();
        let level = flat(to - who.at).normalize_or(Vec2::Y);
        let from = throw::hand(&town.solids, who.at, level, ways.radius);
        let Some(velocity) = flight::lob(&town.solids, from, to, STEEP[turn % STEEP.len()], &ways, ploy.close) else { continue };
        let (Ok(mut p), Some(thing)) = (folk.get_mut(who.id), find(ploy.hand)) else { continue };
        let f = &mut *p.fight;
        let had = f.arms.held().map(|c| c.weapon.id);
        f.arms.give(thing, 1);
        f.arms.draw(Some(ploy.hand), now);
        (f.order, f.trigger, f.wind, f.raised) = (None, None, None, 0.0);
        let shout = ploy.shouts[usize::from(luck.0.unit() < 0.5)];
        say.write(Say { who: ploy.who.into(), text: shout.into(), seconds: 2.4, kind: Spoken::Warning });
        // No recording warns of a grenade: that is only read.
        let what = match side {
            Side::Police => Some(Cue::LastWarning),
            Side::Gang => Some(Cue::Threat),
            Side::Army => None,
        };
        if let Some(what) = what {
            utter.write(Utter { who: who.id, what });
        }
        out.sound("metal_light", who.at, 0.8);
        siege.done(&ploy, now, luck.0.unit());
        foes.works.push(Work { who: who.id, side, had, at: now + rules::WARNING, doing: Doing::Throw { ploy, from, velocity, to } });
    }

    // Running from an arrest, or out of reach.
    let runs = foes.runs.is_some_and(|t| now - t >= rules::RUNS_FOR);
    let up = high.0 && wanted.stars > 0;
    if !(up || wanted.stars == 1 && runs)
        || !wanted.seen
        || shoots
        || now < foes.stun_at
        || foes.works.iter().any(|w| w.side == Side::Police)
    {
        return;
    }
    let mut near: Vec<&Member> = members.iter().filter(|m| m.side == Side::Police && m.free).collect();
    near.sort_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)));
    if !up {
        // Whoever runs is the business of the nearest.
        near.truncate(1);
    }
    let sure = |m: &&Member| lane(&scene, m.id, m.at, player, chest, rules::STUN_RANGE.0, &|id| alive(&folk, id));
    let Some(who) = near.into_iter().find(sure) else { return };
    let (Ok(mut p), Some(taser)) = (folk.get_mut(who.id), find("taser")) else { return };
    let f = &mut *p.fight;
    let had = f.arms.held().map(|c| c.weapon.id);
    f.arms.give(taser, 2);
    f.arms.draw(Some("taser"), now);
    f.raised = 0.0;
    let text = if up { "Come down! Stunner!" } else { "Stop running! Stunner!" };
    say.write(Say { who: "Officer".into(), text: text.into(), seconds: rules::STUN_WARNING as f32, kind: Spoken::Force });
    utter.write(Utter { who: who.id, what: if up { Cue::LastWarning } else { Cue::Stop } });
    out.sound("weapon_draw", who.at, 0.8);
    foes.stun_at = now + rules::STUN_AGAIN;
    let doing = Doing::Stun { fired: false, still: 0.0, up };
    foes.works.push(Work { who: who.id, side: Side::Police, had, at: now + rules::STUN_WARNING, doing });
}

/// A free line from an officer to the player: near enough, nothing between, and nobody else beside it.
fn lane(scene: &Scene<Entity>, who: Entity, at: Vec3, player: Entity, chest: Vec3, range: f32, alive: &dyn Fn(Entity) -> bool) -> bool {
    let from = at + Vec3::Y * CHEST;
    let others = scene.people.iter().filter(|s| s.id != who && s.id != player && alive(s.id)).map(Someone::chest);
    from.distance(chest) < range && scene.clear(&[who], from, chest, Some(player)) && rules::free_lane(from, chest, others)
}

/// The player in the gas: coughs, sees badly, walks slowly and loses a little health, but never the last of it.
pub fn choke(
    clock: Res<Clock>,
    away: Res<trip::Away>,
    town: Res<Town>,
    clouds: Query<(&Body, &GasCloud), Without<Person>>,
    mut foes: ResMut<Foes>,
    mut shown: ResMut<Choked>,
    mut folk: Folk,
    mut out: Out,
) {
    if clouds.is_empty() && foes.choke <= 0.0 {
        shown.set_if_neq(Choked::default());
        return;
    }
    let (now, dt) = (clock.seconds, clock.dt);
    let Some(mut p) = folk.iter_mut().find(|p| p.player) else { return };
    let at = p.body.at;
    let clean = p.dead.is_some() || p.seated.is_some() || away.is_away();
    // Over a low wall, but not through a high one.
    let reaches = |cloud: Vec3| throw::open(&town.solids, cloud + Vec3::Y * EYES, at + Vec3::Y * EYES);
    let near = |b: &Body, g: &GasCloud| flat(b.at - at).length() < g.size && (-1.0..3.0).contains(&(at.y - b.at.y));
    let inside = !clean && clouds.iter().any(|(b, g)| near(b, g) && reaches(b.at));
    foes.choke = if clean { 0.0 } else { rules::choke(foes.choke, inside, dt) };
    let level = foes.choke;
    // In steps: the HUD draws everything anew for each.
    shown.set_if_neq(Choked((level * 5.0).ceil() / 5.0));
    if level <= 0.0 {
        return;
    }
    let health = rules::sting(p.health.now, level, dt);
    if health != p.health.now {
        p.health.now = health;
        p.fight.hurt_at = now;
    }
    p.walk.speed *= 1.0 - 0.3 * level;
    let t = now as f32;
    out.turn.write(TurnView { yaw: (t * 1.7).sin() * 0.11 * level * dt, pitch: (t * 2.3).sin() * 0.07 * level * dt });
    if level > 0.3 && (now >= foes.cough_at || foes.cough_at > now + 3.0) {
        foes.cough_at = now + 1.5 + f64::from(p.person.seed % 4) * 0.1;
        out.sound("cough", at + Vec3::Y * 1.6, 0.9);
    }
}

/// Tells the tactical team to keep its smoke.
pub fn gas_out(foes: Res<Foes>, flying: Query<&throw::Missile>, clouds: Query<(), With<GasCloud>>, mut out: ResMut<GasOut>) {
    let coming = foes.works.iter().any(Work::is_gas) || flying.iter().any(throw::Missile::is_gas);
    out.set_if_neq(GasOut(coming || !clouds.is_empty()));
}

/// Where the player should not be: what is about to be thrown there, and what flies or lies there.
pub fn mark(foes: Res<Foes>, flying: Query<&throw::Missile>, mut shown: ResMut<Incoming>) {
    if foes.works.is_empty() && flying.is_empty() {
        shown.set_if_neq(Incoming::default());
        return;
    }
    let planned = foes.works.iter().filter_map(|w| if let Doing::Throw { to, .. } = w.doing { Some(to) } else { None });
    let mut all = flying.iter().filter_map(throw::Missile::threat).chain(planned);
    shown.set_if_neq(Incoming(std::array::from_fn(|_| all.next())));
}
