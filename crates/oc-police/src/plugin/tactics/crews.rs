//! Special crews, who are nobody extra: one car of a hunt comes in plain paint, one from four stars on brings the tactical team. And
//! officers who help their wounded.

use super::Cloud;
use crate::{
    deals, flat, force, nav, officer,
    plugin::{Cop, Duty, Out, Police, Unit, boats::Aboard, officers},
    squad::{self, Drill, File},
    wants::{GasOut, Kneels, PlainClothes, Tactical},
    yaw_of,
};
use bevy::prelude::*;
use oc_contract::{Act, Body, Clock, Cue, Dead, Fx, Health, Seated, Town, Walk};

/// Model and paint of the plain car and of the team's.
const PLAIN: (&str, u32) = ("linden_saloon", 0x4A5058);
const PLAIN_FROM: u8 = 2;
const TEAM: (&str, u32) = ("halden_suv", 0x20242C);
/// The plain car gives itself away once its crew sees the suspect this near.
const SHOWS: f32 = 45.0;
/// Seconds between two looks for somebody who needs help, and how long one try may take.
const LOOKS: f64 = 0.5;
const TRIES: f64 = 16.0;
/// The team lines up for a way in only when it is this near.
const DOOR: f32 = 32.0;
/// One after the other through a door.
const APART: f64 = 0.8;
/// Farther than this from the player nobody sees the smoke rise.
const SEEN: f32 = 110.0;

#[derive(Clone, Copy, Debug)]
struct Aid {
    helper: Entity,
    wounded: Entity,
    began: f64,
    kneels: Option<f64>,
}

#[derive(Default)]
pub struct Crews {
    plain: Option<Entity>,
    shown: bool,
    team: Option<Entity>,
    drill: Drill,
    file: File,
    walkers: [nav::Walker; 4],
    smokes: u8,
    smoked: Option<f64>,
    aid: Option<Aid>,
    aid_at: f64,
    aid_walker: nav::Walker,
    /// Officers who had help, or are beyond it.
    helped: Vec<Entity>,
}
impl Crews {
    /// The plain car has not given itself away yet: no siren, no mark on the map.
    pub fn quiet(&self, car: Entity) -> bool {
        self.plain == Some(car) && !self.shown
    }
    /// The car of the tactical team, which only its own people work with.
    pub fn is_team(&self, car: Entity) -> bool {
        self.team == Some(car)
    }
    pub fn stand_down(&mut self) {
        // Help goes on when the hunt is over.
        let (helped, aid) = (std::mem::take(&mut self.helped), self.aid);
        *self = Crews { helped, aid, ..Crews::default() };
    }
}

/// The model and paint of a new car of the hunt, if it is not an ordinary one.
pub fn livery(commands: &mut Commands, p: &mut Police, car: Entity, duty: Duty) -> Option<(&'static str, u32)> {
    let (stars, sent) = (p.level.stars(), p.force.cars_sent());
    let crews = &mut p.tactics.crews;
    if duty != Duty::Respond {
        return None;
    }
    if stars >= squad::FROM_STARS && crews.team.is_none() {
        crews.team = Some(car);
        commands.entity(car).try_insert(Tactical);
        return Some(TEAM);
    }
    if stars >= PLAIN_FROM && sent > 0 && crews.plain.is_none() {
        crews.plain = Some(car);
        commands.entity(car).try_insert(PlainClothes::default());
        return Some(PLAIN);
    }
    None
}

/// The crews of those cars get their clothes.
pub fn dress(mut commands: Commands, police: Res<Police>, new: Query<(Entity, &Cop), Added<Cop>>) {
    let crews = &police.tactics.crews;
    for (who, cop) in &new {
        if crews.team == Some(cop.unit) {
            commands.entity(who).try_insert(Tactical);
        } else if crews.plain == Some(cop.unit) {
            commands.entity(who).try_insert(PlainClothes::default());
        }
    }
}

