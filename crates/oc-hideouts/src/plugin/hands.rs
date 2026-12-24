//! What the player does with his hands there: safe, loot, boxes, people on the ground, the fuse box, stones and whistles.

use super::*;
use crate::{
    layout::What as Kind,
    sense::{in_hand, yaw_to},
};

/// Above what the crowd says, below what a mission wants.
const RANK: u8 = 7;
/// Seconds at the safe; less when the boss is on the ground and his key is at hand.
const CRACK: (f32, f32) = (7.0, 3.0);
/// The dial turns this often.
const DIAL: f32 = 0.55;
/// Walking with a box, and with somebody by the shoulders.
const LADEN: (f32, f32) = (1.6, 1.0);
/// Nobody drags somebody who is this far away.
const TORN: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    Safe(usize),
    Loot(usize, usize),
    Thing(usize, usize),
    Body(usize, usize),
    Fuse(usize),
    Loose(usize),
    /// The hideout, its lift, and the end that the player stands at.
    Lift(usize, usize, usize),
}

/// Slows the player down. After everybody has said how they want to walk.
pub(crate) fn burden(gangs: Res<Gangs>, mut me: Query<&mut Walk, With<Player>>) {
    let most = match (gangs.dragged, gangs.carried) {
        (Some(_), _) => LADEN.1,
        (_, Some(_)) => LADEN.0,
        _ => return,
    };
    if let Ok(mut walk) = me.single_mut() {
        (walk.speed, walk.jump) = (walk.speed.min(most), false);
    }
}

/// What is in reach, the nearest first.
fn target(g: &mut Gangs, at: Vec3, world: &Solids) -> Option<Target> {
    let mut best: Option<(f32, Target)> = None;
    // Somebody who lies before the safe does not hide it.
    let mut body: Option<(f32, Target)> = None;
    let mut offer = |p: Vec3, reach: f32, what: Target| {
        let far = flat(p - at).length();
        if far < reach && (p.y - at.y).abs() < 1.4 && best.is_none_or(|b| far < b.0) && in_hand(world, at, p) {
            best = Some((far, what));
        }
    };
    let busy = g.carried.is_some();
    for (i, l) in LAYOUTS.iter().enumerate().filter(|(_, l)| l.away(at) < 3.0) {
        let taken = &g.ledger.of(l.id).taken;
        let there = |id: &str| !taken.iter().any(|t| t == id);
        for (k, x) in l.loot.iter().enumerate().filter(|(_, x)| there(x.id)) {
            match x.what {
                Kind::Safe => offer(l.safe, 1.6, Target::Safe(i)),
                Kind::Goods if busy => {}
                _ => offer(x.at, 1.5, Target::Loot(i, k)),
            }
        }
        let site = &g.sites[i];
        for (k, t) in site.things.iter().enumerate() {
            offer(t.at, 1.5, Target::Thing(i, k));
        }
        for (k, lift) in l.lifts.iter().enumerate() {
            lift.ends.iter().enumerate().for_each(|(end, e)| offer(e.1, 1.1, Target::Lift(i, k, end)));
        }
        if !site.lights_out && site.squad.is_some() {
            offer(l.fuse, 1.0, Target::Fuse(i));
        }
        for (k, d) in site.squad.iter().flat_map(|s| s.guards.iter().enumerate()) {
            let far = flat(d.at - at).length();
            if d.down.is_some()
                && !busy
                && far < 1.2
                && (d.at.y - at.y).abs() < 1.4
                && body.is_none_or(|b| far < b.0)
                && in_hand(world, at, d.at)
            {
                body = Some((far, Target::Body(i, k)));
            }
        }
    }
    if !busy {
        for (k, (_, p, _)) in g.loose.iter().enumerate() {
            offer(*p, 1.4, Target::Loose(k));
        }
    }
    best.or(body).map(|b| b.1)
}

type Mine<'w, 's> = Query<'w, 's, (&'static Body, &'static mut Vehicle), Without<Player>>;

