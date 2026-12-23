//! Joins the rules to the game. People and cars exist only near the player; what lasts is in the [`Ledger`].

mod boxes;
mod corners;
mod hands;
mod news;
mod street;
#[cfg(test)]
mod tests;

use crate::{
    dice::Dice,
    groups::{GROUPS, Group},
    layout::{LAYOUTS, Layout},
    mind::{Guard, News, Pose, Scene, Squad},
    nav::Nav,
    sense::{self, Noise, NoiseKind, Prey, clear, daylight, flat},
    stash::{self, Ledger, Morning},
    turf::Deed,
    wants::*,
};
use bevy::{ecs::system::SystemParam, prelude::*, tasks::AsyncComputeTaskPool};
use oc_city::collide::World as Solids;
use oc_contract::*;
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

/// The owner of our people and cars.
pub(crate) const US: &str = "hideouts";
/// The guards think this often, however fast the pictures come.
const TICK: f32 = 1.0 / 30.0;
/// Metres from the fence: the ground is looked at, the guards come, and everybody goes.
const NEAR: (f32, f32, f32) = (170.0, 130.0, 190.0);
/// Metres outside the fence, and seconds out there, until a visit is over.
const OUT: (f32, f64) = (6.0, 2.0);

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct HideoutsPlugin;
impl Plugin for HideoutsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Reserve>().add_message::<Reserved>().add_message::<Unreserve>().add_message::<PlaceThing>();
        app.add_message::<SetAlarm>().add_message::<HideoutNews>().add_message::<Blocks>().add_message::<Sleep>();
        app.add_message::<SetTruce>().add_message::<Rumour>().add_message::<LayBoat>();
        app.add_message::<Utter>().add_message::<Haul>().init_resource::<Boxes>();
        app.init_resource::<Gangs>().init_resource::<Lamps>().init_resource::<Noticed>().insert_resource(news::list());
        app.init_resource::<Smokes>().init_resource::<Disguise>();
        app.add_message::<Hint>().add_message::<TakeWeapon>().init_resource::<Grounds>().init_resource::<Work>();
        let think = (tend, listen, hands::hands, hands::buyers, street::rides, squads, street::hunt, corners::corners).chain();
        app.add_systems(Update, think.in_set(Hands).in_set(Phase::Think).run_if(resource_exists::<Town>));
        app.add_systems(Update, hands::burden.after(Phase::Think).before(Phase::Move));
        let react = (news::falls, corners::blows, news::cars, news::missions, news::saves, news::tell).chain();
        app.add_systems(Update, react.in_set(Phase::React).run_if(resource_exists::<Town>));
        app.add_systems(Update, boxes::haul.in_set(Phase::React).after(news::saves).run_if(resource_exists::<Town>));
    }
}

/// The ground of hideouts, found out beforehand, by their ids. For machines where doing it in the game stops everything for
/// seconds: insert it before the city is there. What is missing here is found out as always.
#[derive(Resource, Default)]
pub struct Walks(pub HashMap<String, Arc<OnceLock<Nav>>>);
impl Walks {
    /// Of all hideouts whose walls stand.
    pub fn find(world: &Solids) -> Vec<(&'static str, Nav)> {
        let there = LAYOUTS.iter().filter(|l| built(world, l));
        there
            .map(|l| {
                let mut nav = Nav::new(l, world);
                nav.grow(world, usize::MAX);
                (l.id, nav)
            })
            .collect()
    }
}

/// One of our people.
#[derive(Clone, Copy, Debug)]
struct Soul {
    entity: Entity,
    made: f64,
    weapon: &'static str,
    armed: bool,
    /// When combat was last asked to let this one sleep on.
    slept: f64,
}

#[derive(Clone, Debug, Default)]
struct Visit {
    /// Last inside, or last hurt somebody there.
    last: f64,
    entered: bool,
    known: stash::Visit,
}

struct Thing {
    by: String,
    key: String,
    name: String,
    at: Vec3,
}

/// A car with more people.
struct Ride {
    /// Not before this.
    at: f64,
    car: Option<Entity>,
    /// The first of its people among the souls.
    first: usize,
    leg: usize,
    asked: f64,
    held_up: f32,
    out: bool,
}

