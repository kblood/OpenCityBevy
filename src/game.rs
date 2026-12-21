//! The game itself: loading, the rules that join walker, cars and camera, and the systems that show them.

use crate::{
    car::{self, Car, Model, Pedals, forward, left},
    citymesh::{self, Chunk},
    collide::{World as Solids, rects},
    export::City,
    hud::{self, Canvas, Shown},
    input::{self, Controls},
    look::*,
    player::{HEIGHT, Part, RADIUS, Walker, Wish},
    window_check::FreeMouse,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::RenderTarget,
    camera::primitives::Aabb,
    camera::visibility::{NoAutoAabb, NoFrustumCulling},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::ImageSampler,
    mesh::MeshTag,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowFocused, WindowMode},
};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
};

/// The cars, in the order of their skins in the texture array.
pub const CARS: [&str; 6] = ["mote_hatch", "vireo_coupe", "halden_suv", "linden_saloon", "skarv_gt", "tolvan_box"];
const PAINTS: [u32; 10] = [0xc8402f, 0x3d6fb0, 0xe0ddd0, 0x3a3f46, 0xd9a02c, 0x4c7a58, 0x8fa3b0, 0x7a2f4a, 0x2f8f8a, 0xb8b2a4];
/// Heights the scene can be drawn at. The width follows the window.
pub const PICTURES: [u32; 3] = [180, 270, 360];
const BAKE_SIZE: usize = 4096;
const DETAIL_DISTANCE: f32 = 125.0;

// ---- loading ------------------------------------------------------------------------------------------------------------

/// Where the assets are: next to the program (a play folder), or in the source tree under `cargo run`.
pub fn find_assets() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("assets")));
    let tree = std::env::var_os("CARGO_MANIFEST_DIR").map(|p| PathBuf::from(p).join("assets"));
    let here = std::env::current_dir().ok().map(|p| p.join("assets"));
    [exe, tree, here]
        .into_iter()
        .flatten()
        .find(|p| p.join("shaders/retro.wesl").exists())
        .ok_or("cannot find the assets folder next to the program".into())
}

/// The city export's folder: `city` in a play folder, `imported/city-export` in the source tree.
fn city_folder(assets: &Path) -> Result<PathBuf, String> {
    ["city", "imported/city-export"]
        .iter()
        .map(|p| assets.join(p))
        .find(|p| p.join("layout.json").exists())
        .ok_or("the city is missing: run `node tools/fetch-assets.mjs` first".into())
}

enum Loaded {
    City { solids: Box<Solids>, places: Places },
    Baked(Vec<u8>),
    Chunks(Vec<Chunk>),
    Failed(String),
}

/// The few things the game needs from the export after the meshes are built.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub spawn: Vec3,
    pub spawn_yaw: f32,
    pub parking: Vec<(Vec2, Vec2)>,
    pub tiles: usize,
}

#[derive(Resource)]
pub struct Loader {
    from: Mutex<mpsc::Receiver<Loaded>>,
    waiting: Vec<Chunk>,
    parts: usize,
    baked: bool,
    pub done: bool,
    started: std::time::Instant,
    /// Real seconds until the city was ready; the game clock is not real in a smoke run.
    pub seconds: f32,
    pub triangles: usize,
    pub chunks: usize,
    pub error: Option<String>,
}

fn load_in_background(folder: PathBuf) -> Loader {
    let (send, from) = mpsc::channel();
    std::thread::spawn(move || {
        let city = match City::read(&folder) {
            Ok(city) => city,
            Err(e) => {
                let _ = send.send(Loaded::Failed(e));
                return;
            }
        };
        let places = Places {
            spawn: city.spawn.into(),
            spawn_yaw: city.spawn_yaw,
            parking: city.parking.iter().filter(|p| p.length > 9.0).map(|p| (p.from.into(), p.to.into())).collect(),
            tiles: city.tiles.len(),
        };
        std::thread::scope(|s| {
            let (city, send) = (&city, &send);
            s.spawn(move || send.send(Loaded::City { solids: Box::new(Solids::from_city(city)), places }));
            s.spawn(move || send.send(Loaded::Baked(citymesh::bake(city, BAKE_SIZE))));
            for part in city.tiles.chunks(city.tiles.len().div_ceil(6).max(1)) {
                s.spawn(move || {
                    for tile in part {
                        let _ = send.send(Loaded::Chunks(citymesh::tile_chunks(tile)));
                    }
                });
            }
        });
    });
    Loader {
        from: Mutex::new(from),
        waiting: Vec::new(),
        parts: 0,
        baked: false,
        done: false,
        started: std::time::Instant::now(),
        seconds: 0.0,
        triangles: 0,
        chunks: 0,
        error: None,
    }
}

// ---- state --------------------------------------------------------------------------------------------------------------

pub struct Vehicle {
    pub car: Car,
    pub model: usize,
    pub paint: u32,
}

#[derive(Clone, Debug)]
pub struct Eye {
    pub yaw: f32,
    pub pitch: f32,
    boom: f32,
    side: f32,
    idle: f32,
    pub place: Vec3,
    pub fov: f32,
}

#[derive(Resource)]
pub struct Game {
    pub solids: Solids,
    pub places: Places,
    pub models: Vec<Model>,
    pub walker: Walker,
    pub vehicles: Vec<Vehicle>,
    pub driving: Option<usize>,
    pub eye: Eye,
    pub ready: bool,
    pub paused: bool,
    pub menu: usize,
    pub quit: bool,
    pub hour: usize,
    pub hour_now: f32,
    pub snap: usize,
    pub dither: bool,
    pub picture: usize,
    pub hud_hidden: bool,
    pub hits: usize,
    notice: String,
    notice_left: f32,
    clock: f32,
    played: f32,
}

