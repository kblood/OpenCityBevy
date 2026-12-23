//! Draws the world as it stands at the end of a frame, and takes the time of every part.

use crate::{
    gather::{Cars, Course, People, gather, place, turn},
    lively::{self, Lively},
    paint::paint,
    tell::{Counted, Frame, GlCount, Part, Tale, ticks},
};
use bevy::{measure::held, prelude::*, time::TimeUpdateStrategy};
use oc_amiga_render::{
    city::{City, Mover},
    fixed::{Reciprocals, Sines},
    front::{Detail, Eye, Front, View as Sight, Work},
    gl::Scene,
    models::KINDS,
    overlay::{Dots, Overlay},
    soft::{Format, Paint, Soft},
};
use oc_contract::{Clock, View};
use oc_hud::{
    canvas::{Canvas as Paper, letter},
    pages::draw_loading,
    plugin::HudNotes,
    wants::Settings as Chosen,
};
use oc_water::water::{flat, still};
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
    /// Not through a 3D card, though there is one.
    #[cfg_attr(not(target_os = "amigaos"), allow(dead_code))]
    pub soft: bool,
    pub free: bool,
    /// Pictures a second of the game, and at most in truth.
    pub fps: f64,
    /// Two pictures for each step of the rules, one of them half way through the work.
    pub between: bool,
    /// Game seconds from one picture on disk to the next.
    pub every: f64,
    pub out: Option<PathBuf>,
    pub steps: Vec<usize>,
    /// Somebody's keys are typed: pictures are kept by what was drawn and not by the game's clock.
    pub typed: bool,
}

/// So many steps of the rules run before the first picture: the first ones place everybody and cost seconds on an Amiga.
const WARM: u32 = 3;
/// So far behind the game catches up, in seconds. After a longer stop it goes on from there.
const BEHIND: f64 = 0.5;
/// The longest and the shortest step of the rules when they follow the clock.
const STEPS: [f64; 2] = [0.2, 1.0 / 60.0];
/// Seconds an Amiga usually loads, for the bar.
const LOADS: f32 = 72.0;

/// What everything under water goes over into, by day and by night.
const WATER: [[u8; 3]; 2] = [[44, 88, 108], [10, 20, 28]];

enum Canvas {
    Indexed(Soft),
    Deep(Soft<u16>, [Paint; 2]),
    #[cfg(target_os = "amigaos")]
    Card(Box<crate::card::Card>),
}

#[derive(Resource)]
pub struct Picture {
    settings: Settings,
    pub city: City,
    front: Front,
    overlay: Overlay,
    canvas: Canvas,
    /// Where a picture of the processor's own is shown.
    #[cfg(target_os = "amigaos")]
    stage: Option<oc_minigl::stage::Stage>,
    sines: Sines,
    reciprocals: Reciprocals,
    /// Since the last step, and where the eye was then; none once the picture between is done.
    course: Course,
    eye: Option<Eye>,
    /// The colour of the water while the eye is under it, and in 16 bits all colours as they are there, by night or not.
    under: Option<[u8; 3]>,
    sunk: Option<(bool, Paint)>,
    /// The last step's picture went to disk.
    kept: bool,
    /// What a 3D library would get, for counting only: day and night. None with a real one.
    scenes: Vec<Scene>,
    next: f64,
    /// When the next picture may be shown at the earliest; none while the game goes as fast as it can.
    due: Option<Instant>,
    /// The first picture is done, which nothing counts.
    begun: bool,
    quick: bool,
    /// When the last step's picture was done, and how long a step takes, evened out.
    stepped: Option<Instant>,
    took: f64,
    /// When the program began, and the loading picture last changed.
    born: Instant,
    told: Option<Instant>,
    /// Steps of the rules so far without a picture.
    warm: u32,
    /// When the last picture was done.
    done: Instant,
    stepping: bool,
    #[cfg(feature = "spans")]
    slow: crate::tell::Slow,
    tale: Tale,
}