#[derive(Default)]
struct Site {
    nav: Option<Arc<OnceLock<Nav>>>,
    squad: Option<Squad>,
    /// In the order of the squad's guards.
    souls: Vec<Soul>,
    visit: Option<Visit>,
    reserved_by: String,
    things: Vec<Thing>,
    hostile_until: f64,
    /// The player is a guest here.
    truce: bool,
    /// So it is without any mission, as in a building of his own: it holds again when a mission is over.
    lasting: bool,
    key_car: Option<Entity>,
    ride: Option<Ride>,
    /// Loot was taken or put there: draw it anew.
    stale: bool,
    lights_out: bool,
    /// Howls while the alarm runs.
    klaxons: Vec<Entity>,
}

/// A box of goods on its way to a buyer.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Load {
    name: &'static str,
    worth: i64,
}

/// All that this crate keeps.
#[derive(Resource)]
pub(crate) struct Gangs {
    ledger: Ledger,
    sites: Vec<Site>,
    carried: Option<Load>,
    /// In the player's cars.
    stowed: Vec<(Entity, Load)>,
    /// Put down somewhere.
    loose: Vec<(u32, Vec3, Load)>,
    boxes: u32,
    dragged: Option<Entity>,
    hold: (Option<hands::Target>, f32),
    /// Stones in the air: when and where they land.
    stones: Vec<(f64, Vec3)>,
    called_at: f64,
    stepped_at: f64,
    noises: Vec<Noise>,
    told: Vec<(usize, What)>,
    mornings: Vec<Morning>,
    hunt: Option<street::Hunt>,
    turf: corners::Turf,
    dice: Dice,
    tick: f32,
}
impl Default for Gangs {
    fn default() -> Gangs {
        Gangs {
            ledger: Ledger::default(),
            sites: LAYOUTS.iter().map(|_| Site::default()).collect(),
            carried: None,
            stowed: Vec::new(),
            loose: Vec::new(),
            boxes: 0,
            dragged: None,
            hold: (None, 0.0),
            stones: Vec::new(),
            called_at: 0.0,
            stepped_at: 0.0,
            noises: Vec::new(),
            told: Vec::new(),
            mornings: Vec::new(),
            hunt: None,
            turf: corners::Turf::default(),
            dice: Dice(0x1de0),
            tick: 0.0,
        }
    }
}

type Me = (Entity, &'static Body, Option<&'static Seated>, Has<Dead>);

/// What is so now.
#[derive(SystemParam)]
pub(crate) struct Around<'w, 's> {
    town: Res<'w, Town>,
    walks: Option<Res<'w, Walks>>,
    smokes: Res<'w, Smokes>,
    disguise: Res<'w, Disguise>,
    clock: Res<'w, Clock>,
    weather: Option<Res<'w, Weather>>,
    pressed: Res<'w, Pressed>,
    held: Res<'w, Held>,
    view: Res<'w, View>,
    goal: Option<Res<'w, Goal>>,
    wanted: Option<Res<'w, Wanted>>,
    plenty: Option<Res<'w, Plenty>>,
    me: Query<'w, 's, Me, With<Player>>,
    /// The lamp on the player's gun burns.
    shines: Query<'w, 's, (), (With<Player>, With<Shines>)>,
}
impl Around<'_, '_> {
    fn day(&self) -> f32 {
        daylight(self.clock.hour, self.weather.as_ref().map_or(0.0, |w| w.cloud))
    }
    fn solids(&self) -> &Solids {
        &self.town.solids
    }
    fn free(&self) -> bool {
        self.pressed.focus == Focus::Game && self.clock.dt > 0.0
    }
    /// How many people the city may have.
    fn plenty(&self) -> Plenty {
        self.plenty.as_deref().copied().unwrap_or_default()
    }
    /// The player looks elsewhere, or something is in between.
    fn hidden(&self, at: Vec3) -> bool {
        let d = at + Vec3::Y - self.view.eye;
        d.dot(self.view.forward) < 0.0 || d.length() > 120.0 || !clear(self.solids(), self.view.eye, at + Vec3::Y)
    }
}