/// The plain car shows what it is once its crew has found the suspect, or gets out.
pub fn plain(mut police: ResMut<Police>, mut out: Out, mut cars: Query<(Entity, &Body, &Unit, &mut PlainClothes)>) {
    let p = &mut *police;
    for (car, body, unit, mut dress) in &mut cars {
        if dress.shown {
            continue;
        }
        if p.tactics.crews.plain != Some(car) {
            // A later hunt: everybody knows it by now.
            if unit.duty == Duty::Respond {
                dress.shown = true;
            }
            continue;
        }
        let Some(mark) = &p.mark else { continue };
        let found = unit.eye.knows && unit.eye.sees && body.at.distance(mark.at) < SHOWS;
        if found || unit.out {
            dress.shown = true;
            p.tactics.crews.shown = true;
            if found && p.level.stars() > 0 {
                out.order(if mark.car.is_some() { "Police! Pull over!" } else { "Police! Stay where you are!" });
                if let Some(who) = unit.crew.iter().find(|c| p.alive(**c)) {
                    out.voice(*who, Cue::Stop);
                }
            }
            out.noise("police_whistle", body.at);
        }
    }
}

/// The nearest officer with nothing better to do goes to a wounded one.
pub fn aid(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    mut police: ResMut<Police>,
    mut out: Out,
    mut cops: Query<(Entity, &Body, &Cop, &mut Walk, &mut Act, Option<&mut Health>, Has<Dead>, Has<Seated>), (Without<Aboard>, With<Cop>)>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let busy = p.arrest.map(|a| a.by);
    // Where soldiers fight nobody kneels down, and the police go away.
    let calm = |at: Vec3| !force::embattled(&p.fronts, flat(at));
    if let Some(mut aid) = p.tactics.crews.aid {
        let able = cops.get(aid.helper).is_ok_and(|c| !c.6 && !c.7 && now >= c.2.down_until && calm(c.1.at)) && busy != Some(aid.helper);
        let patient = cops.get(aid.wounded).ok().filter(|c| !c.7 && calm(c.1.at)).map(|c| (c.1.at, c.6));
        let done = aid.kneels.is_some_and(|t| now - t > deals::CARE);
        let Some((there, dead)) = patient.filter(|_| able && !done && now - aid.began < TRIES) else {
            if done && let Ok((.., Some(mut health), false, _)) = cops.get_mut(aid.wounded) {
                health.now = health.now.max(health.full * deals::BANDAGED);
            }
            if let Ok(mut helper) = commands.get_entity(aid.helper) {
                helper.try_remove::<Kneels>();
            }
            p.tactics.crews.aid = None;
            return;
        };
        if !dead
            && let Ok((_, body, _, mut walk, ..)) = cops.get_mut(aid.wounded)
            && aid.kneels.is_some()
        {
            // Stays where the help is.
            *walk = Walk { face: Some(body.yaw), ..Walk::default() };
        }
        let Ok((_, body, _, mut walk, mut act, ..)) = cops.get_mut(aid.helper) else { return };
        let to = flat(there) - flat(body.at);
        if to.length() > 1.4 && aid.kneels.is_none() {
            let cars = officers::outlines(&p.cars);
            let way = p.tactics.crews.aid_walker.way(&town.solids, &cars, body.at, flat(there), now, clock.dt, &mut 1);
            (*walk, *act) = (Walk { way, speed: officer::RUN, ..Walk::default() }, Act::Move);
        } else {
            if aid.kneels.is_none() {
                aid.kneels = Some(now);
                commands.entity(aid.helper).try_insert(Kneels);
            }
            (*walk, *act) = (Walk { face: Some(yaw_of(to)), ..Walk::default() }, Act::Talk);
        }
        p.tactics.crews.aid = Some(aid);
        return;
    }
    if now < p.tactics.crews.aid_at {
        return;
    }
    p.tactics.crews.aid_at = now + LOOKS;
    let helped = &mut p.tactics.crews.helped;
    helped.retain(|h| cops.contains(*h));
    let hurt = cops.iter().find(|c| {
        let weak = c.5.is_some_and(|h| h.now < h.full * deals::HURT);
        !c.7 && (c.6 || weak) && calm(c.1.at) && !helped.contains(&c.0)
    });
    let Some((wounded, there, dead)) = hurt.map(|c| (c.0, flat(c.1.at), c.6)) else { return };
    if dead {
        helped.push(wounded);
        out.radio("Officer down. Send an ambulance.");
    }
    // Nobody turns their back on somebody armed in front of them.
    let threat = p.mark.as_ref().is_some_and(|m| m.armed && !m.gave_up && !m.dead);
    let free = cops.iter().filter(|c| {
        let faces = threat && c.2.eye.sees && p.level.stars() > 0;
        c.0 != wounded && !c.6 && !c.7 && !faces && calm(c.1.at) && Some(c.0) != busy && now >= c.2.down_until
    });
    let free: Vec<(Entity, Vec2)> = free.map(|c| (c.0, flat(c.1.at))).collect();
    let places: Vec<Vec2> = free.iter().map(|f| f.1).collect();
    if let Some(i) = deals::helper(there, &places) {
        if !dead {
            helped.push(wounded);
        }
        p.tactics.crews.aid = Some(Aid { helper: free[i].0, wounded, began: now, kneels: None });
    }
}