// SAFETY: Bevy asks for this of every resource. Its systems here all run on the thread that opened the screen: the crate is built
// without `multi_threaded`. The game's other threads (loading, the guard) never see the world.
#[cfg(target_os = "amigaos")]
unsafe impl Send for Picture {}
#[cfg(target_os = "amigaos")]
unsafe impl Sync for Picture {}

/// Every model in every colour, as the 3D library's side wants to know them beforehand.
pub fn every_model(city: &City) -> Vec<Mover> {
    let materials = city.looks[0].rgb.len() as u8;
    (0..KINDS)
        .flat_map(|kind| (0..materials).map(move |material| Mover { x: 0, z: 0, y: 0, yaw: 0, kind, material, size: [0; 3] }))
        .collect()
}

impl Picture {
    /// The window with the keys and the mouse.
    #[cfg(target_os = "amigaos")]
    pub fn stage(&self) -> Option<&oc_minigl::stage::Stage> {
        if let Canvas::Card(c) = &self.canvas { c.gl.stage() } else { self.stage.as_ref() }
    }

    pub fn size(&self) -> [i32; 2] {
        self.settings.size.into()
    }

    pub fn frames(&self) -> usize {
        self.tale.frames()
    }
    /// Of the last pictures: how long the work of one takes on average, and of the longest, in milliseconds.
    pub fn work(&self, pictures: usize) -> [f32; 2] {
        self.tale.work(pictures)
    }
    /// Of the last pictures: the rules' and the drawing's milliseconds.
    pub fn lately(&self, pictures: usize) -> String {
        self.tale.lately(pictures)
    }

