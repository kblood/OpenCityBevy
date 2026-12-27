//! The boot of a car: opened by hand, boxes in and out, what strangers left in theirs, and what stays in the player's own.

use super::*;
use crate::boot::{self, Find, Hand, Opened, Sort};
use std::collections::BTreeMap;

const KEY: &str = "boots";
const OPENED: &str = "boots/opened";
/// Whoever keeps the boxes has answered after so many seconds.
const ANSWERED: f64 = 0.5;

/// The boxes in the player's own cars, also in those that are not in the street.
#[derive(Resource, Default)]
pub(super) struct Boots {
    kept: BTreeMap<u32, Vec<(String, i64)>>,
    opened: Opened,
    /// Not before this time; a game was just loaded.
    wait: f64,
}

/// This boot was opened before; what a stranger left there may still be in it.
#[derive(Component, Clone, Copy)]
pub(super) struct Trunk(Option<Find>);
/// The boxes of this car of the player's were put back at that time.
#[derive(Component)]
pub(super) struct Stocked {
    at: f64,
    /// As in [`Owned`].
    id: u32,
}

impl Sort {
    fn of(v: &Vehicle) -> Sort {
        if v.keeper == Keeper::Police { Sort::Police } else { Sort::by(&v.model) }
    }
}

type Boot = (Entity, &'static Body, &'static Vehicle, &'static Motion, Option<&'static mut Trunk>, Has<Owned>);

