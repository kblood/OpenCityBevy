//! Weapons given and shown, things on the ground, and the save.

use super::*;
use crate::{
    health::{FULL, MOST_ARMOUR, PLATES},
    parts::{self, Part, Parts, QUIET},
    pickups::{self, Lies, Loot},
    wants::Pickup,
    weapons::Weapon,
};
use oc_contract::{Owner, TakeWeapon};
use serde::{Deserialize, Serialize};

const NAME: &str = "combat";
/// Behind the name of a gun with a silencer.
const SILENCED: &str = ", silenced";

/// Rounds, a vest or a weapon for somebody. True when they could use it.
fn hand_over(p: &mut OneItem, loot: &Loot, now: f64) -> bool {
    match loot {
        Loot::Cash(_) => true,
        Loot::Rounds(n) => p.fight.arms.restock(*n) > 0,
        Loot::Armour => {
            let better = p.health.armour < MOST_ARMOUR;
            p.health.armour = p.health.armour.max(MOST_ARMOUR);
            better
        }
        Loot::Weapon(id, rounds) => {
            let Some(weapon) = find(id) else { return false };
            let new = p.fight.arms.give(weapon, *rounds);
            if new {
                p.fight.arms.draw(Some(weapon.id), now);
            }
            new || *rounds > 0
        }
    }
}

/// A weapon from the ground, with just the rounds that are in it. It is not drawn: whoever only walks by has no gun
/// in the hand all at once. False when it is of no use: one like it is carried already, and it is empty or there is no room for its rounds.
fn take_up(p: &mut OneItem, id: &str, rounds: u32) -> bool {
    let Some(weapon) = find(id) else { return false };
    let arms = &mut p.fight.arms;
    if let Some(have) = arms.all().iter().find(|c| c.weapon.id == weapon.id) {
        let useful = rounds > 0 && have.room() > 0;
        if useful {
            arms.give(weapon, rounds);
        }
        return useful;
    }
    arms.give(weapon, rounds);
    arms.load(weapon.id, rounds);
    true
}

/// Answers [`GiveWeapon`]. Besides the weapons it knows "ammo" (for every gun carried), "armour", "plates", "medkit", and
/// the parts "silencer", "magazine", "sight" and "lamp", which go on the gun that [`Arms::wants`] names.
pub fn give(clock: Res<Clock>, mut gifts: MessageReader<GiveWeapon>, mut folk: Folk) {
    for g in gifts.read() {
        let Ok(mut p) = folk.get_mut(g.who) else { continue };
        match g.weapon.as_str() {
            "medkit" => p.health.now = (p.health.now + if g.rounds == 0 { 50.0 } else { g.rounds as f32 }).min(p.health.full),
            "armour" | "vest" => {
                hand_over(&mut p, &Loot::Armour, clock.seconds);
            }
            "plates" => p.health.armour = PLATES,
            "ammo" => {
                hand_over(&mut p, &Loot::Rounds(g.rounds), clock.seconds);
            }
            id if let Some(part) = parts::part(id) => {
                if let Some(gun) = p.fight.arms.wants(part) {
                    p.fight.arms.fit(gun.id, part);
                }
            }
            weapon => {
                if !hand_over(&mut p, &Loot::Weapon(weapon.into(), g.rounds), clock.seconds) && find(weapon).is_none() {
                    warn!("no weapon called {weapon}");
                }
            }
        }
    }
}

/// What was given over a counter is the player's by right.
pub fn paid(mut asked: MessageReader<crate::wants::Bought>, mut folk: Folk) {
    for b in asked.read() {
        if let Some(mut p) = folk.iter_mut().find(|p| p.player) {
            p.fight.arms.buy(&b.0);
        }
    }
}

/// Answers [`TakeWeapon`]: a loan goes back.
pub fn take(mut back: MessageReader<TakeWeapon>, mut folk: Folk) {
    for b in back.read() {
        if let Ok(mut p) = folk.get_mut(b.who) {
            p.fight.arms.part_with(b.weapon);
        }
    }
}

/// How long a body takes to lie down: what it leaves behind falls then.
pub const LAY_DOWN: f64 = 0.5;

/// Takes the dead whose bodies lie by `now` out of `waiting`, and returns them: a body that has only just died is kept for later.
pub fn due_drops(waiting: &mut Vec<(Entity, f64)>, now: f64) -> Vec<Entity> {
    let due = waiting.iter().filter(|(_, died)| now - died >= LAY_DOWN).map(|(who, _)| *who).collect();
    waiting.retain(|(_, died)| now - died < LAY_DOWN);
    due
}

