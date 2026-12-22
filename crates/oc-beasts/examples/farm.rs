//! The example of the README, so that it is known to compile: six cows in a field. It opens no window.

use bevy::prelude::*;
use oc_beasts::{Batch, Beast, Coat, Ears, Eye, FourLegs, Horns, Luck, Model, Pattern, Pose, STEP, Steps, Tail, mesh};
use oc_contract::{Clock, Phase, Town, View};

/// The shape: measures in metres, made once.
fn cow(seed: u64) -> Model {
    let coat = Coat {
        mark: 0x1f1c1b,
        pattern: Pattern::Patches { share: 0.45, size: 0.5 },
        seed,
        ..Coat::plain(0xe8e4da, 0xdcd7cc, 0xc4beb2) // over, side, under
    };
    FourLegs {
        length: 1.75,
        neck_up: 0.3,
        ears: Ears::Side,
        horns: Horns::Cow(0.2),
        tail: Tail::Tuft,
        udder: true,
        coat,
        ..FourLegs::hoofed(1.35)
    }
    .model()
}

#[derive(Resource)]
struct Farm {
    models: Vec<Model>,
    cows: Vec<Beast>,
    steps: Steps,
    batch: Batch,
    mesh: Handle<Mesh>,
}

pub struct FarmPlugin;
impl Plugin for FarmPlugin {
    fn build(&self, app: &mut App) {
        // The title and the pause stop `Think` and the clock.
        app.add_systems(Startup, start)
            .add_systems(Update, step.in_set(Phase::Think).run_if(resource_exists::<Town>))
            .add_systems(Update, show.in_set(Phase::Show).run_if(resource_exists::<Town>));
    }
}

fn start(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    // The game's material comes by itself.
    let (_, mesh) = mesh::spawn(&mut commands, &mut meshes);
    let mut luck = Luck(7);
    let mut cows: Vec<Beast> =
        (0..6).map(|i| Beast::new(Vec3::new(-850.0 + 4.0 * i as f32, 0.0, 480.0), luck.between(-3.0, 3.0), &mut luck)).collect();
    for (i, cow) in cows.iter_mut().enumerate() {
        cow.model = i as u16 % 3;
    }
    commands.insert_resource(Farm { models: (0..3).map(cow).collect(), cows, steps: Steps::default(), batch: Batch::new(30_000), mesh });
}

fn step(mut farm: ResMut<Farm>, town: Res<Town>, clock: Res<Clock>) {
    let farm = &mut *farm;
    for _ in 0..farm.steps.take(clock.dt) {
        for (i, cow) in farm.cows.iter_mut().enumerate() {
            cow.keep(STEP); // first, in every step
            let build = &farm.models[usize::from(cow.model)].build;
            if i % 2 == 0 {
                cow.take(Pose::Graze); // softly from what it did before
                cow.tread(build, &town.solids, Vec2::ZERO, 0.0, STEP); // stands
            } else {
                cow.take(Pose::Stand); // walks; faster would be a trot, a canter, a gallop
                let blocked = cow.tread(build, &town.solids, Vec2::X, 0.9, STEP);
                if blocked {
                    cow.yaw += 1.0;
                }
            }
        }
    }
}

fn show(mut farm: ResMut<Farm>, mut meshes: ResMut<Assets<Mesh>>, view: Res<View>, clock: Res<Clock>) {
    let farm = &mut *farm;
    let eye = Eye { at: view.eye, forward: view.forward, time: (clock.seconds % 3600.0) as f32 };
    for cow in &farm.cows {
        let model = &farm.models[usize::from(cow.model)];
        farm.batch.draw(model, &cow.between(farm.steps.share()), &eye); // near or far shape, shadow, out of sight, cap
    }
    mesh::fill(&mut meshes, &farm.mesh, &mut farm.batch); // empties the batch for the next frame
}

fn main() {
    App::new().add_plugins(FarmPlugin);
}
