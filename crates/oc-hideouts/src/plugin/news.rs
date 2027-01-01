//! Answers: who fell, what missions want, the save, and how everything is doing.

use super::*;
use crate::{build::Block, stash::REFILL, turf::CORNERS};
use serde::Deserialize;

/// The list of all hideouts as others see it.
pub(super) fn list() -> Hideouts {
    let one = |l: &'static Layout| Hideout {
        id: l.id,
        name: l.name,
        group: l.group.id,
        group_name: l.group.name,
        at: l.at,
        radius: l.radius(),
        ways_in: l.ways.clone(),
        heart: l.heart,
        marks: l.marks.clone(),
        mood: Mood::Calm,
        guards: 0,
        of: 0,
        known: false,
        inside: false,
        back_on: None,
        reserved_by: String::new(),
    };
    Hideouts(LAYOUTS.iter().map(one).collect())
}

pub(crate) fn falls(
    mut gangs: ResMut<Gangs>,
    a: Around,
    mut hurts: MessageReader<Hurt>,
    mut deaths: MessageReader<Died>,
    mut setbacks: MessageReader<Setback>,
    mut commands: Commands,
) {
    let g = &mut *gangs;
    let now = a.clock.seconds;
    let me = a.me.single().ok().map(|m| (m.0, m.1.at));
    // Who fell, by whose hand, and whether for good.
    let mut fell: Vec<(Entity, bool, bool)> = Vec::new();
    for h in hurts.read() {
        let Some((i, k)) = find(g, h.who) else { continue };
        let by_player = me.filter(|m| h.by == Some(m.0));
        // Combat's hold from behind puts somebody to sleep and does not hurt.
        if by_player.is_some() {
            g.sites[i].fall_out();
        }
        if h.amount == 0.0 && h.how == Harm::Fist {
            fell.push((h.who, false, by_player.is_some()));
            continue;
        }
        let Some((_, at)) = by_player else { continue };
        let site = &mut g.sites[i];
        site.hostile_until = now + 30.0;
        let visit = site.open(now);
        visit.last = visit.last.max(now + 8.0);
        let mut news = Vec::new();
        if let Some(squad) = &mut site.squad {
            squad.struck(k, at, now, &mut news);
        }
        if news.contains(&News::Seen) {
            site.open(now).known.seen = true;
            g.told.push((i, What::Seen));
        }
    }
    fell.extend(deaths.read().map(|d| (d.who, true, me.is_some_and(|m| d.by == Some(m.0)))));
    for (who, dead, by_player) in fell {
        let Some((i, k)) = find(g, who) else { continue };
        let site = &mut g.sites[i];
        let Some(squad) = &mut site.squad else { continue };
        let was = squad.guards[k].down;
        if was.is_some_and(|d| d.dead) {
            continue;
        }
        squad.fell(k, dead, now);
        let left = squad.standing() as u32;
        if by_player {
            let visit = site.open(now);
            visit.last = visit.last.max(now);
            visit.known.dead += u32::from(dead);
        }
        if was.is_none() {
            g.told.push((i, What::GuardDown { dead, left }));
            if left == 0
                && let Some(visit) = &mut site.visit
                && !std::mem::replace(&mut visit.known.cleared, true)
            {
                g.told.push((i, What::Cleared));
                g.turf.emptied.push(i);
            }
        }
    }
    if setbacks.read().count() > 0 {
        // The police keep the box. After a death it lies where the player fell.
        if g.carried.take().is_some()
            && let Some((me, _)) = me
        {
            commands.entity(me).try_remove::<Carries>();
        }
        for i in 0..g.sites.len() {
            leave(&mut g.sites[i], i, &mut g.ledger, a.clock.day, &mut g.told, false);
            if let Some(squad) = &mut g.sites[i].squad {
                squad.calm(&mut Vec::new());
            }
        }
    }
}

fn find(g: &Gangs, who: Entity) -> Option<(usize, usize)> {
    g.sites.iter().enumerate().find_map(|(i, s)| Some((i, s.who(who)?)))
}

/// The player got into a car: the box goes in too, and a car of ours is ours no longer.
pub(crate) fn cars(mut gangs: ResMut<Gangs>, a: Around, mut got_in: MessageReader<GotIn>, mut out: Out) {
    let g = &mut *gangs;
    let Ok((me, ..)) = a.me.single() else { return };
    for got in got_in.read().filter(|got| got.who == me) {
        if let Some(load) = g.carried.take() {
            out.commands.entity(me).try_remove::<Carries>();
            g.stowed.push((got.car, load));
        }
        for (l, site) in LAYOUTS.iter().zip(&mut g.sites) {
            if site.key_car == Some(got.car) {
                site.key_car = None;
                site.stale = true;
                let keys = l.loot.iter().filter(|x| x.what == crate::layout::What::Key);
                g.ledger.of(l.id).taken.extend(keys.map(|x| x.id.to_string()));
            } else if site.ride.as_ref().is_some_and(|r| r.car == Some(got.car)) {
                if let Some(ride) = &mut site.ride {
                    (ride.car, ride.out, ride.at) = (None, true, f64::NEG_INFINITY);
                }
            } else {
                continue;
            }
            out.release.write(Release { entity: got.car, to: "core" });
        }
    }
}