pub(super) fn hands(
    mut commands: Commands,
    clock: Res<Clock>,
    mut pressed: ResMut<Pressed>,
    (shapes, boxes, clear): (Res<Shapes>, Res<Boxes>, Res<KeptClear>),
    (mut busy, mut boots): (ResMut<Busy>, ResMut<Boots>),
    mut prompt: ResMut<Prompt>,
    player: Query<(Entity, &Body, Has<Seated>, Has<Dead>), With<Player>>,
    mut cars: Query<Boot, (Without<OffRoad>, Without<Lying>, Without<Player>)>,
    mut open: MessageWriter<OpenPanel>,
    mut haul: MessageWriter<Haul>,
    (mut pay, mut give, mut crime): (MessageWriter<Pay>, MessageWriter<GiveWeapon>, MessageWriter<Crime>),
    (mut notice, mut sounds): (MessageWriter<Notice>, MessageWriter<PlaySound>),
) {
    let Ok((me, body, seated, dead)) = player.single() else { return };
    if seated || dead || busy.push.is_some() || pressed.focus == Focus::Paused || clock.dt <= 0.0 {
        busy.open = busy.open.filter(|_| !seated && !dead);
        return;
    }
    let here = Vec2::new(body.at.x, body.at.z);
    if clear.0.iter().any(|(at, reach)| at.distance_squared(here) < reach * reach) {
        busy.open = None;
        return;
    }
    let mut best: Option<(f32, Entity)> = None;
    for (car, at, vehicle, motion, ..) in &cars {
        if at.at.distance_squared(body.at) > 64.0
            || (at.at.y - body.at.y).abs() > 0.6
            || at.velocity.length_squared() > 0.25
            || vehicle.shape <= 0.0
            || vehicle.on_fire
            || *motion == Motion::Guided
            || vehicle.seats[0].is_some()
        {
            continue;
        }
        let Some(shape) = shapes.0.get(&vehicle.model) else { continue };
        let Some(lock) = shape.plan.boot_at() else { continue };
        let far = local(at, body.at).distance(Vec2::new(lock.x, lock.z - shape.middle - 0.5));
        let reach = if busy.open == Some(car) { boot::LEAVES } else { boot::REACH };
        if far < reach && best.is_none_or(|b| far < b.0) {
            best = Some((far, car));
        }
    }
    let Some((_, car)) = best else {
        busy.open = None;
        return;
    };
    let Ok((_, at, vehicle, _, trunk, owned)) = cars.get_mut(car) else { return };
    let mine = owned || vehicle.keeper == Keeper::Player;
    let use_it = pressed.focus == Focus::Game && pressed.now(Action::Interact) && busy.hinted;
    busy.offered = true;
    // Something more important may be here too.
    let mut ours = |text: String| {
        prompt.offer(RANK, text.as_str());
        let used = use_it && prompt.text == text;
        if used {
            Busy::uses(&mut pressed);
        }
        used
    };
    let inside = || boxes.stowed.iter().filter(|b| b.0 == car);
    if busy.open != Some(car) {
        if ours("E  OPEN THE BOOT".into()) {
            busy.open = Some(car);
            let found = trunk.map_or_else(
                || {
                    let full = !mine && boots.opened.first(clock.day, Vec2::new(at.at.x, at.at.z));
                    let found = boot::find(seed(vehicle), Sort::of(vehicle)).filter(|_| full);
                    commands.entity(car).try_insert(Trunk(found));
                    found
                },
                |t| t.0,
            );
            if found.is_none() && inside().next().is_none() && boxes.carried.is_none() {
                notice.write(Notice { text: "THE BOOT IS EMPTY".into(), big: false, answer: true });
            }
            sounds.write(sound("boot", at.at + Vec3::Y, 0.5));
        }
        return;
    }
    let mut hold = |slot: usize, seconds: f32| open.write(OpenPanel { car, slot, seconds });
    let found = trunk.as_ref().and_then(|t| t.0);
    let shut = match boot::hand(boxes.carried.is_some(), found.is_some(), inside().count()) {
        Hand::PutIn => {
            let name = boxes.carried.as_ref().map_or("BOX", |b| b.0.as_str()).to_uppercase();
            if ours(format!("E  PUT THE {name} IN THE BOOT")) {
                haul.write(Haul::Into(car));
                sounds.write(sound("pickup", at.at + Vec3::Y, 0.6));
            }
            false
        }
        Hand::Find => {
            if let (Some(found), Some(mut trunk)) = (found, trunk)
                && ours(format!("E  TAKE THE {}", found.name().to_uppercase()))
            {
                trunk.0 = None;
                match found {
                    Find::Cash(amount) => _ = pay.write(Pay { amount, why: "Found in a car".into() }),
                    Find::Goods(name, worth) => _ = haul.write(Haul::New { car: None, name: name.into(), worth }),
                    Find::FirstAid => _ = give.write(GiveWeapon { who: me, weapon: "medkit".into(), rounds: 50 }),
                    Find::Weapon(id, rounds) => _ = give.write(GiveWeapon { who: me, weapon: id.into(), rounds }),
                }
                sounds.write(sound("pickup", at.at + Vec3::Y, 0.7));
                // Whether anybody saw it is for the police to find out.
                crime.write(Crime { kind: CrimeKind::Burglary, by: me, victim: None, at: body.at });
            }
            false
        }
        Hand::TakeOut => {
            let name = inside().next_back().map_or("BOX", |b| b.1.as_str()).to_uppercase();
            if ours(format!("E  TAKE THE {name}")) {
                haul.write(Haul::OutOf(car));
                sounds.write(sound("pickup", at.at + Vec3::Y, 0.6));
            }
            false
        }
        Hand::Shut => ours("E  SHUT THE BOOT".into()),
    };
    if shut {
        busy.open = None;
    } else {
        // It falls shut by itself when nobody holds it any more.
        hold(BOOT, 0.4);
        hold(BOOT_RIGHT, 0.4);
    }
}

/// How near the player is to one of the own cars before the shared boxes come into it: well before a hand reaches its boot.
const COMES: f32 = 12.0;

