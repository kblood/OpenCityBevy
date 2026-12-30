//! Joins the rules to the game: finds a place that nobody sees, brings people and cars there, lets the [`Show`] tell them what to do,
//! and lets them go when it is over.
//!
//! What it costs is bounded: at most four people and two cars in a scene, at most [`MOST`] on their way out, one scene at a time. With
//! none it counts seconds; a place is looked for at most twice a second, three tries each.

mod cast;
mod stage;
#[cfg(test)]
mod tests;

use crate::{
    dice::Dice,
    director::Director,
    memory::Memory,
    place::{self, BY_CAR, CLEAR, ON_FOOT},
    plays::{self, ROLL},
    set::{self, CARS, PEOPLE},
    show::{Does, Lay, Order, Pose, Press, Scene, Seat, Show, Sign, Who, Wrong},
    tale::{ALL, Needs, Tale},
    wants::*,
    ways::Ways,
};
use bevy::prelude::*;
use cast::{Actor, Fate, Wagon};
use oc_contract::*;
use oc_platform::task;
use stage::{Me, Stage};
use std::sync::Arc;

/// The owner of our people and cars, and the key of our part of the save.
pub(crate) const US: &str = "encounters";
const MARK: &str = "encounters/now";
/// Both keys have to say "loot": those are the boxes that core lets go again.
const BUILT: &str = "encounters/loot/built";
const LOOSE: &str = "encounters/loot/loose";
/// Over the doors, under the police.
const RANK: u8 = 26;
/// Under everything else, also a talk and a climb, for what can be done anywhere: one press must not do two things.
const ASIDE: u8 = 0;
/// Seconds of the game for reading the pavements and lanes, on another thread. They are never there before that, and the game waits if
/// it takes longer: how busy the computer is must not decide when something happens.
const READS: f64 = 1.0;
/// Seconds that make a press a long one.
const LONG: f32 = 0.5;
/// Seconds between two searches for a place, and how many places each looks at.
const EVERY: f64 = 0.5;
const TRIES: usize = 3;
/// People and cars on their way out. No new scene while there are more.
const MOST: usize = 10;
/// So much of a car is left when it does not go on, and so many seconds later somebody may still come by.
const WORN: f32 = 0.25;
const BROKE: f64 = 90.0;
/// One guest in so many leaves something on the back seat, and hopes for so many seconds.
const FORGETS: f32 = 0.3;
const HOPES: f64 = 900.0;
/// Metres a second into something, from which on a guest minds.
const KNOCK: f32 = 4.0;

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct EncountersPlugin;
impl Plugin for EncountersPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Blocks>()
            .add_message::<Reported>()
            .add_message::<StartTale>()
            .add_message::<Forgot>()
            .add_message::<EncounterNews>();
        app.init_resource::<Street>().init_resource::<Lay>();
        let town = resource_exists::<Town>;
        // Before any shop or machine looks at the use key: some of them do not ask whose line is shown.
        app.add_systems(Update, takes_the_key.after(Phase::Input).before(Phase::Think).run_if(town));
        app.add_systems(Update, (load, think, prompt).chain().in_set(Phase::Think).run_if(town));
        app.add_systems(Update, sees_the_line.in_set(Phase::Show).run_if(town));
        app.add_systems(Update, (hurts, saves).chain().in_set(Phase::React).run_if(town));
    }
}

/// The scene that is on.
struct On {
    show: Show,
    people: Vec<Actor>,
    cars: Vec<Wagon>,
    knocks: u32,
    /// Something stands or lies there.
    bricks: bool,
}

/// The use key, for one tap or for being held down.
#[derive(Default)]
struct Key {
    press: Press,
    down: bool,
    held: f32,
    /// This press has done its work.
    done: bool,
    /// What we offered in this frame, and whether the player could read it in the end. Only then the key is ours.
    line: String,
    shown: bool,
}

