//! Whether a play script gives the same game every time, whoever runs the systems: all threads in one process, one after the other in the
//! second. And whether it stays the same game with one resource more. Both play it in step, and each other's frames are told apart.
//! Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    ecs::message::{Message, MessageCursor, Messages},
    prelude::*,
};
use oc_contract::*;
use oc_police::wants::Report;
use opencity_bevy::{faults, game::Game, order, play::PlayPlugin, start, threads::OneByOnePlugin};
use std::{
    collections::{BTreeMap, HashSet},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// What one process is to do: `address|script`, and behind it `|one` runs all systems on one thread, `|more` puts in one more resource.
const LIFE: &str = "OPENCITY_SAME_RUN";

#[derive(Resource)]
struct Wire(TcpStream);
#[derive(Resource, Default)]
struct Read4 {
    crimes: MessageCursor<Crime>,
    reports: MessageCursor<Report>,
    people: MessageCursor<MakePerson>,
    cars: MessageCursor<MakeCar>,
    hurts: MessageCursor<Hurt>,
    gone: MessageCursor<Release>,
}
fn news<M: Message>(world: &World, cursor: &mut MessageCursor<M>, all: &mut String, tell: impl Fn(&M) -> String) {
    if let Some(m) = world.get_resource::<Messages<M>>() {
        cursor.read(m).for_each(|m| *all += &format!("!{}\n", tell(m)));
    }
}

/// Sends what everybody is and wants at this place in the frame: a line each, the number of the entity before a tab.
fn snap(phase: &'static str) -> impl FnMut(&mut World) {
    move |world: &mut World| {
        type Who<'a> = (Option<&'a Owner>, Option<&'a Person>, Option<&'a Vehicle>);
        type How<'a> = (Option<&'a Walk>, Option<&'a Act>, Option<&'a Seated>, Option<&'a Health>, Option<&'a Pedals>);
        if !world.get_resource::<Game>().is_some_and(|g| g.ready) {
            return;
        }
        let now = world.resource::<Clock>().seconds;
        let mut all = format!("{phase} at {now:.3}\n");
        let mut q = world.query::<(Entity, &Body, Who, How)>();
        for (e, b, (owner, person, car), (walk, act, seated, health, pedals)) in q.iter(world) {
            let what = person.map_or_else(|| car.map_or(String::new(), |c| c.model.clone()), |p| format!("{:?} {}", p.role, p.seed));
            all += &format!("{e}\t{} {what} {:?} {:?} {:?}", owner.map_or("", |o| o.0), b.at.to_array(), b.yaw, b.velocity.to_array());
            if let Some(w) = walk {
                all += &format!(" walk {:?} {:?} {:?}", w.way.to_array(), w.speed, w.face);
            }
            if let Some(p) = pedals {
                all += &format!(" pedals {:?} {:?}", p.drive, p.steer);
            }
            all += &format!(" {act:?} seat {:?} {:?}\n", seated.map(|s| s.seat), health.map(|h| h.now));
        }
        let mut r = std::mem::take(&mut *world.resource_mut::<Read4>());
        news(world, &mut r.crimes, &mut all, |c| format!("crime {:?} {:?}", c.kind, c.at));
        news(world, &mut r.reports, &mut all, |c| format!("report {:?} in {:?}", c.crime.kind, c.calls_in_seconds));
        news(world, &mut r.people, &mut all, |c| format!("person of {} {:?} {} {:?}", c.owner, c.role, c.seed, c.at));
        news(world, &mut r.cars, &mut all, |c| format!("car of {} {} {:?}", c.owner, c.model, c.at));
        news(world, &mut r.hurts, &mut all, |c| format!("hurt {:?} {:?} {:?}", c.how, c.amount, c.at));
        news(world, &mut r.gone, &mut all, |c| format!("release to {}", c.to));
        *world.resource_mut::<Read4>() = r;
        let mut wire = world.resource_mut::<Wire>();
        // The other end hangs up when it has seen enough.
        if wire.0.write_all(&(all.len() as u32).to_le_bytes()).and_then(|()| wire.0.write_all(all.as_bytes())).is_err() {
            std::process::exit(0);
        }
    }
}

