//! Through a hideout as somebody who does not want to be seen, over the hideout's own map of where one can stand; and what the people
//! there do meanwhile.

use super::*;
use oc_hideouts::{
    layout::{LAYOUTS, Layout},
    nav::{Move, Nav, straight},
    sense::{Prey, daylight, glimpse, light_at},
    wants::{HideoutNews, Hideouts, Hum, Mood, Noticed, Uniform},
};
use std::{cmp::Reverse, collections::BinaryHeap};

type Guard = (Entity, &'static Body, &'static Act, Has<Dead>, Has<Seated>);

#[derive(SystemParam)]
pub(super) struct Folk<'w, 's> {
    guards: Query<'w, 's, Guard, With<Uniform>>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle, &'static Owner)>,
    hums: Query<'w, 's, &'static Body, With<Hum>>,
    hideouts: Res<'w, Hideouts>,
    noticed: Res<'w, Noticed>,
    news: MessageReader<'w, 's, HideoutNews>,
}

#[derive(Default)]
pub(super) struct Prowl {
    nav: Option<(usize, Nav)>,
    light: HashMap<u32, f32>,
    way: VecDeque<(u32, Move)>,
    planned: f64,
    waits: f32,
    /// Where it was when it last got on, and when.
    been: (Vec3, f64),
    last: HashMap<Entity, Vec3>,
    /// Where somebody stepped out of a lift, and when.
    pub jumps: Vec<(f64, Vec3)>,
    /// Those who came by car.
    rode: Vec<Entity>,
    told: f64,
}

fn layout_of(at: Vec3) -> usize {
    (0..LAYOUTS.len()).min_by(|a, b| LAYOUTS[*a].away(at).total_cmp(&LAYOUTS[*b].away(at))).unwrap_or(0)
}

/// `sawgrass-tower/lift_hall`, or three numbers.
pub(super) fn goal(words: &[&str]) -> Option<Vec3> {
    if let Some((id, name)) = words.get(1)?.split_once('/') {
        let l: &Layout = &LAYOUTS[Layout::find(id)?];
        let name = name.replace('_', " ");
        return match name.as_str() {
            "heart" => Some(l.heart),
            "fuse" => Some(l.fuse),
            _ => l.marks.iter().chain(&l.ways).find(|m| m.0 == name).map(|m| m.1),
        };
    }
    let n = |i: usize| words.get(i)?.parse::<f32>().ok();
    Some(Vec3::new(n(1)?, n(2)?, n(3)?))
}

impl Prowl {
    /// Tells of the guards near by.
    pub fn watch(&mut self, folk: &mut Folk, me: Vec3, now: f64) {
        for n in folk.news.read() {
            println!("{now:7.1}  HIDEOUT {} {:?}", n.hideout, n.what);
        }
        for (id, body, _, _, seated) in &folk.guards {
            if seated && !self.rode.contains(&id) {
                println!("{now:7.1}  RIDE {id} at {:.1}", body.at);
                self.rode.push(id);
            }
            if let Some(before) = self.last.insert(id, body.at)
                && (before.y - body.at.y).abs() > 20.0
                && before != Vec3::ZERO
            {
                println!("{now:7.1}  LIFT {id} from {before:.1} to {:.1}", body.at);
                self.jumps.push((now, body.at));
            }
        }
        if now < self.told + 2.5 {
            return;
        }
        let near: Vec<String> = folk
            .guards
            .iter()
            .filter(|g| flat(g.1.at).distance(flat(me)) < 170.0)
            .map(|(id, b, act, dead, seated)| {
                let flags = if dead {
                    " DEAD"
                } else if seated {
                    " in car"
                } else {
                    ""
                };
                format!("{id} {:.1} v{:.1} {act:?}{flags}", b.at, b.velocity.length())
            })
            .collect();
        if near.is_empty() {
            return;
        }
        self.told = now;
        let there = &folk.hideouts.0[layout_of(me)];
        println!(
            "{now:7.1}  me {me:.1} at {} {:?}, {} of {} up, noticed {:.2}, horns {:?}",
            there.id,
            there.mood,
            there.guards,
            there.of,
            folk.noticed.notice,
            folk.hums.iter().map(|b| format!("{:.0} m", b.at.distance(me))).collect::<Vec<_>>()
        );
        near.iter().for_each(|g| println!("             {g}"));
        // What stands around their car.
        if let Some((_, b, ..)) = folk.guards.iter().find(|g| g.4) {
            for (c, v, o) in folk.cars.iter().filter(|c| c.0.at.distance(b.at) < 16.0) {
                let inside = v.seats.iter().flatten().count();
                println!(
                    "             car {} of {} {:.1} yaw {:.2} v{:.1}, {inside} in it",
                    v.model,
                    o.0,
                    c.at,
                    c.yaw,
                    c.velocity.length()
                );
            }
        }
    }