impl Game {
    fn new(models: Vec<Model>) -> Game {
        Game {
            solids: Solids::default(),
            places: Places::default(),
            models,
            walker: Walker::new(Vec3::ZERO, 0.0),
            vehicles: Vec::new(),
            driving: None,
            eye: Eye { yaw: 0.0, pitch: 0.17, boom: 4.6, side: 0.0, idle: 9.0, place: Vec3::Y, fov: 59f32.to_radians() },
            ready: false,
            paused: false,
            menu: 0,
            quit: false,
            hour: 0,
            hour_now: 0.0,
            snap: 1,
            dither: true,
            picture: 0,
            hud_hidden: false,
            hits: 0,
            notice: String::new(),
            notice_left: 0.0,
            clock: 0.0,
            played: 0.0,
        }
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.notice = text.into();
        self.notice_left = 2.4;
    }

    /// Puts the player somewhere on foot, on the ground there.
    pub fn place(&mut self, at: Vec2, yaw: f32) {
        self.driving = None;
        let (p, _) = self.solids.slide(at, RADIUS, 0.5, HEIGHT);
        let y = self.solids.ground(p, 1.0, 0.1);
        self.walker = Walker::new(Vec3::new(p.x, y, p.y), yaw);
        (self.eye.yaw, self.eye.pitch) = (yaw, 0.17);
    }

    /// Where the action is: the driven car, or the walker.
    pub fn focus(&self) -> Vec3 {
        self.driving.map_or(self.walker.position, |i| self.vehicles[i].car.position)
    }

    fn free_for(&self, model: usize, at: Vec2, yaw: f32) -> bool {
        let car = Car::new(Vec3::new(at.x, 0.0, at.y), yaw);
        let m = &self.models[model];
        let (centre, _, f, half) = car.plan(m);
        self.solids.rect_contact(centre, f, half + 0.05, 0.2, 2.5).is_none()
            && self.vehicles.iter().all(|v| rects(v.car.plan(&self.models[v.model]), (centre, left(yaw), f, half + 0.4)).is_none())
    }

    /// Parks cars at the kerbs: one of each model round the spawn, and a thin spread over the rest of the city.
    fn park_cars(&mut self) {
        let spawn = Vec2::new(self.places.spawn.x, self.places.spawn.z);
        let mut runs: Vec<(f32, f32, Vec2, Vec2)> = self
            .places
            .parking
            .iter()
            .map(|&(a, b)| {
                let along = (b - a).normalize();
                let s = (spawn - a).dot(along).clamp(0.0, a.distance(b));
                ((a + along * s).distance(spawn), s, a, b)
            })
            .collect();
        runs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let put = |game: &mut Game, model: usize, a: Vec2, b: Vec2, s: f32| {
            let along = (b - a).normalize();
            let room = game.models[model].size[2] / 2.0 + 0.6;
            if s < room || s > a.distance(b) - room {
                return false;
            }
            let (at, yaw) = (a + along * s, along.x.atan2(along.y));
            if !game.free_for(model, at, yaw) {
                return false;
            }
            let y = game.solids.ground(at, 0.5, 0.0);
            let paint = PAINTS[(game.vehicles.len() * 3 + model) % PAINTS.len()];
            game.vehicles.push(Vehicle { car: Car::new(Vec3::new(at.x, y, at.y), yaw), model, paint });
            true
        };
        for (model, (run, ahead)) in [(0, 6.5), (0, -14.0), (0, 14.5), (1, 4.0), (0, 23.0), (1, -11.0)].into_iter().enumerate() {
            if let Some(&(_, s, a, b)) = runs.get(run) {
                put(self, model, a, b, s + ahead);
            }
        }
        for (i, &(_, _, a, b)) in runs.iter().enumerate().skip(2) {
            let near = i < 12;
            for slot in 0..(a.distance(b) / 8.0) as i32 {
                let r = chance(i as i32, slot, 77);
                if self.vehicles.len() < 60 && r < if near { 0.22 } else { 0.05 } {
                    let model = (chance(i as i32, slot, 78) * 5.99) as usize;
                    put(self, model, a, b, slot as f32 * 8.0 + 4.0);
                }
            }
        }
    }

