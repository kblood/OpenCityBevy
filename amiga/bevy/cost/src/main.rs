//! What Bevy costs before any rule has run: per system, per entity, per change, and in memory. One thread, no std in
//! Bevy, no renderer. `cargo run --release -p bevy-cost`.
use bevy::prelude::*;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

/// Counts what is held and how often it was asked for.
struct Counted;
static HELD: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        HELD.fetch_add(l.size(), Relaxed);
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        HELD.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static MEMORY: Counted = Counted;

#[derive(Component)]
struct Speed(Vec3);
#[derive(Component)]
struct Marked;
#[derive(Resource, Default)]
struct Sum(f32);

/// Different types make different systems, as in a real game.
fn idle<const N: usize>(cars: Query<(&Transform, &Speed)>, time: Res<Time>, mut commands: Commands, mut calls: Local<u32>) {
    *calls += 1;
    if black_box(false) {
        commands.spawn((Speed(Vec3::splat(time.delta_secs())), *cars.iter().next().unwrap().0));
    }
}

/// Nanoseconds per frame, the best of several rounds.
fn frame(app: &mut App) -> f64 {
    for _ in 0..50 {
        app.update();
    }
    (0..20)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..200 {
                app.update();
            }
            start.elapsed().as_nanos() as f64 / 200.0
        })
        .fold(f64::MAX, f64::min)
}

fn app(chain: bool, systems: usize, entities: usize) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins.build().disable::<bevy::app::ScheduleRunnerPlugin>()).init_resource::<Sum>();
    macro_rules! add { ($($n:literal)*) => { $(if $n < systems {
        if chain { app.add_systems(Update, idle::<$n>.run_if(|| true)); } else { app.add_systems(Update, idle::<$n>); }
    })* } }
    add!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63);
    let before = HELD.load(Relaxed);
    app.world_mut().spawn_batch((0..entities).map(|i| (Transform::from_xyz(i as f32, 0.0, 0.0), Speed(Vec3::X))));
    if entities > 0 {
        println!("  {entities} entities with a place and a speed: {} bytes each", (HELD.load(Relaxed) - before) / entities);
    }
    app
}

fn main() {
    println!(
        "Entity {}, Transform {}, GlobalTransform {} bytes",
        size_of::<Entity>(),
        size_of::<Transform>(),
        size_of::<GlobalTransform>()
    );
    let start = HELD.load(Relaxed);
    let empty = frame(&mut app(false, 0, 0));
    let mut full = app(false, 64, 0);
    let many = frame(&mut full);
    println!("an app with 64 systems holds {} KB", (HELD.load(Relaxed) - start) / 1024);
    let calls = CALLS.load(Relaxed);
    for _ in 0..100 {
        full.update();
    }
    println!("allocations per frame: {}", (CALLS.load(Relaxed) - calls) / 100);
    println!(
        "empty frame {empty:.0} ns; one idle system {:.1} ns; with a run condition {:.1} ns",
        (many - empty) / 64.0,
        (frame(&mut app(true, 64, 0)) - empty) / 64.0
    );

    let base = frame(&mut app(false, 0, 4000));
    let mut a = app(false, 0, 4000);
    a.add_systems(Update, |mut cars: Query<(&mut Transform, &Speed)>, time: Res<Time>| {
        for (mut at, speed) in &mut cars {
            at.translation += speed.0 * time.delta_secs();
        }
    });
    println!("query over 4000 entities, moving each: {:.2} ns each", (frame(&mut a) - base) / 4000.0);
    let mut a = app(false, 0, 4000);
    let list: Vec<Entity> = a.world_mut().query_filtered::<Entity, With<Speed>>().iter(a.world()).collect();
    a.add_systems(Update, move |cars: Query<&Speed>, mut sum: ResMut<Sum>| {
        for e in list.iter().step_by(4) {
            sum.0 += cars.get(*e).unwrap().0.x;
        }
    });
    println!("looking up one entity by its number: {:.2} ns", (frame(&mut a) - base) / 1000.0);
    let mut a = app(false, 0, 4000);
    a.add_systems(Update, |cars: Query<(Entity, Has<Marked>), With<Speed>>, mut commands: Commands| {
        for (e, marked) in cars.iter().take(100) {
            let mut e = commands.entity(e);
            if marked {
                e.remove::<Marked>()
            } else {
                e.insert(Marked)
            };
        }
    });
    println!("adding or removing a component: {:.0} ns", (frame(&mut a) - base) / 100.0);
    let mut a = app(false, 0, 0);
    a.add_plugins(TransformPlugin);
    a.world_mut().spawn_batch((0..4000).map(|i| (Transform::from_xyz(i as f32, 0.0, 0.0), Speed(Vec3::X))));
    let still = frame(&mut a);
    println!("TransformPlugin over 4000 resting entities: {:.2} ns each", (still - empty) / 4000.0);
}
