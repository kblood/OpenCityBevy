//! The picture on the screen of an Amiga: drawn by a 3D card through minigl.library, or by the processor if there is none.
//! Keys and mouse come from the same window.

use crate::{draw::every_model, hands};
use oc_amiga_render::{
    city::City,
    fixed::Sines,
    front,
    front::Front,
    gl::{Gl, Scene, lay},
    overlay::Overlay,
};
use oc_minigl::{
    minigl::{MiniGl, Way, Wish},
    stage::{Event, Stage},
};

pub struct Card {
    pub gl: MiniGl,
    scene: Scene,
    /// Nothing of the city has been shown yet.
    new: bool,
}

impl Card {
    pub fn open([width, height]: [i32; 2], city: &mut City) -> Result<Card, String> {
        let mut gl = MiniGl::open(&Wish { width, height, depth: 16, way: Way::Ours, window: false, wait: 0, input: true })?;
        let all = every_model(city);
        let now = std::mem::replace(&mut city.movers, all);
        let scene = Scene::new(city, false, &mut gl);
        city.movers = now;
        Ok(Card { scene, gl, new: true })
    }

    /// Only texts, on black.
    pub fn loading(&mut self, over: &mut Overlay) {
        self.gl.blank();
        lay(over, &mut self.gl);
        self.gl.end();
    }

    pub fn draw(&mut self, city: &mut City, view: &front::View, front: &Front, sines: &Sines, over: &mut Overlay) {
        // Behind the loading picture there is time for all of it.
        while !self.scene.turn(city, view.eye.night, &mut self.gl) && self.new {}
        self.new = false;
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