    /// The car the player could get into, if any.
    pub fn car_in_reach(&self) -> Option<usize> {
        let p = Vec2::new(self.walker.position.x, self.walker.position.z);
        let gap = |v: &Vehicle| {
            let (c, side, f, half) = v.car.plan(&self.models[v.model]);
            let d = p - c;
            (Vec2::new(d.dot(side), d.dot(f)).abs() - half).max(Vec2::ZERO).length()
        };
        self.vehicles
            .iter()
            .enumerate()
            .filter(|(_, v)| (v.car.position.y - self.walker.position.y).abs() < 1.2)
            .map(|(i, v)| (i, gap(v)))
            .filter(|(_, d)| *d < 1.5)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    fn get_in_or_out(&mut self) {
        let Some(i) = self.driving else {
            if let Some(i) = self.car_in_reach() {
                self.driving = Some(i);
                self.eye.idle = 9.0;
                self.eye.pitch = 0.2;
                self.say(self.models[self.vehicles[i].model].name.to_uppercase());
            }
            return;
        };
        let v = &self.vehicles[i];
        if v.car.velocity.length() > 5.0 {
            self.say("TOO FAST TO GET OUT");
            return;
        }
        let half = self.models[v.model].half();
        let (f, l) = (forward(v.car.yaw), left(v.car.yaw));
        let at = Vec2::new(v.car.position.x, v.car.position.z);
        let side = half.x + RADIUS + 0.22;
        // The driver's door first, then the other side, then round the ends.
        let spots = [l * side + f * 0.3, -l * side + f * 0.3, -f * (half.y + 0.7), f * (half.y + 0.7)];
        for spot in spots {
            let p = at + spot;
            let y = self.solids.ground(p, v.car.position.y + 0.6, 0.1);
            let blocked = self.solids.slide(p, RADIUS, y + 0.36, y + HEIGHT).1.is_some();
            // Nor through a thin wall between the seat and the spot.
            let from = Vec3::new(at.x, y + 1.0, at.y);
            let way = Vec3::new(spot.x, 0.0, spot.y);
            let through = self.solids.sweep(from, way.normalize(), way.length(), 0.1) < way.length() - 0.05;
            if !blocked && !through && (y - v.car.position.y).abs() < 0.8 {
                let yaw = v.car.yaw;
                self.walker = Walker::new(Vec3::new(p.x, y, p.y), yaw);
                self.driving = None;
                self.eye.pitch = 0.17;
                return;
            }
        }
        self.say("NO ROOM TO GET OUT");
    }

    fn unstuck(&mut self) {
        // The nearest kerbside parking place is always street.
        let p = self.focus();
        let p = Vec2::new(p.x, p.z);
        let near = |&(a, b): &(Vec2, Vec2)| {
            let along = (b - a).normalize();
            (a + along * (p - a).dot(along).clamp(3.0, (a.distance(b) - 3.0).max(3.0)), along)
        };
        let best = self.places.parking.iter().map(near).min_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p)));
        let Some((at, along)) = best else { return };
        // Out in the lane, beside the parked cars.
        let yaw = along.x.atan2(along.y);
        let at = at + left(yaw) * 3.0;
        match self.driving {
            Some(i) => {
                self.vehicles[i].car = Car::new(Vec3::new(at.x, 0.0, at.y), yaw);
                self.eye.yaw = yaw;
            }
            None => self.place(at, yaw),
        }
        self.say("BACK ON THE STREET");
    }

    fn step(&mut self, c: &Controls, dt: f32) {
        self.played += dt;
        if c.enter {
            self.get_in_or_out();
        }
        if c.unstuck {
            self.unstuck();
        }

        // The view turns first, so the walker follows it in the same frame.
        self.eye.yaw -= c.look.x;
        let range = if self.driving.is_some() { (-0.05, 0.9) } else { (-0.45, 0.95) };
        self.eye.pitch = (self.eye.pitch - c.look.y).clamp(range.0, range.1);
        self.eye.idle = if c.look.length_squared() > 1e-8 { 0.0 } else { self.eye.idle + dt };

        let steps = (dt / car::STEP).ceil().clamp(1.0, 16.0) as usize;
        let h = dt / steps as f32;
        let focus = self.focus();
        for i in 0..self.vehicles.len() {
            self.vehicles[i].car.impact = 0.0;
        }
        for k in 0..steps {
            for i in 0..self.vehicles.len() {
                let driven = self.driving == Some(i);
                let v = &mut self.vehicles[i];
                if !driven && (v.car.resting() || v.car.position.distance_squared(focus) > 150.0 * 150.0) {
                    continue;
                }
                let model = &self.models[v.model];
                let pedals = if driven {
                    Pedals { drive: c.step.y, steer: c.step.x, handbrake: c.handbrake }
                } else {
                    Pedals { handbrake: true, ..default() }
                };
                v.car.drive(model, pedals, h);
                v.car.collide(model, &self.solids);
                v.car.settle(model, &self.solids, h);
            }
            // Cars against cars: only pairs with a moving one.
            for i in 0..self.vehicles.len() {
                for j in i + 1..self.vehicles.len() {
                    let (head, tail) = self.vehicles.split_at_mut(j);
                    let (a, b) = (&mut head[i], &mut tail[0]);
                    if a.car.resting() && b.car.resting() || a.car.position.distance_squared(b.car.position) > 81.0 {
                        continue;
                    }
                    Car::collide_cars((&mut a.car, &self.models[a.model]), (&mut b.car, &self.models[b.model]));
                }
            }
            if self.driving.is_none() {
                let wish = Wish { step: c.step, run: c.run, jump: c.jump && k == 0, heading: self.eye.yaw };
                self.walker.update(wish, &self.solids, h);
                self.keep_off_cars();
            }
        }
        if let Some(i) = self.driving {
            let v = &self.vehicles[i];
            if v.car.impact > 2.0 {
                self.hits += 1;
            }
            self.walker.position = v.car.position;
            self.walker.yaw = v.car.yaw;
            self.walker.velocity = Vec2::ZERO;
        }
        self.look(dt);
    }

    fn keep_off_cars(&mut self) {
        for v in &self.vehicles {
            let model = &self.models[v.model];
            if self.walker.position.y > v.car.position.y + model.size[1] * 0.9 {
                continue;
            }
            let (c, side, f, half) = v.car.plan(model);
            let d = Vec2::new(self.walker.position.x, self.walker.position.z) - c;
            let local = Vec2::new(d.dot(side), d.dot(f));
            let gap = local - local.clamp(-half, half);
            let distance = gap.length();
            if distance >= RADIUS {
                continue;
            }
            let push = if distance > 1e-4 {
                gap * ((RADIUS - distance) / distance)
            } else {
                Vec2::new((half.x + RADIUS - local.x.abs()) * local.x.signum(), 0.0)
            };
            let world = side * push.x + f * push.y;
            self.walker.position.x += world.x;
            self.walker.position.z += world.y;
            let n = world.normalize_or_zero();
            self.walker.velocity -= n * self.walker.velocity.dot(n).min(0.0);
        }
    }

    /// Places the camera behind the walker's shoulder or behind the car, never on the far side of a wall.
    fn look(&mut self, dt: f32) {
        use std::f32::consts::{PI, TAU};
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        let (anchor, side, back, fov);
        if let Some(i) = self.driving {
            let v = &self.vehicles[i];
            let m = &self.models[v.model];
            let speed = v.car.speed();
            if self.eye.idle > 1.1 {
                // Swing back behind the car, or in front of it when it reverses for longer.
                let to = v.car.yaw;
                let d = (to - self.eye.yaw + PI).rem_euclid(TAU) - PI;
                self.eye.yaw += d * ease(3.4 + speed.abs() * 0.12);
                self.eye.pitch += (0.19 - self.eye.pitch) * ease(2.0);
            }
            anchor = v.car.position + Vec3::Y * (m.size[1] * 0.72 + 0.55);
            side = 0.0;
            back = m.size[2] * 0.62 + 3.1 + speed.abs() * 0.035;
            fov = 60.0 + speed.abs().min(40.0) * 0.28;
        } else {
            anchor = self.walker.position + Vec3::Y * 1.52;
            side = 0.5;
            back = 3.7;
            fov = 59.0 + self.walker.stride * 3.0;
        }
        let (sy, cy) = self.eye.yaw.sin_cos();
        let (sp, cp) = self.eye.pitch.sin_cos();
        let right = Vec3::new(-cy, 0.0, sy);
        let ahead = Vec3::new(sy * cp, -sp, cy * cp);
        let room = self.solids.sweep(anchor, right, side + 0.01, 0.24);
        self.eye.side += (room.min(side) - self.eye.side) * if room < self.eye.side { 1.0 } else { ease(8.0) };
        let pivot = anchor + right * self.eye.side;
        let clear = self.solids.sweep(pivot, -ahead, back, 0.26);
        // Pull in at once, ease back out.
        self.eye.boom = if clear < self.eye.boom { clear } else { self.eye.boom + (clear - self.eye.boom) * ease(7.0) };
        self.eye.place = pivot - ahead * self.eye.boom;
        self.eye.fov += (f32::to_radians(fov) - self.eye.fov) * ease(5.0);
    }

    pub fn eye_transform(&self) -> Transform {
        let turn = Quat::from_euler(EulerRot::YXZ, self.eye.yaw + std::f32::consts::PI, -self.eye.pitch, 0.0);
        Transform::from_translation(self.eye.place).with_rotation(turn)
    }

    fn shown(&self, loader: &Loader, picture: UVec2, scale: u32) -> Shown {
        let loading = (!self.ready).then(|| (loader.parts as f32 / self.places.tiles.max(50) as f32 * 95.0) as u32);
        let prompt = match (self.driving, self.car_in_reach()) {
            (None, Some(i)) => format!("F: GET IN THE {}", self.models[self.vehicles[i].model].name.to_uppercase()),
            _ => String::new(),
        };
        Shown {
            loading,
            paused: self.paused.then_some(self.menu),
            hidden: self.hud_hidden,
            speed: self.driving.map(|i| {
                let car = &self.vehicles[i].car;
                let gear = if car.gear == 0 { 'R' } else { char::from(b'0' + car.gear as u8) };
                ((car.speed().abs() * 3.6).round() as u32, gear)
            }),
            prompt,
            notice: if self.notice_left > 0.0 { self.notice.clone() } else { String::new() },
            hour: HOURS[self.hour],
            picture: format!("{} X {}  X{scale}", picture.x, picture.y),
            controls: true,
            driving: self.driving.is_some(),
        }
    }
}

