# oc-beasts: the kit for animals

A library: no plugin, no rules of the game. It gives you shapes from measures, coats, gaits, movement, and one mesh for all of them.
Metres, y up; an animal looks along +z in its standing model, its left is +x, and `yaw` 0 looks to +z.

**What is here stays as it is.** Later pushes only add: end every `FourLegs { .. }`, `Bird { .. }`, `Coat { .. }` with
`..FourLegs::hoofed(1.5)` or the like, and give every `match` on a `Pose` a `_` arm.
Long bodies, fish, fields, herds and flocks came with the second push.

## One whole example

This is `examples/farm.rs`.

`Cargo.toml` of your crate: `oc-beasts = { workspace = true, optional = true }` if only your plugin needs it, or without `optional`
if your plain rules move animals too. The mesh for Bevy is in the feature `game`, which the workspace entry switches on.

```rust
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
    commands.insert_resource(Farm {
        models: (0..3).map(cow).collect(),
        cows,
        steps: Steps::default(),
        batch: Batch::new(30_000),
        mesh,
    });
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
```

## What there is

| You want | Use |
|---|---|
| A four-legged animal | `FourLegs::hoofed(h)`, `::pawed(h)`, `::heavy(h)`, then change measures, `ears`, `horns`, `tail`, `mane`, `hump`, `trunk`, `tusks`, `wool`, `udder`; `.model()` |
| A snake, a lizard, a crocodile | `Long::snake(l)`, `::lizard(l)`, `::crocodile(l)`; `hood`, `ridge`, `winds`; poses Coil, Display (the hood), Call, Swim, Limp |
| A fish, a shark, a dolphin or whale, a ray | `Fish::fish(l)`, `::shark(l)`, `::dolphin(l)`, `::ray(span)`; `beast.at` is its middle; move it with `swim_to` |
| A bird | `Bird::songbird(l)`, `::waterfowl`, `::fowl`, `::raptor`, `::wader`, `::runner`, with `Plumage`; `fan` for a peacock |
| Colours and patterns | `Coat::plain(over, side, under)`, then `mark` with a `Pattern`: patches, spots, stripes, saddle, belt, mottled, or your own function |
| Something of your own on it | `model.both(joint, \|part\| part.bar(a, half_a, b, half_b, colour))` in places of the standing model; joints are in `four::joint` and `bird::joint` |
| An animal the builders don't make | `Model::new(Build::of(..), place)`, `.joint(parent, place)`, draw on `.near(..)` and `.far(..)`, and turn the joints in `batch.draw_with(.., \|turns\| turns.more(j, nod(0.3)))` |
| Poses | `beast.take(Pose::Graze)`: Stand (with every gait), Graze, Low, Browse, Call, Sit, Lie, Sleep, Rear, Buck, Limp, Swim, Fly, Glide, Soar, Dive, Float, Display, Coil |
| A field, a pen, a pond | `Field::rect(low, high)`, `::new(corners)`, `::round(middle, r)`; `keep`, `back`, `any`, `depth`, `holds` |
| Animals that live there by themselves | `Herd` (see below) |
| Many birds or fish as one | `Flock::of(&build)` and in each step `flock.fly(&mut beasts, &build, to, speed, STEP)` or `.swim(..)` after `keep` |
| It runs away | `flock::flee(at, from, Some(&field))` is the way to go |
| Big ones solid for cars and people | `ResMut<mesh::Backs>`: `backs.set("farm", herd.backs(&models, view.eye))` each frame; for your own beasts `(number, beast.solid(&build))`. An animal does not bump into its own box |
| To go | `beast.tread(..)` on foot; the gait follows the speed. `four::speeds(build.leg)` tells how fast it walks, trots, canters, gallops |
| To fly, to swim | `beast.fly_to(..)`, `beast.swim_to(..)`; ask `ahead_is_free` now and then |
| Stunned | `beast.slump(..)` in each step instead of `tread`; later `take(Pose::Stand)`. Is it hit? `luck::off_line(beast.middle(&build), from, to) < build.hit` |
| Where its saddle, collar, beak is | `batch.last().point(&model, joint, place)` after drawing it, or your own `Posed` |

## A herd

Grazes, strolls, looks round, lies, sleeps at night, goes under its roof at night and in the rain, gives way to walkers, runs from cars
and shots, and gets up again when it was stunned. It never leaves its field.

```rust
let build = &models[0].build;
let mut herd = Herd::new(Field::rect(low, high), Habits { shy: 4.0, ..Habits::of(build) }, 7);
herd.stable = Some(Stable { inside: Field::rect(a, b), door }); // the door lies between the two; draw and build the house yourself
for _ in 0..8 {
    herd.add(0, build, &town.solids); // 0: its number in `models`
}
// In each step, while herd.is_near(view.eye, 250.0). `people` are those near the field: place and speed; a car is one of them.
herd.step(&models, &town.solids, Day { dark, rain }, &people, STEP);
// When something happens:
herd.scare(at, 40.0);
if let Some(i) = herd.hit(&models, from, to) { herd.stun(i, blow, 6.0); }
herd.send(i, trough, false); // it comes; herd.lead(i) and herd.let_go(i) for a halter, a rider or a trailer
// Drawing: for g in &herd.all { batch.draw(&models[usize::from(g.beast.model)], &g.beast.between(share), &eye); }
```

`g.mood()` tells what each one is about (for sounds and prompts), `herd.nearest(at)` who is near enough to pet. Hens are a herd too:
`Habits { rests: Pose::Sit, .. }`. One that only walks about: `eats: Pose::Stand`. A herd has up to about thirty.

Cost: near 1000 to 1800 points, far 500 to 800, nothing out of sight. Draw the nearest first; the cap of the batch does the rest.

## Look at it

`picture::faults(&model)` says in words what is wrong with a shape (too many points, a pose under the ground); the example prints it, and
a test of yours can say that it is empty.

`cargo run -p oc-beasts --example beast_sheet -- target/beasts.png horse hen` draws two rows of six pictures for each kind on the CPU, in the
game's light and about its resolution: standing, eating, lying, stunned, then walk, trot, gallop. Copy `examples/beast_sheet.rs` into your
crate and put your animals into its list. Judge the outline first: is it clear which animal it is without its colour?
