//! Every part of Bevy the game's rules use, in a program without std. `cargo check -p bevy-core-check` proves it: std
//! has a panic handler too, and two of them are an error.
#![no_std]
#![no_main]

extern crate alloc;

use alloc::{string::String, vec::Vec};
use bevy::{ecs::system::SystemParam, platform::collections::HashMap, prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use core::{
    alloc::{GlobalAlloc, Layout},
    panic::PanicInfo,
};

#[derive(Component)]
struct Speed(Vec3);
#[derive(Message)]
struct Arrived(Entity);
#[derive(Event)]
struct Shot(Vec3);
#[derive(Resource, Default)]
struct Score(HashMap<u32, String>);
#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
enum Stage {
    #[default]
    Loading,
    Playing,
}
#[derive(SystemParam)]
struct World2<'w, 's> {
    cars: Query<'w, 's, (Entity, &'static mut Transform, &'static Speed)>,
    time: Res<'w, Time>,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Save {
    money: i64,
    parked: Vec<[f32; 3]>,
}

fn drive(mut w: World2, mut arrived: MessageWriter<Arrived>, keys: Res<ButtonInput<KeyCode>>) {
    for (car, mut at, speed) in &mut w.cars {
        at.translation += speed.0 * w.time.delta_secs();
        if at.translation.length() > 100.0 || keys.pressed(KeyCode::Space) {
            arrived.write(Arrived(car));
        }
    }
}

fn count(mut arrived: MessageReader<Arrived>, mut score: ResMut<Score>, mut commands: Commands) {
    for a in arrived.read() {
        score.0.insert(a.0.index_u32(), serde_json::to_string(&Save { money: 1, parked: Vec::new() }).unwrap_or_default());
        commands.entity(a.0).despawn();
        commands.trigger(Shot(Vec3::Y));
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, TransformPlugin, bevy::input::InputPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(core::time::Duration::from_millis(40)))
        .init_resource::<Score>()
        .init_state::<Stage>()
        .add_message::<Arrived>()
        .add_observer(|shot: On<Shot>| core::hint::black_box(shot.0).x = 0.0)
        .add_systems(Update, (drive, count).chain().run_if(in_state(Stage::Playing)));
    app.world_mut().spawn((Transform::default(), Speed(Vec3::X)));
    app.update();
    0
}

struct Nothing;
unsafe impl GlobalAlloc for Nothing {
    unsafe fn alloc(&self, _: Layout) -> *mut u8 {
        core::ptr::null_mut()
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}
#[global_allocator]
static MEMORY: Nothing = Nothing;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}