/// Three boxes of rounds by the start, and what the dead leave behind.
pub fn lay_out(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    mut done: Local<bool>,
    mut died: MessageReader<Died>,
    mut waiting: Local<Vec<(Entity, f64)>>,
    folk: Folk,
    cars: Cars,
    old: Query<(Entity, &Pickup, &Transform)>,
    view: Option<Res<View>>,
    mut luck: ResMut<Luck>,
) {
    let mut put = |at: Vec3, loot: Loot, until: Option<f64>| {
        commands.spawn((Pickup { loot, until }, Transform::from_translation(at), Owner(NAME)));
    };
    if !std::mem::replace(&mut *done, true) {
        let start = Vec3::from(town.city.spawn);
        for i in 0..3 {
            let (sin, cos) = (i as f32 * 2.1).sin_cos();
            let (flat, _) = town.solids.slide(Vec2::new(start.x + sin * 4.0, start.z + cos * 4.0), 0.4, start.y + 0.2, start.y + 1.5);
            put(Vec3::new(flat.x, town.solids.ground(flat, start.y + 0.5, 0.0), flat.y), Loot::Rounds(0), None);
        }
    }
    let [until, longer] = [pickups::SECONDS, pickups::WEAPON_SECONDS].map(|s| Some(clock.seconds + s));
    let mut dropped = 0;
    // The dead keep what they had until they lie: what falls from them falls where they lie down, LAY_DOWN seconds after the blow.
    waiting.extend(died.read().map(|d| (d.who, clock.seconds)));
    for who in due_drops(&mut waiting, clock.seconds) {
        let Ok(p) = folk.get(who) else { continue };
        let (usual, rounds) = match p.person.role {
            Role::Civilian | Role::Shopkeeper => (45.0, p.fight.arms.all().iter().any(|c| c.gun().is_some())),
            Role::Criminal => (60.0, true),
            Role::Officer => (30.0, true),
            Role::Player | Role::Story | Role::Medic | Role::Firefighter | Role::Builder => continue,
        };
        // Nothing lies inside a car: who dies at its wheel or in a seat has it all lie on the ground beside the car, on its right.
        let feet = match p.seated.and_then(|s| cars.get(s.car).ok()) {
            Some((_, car, _, _)) => {
                let fwd = Vec2::new(car.yaw.sin(), car.yaw.cos());
                let right = Vec2::new(-fwd.y, fwd.x) * (car.half.x + 0.9);
                Vec3::new(car.at.x + right.x, car.at.y, car.at.z + right.y)
            }
            None => p.body.at,
        };
        put(pickups::lying(&town.solids, feet, dropped), Loot::Cash(pickups::purse(usual, luck.0.unit())), until);
        dropped += 1;
        let (thing, until) = match p.fight.fell_with {
            Some((id, loaded)) => (Loot::Weapon(id.into(), loaded), longer),
            None if rounds => (Loot::Rounds(0), until),
            None => continue,
        };
        put(pickups::lying(&town.solids, feet, dropped), thing, until);
        dropped += 1;
    }
    let seen = |at: Vec3| view.as_ref().is_some_and(|v| pickups::watched(v.eye, v.forward, at));
    let lies = |p: &Pickup, at: Vec3| Some(Lies { weapon: matches!(p.loot, Loot::Weapon(..)), until: p.until?, seen: seen(at) });
    let (who, lying): (Vec<Entity>, Vec<Lies>) = old.iter().filter_map(|(e, p, place)| Some((e, lies(p, place.translation)?))).unzip();
    for i in pickups::gone(&lying, dropped, clock.seconds) {
        commands.entity(who[i]).try_despawn();
    }
}

/// A criminal or an officer knocked out lets go of the gun in the hand: it lies on the floor beside them, and they have it no more.
/// Once for each knock-out.
pub fn let_go(mut commands: Commands, clock: Res<Clock>, town: Res<Town>, mut folk: Folk, mut done: Local<Vec<(Entity, f64)>>) {
    let now = clock.seconds;
    done.retain(|(_, until)| *until > now);
    for mut p in &mut folk {
        if p.player || p.dead.is_some() || !matches!(p.person.role, Role::Criminal | Role::Officer) || !p.fight.down(now) {
            continue;
        }
        let who = p.id;
        if done.iter().any(|(e, until)| *e == who && (*until - p.fight.down_until).abs() < 1e-9) {
            continue;
        }
        done.push((who, p.fight.down_until));
        let Some(held) = p.fight.arms.held() else { continue };
        let (id, loaded) = (held.weapon.id, held.rounds.loaded);
        p.fight.arms.lose(id);
        p.fight.disarmed = true;
        let at = pickups::lying(&town.solids, p.body.at, 0);
        commands.spawn((
            Pickup { loot: Loot::Weapon(id.into(), loaded), until: Some(now + pickups::WEAPON_SECONDS) },
            Transform::from_translation(at),
            Owner(NAME),
        ));
    }
}