/// Everything we ask of others.
#[derive(SystemParam)]
pub(crate) struct Out<'w, 's> {
    commands: Commands<'w, 's>,
    person: MessageWriter<'w, MakePerson>,
    car: MessageWriter<'w, MakeCar>,
    release: MessageWriter<'w, Release>,
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    teleport: MessageWriter<'w, Teleport>,
    weapon: MessageWriter<'w, GiveWeapon>,
    attack: MessageWriter<'w, Attack>,
    sleep: MessageWriter<'w, Sleep>,
    pay: MessageWriter<'w, Pay>,
    notice: MessageWriter<'w, Notice>,
    say: MessageWriter<'w, Say>,
    utter: MessageWriter<'w, Utter>,
    sound: MessageWriter<'w, PlaySound>,
    blocks: MessageWriter<'w, Blocks>,
    rumour: MessageWriter<'w, Rumour>,
    boat: MessageWriter<'w, LayBoat>,
    hint: MessageWriter<'w, Hint>,
    back: MessageWriter<'w, TakeWeapon>,
}
impl Out<'_, '_> {
    fn person(&mut self, group: &Group, weapon: &'static str, seed: u32, at: Vec3, yaw: f32, now: f64) -> Soul {
        let entity = self.commands.spawn(Uniform { top: group.top, legs: group.legs, hat: group.hat }).id();
        self.person.write(MakePerson { entity, owner: US, role: Role::Criminal, seed, at, yaw });
        Soul { entity, made: now, weapon, armed: false, slept: 0.0 }
    }
    fn arm(&mut self, soul: &mut Soul) {
        if !soul.armed {
            soul.armed = true;
            let rounds = if gun(soul.weapon) { 90 } else { 1 };
            self.weapon.write(GiveWeapon { who: soul.entity, weapon: soul.weapon.into(), rounds });
        }
    }
    fn notice(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: false });
    }
    /// What came of something the player just did.
    fn answer(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: true });
    }
    /// One of a group says something, if there is anything to say.
    fn speak(&mut self, group: usize, text: Option<&str>, kind: Spoken) {
        if let Some(text) = text {
            self.say.write(Say { who: GROUPS[group].name.into(), text: text.into(), seconds: 2.8, kind });
        }
    }
    /// Whose voice the words beside it have.
    fn voice(&mut self, who: Option<Entity>, what: Cue) {
        if let Some(who) = who {
            self.utter.write(Utter { who, what });
        }
    }
    /// How to get along with those at the corners. The HUD shows it once.
    fn lesson(&mut self) {
        let text = "Weapons away at a group's corner. {interact}: ask for work.".into();
        self.hint.write(Hint { id: "street-groups".into(), title: "Street groups".into(), text });
    }
    /// One of ours walks on as anybody does, without a weapon.
    fn part(&mut self, soul: &Soul) {
        if soul.armed {
            self.back.write(TakeWeapon { who: soul.entity, weapon: soul.weapon });
        }
        self.release.write(Release { entity: soul.entity, to: corners::PEOPLE });
    }
    fn sound(&mut self, name: &str, at: Vec3, volume: f32) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume, pitch: 1.0 });
    }
    fn pay(&mut self, amount: i64, why: impl Into<String>) {
        if amount != 0 {
            self.pay.write(Pay { amount, why: why.into() });
        }
    }
    fn draw_loot(&mut self, l: &Layout, site: &Site, ledger: &mut Ledger) {
        let taken = &ledger.of(l.id).taken;
        let gone = |id: &str| taken.iter().any(|t| t == id);
        let mut blocks = l.loot_blocks(gone);
        blocks.extend(site.things.iter().map(|t| crate::build::Block {
            centre: t.at + Vec3::Y * 0.14,
            size: Vec3::new(0.42, 0.28, 0.16),
            yaw: 0.6,
            colour: 0xd8a93a,
            solid: false,
        }));
        self.blocks.write(Blocks { key: format!("hideouts/{}/loot", l.id), blocks });
        self.blocks.write(Blocks { key: format!("hideouts/{}/safe", l.id), blocks: l.safe_blocks(gone("safe")) });
    }
}

fn gun(weapon: &str) -> bool {
    oc_contract::Hands::of(weapon).is_gun()
}