/// Keeps what is in the player's own cars for when they come back from the garage, and for the save. The boxes of the shared boot
/// lie in one car at a time: in the one that the player is at.
pub(super) fn keep(
    mut commands: Commands,
    clock: Res<Clock>,
    (boxes, fleet, busy): (Res<Boxes>, Res<Fleet>, Res<Busy>),
    mut boots: ResMut<Boots>,
    mut parts: ResMut<SaveParts>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    me: Query<&Body, With<Player>>,
    cars: Query<(Entity, &Body, Option<&Owned>, Option<&Stocked>), (Or<(With<Owned>, With<Stocked>)>, Without<Player>)>,
    mut haul: MessageWriter<Haul>,
) {
    let (boots, now) = (&mut *boots, clock.seconds);
    if restored.read().count() > 0 {
        let saved = parts.0.get(KEY).and_then(|v| serde_json::from_value(v.clone()).ok());
        (boots.kept, boots.wait) = (saved.unwrap_or_default(), now + ANSWERED);
        let (day, at) = parts.0.get(OPENED).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        boots.opened = Opened { day, at };
        for (car, ..) in &cars {
            commands.entity(car).try_remove::<Stocked>();
        }
    } else if now >= boots.wait {
        let holder = cars.iter().find(|c| c.3.is_some_and(|s| s.id == SHARED)).map(|c| c.0);
        let shared = || cars.iter().filter(|c| c.2.is_some_and(|o| o.0 == SHARED));
        let far = |b: &Body| me.iter().next().map_or(f32::MAX, |m| m.at.distance(b.at));
        let near = shared().map(|c| (far(c.1), c.0)).min_by(|a, b| a.0.total_cmp(&b.0));
        let at_hand = busy.open.filter(|car| shared().any(|c| c.0 == *car)).or(near.filter(|n| n.0 < COMES).map(|n| n.1));
        let stays = holder.filter(|h| shared().any(|c| c.0 == *h));
        let to = at_hand.or(stays).or(near.map(|n| n.1));
        if let Some(to) = to.filter(|to| holder != Some(*to)) {
            commands.entity(to).try_insert(Stocked { at: now, id: SHARED });
            if let Some(from) = holder {
                haul.write(Haul::Over { from, to: Some(to) });
                commands.entity(from).try_remove::<Stocked>();
            } else {
                put(&mut haul, to, boots.kept.get(&SHARED));
            }
        } else if let (Some(from), None) = (holder, to) {
            // The last one was sold. What was in its boot waits for the next.
            haul.write(Haul::Over { from, to: None });
            commands.entity(from).try_remove::<Stocked>();
        }
        for (car, _, id, stocked) in &cars {
            match (id, stocked) {
                (Some(id), None) if id.0 != SHARED => {
                    commands.entity(car).try_insert(Stocked { at: now, id: id.0 });
                    put(&mut haul, car, boots.kept.get(&id.0));
                }
                (Some(id), Some(s)) if id.0 == s.id && now > s.at + ANSWERED && (s.id != SHARED || to == Some(car)) => {
                    let there = || boxes.stowed.iter().filter(|b| b.0 == car);
                    let known = boots.kept.get(&id.0).map_or(&[][..], Vec::as_slice);
                    if !there().map(|b| (&b.1, b.2)).eq(known.iter().map(|b| (&b.0, b.1))) {
                        boots.kept.insert(id.0, there().map(|b| (b.1.clone(), b.2)).collect());
                    }
                }
                // Registered: what it holds comes to the rest as soon as he is at it.
                (Some(_), Some(s)) if s.id != SHARED && id.is_some_and(|o| o.0 == SHARED) && holder.is_some_and(|h| h != car) => {
                    if to != Some(car)
                        && let Some(to) = to
                    {
                        haul.write(Haul::Over { from: car, to: Some(to) });
                        commands.entity(car).try_remove::<Stocked>();
                    }
                }
                _ => {}
            }
        }
    }
    if saving.read().count() > 0 {
        boots.kept.retain(|id, boxes| (*id == SHARED || fleet.0.contains(id)) && !boxes.is_empty());
        if let Ok(v) = serde_json::to_value(&boots.kept) {
            parts.0.insert(KEY.into(), v);
        }
        parts.0.remove(OPENED);
        if !boots.opened.at.is_empty()
            && let Ok(v) = serde_json::to_value((boots.opened.day, &boots.opened.at))
        {
            parts.0.insert(OPENED.into(), v);
        }
    }
}

fn put(haul: &mut MessageWriter<Haul>, car: Entity, kept: Option<&Vec<(String, i64)>>) {
    for (name, worth) in kept.into_iter().flatten() {
        haul.write(Haul::New { car: Some(car), name: name.clone(), worth: *worth });
    }
}
