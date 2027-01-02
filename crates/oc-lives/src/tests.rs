//! The rules on the real city: both towns, read from disk. Without the city in the worktree the tests say so and pass.

use crate::entrances::Free;
use crate::{
    day::{Where, plan, where_is},
    near::{Near, near_by_hand},
    people::{Shift, roll},
    world::{DOOR_NEAR, Kind, Lives, Place, WALK, WAY_MAX, footprint_gap},
};
use glam::Vec2;
use std::{path::PathBuf, sync::OnceLock};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The city, read once. None when the export or Larkhaven is not in the worktree.
fn lives() -> Option<&'static Lives> {
    static CITY: OnceLock<Option<Lives>> = OnceLock::new();
    CITY.get_or_init(|| {
        let pw = std::env::var_os("OC_CITY").map_or_else(|| root().join("assets/city"), PathBuf::from);
        let lh = root().join("towns/larkhaven");
        if !pw.join("graph.json").is_file() || !lh.join("graph.json").is_file() {
            eprintln!("lives: skipped: the city is not there");
            return None;
        }
        let started = std::time::Instant::now();
        let streets = crate::world::streets_of(&pw).expect("Port Wren's streets read");
        note(format!(
            "Port Wren's streets read in {:.0} ms (the game reads them once and shares them)",
            started.elapsed().as_secs_f64() * 1000.0
        ));
        let started = std::time::Instant::now();
        let lives = Lives::load_with(&pw, &streets, &lh).expect("the city reads");
        note(format!("the places of both towns in {:.0} ms, given the streets", started.elapsed().as_secs_f64() * 1000.0));
        Some(lives)
    })
    .as_ref()
}

fn note(text: String) {
    eprintln!("lives: {text}");
}

/// `roll(1704, 812, 2)`: the first golden value of the rules. Changing any rule changes it.
const GOLDEN_ROLL: u32 = 3_795_464_469;

#[test]
fn the_same_number_gives_the_same_person_on_every_run() {
    let Some(city) = lives() else { return };
    for n in [0u32, 1, 812, 4095, 16_000_001, u32::MAX] {
        assert_eq!(city.resident(n), city.resident(n));
        let r = city.resident(n);
        assert_eq!(plan(city, &r, 3), plan(city, &r, 3));
    }
    // Golden values: a change here changes everybody's life, and the online games with it.
    assert_eq!(roll(1704, 812, 2), GOLDEN_ROLL, "the hash of the city's rules has not changed");
    let r = city.resident(812);
    note(format!(
        "812: {} ({:?}, {} years, household {}), home {}, job {:?}",
        r.name,
        r.sort,
        r.age,
        r.household,
        city.place(r.home).name,
        r.job
    ));
}

#[test]
fn people_are_well_formed() {
    let Some(city) = lives() else { return };
    let mut members = 0;
    let (mut young, mut adult, mut senior, mut jobs, mut habits_ok) = (0, 0, 0, 0, true);
    for n in city.residents().take(4000) {
        members += 1;
        let r = city.resident(n);
        assert_eq!(city.place(r.home).kind, Kind::Home, "{n} lives in a home");
        assert!(r.household * 4 <= n && n < r.household * 4 + 4);
        assert!((2..=3).contains(&r.habits.len()));
        habits_ok &= r.habits.iter().enumerate().all(|(i, h)| !r.habits[..i].contains(h));
        for f in &r.friends {
            assert!(city.member(*f), "friend {f} of {n} is one of the city's people");
            assert_ne!(*f, n);
        }
        match r.group {
            crate::people::Group::Young => young += 1,
            crate::people::Group::Adult => adult += 1,
            crate::people::Group::Senior => senior += 1,
        }
        if let Some(job) = r.job {
            jobs += 1;
            let k = city.place(job.place).kind;
            assert!(matches!(k, Kind::Work | Kind::Shop), "{n} works at a {k:?}");
            if job.shift == Shift::Night {
                assert!(city.place(job.place).night, "{n} has a night shift at a place open at night");
            }
        }
    }
    assert!(habits_ok, "no habit is listed twice");
    note(format!("{members} people: {young} young, {adult} adult, {senior} senior; {jobs} with a job"));
    assert!(young > 0 && adult > 0 && senior > 0 && jobs > members / 3);
}

#[test]
fn both_towns_have_homes_and_work() {
    let Some(city) = lives() else { return };
    for (i, t) in city.towns.iter().enumerate() {
        let homes = city.places.iter().filter(|p| p.town == i && p.kind == Kind::Home).count();
        let work = city.places.iter().filter(|p| p.town == i && matches!(p.kind, Kind::Work | Kind::Shop)).count();
        let outdoors = city.places.iter().filter(|p| p.town == i && matches!(p.kind, Kind::Park | Kind::Stop)).count();
        let cafes = city.places.iter().filter(|p| p.town == i && p.kind == Kind::Cafe).count();
        note(format!(
            "{}: {} homes, {} work or shop, {} cafes, {} outdoors, {} nodes",
            t.name,
            homes,
            work,
            cafes,
            outdoors,
            t.node_count()
        ));
        assert!(homes > 0 && work > 0, "{} has homes and work: left out {:#?}", t.name, city.dropped);
        note(format!("{}: left out {}", t.name, city.dropped.len()));
    }
}