impl Site {
    fn nav(&self) -> Option<&Nav> {
        self.nav.as_ref()?.get().filter(|n| !n.nodes.is_empty())
    }
    /// The player is a guest from now on, and all that was is forgotten.
    fn make_peace(&mut self) {
        (self.truce, self.hostile_until) = (true, 0.0);
        if let Some(squad) = &mut self.squad {
            squad.calm(&mut Vec::new());
            // Who lies there from before is no reason for a new alarm.
            squad.guards.iter_mut().filter_map(|g| g.down.as_mut()).for_each(|d| d.found = true);
        }
    }
    /// No guest behaves like this.
    fn fall_out(&mut self) {
        (self.truce, self.lasting) = (false, false);
    }
    fn open(&mut self, now: f64) -> &mut Visit {
        self.visit.get_or_insert_with(|| Visit { last: now, ..default() })
    }
    /// Which guard an entity is.
    fn who(&self, entity: Entity) -> Option<usize> {
        self.souls.iter().position(|s| s.entity == entity)
    }

    fn muster(&mut self, i: usize, ledger: &mut Ledger, now: f64, out: &mut Out) {
        let l = &LAYOUTS[i];
        let r = ledger.of(l.id);
        let seed = i as u32 * 977 + r.robbed * 31;
        let mut guards = Vec::new();
        for p in r.posts(l) {
            let post = &l.guards[p];
            let k = (seed as usize + p) % post.stops.len();
            let (at, yaw) = (post.stops[k].at, post.stops[k].yaw);
            guards.push(Guard::new(Some(p), gun(post.weapon), post.boss, at, yaw).from_stop(k));
            self.souls.push(out.person(l.group, post.weapon, seed + p as u32 * 7 + 1, at, yaw, now));
        }
        self.squad = Some(Squad::new(guards, u64::from(seed) + 5));
        let key = l.loot.iter().find(|x| x.what == crate::layout::What::Key);
        if let (Some(key), Some((at, yaw))) = (key, l.key_car)
            && !r.taken.iter().any(|t| t == key.id)
            && self.key_car.is_none()
        {
            let entity = out.commands.spawn_empty().id();
            let (model, keeper, motion) = (key.name.to_string(), Keeper::Nobody, Motion::Still);
            out.car.write(MakeCar { entity, owner: US, model, paint: 0x9a3b32, keeper, at, yaw, motion });
            self.key_car = Some(entity);
        }
    }

    /// Everybody goes. Only for a place that nobody looks at.
    fn disband(&mut self, out: &mut Out) {
        for s in self.souls.drain(..) {
            out.commands.entity(s.entity).try_despawn();
        }
        let ride = self.ride.take().and_then(|r| r.car);
        for it in ride.into_iter().chain(self.key_car.take()).chain(self.klaxons.drain(..)) {
            out.commands.entity(it).try_despawn();
        }
        (self.squad, self.visit, self.lights_out, self.hostile_until) = (None, None, false, 0.0);
    }
}

/// Whether core has put our walls there.
fn built(world: &Solids, l: &Layout) -> bool {
    l.blocks.iter().take(3).all(|b| {
        let top = b.centre.y + b.size.y / 2.0;
        world.ground(Vec2::new(b.centre.x, b.centre.z), top + 0.05, 0.0) > top - 0.05
    })
}

