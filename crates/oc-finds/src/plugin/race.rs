//! Stunt jumps and time trials, for whoever sits at a wheel or at the controls.

use super::*;
use crate::{
    clock,
    jumps::{self, News, SHOW, SLOW, Sample},
    ramps::RAMPS,
    trials::{self, COURSES, Kind, Medal},
};

/// Shops, garages and passengers come before a time trial, and everything before a word about a ramp.
const START: u8 = 14;
const LINE: u8 = 4;
/// Narrower than any car.
const BIKE: f32 = 0.55;
/// Where the front wheels are, from the middle to the bumper.
const FRONT: f32 = 0.65;
/// A touch in the air that counts, in m/s.
const TOUCH: f32 = 2.0;
/// The camera's way round from behind the car.
const ASIDE: f32 = 1.1;
/// From so far one sees the ring where a trial begins.
const START_SEEN: f32 = 160.0;
const SKY_SEEN: f32 = 450.0;

const NEXT: u32 = 0xff_b648;
const AFTER: u32 = 0x8a_6a34;
const LAST: u32 = 0x8f_e06a;
const BEGIN: u32 = 0x5f_c8e8;

/// The ramp ahead, the leap off it, and what it brings.
pub(crate) fn jumps(
    (mut now, mut book, town): (ResMut<Now>, ResMut<Book>, Res<Town>),
    mut mine: Mine,
    mut crashes: MessageReader<Crash>,
    (mut pace, mut beside): (ResMut<Pace>, ResMut<Beside>),
    mut launch: MessageWriter<Launch>,
    mut tell: Tell,
) {
    let drives = mine.drives().filter(|d| d.3.is_none()).map(|(car, body, vehicle, _)| (car, *body, vehicle.shape));
    let Some((car, body, shape)) = drives else {
        crashes.clear();
        (now.watch, now.show) = (Default::default(), None);
        pace.set_if_neq(Pace(1.0));
        beside.set_if_neq(Beside(None));
        return;
    };
    // All of them are read, so that none is left for the next frame.
    let hit = crashes.read().filter(|c| (c.car == car || c.other == Some(car)) && c.speed > TOUCH).count() > 0;
    let flat = crate::flat(body.at);
    let sample = Sample {
        at: body.at,
        yaw: body.yaw,
        velocity: crate::flat(body.velocity),
        ground: if now.watch.ramp().is_some() { town.solids.ground(flat, body.at.y + 0.6, 0.0) } else { 0.0 },
        nose: body.half.z * FRONT,
        bike: body.half.x < BIKE,
        shape,
        hit,
    };
    let ramp = now.watch.ramp();
    match now.watch.step(&sample, mine.clock.dt) {
        Some(News::Launch { up, show }) => {
            launch.write(Launch { car, up });
            now.show = show.then_some(body.yaw + ASIDE);
        }
        Some(News::Clean(jump)) => {
            let (paid, r) = (book.jumped(&jump), &RAMPS[jump.ramp]);
            tell.note(format!("CLEAN JUMP · {}", r.name.to_uppercase()), true);
            tell.note(jump.words(), false);
            tell.pay(paid.dollars, if paid.first { "Stunt jump" } else { "Longer jump" });
            if paid.first {
                tell.note(format!("STUNT JUMP {} OF {}", book.jumps.len(), RAMPS.len()), false);
            }
            if paid.all {
                tell.note("EVERY RAMP IN TOWN JUMPED", true);
                tell.sound.write(PlaySound { name: "won".into(), at: None, volume: 0.8, pitch: 1.0 });
            } else {
                tell.sound.write(PlaySound { name: "chime".into(), at: None, volume: 0.8, pitch: 1.0 });
            }
        }
        // Who has done it before knows why.
        Some(News::Spoiled(why)) if ramp.is_some_and(|k| !book.jumps.contains_key(&(k as u8))) => tell.note(why, false),
        Some(News::Spoiled(_)) => tell.note("NOT CLEAN", false),
        None => {}
    }
    let shown = now.show.filter(|_| now.watch.flying().is_some_and(|t| t < SHOW));
    if shown.is_none() {
        now.show = None;
    }
    pace.set_if_neq(Pace(if shown.is_some() { SLOW } else { 1.0 }));
    beside.set_if_neq(Beside(shown.map(|yaw| (car, yaw))));

    if now.run.is_none()
        && now.watch.ramp().is_none()
        && let Some(k) = jumps::ahead(body.at, body.yaw)
    {
        mine.prompt.offer(LINE, RAMPS[k].hint(book.jumps.get(&(k as u8)).copied()));
    }
}

fn ring(course: usize, i: usize, colour: u32) -> Gate {
    let c = &COURSES[course];
    Gate { at: c.gate(i), yaw: c.facing(i), radius: c.radius, hoop: c.kind == Kind::Air, colour }
}

const GATE: &str = "finds.gate";