    /// What a script waits for.
    pub fn so(&self, what: &str, folk: &Folk, me: Vec3, since: f64) -> bool {
        let mood = folk.hideouts.0[layout_of(me)].mood;
        match what {
            "alarmed" => mood == Mood::Alarmed,
            "calm" => mood == Mood::Calm,
            "lift" => self.jumps.iter().any(|j| j.0 >= since - 15.0 && (j.1.y - me.y).abs() < 4.0),
            "ride" => folk.guards.iter().any(|g| g.4 && g.1.at.distance(me) < 36.0),
            // By car, or on foot from where the traffic held them up.
            "help" => folk.guards.iter().any(|g| self.rode.contains(&g.0) && !g.3 && g.1.at.distance(me) < 36.0),
            "riders" => folk.guards.iter().any(|g| !g.3 && !g.4 && g.1.at.distance(me) < 40.0),
            _ => true,
        }
    }

    /// True when there. `None` when there is no way.
    pub fn go(&mut self, play: &Play, w: &World, folk: &Folk, hands: &mut Hands, to: Vec3, run: bool) -> Option<bool> {
        let now = w.clock.seconds;
        let world = &w.game.solids;
        if play.t <= w.dt * 1.5 {
            let i = layout_of(to);
            if self.nav.as_ref().is_none_or(|n| n.0 != i) {
                let begun = Instant::now();
                let mut nav = Nav::new(&LAYOUTS[i], world);
                nav.grow(world, usize::MAX);
                println!("{now:7.1}  (map of {}: {} places in {:.2} s)", LAYOUTS[i].id, nav.nodes.len(), begun.elapsed().as_secs_f32());
                self.nav = Some((i, nav));
            }
            self.light.clear();
            self.way.clear();
            (self.planned, self.waits, self.been) = (-1.0, 0.0, (w.me.at, now));
        }
        let (i, nav) = self.nav.as_ref()?;
        let l = &LAYOUTS[*i];
        let day = daylight(w.clock.hour, 0.0);
        let near = |g: &(Vec3, f32), at: Vec3, far: f32| flat(g.0).distance(flat(at)) < far && (g.0.y - at.y).abs() < 3.0;
        let guards: Vec<(Vec3, f32)> = folk.guards.iter().filter(|g| !g.3 && *g.2 != Act::Limp).map(|g| (g.1.at, g.1.yaw)).collect();
        let crouched = !run && guards.iter().any(|g| near(g, w.me.at, 18.0));
        let light = &mut self.light;
        let mut danger = |n: u32| {
            let at = nav.nodes[n as usize].at;
            let mut sum = 0.0;
            for g in guards.iter().filter(|g| near(g, at, 16.0)) {
                let light = *light.entry(n).or_insert_with(|| light_at(world, &l.bulbs, day, at));
                let prey = Prey { at, speed: 1.2, crouched: true, in_car: false, light };
                sum += glimpse(world, g.0, g.1, &prey, 1.3, 0.0);
                if near(g, at, 2.2) {
                    sum += 0.4;
                }
            }
            sum
        };
        let end = nav.nearest(to, 2.0)?;
        let there = nav.nodes[end as usize].at;
        if flat(w.me.at).distance(flat(there)) < 0.45 && (w.me.at.y - there.y).abs() < 0.6 {
            return Some(true);
        }
        if now > self.planned + 0.5 {
            self.planned = now;
            let Some(begin) = nav.nearest(w.me.at, 2.0) else {
                // Outside the map: straight to its edge.
                let far = |n: &usize| nav.nodes[*n].at.distance_squared(w.me.at);
                let edge = (0..nav.nodes.len()).min_by(|a, b| far(a).total_cmp(&far(b)))?;
                self.planned = -1.0;
                let to = nav.nodes[edge].at;
                if play.look(w, hands, w.view.eye + (to - w.me.at).with_y(-0.5).normalize_or_zero() * 10.0) < 0.4 {
                    hands.keys.push(KeyCode::KeyW);
                }
                return (now < self.been.1 + 20.0).then_some(false);
            };
            let mut open = BinaryHeap::from([Reverse((0u32, begin))]);
            let mut came: HashMap<u32, (u32, u32, Move)> = HashMap::from([(begin, (0, begin, Move::Walk))]);
            let mut risk: HashMap<u32, f32> = HashMap::new();
            while let Some(Reverse((cost, n))) = open.pop() {
                if n == end {
                    break;
                }
                if cost > came[&n].0 {
                    continue;
                }
                for &(m, step) in &nav.nodes[n as usize].next {
                    let far = if step == Move::Lift { 5.0 } else { nav.nodes[n as usize].at.distance(nav.nodes[m as usize].at) };
                    let risk = if run { 0.0 } else { *risk.entry(m).or_insert_with(|| danger(m)) };
                    let more = far * if step == Move::Climb { 6.0 } else { 1.0 } * (1.0 + risk * 400.0);
                    let more = cost + (more * 100.0) as u32 + 1;
                    if came.get(&m).is_none_or(|c| more < c.0) {
                        came.insert(m, (more, n, step));
                        open.push(Reverse((more, m)));
                    }
                }
            }
            self.way.clear();
            let mut n = end;
            while let Some(&(_, before, step)) = came.get(&n) {
                self.way.push_front((n, step));
                if before == n {
                    break;
                }
                n = before;
            }
            if self.way.front().is_none_or(|f| f.0 != begin) {
                self.way.clear();
                return None;
            }
        }
        // What was reached is behind.
        while let Some(&(n, step)) = self.way.front() {
            let at = nav.nodes[n as usize].at;
            if step == Move::Lift || flat(at).distance(flat(w.me.at)) > 0.3 || (at.y - w.me.at.y).abs() > 0.6 {
                break;
            }
            self.way.pop_front();
        }
        let Some(&(mut n, step)) = self.way.front() else { return Some(false) };
        if step == Move::Lift {
            if play.t % 1.2 < 0.1 {
                hands.keys.push(KeyCode::KeyE);
            }
            return Some(false);
        }
        // Not from corner to corner of the grid where it is even and free.
        for &(m, _) in self.way.iter().take(12).take_while(|s| s.1 == Move::Walk) {
            if straight(world, w.me.at, nav.nodes[m as usize].at) {
                n = m;
            }
        }
        let next = nav.nodes[n as usize].at;
        if crouched {
            hands.keys.push(KeyCode::KeyC);
            // Somebody looks: wait until they turn away, but not for ever.
            let here = nav.nearest(w.me.at, 1.0).map_or(0.0, &mut danger);
            let soon = self.way.iter().take(4).map(|s| danger(s.0)).fold(0.0, f32::max);
            if here < 0.01 && soon > 0.01 && self.waits < 14.0 {
                self.waits += w.dt;
                self.been = (w.me.at, now);
                return Some(false);
            }
            if soon < 0.01 {
                self.waits = 0.0;
            }
        }
        let way = (flat(next) - w.at()).normalize_or_zero();
        let off = play.look(w, hands, w.view.eye + Vec3::new(way.x, -0.12, way.y) * 10.0);
        if off < 0.4 {
            hands.keys.push(KeyCode::KeyW);
            if run {
                hands.keys.push(KeyCode::ShiftLeft);
            }
        }
        let up = next.y - w.me.at.y > 0.36 && flat(next).distance(w.at()) < 1.0;
        if self.been.0.distance(w.me.at) > 0.3 {
            self.been = (w.me.at, now);
        }
        let stuck = now - self.been.1 > 3.0;
        if stuck {
            println!("{now:7.1}  (hangs at {:.2}, wants to {next:.2})", w.me.at);
            self.been.1 = now;
        }
        if up && play.t % 0.7 < 0.1 || stuck {
            hands.keys.push(KeyCode::Space);
        }
        Some(false)
    }
}