/// Who is where: the ground, the guards, the visit, and what a new day brings.
fn tend(mut gangs: ResMut<Gangs>, a: Around, mut out: Out) {
    let g = &mut *gangs;
    let now = a.clock.seconds;
    if a.town.is_changed() {
        for (i, l) in LAYOUTS.iter().enumerate() {
            out.blocks.write(Blocks { key: format!("hideouts/{}", l.id), blocks: l.blocks.clone() });
            (g.sites[i].nav, g.sites[i].stale) = (None, true);
        }
        corners::walls(&mut out);
        g.turf.stale = u16::MAX;
        if g.ledger == Ledger::default() {
            g.ledger.day = a.clock.day;
        }
    }
    let Ok((_, body, _, dead)) = a.me.single() else { return };
    if a.clock.day != g.ledger.day {
        let days = a.clock.day.saturating_sub(g.ledger.day).min(10);
        let sites = &g.sites;
        let kept = |id: &str| Layout::find(id).is_none_or(|i| sites[i].squad.is_some() || !sites[i].reserved_by.is_empty());
        let news = g.ledger.mornings(&LAYOUTS, a.clock.day, kept, &mut g.dice);
        // One of a kind is enough.
        for n in news {
            if !g.mornings.iter().any(|m| std::mem::discriminant(m) == std::mem::discriminant(&n)) {
                g.mornings.push(n);
            }
        }
        g.sites.iter_mut().for_each(|s| s.stale = true);
        g.turf.morning();
        for _ in 0..days {
            let mut dice = g.turf.dice;
            let change = g.ledger.streets.morning(|i| g.turf.kept(i), &mut dice);
            g.turf.dice = dice;
            g.turf.changed.extend(change);
        }
    }
    for (i, l) in LAYOUTS.iter().enumerate() {
        let site = &mut g.sites[i];
        if std::mem::take(&mut site.stale) {
            out.draw_loot(l, site, &mut g.ledger);
        }
        let away = l.away(body.at);
        let inside = l.holds(body.at, 0.0) && !dead;
        if site.nav.is_none() && away < NEAR.0 && built(a.solids(), l) {
            if let Some(known) = a.walks.as_ref().and_then(|w| w.0.get(l.id)) {
                site.nav = Some(known.clone());
            } else {
                let (nav, world) = (Arc::new(OnceLock::new()), a.town.solids.clone());
                site.nav = Some(nav.clone());
                let work = async move {
                    let mut n = Nav::new(l, &world);
                    n.grow(&world, usize::MAX);
                    drop(nav.set(n));
                };
                AsyncComputeTaskPool::get().spawn(work).detach();
            }
        }
        if site.squad.is_none() && away < NEAR.1 && site.nav().is_some() {
            site.muster(i, &mut g.ledger, now, &mut out);
        } else if site.squad.is_some() && away > NEAR.2 && site.visit.is_none() {
            site.disband(&mut out);
        }

        if !g.ledger.of(l.id).known {
            let eye = body.at + Vec3::Y * 1.6;
            let seen = |p: Vec3| p.distance(eye) < 40.0 && clear(a.solids(), eye, p);
            if inside || away < 25.0 && l.ways.iter().any(|w| seen(w.1 + Vec3::Y * 1.5)) {
                g.ledger.of(l.id).known = true;
                g.told.push((i, What::Discovered));
                out.notice(l.group.found_at(l.name));
            }
        }

        if inside {
            let visit = site.open(now);
            visit.last = visit.last.max(now);
            if !std::mem::replace(&mut visit.entered, true) {
                g.told.push((i, What::Entered));
            }
        }
        // On a roof the way down is out as well.
        let out_there = away > OUT.0 || !l.holds(body.at, OUT.0);
        if site.visit.as_ref().is_some_and(|v| dead || out_there && now > v.last + OUT.1) {
            let bonus = leave(site, i, &mut g.ledger, a.clock.day, &mut g.told, !dead);
            if bonus > 0 && !dead {
                out.pay(bonus, "Nobody saw you");
                out.notice(format!("NOBODY SAW YOU   +${bonus}"));
            }
        }
    }
}

/// The visit is over. Gives the reward.
fn leave(site: &mut Site, i: usize, ledger: &mut Ledger, day: u32, told: &mut Vec<(usize, What)>, alive: bool) -> i64 {
    let Some(visit) = site.visit.take() else { return 0 };
    let (l, v) = (&LAYOUTS[i], visit.known);
    let bonus = ledger.leave(l, &v, day);
    let deed = if v.safe || v.worth > 0 { Some(Deed::Robbed(v.seen || v.alarm)) } else { (v.dead > 0).then_some(Deed::Killed) };
    if let Some(deed) = deed {
        ledger.streets.did(l.group.index(), deed);
    }
    let r = ledger.of(l.id);
    if let Some(squad) = &site.squad {
        // The dead stay away until it fills up again; who only slept is missed after a robbery.
        let robbed = v.safe || v.cleared;
        let missing = squad.guards.iter().filter(|g| g.down.is_some_and(|d| d.dead || robbed)).filter_map(|g| g.post);
        for p in missing.map(|p| p as u8) {
            if !r.empty.contains(&p) {
                r.empty.push(p);
            }
        }
        if !r.empty.is_empty() && r.back_on.is_none() {
            // Nothing is missing but the people, so others come tomorrow.
            r.back_on = Some(day + 1);
        }
    }
    told.push((i, What::Left { unseen: !v.seen && !v.alarm, cleared: v.cleared, looted: v.safe || v.worth > 0, alive }));
    bonus
}