/// What was wrong with the places looked at for a scene that was asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Why {
    nowhere: u32,
    marked: u32,
    parts: u32,
    taken: u32,
    seen: u32,
}
impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Why { nowhere, marked, parts, taken, seen } = self;
        write!(f, "{nowhere} times nothing near by, {marked} places marked on the map, {parts} without a place for a part of it, ")?;
        write!(f, "{taken} taken, {seen} in sight")
    }
}

/// All that this crate keeps.
#[derive(Resource)]
pub(crate) struct Street {
    ways: Option<Arc<Ways>>,
    /// Are being read, and when they are taken.
    loading: Option<(task::Task<Result<Ways, String>>, f64)>,
    director: Director,
    memory: Memory,
    dice: Dice,
    on: Option<On>,
    /// On their way out.
    people: Vec<Actor>,
    cars: Vec<Wagon>,
    /// Where boxes of the last scene still stand.
    left: Option<Vec2>,
    /// How often each tale was played through.
    times: [u32; ALL.len()],
    look: f64,
    /// When to see again whether the boxes can go.
    tidy: f64,
    asked: Option<(Tale, f64)>,
    /// Whose bag lies on the back seat, and until when they still hope.
    bag: Option<(u32, f64)>,
    /// The car the player was in last, and when.
    rode: Option<(Entity, f64)>,
    why: Why,
    key: Key,
}
impl Default for Street {
    fn default() -> Street {
        Street {
            ways: None,
            loading: None,
            director: Director::new(0x5ee7),
            memory: Memory::default(),
            dice: Dice(0xb0bb1e),
            on: None,
            people: Vec::new(),
            cars: Vec::new(),
            left: None,
            times: [0; ALL.len()],
            look: 0.0,
            tidy: 0.0,
            asked: None,
            bag: None,
            rode: None,
            why: Why::default(),
            key: Key::default(),
        }
    }
}
fn place_of(tale: Tale) -> usize {
    ALL.iter().position(|t| *t == tale).unwrap_or(0)
}

/// Reads the city's pavements and lanes, once for each city, beside the game.
fn load(mut street: ResMut<Street>, town: Res<Town>, clock: Res<Clock>) {
    if town.is_changed() {
        let folder = town.folder.clone();
        street.ways = None;
        street.loading = Some((task::begin(async move { Ways::read(&folder) }), clock.seconds + READS));
    }
    if let Some((ways, _)) = street.loading.take_if(|l| clock.seconds >= l.1) {
        match task::wait(ways) {
            Ok(ways) => street.ways = Some(Arc::new(ways)),
            Err(e) => warn!("no encounters in this city: {e}"),
        }
    }
}

