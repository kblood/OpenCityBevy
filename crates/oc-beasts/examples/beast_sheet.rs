//! Draws kinds of the kit to a PNG: `cargo run -p oc-beasts --example beast_sheet -- <out.png> [name ...]`.
//! `herd` shows six moments of a herd's day from above. Copy this file into your own crate and put your animals into the list.

use glam::{Vec2, Vec3};
use oc_beasts::{
    Bird, Coat, Ears, Fish, FourLegs, Horns, Long, Mane, Model, Pattern, Plumage, Tail,
    field::Field,
    herd::{Day, Habits, Herd, Stable},
    picture::{Sheet, View, faults},
};
use oc_city::collide::World;

/// Name, the width of a picture in metres, and the model.
type Kind = (&'static str, f32, fn() -> Model);

const KINDS: &[Kind] = &[
    ("horse", 3.2, || {
        let coat = Coat { mane: 0x1d1714, tail: 0x1d1714, legs: 0x2a1f19, muzzle: 0x4a3022, ..Coat::plain(0x8a4f2a, 0x7a4424, 0x5e341c) };
        FourLegs { mane: Mane::Hair(0.16), coat, ..FourLegs::hoofed(1.55) }.model()
    }),
    ("cow", 3.4, || {
        let coat = Coat {
            mark: 0x1f1c1b,
            pattern: Pattern::Patches { share: 0.45, size: 0.5 },
            muzzle: 0xc79a8c,
            seed: 4,
            ..Coat::plain(0xe8e4da, 0xdcd7cc, 0xc4beb2)
        };
        FourLegs {
            withers: 1.35,
            croup: 1.37,
            length: 1.75,
            chest: [0.55, 0.78],
            waist: [0.66, 0.78],
            hips: [0.56, 0.66],
            neck: [0.52, 0.52, 0.3],
            neck_up: 0.3,
            head: [0.55, 0.24, 0.26],
            face: 0.75,
            ears: Ears::Side,
            ear: [0.2, 0.12],
            horns: Horns::Cow(0.2),
            tail: Tail::Tuft,
            tail_size: [1.0, 0.045],
            tail_up: -1.5,
            udder: true,
            coat,
            ..FourLegs::hoofed(1.35)
        }
        .model()
    }),
    ("dog", 1.4, || FourLegs { ears: Ears::Hang, ear: [0.12, 0.08], ..FourLegs::pawed(0.56) }.model()),
    ("elephant", 6.5, || {
        FourLegs { trunk: 1.9, tusks: 0.9, ears: Ears::Sheet, ear: [1.2, 0.95], tail_size: [1.3, 0.09], ..FourLegs::heavy(2.9) }.model()
    }),
    ("dove", 0.55, || Bird::songbird(0.18).model()),
    ("duck", 0.9, || {
        Bird { plumage: Plumage { head: 0x1f5a3a, neck: 0x1f5a3a, ..Bird::waterfowl(0.34).plumage }, ..Bird::waterfowl(0.34) }.model()
    }),
    ("hen", 0.9, || Bird { plumage: Plumage::plain(0xa85a2a, 0xc07a3e), ..Bird::fowl(0.3) }.model()),
    ("eagle", 2.2, || {
        Bird { plumage: Plumage { head: 0xe9e4d8, neck: 0xe9e4d8, tail: 0xe9e4d8, ..Bird::raptor(0.42).plumage }, ..Bird::raptor(0.42) }
            .model()
    }),
    ("stork", 2.0, || {
        Bird {
            plumage: Plumage { tip: 0x1c1b1b, beak: 0xc4482a, legs: 0xc4482a, ..Plumage::plain(0xeae7df, 0xeae7df) },
            ..Bird::wader(0.5)
        }
        .model()
    }),
    ("ostrich", 3.2, || Bird::runner(1.0).model()),
    ("python", 3.0, || {
        let coat =
            Coat { mark: 0x4a3018, pattern: Pattern::Patches { share: 0.42, size: 0.14 }, ..Coat::plain(0xa8884e, 0xb4965c, 0xd8c79a) };
        Long { wide: 0.17, coat, ..Long::snake(3.2) }.model()
    }),
    ("cobra", 1.5, || {
        let coat = Coat::plain(0x3c3226, 0x4c4030, 0xc9b27c);
        Long { hood: 0.17, coat, ..Long::snake(1.5) }.model()
    }),
    ("iguana", 1.5, || Long { ridge: 0.035, ..Long::lizard(1.4) }.model()),
    ("crocodile", 3.8, || Long::crocodile(3.6).model()),
    ("trout", 0.6, || Fish::fish(0.4).model()),
    ("shark", 3.4, || Fish::shark(2.6).model()),
    ("dolphin", 3.0, || Fish::dolphin(2.3).model()),
    ("ray", 3.6, || Fish::ray(3.0).model()),
];

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "target/beasts.png".into());
    let wanted: Vec<String> = args.collect();
    let mut sheet = Sheet::new(1.0);
    for (name, metres, make) in KINDS.iter().filter(|k| wanted.is_empty() || wanted.iter().any(|w| w == k.0)) {
        let model = make();
        let (near, far) = model.points();
        println!("{name}: {} joints, {near} points near, {far} far", model.joints.len());
        for fault in faults(&model) {
            println!("    WRONG: {fault}");
        }
        sheet.metres = *metres;
        sheet.kind(&model);
    }
    if wanted.is_empty() || wanted.iter().any(|w| w == "herd") {
        herd(&mut sheet);
    }
    sheet.save(out)
}

