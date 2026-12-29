//! A player without a game, to try and measure the wire:
//! `coop-probe host|join <address> [--seconds n] [--keep n] [--delay ms] [--loss percent]`
//!
//! Each keeps `n` mirrors, people who walk and cars that drive in a small square, all seen by everybody. `host` takes the address
//! as `[...]:port` and opens the port; `--delay` and `--loss` spoil what comes in, so give them to both for a bad line both ways.

use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;
use oc_contract::{Act, Keeper, Role};
use oc_net::protocol::{Kept, NetId, Place, SeenBy, ShownPerson, ShownVehicle, Word};
use oc_net::seam::{Came, Cut, Friends, HeardWord, Join, Open, SendWord, Side, Went};
use oc_net::wire::{Conditioner, DEFAULT_PORT, WirePlugin, WireSettings, WireStats};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str =
    "coop-probe host|join <address> [--seconds n] [--keep n] [--delay ms] [--loss percent]";

#[derive(Resource, Clone)]
struct Options {
    host: bool,
    address: String,
    seconds: f64,
    keep: u32,
    conditioner: Option<Conditioner>,
}

fn options() -> Option<Options> {
    let mut args = std::env::args().skip(1);
    let host = match args.next()?.as_str() {
        "host" => true,
        "join" => false,
        _ => return None,
    };
    let mut o = Options {
        host,
        address: args.next()?,
        seconds: 20.0,
        keep: 20,
        conditioner: None,
    };
    let (mut delay, mut loss) = (0u64, 0.0f32);
    while let Some(flag) = args.next() {
        let value = args.next()?;
        match flag.as_str() {
            "--seconds" => o.seconds = value.parse().ok()?,
            "--keep" => o.keep = value.parse().ok()?,
            "--delay" => delay = value.parse().ok()?,
            "--loss" => loss = value.parse().ok()?,
            _ => return None,
        }
    }
    if delay > 0 || loss > 0.0 {
        o.conditioner = Some(Conditioner {
            delay: Duration::from_millis(delay),
            jitter: Duration::from_millis(delay / 10),
            loss: loss / 100.0,
        });
    }
    Some(o)
}

#[derive(Resource, Default)]
struct Seen {
    second: u32,
    last: WireStats,
    /// Bytes sent and received in each full second in the game.
    rates: Vec<(u64, u64)>,
    words: u32,
    came: u32,
    cut: Option<String>,
    most_copies: usize,
    places: u64,
}

#[derive(Component)]
struct Mine(u32);

fn main() -> ExitCode {
    let Some(options) = options() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(
            1.0 / 60.0,
        ))),
        bevy::log::LogPlugin {
            level: bevy::log::Level::WARN,
            ..default()
        },
        WirePlugin,
    ))
    .insert_resource(WireSettings {
        conditioner: options.conditioner,
        ..default()
    })
    .insert_resource(options)
    .init_resource::<Seen>()
    .add_systems(Startup, start)
    .add_systems(Update, (keep, listen, report).chain());
    match app.run() {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(_) => ExitCode::FAILURE,
    }
}

fn start(options: Res<Options>, mut open: MessageWriter<Open>, mut join: MessageWriter<Join>) {
    if options.host {
        let port = options
            .address
            .rsplit_once(':')
            .and_then(|(_, p)| p.parse().ok())
            .unwrap_or(DEFAULT_PORT);
        open.write(Open {
            port,
            name: "Host".into(),
        });
    } else {
        join.write(Join {
            address: options.address.clone(),
            name: "Guest".into(),
        });
    }
}

/// Where mirror `i` of player `maker` is at time `t`: walkers at 1.4 m/s and, every fourth, a car at 12 m/s.
fn walk(maker: u8, i: u32, t: f64) -> Place {
    let car = i % 4 == 0;
    let speed = if car { 12.0 } else { 1.4 };
    let round = 3.0 + (i % 20) as f32;
    let angle = (t as f32 * speed / round) + i as f32;
    let middle = Vec3::new((i % 10) as f32 * 4.0, 0.0, f32::from(maker) * 6.0);
    Place {
        at: middle + Vec3::new(angle.cos(), 0.0, angle.sin()) * round,
        yaw: -angle,
        velocity: Vec3::new(-angle.sin(), 0.0, angle.cos()) * speed,
        when: t,
    }
}