fn think(
    mut street: ResMut<Street>,
    mut st: Stage,
    mut asked: MessageReader<StartTale>,
    mut started: MessageReader<MissionStarted>,
    mut setbacks: MessageReader<Setback>,
    mut forgot: MessageReader<Forgot>,
    lay: Res<Lay>,
) {
    let g = &mut *street;
    let Some(ways) = g.ways.clone() else { return };
    let Some(me) = st.me() else { return };
    let now = st.now();
    let dt = st.dt();
    if dt <= 0.0 {
        return;
    }
    g.memory.tick(dt);
    if let Some(car) = me.car {
        g.rode = Some((car, now));
    }
    let mut around = st.around(&me, &ways);
    around.broke =
        me.car.is_none() && g.rode.is_some_and(|(car, when)| now - when < BROKE && st.wheels.get(car).is_ok_and(|(v, _)| v.shape < WORN));
    // Who owes the player a lift does not wait until it is their turn.
    let rescue = around.broke && g.director.may(Tale::Again, &around, &g.memory);
    let due = g.director.tick(&around, dt) || rescue;
    for f in forgot.read() {
        if g.bag.is_none() && g.dice.chance(FORGETS) {
            g.bag = Some((f.seed, now + HOPES));
        }
    }
    g.bag = g.bag.filter(|b| now < b.1);
    let bag = g.bag.is_some() && around.free && !around.mission && around.stars == 0;

    let setback = setbacks.read().count() > 0 || me.dead;
    let other = started.read().count() > 0 || around.mission || setback;
    if let Some(a) = asked.read().last() {
        match Tale::by_id(&a.id) {
            Some(tale) => (g.asked, g.why) = (Some((tale, now + 25.0)), Why::default()),
            None => warn!("there is no encounter {}", a.id),
        }
    }
    if let Some(on) = &mut g.on {
        let hunted = around.stars > 0 && !on.show.tale.rule().bold;
        if other || hunted || g.asked.is_some() {
            on.show.call_off();
        }
        on.step(&mut st, &ways, me, &mut g.key, &lay);
        if on.show.end.is_some() {
            wind_up(g, &mut st, now);
        }
    } else {
        st.blips.0.remove(MARK);
        g.key.press = Press::None;
        if let Some((tale, _)) = g.asked.filter(|a| now > a.1) {
            let out = g.people.len() + g.cars.len();
            let left = if g.left.is_some() { ", and the last one's things still stand" } else { "" };
            info!("no place for the encounter {}: {}; {out} on their way out{left}", tale.id(), g.why);
            g.asked = None;
        }
        if (due || bag || g.asked.is_some()) && now >= g.look && g.left.is_none() && g.people.len() + g.cars.len() < MOST {
            g.look = now + EVERY;
            search(g, &mut st, &ways, &me, &around, bag, rescue);
        }
    }
    // After the end of the scene, which sets a pause of its own.
    if setback {
        g.director.rest();
    }
    // A clock that was set back by a loaded game.
    (g.look, g.tidy) = (g.look.min(now + EVERY), g.tidy.min(now + EVERY));
    see_off(g, &mut st, &ways, &me);
}

/// Looks for a scene that fits the hour and a place for it that nobody sees, and begins.
fn search(g: &mut Street, st: &mut Stage, ways: &Ways, me: &Me, around: &crate::director::Now, bag: bool, rescue: bool) {
    let forced = g.asked.map(|a| a.0).or(bag.then_some(Tale::Bag));
    let Some(tale) = forced.or(rescue.then_some(Tale::Again)).or_else(|| g.director.pick(around, &g.memory)) else { return };
    let rule = tale.rule();
    let ring = if me.hero.drives() { BY_CAR } else { ON_FOOT };
    let mut old = g.memory.reason(tale).copied();
    if forced.is_some() && old.is_none() && tale.has_past() {
        let mut known = tale.stranger(g.dice.roll() >> 1, g.dice.roll() >> 1);
        if let Some((face, _)) = g.bag.filter(|_| tale == Tale::Bag) {
            (known.seed, known.looks) = (face, face);
        }
        old = Some(known);
    }
    let ahead = if me.hero.speed > 1.0 { Some(crate::forward(me.hero.yaw)) } else { None };
    for _ in 0..TRIES {
        let Some(spot) = place::find(ways, rule.needs, set::width(tale), me.hero.at, ahead, ring, &mut g.dice) else {
            g.why.nowhere += 1;
            return;
        };
        // What comes by itself comes on the machine of whoever stands nearest.
        if forced.is_none() && !Turf::fills_flat(st.turf.as_deref(), spot.at) {
            continue;
        }
        // The one they came for may live in another part of the town.
        if forced.is_none() && !rule.in_district(ways.district(spot.at)) {
            continue;
        }
        let near = match rule.needs {
            Needs::ShopDoor => 1.0,
            // The machine is itself a mark on the map.
            Needs::Machine => 0.0,
            _ => CLEAR,
        };
        if st.marked(spot.at, near) {
            g.why.marked += 1;
            continue;
        }
        let Some(set) = set::build(tale, spot, ways, old.as_ref(), &mut g.dice) else {
            g.why.parts += 1;
            continue;
        };
        if tale == Tale::Again && !set.cars.first().is_some_and(|c| plays::comes(ways, (c.at, c.yaw), me.hero.at)) {
            g.why.parts += 1;
            continue;
        }
        if !free(st, &set) || tale == Tale::Stranded && !rolls(st, &set) {
            g.why.taken += 1;
            continue;
        }
        if !unseen(st, &set) {
            g.why.seen += 1;
            continue;
        }
        let show = Show::new(tale, spot, set, old, g.times[place_of(tale)], u64::from(g.dice.roll()), st.now());
        g.on = Some(On::raise(show, st));
        g.key = Key::default();
        g.asked = None;
        if tale == Tale::Bag {
            g.bag = None;
        }
        g.director.begun(tale);
        let at = st.ground(spot.at);
        st.news.write(EncounterNews { id: tale.id(), at, ended: None });
        return;
    }
}