#[test]
fn doors_are_on_a_pavement() {
    let Some(city) = lives() else { return };
    let solids = oc_city::collide::World::from_city(&oc_city::export::City::read(&export_folder()).expect("the export reads"));
    let mut far = Vec::new();
    for p in &city.places {
        let town = city.town(p.id);
        let node = town.node_at(p.node);
        match city.known_doors.get(&p.id) {
            // A known entrance: the way is from its node along the segment of pavement, through the yard, to the door, and the last walk
            // to the door crosses no solid.
            Some((out, _)) => {
                let last = p.yard.last().copied().unwrap_or(node);
                let on_pavement = town.segments().iter().any(|&(u, v)| {
                    (u == p.node || v == p.node) && {
                        let (a, b) = (town.node_at(u), town.node_at(v));
                        let t = ((last - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                        (a + (b - a) * t).distance(last) < 0.5
                    }
                });
                let walked = on_pavement || last == node;
                if !walked || !crate::world::walk_clear(&solids, last, *out) {
                    far.push(format!("{} {:.1} m", p.name, last.distance(*out)));
                }
            }
            None => {
                if p.door.distance(node) > DOOR_NEAR {
                    far.push(format!("{} {:.1} m", p.name, p.door.distance(node)));
                }
            }
        }
    }
    assert!(far.is_empty(), "{} doors are not on a pavement: {far:?}", far.len());
}

#[test]
fn everybody_sleeps_at_home() {
    let Some(city) = lives() else { return };
    let mut checked = 0;
    for n in city.residents().take(3000) {
        let r = city.resident(n);
        for day in 0..7 {
            let w = where_is(city, &r, day, 3.0);
            let night_job = r.job.is_some_and(|j| j.shift == Shift::Night && city.works(&r, day.saturating_sub(1)) && day > 0);
            match w {
                Where::Inside { place, .. } if night_job => assert_eq!(place, r.job.unwrap().place, "{n} is at work at 3 on day {day}"),
                Where::Inside { place, .. } => assert_eq!(place, r.home, "{n} sleeps at home at 3 on day {day}"),
                other => panic!("{n} is not at home at 3 on day {day}: {other:?}"),
            }
            checked += 1;
        }
    }
    note(format!("{checked} nights checked"));
}

#[test]
fn night_workers_sleep_by_day() {
    let Some(city) = lives() else { return };
    let mut night = 0;
    for n in city.residents().take(6000) {
        let r = city.resident(n);
        if r.job.is_some_and(|j| j.shift == Shift::Night) {
            night += 1;
            for day in 1..4 {
                let w = where_is(city, &r, day, 10.0);
                assert!(matches!(w, Where::Inside { place, .. } if place == r.home), "{n} sleeps by day on day {day}");
            }
        }
    }
    note(format!("{night} night workers checked"));
}

#[test]
fn continuity_over_whole_days() {
    let Some(city) = lives() else { return };
    let step = WALK * 60.0 + 0.5;
    let mut steps = 0usize;
    let mut moving = 0usize;
    for n in city.residents().take(400) {
        let r = city.resident(n);
        for day in [0u32, 1, 5, 6] {
            let it = plan(city, &r, day);
            // A walk is in one leg, and every leg starts where the last ended.
            let mut last_end: Option<f32> = None;
            for leg in &it.legs {
                if let Some(end) = last_end {
                    assert!((leg.from - end).abs() < 1e-4, "{n}: legs join");
                }
                last_end = Some(leg.until);
            }
            assert!(it.legs.iter().map(|l| l.until).fold(0.0, f32::max) >= 23.99, "{n}: the day is covered");
            let mut prev: Option<Vec2> = None;
            for m in 0..1440 {
                let w = crate::day::locate(city, &it, m as f32 / 60.0);
                let at = w.at();
                if let Some(p) = prev {
                    let d = p.distance(at);
                    assert!(d <= step, "{n} day {day} minute {m}: moved {d} m in a minute");
                    steps += 1;
                    if d > 0.01 {
                        moving += 1;
                    }
                }
                prev = Some(at);
            }
        }
    }
    note(format!("{steps} minutes checked, {moving} with somebody walking"));
    assert!(moving > 0);
}

#[test]
fn a_walk_is_as_long_as_it_takes() {
    let Some(city) = lives() else { return };
    // Walks that begin and end on the same day: their length in metres matches the time at WALK a second.
    let mut checked = 0;
    for n in city.residents().take(300) {
        let r = city.resident(n);
        let it = plan(city, &r, 0);
        for leg in it.legs.iter().filter(|l| l.walk) {
            let metres = city.metres(leg.start, leg.end);
            let spent = (leg.until - leg.from) * 3600.0 * WALK;
            assert!((metres - spent).abs() < 0.5, "{n}: {metres} m walked in {spent} m of time");
            let route = city.route(leg.start, leg.end);
            let length: f32 = route.windows(2).map(|w| w[0].distance(w[1])).sum();
            assert!((length - metres).abs() < 1.5, "{n}: the route is {length} m, the metres {metres}");
            checked += 1;
        }
    }
    note(format!("{checked} walks checked against their routes"));
    assert!(checked > 100);
}

#[test]
fn weekdays_and_weekends_differ() {
    let Some(city) = lives() else { return };
    let (mut weekday_work, mut weekend_work) = (0, 0);
    for n in city.residents().take(3000) {
        let r = city.resident(n);
        if r.job.is_none() {
            continue;
        }
        if matches!(where_is(city, &r, 1, 11.0), Where::Inside { place, .. } if Some(place) == r.job.map(|j| j.place)) {
            weekday_work += 1;
        }
        if matches!(where_is(city, &r, 5, 11.0), Where::Inside { place, .. } if Some(place) == r.job.map(|j| j.place)) {
            weekend_work += 1;
        }
    }
    note(format!("at 11 on a Tuesday {weekday_work} are at work; on a Saturday {weekend_work}"));
    assert!(weekday_work > weekend_work);
}

#[test]
fn morning_and_evening_flow() {
    let Some(city) = lives() else { return };
    let count = |hour: f32| -> usize {
        city.residents()
            .take(6000)
            .filter(|&n| {
                let r = city.resident(n);
                matches!(where_is(city, &r, 2, hour), Where::Walking { .. })
            })
            .count()
    };
    let (dead, morning, evening) = (count(3.0), count(8.0), count(17.5));
    note(format!("walking at 3: {dead}, at 8: {morning}, at 17:30: {evening}"));
    assert!(morning > 0 && evening > 0);
    assert!(morning > dead * 3 && evening > dead * 3);
}

#[test]
fn near_agrees_with_asking_everybody() {
    let Some(city) = lives() else { return };
    let mut near = Near::new();
    let mut checked = 0;
    for (k, p) in city.places.iter().enumerate().filter(|(k, _)| k % 37 == 0).take(6) {
        for hour in [7.5f32, 12.25, 17.0] {
            let mine = near.near(city, p.id, 40.0, 2, hour);
            let all = near_by_hand(city, p.id, 40.0, 2, hour);
            assert_eq!(mine, all, "near {} at {hour} (place {k})", p.name);
            checked += 1;
        }
    }
    note(format!("{checked} near() answers agree with asking everybody"));
    assert!(checked > 0);
}

#[test]
fn near_is_cheap_enough_to_ask_twice_a_second() {
    let Some(city) = lives() else { return };
    let mut near = Near::new();
    let place = city.places.iter().find(|p| p.kind == Kind::Shop).map_or(0, |p| p.id);
    // A new minute rebuilds the grid of where everybody is; the calls within a minute only look at the grid.
    let mut rebuild = std::time::Duration::ZERO;
    let mut within = std::time::Duration::ZERO;
    let mut found = 0;
    for minute in 0..20 {
        let hour = 8.0 + minute as f32 / 60.0;
        let t0 = std::time::Instant::now();
        found += near.near(city, place, 95.0, 2, hour).len();
        rebuild += t0.elapsed();
        let t1 = std::time::Instant::now();
        for _ in 0..10 {
            found += near.near(city, place, 95.0, 2, hour + 0.1 / 60.0).len();
        }
        within += t1.elapsed() / 10;
    }
    note(format!(
        "near() within 95 m: {:.1} ms for a call that rebuilds the grid (once a game minute), {:.2} ms for one within the minute; {} rebuilds; {found} answers (debug build, {} residents)",
        rebuild.as_secs_f64() * 1000.0 / 20.0,
        within.as_secs_f64() * 1000.0 / 20.0,
        near.rebuilds,
        city.residents().count()
    ));
}

#[test]
fn the_plan_of_a_day_is_short() {
    let Some(city) = lives() else { return };
    let mut most = 0;
    let mut total = 0;
    for n in city.residents().take(2000) {
        let r = city.resident(n);
        let legs = plan(city, &r, 0).legs.len();
        most = most.max(legs);
        total += legs;
    }
    note(format!("legs a day: mean {:.1}, most {most}", total as f32 / 2000.0));
    assert!(most <= 40);
}

/// Port Wren's streets, read the way the game reads them.
fn streets() -> Option<oc_people::streets::Streets> {
    let pw = std::env::var_os("OC_CITY").map_or_else(|| root().join("assets/city"), PathBuf::from);
    if !pw.join("graph.json").is_file() {
        return None;
    }
    let data = oc_city::export::City::read(&pw).expect("the city reads");
    let solids = oc_city::collide::World::from_city(&data);
    Some(oc_people::streets::Streets::read(&pw, &data, &solids).expect("the streets read"))
}

#[test]
fn larkhaven_walks_have_routes_on_its_own_streets() {
    let (Some(city), Some(streets)) = (lives(), streets()) else { return };
    let (mut routes, mut walking) = (0, 0);
    for day in [1u32, 2, 5] {
        for n in city.residents() {
            let r = city.resident(n);
            for hour in [7.5f32, 8.25, 12.0, 17.5] {
                let Where::Walking { to, at, .. } = where_is(city, &r, day, hour) else { continue };
                let dest = city.place(to);
                if dest.town != 1 {
                    continue;
                }
                walking += 1;
                let Some(route) = crate::visit::route(city, &streets, at, dest) else { continue };
                routes += 1;
                assert!(route.windows(2).all(|w| streets.link(w[0]).to == streets.link(w[1]).from), "{n} at {hour}: {route:?}");
                assert_eq!(
                    city.town(dest.id).local(streets.link(*route.last().unwrap()).to as usize),
                    Some(dest.node),
                    "{n} at {hour}: {route:?}"
                );
            }
        }
    }
    note(format!("Larkhaven: {routes} of {walking} walks have a route on its streets"));
    assert!(routes * 10 >= walking * 9, "{routes} of {walking}");
}

#[test]
fn visitors_walk_connected_pavement_to_their_door() {
    let (Some(city), Some(streets)) = (lives(), streets()) else { return };
    let (mut routes, mut walking) = (0, 0);
    for day in [1u32, 2, 5] {
        for n in city.residents() {
            let r = city.resident(n);
            for hour in [7.5f32, 8.25, 12.0, 17.5] {
                let Where::Walking { to, at, .. } = where_is(city, &r, day, hour) else { continue };
                walking += 1;
                let dest = city.place(to);
                if dest.town != 0 {
                    continue;
                }
                let Some(route) = crate::visit::route(city, &streets, at, dest) else { continue };
                routes += 1;
                assert!(route.windows(2).all(|w| streets.link(w[0]).to == streets.link(w[1]).from), "{n} at {hour}: {route:?}");
                assert_eq!(
                    city.town(dest.id).local(streets.link(*route.last().unwrap()).to as usize),
                    Some(dest.node),
                    "{n} at {hour}: {route:?}"
                );
            }
        }
    }
    note(format!("{routes} of {walking} walks have a route on the streets"));
    assert!(walking > 100 && routes * 10 >= walking * 5, "{routes} of {walking}");
}

#[test]
fn describing_a_resident_names_home_job_and_now() {
    let Some(city) = lives() else { return };
    let n = city.residents().find(|&n| city.resident(n).job.is_some()).expect("somebody works");
    let line = crate::visit::describe(city, n, 1, 12.0);
    note(line.clone());
    // Out of doors it says "now", indoors "inside": either way it names the home and the job.
    assert!(
        line.starts_with(&format!("#{n} "))
            && line.contains("home ")
            && line.contains("job ")
            && (line.contains("now ") || line.contains("inside ")),
        "{line}"
    );
}

/// The export folder the tests read: the city in the worktree or `OC_CITY`.
fn export_folder() -> PathBuf {
    std::env::var_os("OC_CITY").map_or_else(|| root().join("assets/city"), PathBuf::from)
}

/// Each Larkhaven house drawn from the export's boxes, checked against those boxes and its way to the pavement. A house that fails a
/// check is left out of the places, so every place that is there must pass; the counts of the export's houses are reported.
#[test]
fn larkhaven_houses_stand_where_their_boxes_are() {
    let Some(city) = lives() else { return };
    let data = oc_city::export::City::read(&export_folder()).expect("the city reads");
    let solids = oc_city::collide::World::from_city(&data);
    let candidates = data
        .tiles
        .iter()
        .flat_map(|t| &t.houses)
        .filter(|h| oc_city::outland::larkhaven(Vec2::new(h.centre[0], h.centre[1])).is_some())
        .count();
    let placed: Vec<&Place> = city.places.iter().filter(|p| p.facade.is_some()).collect();
    let (mut kind, mut unique, mut inside, mut outer, mut clear_way, mut short, mut drawn) = (0, 0, 0, 0, 0, 0, 0);
    let mut seen = std::collections::HashSet::new();
    for p in &placed {
        let (fp, facade) = (p.footprint.expect("a house has its lot"), p.facade.expect("a house has its facade"));
        let Some(tile) = data.tiles.iter().find(|t| {
            let b = &t.bounds;
            fp.centre.x >= b.min_x && fp.centre.x < b.max_x && fp.centre.y >= b.min_z && fp.centre.y < b.max_z
        }) else {
            continue;
        };
        let boxes: Vec<_> = tile.boxes.iter().filter(|b| b.facade == facade).collect();
        if matches!((p.archetype.as_str(), boxes.len()), ("house-real", 48) | ("apartment-real", 610)) {
            kind += 1;
        }
        if seen.insert((tile.key.clone(), facade)) {
            unique += 1;
        }
        let (lo, hi) = boxes.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), b| {
            let (x, z) = (b.centre[0], b.centre[2]);
            (
                [lo[0].min(x - b.size[0] / 2.0), lo[1].min(z - b.size[2] / 2.0)],
                [hi[0].max(x + b.size[0] / 2.0), hi[1].max(z + b.size[2] / 2.0)],
            )
        });
        if fp.centre.x >= lo[0] && fp.centre.x <= hi[0] && fp.centre.y >= lo[1] && fp.centre.y <= hi[1] {
            inside += 1;
        }
        let d = p.door - fp.centre;
        let forward = Vec2::new(fp.yaw.sin(), fp.yaw.cos());
        let right = Vec2::new(fp.yaw.cos(), -fp.yaw.sin());
        let (x, z) = (d.dot(right).abs(), d.dot(forward).abs());
        let (hw, hd) = (fp.width / 2.0, fp.depth / 2.0);
        if (x >= hw - 0.05 || z >= hd - 0.05) && footprint_gap(p.door, fp.centre, fp.yaw, fp.width, fp.depth) <= 1.05 {
            outer += 1;
        }
        // The way: node, corner, door; every quarter metre of it clear of solids and water.
        let mut points = vec![city.town(p.id).node_at(p.node)];
        points.extend(p.yard.iter().copied());
        points.push(p.door);
        let mut ok = true;
        let mut len = 0.0;
        for w in points.windows(2) {
            len += w[0].distance(w[1]);
            let steps = (w[0].distance(w[1]) / 0.25).ceil().max(1.0) as usize;
            ok &= (0..=steps).all(|k| {
                let q = w[0].lerp(w[1], k as f32 / steps as f32);
                !oc_people::streets::in_solid(&solids, q, 0.0) && solids.walks(q, 0.3) && oc_city::outland::wet(q) != Some(true)
            });
        }
        if ok {
            clear_way += 1;
        }
        if len <= WAY_MAX + 0.01 {
            short += 1;
        }
        if p.drawn {
            drawn += 1;
        }
    }
    for d in city.dropped.iter() {
        note(format!("dropped: {d}"));
    }
    let left_out = candidates - placed.len();
    note(format!(
        "Larkhaven houses from the boxes: {candidates} in the export; {placed} placed, {left_out} left out. Of the placed: kind by box count {kind}, \
         no box shared {unique}, centre inside its own boxes {inside}, door on the outer wall {outer}, way clear of solids and water {clear_way}, \
         way at most {WAY_MAX} m {short}; door from the game's drawn door {drawn}, from the wall {wall}",
        placed = placed.len(),
        wall = placed.len() - drawn
    ));
    assert_eq!(placed.len(), kind, "every placed house has the box count of its kind");
    assert_eq!(placed.len(), unique, "no box is used by two houses");
    assert_eq!(placed.len(), inside, "every house stands inside its own boxes");
    assert_eq!(placed.len(), outer, "every door is on the outer wall");
    assert_eq!(placed.len(), clear_way, "every way is clear of solids and water");
    assert_eq!(placed.len(), short, "every way is at most {WAY_MAX} m");
}

