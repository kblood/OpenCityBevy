//! The picture on the screen of an Amiga: drawn by a 3D card through minigl.library, or by the processor if there is none.
//! Keys and mouse come from the same window.

use crate::{draw::every_model, hands};
use oc_amiga_render::{
    city::City,
    fixed::Sines,
    front,
    front::Front,
    gl::{Gl, Scene},
    overlay::Overlay,
};
use oc_minigl::{
    minigl::{MiniGl, Way, Wish},
    stage::{Event, Stage},
};

pub struct Card {
    pub gl: MiniGl,
    /// Of the city, by day or by night.
    scene: Scene,
    night: bool,
}

fn scene(city: &mut City, night: bool, gl: &mut MiniGl) -> Scene {
    let all = every_model(city);
    let now = std::mem::replace(&mut city.movers, all);
    let scene = Scene::new(city, night, gl);
    city.movers = now;
    scene
}

impl Card {
    pub fn open([width, height]: [i32; 2], city: &mut City) -> Result<Card, String> {
        let mut gl = MiniGl::open(&Wish { width, height, depth: 16, way: Way::Ours, window: false, wait: 0, input: true })?;
        Ok(Card { scene: scene(city, false, &mut gl), gl, night: false })
    }

    /// Only texts, on black.
    pub fn loading(&mut self, over: &mut Overlay) {
        self.gl.blank();
        over.tiles(|id, x, y, pixels| {
            if let Some(pixels) = pixels {
                self.gl.tile(id, pixels);
            }
            self.gl.flat(id, x, y);
        });
        self.gl.end();
    }

    pub fn draw(&mut self, city: &mut City, view: &front::View, front: &Front, sines: &Sines, over: &mut Overlay) {
        let night = view.eye.night;
        if std::mem::replace(&mut self.night, night) != night {
            self.scene = scene(city, night, &mut self.gl);
        }
        self.scene.draw(city, view, front, sines, Some(over), &mut self.gl);
    }
}

pub fn show(stage: &Stage, pixels: &[u8], [w, h]: [i32; 2], palette: &[u8]) {
    let colours = std::array::from_fn(|i| u32::from_be_bytes([0, palette[i * 3], palette[i * 3 + 1], palette[i * 3 + 2]]));
    stage.show(pixels, w, h, &colours);
}

/// What happened at the window since the last call.
pub fn events(stage: &Stage) -> impl Iterator<Item = hands::Event> {
    stage.events().into_iter().filter_map(|e| {
        Some(match e {
            Event::Key(code, down) => hands::Event::Key(code, down),
            Event::Button(n, down) => hands::Event::Button(n, down),
            Event::Moved(x, y) => hands::Event::Moved(x, y),
            Event::Active(false) => hands::Event::Left,
            Event::Active(true) => return None,
        })
    })
}