/// There is room for all of it.
fn free(st: &Stage, set: &set::Set) -> bool {
    set.people.iter().all(|p| p.sits.is_some() || st.stands(p.at))
        && set.cars.iter().all(|c| if c.lent { !st.wheels_near(c.at, 12.0) } else { st.parks(c.at, c.yaw, c.half) })
        && set.built.iter().all(|b| st.builds(b))
}
/// The player sees none of it.
fn unseen(st: &Stage, set: &set::Set) -> bool {
    set.people.iter().all(|p| st.hidden(p.at, 1.8))
        && set.cars.iter().all(|c| st.car_hidden(c.at, c.yaw, c.half))
        && set.built.iter().all(|b| st.hidden(b.at, b.up + b.size[1]))
        && set.loose.iter().all(|b| st.hidden(b.at, 1.0))
}

/// There is room before a car that somebody has to push.
fn rolls(st: &Stage, set: &set::Set) -> bool {
    let ahead = ROLL / 2.0;
    set.cars.iter().all(|c| st.parks(c.at + crate::forward(c.yaw) * ahead, c.yaw, c.half + ahead))
}

impl On {
    fn raise(show: Show, st: &mut Stage) -> On {
        let now = st.now();
        let mut cars = Vec::with_capacity(CARS);
        for c in &show.set.cars {
            let entity = st.car(c.model, c.paint, c.lent, c.lent, c.at, c.yaw);
            cars.push(Wagon::new(entity, c.half, c.lent, c.at, c.yaw, now));
        }
        let mut people = Vec::with_capacity(PEOPLE);
        for p in &show.set.people {
            let looks = p.look.map(|l| Looks { top: l.top, legs: l.legs, hat: l.hat });
            let entity = st.person(p.seed, p.crook, looks, p.at, p.yaw);
            people.push(Actor::new(entity, p.seed, p.weapon, p.at, p.yaw, now));
        }
        let bricks = !show.set.built.is_empty() || !show.set.loose.is_empty();
        if bricks {
            st.bricks(BUILT, &show.set.built);
            st.bricks(LOOSE, &show.set.loose);
        }
        On { show, people, cars, knocks: 0, bricks }
    }

