//! Draws the world as it stands at the end of a frame, and takes the time of every part.

use crate::{
    gather::{Cars, People, gather, place, turn},
    lively::{self, Lively},
    paint::paint,
    tell::{Counted, Frame, GlCount, Part, Tale, ticks},
};
use bevy::{measure::held, prelude::*};
use oc_amiga_render::{
    city::{City, Mover},
    fixed::{Reciprocals, Sines},
    front::{Detail, Eye, Front, View as Sight, Work},
    gl::Scene,
    models::KINDS,
    overlay::Overlay,
    soft::{Format, Paint, Soft},
};
use oc_contract::{Clock, View};
use oc_hud::{canvas::letter, plugin::HudNotes};
use opencity_bevy::game::Game;
use std::{
    fs::File,
    io::BufWriter,
    path::PathBuf,
    time::{Duration, Instant},
};

pub struct Settings {
    pub city: PathBuf,
    pub size: (i32, i32),
    pub low: bool,
    pub deep: bool,
    pub free: bool,
    /// Game seconds from one picture on disk to the next.
    pub every: f64,
    pub out: Option<PathBuf>,
    pub steps: Vec<usize>,
}

enum Canvas {
    Indexed(Soft),
    Deep(Soft<u16>, [Paint; 2]),
}

#[derive(Resource)]
pub struct Picture {
    settings: Settings,
    pub city: City,
    front: Front,
    overlay: Overlay,
    canvas: Canvas,
    sines: Sines,
    reciprocals: Reciprocals,
    /// The 3D library's side, for counting only: day and night.
    scenes: [Scene; 2],
    next: f64,
    began: Option<Instant>,
    /// When the last picture was done.
    done: Instant,
    stepping: bool,
    #[cfg(feature = "spans")]
    slow: crate::tell::Slow,
    tale: Tale,
}

impl Picture {
    pub fn size(&self) -> [i32; 2] {
        self.settings.size.into()
    }