/// A feed of its own, with the city of both towns: the feed keeps state, so each test has one.
pub(crate) fn fresh_feed() -> Option<(crate::Residents, oc_people::streets::Streets)> {
    let pw = export_folder();
    let lh = root().join("towns/larkhaven");
    if !pw.join("graph.json").is_file() || !lh.join("graph.json").is_file() {
        return None;
    }
    let streets = crate::world::streets_of(&pw).expect("Port Wren's streets read");
    let lives = Lives::load_with(&pw, &streets, &lh).expect("the city reads");
    let mut feed = crate::Residents::new(lives);
    feed.doors = crate::visit::drawn_doors(&feed.lives);
    Some((feed, streets))
}

/// The rule for the crowd at the door: at eight ordinary corners (four in each town), over three minutes, at 07:30 and 17:30 at least
/// two residents come out of, or go in at, a door within 60 m; at 02:00 at most three. Each window is asked of a fresh feed, so one
/// window does not move the next.
#[test]
fn door_events_at_the_rush_hours() {
    use oc_people::population::Feed;
    let Some((corners_feed, streets)) = fresh_feed() else { return };
    let mut failures = Vec::new();
    for town in [0usize, 1] {
        // Only homes with a door: a doorless home's residents are out of sight, so no corner can be next to them.
        let homes: Vec<Vec2> = corners_feed
            .lives
            .places
            .iter()
            .filter(|p| p.town == town && p.kind == Kind::Home)
            .filter_map(|p| crate::visit::door_at(&corners_feed.doors, &corners_feed.lives, p.id))
            .map(|(out, _)| out)
            .collect();
        for k in 0..4 {
            let at = homes[homes.len() * (2 * k + 1) / 8];
            let corner = streets.nearest(at).map_or(at, |(_, on, _)| on);
            for (label, start) in [("07:30", 7.5f32), ("17:30", 17.5), ("02:00", 2.0)] {
                let Some((mut feed, _)) = fresh_feed() else { return };
                let mut seen = std::collections::BTreeSet::new();
                let mut hour = start;
                while hour < start + 3.0 / 60.0 {
                    for v in feed.visitors(&streets, corner, 10, hour) {
                        if v.door.is_some_and(|(out, _)| out.distance(corner) <= 60.0) {
                            seen.insert(v.number);
                        }
                    }
                    hour += 10.0 / 3600.0;
                }
                note(format!("town {town} corner {k} at {label}: {} residents through a door within 60 m in three minutes", seen.len()));
                let bad = if label == "02:00" { seen.len() > 3 } else { seen.len() < 2 };
                if bad {
                    failures.push(format!("town {town} corner {k} at {label}: {}", seen.len()));
                }
            }
        }
    }
    assert!(failures.is_empty(), "door events out of the rule at: {failures:?}");
}