    fn step(&mut self, st: &mut Stage, ways: &Ways, me: Me, key: &mut Key, lay: &Lay) {
        let mut hero = me.hero;
        for c in &mut self.cars {
            c.sense(st, &me);
        }
        for p in &mut self.people {
            p.sense(st, &me, &self.cars);
        }
        if let Some(ride) = &mut hero.ride {
            ride.ours = self.cars.iter().position(|c| me.car == Some(c.life.entity));
        }
        let up = |p: &(usize, &Actor)| p.1.life.is_there() && !p.1.seen.dead;
        hero.aims = st.aims(self.people.iter().enumerate().filter(up).map(|(i, p)| (i, p.seen.at)));
        (hero.press, hero.holding, hero.knocks) = (std::mem::take(&mut key.press), key.down, self.knocks);

        let people: Vec<_> = self.people.iter().map(|p| p.seen).collect();
        let cars: Vec<_> = self.cars.iter().map(|c| c.seen).collect();
        self.show.step(&Scene { now: st.now(), dt: st.dt(), hero, people: &people, cars: &cars, ways, lay });
        for order in std::mem::take(&mut self.show.out) {
            self.carry_out(order, st, &me);
        }
        match self.show.mark {
            Some((at, sign)) => {
                let (icon, far) = match sign {
                    Sign::Someone => (BlipIcon::Mission, false),
                    Sign::Goal => (BlipIcon::Goal, true),
                    Sign::Foe => (BlipIcon::Enemy, true),
                };
                st.blips.0.insert(MARK.into(), Blip { at: Vec3::new(at.x, 0.0, at.y), icon, far });
            }
            None => _ = st.blips.0.remove(MARK),
        }

        let others: Vec<_> = self.people.iter().map(|p| (p.life.entity, p.seen.at)).collect();
        for (i, p) in self.people.iter_mut().enumerate() {
            p.does = self.show.does[i];
            p.act(st, ways, &me, &others, &self.cars);
        }
        for (i, c) in self.cars.iter_mut().enumerate() {
            if i == 0 {
                c.take(&self.show.line, self.show.lines);
            }
            c.act(st, ways, self.show.drives[i]);
        }
    }

    fn carry_out(&mut self, order: Order, st: &mut Stage, me: &Me) {
        let entity = |who: Who| match who {
            Who::Hero => Some((me.id, me.hero.at)),
            Who::One(i) => self.people.get(i).map(|p| (p.life.entity, p.seen.at)),
        };
        match order {
            Order::Say { who, text, seconds } => {
                let who = self.show.name(if let Who::One(i) = who { i } else { crate::show::HERO });
                st.say.write(Say { who: who.into(), text, seconds, kind: Spoken::Street });
            }
            Order::Pay { amount, why } => st.give(amount, why),
            Order::Notice(text) => st.tell(text),
            Order::Sound(name, at) => st.play(name, Some(at)),
            Order::Crime { wrong, by, victim } => {
                let kind = match wrong {
                    Wrong::Robbery => CrimeKind::Robbery,
                    Wrong::CarTheft => CrimeKind::CarTheft,
                    Wrong::Burglary => CrimeKind::Burglary,
                };
                if let Some((by, at)) = entity(by) {
                    let victim = victim.and_then(|v| entity(Who::One(v))).map(|v| v.0);
                    let at = st.ground(at);
                    st.crime.write(Crime { kind, by, victim, at });
                }
            }
            Order::Loose(bricks) => {
                self.bricks |= !bricks.is_empty();
                st.bricks(LOOSE, &bricks);
            }
            Order::Report => _ = st.report.write(Reported),
            Order::Board { car, seat } => {
                if let Some(c) = self.cars.get(car) {
                    st.get_in.write(GetIn { who: me.id, car: c.life.entity, seat, force: false });
                }
            }
            Order::Alight => _ = st.get_out.write(GetOut { who: me.id, dive: false }),
        }
    }
}

