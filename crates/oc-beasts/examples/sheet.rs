//! Draws kinds of the kit to a PNG: `cargo run -p oc-beasts --example sheet -- <out.png> [name ...]`.
//! Copy this file into your own crate and put your animals into the list.

use oc_beasts::{Bird, Coat, Ears, FourLegs, Horns, Mane, Model, Pattern, Plumage, Tail, picture::Sheet};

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
        sheet.metres = *metres;
        sheet.kind(&model);
    }
    sheet.save(out)
}