    #[cfg_attr(not(target_os = "amigaos"), allow(unused_mut))]
    pub fn new(mut settings: Settings) -> Result<Picture, String> {
        let before = held().0;
        let data = std::fs::read(&settings.city).map_err(|e| format!("{}: {e}", settings.city.display()))?;
        let mut city = City::read(&data).map_err(|e| format!("{}: {e:?}", settings.city.display()))?;
        drop(data);
        #[cfg(target_os = "amigaos")]
        let card = if settings.soft || settings.deep {
            None
        } else {
            match crate::card::Card::open(settings.size.into(), &mut city) {
                Ok(card) => Some(Canvas::Card(Box::new(card))),
                Err(e) => {
                    oc_minigl::stage::step(&format!("no 3D library: {e}"));
                    settings.size = (320, 240);
                    None
                }
            }
        };
        #[cfg(not(target_os = "amigaos"))]
        let card = None;
        let (w, h) = settings.size;
        let (carded, deep) = (card.is_some(), settings.deep);
        let canvas = if let Some(card) = card {
            card
        } else if deep {
            Canvas::Deep(Soft::new_16(w, h), [0, 1].map(|i| Paint::new(&city.looks[i], Format::Rgb565)))
        } else {
            Canvas::Indexed(Soft::new(w, h))
        };
        let own = held().0 - before;
        let mut scenes = Vec::new();
        if !carded && settings.out.is_some() {
            city.movers = every_model(&city);
            scenes.extend([false, true].map(|night| Scene::new(&city, night, &mut GlCount::default())));
        }
        city.movers.clear();
        city.movers.reserve(1024);
        let tale = Tale::new(&settings, own, scenes.first(), carded);
        #[cfg(target_os = "amigaos")]
        let stage =
            if carded { None } else { oc_minigl::stage::Stage::screen(w, h, 16, true).inspect_err(|e| oc_minigl::stage::step(e)).ok() };
        if let Some(out) = &settings.out {
            std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        Ok(Picture {
            settings,
            city,
            front: Front::default(),
            overlay: Overlay::new(w, h, letter),
            canvas,
            #[cfg(target_os = "amigaos")]
            stage,
            sines: Sines::default(),
            reciprocals: Reciprocals::default(),
            course: Course::default(),
            eye: None,
            under: None,
            sunk: None,
            kept: false,
            scenes,
            next: 0.0,
            due: None,
            begun: false,
            quick: false,
            stepped: None,
            took: STEPS[0],
            born: Instant::now(),
            told: None,
            warm: 0,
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
    (mut people, mut cars): (People, Cars),
    lively: Res<Lively>,
    signals: Option<Res<oc_traffic::wants::Signals>>,
    (chosen, mut strategy): (Res<Chosen>, ResMut<TimeUpdateStrategy>),
) {
    let p = &mut *picture;
    let ready = game.is_some_and(|g| g.ready);
    if !ready || p.warm < WARM {
        p.warm += ready as u32;
        p.loading();
        #[cfg(feature = "spans")]
        if ready {
            p.slow.warm(p.warm);
        }
        return;
    }
    if p.told.take().is_some() {
        p.overlay.wipe(p.overlay.whole());
    }
    let (counted, rules) = p.open();
    let begin = Instant::now();
    gather(&mut p.city.movers, &mut p.course, &clock, &mut people, &mut cars);
    lively::gather(&mut p.city.movers, &lively, signals.as_deref(), view.eye);
    let (f, night) = (view.forward, !(6.2..20.0).contains(&clock.hour));
    let eye = Eye { at: place(view.eye), yaw: turn(f.x.atan2(f.z)), pitch: turn((-f.y).clamp(-1.0, 1.0).asin()), night };
    p.course.see(&eye);
    p.under = still(flat(view.eye)).filter(|&level| view.eye.y < level).map(|_| WATER[night as usize]);
    p.eye = p.settings.between.then_some(eye);
    let times = [rules, begin.elapsed()];
    // The game's clock stands still in a menu.
    let seconds = if p.settings.typed { p.tale.frames() as f64 / p.settings.fps } else { clock.seconds };
    p.quick = !p.settings.free && chosen.limit != 0;
    p.picture(eye, counted, times, &mut notes, Some(seconds));
    if let Some(step) = p.pace() {
        *strategy = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(step));
    }
}

/// A picture in the middle of the rules' work: everything half a step further on its way than the last one showed it.
pub fn between(mut picture: ResMut<Picture>, mut notes: ResMut<HudNotes>) {
    let p = &mut *picture;
    let Some(mut eye) = p.eye.take() else { return };
    let (counted, rules) = p.open();
    let begin = Instant::now();
    p.course.go_on(&mut p.city.movers, &mut eye);
    let times = [rules, begin.elapsed()];
    p.picture(eye, counted, times, &mut notes, None);
}

impl Picture {
    /// The length of the next step of the rules: always the same, or as long as the last ones took.
    fn pace(&mut self) -> Option<f64> {
        if self.settings.free {
            return None;
        }
        // No shorter step than the shortest, or the city would run ahead of the clock on a fast machine.
        if let Some(early) = self.stepped.filter(|_| self.quick).and_then(|s| Duration::from_secs_f64(STEPS[1]).checked_sub(s.elapsed())) {
            std::thread::sleep(early);
        }
        let now = Instant::now();
        let last = self.stepped.replace(now);
        if !self.quick {
            self.took = STEPS[0];
            return Some(if self.settings.between { 2.0 } else { 1.0 } / self.settings.fps);
        }
        let took = last.map_or(self.took, |l| (now - l).as_secs_f64()).clamp(STEPS[1], STEPS[0]);
        self.took += (took - self.took) * 0.2;
        Some(self.took)
    }

    /// The picture while the city is loaded. After the first time only its bar is painted, now and then.
    pub fn loading(&mut self) {
        let first = self.told.is_none();
        if self.told.is_some_and(|t| t.elapsed().as_secs_f32() < 2.0) {
            return;
        }
        self.told = Some(Instant::now());
        let (w, h) = self.settings.size;
        let mut paper = Paper::noting(w as usize, h as usize);
        draw_loading(&mut paper, (self.born.elapsed().as_secs_f32() / LOADS).min(0.98));
        let mut notes = HudNotes::default();
        notes.orders = paper.orders.take().unwrap_or_default();
        if !first {
            notes.orders.drain(..notes.orders.len().saturating_sub(1));
        }
        paint(&mut notes, &mut self.overlay);
        match &mut self.canvas {
            Canvas::Indexed(soft) => {
                let look = &self.city.looks[1];
                let dark = |c: &[u8]| c[0] as u32 + c[1] as u32 + c[2] as u32;
                let black = (0..look.palette.len() / 3).min_by_key(|i| dark(&look.palette[i * 3..][..3])).unwrap_or(0);
                soft.pixels.fill(black as u8);
                self.overlay.onto(&mut soft.pixels, w as usize, look, true);
                #[cfg(target_os = "amigaos")]
                if let Some(stage) = &self.stage {
                    crate::card::show(stage, &soft.pixels, [w, h], &look.palette[..]);
                }
            }
            Canvas::Deep(soft, _) => {
                soft.pixels.fill(0);
                self.overlay.onto_16(&mut soft.pixels, w as usize, Format::Rgb565);
            }
            #[cfg(target_os = "amigaos")]
            Canvas::Card(card) => card.loading(&mut self.overlay),
        }
        if first
            && !cfg!(target_os = "amigaos")
            && let Err(e) = self.save(true, "loading")
        {
            eprintln!("oc-amiga-play: {e}");
        }
    }

    /// Rules: all since the last picture. With stepping, instructions take the place of time.
    fn open(&mut self) -> (Counted, Duration) {
        let (mut counted, rules) = (Counted::new(self.stepping), self.done.elapsed());
        #[cfg(feature = "spans")]
        self.slow.look(self.tale.frames(), rules);
        counted.close(Part::Rules);
        (counted, rules)
    }

    /// Draws what is gathered. `seconds` is the game's time, none for a picture between two steps.
    fn picture(&mut self, eye: Eye, mut counted: Counted, [rules, gathered]: [Duration; 2], notes: &mut HudNotes, seconds: Option<f64>) {
        let (p, night) = (self, eye.night);
        counted.close(Part::Gather);
        let begin = Instant::now();
        let keep = p.settings.out.is_some() && seconds.map_or(p.kept, |s| s >= p.next);

        let (w, h) = p.settings.size;
        let mut sight = Sight::new(eye, w, h, &p.sines, &p.reciprocals);
        if p.settings.low {
            sight.detail = Detail::LOW;
        }
        if p.under.is_some() {
            (sight.under, sight.detail) = (p.under, Detail::UNDER);
        }
        let mut work = Work::default();
        p.front.look(&p.city, &sight, &mut work);
        let found = begin.elapsed();
        let clock_of = if p.stepping { crate::tell::instructions } else { ticks };
        #[cfg_attr(not(target_os = "amigaos"), allow(unused_mut))]
        let (mut work, spent) = match &mut p.canvas {
            Canvas::Indexed(soft) => {
                (soft.work, soft.clock) = (work, Some(clock_of));
                soft.draw(&p.city, &sight, &p.front, &p.reciprocals, &p.sines);
                (soft.work, soft.spent)
            }
            Canvas::Deep(soft, paints) => {
                (soft.work, soft.clock) = (work, Some(clock_of));
                let paint = match p.under {
                    Some(colour) => {
                        let kept = p.sunk.take().filter(|s| s.0 == night);
                        &p.sunk
                            .insert(
                                kept.unwrap_or_else(|| (night, Paint::new(&p.city.looks[night as usize].under(colour), Format::Rgb565))),
                            )
                            .1
                    }
                    None => &paints[night as usize],
                };
                soft.draw_16(paint, &p.city, &sight, &p.front, &p.reciprocals, &p.sines);
                (soft.work, soft.spent)
            }
            // Drawn below, with the texts.
            #[cfg(target_os = "amigaos")]
            Canvas::Card(_) => (work, [1, 0]),
        };
        let drawn = begin.elapsed();
        counted.close_drawing(spent);
        let begin = Instant::now();
        paint(notes, &mut p.overlay);
        let painted = begin.elapsed();
        counted.close(Part::Paint);
        #[cfg_attr(not(target_os = "amigaos"), allow(unused_mut))]
        let (mut tiles, mut card_times) = ([0; 2], [0.0; 3]);
        match &mut p.canvas {
            Canvas::Indexed(soft) => {
                let look = &p.city.looks[night as usize];
                p.overlay.onto(&mut soft.pixels, w as usize, look, night);
                #[cfg(target_os = "amigaos")]
                if let Some(stage) = &p.stage {
                    crate::card::show(stage, &soft.pixels, [w, h], &look.palette[..]);
                }
            }
            Canvas::Deep(soft, _) => p.overlay.onto_16(&mut soft.pixels, w as usize, Format::Rgb565),
            #[cfg(target_os = "amigaos")]
            Canvas::Card(card) => {
                card.gl.keep = keep;
                card.draw(&mut p.city, &sight, &p.front, &p.sines, &mut p.overlay);
                work.triangles = card.gl.sent[1];
                tiles[1] = card.gl.fresh;
                card_times = card.gl.spent.map(|d| d.as_secs_f32() * 1000.0);
                p.tale.library(card.gl.sent);
            }
        }
        let laid = begin.elapsed() - painted;
        counted.close(Part::Lay);
        // The ticks only say how the drawing divides; its length comes from the same clock as the rest.
        let fill = (drawn - found).mul_f64(spent[1] as f64 / (spent[0] as f64 + spent[1] as f64).max(1.0));

        if p.stepping {
            bevy::steps::end();
            p.tale.counted(counted);
            p.stepping = false;
        } else if p.begun {
            let times = [rules, gathered, drawn - fill, fill, painted, laid].map(|d| d.as_secs_f32() * 1000.0);
            p.overlay.tiles(|_, _, _, dots| tiles = [tiles[0] + 1, tiles[1] + matches!(dots, Dots::New(_)) as u32]);
            p.tale.frame(Frame { times, work, movers: p.city.movers.len() as u32, tiles, covered: p.overlay.covered(), card_times });
        }
        p.begun = true;
        p.kept = keep && seconds.is_some();
        if keep {
            let name = if seconds.is_some() {
                p.next += p.settings.every;
                format!("{:02}", (p.next - p.settings.every).round())
            } else {
                format!("{:02}-between", (p.next - p.settings.every).round())
            };
            if let Some(scene) = p.scenes.get_mut(night as usize) {
                let mut gl = GlCount::default();
                scene.draw(&p.city, &sight, &p.front, &p.sines, None, &mut gl);
                p.tale.library(gl.sent());
            }
            if let Err(e) = p.save(night, &name) {
                eprintln!("oc-amiga-play: {e}");
            }
        }
        // No faster than the game goes, and one slow picture is caught up.
        if p.settings.free || p.quick {
            p.due = None;
        } else {
            let now = Instant::now();
            let late = p.due.map_or(0.0, |d| now.saturating_duration_since(d).as_secs_f64() - BEHIND).max(0.0);
            let due = p.due.unwrap_or(now) + Duration::from_secs_f64(late);
            std::thread::sleep(due.saturating_duration_since(now));
            p.due = Some(due + Duration::from_secs_f64(1.0 / p.settings.fps));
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

    fn save(&self, night: bool, name: &str) -> Result<(), String> {
        let Some(out) = &self.settings.out else { return Ok(()) };
        let path = out.join(format!("{name}.png"));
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
            #[cfg(target_os = "amigaos")]
            Canvas::Card(card) => {
                png.set_color(png::ColorType::Rgb);
                rgb = card.gl.kept.iter().flatten().copied().collect();
                &rgb
            }
        };
        png.write_header().and_then(|mut p| p.write_image_data(data)).map_err(|e| format!("{}: {e}", path.display()))
    }
}