/// What there is to hear.
fn listen(mut gangs: ResMut<Gangs>, a: Around, mut alarms: MessageReader<Alarm>) {
    let g = &mut *gangs;
    let now = a.clock.seconds;
    for n in alarms.read() {
        let kind = match n.kind {
            AlarmKind::Gunshot | AlarmKind::Blast => NoiseKind::Shot,
            AlarmKind::Fight => NoiseKind::Fight,
            AlarmKind::Crash => NoiseKind::Crash,
            AlarmKind::Horn => NoiseKind::Thud,
            _ => continue,
        };
        if n.by.is_none_or(|by| g.sites.iter().all(|s| s.who(by).is_none())) {
            g.noises.push(Noise { at: n.at, kind, reach: n.reach });
        }
    }
    let noises = &mut g.noises;
    g.stones.retain(|&(when, at)| {
        if now >= when {
            noises.push(Noise { at, kind: NoiseKind::Thud, reach: 11.0 });
        }
        now < when
    });
    let Ok((_, body, seated, dead)) = a.me.single() else { return };
    if seated.is_none() && !dead && now > g.stepped_at + 0.4 {
        g.stepped_at = now;
        let rain = a.weather.as_ref().map_or(0.0, |w| w.rain);
        let reach = sense::steps(flat(body.velocity).length(), a.pressed.is(Action::Crouch), rain);
        if reach > 0.0 && LAYOUTS.iter().any(|l| l.holds(body.at, 1.0)) {
            g.noises.push(Noise { at: body.at, kind: NoiseKind::Step, reach });
        }
    }
}