/// It is over: remembers who wants to, and lets everybody go.
fn wind_up(g: &mut Street, st: &mut Stage, now: f64) {
    let Some(mut on) = g.on.take() else { return };
    let Some(end) = on.show.end.clone() else { return };
    let show = &on.show;
    st.blips.0.remove(MARK);
    g.key = Key::default();
    g.director.ended(show.met, end.tip);
    if show.met {
        g.times[place_of(show.tale)] += 1;
        if let Some(old) = show.old {
            g.memory.forget(old.looks);
        }
        let wait = g.dice.between(240.0, 900.0);
        if let Some(known) = end.from.and_then(|(who, feeling)| show.known(who, feeling, wait)) {
            g.memory.add(known);
        }
    }
    let at = st.ground(show.spot.at);
    st.news.write(EncounterNews { id: show.tale.id(), at, ended: Some(end.how) });
    if on.bricks {
        g.left = Some(show.goal.filter(|_| show.set.built.is_empty()).unwrap_or(show.spot.at));
    }
    for (i, p) in on.people.iter_mut().enumerate() {
        let part = &show.set.people[i];
        p.does = show.does[i];
        // A musician goes on playing, and a seller stays with the stall.
        p.stays = matches!(p.does, Does::Stand { pose: Pose::Guitar, .. })
            || part.mild && !show.set.built.is_empty() && matches!(p.does, Does::Stand { .. });
        p.home = part.home.and_then(|(car, seat)| Some((on.cars.get(car)?.life.entity, seat)));
        p.dismiss(now);
    }
    on.cars.iter_mut().for_each(|c| c.dismiss(now));
    g.people.append(&mut on.people);
    g.cars.append(&mut on.cars);
}

/// Everybody whose scene is over goes on with their day, until nobody looks.
fn see_off(g: &mut Street, st: &mut Stage, ways: &Ways, me: &Me) {
    if let Some(at) = g.left.filter(|_| st.now() >= g.tidy) {
        g.tidy = st.now() + EVERY;
        let round = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
        if at.distance(me.hero.at) > 20.0 && round.into_iter().all(|o| st.hidden(at + o * 1.3, 2.3)) {
            g.left = None;
            st.bricks(BUILT, &[]);
            st.bricks(LOOSE, &[]);
        }
    }
    if g.people.is_empty() && g.cars.is_empty() {
        return;
    }
    let Street { people, cars, dice, memory, .. } = g;
    let others: Vec<_> = people.iter().map(|p| (p.life.entity, p.seen.at)).collect();
    people.retain_mut(|p| {
        let stays = p.leave(st, ways, me, &others, cars);
        if p.seen.dead {
            // The dead neither thank nor take revenge.
            memory.forget(p.face);
        }
        stays
    });
    let mut gone = Vec::new();
    cars.retain_mut(|c| {
        let car = c.life.entity;
        let waits = people.iter().any(|p| p.home.is_some_and(|h| h.0 == car) && p.seen.seat == Seat::None && !p.seen.dead && !p.seen.down);
        match c.leave(st, ways, me, waits, dice) {
            Fate::Here => true,
            Fate::Lost => false,
            Fate::Done => {
                st.commands.entity(car).try_despawn();
                gone.push(car);
                false
            }
        }
    });
    if !gone.is_empty() {
        people.retain(|p| {
            let sits = st.bodies.get(p.life.entity).ok().and_then(|b| b.3).is_some_and(|s| gone.contains(&s.car));
            if sits {
                st.commands.entity(p.life.entity).try_despawn();
            }
            !sits
        });
    }
}

/// Offers what the scene offers.
fn prompt(mut street: ResMut<Street>, mut line: ResMut<Prompt>, pressed: Res<Pressed>) {
    let Street { on, key, .. } = &mut *street;
    let show = on.as_ref().map(|o| &o.show).filter(|s| s.end.is_none() && pressed.focus == Focus::Game);
    let text = show.and_then(|s| match (&s.tap, &s.hold) {
        (Some(tap), Some(hold)) => Some(format!("{{interact}}  {tap} · HOLD {{interact}}  {hold}")),
        (Some(tap), None) => Some(format!("E  {tap}")),
        (None, Some(hold)) => Some(format!("HOLD E  {hold}")),
        (None, None) => None,
    });
    let (Some(text), Some(show)) = (text, show) else {
        *key = Key::default();
        return;
    };
    line.offer(if show.aside { ASIDE } else { RANK }, text.as_str());
    key.line = text;
}

/// After everybody has offered their lines.
fn sees_the_line(mut street: ResMut<Street>, line: Res<Prompt>) {
    let key = &mut street.key;
    key.shown = !key.line.is_empty() && line.text == key.line;
}

