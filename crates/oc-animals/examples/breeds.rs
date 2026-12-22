//! Draws the breeds and the shelter to a PNG: `cargo run -p oc-animals --example breeds -- <out.png> [name ...]`.
//! Without names: all of them side by side on one scale. With names: every pose and gait of those. `shelter`: the house and its yard.

use glam::{Vec2, Vec3};
use oc_animals::{
    breeds::{Breed, cats, dogs},
    shelter,
};
use oc_beasts::{
    Beast, Build, Feet, Luck, Model,
    picture::{Sheet, View, faults},
    ring,
};

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "target/breeds.png".into());
    let wanted: Vec<String> = args.collect();
    let mut sheet = Sheet::new(1.0);
    for (all, metres) in [(dogs(), 1.75), (cats(), 0.95)] {
        sheet.metres = metres;
        for b in all {
            report(b);
            for o in all.iter().take_while(|o| o.name != b.name).filter(|o| o.differs(b) < 0.2) {
                println!("    WRONG: looks like {}, {:.2}", o.name, o.differs(b));
            }
            if wanted.iter().any(|w| w == b.name) {
                sheet.kind(&b.model);
            }
        }
        if wanted.is_empty() {
            for b in all {
                let mut beast = Beast::new(Vec3::ZERO, 0.0, &mut Luck(3));
                (beast.size, beast.beat, beast.phase) = (1.0, 0.0, 0.0);
                sheet.add(&b.model, &beast, 0.0, View::Side);
                sheet.add(&b.model, &beast, 0.0, View::Quarter);
            }
        }
    }
    if wanted.iter().any(|w| w == "shelter") {
        let mut house = Model::new(Build::of(Feet::None, 1.0, 1.0, 1.0, 0.1), Vec3::ZERO);
        for b in shelter::blocks(0.0) {
            // The street is before it.
            let at = b.centre - Vec3::new(-154.0, 0.0, -425.0);
            let half = b.size / 2.0;
            let end = Vec3::Y * half.y;
            house.near(0, |p| p.loft(&[ring(at - end, Vec2::new(half.x, half.z)), ring(at + end, Vec2::new(half.x, half.z))], 4, b.colour));
        }
        let mut beast = Beast::new(Vec3::ZERO, std::f32::consts::PI, &mut Luck(3));
        (beast.size, beast.ground) = (1.0, None);
        sheet.metres = 26.0;
        for v in [View::Front, View::Quarter, View::Side, View::Top] {
            sheet.add(&house, &beast, 0.0, v);
        }
    }
    sheet.save(out)
}

fn report(b: &Breed) {
    let (near, far) = b.model.points();
    println!("{}: {near} points near, {far} far, voice {:.2}, runs {} m/s", b.name, b.voice, b.runs);
    for fault in faults(&b.model) {
        println!("    WRONG: {fault}");
    }
}