pub(crate) fn hands(mut gangs: ResMut<Gangs>, a: Around, mut cars: Mine, mut prompt: ResMut<Prompt>, mut out: Out) {
    let g = &mut *gangs;
    let Ok((me, body, seated, dead)) = a.me.single() else { return };
    if g.dragged.is_some() && (!a.pressed.is(Action::Interact) || dead || seated.is_some()) {
        drop_body(g, me, &mut out);
    }
    if dead && g.carried.is_some() {
        put_down(g, me, body, a.solids(), &mut out);
    }
    if dead || seated.is_some() || !a.free() {
        g.hold = (None, 0.0);
        return;
    }
    let now = a.clock.seconds;
    let use_it = a.pressed.now(Action::Interact);

    if let Some(who) = g.dragged {
        pull(g, who, (me, body), a.solids(), &mut out);
        prompt.offer(RANK, "HOLD E  DRAG");
        return;
    }
    lure(g, &a, body, &mut out);
    if takes_down(g, &a) {
        prompt.offer(RANK - 1, "V  TAKE DOWN");
    }

    let Some(what) = target(g, body.at, a.solids()) else {
        g.hold = (None, 0.0);
        if g.carried.is_some() {
            prompt.offer(RANK - 1, "E  PUT IT DOWN");
            if use_it && prompt.read("E  PUT IT DOWN") {
                put_down(g, me, body, a.solids(), &mut out);
            }
        }
        return;
    };
    // Safe and body want the key held; letting go or turning to something else starts anew.
    let held = a.pressed.is(Action::Interact) && (use_it || g.hold.0 == Some(what));
    g.hold = if held { (Some(what), g.hold.1 + a.clock.dt) } else { (None, 0.0) };
    if g.hold.0 != Some(what) || use_it {
        g.hold.1 = 0.0;
    }
    match what {
        Target::Safe(i) => {
            let quick = g.sites[i].squad.as_ref().is_none_or(|s| !s.guards.iter().any(|x| x.boss && x.down.is_none()));
            let need = if quick { CRACK.1 } else { CRACK.0 };
            if held {
                let turns = |seconds: f32| (seconds / DIAL) as u32;
                if use_it || turns(g.hold.1) != turns(g.hold.1 - a.clock.dt) {
                    out.sound("safe_dial", LAYOUTS[i].safe + Vec3::Y * 0.6, 0.7);
                }
                prompt.offer(RANK, format!("CRACKING THE SAFE  {:.0} %", (g.hold.1 / need * 100.0).min(99.0)));
            } else {
                prompt.offer(RANK, "HOLD E  CRACK THE SAFE");
            }
            if g.hold.1 >= need
                && let Some(k) = LAYOUTS[i].loot.iter().position(|x| x.what == Kind::Safe)
            {
                g.hold = (None, 0.0);
                take(g, i, k, me, now, &mut cars, &mut out);
            }
        }
        Target::Loot(i, k) => {
            let x = &LAYOUTS[i].loot[k];
            let name = if x.what == Kind::Arms { x.name.replace('_', " ") } else { x.name.into() };
            let line = format!("E  {}", stash::title(x.what, &name));
            prompt.offer(RANK, line.as_str());
            if use_it && prompt.read(&line) {
                take(g, i, k, me, now, &mut cars, &mut out);
            }
        }
        Target::Thing(i, k) => {
            let line = format!("E  TAKE {}", g.sites[i].things[k].name.to_uppercase());
            prompt.offer(RANK, line.as_str());
            if use_it && prompt.read(&line) {
                let t = g.sites[i].things.remove(k);
                g.sites[i].stale = true;
                g.told.push((i, What::ThingTaken { key: t.key }));
                out.sound("pickup", t.at, 0.7);
            }
        }
        Target::Fuse(i) => {
            prompt.offer(RANK, "E  LIGHTS OFF");
            if use_it
                && prompt.read("E  LIGHTS OFF")
                && let Some(squad) = &mut g.sites[i].squad
            {
                (squad.lights_out, g.sites[i].lights_out) = (true, true);
                out.sound("switch", LAYOUTS[i].fuse, 0.8);
            }
        }
        Target::Loose(k) => {
            let line = format!("E  CARRY THE {}", g.loose[k].2.name.to_uppercase());
            prompt.offer(RANK, line.as_str());
            if use_it && prompt.read(&line) {
                let (key, _, load) = g.loose.remove(k);
                out.blocks.write(Blocks { key: format!("hideouts/box/loot/{key}"), blocks: Vec::new() });
                carry(g, me, load, &mut out);
            }
        }
        Target::Lift(i, k, end) => {
            let (there, at, yaw) = LAYOUTS[i].lifts[k].ends[1 - end];
            let line = format!("E  LIFT TO {}", there.to_uppercase());
            prompt.offer(RANK, line.as_str());
            if use_it && prompt.read(&line) {
                out.teleport.write(Teleport { who: me, at, yaw });
                out.sound("door", at + Vec3::Y, 0.6);
            }
        }
        Target::Body(i, k) => {
            prompt.offer(RANK - 1, "HOLD E  DRAG");
            if g.hold.1 > 0.25 {
                g.hold = (None, 0.0);
                let who = g.sites[i].souls[k].entity;
                g.dragged = Some(who);
                out.commands.entity(who).try_insert(Dragged);
                out.commands.entity(me).try_insert(Carries { what: "somebody" });
            }
        }
    }
}

