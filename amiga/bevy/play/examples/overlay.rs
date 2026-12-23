//! Paints the game's texts and map twice, by the game's own canvas and by the renderer's overlay from the canvas's notes, and
//! compares them dot by dot: `overlay [picture.png]`. Fails when they differ by more than the rounding of the map.

use bevy::math::Vec2;
use oc_amiga_render::overlay::Overlay;
use oc_city::export::{Bounds, BoxRow, City, Rect, Tile};
use oc_hud::{
    bindings::{Bindings, Side},
    canvas::{BLUE, Canvas, letter},
    city_map::{Chart, CityMap, Ground, Stroke},
    plugin::HudNotes,
    tips::{HINT, TIPS},
    view::*,
};
use std::{error::Error, fs::File, io::BufWriter};

#[path = "../src/paint.rs"]
mod paint;

fn city() -> CityMap {
    let bounds = Bounds { min_x: -240.0, min_z: -240.0, max_x: 240.0, max_z: 240.0 };
    let none = || (Vec::new(), Vec::new(), Vec::new());
    let ((flats, trees, facades), (props, lamps, signal_poles)) = (none(), (Vec::new(), Vec::new(), Vec::new()));
    let (mut roads, mut slabs, mut boxes) = (Vec::new(), Vec::new(), Vec::new());
    for i in -3..3i32 {
        let at = i as f32 * 80.0;
        let half = [7.0, 4.0, 5.0][i.unsigned_abs() as usize % 3];
        let kind = [0, 3, 2][i.unsigned_abs() as usize % 3];
        roads.push(Rect { x0: at - half, z0: -240.0, x1: at + half, z1: 240.0, kind });
        roads.push(Rect { x0: -240.0, z0: at - half, x1: 240.0, z1: at + half, kind });
        for j in -3..3 {
            let (x, z) = (at + 40.0, j as f32 * 80.0 + 40.0);
            slabs.push(Rect { x0: x - 32.0, z0: z - 32.0, x1: x + 32.0, z1: z + 32.0, kind: 0 });
            let size = [22.0, 20.0, 30.0];
            boxes.push(BoxRow { centre: [x - 14.0, 10.0, z], size, yaw: 0.0, pitch: 0.0, colour: 0, flags: 0, facade: -1 });
        }
    }
    let tile = Tile { key: "0,0".into(), bounds, roads, slabs, flats, boxes, trees, facades, sites: 0, props, lamps, signal_poles };
    // Lines at every slope, thin and thick, some out of sight.
    let strokes = (0..24).map(|i| {
        let way = Vec2::from_angle(i as f32 * 0.27) * (30.0 + 12.0 * i as f32);
        let from = Vec2::new((i % 5) as f32 * 40.0 - 60.0, (i % 7) as f32 * 30.0 - 90.0);
        Stroke { ground: [Ground::Bus, Ground::Rail, Ground::Ferry][i % 3], from, to: from + way, width: [1.0, 6.0, 12.0, 25.0][i % 4] }
    });
    let chart = Chart { strokes: strokes.collect(), ..Default::default() };
    CityMap::of(&City { tiles: vec![tile], parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 }, &chart)
}