/// A hideout is cleared out of sight: its people are gone, its posts are empty, and `Cleared` comes from that state.
pub(crate) fn clears(mut gangs: ResMut<Gangs>, a: Around, mut clear: MessageReader<ClearHideout>, mut out: Out) {
    let g = &mut *gangs;
    let day = a.clock.day;
    for c in clear.read() {
        let Some(i) = Layout::find(&c.hideout) else { continue };
        let l = &LAYOUTS[i];
        let r = g.ledger.of(l.id);
        r.empty = (0..l.guards.len() as u8).collect();
        r.robbed = day;
        if r.back_on.is_none() {
            r.back_on = Some(day + REFILL);
        }
        g.sites[i].disband(&mut out);
        g.told.push((i, What::Cleared));
        g.turf.emptied.push(i);
    }
}

pub(crate) fn missions(
    mut gangs: ResMut<Gangs>,
    a: Around,
    mut reserve: MessageReader<Reserve>,
    mut free: MessageReader<Unreserve>,
    mut place: MessageReader<PlaceThing>,
    mut alarm: MessageReader<SetAlarm>,
    mut truce: MessageReader<SetTruce>,
    mut reserved: MessageWriter<Reserved>,
    mut out: Out,
) {
    let g = &mut *gangs;
    let now = a.clock.seconds;
    for m in free.read() {
        for site in g.sites.iter_mut().filter(|s| s.reserved_by == m.by) {
            site.reserved_by.clear();
            site.truce = false;
            if site.lasting {
                site.make_peace();
            }
            site.stale = true;
            site.things.retain(|t| t.by != m.by);
        }
    }
    let me = a.me.single().map_or(Vec3::ZERO, |m| m.1.at);
    for m in reserve.read() {
        let mut order: Vec<usize> = (0..LAYOUTS.len()).filter(|i| m.hideout.is_empty() || LAYOUTS[*i].id == m.hideout).collect();
        order.sort_by(|x, y| LAYOUTS[*x].at.distance(me).total_cmp(&LAYOUTS[*y].at.distance(me)));
        let any = m.hideout.is_empty();
        let mut refused = "unknown";
        let mut chosen = None;
        for i in order {
            let (site, l) = (&g.sites[i], &LAYOUTS[i]);
            let robbed = g.ledger.places.get(l.id).is_some_and(|r| r.back_on.is_some());
            if !site.reserved_by.is_empty() && site.reserved_by != m.by || any && robbed && !m.fresh {
                refused = "taken";
            } else if (m.fresh || any) && site.visit.is_some() {
                refused = "inside";
            } else {
                chosen = Some(i);
                break;
            }
        }
        let hideout = chosen.map_or(m.hideout.clone(), |i| LAYOUTS[i].id.to_string());
        if let Some(i) = chosen {
            let site = &mut g.sites[i];
            site.reserved_by = m.by.clone();
            refused = "";
            if m.fresh {
                g.ledger.of(&hideout).fresh();
                site.truce = false;
                site.disband(&mut out);
                site.stale = true;
            }
        }
        reserved.write(Reserved { by: m.by.clone(), hideout, refused });
    }
    for m in place.read() {
        let Some(i) = Layout::find(&m.hideout).filter(|i| g.sites[*i].reserved_by == m.by) else {
            warn!("{}: {} is not reserved, {} was not placed", m.by, m.hideout, m.key);
            continue;
        };
        let (l, site) = (&LAYOUTS[i], &mut g.sites[i]);
        let at = match m.spot {
            Spot::Heart => l.heart,
            Spot::Shelf(n) => l.shelves.get(usize::from(n)).or(l.shelves.last()).copied().unwrap_or(l.heart),
            Spot::At(p) => site.nav().and_then(|n| Some(n.nodes[n.nearest(p, 4.0)? as usize].at)).unwrap_or(p),
        };
        site.things.retain(|t| t.key != m.key);
        site.things.push(Thing { by: m.by.clone(), key: m.key.clone(), name: m.name.clone(), at });
        site.stale = true;
    }
    for m in alarm.read() {
        let Some(site) = Layout::find(&m.hideout).map(|i| &mut g.sites[i]) else { continue };
        if m.on {
            site.truce = false;
            site.lasting &= !site.reserved_by.is_empty();
        }
        let Some(squad) = &mut site.squad else { continue };
        let mut news = Vec::new();
        if m.on { squad.raise(None, now, &mut news) } else { squad.calm(&mut news) }
    }
    for m in truce.read() {
        let Some(site) = Layout::find(&m.hideout).map(|i| &mut g.sites[i]) else { continue };
        site.truce = m.on;
        if site.reserved_by.is_empty() {
            site.lasting = m.on;
        }
        if m.on {
            site.make_peace();
        }
    }
}