pub(crate) fn trials(
    (mut now, mut book): (ResMut<Now>, ResMut<Book>),
    (mut scene, mut blips): (ResMut<Scene>, ResMut<Blips>),
    goal: Option<Res<Goal>>,
    mut mine: Mine,
    mut tell: Tell,
) {
    let kind = |off: Option<OffRoad>| match off {
        None => Some(Kind::Land),
        Some(OffRoad::Boat) => Some(Kind::Water),
        Some(OffRoad::Aircraft) => Some(Kind::Air),
        // Horses have a race of their own.
        Some(OffRoad::Horse) => None,
    };
    let swims = mine.at().filter(|_| mine.facts.swims).map(|at| (at, Kind::Swim));
    let drives = mine.drives().and_then(|d| Some((d.1.at, kind(d.3)?))).or(swims);
    let busy = goal.is_some_and(|g| !g.text.is_empty());

    if let Some(mut run) = now.run {
        let course = &COURSES[run.course];
        // On foot the place does not matter any more: the run is over.
        let (at, kind) = drives.map_or((course.start(), None), |(at, kind)| (at, Some(kind)));
        let news = if busy { Some(trials::News::Over("THERE IS WORK TO DO")) } else { run.step(at, kind, mine.clock.dt) };
        now.run = Some(run);
        match news {
            None => {}
            Some(trials::News::Gate(_)) => {
                let name = if course.kind == Kind::Dive { "treasure" } else { "chime" };
                tell.sound.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.2 });
            }
            Some(trials::News::Over(why)) => {
                now.run = None;
                tell.note(format!("TIME TRIAL OVER · {why}"), false);
            }
            Some(trials::News::Done { seconds, medal }) => {
                now.run = None;
                let had = book.times.get(&(run.course as u8)).copied();
                let pays = book.timed(run.course, seconds);
                let name = course.name.to_uppercase();
                let time = clock(seconds, true);
                match medal {
                    Some(m) => tell.note(format!("{} · {name} · {time}", m.name()), true),
                    None => tell.note(format!("{name} · {time} · BRONZE IS {}", clock(course.time(Medal::Bronze), false)), true),
                }
                if had.is_some_and(|had| seconds < had) {
                    tell.note(format!("YOUR BEST SO FAR WAS {}", clock(had.unwrap_or_default(), true)), false);
                }
                tell.pay(pays, "Time trial");
                let name = if medal.is_some() { "won" } else { "lost" };
                tell.sound.write(PlaySound { name: name.into(), at: None, volume: 0.7, pitch: 1.0 });
            }
        }
    } else if let Some((at, kind)) = drives.filter(|_| !busy)
        && let Some(k) = trials::at_start(kind, at)
    {
        let c = &COURSES[k];
        let name = c.name.to_uppercase();
        // What is next to win.
        let next = trials::MEDALS.into_iter().find(|m| Some(*m) > book.medal(k)).unwrap_or(Medal::Gold);
        let starts = if kind == Kind::Air {
            mine.prompt.offer(LINE, c.hint(next));
            at.distance(c.start()) < c.radius
        } else {
            mine.takes(START, c.hint(next))
        };
        if starts {
            now.run = Some(Run::new(k, at));
            let n = c.gates.len() - 1;
            tell.note(
                match c.kind {
                    Kind::Swim => format!("{name} · {n} MARKS · GO!"),
                    Kind::Dive => format!("{name} · {} CASES ON THE BED, THEN UP HERE", n - 1),
                    _ => format!("{name} · {n} GATES · GO!"),
                },
                true,
            );
            tell.sound.write(PlaySound { name: "accept".into(), at: None, volume: 0.8, pitch: 1.0 });
        }
    }

    // What there is to see of it.
    let mut gates: Vec<Gate> = Vec::with_capacity(GATES);
    if let Some(run) = now.run {
        let c = &COURSES[run.course];
        let last = c.gates.len() - 1;
        gates.push(ring(run.course, run.gate, if run.gate == last { LAST } else { NEXT }));
        if run.gate < last {
            gates.push(ring(run.course, run.gate + 1, AFTER));
        }
        // Whole seconds: the line need not be drawn anew for each tenth.
        let (time, gold) = (clock(run.seconds, false), clock(c.time(Medal::Gold), false));
        let what = match c.kind {
            Kind::Dive if run.gate == last => "UP TO THE RING".into(),
            Kind::Dive => format!("CASE {} OF {}", run.gate, last - 1),
            Kind::Swim => format!("MARK {} OF {last}", run.gate),
            _ => format!("GATE {} OF {last}", run.gate),
        };
        mine.prompt.offer(LINE, format!("{what} · {time} · GOLD {gold}"));
    } else if let Some((at, kind)) = drives.filter(|_| !busy) {
        let seen = if kind == Kind::Air { SKY_SEEN } else { START_SEEN };
        let starts = COURSES.iter().enumerate().filter(|(_, c)| kind.suits(c.kind) && c.start().distance(at) < seen);
        gates.extend(starts.map(|(k, _)| ring(k, 0, BEGIN)).take(GATES));
    }
    // Every case that still lies there.
    let cases = now.run.filter(|r| COURSES[r.course].kind == Kind::Dive).map_or(0..0, |r| r.gate..COURSES[r.course].gates.len() - 1);
    let cases: Vec<Vec3> = cases.map(|i| COURSES[now.run.map_or(0, |r| r.course)].gate(i)).collect();
    if scene.cases != cases {
        scene.cases = cases;
    }
    // On the road the map leads there; elsewhere it only shows the place.
    let next = now.run.map(|r| (COURSES[r.course].gate(r.gate), if COURSES[r.course].road { BlipIcon::Goal } else { BlipIcon::Sport }));
    let marked = blips.0.get(GATE).map(|b| (b.at, b.icon));
    if marked != next {
        match next {
            Some((at, icon)) => _ = blips.0.insert(GATE.into(), Blip { at, icon, far: true }),
            None => _ = blips.0.remove(GATE),
        }
    }
    if scene.trial != now.run.is_some() {
        scene.trial = now.run.is_some();
    }
    if scene.gates != gates {
        scene.gates = gates;
    }
}