    pub fn new(settings: Settings) -> Result<Picture, String> {
        let before = held().0;
        let data = std::fs::read(&settings.city).map_err(|e| format!("{}: {e}", settings.city.display()))?;
        let mut city = City::read(&data).map_err(|e| format!("{}: {e:?}", settings.city.display()))?;
        drop(data);
        city.movers.clear();
        city.movers.reserve(1024);
        let (w, h) = settings.size;
        let canvas = if settings.deep {
            Canvas::Deep(Soft::new_16(w, h), [0, 1].map(|i| Paint::new(&city.looks[i], Format::Rgb565)))
        } else {
            Canvas::Indexed(Soft::new(w, h))
        };
        let own = held().0 - before;
        let tale = Tale::new(&settings, own, &Scene::new(&city, false, &mut GlCount::default()));
        // Every model in every colour, as the 3D library's side wants to know them beforehand.
        let materials = city.looks[0].rgb.len() as u8;
        let every = (0..KINDS)
            .flat_map(|kind| (0..materials).map(move |material| Mover { x: 0, z: 0, y: 0, yaw: 0, kind, material, size: [0; 3] }));
        city.movers.extend(every);
        let scenes = [false, true].map(|night| Scene::new(&city, night, &mut GlCount::default()));
        city.movers.clear();
        if let Some(out) = &settings.out {
            std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        Ok(Picture {
            settings,
            city,
            front: Front::default(),
            overlay: Overlay::new(w, h, letter),
            canvas,
            sines: Sines::default(),
            reciprocals: Reciprocals::default(),
            scenes,
            next: 0.0,
            began: None,
            done: Instant::now(),
            stepping: false,
            #[cfg(feature = "spans")]
            slow: Default::default(),
            tale,
        })
    }
}

pub fn draw(
    mut picture: ResMut<Picture>,
    mut notes: ResMut<HudNotes>,
    game: Option<Res<Game>>,
    view: Res<View>,
    clock: Res<Clock>,
    people: People,
    cars: Cars,
    lively: Res<Lively>,
    signals: Option<Res<oc_traffic::wants::Signals>>,
) {
    if !game.is_some_and(|g| g.ready) {
        return;
    }
    let p = &mut *picture;
    // Rules: all since the last picture. With stepping, instructions take the place of time.
    let (mut counted, rules) = (Counted::new(p.stepping), p.done.elapsed());
    #[cfg(feature = "spans")]
    p.slow.look(p.tale.frames(), rules);
    counted.close(Part::Rules);
    let begin = Instant::now();
    gather(&mut p.city.movers, &clock, &people, &cars);
    lively::gather(&mut p.city.movers, &lively, signals.as_deref(), view.eye);
    let (f, night) = (view.forward, !(6.2..20.0).contains(&clock.hour));
    let eye = Eye { at: place(view.eye), yaw: turn(f.x.atan2(f.z)), pitch: turn((-f.y).clamp(-1.0, 1.0).asin()), night };
    let gathered = begin.elapsed();
    counted.close(Part::Gather);

    let (w, h) = p.settings.size;
    let mut sight = Sight::new(eye, w, h, &p.sines, &p.reciprocals);
    if p.settings.low {
        sight.detail = Detail::LOW;
    }
    let mut work = Work::default();
    p.front.look(&p.city, &sight, &mut work);
    let found = begin.elapsed();
    let clock_of = if p.stepping { crate::tell::instructions } else { ticks };
    let (work, spent) = match &mut p.canvas {
        Canvas::Indexed(soft) => {
            (soft.work, soft.clock) = (work, Some(clock_of));
            soft.draw(&p.city, &sight, &p.front, &p.reciprocals, &p.sines);
            (soft.work, soft.spent)
        }
        Canvas::Deep(soft, paints) => {
            (soft.work, soft.clock) = (work, Some(clock_of));
            soft.draw_16(&paints[night as usize], &p.city, &sight, &p.front, &p.reciprocals, &p.sines);
            (soft.work, soft.spent)
        }
    };
    let drawn = begin.elapsed();
    counted.close_drawing(spent);
    let begin = Instant::now();
    paint(&mut notes, &mut p.overlay);
    let painted = begin.elapsed();
    counted.close(Part::Paint);
    match &mut p.canvas {
        Canvas::Indexed(soft) => p.overlay.onto(&mut soft.pixels, w as usize, &p.city.looks[night as usize], night),
        Canvas::Deep(soft, _) => p.overlay.onto_16(&mut soft.pixels, w as usize, Format::Rgb565),
    }
    let laid = begin.elapsed() - painted;
    counted.close(Part::Lay);
    // The ticks only say how the drawing divides; its length comes from the same clock as the rest.
    let fill = (drawn - found).mul_f64(spent[1] as f64 / (spent[0] as f64 + spent[1] as f64).max(1.0));

    if p.stepping {
        bevy::steps::end();
        p.tale.counted(counted);
        p.stepping = false;
    } else if p.began.is_some() {
        let times = [rules, gathered, drawn - gathered - fill, fill, painted, laid].map(|d| d.as_secs_f32() * 1000.0);
        let mut tiles = [0; 2];
        p.overlay.tiles(|_, _, _, new| tiles = [tiles[0] + 1, tiles[1] + new.is_some() as u32]);
        p.tale.frame(Frame { times, work, movers: p.city.movers.len() as u32, tiles, covered: p.overlay.covered() });
    }
    let began = *p.began.get_or_insert_with(Instant::now);
    if clock.seconds >= p.next {
        p.next += p.settings.every;
        let mut gl = GlCount::default();
        p.scenes[night as usize].draw(&p.city, &sight, &p.front, &p.sines, None, &mut gl);
        p.tale.library(&gl);
        if let Err(e) = p.save(night, clock.seconds) {
            eprintln!("oc-amiga-play: {e}");
        }
    }
    // At most 30 pictures a second, counted from the start, so that one slow frame is caught up.
    let due = began + Duration::from_secs_f64(p.tale.frames() as f64 / 30.0);
    if !p.settings.free {
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
    if p.settings.steps.contains(&(p.tale.frames() + 1)) {
        p.settings.steps.retain(|&n| n != p.tale.frames() + 1);
        p.stepping = true;
    }
    p.done = Instant::now();
    #[cfg(feature = "spans")]
    p.slow.begin();
    if p.stepping {
        bevy::steps::begin();
    }
}

impl Picture {
    fn save(&self, night: bool, seconds: f64) -> Result<(), String> {
        let Some(out) = &self.settings.out else { return Ok(()) };
        let path = out.join(format!("{:02}.png", seconds.round()));
        let file = File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (w, h) = self.settings.size;
        let mut png = png::Encoder::new(BufWriter::new(file), w as u32, h as u32);
        let rgb: Vec<u8>;
        let data = match &self.canvas {
            Canvas::Indexed(soft) => {
                png.set_color(png::ColorType::Indexed);
                png.set_palette(&self.city.looks[night as usize].palette[..]);
                &soft.pixels
            }
            Canvas::Deep(soft, _) => {
                png.set_color(png::ColorType::Rgb);
                let wide = |c: u16, at: u32, bits: u32| ((c >> at & ((1 << bits) - 1)) as u32 * 255 / ((1 << bits) - 1)) as u8;
                rgb = soft.pixels.iter().flat_map(|&c| [wide(c, 11, 5), wide(c, 5, 6), wide(c, 0, 5)]).collect();
                &rgb
            }
        };
        png.write_header().and_then(|mut p| p.write_image_data(data)).map_err(|e| format!("{}: {e}", path.display()))
    }
}