/// The player's own person and `n` more things, which move as long as the program runs.
fn keep(
    mut commands: Commands,
    side: Res<Side>,
    options: Res<Options>,
    time: Res<Time<Real>>,
    friends: Res<Friends>,
    mut mine: Query<(&Mine, &mut Place, &mut SeenBy)>,
) {
    let me = match *side {
        Side::Alone => return,
        Side::Host => 0,
        Side::Guest(n) => n,
    };
    let t = time.elapsed_secs_f64();
    let everybody = friends.0.iter().fold(0u8, |all, f| all | (1 << f.number)) & !(1 << me);
    if mine.is_empty() {
        for i in 0..=options.keep {
            let id = NetId {
                maker: me,
                count: i + 1,
            };
            let mut entity = commands.spawn((id, Kept(me), walk(me, i, t), SeenBy(0), Mine(i)));
            if i > 0 && i % 4 == 0 {
                entity.insert(ShownVehicle {
                    model: "saloon".into(),
                    paint: i,
                    keeper: Keeper::Civilian,
                    shape: 1.0,
                    on_fire: false,
                    lights: false,
                    siren: false,
                    horn: false,
                    blinker: 0,
                    off_road: None,
                });
            } else {
                entity.insert(ShownPerson {
                    role: Role::Civilian,
                    seed: i,
                    act: Act::Move,
                    pastime: None,
                    seat: None,
                    holds: String::new(),
                    dead: false,
                    player: (i == 0).then_some(me),
                });
            }
        }
    }
    for (mine, mut place, mut seen_by) in &mut mine {
        *place = walk(me, mine.0, t);
        seen_by.set_if_neq(SeenBy(everybody));
    }
}

fn listen(
    mut seen: ResMut<Seen>,
    mut came: MessageReader<Came>,
    mut went: MessageReader<Went>,
    mut cut: MessageReader<Cut>,
    mut heard: MessageReader<HeardWord>,
    moved: Query<(), (Changed<Place>, Without<SeenBy>)>,
) {
    for c in came.read() {
        println!("{} came as player {}", c.name, c.number);
        seen.came += 1;
    }
    for w in went.read() {
        println!("player {} went", w.number);
    }
    for c in cut.read() {
        println!("cut: {}", c.why);
        seen.cut = Some(c.why.clone());
    }
    seen.words += heard.read().count() as u32;
    seen.places += moved.iter().count() as u64;
}

fn report(world: &mut World) {
    let now = world.resource::<Time<Real>>().elapsed_secs_f64();
    let options = world.resource::<Options>().clone();
    let second = world.resource::<Seen>().second;
    if now >= f64::from(second + 1) {
        let stats = oc_net::wire::stats(world);
        let mut copies = world.query_filtered::<(), (With<NetId>, Without<SeenBy>)>();
        let copies = copies.iter(world).count();
        let friends: Vec<String> = world
            .resource::<Friends>()
            .0
            .iter()
            .map(|f| {
                format!(
                    "{} {} ms ({:.0}, {:.0})",
                    f.name, f.ping, f.at.x, f.at.z
                )
            })
            .collect();
        let side = *world.resource::<Side>();
        let mut seen = world.resource_mut::<Seen>();
        seen.second = now as u32;
        let sent = stats.sent_bytes.saturating_sub(seen.last.sent_bytes);
        let received = stats.received_bytes.saturating_sub(seen.last.received_bytes);
        let packets = stats.sent_packets.saturating_sub(seen.last.sent_packets);
        seen.last = stats;
        seen.most_copies = seen.most_copies.max(copies);
        // The first seconds bring everything whole and are not the usual traffic.
        if seen.came > 0 {
            seen.rates.push((sent, received));
        }
        println!(
            "{now:5.1} s {side:?}: {copies} copies, {} places taken in, sent {:.1} KB/s in {packets} packets, \
             received {:.1} KB/s, {}",
            std::mem::take(&mut seen.places),
            sent as f64 / 1000.0,
            received as f64 / 1000.0,
            friends.join(", ")
        );
        world.write_message(SendWord {
            to: None,
            what: Word::Chat(format!("second {second}")),
        });
    }
    if now >= options.seconds {
        let seen = world.resource::<Seen>();
        let steady = seen.rates.get(3..).unwrap_or_default();
        let mean = |pick: fn(&(u64, u64)) -> u64| {
            steady.iter().map(pick).sum::<u64>() as f64 / steady.len().max(1) as f64 / 1000.0
        };
        let pass = seen.came > 0 && seen.most_copies > 0 && seen.words > 0 && seen.cut.is_none();
        println!(
            "{}: {} came, {} copies at most, {} words heard, sent {:.1} KB/s and received {:.1} KB/s over {} steady seconds",
            if pass { "PASS" } else { "FAIL" },
            seen.came,
            seen.most_copies,
            seen.words,
            mean(|r| r.0),
            mean(|r| r.1),
            steady.len()
        );
        world.write_message(if pass {
            AppExit::Success
        } else {
            AppExit::error()
        });
    }
}