// ---- what is on the screen ----------------------------------------------------------------------------------------------

/// Where the finished picture goes: the window, or an image in the smoke run.
#[derive(Resource, Clone)]
pub struct Output {
    pub size: UVec2,
    pub image: Option<Handle<Image>>,
}

#[derive(Resource)]
pub struct Stage {
    pub retro: Handle<Retro>,
    scene: Handle<Image>,
    hud: Handle<Image>,
    canvas: Canvas,
    shown: Option<Shown>,
    built: (UVec2, usize),
    pub picture: UVec2,
    pub scale: u32,
}

#[derive(Component)]
pub struct SceneCamera;
#[derive(Component)]
struct ScenePlate;
#[derive(Component)]
struct HudPlate;
#[derive(Component)]
struct Dome;
#[derive(Component)]
pub struct Patch {
    centre: Vec2,
    detail: bool,
}
#[derive(Component)]
struct Limb(Part);
#[derive(Component)]
struct Body(usize);
#[derive(Component)]
struct Wheel(usize, usize);
#[derive(Component)]
struct Blob(Option<usize>);

fn blank(size: UVec2, format: TextureFormat) -> Image {
    let mut image = Image::new_target_texture(size.x, size.y, format, None);
    image.sampler = ImageSampler::nearest();
    image
}