/// Cows on a field of 28 by 22 metres with a stable at its side: grazing, a walker, a shot, one stunned, rain, and night.
fn herd(sheet: &mut Sheet) {
    let models: Vec<Model> = KINDS.iter().filter(|k| k.0 == "cow").map(|k| k.2()).collect();
    let solids = World::from_boxes(Vec::new());
    let mut herd = Herd::new(Field::rect(Vec2::new(-14.0, -11.0), Vec2::new(14.0, 11.0)), Habits::of(&models[0].build), 5);
    herd.stable = Some(Stable { inside: Field::rect(Vec2::new(15.0, -6.0), Vec2::new(23.0, 6.0)), door: Vec2::new(14.5, 0.0) });
    for _ in 0..9 {
        herd.add(0, &models[0].build, &solids);
    }
    sheet.metres = 46.0;
    let mut picture = |herd: &mut Herd, what: &str, seconds: f32, day: Day, people: &[(Vec2, f32)]| {
        for _ in 0..(seconds / oc_beasts::STEP) as u32 {
            herd.step(&models, &solids, day, people, oc_beasts::STEP);
        }
        println!("{what}:");
        for g in &herd.all {
            println!("    {:?} at {:.1}, inside {}", g.mood(), g.beast.at, g.is_inside());
        }
        // The middle of the picture is the first one; so let that be a small thing in the middle of the field.
        let mut all = vec![oc_beasts::Beast::new(Vec3::ZERO, 0.0, &mut oc_beasts::Luck(1))];
        all[0].size = 0.05;
        all.extend(herd.all.iter().map(|g| g.beast));
        sheet.scene(&models, &all, 0.0, View::Top);
    };
    let day = Day::default();
    picture(&mut herd, "a minute on the field", 60.0, day, &[]);
    picture(&mut herd, "somebody strolls in", 6.0, day, &[(Vec2::ZERO, 1.4)]);
    herd.stun(2, Vec3::X * 5.0, 5.0);
    picture(&mut herd, "one is stunned, the others run", 1.5, day, &[]);
    picture(&mut herd, "a minute later", 60.0, day, &[]);
    picture(&mut herd, "rain", 100.0, Day { rain: true, dark: false }, &[]);
    picture(&mut herd, "the next noon", 200.0, day, &[]);
}