type Folk = (&'static Body, &'static mut Walk, &'static mut Act, Has<Dead>, Has<Seated>);

/// The guards think, and what they want goes to their legs and hands.
fn squads(mut gangs: ResMut<Gangs>, a: Around, mut folk: Query<Folk, (With<Uniform>, Without<Player>)>, mut out: Out) {
    let g = &mut *gangs;
    let now = a.clock.seconds;
    let me = a.me.single().ok();
    let armed = !a.held.weapon.is_empty();
    g.tick = (g.tick + a.clock.dt).min(3.0 * TICK);
    let ticks = (g.tick / TICK) as u32;
    g.tick -= ticks as f32 * TICK;
    let noises = if ticks > 0 { std::mem::take(&mut g.noises) } else { Vec::new() };
    let day = a.day();
    for (i, l) in LAYOUTS.iter().enumerate() {
        let site = &mut g.sites[i];
        let Some(mut squad) = site.squad.take() else { continue };
        let out_of_car = site.ride.as_ref().is_none_or(|r| r.out);
        for (k, soul) in site.souls.iter_mut().enumerate() {
            match folk.get(soul.entity) {
                Ok((body, .., dead, seated)) => {
                    out.arm(soul);
                    (squad.guards[k].at, squad.guards[k].yaw) = (body.at, body.yaw);
                    if squad.guards[k].away && out_of_car && !seated {
                        squad.arrived(k, now);
                    }
                    if dead && squad.guards[k].down.is_none_or(|d| !d.dead) {
                        squad.fell(k, true, now);
                    }
                }
                // Gone from the world, whoever did that.
                Err(_) if now > soul.made + 1.0 && squad.guards[k].down.is_none() => squad.fell(k, true, now),
                Err(_) => {}
            }
        }

        let mut news = Vec::new();
        if let Some(nav) = site.nav()
            && let Some((_, body, seated, dead)) = me
        {
            let light = match squad.lights_out {
                _ if !a.shines.is_empty() => 1.0,
                true => day,
                false => sense::light_at(a.solids(), &l.bulbs, day, body.at),
            };
            // One of their own in the half-dark, until somebody looks twice.
            let calm = !squad.alarm && !armed && now >= site.hostile_until;
            let like = a.disguise.0.filter(|d| calm && d.0 == l.group.id).map_or(0.0, |d| d.1);
            let light = light * (1.0 - 0.75 * like.clamp(0.0, 1.0));
            let (speed, crouched) = (flat(body.velocity).length(), a.pressed.is(Action::Crouch) && seated.is_none());
            let prey = Prey { at: body.at, speed, crouched, in_car: seated.is_some(), light };
            let mut scene = Scene {
                world: a.solids(),
                nav,
                layout: l,
                now,
                dt: TICK,
                prey: (!dead && !site.truce).then_some(prey),
                hostile: now < site.hostile_until || armed && l.holds(body.at, 0.0),
                fog: a.weather.as_ref().map_or(0.0, |w| w.fog),
                smokes: &a.smokes.0,
            };
            noises.iter().filter(|_| !site.truce).for_each(|n| squad.hear(&scene, n, &mut news));
            for t in (0..ticks).rev() {
                scene.now = now - f64::from(t as f32 * TICK);
                squad.think(&scene, &mut news);
            }
        }

        for n in news {
            match n {
                News::Seen => {
                    site.open(now).known.seen = true;
                    g.told.push((i, What::Seen));
                }
                News::Alarm => {
                    site.open(now).known.alarm = true;
                    g.told.push((i, What::Alarm));
                }
                News::Calm => g.told.push((i, What::Calm)),
                News::Say(k, line) => {
                    let near = me.is_some_and(|m| m.1.at.distance(squad.guards[k].at) < 28.0);
                    if near {
                        out.say.write(Say { who: l.group.name.into(), text: line.into(), seconds: 2.6, kind: Spoken::Street });
                        // Whether they are sure or only wonder is heard; what they mutter is only read.
                        let who = site.souls.get(k).map(|s| s.entity);
                        match line.chars().next_back() {
                            Some('!') => out.voice(who, Cue::Threat),
                            Some('?') => out.voice(who, Cue::Stare),
                            _ => {}
                        }
                    }
                }
                News::Called if site.ride.is_none() => {
                    let (at, first) = (now + 12.0, site.souls.len());
                    site.ride = Some(Ride { at, car: None, first, leg: 1, asked: 0.0, held_up: 0.0, out: false });
                }
                News::LightsOn => out.sound("switch", l.fuse, 0.7),
                News::Called | News::Woke(_) => {}
            }
        }
        site.lights_out = squad.lights_out;
        if squad.alarm && site.klaxons.is_empty() {
            let horn = |at: &Vec3| (Body { at: *at, ..default() }, Hum { sound: "klaxon", volume: 0.8, pitch: 1.0 });
            site.klaxons = l.horns.iter().map(|at| out.commands.spawn(horn(at)).id()).collect();
        } else if !squad.alarm {
            site.klaxons.drain(..).for_each(|k| out.commands.entity(k).try_despawn());
        }

        for (guard, soul) in squad.guards.iter_mut().zip(&mut site.souls) {
            let Ok((_, mut walk, mut act, dead, seated)) = folk.get_mut(soul.entity) else { continue };
            if dead || seated || guard.away {
                continue;
            }
            if guard.down.is_some() {
                *walk = Walk::default();
                act.set_if_neq(Act::Limp);
                if now > soul.slept + 1.0 {
                    soul.slept = now;
                    out.sleep.write(Sleep { who: soul.entity, seconds: 3.0 });
                }
                continue;
            }
            let o = guard.order;
            if let Some((at, yaw)) = guard.steps_out.take() {
                out.sound("door", guard.at + Vec3::Y, 0.6);
                out.sound("door", at + Vec3::Y, 0.6);
                out.teleport.write(Teleport { who: soul.entity, at, yaw });
                guard.at = at;
            }
            *walk = Walk { way: o.way, speed: o.speed, face: o.face, jump: false };
            act.set_if_neq(match o.pose {
                Pose::Move | Pose::Aim => Act::Move,
                Pose::Sit => Act::Sit,
                Pose::Talk | Pose::Work => Act::Talk,
                Pose::Phone => Act::CallPhone,
            });
            if let Some(target) = o.attack {
                out.attack.write(Attack { who: soul.entity, target, skill: l.group.skill });
            }
        }
        site.squad = Some(squad);
    }
}