fn hud_image(canvas: &Canvas) -> Image {
    let size = Extent3d { width: canvas.width as u32, height: canvas.height as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(
        size,
        TextureDimension::D2,
        canvas.dots.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    image
}

fn part_mesh(part: Part) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let p = |hex: u32| Paint::new(hex, Layer::Plain);
    let (jacket, stripe, shirt, skin, hair, jeans, shoe, sole) =
        (p(0xd98a2b), p(0xe9e2cf), p(0x2f4b57), p(0xc98f6b), p(0x3a2a22), p(0x35496b), p(0x2a2b30), p(0xd8d4c8));
    let v = Vec3::new;
    let s = Vec2::new;
    match part {
        Part::Hips => {
            b.taper(v(0.0, -0.1, 0.0), s(0.29, 0.2), s(0.31, 0.21), 0.14, 0.0, jeans);
            b.taper(v(0.0, 0.03, 0.0), s(0.32, 0.22), s(0.32, 0.22), 0.05, 0.0, shoe);
        }
        Part::Chest => {
            b.taper(v(0.0, -0.05, 0.0), s(0.34, 0.24), s(0.40, 0.26), 0.3, 0.0, jacket);
            b.taper(v(0.0, 0.25, 0.0), s(0.40, 0.26), s(0.30, 0.19), 0.17, 0.0, jacket);
            b.taper(v(0.0, 0.14, 0.0), s(0.392, 0.262), s(0.402, 0.266), 0.05, 0.0, stripe);
            b.taper(v(0.0, 0.02, 0.118), s(0.09, 0.03), s(0.13, 0.03), 0.34, -0.02, shirt);
            b.taper(v(0.0, 0.41, 0.0), s(0.12, 0.12), s(0.11, 0.11), 0.07, 0.0, skin);
        }
        Part::Head => {
            b.taper(v(0.0, 0.0, 0.015), s(0.13, 0.15), s(0.18, 0.2), 0.12, 0.0, skin);
            b.taper(v(0.0, 0.12, 0.015), s(0.18, 0.2), s(0.17, 0.17), 0.1, -0.005, skin);
            b.taper(v(0.0, 0.17, -0.012), s(0.2, 0.225), s(0.14, 0.15), 0.1, -0.01, hair);
            b.taper(v(0.0, 0.04, -0.075), s(0.17, 0.07), s(0.2, 0.09), 0.15, 0.0, hair);
            b.taper(v(0.0, 0.085, 0.115), s(0.035, 0.03), s(0.025, 0.02), 0.05, -0.005, skin);
            for x in [-0.043, 0.043] {
                b.block(v(x, 0.137, 0.114), v(0.032, 0.022, 0.012), p(0x17181c));
            }
        }
        Part::ArmL | Part::ArmR => b.taper(v(0.0, -0.3, 0.0), s(0.095, 0.105), s(0.125, 0.135), 0.33, 0.0, jacket),
        Part::ForearmL | Part::ForearmR => {
            b.taper(v(0.0, -0.21, 0.0), s(0.08, 0.085), s(0.095, 0.105), 0.23, 0.0, jacket);
            b.taper(v(0.0, -0.225, 0.0), s(0.086, 0.092), s(0.086, 0.092), 0.03, 0.0, stripe);
            b.taper(v(0.0, -0.32, 0.008), s(0.06, 0.075), s(0.07, 0.08), 0.1, 0.0, skin);
        }
        Part::ThighL | Part::ThighR => b.taper(v(0.0, -0.45, 0.0), s(0.125, 0.135), s(0.155, 0.18), 0.48, 0.0, jeans),
        Part::ShinL | Part::ShinR => {
            b.taper(v(0.0, -0.4, 0.0), s(0.1, 0.11), s(0.12, 0.13), 0.42, 0.0, jeans);
            b.taper(v(0.0, -0.455, 0.045), s(0.1, 0.26), s(0.095, 0.16), 0.075, -0.04, shoe);
            b.taper(v(0.0, -0.47, 0.045), s(0.105, 0.27), s(0.105, 0.27), 0.02, 0.0, sole);
        }
    }
    b.finish()
}

fn car_mesh(model: &Model, skin: usize) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let paint = Paint { colour: [255; 3], code: CAR, layer: Layer::Cars as u8 + skin as u8 };
    for t in model.vertices.chunks_exact(3) {
        let at = |i: usize| Vec3::new(t[i][0], t[i][1], t[i][2]);
        let uv = |i: usize| Vec2::new(t[i][6], t[i][7]);
        b.triangle([at(0), at(1), at(2)], [uv(0), uv(1), uv(2)], paint);
    }
    b.finish()
}

fn wheel_mesh(radius: f32, outward: f32) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let half = 0.105;
    let tyre = Paint::new(0x232428, Layer::Plain);
    let (rim, dark) = (Paint::new(0xb4b8bc, Layer::Plain), Paint::new(0x4a4d52, Layer::Plain));
    let sides = 10;
    let at = |r: f32, i: usize, x: f32| {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        Vec3::new(x, a.cos() * r, a.sin() * r)
    };
    let uv = [Vec2::ZERO; 4];
    for i in 0..sides {
        let j = i + 1;
        b.quad([at(radius, i, -half), at(radius, j, -half), at(radius, j, half), at(radius, i, half)], uv, tyre);
        for x in [-half, half] {
            let paint = if x * outward < 0.0 {
                tyre
            } else if i % 2 == 0 {
                rim
            } else {
                dark
            };
            let hub = x * 0.82;
            let (o0, o1, i0, i1) = (at(radius, i, x), at(radius, j, x), at(radius * 0.66, i, hub), at(radius * 0.66, j, hub));
            let c = Vec3::new(hub, 0.0, 0.0);
            if x > 0.0 {
                b.quad([o0, o1, i1, i0], uv, tyre);
                b.triangle([c, i0, i1], [Vec2::ZERO; 3], paint);
            } else {
                b.quad([o1, o0, i0, i1], uv, tyre);
                b.triangle([c, i1, i0], [Vec2::ZERO; 3], paint);
            }
        }
    }
    b.finish()
}

fn blob_mesh() -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let paint = Paint::new(0, Layer::Plain).code(BLOB);
    let c = [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)];
    b.quad(c.map(|(x, z)| Vec3::new(x, 0.0, z)), c.map(|(x, z)| Vec2::new(x + 0.5, z + 0.5)), paint);
    b.finish()
}