fn shown(w: i32, h: i32, step: f32, round: bool) -> Shown {
    let at = Vec2::new(step * 13.7, step * -9.1);
    let marks = [(Icon::Goal, 60.0, -40.0), (Icon::Police, 30.0, 25.0), (Icon::Garage, 300.0, 40.0)].map(|(icon, x, z)| Mark {
        at: at + Vec2::new(x, z),
        icon,
        far: true,
    });
    let search = Search { at: at + Vec2::new(20.0, 10.0), radius: 30.0, ink: BLUE };
    let bindings = Bindings::default();
    Shown {
        map: Some(SmallMap::new(
            Places::of(w, h).map,
            SmallMapInput {
                at,
                look: Vec2::from_angle(step),
                face: Vec2::from_angle(step * 0.7),
                radius: map_radius(12.0, at, Some(search)),
                round,
                turning: true,
                marks: &marks,
                route: &mut [at, at + Vec2::new(0.0, -80.0), at + Vec2::new(200.0, -80.0)].into_iter(),
                route_ink: ROUTE_GOAL,
                search: Some(search),
                grounds: &[Search { radius: 45.0, ..search }],
            },
        )),
        vitals: Some(Vitals { health: 64, armour: 45, flash: false }),
        stars: Stars { lit: 3, dark: false, grey: false, eye: Some(7), seen: false },
        money: Money { cash: dollars(1000 + step as i64), change: "+$250".into(), gain: true },
        gun: Gun { name: "Halberd pump shotgun".into(), count: "8 / 120".into(), warn: false },
        goal: GoalShown {
            text: "Bring the van to the harbour garage".into(),
            time: clock(65.0 - step),
            hurry: false,
            count: "2 / 5".into(),
        },
        notice: NoticeShown { text: "Mission passed".into(), big: true },
        aim: Aim { gap: Some(6), hit: true, kill: false, hurt: vec![(3, 2), (9, 3)], scope: false },
        tip: TipShown { title: "Shops".into(), text: bindings.say(TIPS[3].text, Side::Keys), hint: bindings.say(HINT, Side::Keys) },
        bar: Some(BarShown { text: "A witness calls the police".into(), fill: 60, good: false }),
        prompt: "F  STEAL THE MOTE HATCH".into(),
        line: LineShown { who: "Mrs. Østergård".into(), text: "You are late. ÅRHUS, señora: the keys are in it.".into() },
        dash: Some(Dash { speed: 128, gear: '3', shape: 55, fuel: Some(35) }),
        flight: Some(FlightShown { height: 1234, climb: -125, heading: 45, power: Some(58), word: "ENGINE OFF", alarm: true }),
        ..Default::default()
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let city = city();
    let mut worst = (0, 0);
    for (w, h) in [(320, 240), (320, 180), (640, 480)] {
        for round in [true, false] {
            let (mut own, mut noting) = (Canvas::new(w as usize, h as usize), Canvas::noting(w as usize, h as usize));
            let mut notes = HudNotes::default();
            notes.levels = city.levels.clone();
            let mut overlay = Overlay::new(w, h, letter);
            let mut last = None;
            for step in 0..12 {
                let next = shown(w, h, step as f32, round);
                draw(&mut own, &city, &next, last.as_ref());
                draw(&mut noting, &city, &next, last.as_ref());
                last = Some(next);
                notes.orders.append(noting.orders.as_mut().ok_or("no notes")?);
                paint::paint(&mut notes, &mut overlay);
                let map = Places::of(w, h).map;
                let mut wrong = (0, 0);
                for (i, d) in own.dots.chunks_exact(4).enumerate() {
                    let (x, y) = (i as i32 % w, i as i32 / w);
                    if d[3] != overlay.ink(x, y)[3] || d[3] > 0 && *d != overlay.ink(x, y) {
                        if map.holds(x, y) { wrong.0 += 1 } else { wrong.1 += 1 }
                    }
                }
                worst = (worst.0.max(wrong.0 * 1000 / (map.w * map.h)), worst.1.max(wrong.1));
            }
            if let (Some(path), 320, 240, true) = (std::env::args().nth(1), w, h, round) {
                let dots: Vec<u8> = (0..w * h).flat_map(|i| overlay.ink(i % w, i / w)).collect();
                let mut png = png::Encoder::new(BufWriter::new(File::create(path)?), w as u32, h as u32);
                png.set_color(png::ColorType::Rgba);
                png.write_header()?.write_image_data(&dots)?;
            }
        }
    }
    println!("dots that differ, at worst: {} of 1000 on the map, {} elsewhere", worst.0, worst.1);
    if worst.0 > 10 || worst.1 > 0 { Err("the two do not agree".into()) } else { Ok(()) }
}