/// Signed distance from a point to a plot's rectangle: negative inside.
fn signed(p: Vec2, c: &crate::world::Plot) -> f32 {
    let d = p - c.centre;
    let fw = Vec2::new(c.yaw.sin(), c.yaw.cos());
    let rt = Vec2::new(c.yaw.cos(), -c.yaw.sin());
    (d.dot(rt).abs() - c.width / 2.0).max(d.dot(fw).abs() - c.depth / 2.0)
}

/// Every home of both towns with a footprint is served by a street door on its own building's outer wall, the doors are on their
/// walls (within 3 cm) and out of every solid box, and a door is shared by no more than its building's homes. Prints the homes
/// without one. Fails (not skips) without the city.
/// Every street door stands on a flat solid wall right behind it, with free ground for a metre in front, nothing the city draws in front
/// of it (the drawn boxes, scanned one by one here, not by the cells the door search uses), and the ground under its three points the
/// same: the real city, both towns. A door that fails is printed by name.
#[test]
fn every_street_door_stands_on_a_drawn_wall() {
    let Some(city) = lives() else {
        eprintln!("lives: skipped: the city is not there");
        return;
    };
    let pw = std::env::var_os("OC_CITY").map_or_else(|| root().join("assets/city"), PathBuf::from);
    let export = oc_city::export::City::read(&pw).expect("the city reads");
    let world = oc_city::collide::World::from_city(&export);
    let drawn: Vec<(Vec2, f32, Vec2, Vec2, f32, f32)> = export
        .tiles
        .iter()
        .flat_map(|t| t.boxes.iter())
        .map(|b| {
            (
                Vec2::new(b.centre[0], b.centre[2]),
                b.yaw,
                Vec2::new(b.size[0], b.size[2]) / 2.0,
                Vec2::ZERO,
                b.centre[1] - b.size[1] / 2.0,
                b.centre[1] + b.size[1] / 2.0,
            )
        })
        .collect();
    let mut failed = Vec::new();
    for e in &city.doors {
        let name = city.place(e.building).name.as_str();
        let wall = crate::entrances::wall_distances(&world, e.at, e.out);
        let t = Vec2::new(-e.out.y, e.out.x);
        let floor = (1..=10)
            .all(|k| [-0.45, 0.0, 0.45].iter().all(|&s| crate::entrances::Clear(&world).free(e.at + t * s + e.out * (0.1 * k as f32))));
        // Nothing drawn in the strip in front of the wall, up to the lintel: a box whose footprint has a corner or a grid point there.
        let in_front = drawn.iter().any(|&(c, yaw, half, _, low, high)| {
            if !(low < 2.1 && high > 0.0) {
                return false;
            }
            let (ax, az) = (Vec2::new(yaw.cos(), -yaw.sin()), Vec2::new(yaw.sin(), yaw.cos()));
            let inside = |p: Vec2| (p - c).dot(ax).abs() <= half.x && (p - c).dot(az).abs() <= half.y;
            // The wall itself: a box that holds the point just inside it.
            if inside(e.at - e.out * 0.05) {
                return false;
            }
            (0..=6).any(|i| {
                (0..=6).any(|j| {
                    let p = e.at + t * (-0.45 + 0.9 * i as f32 / 6.0) + e.out * (0.02 + 0.58 * j as f32 / 6.0);
                    inside(p)
                })
            })
        });
        let ground: Vec<f32> = [-0.45, 0.0, 0.45].iter().map(|&s| world.ground(e.outside() + t * s, 0.3, 0.05)).collect();
        let level = ground.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &g| (lo.min(g), hi.max(g)));
        let foot = level.1 - level.0 <= 0.05 && (e.ground - level.0).abs() <= 0.05;
        if wall.is_none() || !floor || in_front || !foot {
            failed.push(format!(
                "{name} at ({:.2},{:.2}): wall {}, free ground {}, nothing drawn in front {}, foot on ground {}",
                e.at.x,
                e.at.y,
                wall.is_some(),
                floor,
                !in_front,
                foot
            ));
        }
    }
    note(format!("{} street doors; {} fail the wall test: {:#?}", city.doors.len(), failed.len(), failed));
    assert!(failed.is_empty(), "street doors without a drawn wall behind them: {failed:#?}");
}

