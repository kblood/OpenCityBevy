//! Weapons given and shown, things on the ground, and the save.

use super::*;
use crate::{
    health::{FULL, MOST_ARMOUR},
    pickups::{self, Loot},
    wants::Pickup,
    weapons::Weapon,
};
use oc_contract::Owner;
use serde::{Deserialize, Serialize};

const NAME: &str = "combat";

/// Rounds, a vest or a weapon for somebody. True when they could use it.
fn hand_over(p: &mut OneItem, loot: &Loot, now: f64) -> bool {
    match loot {
        Loot::Cash(_) => true,
        Loot::Rounds(n) => p.fight.arms.restock(*n) > 0,
        Loot::Armour => {
            let better = p.health.armour < MOST_ARMOUR;
            p.health.armour = MOST_ARMOUR;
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

/// Answers [`GiveWeapon`]. Besides the weapons it knows "ammo" (for every gun carried), "armour" and "medkit".
pub fn give(clock: Res<Clock>, mut gifts: MessageReader<GiveWeapon>, mut folk: Folk) {
    for g in gifts.read() {
        let Ok(mut p) = folk.get_mut(g.who) else { continue };
        match g.weapon.as_str() {
            "medkit" => p.health.now = (p.health.now + if g.rounds == 0 { 50.0 } else { g.rounds as f32 }).min(p.health.full),
            "armour" | "vest" => {
                hand_over(&mut p, &Loot::Armour, clock.seconds);
            }
            "ammo" => {
                hand_over(&mut p, &Loot::Rounds(g.rounds), clock.seconds);
            }
            weapon => {
                if !hand_over(&mut p, &Loot::Weapon(weapon.into(), g.rounds), clock.seconds) && find(weapon).is_none() {
                    warn!("no weapon called {weapon}");
                }
            }
        }
    }
}

/// Three boxes of rounds by the start, and what the dead leave behind.
pub fn lay_out(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    mut done: Local<bool>,
    mut died: MessageReader<Died>,
    folk: Folk,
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
    let until = Some(clock.seconds + pickups::SECONDS);
    let mut dropped = 0;
    for d in died.read() {
        let Ok(p) = folk.get(d.who) else { continue };
        let (usual, rounds) = match p.person.role {
            Role::Civilian | Role::Shopkeeper => (45.0, p.fight.arms.all().iter().any(|c| c.weapon.gun().is_some())),
            Role::Criminal => (60.0, true),
            Role::Officer => (30.0, true),
            Role::Player | Role::Story | Role::Medic | Role::Firefighter => continue,
        };
        if p.seated.is_some() {
            continue;
        }
        put(pickups::beside(p.body.at, dropped), Loot::Cash(pickups::purse(usual, luck.0.unit())), until);
        dropped += 1;
        if rounds {
            put(pickups::beside(p.body.at, dropped), Loot::Rounds(0), until);
            dropped += 1;
        }
    }
    // Too many: the oldest go.
    let mut lying: Vec<(f64, Entity)> = old.iter().filter_map(|(e, p, _)| p.until.map(|t| (t, e))).collect();
    lying.sort_by(|a, b| a.0.total_cmp(&b.0));
    let seen = |e: Entity| {
        old.get(e).is_ok_and(|(_, _, place)| view.as_ref().is_some_and(|v| pickups::watched(v.eye, v.forward, place.translation)))
    };
    let extra = (lying.len() + dropped).saturating_sub(pickups::MOST);
    for (_, e) in lying.iter().enumerate().filter(|(i, (t, e))| *i < extra || *t <= clock.seconds && !seen(*e)).map(|(_, l)| l) {
        commands.entity(*e).try_despawn();
    }
}

pub fn pick_up(
    mut commands: Commands,
    clock: Res<Clock>,
    things: Query<(Entity, &Pickup, &Transform)>,
    mut folk: Folk,
    mut pay: MessageWriter<Pay>,
    mut notice: MessageWriter<Notice>,
    mut out: Out,
) {
    let Some(mut p) = folk.iter_mut().find(|p| p.player && p.dead.is_none() && p.seated.is_none()) else { return };
    let at = p.body.at;
    for (e, thing, place) in &things {
        if !pickups::in_reach(at, place.translation) || !hand_over(&mut p, &thing.loot, clock.seconds) {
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
        notice.write(Notice { text, big: false, answer: false });
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    health: f32,
    armour: f32,
    /// Weapon, loaded and spare rounds together.
    weapons: Vec<(String, u32)>,
    held: Option<String>,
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
        // Nobody is saved dead.
        let health = if p.dead.is_some() { p.health.full } else { p.health.now };
        if let Ok(part) = serde_json::to_value(Saved { health, armour: p.health.armour, weapons, held }) {
            parts.0.insert(NAME.into(), part);
        }
    }
    if read && let Some(s) = parts.0.get(NAME).and_then(|v| Saved::deserialize(v).ok()) {
        let mut arms = Arms::default();
        for (weapon, rounds) in s.weapons.iter().filter_map(|(id, n)| find(id).map(|w: &'static Weapon| (w, *n))) {
            arms.give(weapon, rounds);
            if rounds == 0
                && let Some(gun) = weapon.gun()
            {
                // An empty gun is saved as an empty gun, not as the full one a new weapon would be.
                arms.draw(Some(weapon.id), 0.0);
                if let Some(c) = arms.held_mut() {
                    c.rounds = crate::weapons::Rounds::new(gun, 0);
                }
            }
        }
        arms.draw(s.held.as_deref(), clock.seconds - 5.0);
        p.fight.arms = arms;
        p.health.now = s.health.clamp(1.0, FULL);
        p.health.armour = s.armour.clamp(0.0, MOST_ARMOUR);
    }
}

/// [`Held`] for the player and [`Wields`] for everybody.
pub fn show_hands(mut held: ResMut<Held>, mut hands: Query<(&Combatant, &mut Wields, Has<Player>)>) {
    for (f, mut wields, player) in &mut hands {
        let now = f.arms.held();
        wields.set_if_neq(Wields(now.map_or("", |c| c.weapon.id)));
        if !player {
            continue;
        }
        let (id, name) = now.map_or(("", ""), |c| (c.weapon.id, c.weapon.name));
        let (loaded, spare) = now.map_or((0, 0), |c| (c.rounds.loaded, c.rounds.spare));
        let aiming = f.raised > 0.5;
        if (held.weapon.as_str(), held.loaded, held.spare, held.aiming) != (id, loaded, spare, aiming) {
            *held = Held { weapon: id.into(), name: name.into(), loaded, spare, aiming };
        }
    }
}