#[derive(Resource)]
struct AssetsAt(PathBuf);

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    at: Res<AssetsAt>,
    output: Res<Output>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Retro>>,
    mut exit: MessageWriter<AppExit>,
) {
    let read = || -> Result<_, String> {
        let models = CARS.iter().map(|id| Model::read(&at.0.join(format!("cars/{id}.json")))).collect::<Result<Vec<_>, _>>()?;
        let skins = CARS.iter().map(|id| read_skin(&at.0.join(format!("cars/{id}.png")))).collect::<Result<Vec<_>, _>>()?;
        Ok((models, skins, city_folder(&at.0)?))
    };
    let (models, skin_data, folder) = match read() {
        Ok(all) => all,
        Err(e) => {
            error!("{e}");
            exit.write(AppExit::error());
            return;
        }
    };
    commands.insert_resource(load_in_background(folder));

    let retro = materials.add(Retro {
        look: hour(0.0),
        skins: images.add(skins(&skin_data)),
        baked: images.add(citymesh::bake_image(vec![0; 2 * 4 * 4], 4)),
    });
    let mut add = |(mesh, bounds): (Mesh, Aabb)| (Mesh3d(meshes.add(mesh)), MeshMaterial3d(retro.clone()), bounds, NoAutoAabb);

    // The sky's dome and the land and water beyond the city.
    commands.spawn((add(citymesh::dome()), NoFrustumCulling, Dome));
    commands.spawn((add(citymesh::surroundings()), NoFrustumCulling));

    // The player.
    let mut limbs: Vec<(Part, Entity)> = Vec::new();
    for part in Part::ALL {
        let tag = MeshTag::new(TAG_TINT | TAG_SEE_THROUGH | 0xffffff);
        let entity = commands.spawn((add(part_mesh(part)), NoFrustumCulling, tag, Limb(part), Visibility::Inherited)).id();
        if let Some(parent) = part.parent() {
            let parent = limbs.iter().find(|(p, _)| *p == parent).unwrap().1;
            commands.entity(parent).add_child(entity);
        }
        limbs.push((part, entity));
    }
    let blob = add(blob_mesh());
    commands.spawn((blob.clone(), NoFrustumCulling, Blob(None)));
    let bodies: Vec<_> = models.iter().enumerate().map(|(i, m)| add(car_mesh(m, i))).collect();
    let wheels: Vec<_> = models.iter().map(|m| [add(wheel_mesh(m.wheel_radius, -1.0)), add(wheel_mesh(m.wheel_radius, 1.0))]).collect();
    commands.insert_resource(CarMeshes { bodies, wheels, blob });

    // The picture is drawn small, then laid on the screen by a second camera with the HUD over it.
    let scene = images.add(blank(UVec2::new(320, 180), TextureFormat::Rgba8UnormSrgb));
    commands.spawn((
        Camera3d::default(),
        Camera { order: -1, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
        RenderTarget::Image(scene.clone().into()),
        Projection::Perspective(PerspectiveProjection { near: 0.08, far: 1500.0, ..default() }),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        SceneCamera,
    ));
    let canvas = Canvas::new(640, 360);
    let hud = images.add(hud_image(&canvas));
    let mut plate = commands.spawn((
        Camera2d,
        Camera { order: 1, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
    ));
    if let Some(image) = &output.image {
        plate.insert(RenderTarget::Image(image.clone().into()));
    }
    commands.spawn((Sprite::from_image(scene.clone()), Transform::from_xyz(0.0, 0.0, 0.0), ScenePlate));
    commands.spawn((Sprite::from_image(hud.clone()), Transform::from_xyz(0.0, 0.0, 5.0), HudPlate));
    commands.insert_resource(Stage {
        retro,
        scene,
        hud,
        canvas,
        shown: None,
        built: (UVec2::ZERO, 9),
        picture: UVec2::new(320, 180),
        scale: 4,
    });
    commands.insert_resource(Game::new(models));
}

type Drawn = (Mesh3d, MeshMaterial3d<Retro>, Aabb, NoAutoAabb);

#[derive(Resource)]
struct CarMeshes {
    bodies: Vec<Drawn>,
    wheels: Vec<[Drawn; 2]>,
    blob: Drawn,
}

/// Takes finished parts from the loading threads, a few a frame, and starts the game when all are in.
#[allow(clippy::too_many_arguments)]
fn load(
    mut commands: Commands,
    mut loader: ResMut<Loader>,
    mut game: ResMut<Game>,
    stage: Res<Stage>,
    cars: Res<CarMeshes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Retro>>,
    mut exit: MessageWriter<AppExit>,
) {
    if loader.done {
        return;
    }
    let news: Vec<Loaded> = loader.from.lock().unwrap().try_iter().collect();
    for part in news {
        match part {
            Loaded::Failed(e) => {
                error!("{e}");
                loader.error = Some(e);
                exit.write(AppExit::error());
                return;
            }
            Loaded::City { solids, places } => (game.solids, game.places) = (*solids, places),
            Loaded::Baked(data) => {
                let image = images.add(citymesh::bake_image(data, BAKE_SIZE));
                if let Some(mut m) = materials.get_mut(&stage.retro) {
                    m.baked = image;
                }
                loader.baked = true;
            }
            Loaded::Chunks(chunks) => {
                loader.parts += 1;
                loader.waiting.extend(chunks);
            }
        }
    }
    let now = loader.waiting.len().min(40);
    let batch: Vec<Chunk> = loader.waiting.drain(..now).collect();
    for chunk in batch {
        loader.triangles += chunk.triangles;
        loader.chunks += 1;
        commands.spawn((
            Mesh3d(meshes.add(chunk.mesh)),
            MeshMaterial3d(stage.retro.clone()),
            chunk.bounds,
            NoAutoAabb,
            MeshTag::new(if chunk.detail { TAG_DETAIL } else { 0 }),
            Visibility::Hidden,
            Patch { centre: chunk.centre, detail: chunk.detail },
        ));
    }
    if !loader.baked || !loader.waiting.is_empty() || game.places.tiles == 0 || loader.parts < game.places.tiles {
        return;
    }
    loader.done = true;
    loader.seconds = loader.started.elapsed().as_secs_f32();
    let (spawn, yaw) = (game.places.spawn, game.places.spawn_yaw);
    game.place(Vec2::new(spawn.x, spawn.z), yaw + std::f32::consts::PI);
    game.park_cars();
    game.look(1.0);
    game.ready = true;
    for (i, v) in game.vehicles.iter().enumerate() {
        commands.spawn((cars.bodies[v.model].clone(), MeshTag::new(TAG_TINT | v.paint), Body(i)));
        commands.spawn((cars.blob.clone(), Blob(Some(i))));
        for (k, place) in game.models[v.model].wheels.iter().enumerate() {
            commands.spawn((cars.wheels[v.model][(place[0] > 0.0) as usize].clone(), MeshTag::new(TAG_TINT | 0xffffff), Wheel(i, k)));
        }
    }
    info!(
        "city ready after {:.1} s: {} chunks, {} triangles, {} solids, {} cars",
        loader.seconds,
        loader.chunks,
        loader.triangles,
        game.solids.len(),
        game.vehicles.len()
    );
}

/// Menus, switches and one step of play.
fn play(controls: Res<Controls>, time: Res<Time>, mut game: ResMut<Game>, mut exit: MessageWriter<AppExit>) {
    let c = *controls;
    let dt = time.delta_secs().min(0.1);
    game.notice_left -= dt;
    if !game.ready {
        return;
    }
    if c.pause {
        game.paused = !game.paused;
        game.menu = 0;
    } else if game.paused {
        if c.up || c.down {
            game.menu = 1 - game.menu;
        }
        if c.confirm {
            game.quit = game.menu == 1;
            game.paused = false;
        }
        if game.quit {
            exit.write(AppExit::Success);
        }
        return;
    }
    if c.pixels {
        game.picture = (game.picture + 1) % PICTURES.len();
        let text = format!("PIXELS: {} LINES", PICTURES[game.picture]);
        game.say(text);
    }
    if c.snap {
        game.snap = (game.snap + 1) % 3;
        let text = ["WOBBLE OFF", "WOBBLE SUBTLE", "WOBBLE STRONG"][game.snap];
        game.say(text);
    }
    if c.dither {
        game.dither = !game.dither;
        let text = if game.dither { "DITHER ON" } else { "DITHER OFF" };
        game.say(text);
    }
    if c.hour {
        game.hour = (game.hour + 1) % HOURS.len();
        let name = HOURS[game.hour];
        game.say(name);
    }
    if c.hud {
        game.hud_hidden = !game.hud_hidden;
    }
    if game.paused {
        return;
    }
    game.clock += dt;
    let towards = game.hour as f32 - game.hour_now;
    // Day follows night by jumping back; the rest is a short fade.
    game.hour_now = if towards < -1.5 { game.hour as f32 } else { game.hour_now + towards.clamp(-dt * 1.2, dt * 1.2) };
    game.step(&c, dt);
}

fn show_world(
    mut game: ResMut<Game>,
    stage: Res<Stage>,
    mut materials: ResMut<Assets<Retro>>,
    mut camera: Single<(&mut Transform, &mut Projection), With<SceneCamera>>,
    mut dome: Single<&mut Transform, (With<Dome>, Without<SceneCamera>)>,
    mut patches: Query<(&Patch, &mut Visibility)>,
) {
    let game = &mut *game;
    let eye = game.eye_transform();
    *camera.0 = eye;
    if let Projection::Perspective(p) = &mut *camera.1 {
        p.fov = game.eye.fov;
    }
    dome.translation = eye.translation;

    let mut look = hour(game.hour_now);
    look.ambient_up.w = game.clock;
    look.ambient_down.w = game.dither as u8 as f32;
    look.grid = Vec4::new(stage.picture.x as f32, stage.picture.y as f32, [0.0, 1.0, 0.4][game.snap], DETAIL_DISTANCE);
    if let Some(i) = game.driving.filter(|_| game.hour_now > 0.4) {
        let v = &game.vehicles[i];
        let turn = v.car.rotation();
        let nose = v.car.position + turn * Vec3::new(0.0, 0.7, game.models[v.model].z[1]);
        look.beam = nose.extend((game.hour_now - 0.4).min(1.0));
        look.beam_dir = (turn * Vec3::new(0.0, -0.10, 1.0)).normalize().extend(0.0);
    }
    let far = look.fog.w;
    if let Some(mut m) = materials.get_mut(&stage.retro) {
        m.look = look;
    }
    let at = Vec2::new(eye.translation.x, eye.translation.z);
    for (patch, mut visible) in &mut patches {
        // Buildings lean out of their chunk by up to half their size.
        let reach = if patch.detail { DETAIL_DISTANCE + 46.0 } else { far + 75.0 };
        let want = if patch.centre.distance(at) < reach { Visibility::Visible } else { Visibility::Hidden };
        visible.set_if_neq(want);
    }
}

#[allow(clippy::type_complexity)]
fn show_things(
    game: Res<Game>,
    mut limbs: Query<(&Limb, &mut Transform, &mut Visibility)>,
    mut bodies: Query<(&Body, &mut Transform, &mut MeshTag), Without<Limb>>,
    mut wheels: Query<(&Wheel, &mut Transform), (Without<Limb>, Without<Body>)>,
    mut blobs: Query<(&Blob, &mut Transform, &mut Visibility), (Without<Limb>, Without<Body>, Without<Wheel>)>,
) {
    let on_foot = game.ready && game.driving.is_none();
    for (Limb(part), mut at, mut visible) in &mut limbs {
        let (place, turn) = part.pose(&game.walker, game.clock);
        *at = Transform::from_translation(place).with_rotation(turn);
        if part.parent().is_none() {
            let root = Quat::from_rotation_y(game.walker.yaw);
            *at = Transform::from_translation(game.walker.position + root * place).with_rotation(root * turn);
            visible.set_if_neq(if on_foot { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
    let night = game.hour_now > 0.4;
    for (Body(i), mut at, mut tag) in &mut bodies {
        let v = &game.vehicles[*i];
        *at = Transform::from_translation(v.car.position).with_rotation(v.car.rotation());
        let driven = game.driving == Some(*i);
        let lamps = if driven && night { TAG_LAMPS } else { 0 };
        let brake = if driven && v.car.braking { TAG_BRAKE } else { 0 };
        tag.set_if_neq(MeshTag::new(TAG_TINT | v.paint | lamps | brake));
    }
    for (Wheel(i, k), mut at) in &mut wheels {
        let v = &game.vehicles[*i];
        let m = &game.models[v.model];
        let [x, _, z] = m.wheels[*k];
        let p = Vec2::new(v.car.position.x, v.car.position.z) + forward(v.car.yaw) * z + left(v.car.yaw) * x;
        let front = *k < 2;
        // Off the ground the wheels hang from the body.
        let y = v.car.wheel_height[*k].max(v.car.position.y - 0.12) + m.wheel_radius;
        let turn = Quat::from_rotation_y(v.car.yaw + if front { v.car.steer } else { 0.0 })
            * Quat::from_rotation_x(v.car.wheel_turn[!front as usize]);
        *at = Transform::from_xyz(p.x, y, p.y).with_rotation(turn);
    }
    for (Blob(of), mut at, mut visible) in &mut blobs {
        let (p, yaw, size, tilt) = match of {
            Some(i) => {
                let v = &game.vehicles[*i];
                let m = &game.models[v.model];
                let f = forward(v.car.yaw) * (m.z[0] + m.z[1]) / 2.0;
                let tilt = Quat::from_euler(EulerRot::YXZ, 0.0, v.car.pitch, v.car.roll);
                (v.car.position + Vec3::new(f.x, 0.0, f.y), v.car.yaw, Vec2::new(m.size[0] * 1.25, m.size[2] * 1.14), tilt)
            }
            None => {
                let p = game.walker.position;
                let y = game.solids.ground(Vec2::new(p.x, p.z), p.y + 0.2, 0.05);
                (Vec3::new(p.x, y, p.z), 0.0, Vec2::splat(0.95 / (1.0 + (p.y - y) * 0.6)), Quat::IDENTITY)
            }
        };
        if of.is_none() {
            visible.set_if_neq(if on_foot { Visibility::Inherited } else { Visibility::Hidden });
        }
        *at = Transform::from_translation(p + Vec3::Y * 0.028)
            .with_rotation(Quat::from_rotation_y(yaw) * tilt)
            .with_scale(Vec3::new(size.x, 1.0, size.y));
    }
}

/// Sizes the small picture and the HUD to the output, and lays both on whole pixels from the top left corner.
#[allow(clippy::type_complexity)]
fn show_plates(
    game: Res<Game>,
    loader: Res<Loader>,
    mut output: ResMut<Output>,
    mut stage: ResMut<Stage>,
    mut images: ResMut<Assets<Image>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut target: Single<&mut RenderTarget, With<SceneCamera>>,
    mut scene: Single<(&mut Sprite, &mut Transform), (With<ScenePlate>, Without<HudPlate>)>,
    mut hud_plate: Single<(&mut Sprite, &mut Transform), (With<HudPlate>, Without<ScenePlate>)>,
) {
    if let Some(window) = window {
        output.size = window.physical_size();
    }
    let size = output.size;
    if size.x < 16 || size.y < 16 {
        return; // minimised
    }
    if stage.built != (size, game.picture) {
        stage.built = (size, game.picture);
        // Whole-number scale nearest to the wanted height; the picture then fills the window, cut at the far edges.
        let scale = ((size.y as f32 / PICTURES[game.picture] as f32).round() as u32).max(1);
        let picture = UVec2::new(size.x.div_ceil(scale), size.y.div_ceil(scale));
        (stage.scale, stage.picture) = (scale, picture);
        let image = images.add(blank(picture, TextureFormat::Rgba8UnormSrgb));
        **target = RenderTarget::Image(image.clone().into());
        images.remove(&stage.scene);
        stage.scene = image.clone();
        let corner = |s: Vec2, z: f32| Vec3::new((s.x - size.x as f32) / 2.0, (size.y as f32 - s.y) / 2.0, z);
        let big = (picture * scale).as_vec2();
        scene.0.image = image;
        scene.0.custom_size = Some(big);
        scene.1.translation = corner(big, 0.0);

        let dot = ((size.y as f32 / 360.0).round() as u32).max(1);
        let dots = UVec2::new(size.x.div_ceil(dot), size.y.div_ceil(dot));
        stage.canvas = Canvas::new(dots.x as usize, dots.y as usize);
        stage.shown = None;
        let image = images.add(hud_image(&stage.canvas));
        images.remove(&stage.hud);
        stage.hud = image.clone();
        hud_plate.0.image = image;
        hud_plate.0.custom_size = Some((dots * dot).as_vec2());
        hud_plate.1.translation = corner((dots * dot).as_vec2(), 5.0);
    }
    let shown = game.shown(&loader, stage.picture, stage.scale);
    if stage.shown.as_ref() != Some(&shown) {
        hud::draw(&mut stage.canvas, &shown);
        if let Some(mut image) = images.get_mut(&stage.hud) {
            image.data = Some(stage.canvas.dots.clone());
        }
        stage.shown = Some(shown);
    }
}

/// The real window's side: the mouse is caught while playing, and let go in the menu or when the window loses focus.
#[allow(clippy::too_many_arguments)]
fn mind_window(
    controls: Res<Controls>,
    mut game: ResMut<Game>,
    stage: Res<Stage>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut focus: MessageReader<WindowFocused>,
    mut exit: MessageWriter<AppExit>,
    free_mouse: Option<Res<FreeMouse>>,
    window: Option<Single<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>>,
) {
    let Some(window) = window else { return };
    let (mut window, mut cursor) = window.into_inner();
    if controls.fullscreen {
        window.mode = match window.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
    if focus.read().any(|f| !f.focused) && game.ready {
        game.paused = true;
        game.menu = 0;
    }
    if game.paused {
        let dot = window.physical_height() as f32 / stage.canvas.height as f32;
        if let Some(p) = window.physical_cursor_position().map(|p| p / dot) {
            let over = (0..hud::MENU.len()).find(|&i| {
                let [x, y, w, h] = hud::menu_box(stage.canvas.width, stage.canvas.height, i).map(|v| v as f32);
                p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
            });
            if let Some(entry) = over {
                game.menu = entry;
                if buttons.just_pressed(MouseButton::Left) {
                    game.paused = false;
                    if entry == 1 {
                        exit.write(AppExit::Success);
                    }
                }
            }
        }
    }
    let catch = game.ready && !game.paused && free_mouse.is_none();
    let grab = if catch { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !catch;
    }
}

pub struct GamePlugin {
    pub assets: PathBuf,
    pub output: UVec2,
    /// Draw into an image instead of a window.
    pub offscreen: bool,
}

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        let image = self.offscreen.then(|| {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            images.add(blank(self.output, TextureFormat::Rgba8UnormSrgb))
        });
        app.add_plugins(MaterialPlugin::<Retro>::default())
            .insert_resource(AssetsAt(self.assets.clone()))
            .insert_resource(Output { size: self.output, image })
            .init_resource::<Controls>()
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (input::read, load, play, mind_window, show_plates, show_world, show_things).chain().run_if(resource_exists::<Game>),
            );
    }
}