/// The tactical team on foot: in line, beside the way in, through the smoke, inside.
pub fn team(
    clock: Res<Clock>,
    town: Res<Town>,
    gas: Res<GasOut>,
    mut police: ResMut<Police>,
    mut out: Out,
    units: Query<&Unit, With<Tactical>>,
    mut cops: Query<(Entity, &Body, &Cop, &mut Walk, &mut Act), (With<Tactical>, Without<Dead>, Without<Seated>)>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let here = p.mark.as_ref().map(|m| m.at);
    for c in p.tactics.clouds.iter_mut().filter(|c| c.from <= now && c.puff <= now) {
        if here.is_none_or(|h| h.distance(c.at) > SEEN) {
            c.puff = now + 1.0;
            continue;
        }
        // Nobody sees through it from the first moment on, so it has to look like that.
        let mut puffs = 1;
        if c.puffs == 0 {
            out.noise("smoke", c.at);
            puffs = squad::AT_ONCE;
        }
        for n in c.puffs..c.puffs + puffs {
            out.fx(Fx::Smoke, c.at + squad::puff(n, c.size), Vec3::Y * 0.35, 0.78);
        }
        c.puffs += puffs;
        // What is in the air when it is over stays for some seconds and gets thinner by itself.
        c.puff = now + if c.until - now > 1.0 { squad::PUFFS } else { 0.3 };
    }
    let Some(car) = p.tactics.crews.team else { return };
    if units.get(car).is_ok_and(|u| !u.out || u.duty != Duty::Respond) || p.level.stars() == 0 || p.busted.is_some() {
        p.tactics.crews.drill = Drill::Line;
        return;
    }
    let fronts = &p.fronts;
    let mine = cops.iter().filter(|c| c.2.unit == car && now >= c.2.down_until && p.arrest.is_none_or(|a| a.by != c.0));
    let mine = mine.filter(|c| !force::embattled(fronts, flat(c.1.at)));
    let mut team: Vec<(u32, Entity, Vec3, bool)> = mine.map(|c| (c.2.number, c.0, c.1.at, c.2.eye.sees)).collect();
    team.sort_by_key(|c| c.0);
    team.truncate(4);
    let Some(first) = team.first().map(|c| c.2) else { return };
    let sees = team.iter().any(|c| c.3);
    let armed = p.mark.as_ref().is_some_and(|m| m.armed && !m.gave_up && m.car.is_none()) && (p.hostile || now - p.shot_at < 8.0);
    let last = p.level.last_known();
    let (level, tactics) = (&p.level, &mut p.tactics);
    let (rooms, crews, clouds) = (&tactics.rooms, &mut tactics.crews, &mut tactics.clouds);
    let mut throw = |at: Vec3, out: &mut Out| {
        clouds.push(Cloud { at, size: squad::SIZE, from: now + squad::FUSE, until: now + squad::LASTS, puff: 0.0, puffs: 0 });
        out.noise("whoosh", first + Vec3::Y);
    };
    crews.file.leads(flat(first));
    if let Some(mark) = here
        && level.identified()
        && !gas.0
        && squad::smokes(squad::SMOKES - crews.smokes, crews.smoked, now, first.distance(mark), armed, sees)
    {
        (crews.smokes, crews.smoked) = (crews.smokes + 1, Some(now));
        throw(first.lerp(mark, 0.45), &mut out);
        out.shout("Smoke! Move up!");
    }
    let room = last.and_then(|l| rooms.iter().find(|r| flat(r.at).distance(flat(l)) < r.radius && !r.doors.is_empty()));
    let room = room.filter(|r| !force::embattled(fronts, flat(r.at)));
    if sees {
        // From here on each does what every officer does.
        crews.drill = if room.is_some() { Drill::Inside } else { Drill::Line };
        return;
    }
    let from = flat(first);
    let gap = |d: &Vec3| flat(*d).distance(from) + (d.y - first.y).abs() * 4.0;
    let nearest = room.and_then(|r| (0..r.doors.len()).min_by(|a, b| gap(&r.doors[*a]).total_cmp(&gap(&r.doors[*b]))));
    let nearest = nearest.filter(|i| crews.drill != Drill::Line || room.is_some_and(|r| gap(&r.doors[*i]) < DOOR));
    let middle = room.map_or(from, |r| flat(r.at));
    if crews.drill == Drill::Line && room.is_some_and(|r| from.distance(middle) < r.radius * 0.5) {
        crews.drill = Drill::Inside;
    }
    let door = match crews.drill {
        Drill::Stack { door, .. } | Drill::Ready { door, .. } | Drill::Enter { door, .. } => Some(door),
        _ => nearest,
    };
    let door = door.and_then(|i| room?.doors.get(i)).copied().unwrap_or(first);
    let inward = (middle - flat(door)).normalize_or(Vec2::Y);
    let place = |k: usize| squad::stack(flat(door), middle, from, k);
    let cars = officers::outlines(&p.cars);
    let there = team.iter().enumerate().all(|(k, c)| flat(c.2).distance(place(k)) < 1.1);
    let through = (from - flat(door)).dot(inward) > 1.5;
    let next = crews.drill.step(nearest, there, through, now);
    match (crews.drill, next) {
        // Without any smoke left they go in all the same, and also when there is gas.
        (Drill::Stack { .. }, Drill::Ready { .. }) if from.distance(flat(door)) < 12.0 && !gas.0 && crews.smokes < squad::SMOKES => {
            crews.smokes += 1;
            let at = flat(door) + inward * 4.0;
            throw(Vec3::new(at.x, door.y, at.y), &mut out);
            out.shout("Smoke in!");
        }
        (Drill::Ready { .. }, Drill::Enter { .. }) => out.shout("Go, go, go!"),
        _ => {}
    }
    crews.drill = next;
    for (k, (_, who, at, _)) in team.iter().enumerate() {
        let Ok((_, body, _, mut walk, mut act)) = cops.get_mut(*who) else { continue };
        let at = flat(*at);
        let (goal, speed) = match next {
            Drill::Line if k > 0 => {
                let goal = crews.file.place(from, k);
                let far = goal.distance(at);
                if far > 7.0 {
                    continue;
                }
                let way = if far > 0.4 { (goal - at).normalize_or_zero() } else { Vec2::ZERO };
                *walk = Walk { way, speed: (far * 1.6).clamp(1.2, officer::RUN), ..Walk::default() };
                continue;
            }
            Drill::Line | Drill::Inside => continue,
            Drill::Stack { .. } | Drill::Ready { .. } => (place(k), if at.distance(place(k)) > 6.0 { officer::RUN } else { 2.4 }),
            Drill::Enter { since, .. } if now - since < APART * k as f64 => (place(k), 2.4),
            Drill::Enter { .. } => (flat(door) + inward * (6.0 - k as f32), 3.0),
        };
        if at.distance(goal) > 0.6 {
            let way = crews.walkers[k].way(&town.solids, &cars, body.at, goal, now, clock.dt, &mut 1);
            (*walk, *act) = (Walk { way, speed, ..Walk::default() }, Act::Move);
        } else {
            // Ready, with the back to the wall.
            (*walk, *act) = (Walk { face: Some(yaw_of(flat(door) + inward * 3.0 - at)), ..Walk::default() }, Act::Aim(0.0));
        }
    }
}