fn take(g: &mut Gangs, i: usize, k: usize, me: Entity, now: f64, cars: &mut Mine, out: &mut Out) {
    let l = &LAYOUTS[i];
    let x = &l.loot[k];
    let r = g.ledger.of(l.id);
    r.taken.push(x.id.into());
    let worth = if x.what == Kind::Safe { r.worth(x.worth, i as u64) } else { x.worth };
    let site = &mut g.sites[i];
    site.stale = true;
    site.fall_out();
    // Before their eyes there is nothing to talk about.
    if site.squad.as_ref().is_some_and(|s| s.guards.iter().any(|q| q.up() && q.sees)) {
        site.hostile_until = now + 30.0;
    }
    let visit = site.open(now);
    visit.last = visit.last.max(now);
    visit.known.worth += worth;
    visit.known.safe |= x.what == Kind::Safe;
    g.told.push((i, What::Looted { loot: x.id.into(), worth }));
    out.sound(if x.what == Kind::Safe { "safe" } else { "pickup" }, x.at, 0.8);
    match x.what {
        Kind::Safe | Kind::Cash => out.pay(worth, format!("Taken from {}", l.group.name)),
        Kind::Goods => {
            let load = Load { name: x.name, worth };
            out.answer(format!("SELL IT AT {}", stash::buyer(x.at).0.to_uppercase()));
            carry(g, me, load, out);
        }
        Kind::Arms => {
            let rounds = match x.name {
                "smg" => 90,
                "shotgun" => 20,
                _ => 36,
            };
            out.weapon.write(GiveWeapon { who: me, weapon: x.name.into(), rounds: if gun(x.name) { rounds } else { 1 } });
        }
        Kind::Key => {
            if let Some(car) = g.sites[i].key_car.take()
                && let Ok((_, mut v)) = cars.get_mut(car)
            {
                v.keeper = Keeper::Player;
                out.release.write(Release { entity: car, to: "core" });
                out.answer("THE KEY FITS THE RED CAR HERE. IT IS YOURS");
            }
        }
        Kind::Boat => {
            // Beside the quay, bow to the sea.
            let at = Vec3::new(614.5, 0.0, l.at.z + 10.0);
            out.boat.write(LayBoat { model: x.name, at, yaw: 0.0 });
            out.answer("THE KEY FITS A BOAT AT THE QUAY. IT IS YOURS");
        }
    }
}

fn carry(g: &mut Gangs, me: Entity, load: Load, out: &mut Out) {
    g.carried = Some(load);
    out.commands.entity(me).try_insert(Carries { what: load.name });
}

fn put_down(g: &mut Gangs, me: Entity, body: &Body, world: &Solids, out: &mut Out) {
    let Some(load) = g.carried.take() else { return };
    out.commands.entity(me).try_remove::<Carries>();
    let ahead = Vec2::new(body.yaw.sin(), body.yaw.cos());
    let p = world.slide(flat(body.at) + ahead * 0.85, 0.42, body.at.y + 0.1, body.at.y + 0.7).0;
    let at = Vec3::new(p.x, world.ground(p, body.at.y + 0.5, 0.1), p.y);
    g.boxes += 1;
    let (centre, size) = (at + Vec3::Y * 0.3, Vec3::new(0.7, 0.6, 0.6));
    let block = crate::build::Block { centre, size, yaw: body.yaw, colour: 0xb58a4f, solid: true };
    out.blocks.write(Blocks { key: format!("hideouts/box/loot/{}", g.boxes), blocks: vec![block] });
    g.loose.push((g.boxes, at, load));
}

fn drop_body(g: &mut Gangs, me: Entity, out: &mut Out) {
    if let Some(who) = g.dragged.take() {
        out.commands.entity(who).try_remove::<Dragged>();
        out.commands.entity(me).try_remove::<Carries>();
    }
}

/// The body follows on a short lead, never through a wall.
fn pull(g: &mut Gangs, who: Entity, (my, me): (Entity, &Body), world: &Solids, out: &mut Out) {
    let found = g.sites.iter().find_map(|s| s.squad.as_ref()?.guards.get(s.who(who)?));
    // Whoever wakes up, or is left behind when the police take the player along, is let go.
    let Some(d) = found.filter(|d| d.down.is_some() && flat(d.at - me.at).length() < TORN).map(|d| d.at) else {
        drop_body(g, my, out);
        return;
    };
    let lead = flat(d - me.at);
    if lead.length() > 0.9 {
        let p = flat(me.at) + lead.normalize_or_zero() * 0.9;
        let p = world.slide(p, 0.3, me.at.y + 0.3, me.at.y + 0.9).0;
        let at = Vec3::new(p.x, world.ground(p, me.at.y + 0.5, 0.1), p.y);
        out.teleport.write(Teleport { who, at, yaw: yaw_to(at, me.at) });
    }
}