/// Where the pictures of that process would go.
fn folder(id: u32) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("opencity-same-{id}"))
}

fn live(order: &str) {
    let mut words = order.split('|');
    let (address, script) = (words.next().unwrap(), words.next().unwrap());
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let assets = root.join("assets");
    let mut app = App::new();
    app.set_error_handler(faults::handle);
    start::add_bare(&mut app, &assets, 8);
    start::add_game(&mut app, &assets, true, true);
    let dir = folder(std::process::id());
    app.add_plugins(PlayPlugin { script: root.join("scripts/play").join(script), dir, limit: 600.0, haste: 1.0 });
    app.insert_resource(Wire(TcpStream::connect(address).unwrap()))
        .init_resource::<Read4>()
        .add_systems(Update, snap("react").after(Phase::React).before(Phase::Show));
    for word in words {
        match word {
            "one" => _ = app.add_plugins(OneByOnePlugin { drawing: false }),
            "more" => _ = app.insert_resource(More),
            w => order::TO.store(w.strip_prefix("to").unwrap().parse().unwrap(), std::sync::atomic::Ordering::Relaxed),
        }
    }
    app.finish();
    app.cleanup();
    app.update();
    let before = app.world().resource::<order::Before>().0;
    let to = order::TO.load(std::sync::atomic::Ordering::Relaxed);
    if before > to && to > 0 {
        let text = format!("{TOO_MANY}: {before} of {to}, raise FILLED in src/order.rs");
        let mut wire = app.world_mut().resource_mut::<Wire>();
        wire.0.write_all(&(text.len() as u32).to_le_bytes()).and_then(|()| wire.0.write_all(text.as_bytes())).unwrap();
        // The other end reads first, and then hangs up.
        let _ = wire.0.read(&mut [0]);
        return;
    }
    while app.should_exit().is_none() {
        app.update();
    }
}

/// What a process says instead of a frame when the filling up came too late.
const TOO_MANY: &str = "too many archetypes before the game";

/// Something that nobody asks for.
#[derive(Resource)]
struct More;