pub fn pick_up(
    mut commands: Commands,
    clock: Res<Clock>,
    away: Res<trip::Away>,
    things: Query<(Entity, &Pickup, &Transform)>,
    mut folk: Folk,
    mut pay: MessageWriter<Pay>,
    mut notice: MessageWriter<Notice>,
    mut out: Out,
) {
    if away.is_away() {
        return;
    }
    let Some(mut p) = folk.iter_mut().find(|p| p.player && p.dead.is_none() && p.seated.is_none()) else { return };
    if p.fight.down(clock.seconds) || matches!(*p.act, Act::HandsUp | Act::Cuffed | Act::Limp) {
        return;
    }
    let at = p.body.at;
    for (e, thing, place) in &things {
        if !pickups::in_reach(at, place.translation) {
            continue;
        }
        let taken = match &thing.loot {
            Loot::Weapon(id, rounds) => take_up(&mut p, id, *rounds),
            loot => hand_over(&mut p, loot, clock.seconds),
        };
        if !taken {
            continue;
        }
        commands.entity(e).try_despawn();
        let text = match &thing.loot {
            Loot::Cash(n) => {
                pay.write(Pay { amount: *n, why: "Picked up".into() });
                out.sound("cash", at, 0.6);
                continue;
            }
            Loot::Rounds(_) => "Rounds".to_string(),
            Loot::Armour => "Armour".to_string(),
            Loot::Weapon(id, _) => find(id).map_or(id.clone(), |w| w.name.to_string()),
        };
        out.sound("pickup", at, 0.6);
        notice.write(Notice { text, big: false, answer: true });
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    health: f32,
    armour: f32,
    /// Weapon, loaded and spare rounds together.
    weapons: Vec<(String, u32)>,
    held: Option<String>,
    /// The guns with something screwed on.
    #[serde(default)]
    parts: Vec<(String, Parts)>,
    /// Those that were paid for. A save from before that was asked has none of this, and then all were.
    #[serde(default)]
    bought: Option<Vec<String>>,
}

/// The player's health and weapons in the save.
pub fn save(
    clock: Res<Clock>,
    mut saving: MessageReader<Saving>,
    mut restored: MessageReader<Restored>,
    parts: Option<ResMut<SaveParts>>,
    mut folk: Folk,
) {
    let (write, read) = (saving.read().count() > 0, restored.read().count() > 0);
    if !write && !read {
        return;
    }
    let (Some(mut parts), Some(mut p)) = (parts, folk.iter_mut().find(|p| p.player)) else { return };
    if write {
        let weapons = p.fight.arms.all().iter().map(|c| (c.weapon.id.to_string(), c.rounds.loaded + c.rounds.spare)).collect();
        let held = p.fight.arms.held().map(|c| c.weapon.id).or(p.fight.stowed).map(String::from);
        let fitted = p.fight.arms.all().iter().filter(|c| !c.parts.is_none()).map(|c| (c.weapon.id.to_string(), c.parts)).collect();
        let bought = Some(p.fight.arms.all().iter().filter(|c| c.bought).map(|c| c.weapon.id.to_string()).collect());
        // Nobody is saved dead.
        let health = if p.dead.is_some() { p.health.full } else { p.health.now };
        if let Ok(part) = serde_json::to_value(Saved { health, armour: p.health.armour, weapons, held, parts: fitted, bought }) {
            parts.0.insert(NAME.into(), part);
        }
    }
    if read && let Some(s) = parts.0.get(NAME).and_then(|v| Saved::deserialize(v).ok()) {
        let mut arms = Arms::default();
        for (weapon, rounds) in s.weapons.iter().filter_map(|(id, n)| find(id).map(|w: &'static Weapon| (w, *n))) {
            arms.give(weapon, rounds);
        }
        for (id, on) in &s.parts {
            for (part, _) in parts::PARTS.iter().filter(|(part, _)| on.has(*part)) {
                arms.fit(id, *part);
            }
        }
        // After the parts: a larger magazine has room for more. And an empty gun stays empty, where a new one would be full.
        for (id, rounds) in &s.weapons {
            arms.load(id, *rounds);
        }
        for (id, _) in s.weapons.iter().filter(|(id, _)| s.bought.as_ref().is_none_or(|b| b.contains(id))) {
            arms.buy(id);
        }
        arms.draw(s.held.as_deref(), clock.seconds - 5.0);
        p.fight.arms = arms;
        p.health.now = s.health.clamp(1.0, FULL);
        p.health.armour = s.armour.clamp(0.0, PLATES);
    }
}

/// What the player learns when a lamp on a gun burns for the first time.
const LAMP: (&str, &str, &str) = ("gun-lamp", "Lamp", "{gun-lamp}: lamp on or off. By night it shows where you are.");

type Armed<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Combatant, &'static mut Wields, &'static mut Fitted, Option<&'static Muffled>, Has<Player>, Has<Shines>, Has<Dead>),
>;

/// [`Held`], [`Fits`] and [`Shines`] for the player, [`Wields`], [`Fitted`] and [`Muffled`] for everybody.
pub fn show_hands(mut commands: Commands, mut held: ResMut<Held>, mut fits: ResMut<Fits>, mut hint: MessageWriter<Hint>, mut hands: Armed) {
    for (who, f, mut wields, mut fitted, muffled, player, shines, dead) in &mut hands {
        let now = f.arms.held();
        fitted.set_if_neq(Fitted(now.map_or("", |c| parts::shown(c.weapon.id, c.parts))));
        wields.set_if_neq(Wields(now.map_or("", |c| c.weapon.id)));
        let quiet = now.and_then(|c| c.gun()).filter(|g| g.loud < QUIET).map(|g| Muffled(g.loud));
        if quiet != muffled.copied() {
            match quiet {
                Some(quiet) => _ = commands.entity(who).try_insert(quiet),
                None => _ = commands.entity(who).try_remove::<Muffled>(),
            }
        }
        if !player {
            continue;
        }
        let burns = !dead && !f.sits && !f.lamp_off && now.is_some_and(|c| c.parts.lamp);
        if burns && !shines {
            commands.entity(who).try_insert(Shines);
            let (id, title, text) = LAMP;
            hint.write(Hint { id: id.into(), title: title.into(), text: text.into() });
        } else if shines && !burns {
            commands.entity(who).try_remove::<Shines>();
        }
        let (id, name) = now.map_or(("", ""), |c| (c.weapon.id, c.weapon.name));
        let (loaded, spare) = now.map_or((0, 0), |c| (c.rounds.loaded, c.rounds.spare));
        let aiming = f.raised > 0.5;
        let silenced = now.is_some_and(|c| c.parts.silencer);
        if (held.weapon.as_str(), held.loaded, held.spare, held.aiming, held.name.ends_with(SILENCED))
            != (id, loaded, spare, aiming, silenced)
        {
            let name = if silenced { format!("{name}{SILENCED}") } else { name.into() };
            *held = Held { weapon: id.into(), name, loaded, spare, aiming };
        }
        let wants = |part: Part| f.arms.wants(part).map(|w| w.name);
        let mut room = [None; 24];
        room.iter_mut().zip(f.arms.all()).for_each(|(to, c)| *to = Some((c.weapon.id, c.room())));
        let [silencer, magazine, sight, lamp] = [Part::Silencer, Part::Magazine, Part::Sight, Part::Lamp].map(wants);
        fits.set_if_neq(Fits { silencer, magazine, sight, lamp, room });
    }
}

#[cfg(test)]
mod lying_down {
    use super::*;

    #[test]
    fn what_the_dead_leave_falls_when_they_lie_and_not_at_the_blow() {
        let (a, b) = (Entity::from_raw_u32(1).unwrap(), Entity::from_raw_u32(2).unwrap());
        let mut waiting = vec![(a, 10.0), (b, 10.3)];
        assert!(due_drops(&mut waiting, 10.0).is_empty(), "at the blow nothing falls");
        assert_eq!(due_drops(&mut waiting, 10.0 + LAY_DOWN), vec![a], "the first lies, its things fall");
        assert_eq!(waiting, vec![(b, 10.3)], "the second is still going down");
        assert_eq!(due_drops(&mut waiting, 11.0), vec![b]);
        assert!(waiting.is_empty());
    }
}