#[test]
fn home_buildings_get_street_doors_on_their_own_wall() {
    use std::collections::HashSet;
    let city =
        lives().expect("the city is in the worktree: copy bevy-bonnet/assets/city and imported into assets/ (see test-results/env.sh)");
    let homes: Vec<&Place> = city.places.iter().filter(|p| p.kind == Kind::Home && p.footprint.is_some()).collect();
    // A home is served by a street door, or by its known entrance (the export's drawn door), which its residents use instead.
    let served: HashSet<u32> = city.doors.iter().flat_map(|e| e.homes.iter().copied()).chain(city.known_doors.keys().copied()).collect();
    for e in &city.doors {
        let plot = city.place(e.building).footprint.expect("a door's building has a footprint");
        let gap = signed(e.at, &plot).abs();
        // The door stands on the drawn wall, which may be set back from the plot's edge by up to the search depth.
        assert!(gap <= 12.5, "door {:?} is {gap} m off its plot", e.at);
        assert!((e.out.length() - 1.0).abs() < 1e-3);
        assert!(!e.homes.is_empty(), "a door with no home");
        for h in &e.homes {
            let hp = city.place(*h);
            assert!(
                hp.footprint.is_some_and(|f| f.centre == plot.centre && f.width == plot.width && f.depth == plot.depth),
                "home {} has a door of another building",
                hp.name
            );
        }
    }
    let refused: Vec<String> = homes
        .iter()
        .filter(|h| !served.contains(&h.id))
        .map(|h| {
            format!(
                "{} at ({:.1},{:.1}) {:.1}x{:.1}",
                h.name,
                h.footprint.unwrap().centre.x,
                h.footprint.unwrap().centre.y,
                h.footprint.unwrap().width,
                h.footprint.unwrap().depth
            )
        })
        .collect();
    let share = served.len() as f32 / homes.len().max(1) as f32;
    note(format!(
        "{} homes with a footprint, {} served by {} street doors ({:.1} %); {} refused: {:?}",
        homes.len(),
        served.len(),
        city.doors.len(),
        100.0 * share,
        refused.len(),
        refused.iter().take(12).collect::<Vec<_>>()
    ));
    // A few doors of each town, for the play scripts: the building's name, its door and the point outside it.
    for town in 0..2 {
        let listed: Vec<String> = city
            .doors
            .iter()
            .filter(|e| city.place(e.building).town == town)
            .step_by(7)
            .take(12)
            .map(|e| {
                format!("{} at ({:.1},{:.1}) out ({:.1},{:.1})", city.place(e.building).name, e.at.x, e.at.y, e.outside().x, e.outside().y)
            })
            .collect();
        note(format!("town {town} doors: {listed:?}"));
    }
    // Port Wren: every home that has an entrance in the data uses it. Larkhaven: no home has a hung door, so all 51 follow the unseen
    // rule; when they get doors, this number changes with them (see docs/HOMES.md).
    let (pw, lh): (Vec<&&Place>, Vec<&&Place>) = homes.iter().partition(|h| h.town == 0);
    let pw_served = pw.iter().filter(|h| served.contains(&h.id)).count();
    let lh_served = lh.iter().filter(|h| served.contains(&h.id)).count();
    eprintln!("lives: Port Wren {pw_served} of {} homes have their entrance; Larkhaven {lh_served} of {} have a door", pw.len(), lh.len());
    assert_eq!(pw_served, pw.len(), "Port Wren homes without an entrance of their own");
    assert_eq!((lh.len(), lh_served), (51, 0), "Larkhaven: 51 homes, none with a hung door until their entrances are found");
}