pub(crate) fn saves(
    mut gangs: ResMut<Gangs>,
    mut parts: ResMut<SaveParts>,
    mut saving: MessageReader<Saving>,
    mut restored: MessageReader<Restored>,
    clock: Res<Clock>,
    mut blips: ResMut<Blips>,
    me: Query<Entity, With<Player>>,
    mut out: Out,
) {
    if saving.read().count() > 0
        && let Ok(v) = serde_json::to_value(&gangs.ledger)
    {
        parts.0.insert(US.into(), v);
    }
    if restored.read().count() == 0 {
        return;
    }
    let g = &mut *gangs;
    for site in &mut g.sites {
        site.disband(&mut out);
        site.fall_out();
        site.reserved_by.clear();
        site.things.clear();
        site.stale = true;
    }
    for (key, ..) in &g.loose {
        out.blocks.write(Blocks { key: format!("hideouts/box/loot/{key}"), blocks: Vec::<Block>::new() });
    }
    if let Some(h) = g.hunt.take() {
        h.go_home(&mut out);
    }
    g.turf.go_home(&mut out);
    if let Ok(me) = me.single() {
        out.commands.entity(me).try_remove::<Carries>();
    }
    let sites = std::mem::take(&mut g.sites);
    let ledger = parts.0.get(US).and_then(|v| Ledger::deserialize(v).ok());
    *g = Gangs { sites, boxes: g.boxes, ledger: ledger.unwrap_or_else(|| Ledger { day: clock.day, ..default() }), ..default() };
    blips.0.retain(|k, _| !k.starts_with("hideouts/"));
}

/// How everything is doing, for everybody else.
pub(crate) fn tell(
    mut gangs: ResMut<Gangs>,
    a: Around,
    mut news: MessageWriter<HideoutNews>,
    mut hideouts: ResMut<Hideouts>,
    mut noticed: ResMut<Noticed>,
    mut lamps: ResMut<Lamps>,
    mut blips: ResMut<Blips>,
    mut lit: Local<Vec<bool>>,
) {
    let g = &mut *gangs;
    let now = a.clock.seconds;
    for (i, what) in g.told.drain(..) {
        news.write(HideoutNews { hideout: LAYOUTS[i].id.into(), by: g.sites[i].reserved_by.clone(), what });
    }
    let me = a.me.single().ok().filter(|m| !m.3).map(|m| m.1.at);
    let mut eye = Noticed::default();
    for (i, l) in LAYOUTS.iter().enumerate() {
        let site = &g.sites[i];
        let r = g.ledger.of(l.id);
        let mood = match site.squad.as_ref().map_or(0, |s| s.mood(now)) {
            0 => Mood::Calm,
            1 => Mood::Curious,
            2 => Mood::Searching,
            _ => Mood::Alarmed,
        };
        let (guards, of) = match &site.squad {
            Some(s) => (s.standing() as u32, s.guards.len() as u32),
            None => (r.posts(l).len() as u32, r.posts(l).len() as u32),
        };
        let inside = me.is_some_and(|p| l.holds(p, 0.0));
        let h = &hideouts.0[i];
        if (h.mood, h.guards, h.of, h.known, h.inside, h.back_on) != (mood, guards, of, r.known, inside, r.back_on)
            || h.reserved_by != site.reserved_by
        {
            let h = &mut hideouts.0[i];
            (h.mood, h.guards, h.of, h.known, h.inside, h.back_on) = (mood, guards, of, r.known, inside, r.back_on);
            h.reserved_by.clone_from(&site.reserved_by);
        }
        let key = format!("hideouts/{}", l.id);
        // Where he is a guest, or at home, there is no enemy.
        let enemy = r.known && !site.truce;
        if enemy != blips.0.contains_key(&key) {
            if enemy {
                blips.0.insert(key, Blip { at: l.at, icon: BlipIcon::Enemy, far: false });
            } else {
                blips.0.remove(&key);
            }
        }
        if let Some(squad) = &site.squad
            && me.is_some_and(|p| l.away(p) < 14.0 && l.reaches(p.y, 9.0))
        {
            let most = squad.guards.iter().filter(|q| q.up()).max_by(|x, y| x.notice.total_cmp(&y.notice));
            // Whoever only walks past has nothing to fear.
            let passes = mood == Mood::Calm && !me.is_some_and(|p| l.holds(p, 1.0));
            let notice = most.filter(|_| !passes).map_or(0.0, |q| q.notice);
            eye = Noticed { notice, from: most.filter(|_| notice > 0.0).map(|q| q.at), mood, near: true };
        }
    }
    noticed.set_if_neq(eye);

    let dark = a.day() < 0.6;
    // Last the corners of the streets, all together.
    let on: Vec<bool> = g.sites.iter().map(|s| dark && !s.lights_out).chain([dark]).collect();
    if *lit != on {
        let bulbs = LAYOUTS.iter().zip(&on).filter(|(_, on)| **on).flat_map(|(l, _)| &l.bulbs);
        let corners = CORNERS.iter().filter(|_| dark).map(|c| (c.bulb(), 6.0));
        lamps.0 = bulbs.map(|b| (b.at, b.reach)).chain(corners).map(|(at, reach)| Lamp { at, reach, colour: 0xffe2a8 }).collect();
        *lit = on;
    }
}