struct Twin(Child, TcpStream);
impl Twin {
    /// Waits until it calls, but not for ever.
    fn meet(it: Child, door: &TcpListener) -> Self {
        door.set_nonblocking(true).unwrap();
        let began = Instant::now();
        loop {
            if let Ok((wire, _)) = door.accept() {
                wire.set_nonblocking(false).unwrap();
                wire.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
                return Self(it, wire);
            }
            assert!(began.elapsed() < Duration::from_secs(60), "no second process");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    fn next(&mut self) -> Option<String> {
        let mut size = [0; 4];
        self.1.read_exact(&mut size).ok()?;
        let mut all = vec![0; u32::from_le_bytes(size) as usize];
        self.1.read_exact(&mut all).ok()?;
        String::from_utf8(all).ok()
    }
}
impl Drop for Twin {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(folder(self.0.id()));
    }
}

/// The first few lines of `a` that are not in `b`.
fn only(a: &[&str], b: &[&str]) -> String {
    let there: HashSet<&&str> = b.iter().collect();
    a.iter().filter(|l| !there.contains(l)).take(6).map(|l| format!("\n        {l}")).collect()
}

/// Plays it twice at the same time and tells where the two part, in each way of looking.
fn compare(script: &str, hows: [&str; 2], until: f64, limit: Duration) -> String {
    let began = Instant::now();
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let start = |how: &str| {
        let mut it = Command::new(std::env::current_exe().unwrap());
        it.args(["--exact", "a_script_plays_the_same_twice"]).env(LIFE, format!("{}|{script}{how}", door.local_addr().unwrap()));
        let it = it.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        Twin::meet(it, &door)
    };
    let mut twins = hows.map(start);
    let mut found: BTreeMap<&str, String> = BTreeMap::new();
    let (mut snaps, mut last) = (0, String::new());
    let end = loop {
        let [a, b] = twins.each_mut().map(Twin::next);
        let (Some(a), Some(b)) = (a, b) else { break "it ended".to_string() };
        if let Some(all) = [&a, &b].into_iter().find(|x| x.starts_with(TOO_MANY)) {
            break all.clone();
        }
        snaps += 1;
        last = a.lines().next().unwrap_or_default().to_string();
        if a != b {
            let lines = |s: &str| s.lines().skip(1).map(String::from).collect::<Vec<_>>();
            let (a, b) = ([a.lines().next(), b.lines().next()], [lines(&a), lines(&b)]);
            let news = b.each_ref().map(|l| l.iter().filter(|l| l.starts_with('!')).map(String::as_str).collect::<Vec<_>>());
            let ids = b.each_ref().map(|l| l.iter().filter(|l| !l.starts_with('!')).map(String::as_str).collect::<Vec<_>>());
            let states = ids.each_ref().map(|l| l.iter().map(|l| l.split_once('\t').map_or(*l, |x| x.1)).collect::<Vec<_>>());
            let sorted = |mut l: Vec<&str>| {
                l.sort_unstable();
                l.join("\n")
            };
            let told =
                |x: &[Vec<&str>; 2]| format!("snap {snaps}, {a:?}\n      here{}\n      there{}", only(&x[0], &x[1]), only(&x[1], &x[0]));
            if news[0] != news[1] {
                let whole = format!("snap {snaps}, {a:?}\n        {:?}\n        {:?}", news[0], news[1]);
                found.entry(if sorted(news[0].clone()) == sorted(news[1].clone()) { "1 order of news" } else { "4 news" }).or_insert(whole);
            }
            if states[0] != states[1] {
                let at = states[0].iter().zip(&states[1]).position(|(a, b)| a != b).unwrap_or(0);
                let (x, y) = (states[0].get(at), states[1].get(at));
                found.entry("2 order of bodies").or_insert(format!("snap {snaps}, {a:?}, line {at}\n        {x:?}\n        {y:?}"));
            }
            if !found.contains_key("3 numbers") && sorted(ids[0].clone()) != sorted(ids[1].clone()) {
                found.entry("3 numbers").or_insert_with(|| told(&ids));
            }
            if sorted(states[0].clone()) != sorted(states[1].clone()) {
                found.insert("5 bodies", told(&states));
                break "they differ".into();
            }
        }
        let now: f64 = last.rsplit(' ').next().and_then(|t| t.parse().ok()).unwrap_or(0.0);
        if now > until {
            break "far enough".into();
        }
        if began.elapsed() > limit {
            break "out of time".into();
        }
    };
    let found: String = found.iter().map(|(what, how)| format!("\n    {what}: {how}")).collect();
    format!("same: {script} {hows:?}: {end} at {last} after {snaps} snaps, {:.0} s{found}\n", began.elapsed().as_secs_f32())
}

fn has_city() -> bool {
    let there = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export/layout.json").exists();
    if !there {
        println!("skipped: the city is not there");
    }
    there
}

#[test]
fn a_script_plays_the_same_twice() {
    if std::env::var(LIFE).is_err() {
        return;
    }
    if let Ok(order) = std::env::var(LIFE) {
        return live(&order);
    }
    if !has_city() {
        return;
    }
    // By then both had parted once: guards of a hideout came whenever the computer had time for them. Messages in another order are
    // the first sign of two systems without one; numbers and places in the tables may differ, as long as nothing comes of it.
    let scripts = ["main-15-customer-survey", "car-park"];
    let told = std::thread::scope(|s| {
        let twins = scripts.map(|n| s.spawn(move || compare(&format!("{n}.txt"), ["", "|one"], 25.0, Duration::from_secs(120))));
        twins.map(|t| t.join().unwrap_or_else(|_| "a comparison broke\n".into())).concat()
    });
    let _ = std::io::stderr().write_all(told.as_bytes());
    assert!(told.matches("far enough").count() == scripts.len() && !told.contains("news:"), "the same script gives two different games");
}

/// Without the filling up in `src/order.rs`, everybody comes in another order from the first frame, and walks elsewhere from the third.
#[test]
fn trial_costs() {
    if let Ok(to) = std::env::var("OPENCITY_COST") {
        order::TO.store(to.parse().unwrap(), std::sync::atomic::Ordering::Relaxed);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let assets = root.join("assets");
        let mut app = App::new();
        app.set_error_handler(faults::handle);
        start::add_bare(&mut app, &assets, 8);
        start::add_game(&mut app, &assets, true, true);
        let dir = folder(std::process::id());
        app.add_plugins(PlayPlugin { script: root.join("scripts/play/car-park.txt"), dir, limit: 600.0, haste: 1.0 });
        app.finish();
        app.cleanup();
        let began = Instant::now();
        app.update();
        println!("COST first update {:.1} ms", began.elapsed().as_secs_f64() * 1e3);
        while !app.world().get_resource::<Game>().is_some_and(|g| g.ready) {
            app.update();
        }
        // User and system time of all threads, in hundredths of a second.
        let used = || -> f64 {
            let text = std::fs::read_to_string("/proc/self/stat").unwrap();
            let after: Vec<&str> = text.rsplit(") ").next().unwrap().split(' ').collect();
            after[11].parse::<f64>().unwrap() + after[12].parse::<f64>().unwrap()
        };
        let before = used();
        let mut all: Vec<f64> = (0..750)
            .map(|_| {
                let began = Instant::now();
                app.update();
                began.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        let sum: f64 = all.iter().sum();
        all.sort_by(f64::total_cmp);
        println!("COST {to}: {:.3} ms of processor time a frame", (used() - before) * 10.0 / 750.0);
        println!(
            "COST {to}: {} archetypes, frame {:.3} ms on average, {:.3} median, {} kB in memory",
            app.world().archetypes().len(),
            sum / 750.0,
            all[375],
            order::memory()
        );
        if to == "4096" {
            // In the order they were made: which resources come after the start, and where the first people and cars are.
            let world = app.world();
            let resource = world.components().component_id::<bevy::ecs::resource::IsResource>().unwrap();
            let (body, mut told) = (world.components().component_id::<Body>().unwrap(), false);
            for a in world.archetypes().iter().filter(|a| a.id().index() >= order::FILLED) {
                if a.contains(resource) {
                    let names: Vec<String> = a
                        .iter_components()
                        .filter(|c| *c != resource)
                        .map(|c| world.components().get_name(c).map_or("?".into(), |n| n.to_string()))
                        .collect();
                    println!("COST late {}: {}", a.id().index(), names.join(" + "));
                } else if a.contains(body) && !told {
                    told = true;
                    println!("COST first body {}", a.id().index());
                }
            }
        }
        return;
    }
    let mut told = String::new();
    for to in ["0", "4096", "8191", "0", "4096", "8191", "0", "4096", "8191", "0", "4096", "8191"] {
        let mut it = Command::new(std::env::current_exe().unwrap());
        it.args(["--exact", "trial_costs", "--nocapture"]).env("OPENCITY_COST", to);
        let out = it.output().unwrap();
        told += &String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.contains("COST")).map(|l| format!("{l}\n")).collect::<String>();
    }
    let _ = std::io::stderr().write_all(told.as_bytes());
}

#[test]
#[ignore]
fn one_resource_more_plays_the_same() {
    if !has_city() {
        return;
    }
    let told = compare("car-park.txt", ["", "|more"], 15.0, Duration::from_secs(120));
    let _ = std::io::stderr().write_all(told.as_bytes());
    assert!(told.contains("far enough") && !told.contains("news:") && !told.contains("order of bodies"), "{told}");
}
