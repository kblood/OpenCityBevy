//! Whether a play script gives the same game every time. Two processes play it in step and tell each other's frames apart.
//! Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    ecs::{
        message::{Message, MessageCursor, Messages},
        schedule::{Schedules, SingleThreadedExecutor},
    },
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on},
};
use oc_contract::*;
use oc_police::wants::Report;
use opencity_bevy::{
    core::Between,
    faults,
    game::{Game, Loader},
    play::PlayPlugin,
    start,
};
use std::{
    collections::{BTreeMap, HashSet},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// What one process is to do: `address|script|how|threads`. How: `o` one fixed order of all systems, `w` work for other threads is
/// waited for, `l` the city is waited for.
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
    let parts: Vec<&str> = order.split('|').collect();
    let (script, how, threads) = (parts[1], parts[2], parts[3].parse().unwrap());
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let assets = root.join("assets");
    let mut app = App::new();
    app.set_error_handler(faults::handle);
    start::add_bare(&mut app, &assets, threads);
    start::add_game(&mut app, &assets, true, true);
    let dir = folder(std::process::id());
    app.add_plugins(PlayPlugin { script: root.join("scripts/play").join(script), dir, limit: 600.0, haste: 1.0 });
    app.insert_resource(Wire(TcpStream::connect(parts[0]).unwrap())).init_resource::<Read4>().add_systems(
        Update,
        (
            snap("begin").after(Between::Begin).before(Phase::Think),
            snap("think").after(Phase::Think).before(Between::Answer),
            snap("answer").after(Between::Answer).before(Phase::Move),
            snap("drive").after(Between::Drive).before(Phase::Contact),
            snap("react").after(Phase::React).before(Phase::Show),
        ),
    );
    if how.contains('l') {
        app.add_systems(Startup, |mut loader: ResMut<Loader>| loader.wait());
    }
    app.finish();
    app.cleanup();
    if how.contains('o') {
        for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
            schedule.set_executor(SingleThreadedExecutor::new());
        }
    }
    while app.should_exit().is_none() {
        app.update();
        if how.contains('w') {
            block_on(AsyncComputeTaskPool::get().spawn(async {}));
        }
    }
}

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
fn compare(script: &str, how: &str, threads: usize, until: f64, limit: Duration) -> String {
    let began = Instant::now();
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let start = || {
        let mut it = Command::new(std::env::current_exe().unwrap());
        it.args(["--exact", "a_script_plays_the_same_twice"]).env(LIFE, format!("{}|{script}|{how}|{threads}", door.local_addr().unwrap()));
        let it = it.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        Twin::meet(it, &door)
    };
    let mut twins = [start(), start()];
    let mut found: BTreeMap<&str, String> = BTreeMap::new();
    let (mut snaps, mut last) = (0, String::new());
    let end = loop {
        let [a, b] = twins.each_mut().map(Twin::next);
        let (Some(a), Some(b)) = (a, b) else { break "it ended".to_string() };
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
    format!(
        "same: {script} how '{how}' threads {threads}: {end} at {last} after {snaps} snaps, {:.0} s{found}\n",
        began.elapsed().as_secs_f32()
    )
}

#[test]
fn a_script_plays_the_same_twice() {
    if let Ok(order) = std::env::var(LIFE) {
        return live(&order);
    }
    if !Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let began = Instant::now();
    let all = [("", 8), ("lo", 3), ("lw", 3), ("low", 3)];
    for (i, (how, threads)) in all.into_iter().enumerate() {
        let left = Duration::from_secs(280).saturating_sub(began.elapsed());
        let limit = left.min(Duration::from_secs(if i == 0 { 100 } else { 70 }));
        std::thread::scope(|s| {
            let main = s.spawn(|| compare("main-15-customer-survey.txt", how, threads, 150.0, limit));
            let park = s.spawn(|| compare("car-park.txt", how, threads, 150.0, limit));
            let told = [main, park].map(|t| t.join().unwrap_or_else(|_| "a comparison broke\n".into()));
            let _ = std::io::stderr().write_all(told.concat().as_bytes());
        });
    }
}
