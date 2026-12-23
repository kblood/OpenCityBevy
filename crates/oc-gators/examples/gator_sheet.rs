//! Draws every shape of this crate to a PNG: `cargo run -p oc-gators --example gator_sheet -- <out.png> [name ...]`.

use oc_beasts::{
    Model,
    picture::{Sheet, faults},
};
use oc_gators::model;

/// Name, the width of a picture in metres, and the model.
type Shape = (&'static str, f32, fn() -> Model);

const SHAPES: [Shape; 9] = [
    ("alligator", 3.0, model::alligator),
    ("crocodile", 3.0, model::crocodile),
    ("giant", 5.2, model::giant),
    ("hatchling", 0.45, model::hatchling),
    ("nest", 3.2, model::nest),
    ("board", 2.4, model::board),
    ("egret", 1.6, model::egret),
    ("duck", 0.9, model::duck),
    ("boar", 1.8, model::boar),
];

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "target/gators.png".into());
    let wanted: Vec<String> = args.collect();
    let mut sheet = Sheet::new(1.0);
    for (name, metres, make) in SHAPES.iter().filter(|k| wanted.is_empty() || wanted.iter().any(|w| w == k.0)) {
        let model = make();
        let (near, far) = model.points();
        println!("{name}: {near} points near, {far} far");
        faults(&model).iter().for_each(|f| println!("    {f}"));
        sheet.metres = *metres;
        sheet.kind(&model);
    }
    sheet.save(out)
}