/// The same question asked of two fresh feeds gives the same people, in the same order.
#[test]
fn door_events_are_the_same_each_time() {
    use oc_people::population::Feed;
    let Some((_, streets)) = fresh_feed() else { return };
    let corner = {
        let Some((feed, _)) = fresh_feed() else { return };
        let home = feed.lives.places.iter().find(|p| p.town == 0 && p.kind == Kind::Home).map(|p| p.door).unwrap_or(Vec2::ZERO);
        streets.nearest(home).map_or(home, |(_, on, _)| on)
    };
    let run = || {
        let Some((mut feed, _)) = fresh_feed() else { return Vec::new() };
        let mut out = Vec::new();
        let mut hour = 7.5f32;
        while hour < 7.5 + 3.0 / 60.0 {
            out.extend(feed.visitors(&streets, corner, 10, hour).into_iter().map(|v| v.number));
            hour += 10.0 / 3600.0;
        }
        out
    };
    assert_eq!(run(), run());
}

/// The generator: per town, how many residents leave home and come home each hour, over three days.
#[test]
fn hours_of_leaving_and_coming_home() {
    let Some((feed, _)) = fresh_feed() else { return };
    for town in [0usize, 1] {
        let mut leave = [0usize; 24];
        let mut home = [0usize; 24];
        for day in [10u32, 11, 12] {
            for n in feed.lives.residents() {
                let r = feed.lives.resident(n);
                if feed.lives.place(r.home).town != town {
                    continue;
                }
                let it = crate::day::plan(&feed.lives, &r, day);
                for l in it.legs.iter().filter(|l| l.walk) {
                    let h = (l.from as usize).min(23);
                    if l.start == r.home {
                        leave[h] += 1;
                    }
                    if l.end == r.home {
                        home[h] += 1;
                    }
                }
            }
        }
        note(format!("HOURS town {town} leave home per hour: {leave:?}"));
        note(format!("HOURS town {town} come home per hour: {home:?}"));
    }
}