/// Finds out whether the key is tapped or held, for the line that the player has read, and takes the press away from the others.
fn takes_the_key(mut street: ResMut<Street>, mut pressed: ResMut<Pressed>, clock: Res<Clock>) {
    let Street { on, key, .. } = &mut *street;
    let show = on.as_ref().map(|o| &o.show).filter(|_| key.shown && pressed.focus == Focus::Game);
    let Some(show) = show else {
        // Something more urgent has the key.
        *key = Key::default();
        return;
    };
    let (tap, hold) = (show.tap.is_some(), show.hold.is_some());
    if pressed.now(Action::Interact) {
        (key.press, key.down, key.held, key.done) = (Press::None, true, 0.0, false);
        if !hold {
            (key.press, key.done) = (Press::Tap, true);
        }
        // One press does one thing.
        pressed.just.retain(|a| *a != Action::Interact);
    }
    if !key.down {
        return;
    }
    if pressed.is(Action::Interact) {
        key.held += clock.dt;
        if hold && !key.done && key.held > LONG {
            (key.press, key.done) = (Press::Hold, true);
        }
    } else {
        if tap && !key.done {
            key.press = Press::Tap;
        }
        key.down = false;
    }
}

/// What the player did to them.
fn hurts(
    mut street: ResMut<Street>,
    mut hurts: MessageReader<Hurt>,
    mut crashes: MessageReader<Crash>,
    me: Query<(Entity, Option<&Seated>), With<Player>>,
) {
    let (Ok((me, seated)), Some(on)) = (me.single(), &mut street.on) else {
        hurts.clear();
        crashes.clear();
        return;
    };
    for h in hurts.read().filter(|h| h.by == Some(me)) {
        // A guest who is shaken about has [`Show`]'s own rule.
        if let Some(p) = on.people.iter_mut().find(|p| p.life.entity == h.who && p.seen.seat != Seat::Guest) {
            p.seen.hits += 1;
        }
    }
    let car = seated.map(|s| s.car);
    let hard = crashes.read().filter(|c| car.is_some() && (Some(c.car) == car || c.other == car) && c.speed > KNOCK);
    on.knocks += hard.count() as u32;
}

/// Only who remembers the player is saved. After loading, whoever was in the street is gone.
fn saves(
    mut street: ResMut<Street>,
    mut parts: ResMut<SaveParts>,
    mut blips: ResMut<Blips>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut commands: Commands,
    mut blocks: MessageWriter<Blocks>,
    mut release: MessageWriter<Release>,
    owners: Query<&Owner>,
) {
    if saving.read().count() > 0 {
        parts.0.insert(US.into(), street.memory.save());
    }
    if restored.read().count() == 0 {
        return;
    }
    let g = &mut *street;
    let (mut people, mut cars) = (std::mem::take(&mut g.people), std::mem::take(&mut g.cars));
    if let Some(on) = g.on.take() {
        people.extend(on.people);
        cars.extend(on.cars);
    }
    people.iter().for_each(|p| commands.entity(p.life.entity).try_despawn());
    // A car that somebody else took over in the meantime is theirs to keep or to clear away.
    for c in cars.iter().filter(|c| owners.get(c.life.entity).ok().is_none_or(|o| o.0 == US)) {
        // Where the player sits is for core to say.
        if c.seen.hero {
            release.write(Release { entity: c.life.entity, to: "core" });
        } else {
            commands.entity(c.life.entity).try_despawn();
        }
    }
    for key in [BUILT, LOOSE] {
        blocks.write(Blocks { key, blocks: Vec::new() });
    }
    blips.0.remove(MARK);
    (g.left, g.asked, g.look, g.key) = (None, None, 0.0, Key::default());
    (g.bag, g.rode) = (None, None);
    g.times = [0; ALL.len()];
    g.memory = Memory::load(parts.0.get(US));
    g.director = Director::new(u64::from(g.dice.roll()));
}