/// Stones and whistles, near a hideout where nobody is alarmed.
fn lure(g: &mut Gangs, a: &Around, body: &Body, out: &mut Out) {
    let now = a.clock.seconds;
    let near = |(i, l): (usize, &Layout)| l.away(body.at) < 20.0 && g.sites[i].squad.as_ref().is_some_and(|s| !s.alarm);
    if now < g.called_at + 1.2 || !LAYOUTS.iter().enumerate().any(near) {
        return;
    }
    let crouched = a.pressed.is(Action::Crouch);
    if a.pressed.now(Action::Horn) || crouched && a.held.weapon.is_empty() && a.pressed.now(Action::Reload) {
        g.called_at = now;
        g.noises.push(Noise { at: body.at, kind: NoiseKind::Whistle, reach: 15.0 });
        out.sound("whistle", body.at + Vec3::Y * 1.5, 0.5);
    } else if crouched && a.pressed.now(Action::Block) {
        g.called_at = now;
        let (at, seconds) = throw(a.solids(), body.at + Vec3::Y * 1.3, a.view.forward);
        g.stones.push((now + f64::from(seconds), at));
        out.sound("whoosh", body.at + Vec3::Y, 0.3);
        out.sound.write(PlaySound { name: "stone".into(), at: Some(at), volume: 0.9, pitch: 1.0 });
    }
}

/// Where a stone lands, and after how long.
pub(super) fn throw(world: &Solids, from: Vec3, forward: Vec3) -> (Vec3, f32) {
    const STEP: f32 = 0.05;
    let mut at = from;
    let mut v = forward.normalize_or_zero() * 12.0 + Vec3::Y * 3.0;
    for i in 1..60 {
        v.y -= 9.8 * STEP;
        let (way, far) = (v.normalize_or_zero(), v.length() * STEP);
        let free = world.sweep(at, way, far, 0.03);
        let next = at + way * free.min(far);
        let floor = world.ground(flat(next), at.y + 0.1, 0.0);
        if free < far || next.y <= floor {
            return (Vec3::new(next.x, next.y.max(floor), next.z), i as f32 * STEP);
        }
        at = next;
    }
    (at, 3.0)
}

/// Combat would take hold of a guard. A guest who walks upright is not asked to.
fn takes_down(g: &Gangs, a: &Around) -> bool {
    a.takedown.would.is_some_and(|who| {
        let open = |s: &&Site| !s.truce || a.pressed.is(Action::Crouch);
        g.sites.iter().filter(open).any(|s| s.squad.as_ref().zip(s.who(who)).is_some_and(|(q, k)| q.guards.get(k).is_some_and(Guard::up)))
    })
}

/// Sells what the player carries or has in the car.
pub(crate) fn buyers(
    mut gangs: ResMut<Gangs>,
    a: Around,
    mut blips: ResMut<Blips>,
    mut prompt: ResMut<Prompt>,
    cars: Query<&Body, With<Vehicle>>,
    mut out: Out,
) {
    let g = &mut *gangs;
    g.stowed.retain(|(car, _)| cars.contains(*car));
    const MARK: &str = "hideouts/buyer";
    if g.carried.is_none() && g.stowed.is_empty() {
        if blips.0.contains_key(MARK) {
            blips.0.remove(MARK);
        }
        return;
    }
    let Ok((me, body, seated, dead)) = a.me.single() else { return };
    let (_, spot) = stash::buyer(body.at);
    if blips.0.get(MARK).is_none_or(|b| b.at != spot) {
        blips.0.insert(MARK.into(), Blip { at: spot, icon: BlipIcon::Shop, far: true });
    }
    let near = |car: Entity| cars.get(car).is_ok_and(|b| b.at.distance(spot) < 14.0);
    let here = g.carried.is_some() || g.stowed.iter().any(|s| near(s.0));
    let far = body.at.distance(spot);
    let still = flat(body.velocity).length() < 0.6;
    if dead || !here || !a.free() || a.wanted.as_ref().is_some_and(|w| w.stars > 1) || far > if seated.is_some() { 11.0 } else { 3.5 } {
        return;
    }
    if seated.is_none() {
        prompt.offer(RANK + 1, "E  SELL THE GOODS");
        if !a.pressed.now(Action::Interact) || !prompt.read("E  SELL THE GOODS") {
            return;
        }
    } else if !still {
        return;
    }
    let mut sum = 0;
    if let Some(load) = g.carried.take() {
        sum += load.worth;
        out.commands.entity(me).try_remove::<Carries>();
    }
    g.stowed.retain(|(car, load)| {
        let sold = near(*car);
        sum += if sold { load.worth } else { 0 };
        !sold
    });
    out.pay(sum, "Goods sold");
    out.answer(format!("SOLD   +${sum}"));
}