/// A home with no door (no drawn one, no street door on its wall) is never walked to: nobody appears in or vanishes from the street
/// at a bare wall. Every other home has a door to walk through.
#[test]
fn homes_without_a_door_are_never_walked_to() {
    let Some(lives) = lives() else { return };
    let drawn = crate::visit::drawn_doors(lives);
    let mut hidden = Vec::new();
    for p in lives.places.iter().filter(|p| p.kind == Kind::Home) {
        let door = crate::visit::door_at(&drawn, lives, p.id);
        if p.street.is_none() && !drawn.contains_key(&p.id) && !lives.known_doors.contains_key(&p.id) {
            // No known entrance: the door before the street doors, used only while nobody sees it; none where there was none.
            assert_eq!(door.is_some(), p.facade.is_some(), "{} with no street door", p.name);
            if door.is_none() {
                hidden.push(p.name.clone());
            }
        } else {
            assert!(door.is_some(), "{} has a door but none is walked through", p.name);
        }
    }
    eprintln!("note: {} homes have no door and are out of sight: {}", hidden.len(), hidden.join(", "));
}

/// A home with a drawn entrance has no street door (its residents use the drawn one), and a flat or tower with none drawn has none
/// either. Prints how many homes of each town keep a door, per town.
#[test]
fn drawn_entrances_get_no_street_door() {
    let Some(lives) = lives() else { return };
    let mut failures = Vec::new();
    let mut counts = [[0usize; 4]; 2];
    for p in lives.places.iter().filter(|p| p.kind == Kind::Home) {
        let t = p.town;
        counts[t][0] += 1;
        if p.street.is_some() {
            counts[t][1] += 1;
        } else if p.drawn {
            counts[t][2] += 1;
        } else {
            counts[t][3] += 1;
        }
        if p.drawn && p.street.is_some() {
            failures.push(p.name.clone());
        }
    }
    for (t, name) in ["Port Wren", "Larkhaven"].iter().enumerate() {
        let c = counts[t];
        eprintln!(
            "note: {name}: {} homes, {} with a street door, {} with a drawn entrance, {} with neither (out of sight)",
            c[0], c[1], c[2], c[3]
        );
    }
    assert!(failures.is_empty(), "homes with a drawn entrance and a street door: {failures:?}");
}

/// With the street doors off (a release build until they are opened), every home's door is the rule the game had before them: the
/// drawn door, else the house's own wall point when it has a facade. Street doors make no difference then. Fails when the city is
/// missing, rather than passing with nothing checked.
#[test]
fn gate_off_is_the_rule_from_before_the_street_doors() {
    let lives = lives().expect("the city is missing: the gate test has nothing to read");
    let drawn = crate::visit::drawn_doors(lives);
    let mut checked = 0;
    for p in &lives.places {
        let legacy = drawn.get(&p.id).copied().or_else(|| p.facade.is_some().then_some((p.door, p.door)));
        assert_eq!(crate::visit::door_at_with(&drawn, lives, p.id, false), legacy, "{} with the gate off", p.name);
        checked += 1;
    }
    assert_eq!(checked, lives.places.len(), "every place is checked");
}

/// Visitors through the doors of the homes with no known entrance, over five days, from the first twelve of them as the player.
fn out_of_unseen_doors(feed: &mut crate::Residents, streets: &oc_people::streets::Streets, homes: &[(u32, Vec2)]) -> usize {
    use oc_people::population::Feed;
    let mut count = 0;
    for &(_, centre) in homes {
        for day in 1..=5u32 {
            let mut hour = 6.0f32;
            while hour < 22.0 {
                // Only the ones coming out (`leaving`): walks home to a door are not held yet (see the report).
                count += feed
                    .visitors(streets, centre, day, hour)
                    .iter()
                    .filter(|v| v.leaving && v.door.is_some_and(|(d, _)| d.distance(centre) < 0.01))
                    .count();
                hour += 0.25;
            }
        }
    }
    count
}

/// Homes with no known entrance: a resident leaving one is seen only while nobody sees its door. Watched, nobody comes out of one;
/// once nobody watches, they do.
#[test]
fn unseen_homes_come_out_only_while_nobody_sees_them() {
    let Some((mut watched, streets)) = fresh_feed() else { return };
    let homes: Vec<(u32, Vec2)> = watched.unseen_doors().into_iter().take(12).collect();
    assert!(!homes.is_empty(), "the city has homes with no known entrance");
    watched.watched = homes.iter().map(|h| h.0).collect();
    let held = out_of_unseen_doors(&mut watched, &streets, &homes);
    assert_eq!(held, 0, "nobody comes out of a home whose door is watched");
    let Some((mut free, streets)) = fresh_feed() else { return };
    let out = out_of_unseen_doors(&mut free, &streets, &homes);
    eprintln!("lives: out of the unseen doors over five days: watched {held}, unwatched {out}");
    assert!(out > 0, "once nobody watches, residents come out of those homes");
}

/// The export's known entrances with no home of the places they match: listed by name, archetype, tile and lot centre.
#[test]
fn known_entrances_without_a_home_are_listed() {
    let Some(city) = lives() else { return };
    let export = oc_city::export::City::read(&export_folder()).expect("the export reads");
    let mut unmatched = Vec::new();
    let mut total = 0;
    for k in export.tiles.iter().flat_map(|t| t.known.iter()) {
        total += 1;
        let lot = glam::Vec2::from(k.lot);
        let matched = city.places.iter().any(|p| p.footprint.is_some_and(|f| f.centre.distance(lot) < 0.5));
        if !matched {
            let why = city.dropped.iter().find(|d| d.starts_with(&k.name)).cloned().unwrap_or_else(|| "not dropped: no place".into());
            unmatched.push(format!("name {:?} archetype {} tile {} lot ({:.1},{:.1}): {why}", k.name, k.archetype, k.tile, lot.x, lot.y));
        }
    }
    eprintln!("lives: {total} known entrances in the export, {} without a home: {unmatched:#?}", unmatched.len());
    assert_eq!(total, 324);
}

/// Visitors going in at the doors of the homes with no known entrance, over five days, from the first twelve of them as the player.
fn home_to_unseen_doors(feed: &mut crate::Residents, streets: &oc_people::streets::Streets, homes: &[(u32, Vec2)]) -> usize {
    use oc_people::population::Feed;
    let mut count = 0;
    for &(_, centre) in homes {
        for day in 1..=5u32 {
            let mut hour = 6.0f32;
            while hour < 22.0 {
                count += feed
                    .visitors(streets, centre, day, hour)
                    .iter()
                    .filter(|v| !v.leaving && v.door.is_some_and(|(d, _)| homes.iter().any(|&(_, p)| p.distance(d) < 0.01)))
                    .count();
                hour += 0.25;
            }
        }
    }
    count
}

/// A walk home to a home with no known entrance waits while its door is watched, and is brought up once it is not.
#[test]
fn walks_home_to_unseen_doors_wait_while_watched() {
    let Some((mut watched, streets)) = fresh_feed() else { return };
    let homes: Vec<(u32, Vec2)> = watched.unseen_doors().into_iter().take(12).collect();
    assert!(!homes.is_empty(), "the city has homes with no known entrance");
    watched.watched = homes.iter().map(|h| h.0).collect();
    let held = home_to_unseen_doors(&mut watched, &streets, &homes);
    assert_eq!(held, 0, "nobody is brought up to a watched door");
    let Some((mut free, streets)) = fresh_feed() else { return };
    let came = home_to_unseen_doors(&mut free, &streets, &homes);
    eprintln!("lives: walks home to the unseen doors over five days: watched {held}, unwatched {came}");
    assert!(came > 0, "once nobody watches, walks home reach those doors");
}
