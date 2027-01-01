//! Loading the city, and what the program knows about its one player: camera, car, switches. The world itself is entities; `Game` is
//! core's copy of the few facts the screen, the smoke route and the bot ask for.

use crate::{
    boom::{self, Stand, Stands},
    car::{Car, Model},
    citymesh::{self, Chunk, SQUARES, Square},
    collide::World as Solids,
    core::Fleet,
    dress,
    export::City,
    join::water,
    player::{HEIGHT, RADIUS, Walker},
    ride,
    warm::Shaders,
};
use bevy::prelude::*;
use oc_combat::wants::CoverView;
use oc_contract::{Act, Action, Clock, Dead, Focus, Notice, OffRoad, Pressed, Teleport, Town};
use oc_platform::exists;
use oc_police::wants::PlayerHeld;
use oc_sky::wants::SkyOrder;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, mpsc},
};

/// The cars, in the order of their skins in the texture array. The first six stand round the start.
pub const CARS: [&str; 21] = [
    "mote_hatch",
    "vireo_coupe",
    "halden_suv",
    "linden_saloon",
    "skarv_gt",
    "tolvan_box",
    "ambulance_van",
    "city_taxi",
    "dray_box",
    "fire_engine",
    "police_saloon",
    "bobbin_city",
    "harrow_pickup",
    "marlow_cabrio",
    "brannock_muscle",
    "merrow_sedan",
    "tarn_offroad",
    "carter_van",
    "sirel_sport",
    "tow_truck",
    "burdock_tractor",
];

/// The motorbikes come after them in the fleet and in the texture array.
pub const BIKES: [&str; 4] = ["basalt_roadster", "pip_commuter", "wisp_scooter", "drover_chopper"];

/// The army's vehicles are the last in the fleet.
pub const ARMY: [&str; 3] = ["army_truck", "army_scout", "army_tracked"];
pub const TRANSIT: [&str; 1] = ["city_bus"];
/// Behind them all come the bicycles.
pub const BICYCLES: [&str; 2] = ["tallow_city", "tallow_sprint"];

/// A car's file: the ordinary ones are in `cars`, those with a job in `vehicles`, the army's in `army`.
pub fn car_file(assets: &Path, id: &str, kind: &str) -> PathBuf {
    ["cars", "vehicles", "army"]
        .map(|folder| assets.join(format!("{folder}/{id}.{kind}")))
        .into_iter()
        .find(|p| exists(p))
        .unwrap_or_default()
}
const BAKE_SIZE: usize = 4096;
const NEON_SIZE: usize = 1024;
const ROOF_SIZE: usize = 2048;

// ---- loading ------------------------------------------------------------------------------------------------------------

/// Where the assets are: next to the program (a play folder), or in the source tree under `cargo run`.
pub fn find_assets() -> Result<PathBuf, String> {
    let exe = oc_platform::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("assets")));
    let tree = oc_platform::env::var_os("CARGO_MANIFEST_DIR").map(|p| PathBuf::from(p).join("assets"));
    let here = oc_platform::env::current_dir().ok().map(|p| p.join("assets"));
    [exe, tree, here]
        .into_iter()
        .flatten()
        .find(|p| exists(p.join("sky/retro.wesl")))
        .ok_or("cannot find the assets folder next to the program".into())
}

/// The city export's folder: `city` in a play folder, `imported/city-export` in the source tree.
fn city_folder(assets: &Path) -> Result<PathBuf, String> {
    ["city", "imported/city-export"]
        .iter()
        .map(|p| assets.join(p))
        .find(|p| exists(p.join("layout.json")))
        .ok_or("the city is missing: run `node tools/fetch-assets.mjs` first".into())
}

pub(crate) enum Loaded {
    City {
        city: Arc<City>,
        solids: Box<Solids>,
        places: Places,
    },
    /// Sun and street lamps, then signs and shop windows, then how high the roofs are.
    Baked(Box<[Image; 3]>),
    /// Of which tile.
    Chunks(usize, Vec<Chunk>),
    Failed(String),
}

/// The pictures of the light in a town, by its number in [`SQUARES`].
pub(crate) type Light = (usize, [Image; 3]);

/// The few things the game needs from the export after the meshes are built.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub spawn: Vec3,
    pub spawn_yaw: f32,
    pub parking: Vec<(Vec2, Vec2)>,
    pub tiles: usize,
}

/// Work of the loading threads that is done, for whoever draws it.
#[derive(Resource, Default)]
pub struct Arrived {
    pub baked: Option<[Image; 3]>,
}

#[derive(Resource)]
pub struct Loader {
    pub(crate) from: Mutex<mpsc::Receiver<Loaded>>,
    /// The light of the towns after the first, which may come when the game has long begun.
    pub(crate) others: Mutex<mpsc::Receiver<Light>>,
    folder: PathBuf,
    /// Nothing is drawn, so only the rules' data is needed.
    bare: bool,
    town: Option<Town>,
    places: Places,
    /// With the tile each belongs to.
    pub(crate) waiting: Vec<(usize, Chunk)>,
    pub(crate) parts: usize,
    pub(crate) baked: bool,
    pub done: bool,
    started: oc_platform::time::Instant,
    /// Real seconds until the city itself was there. The town opens when the graphics card can draw it.
    pub(crate) built: Option<f32>,
    /// Real seconds until the city was ready; the game clock is not real in a smoke run.
    pub seconds: f32,
    pub triangles: usize,
    pub chunks: usize,
    pub error: Option<String>,
}

impl Places {
    fn of(city: &City) -> Places {
        Places {
            spawn: city.spawn.into(),
            spawn_yaw: city.spawn_yaw,
            parking: city.parking.iter().filter(|p| p.length > 9.0).map(|p| (p.from.into(), p.to.into())).collect(),
            tiles: city.tiles.len(),
        }
    }
}

fn solids(city: &City) -> Box<Solids> {
    let mut solids = Box::new(Solids::from_city(city));
    water::shore(&mut solids);
    solids.add(dress::solids(city));
    solids
}

/// The three pictures of the light in a town, each a piece of work of its own.
const BAKES: [fn(&City, Square) -> Image; 3] = [
    |city, of| {
        let size = of.texels(BAKE_SIZE);
        citymesh::bake_image(citymesh::bake(city, of, size), size)
    },
    |city, of| {
        let size = of.texels(NEON_SIZE);
        citymesh::bake_image(dress::bake_signs(city, of, size), size)
    },
    |city, of| {
        let size = of.texels(ROOF_SIZE);
        let roofs = citymesh::bake_roofs(city, &dress::solids(city), of, size);
        citymesh::bake_image(citymesh::with_air(city, &roofs, of, size), size)
    },
];

/// With the huts of the lifts on its roofs, and room for the flat on a top storey.
fn upstairs(mut city: City) -> City {
    oc_interiors::lifts::raise(&mut city, &oc_interiors::rooms());
    city
}

/// On its own threads.
#[cfg(not(target_arch = "wasm32"))]
fn begin(source: PathBuf, bare: bool, send: mpsc::Sender<Loaded>, other: mpsc::Sender<Light>) {
    std::thread::spawn(move || {
        let city = match City::read(&source) {
            Ok(city) => Arc::new(upstairs(city)),
            Err(e) => {
                let _ = send.send(Loaded::Failed(e));
                return;
            }
        };
        std::thread::scope(|s| {
            let (whole, city, send) = (&city, &*city, &send);
            s.spawn(move || {
                let _ = send.send(Loaded::City { city: whole.clone(), solids: solids(city), places: Places::of(city) });
            });
            if bare {
                return;
            }
            let stream = !crate::stream::whole();
            s.spawn(move || {
                let mut done = 0;
                let baked = BAKES.map(|bake| {
                    let image = bake(city, SQUARES[0]);
                    if stream {
                        // The tiles come when somebody is there to see them. Here they only move the bar.
                        let part = city.tiles.len().div_ceil(BAKES.len());
                        (done..(done + part).min(city.tiles.len())).for_each(|k| _ = send.send(Loaded::Chunks(k, Vec::new())));
                        done += part;
                    }
                    image
                });
                let _ = send.send(Loaded::Baked(Box::new(baked)));
            });
            if stream {
                return;
            }
            let some = city.tiles.len().div_ceil(6).max(1);
            for (part, tiles) in city.tiles.chunks(some).enumerate() {
                s.spawn(move || {
                    for (k, tile) in tiles.iter().enumerate() {
                        let _ = send.send(Loaded::Chunks(part * some + k, citymesh::tile_chunks(tile)));
                    }
                });
            }
        });
        // The game can begin; nobody is in the other towns yet.
        drop(send);
        for (k, of) in SQUARES.iter().enumerate().skip(1).filter(|_| !bare) {
            let _ = other.send((k, BAKES.map(|bake| bake(&city, *of))));
        }
    });
}

/// In pieces between the frames, as a browser has one thread for all: [`crate::web::work`].
#[cfg(target_arch = "wasm32")]
fn begin(source: PathBuf, bare: bool, send: mpsc::Sender<Loaded>, other: mpsc::Sender<Light>) {
    use crate::web::work::later;
    later("the city's files", move || {
        let city = match City::read(&source) {
            Ok(city) => Arc::new(upstairs(city)),
            Err(e) => {
                let _ = send.send(Loaded::Failed(e));
                return;
            }
        };
        let (whole, to) = (city.clone(), send.clone());
        later("walls", move || {
            let _ = to.send(Loaded::City { solids: solids(&whole), places: Places::of(&whole), city: whole });
        });
        if bare {
            return;
        }
        for k in 0..city.tiles.len() {
            let (city, to) = (city.clone(), send.clone());
            later("a tile", move || {
                let _ = to.send(Loaded::Chunks(k, citymesh::tile_chunks(&city.tiles[k])));
            });
        }
        let done = Arc::new(Mutex::new(Vec::new()));
        for (name, bake) in ["the light of the ground", "the light of signs", "the roofs"].into_iter().zip(BAKES) {
            let (city, done, to) = (city.clone(), done.clone(), send.clone());
            later(name, move || {
                let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
                done.push(bake(&city, SQUARES[0]));
                if let Ok(all) = <[Image; 3]>::try_from(std::mem::take(&mut *done)).map_err(|part| *done = part) {
                    let _ = to.send(Loaded::Baked(Box::new(all)));
                }
            });
        }
        for (k, of) in SQUARES.iter().enumerate().skip(1) {
            let (city, other) = (city.clone(), other.clone());
            later("the light across the bay", move || _ = other.send((k, BAKES.map(|bake| bake(&city, *of)))));
        }
    });
}

/// Reads the city beside the game. With `bare`, only what the rules need.
pub fn load_in_background(folder: PathBuf, bare: bool) -> Loader {
    let (send, from) = mpsc::channel();
    let (other, others) = mpsc::channel();
    begin(folder.clone(), bare, send, other);
    Loader {
        others: Mutex::new(others),
        from: Mutex::new(from),
        folder,
        bare,
        town: None,
        places: Places::default(),
        waiting: Vec::new(),
        parts: 0,
        baked: bare,
        done: false,
        started: oc_platform::time::Instant::now(),
        built: None,
        seconds: 0.0,
        triangles: 0,
        chunks: 0,
        error: None,
    }
}

impl Loader {
    /// Waits for the loading threads, so that the city is there in the same frame every time. For tests.
    pub fn wait(&mut self) {
        let (send, from) = mpsc::channel();
        let was = std::mem::replace(&mut self.from, Mutex::new(from)).into_inner().unwrap_or_else(PoisonError::into_inner);
        was.iter().for_each(|part| _ = send.send(part));
    }
    pub fn percent(&self) -> u32 {
        (self.parts as f32 / self.places.tiles.max(50) as f32 * 95.0) as u32
    }
}

/// What the loading threads have sent since the last look, and whether they are all gone.
fn news(from: &mpsc::Receiver<Loaded>) -> (Vec<Loaded>, bool) {
    let mut news = Vec::new();
    loop {
        match from.try_recv() {
            Ok(part) => news.push(part),
            Err(e) => return (news, e == mpsc::TryRecvError::Disconnected),
        }
    }
}

/// Takes finished parts from the loading threads, and opens the town when everything is in.
fn load(
    mut commands: Commands,
    mut loader: ResMut<Loader>,
    mut game: ResMut<Game>,
    mut arrived: ResMut<Arrived>,
    shaders: Option<Res<Shaders>>,
    mut exit: MessageWriter<AppExit>,
) {
    if loader.done {
        return;
    }
    let (news, over) = news(loader.from.get_mut().unwrap_or_else(PoisonError::into_inner));
    for part in news {
        match part {
            Loaded::Failed(e) => {
                error!("{e}");
                loader.error = Some(e);
                exit.write(AppExit::error());
                return;
            }
            Loaded::City { city, solids, places } => {
                loader.town = Some(Town { city, solids: Arc::new(*solids), folder: loader.folder.clone() });
                loader.places = places;
            }
            Loaded::Baked(images) => arrived.baked = Some(*images),
            Loaded::Chunks(tile, chunks) => {
                loader.parts += 1;
                loader.waiting.extend(chunks.into_iter().map(|c| (tile, c)));
            }
        }
    }
    // Threads that are gone and left something out have failed: without this the loading screen would stay for ever.
    let baked = loader.baked || arrived.baked.is_some();
    if over && (loader.town.is_none() || !loader.bare && !(baked && loader.parts >= loader.places.tiles)) {
        let e = "reading the city stopped half way";
        error!("{e}");
        loader.error = Some(e.into());
        exit.write(AppExit::error());
        return;
    }
    let drawn = loader.bare || loader.baked && loader.waiting.is_empty() && loader.parts >= loader.places.tiles;
    if !drawn || loader.town.is_none() {
        return;
    }
    let now = loader.started.elapsed().as_secs_f32();
    let built = *loader.built.get_or_insert(now);
    if shaders.is_some_and(|s| !s.open(now - built)) {
        return;
    }
    loader.done = true;
    loader.seconds = loader.started.elapsed().as_secs_f32();
    game.places = std::mem::take(&mut loader.places);
    commands.insert_resource(loader.town.take().unwrap());
    info!("city ready after {:.1} s, with {} chunks and {} triangles built already", loader.seconds, loader.chunks, loader.triangles);
}

// ---- state --------------------------------------------------------------------------------------------------------------

/// A car as the screen and the smoke route see it: core copies it from the entity every frame.
pub struct Vehicle {
    pub entity: Entity,
    pub car: Car,
    pub model: usize,
    pub paint: u32,
}

#[derive(Clone, Debug)]
pub struct Eye {
    pub yaw: f32,
    pub pitch: f32,
    pub(crate) boom: f32,
    side: f32,
    pub(crate) idle: f32,
    pub place: Vec3,
    pub fov: f32,
    /// How far the picture leans to the right, radians.
    pub roll: f32,
    /// The player looks over their shoulder; only the picture turns, not the way they walk.
    pub behind: bool,
    /// The chosen views on foot and in or on a vehicle: indices into [`NEAR_FAR`], [`BONNET`], and the player's own eyes last.
    pub on_foot: usize,
    pub in_car: usize,
    /// Degrees the player wants to see more or less than usual.
    pub wider: f32,
    /// For a player who does not bear it well: speed does not widen the view, and it does not lean with an aircraft.
    pub steady: bool,
    /// Over the left shoulder.
    pub left: bool,
    /// Which way the car looked when the view over its bonnet was last placed.
    car_yaw: Option<f32>,
    /// The picture through the glass on a gun: its width in degrees while the player looks through it.
    pub scope: Option<f32>,
    /// The phone's camera is up, and the player may look up steeply. The camera behind them stays as far down as it was.
    phone: bool,
    /// The picture is from the player's own eyes in this frame. Whoever lends the camera to something else takes it away.
    pub own: Option<Sight>,
    /// How much lower the eye is of somebody who crouches, metres.
    low: f32,
    /// What the camera looked at last, and whether in a seat; and how far it still is from where that is now.
    anchor: Option<(Vec3, bool)>,
    slip: Vec3,
}

/// The picture from the player's own eyes.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    /// How far the picture leans with the seat.
    pub lean: Quat,
    /// How the seat is turned; `None` on foot.
    pub seat: Option<Quat>,
    /// How far it is to what stands before the eye, up to [`REACH`].
    pub room: f32,
    /// The wheel before them: see [`SeatEye`].
    pub wheel: Option<(Vec3, f32)>,
}

/// What of the player matters for the view from their eyes. Core writes it before it places the camera.
#[derive(Clone, Copy, Debug, Default)]
pub struct Head {
    /// Something else has the view now: a fall, the water, handcuffs.
    pub kept: bool,
    /// They fall from so high up that they are watched until they have landed.
    pub falls: bool,
    pub crouch: f32,
    pub seat: Option<SeatEye>,
}
/// The eye of somebody in or on a vehicle, in the world, and how their seat is turned.
#[derive(Clone, Copy, Debug)]
pub struct SeatEye {
    pub at: Vec3,
    pub turn: Quat,
    /// How much of the seat's leaning the picture takes over: 1 where there is an inside to see.
    pub leans: f32,
    /// At the wheel of a car: its middle from the eye, in the frame of the seat, and how far it is turned to the left.
    pub wheel: Option<(Vec3, f32)>,
}

/// So far down one looks who looks ahead from a seat.
pub const RESTS: f32 = 0.05;
/// The height of the eye over the feet, how much lower it is in a crouch, and how far ahead of the middle of the body.
const EYES: f32 = 1.62;
const CROUCHED: f32 = 0.42;
const FORWARD: f32 = 0.06;
/// How far from the eye a wall matters for what is in the hands.
pub const REACH: f32 = 2.0;
/// How far up one looks on foot and in a car, in radians: 80 degrees, so that a helicopter overhead can be shot at.
pub const SKY: f32 = 1.396;
/// How far up and down one looks from their own eyes, on foot and on a seat, and how far round on a seat.
const OWN_FOOT: (f32, f32) = (-SKY, 1.25);
const OWN_SEAT: (f32, f32) = (-SKY, 0.95);
const ROUND: f32 = 2.5;

/// How far up the camera behind the player follows the phone, in radians: 34 degrees, as it always did.
const PHONE_UP: f32 = 0.6;
/// How far down behind a vehicle the camera goes when one looks up, in radians: no lower, or it would lie under the vehicle. Past that
/// it stays where it is and only turns.
const RIDE_UP: f32 = 0.05;
/// How far off the camera stays, as a part of the usual distance.
const NEAR_FAR: [f32; 3] = [0.72, 1.0, 1.5];
/// The camera on foot minds the cars that it will come to in this many seconds.
const SOON: f32 = 0.25;
const VIEWS: [&str; 5] = ["CLOSE VIEW", "NORMAL VIEW", "WIDE VIEW", "VIEW OVER THE BONNET", "FIRST PERSON"];
/// Places in [`VIEWS`]; on foot there is no bonnet, and the player's own eyes come right after the wide view.
const BONNET: usize = 3;
pub const OWN_IN_CAR: usize = 4;
pub const OWN_ON_FOOT: usize = 3;

impl Eye {
    /// The next view; over a shoulder the camera changes sides instead. Returns its name.
    /// `bonnet`: it is a car, with a view over its bonnet too.
    pub fn next_view(&mut self, seated: bool, bonnet: bool, aiming: bool) -> &'static str {
        if aiming && !seated {
            self.left = !self.left;
            return if self.left { "LEFT SHOULDER" } else { "RIGHT SHOULDER" };
        }
        if !seated {
            self.on_foot = (self.on_foot + 1) % (OWN_ON_FOOT + 1);
            return if self.on_foot == OWN_ON_FOOT { VIEWS[OWN_IN_CAR] } else { VIEWS[self.on_foot] };
        }
        self.in_car = (self.in_car + 1) % VIEWS.len();
        if self.in_car == BONNET && !bonnet {
            self.in_car += 1;
        }
        VIEWS[self.in_car]
    }

    /// The usual distance times this.
    fn far(&self, view: usize) -> f32 {
        *NEAR_FAR.get(view).unwrap_or(&1.0)
    }

    /// Which way the picture looks.
    pub fn facing(&self) -> f32 {
        self.yaw + if self.behind { std::f32::consts::PI } else { 0.0 }
    }

    /// On foot, in radians.
    pub fn most_up(&self) -> f32 {
        match self.own {
            _ if self.phone => oc_camera::pose::STEEPEST,
            Some(Sight { seat: None, .. }) => -OWN_FOOT.0,
            _ => SKY,
        }
    }
    /// How far down, on foot.
    pub fn most_down(&self) -> f32 {
        if self.own.is_some_and(|o| o.seat.is_none()) { OWN_FOOT.1 } else { 0.95 }
    }
    /// Takes up the phone's camera or puts it away, and then nobody looks up more than usual.
    /// Putting the phone away leaves the look where it is: it does not pull it back down.
    pub fn hold_phone(&mut self, up: bool) {
        self.phone = up;
    }
    pub fn has_phone(&self) -> bool {
        self.phone
    }
    /// The pitch of the camera behind the player.
    pub fn behind_pitch(&self) -> f32 {
        if self.phone { self.pitch.max(-PHONE_UP) } else { self.pitch }
    }

    /// `look` in radians: x right, y up.
    pub fn turn(&mut self, look: Vec2, in_car: bool, flies: bool, dt: f32) {
        self.yaw -= look.x;
        let range = match () {
            _ if self.own.is_some_and(|o| o.seat.is_some()) => OWN_SEAT,
            _ if flies => (-0.7, 1.35),
            _ if in_car => (-SKY, 0.9),
            _ => (-self.most_up(), self.most_down()),
        };
        self.pitch = (self.pitch - look.y).clamp(range.0, range.1);
        self.idle = if look.length_squared() > 1e-8 { 0.0 } else { self.idle + dt };
    }
}

/// The eye behind a glass over the point that the camera looks past otherwise.
const GLASS_UP: f32 = 0.08;

/// What the player rides that is no car, for the camera. Whoever moves it writes [`Game::ride`] before the camera is placed.
#[derive(Clone, Copy, Debug)]
pub struct Ride {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    /// The camera looks over this height and stays this far behind.
    pub up: f32,
    pub back: f32,
}

#[derive(Resource)]
pub struct Game {
    pub solids: Arc<Solids>,
    /// The grounds of built plots, copied from `oc_contract::Cleared` by the solids: no kerb there is a place to stop.
    pub held: oc_contract::Cleared,
    pub places: Places,
    pub models: Arc<Vec<Model>>,
    pub walker: Walker,
    pub vehicles: Vec<Vehicle>,
    /// Which of `vehicles` the player sits in.
    pub driving: Option<usize>,
    pub eye: Eye,
    pub ready: bool,
    /// The player.
    pub me: Entity,
    pub at_wheel: Option<Entity>,
    /// Where the camera belongs while the player flies.
    pub flight: Option<oc_air::wants::Look>,
    /// Where it belongs while the player looks at a car in the workshop.
    pub turntable: Option<oc_air::wants::Look>,
    pub ride: Option<Ride>,
    /// The car the player left last; it is not cleaned away.
    pub last_car: Option<Entity>,
    /// The car whose door the player could take now.
    pub reach: Option<Entity>,
    /// Seconds in the present car.
    pub(crate) sitting: f32,
    /// A jump to another place that core has yet to make.
    pub(crate) sent: Option<(Vec3, f32)>,
    pub head: Head,
    /// The vehicles the camera has to mind in this frame. It is kept for its room.
    near: Vec<Stand>,
    /// Hits of the player's car.
    pub hits: usize,
}

impl Game {
    pub fn new(models: Arc<Vec<Model>>) -> Game {
        Game {
            solids: Arc::default(),
            held: oc_contract::Cleared::default(),
            places: Places::default(),
            models,
            walker: Walker::new(Vec3::ZERO, 0.0),
            vehicles: Vec::new(),
            driving: None,
            eye: Eye {
                yaw: 0.0,
                pitch: 0.17,
                boom: 4.6,
                side: 0.0,
                idle: 9.0,
                place: Vec3::Y,
                fov: 59f32.to_radians(),
                roll: 0.0,
                behind: false,
                on_foot: 1,
                in_car: 1,
                left: false,
                wider: 0.0,
                steady: false,
                car_yaw: None,
                scope: None,
                phone: false,
                own: None,
                low: 0.0,
                anchor: None,
                slip: Vec3::ZERO,
            },
            flight: None,
            turntable: None,
            ready: false,
            me: Entity::PLACEHOLDER,
            at_wheel: None,
            ride: None,
            last_car: None,
            reach: None,
            sitting: 0.0,
            sent: None,
            head: Head::default(),
            near: Vec::new(),
            hits: 0,
        }
    }

    /// Puts the player somewhere on foot, on the ground there. Core moves the body in the same frame.
    pub fn place(&mut self, at: Vec2, yaw: f32) {
        self.driving = None;
        let (p, _) = self.solids.slide(at, RADIUS, 0.5, HEIGHT);
        let y = self.solids.ground(p, 1.0, 0.1);
        self.walker = Walker::new(Vec3::new(p.x, y, p.y), yaw);
        (self.eye.yaw, self.eye.pitch) = (yaw, 0.17);
        self.sent = Some((self.walker.position, yaw));
    }

    /// Where the action is: the driven car, or the walker.
    pub fn focus(&self) -> Vec3 {
        self.driving.map_or(self.walker.position, |i| self.vehicles[i].car.position)
    }

    /// The car the player could get into, if any.
    pub fn car_in_reach(&self) -> Option<usize> {
        self.vehicles.iter().position(|v| Some(v.entity) == self.reach)
    }

    /// The nearest place in a lane, beside the parked cars.
    pub fn nearest_lane(&self, p: Vec2) -> Option<(Vec2, f32)> {
        let near = |&(a, b): &(Vec2, Vec2)| {
            let along = (b - a).normalize();
            (a + along * (p - a).dot(along).clamp(3.0, (a.distance(b) - 3.0).max(3.0)), along)
        };
        // A kerb on a built plot is no place to stop: the nearest place that is not on held ground.
        let places = self.places.parking.iter().map(near).filter(|(at, _)| !self.held.holds(*at));
        let (at, along) = places.min_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p)))?;
        let yaw = along.x.atan2(along.y);
        Some((at + crate::car::left(yaw) * 3.0, yaw))
    }

    /// `ahead` is the time since the last tick; the camera must not lag behind what is drawn.
    /// Places the camera behind the walker's shoulder or behind the car, never on the far side of a wall.
    pub(crate) fn look(&mut self, dt: f32, ahead: f32, aiming: bool, cover: Option<CoverView>) {
        use std::f32::consts::{PI, TAU};
        self.eye.low += (CROUCHED * self.head.crouch - self.eye.low) * (1.0 - (-12.0 * dt).exp());
        self.eye.own = None;
        if self.looks_from_own_eyes(aiming, cover.is_some()) {
            return self.look_out(dt, ahead, aiming);
        }
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        let (anchor, side, back, fov);
        let was = self.eye.car_yaw.take();
        if let Some(f) = self.turntable.or(self.flight) {
            if self.eye.idle > 1.1 {
                self.eye.yaw += ((f.yaw - self.eye.yaw + PI).rem_euclid(TAU) - PI) * ease(3.0);
                self.eye.pitch += (f.pitch - self.eye.pitch) * ease(2.5);
            }
            // Nobody goes nearer to the car on the turntable, or further from it.
            let far = if self.turntable.is_some() { 1.0 } else { self.eye.far(self.eye.in_car) };
            (anchor, side, back, fov) = (f.anchor, 0.0, f.back * far, f.fov);
        } else if let Some(i) = self.driving {
            let v = &self.vehicles[i];
            let m = &self.models[v.model];
            let speed = v.car.speed();
            let bonnet = self.eye.in_car == BONNET && m.bike.is_none() && !self.eye.behind;
            if bonnet {
                // The view turns with the car.
                self.eye.yaw += was.map_or(0.0, |was| (v.car.yaw - was + PI).rem_euclid(TAU) - PI);
                self.eye.car_yaw = Some(v.car.yaw);
            }
            if self.eye.idle > 1.1 {
                // Swing back behind the car, or in front of it when it reverses for longer.
                let to = v.car.yaw;
                let d = (to - self.eye.yaw + PI).rem_euclid(TAU) - PI;
                self.eye.yaw += d * ease(3.4 + speed.abs() * 0.12);
                self.eye.pitch += (if bonnet { 0.03 } else { 0.19 } - self.eye.pitch) * ease(2.0);
            }
            let on = v.car.velocity * ahead;
            // Over the roof, or beside the rider's head.
            let up = if m.bike.is_some() { 1.7 } else { m.size[1] * 0.72 + 0.55 };
            side = 0.0;
            if bonnet {
                // Before the windscreen; a van has no bonnet, so there it is the front of the cab.
                let (ahead, up) = if m.size[1] > 2.2 { (m.z[1] + 0.12, m.size[1] * 0.55) } else { (m.z[1] - 0.35, m.size[1] * 0.78) };
                let to = crate::car::forward(v.car.yaw) * ahead + on;
                anchor = v.car.position + Vec3::new(to.x, up, to.y);
                back = 0.01;
            } else {
                anchor = v.car.position + Vec3::new(on.x, 0.0, on.y) + Vec3::Y * up;
                back = (m.size[2] * 0.62 + 3.1 + speed.abs() * 0.035) * self.eye.far(self.eye.in_car);
            }
            fov = 60.0 + speed.abs().min(40.0) * 0.28;
        } else if let Some(r) = self.ride {
            let speed = r.velocity.length();
            if self.eye.idle > 1.1 {
                let d = (r.yaw - self.eye.yaw + PI).rem_euclid(TAU) - PI;
                self.eye.yaw += d * ease(2.2 + speed * 0.1);
                self.eye.pitch += (0.2 - self.eye.pitch) * ease(2.0);
            }
            anchor = r.at + Vec3::Y * r.up;
            side = 0.0;
            back = r.back * self.eye.far(self.eye.in_car) + speed * 0.06;
            fov = 60.0 + speed.min(40.0) * 0.35;
        } else {
            let on = self.walker.velocity * ahead;
            anchor = self.walker.position + Vec3::new(on.x, 0.0, on.y) + Vec3::Y * 1.52;
            (side, back, fov) = match cover {
                // Past the edge they look out of, and a little nearer, so that the wall does not hide the street.
                Some(c) => {
                    let edge = if crate::car::left(self.eye.yaw).dot(c.towards) > 0.0 { -1.0 } else { 1.0 };
                    if aiming { (0.66 * edge, 1.7, 48.0) } else { (0.7 * edge, 2.7, 56.0) }
                }
                None => {
                    let hand = if self.eye.left { -1.0 } else { 1.0 };
                    let far = 3.7 * self.eye.far(self.eye.on_foot);
                    if aiming { (0.62 * hand, 1.7, 48.0) } else { (0.5 * hand, far, 59.0 + self.walker.stride * 3.0) }
                }
            };
        }
        // Into a seat and out of it the camera goes along, and does not jump.
        let sits = self.driving.is_some() || self.ride.is_some();
        let slips = self.turntable.or(self.flight).is_none();
        if let Some(was) = self.eye.anchor.filter(|a| slips && a.1 != sits && a.0.distance(anchor) < 4.5) {
            self.eye.slip = was.0 - anchor;
        }
        self.eye.anchor = slips.then_some((anchor, sits));
        self.eye.slip *= 1.0 - ease(3.5);
        let anchor = anchor + self.eye.slip;
        let (sy, cy) = self.eye.facing().sin_cos();
        let tilt = self.eye.behind_pitch();
        let (sp, cp) = if sits && slips { tilt.max(-RIDE_UP) } else { tilt }.sin_cos();
        let right = Vec3::new(-cy, 0.0, sy);
        let ahead = Vec3::new(sy * cp, -sp, cy * cp);
        let (way, most) = (if side < 0.0 { -1.0 } else { 1.0 }, f32::abs(side));
        let on_foot = self.walks() && self.turntable.is_none();
        if on_foot {
            self.mind(anchor, back + most);
        } else {
            self.near.clear();
        }
        let cars = Stands { all: &self.near, models: &self.models };
        // Where the player will be in a moment: the camera makes way for a car before it comes to it, and need not jump.
        let soon = if on_foot { Vec3::new(self.walker.velocity.x, 0.0, self.walker.velocity.y) * SOON } else { Vec3::ZERO };
        // A little more than the camera's own size: a sweep does not see the wall that it starts in.
        let wall = self.solids.sweep(anchor, right * way, most + 0.01, 0.27).min(most);
        // Over a low car the shoulder may only be when the camera looks down from above it. The other end of the arm needs its
        // room too, or the camera would come in whenever a van stands behind.
        let low = Vec3::new(0.27, (0.16 - self.eye.pitch).clamp(0.02, 0.26), 0.27);
        let beside = |from: Vec3| {
            let end = |part: f32| cars.sweep(from - ahead * back * part, right * way, most, Vec3::new(0.27, boom::EYE.y, 0.27));
            cars.sweep(from, right * way, most, low).min(end(0.5)).min(end(1.0))
        };
        let room = beside(anchor).min(wall);
        self.eye.side += (beside(anchor + soon).min(room) * way - self.eye.side) * ease(8.0);
        if self.eye.side * way > room {
            self.eye.side = room * way;
        } else if self.eye.side * way < 0.0 {
            // On its way over from the other shoulder.
            let other = self.eye.side.abs();
            let room = self.solids.sweep(anchor, -right * way, other, 0.27).min(cars.sweep(anchor, -right * way, other, low));
            self.eye.side = -room * way;
        }
        let pivot = anchor + right * self.eye.side;
        let wall = self.solids.sweep(pivot, -ahead, back, 0.26);
        let clear = cars.arm(pivot, -ahead, wall);
        let to = cars.arm(pivot + soon, -ahead, wall).min(clear);
        // Pull in at once, before a car a little sooner and softer, and ease back out.
        self.eye.boom += (to - self.eye.boom) * ease(if to < self.eye.boom { 14.0 } else { 7.0 });
        self.eye.boom = self.eye.boom.min(clear);
        self.eye.place = pivot - ahead * self.eye.boom;
        // Through the glass from the eye behind it. What the camera kept of the shoulder stays for when the gun comes down.
        let glass = self.eye.scope.filter(|_| aiming && self.walks());
        if glass.is_some() {
            self.eye.place = anchor + Vec3::Y * GLASS_UP;
        }
        // Aiming keeps its own, or the sights would be off.
        let wider = if aiming && self.driving.is_none() { 0.0 } else { self.eye.wider };
        let fov = glass.unwrap_or(if self.eye.steady { fov.min(60.0) } else { fov } + wider);
        self.eye.fov += (f32::to_radians(fov) - self.eye.fov) * ease(if self.eye.scope.is_some() { 12.0 } else { 5.0 });
        self.eye.roll += (self.flight.filter(|_| !self.eye.steady).map_or(0.0, |f| f.roll) - self.eye.roll) * ease(4.0);
    }

    /// Whether the picture is from the player's own eyes. The glass on a gun, the phone's camera and the edge of a cover have views
    /// of their own.
    fn looks_from_own_eyes(&self, aiming: bool, cover: bool) -> bool {
        if self.head.kept || self.turntable.is_some() {
            return false;
        }
        if self.head.seat.is_some() {
            return self.eye.in_car == OWN_IN_CAR;
        }
        let glass = aiming && self.eye.scope.is_some();
        self.walks() && self.eye.on_foot == OWN_ON_FOOT && !glass && !cover && !self.eye.phone
    }

    /// Places the camera in the player's own eyes.
    fn look_out(&mut self, dt: f32, ahead: f32, aiming: bool) {
        use std::f32::consts::{PI, TAU};
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        let round = |a: f32| (a + PI).rem_euclid(TAU) - PI;
        let was = self.eye.car_yaw.take();
        let fov = if let Some(seat) = self.head.seat {
            let nose = seat.turn * Vec3::Z;
            let yaw = nose.x.atan2(nose.z);
            // The view turns with the seat, and comes back to the way ahead while one drives.
            self.eye.yaw += was.map_or(0.0, |was| round(yaw - was));
            self.eye.car_yaw = Some(yaw);
            let speed = self.driving.map(|i| self.vehicles[i].car.speed().abs()).or(self.ride.map(|r| r.velocity.length())).unwrap_or(20.0);
            let mut off = round(self.eye.yaw - yaw);
            if self.eye.idle > 1.1 && speed > 2.0 || self.eye.idle > 8.0 {
                off *= 1.0 - ease(3.0);
                self.eye.pitch += (RESTS - self.eye.pitch) * ease(2.0);
            }
            self.eye.yaw = yaw + off.clamp(-ROUND, ROUND);
            let level = seat.turn * Quat::from_rotation_y(-yaw);
            let leans = if self.eye.steady { 0.25 * seat.leans } else { seat.leans };
            self.eye.own = Some(Sight { lean: Quat::IDENTITY.slerp(level, leans), seat: Some(seat.turn), room: REACH, wheel: seat.wheel });
            self.eye.place = seat.at;
            self.near.clear();
            60.0 + if self.eye.steady { 0.0 } else { speed.min(40.0) * 0.15 }
        } else {
            let on = self.walker.velocity * ahead;
            let feet = self.walker.position + Vec3::new(on.x, 0.0, on.y);
            let (sy, cy) = self.eye.yaw.sin_cos();
            // Up from the chest, which is where the walker has room: never through a low ceiling.
            let chest = feet + Vec3::Y * 1.0;
            let to = Vec3::new(sy * FORWARD, EYES - self.eye.low - 1.0, cy * FORWARD);
            let far = to.length();
            self.eye.place = chest + to / far * self.solids.sweep(chest, to / far, far, 0.12).min(far);
            self.eye.own = Some(Sight { lean: Quat::IDENTITY, seat: None, room: self.room(), wheel: None });
            if aiming { 48.0 } else { 59.0 + if self.eye.steady { 0.0 } else { self.walker.stride * 3.0 } }
        };
        // Whatever comes next begins at the head, and goes back from there.
        (self.eye.boom, self.eye.side) = (0.3, 0.0);
        let wider = if aiming && self.head.seat.is_none() { 0.0 } else { self.eye.wider };
        self.eye.fov += (f32::to_radians(fov + wider) - self.eye.fov) * ease(if aiming { 12.0 } else { 6.0 });
        self.eye.roll -= self.eye.roll * ease(4.0);
    }

    /// How far it is from the eye to the next wall or car, along the look and from where a gun is held.
    fn room(&mut self) -> f32 {
        let eye = self.eye.place;
        self.mind(eye, REACH);
        let (sy, cy) = self.eye.facing().sin_cos();
        let (sp, cp) = self.eye.pitch.sin_cos();
        let (way, right) = (Vec3::new(sy * cp, -sp, cy * cp), Vec3::new(-cy, 0.0, sy));
        let cars = Stands { all: &self.near, models: &self.models };
        let free = |from: Vec3| self.solids.sweep(from, way, REACH, 0.04).min(cars.sweep(from, way, REACH, Vec3::splat(0.04)));
        free(eye).min(free(eye + right * 0.12 - Vec3::Y * 0.15)).clamp(0.0, REACH)
    }

    /// Finds the vehicles that stand within reach.
    fn mind(&mut self, place: Vec3, reach: f32) {
        self.near.clear();
        for v in &self.vehicles {
            let model = &self.models[v.model];
            if v.car.velocity.length_squared() < boom::PASSING * boom::PASSING && Stand::near(&v.car, model, place, reach + 1.0) {
                self.near.push(Stand::new(v.model, &v.car, model));
            }
        }
    }

    /// Where a phone held out to `eye` really is when a car is in the way.
    pub fn held_out(&mut self, eye: Vec3) -> Vec3 {
        let head = self.walker.position + Vec3::Y * 1.62;
        let far = head.distance(eye);
        if far < 0.01 {
            return eye;
        }
        self.mind(head, far);
        let way = (eye - head) / far;
        head + way * Stands { all: &self.near, models: &self.models }.sweep(head, way, far, Vec3::splat(0.12))
    }

    /// On their own feet: the camera belongs to the walker.
    fn walks(&self) -> bool {
        self.flight.is_none() && self.driving.is_none() && self.ride.is_none()
    }

    pub fn eye_transform(&self) -> Transform {
        let turn = Quat::from_euler(EulerRot::YXZ, self.eye.facing() + std::f32::consts::PI, -self.eye.pitch, -self.eye.roll);
        Transform::from_translation(self.eye.place).with_rotation(self.eye.own.map_or(Quat::IDENTITY, |o| o.lean) * turn)
    }

    /// Which way the picture looks.
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.eye.facing().sin_cos();
        let (sp, cp) = self.eye.behind_pitch().sin_cos();
        self.eye.own.map_or(Quat::IDENTITY, |o| o.lean) * Vec3::new(sy * cp, -sp, cy * cp)
    }

    /// What the figures need to draw the player for a picture from their own eyes.
    pub fn own_eyes(&self) -> Option<oc_figures::wants::Own> {
        let own = self.eye.own?;
        let look = own.seat.unwrap_or_else(|| Quat::from_rotation_y(self.eye.facing()) * Quat::from_rotation_x(self.eye.pitch));
        Some(oc_figures::wants::Own { eye: self.eye.place, look, room: own.room, wheel: own.wheel })
    }
}

/// Two wishes core answers itself: on to noon, dusk or midnight, and back to the street.
fn switches(
    pressed: Res<Pressed>,
    game: Res<Game>,
    clock: Res<Clock>,
    crafts: Query<&OffRoad>,
    (people, police): (Query<(&Act, Has<Dead>)>, Option<Res<PlayerHeld>>),
    mut sky: MessageWriter<SkyOrder>,
    mut notice: MessageWriter<Notice>,
    mut teleport: MessageWriter<Teleport>,
) {
    if !game.ready || pressed.focus != Focus::Game {
        return;
    }
    if pressed.now(Action::NextHour) {
        let next = HOURS.iter().find(|h| h.0 > clock.hour + 0.1).unwrap_or(&HOURS[0]);
        sky.write(SkyOrder { hour: Some(next.0), weather: None, seconds: 0.0 });
        notice.write(Notice { text: next.1.into(), big: false, answer: true });
    }
    // It is no way out of an arrest or of the hospital.
    let kept = police.is_some_and(|p| p.by.is_some() || p.hands_up)
        || people.get(game.me).is_ok_and(|(act, dead)| dead || matches!(act, Act::HandsUp | Act::Cuffed));
    if pressed.now(Action::Unstick) && !kept {
        let p = game.focus();
        if let Some((at, yaw)) = game.nearest_lane(Vec2::new(p.x, p.z)) {
            // No boat or horse is put on a street: its skipper goes there alone.
            let boat = |car: &Entity| crafts.get(*car).is_ok_and(|kind| matches!(kind, OffRoad::Boat | OffRoad::Horse));
            teleport.write(Teleport {
                who: game.at_wheel.filter(|car| game.ride.is_none() && !boat(car)).unwrap_or(game.me),
                at: Vec3::new(at.x, 0.0, at.y),
                yaw,
            });
            notice.write(Notice { text: "BACK ON THE STREET".into(), big: false, answer: true });
        }
    }
}
pub const HOURS: [(f32, &str); 3] = [(13.0, "DAY"), (18.1, "DUSK"), (23.0, "NIGHT")];

/// Every model that stands or drives in the game, in the order of the skins.
pub fn read_fleet(assets: &Path) -> Result<Vec<Model>, String> {
    let cars = CARS.iter().map(|id| Model::read(&car_file(assets, id, "json")));
    let bikes = BIKES.iter().map(|id| ride::read(&car_file(assets, id, "json")));
    let army = ARMY.iter().map(|id| Model::read(&car_file(assets, id, "json")));
    let transit = TRANSIT.iter().map(|id| Model::read(&car_file(assets, id, "json")));
    let bicycles = BICYCLES.iter().map(|id| ride::read(&car_file(assets, id, "json")));
    cars.chain(bikes).chain(army).chain(transit).chain(bicycles).collect()
}

/// Reads the car models and starts loading the city. Everything that can be missing is reported here.
pub fn open(assets: &Path, bare: bool) -> Result<(Fleet, Loader), String> {
    Ok((Fleet { models: Arc::new(read_fleet(assets)?) }, load_in_background(city_folder(assets)?, bare)))
}

/// Loading and the player's own state, with or without a picture.
pub struct GamePlugin {
    pub assets: PathBuf,
    /// Nothing will be drawn.
    pub bare: bool,
}

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        let (assets, bare) = (self.assets.clone(), self.bare);
        let start = move |mut commands: Commands, mut exit: MessageWriter<AppExit>| match open(&assets, bare) {
            Ok((fleet, loader)) => {
                commands.insert_resource(Game::new(fleet.models.clone()));
                commands.insert_resource(fleet);
                commands.insert_resource(loader);
            }
            Err(e) => {
                error!("{e}");
                exit.write(AppExit::error());
            }
        };
        app.init_resource::<Arrived>().add_systems(PreStartup, start).add_systems(
            Update,
            (
                load.run_if(resource_exists::<Loader>).before(oc_contract::Phase::Input),
                switches.after(oc_contract::Phase::Input).before(crate::core::Between::Begin),
            )
                .run_if(resource_exists::<Game>),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn only_the_phone_looks_up_steeply() {
        let mut eye = Game::new(Arc::default()).eye;
        let turned = |eye: &mut Eye, up: f32, in_car: bool, flies: bool| {
            eye.turn(Vec2::Y * up, in_car, flies, 0.1);
            eye.pitch
        };
        let usual = [(9.0, false, false), (-9.0, false, false), (9.0, true, false), (9.0, false, true)];
        let all = |eye: &mut Eye| usual.map(|(up, in_car, flies)| turned(eye, up, in_car, flies));
        // On foot and in a car one looks up 80 degrees, which reaches a helicopter overhead.
        assert_eq!(all(&mut eye), [-SKY, 0.95, -SKY, -0.7]);
        assert!((SKY.to_degrees() - 80.0).abs() < 0.1);
        eye.hold_phone(true);
        let steep = all(&mut eye);
        assert!((steep[0].to_degrees() + 75.0).abs() < 0.1, "{steep:?}");
        assert_eq!(steep[1..], [0.95, -SKY, -0.7]);
        turned(&mut eye, 9.0, false, false);
        assert_eq!(eye.behind_pitch(), -PHONE_UP);
        eye.hold_phone(false);
        assert_eq!((eye.pitch, turned(&mut eye, 9.0, false, false)), (-oc_camera::pose::STEEPEST, -SKY));
    }

    #[test]
    fn the_camera_behind_the_player_stays_over_the_ground_when_looking_up_steeply() {
        for aiming in [false, true] {
            let mut game = Game::new(Arc::default());
            game.solids = Arc::new(oc_city::collide::World::from_boxes(Vec::new()));
            game.eye.pitch = -SKY;
            (0..30).for_each(|_| game.look(0.1, 0.0, aiming, None));
            let place = game.eye.place;
            assert!(place.y >= 0.0, "aiming {aiming}: the camera is {place} under the ground");
            // It has come closer and lower, not through the player: the head stays out of the picture.
            let head = game.walker.position + Vec3::Y * 1.52;
            assert!(place.distance(head) > 0.3, "aiming {aiming}: the camera is in the player at {place}");
        }
    }

    #[test]
    fn looking_up_from_a_vehicle_turns_the_camera_and_leaves_it_behind_the_vehicle() {
        let look = |pitch: f32| {
            let mut game = Game::new(Arc::default());
            game.solids = Arc::new(oc_city::collide::World::from_boxes(Vec::new()));
            game.ride = Some(Ride { at: Vec3::ZERO, yaw: 0.0, velocity: Vec3::ZERO, up: 1.6, back: 5.0 });
            (0..30).for_each(|_| {
                (game.eye.pitch, game.eye.idle) = (pitch, 0.0);
                game.look(0.1, 0.0, false, None);
            });
            (game.eye.place, game.forward().y.asin())
        };
        let (level, steep) = (look(-RIDE_UP), look(-SKY));
        assert!(level.0.distance(steep.0) < 1e-3, "{} and {}", level.0, steep.0);
        assert!(steep.0.y > 1.0, "the camera is down at {}", steep.0);
        assert!((steep.1 - SKY).abs() < 1e-3, "it looks up {}", steep.1);
    }

    #[test]
    fn the_camera_behind_the_player_does_not_follow_the_phone_up() {
        let place = |phone: bool, pitch: f32| {
            let mut game = Game::new(Arc::default());
            game.solids = Arc::new(oc_city::collide::World::from_boxes(Vec::new()));
            game.eye.hold_phone(phone);
            game.eye.pitch = pitch;
            (0..10).for_each(|_| game.look(0.1, 0.0, false, None));
            game.eye.place
        };
        assert_eq!(place(true, -1.3), place(false, -0.6));
        assert_eq!(place(true, 0.3), place(false, 0.3));
    }

    #[test]
    fn nearest_lane_skips_a_kerb_on_a_built_plot() {
        let mut game = Game::new(Arc::default());
        game.places.parking = vec![(Vec2::ZERO, Vec2::new(0.0, 50.0)), (Vec2::new(0.0, 60.0), Vec2::new(0.0, 110.0))];
        let near = |game: &Game| game.nearest_lane(Vec2::new(3.0, 25.0)).map(|(at, _)| at);
        let first = near(&game).expect("the kerb of the first run is the nearest place");
        assert!(first.y < 50.0, "the nearest is the first run, at {first}");
        game.held = oc_contract::Cleared(vec![[-5.0, -5.0, 5.0, 55.0]]);
        let second = near(&game).expect("the second run is still a place");
        assert!(second.y > 55.0, "a kerb on a built plot is no place: the second run is taken, at {second}");
        game.places.parking = vec![(Vec2::ZERO, Vec2::new(0.0, 50.0))];
        assert_eq!(near(&game), None, "with only held kerbs there is no place to stop");
    }

    #[test]
    fn the_key_back_to_the_street_leaves_a_boat_where_it_is() {
        let mut app = App::new();
        app.add_message::<SkyOrder>().add_message::<Notice>().add_message::<Teleport>();
        app.insert_resource(Pressed { just: vec![Action::Unstick], ..default() }).init_resource::<Clock>();
        let [me, car, boat] = [(); 3].map(|()| app.world_mut().spawn_empty().id());
        app.world_mut().entity_mut(boat).insert(OffRoad::Boat);
        let mut game = Game::new(Arc::default());
        (game.ready, game.me) = (true, me);
        game.places.parking.push((Vec2::ZERO, Vec2::new(0.0, 50.0)));
        app.insert_resource(game);
        for (at_wheel, goes) in [(None, me), (Some(car), car), (Some(boat), me)] {
            app.world_mut().resource_mut::<Game>().at_wheel = at_wheel;
            app.world_mut().run_system_once(switches).unwrap();
            let sent: Vec<Entity> = app.world_mut().resource_mut::<Messages<Teleport>>().drain().map(|t| t.who).collect();
            assert_eq!(sent, [goes]);
        }
        for held in ["hands up", "cuffed", "dead", "officer"] {
            let mut hero = app.world_mut().entity_mut(me);
            hero.remove::<Dead>().insert(Act::Move);
            match held {
                "hands up" => _ = hero.insert(Act::HandsUp),
                "cuffed" => _ = hero.insert(Act::Cuffed),
                "dead" => _ = hero.insert(Dead { since: 0.0, by: None }),
                _ => app.insert_resource(PlayerHeld { by: Some(car), hands_up: false }).update(),
            }
            app.world_mut().run_system_once(switches).unwrap();
            assert_eq!(app.world_mut().resource_mut::<Messages<Teleport>>().drain().count(), 0, "{held}");
        }
    }

    /// A game that waits for a loader whose other end is in the test's hand.
    fn waiting(bare: bool) -> (App, mpsc::Sender<Loaded>) {
        let (send, from) = mpsc::channel();
        let loader = Loader {
            from: Mutex::new(from),
            others: Mutex::new(mpsc::channel().1),
            folder: PathBuf::new(),
            bare,
            town: None,
            places: Places::default(),
            waiting: Vec::new(),
            parts: 0,
            baked: bare,
            done: false,
            started: oc_platform::time::Instant::now(),
            built: None,
            seconds: 0.0,
            triangles: 0,
            chunks: 0,
            error: None,
        };
        let mut app = App::new();
        app.insert_resource(loader).insert_resource(Game::new(Arc::default())).init_resource::<Arrived>().add_systems(Update, load);
        (app, send)
    }
    fn city() -> Loaded {
        Loaded::City { city: Arc::default(), solids: Box::default(), places: Places { tiles: 2, ..default() } }
    }

    #[test]
    fn loading_threads_that_die_end_the_game_and_not_only_the_loading() {
        let (mut app, send) = waiting(false);
        send.send(city()).unwrap();
        send.send(Loaded::Chunks(0, Vec::new())).unwrap();
        app.update();
        assert!(app.should_exit().is_none(), "the others are still at work");
        drop(send);
        app.update();
        assert!(app.should_exit().is_some_and(|e| e.is_error()));
        let loader = app.world().resource::<Loader>();
        assert!(loader.error.is_some() && !loader.done);
    }

    #[test]
    fn threads_that_sent_everything_may_go() {
        let (mut app, send) = waiting(true);
        send.send(city()).unwrap();
        drop(send);
        app.update();
        assert!(app.should_exit().is_none());
        assert!(app.world().resource::<Loader>().done && app.world().contains_resource::<Town>());
    }

    #[test]
    fn the_town_opens_when_the_card_can_draw_it() {
        let (mut app, send) = waiting(false);
        let shaders = Shaders::default();
        app.insert_resource(shaders.clone());
        send.send(city()).unwrap();
        (0..2).for_each(|_| send.send(Loaded::Chunks(0, Vec::new())).unwrap());
        app.world_mut().resource_mut::<Loader>().baked = true;
        drop(send);
        for left in [5, 3, 0, 0] {
            crate::warm::tests::picture(&shaders, left);
            app.update();
            let loader = app.world().resource::<Loader>();
            assert!(loader.built.is_some() && !loader.done && !app.world().contains_resource::<Town>(), "{left} left");
            assert!(app.should_exit().is_none(), "the loading threads are gone, but they left nothing out");
        }
        crate::warm::tests::picture(&shaders, 0);
        app.update();
        assert!(app.world().resource::<Loader>().done && app.world().contains_resource::<Town>());
    }

    #[test]
    fn a_card_that_never_gets_ready_does_not_stop_the_game() {
        let (mut app, send) = waiting(false);
        app.init_resource::<Shaders>();
        send.send(city()).unwrap();
        (0..2).for_each(|_| send.send(Loaded::Chunks(0, Vec::new())).unwrap());
        app.world_mut().resource_mut::<Loader>().baked = true;
        app.update();
        assert!(!app.world().resource::<Loader>().done);
        // As if the city had been there an hour ago.
        app.world_mut().resource_mut::<Loader>().built = Some(-3600.0);
        app.update();
        assert!(app.world().resource::<Loader>().done && app.world().contains_resource::<Town>());
    }

    #[test]
    fn one_key_goes_through_the_views() {
        let mut eye = Game::new(Arc::default()).eye;
        let mut five = |seated: bool, bonnet: bool| [(); 5].map(|()| eye.next_view(seated, bonnet, false));
        assert_eq!(five(false, false), ["WIDE VIEW", "FIRST PERSON", "CLOSE VIEW", "NORMAL VIEW", "WIDE VIEW"]);
        assert_eq!(five(true, true), ["WIDE VIEW", "VIEW OVER THE BONNET", "FIRST PERSON", "CLOSE VIEW", "NORMAL VIEW"]);
        assert_eq!(five(true, false), ["WIDE VIEW", "FIRST PERSON", "CLOSE VIEW", "NORMAL VIEW", "WIDE VIEW"], "a boat has no bonnet");
        assert_eq!((eye.on_foot, eye.in_car), (2, 2), "each for itself");
    }

    /// Somebody at (3, -2) who looks out of their own eyes along +z, among these boxes.
    fn looks_out(boxes: Vec<oc_city::collide::Obb>) -> Game {
        let mut game = Game::new(Arc::default());
        game.solids = Arc::new(Solids::from_boxes(boxes));
        game.walker = Walker::new(Vec3::new(3.0, 0.0, -2.0), 0.0);
        (game.eye.on_foot, game.eye.yaw, game.eye.pitch) = (OWN_ON_FOOT, 0.0, 0.0);
        game
    }
    fn settle(game: &mut Game, aiming: bool) {
        for _ in 0..90 {
            game.look(1.0 / 60.0, 0.0, aiming, None);
        }
    }

    #[test]
    fn own_eyes_are_in_the_head_and_never_in_a_ceiling() {
        use oc_city::collide::{Kind, Obb};
        let mut game = looks_out(Vec::new());
        settle(&mut game, false);
        let eye = game.eye.place;
        assert!(eye.distance(Vec3::new(3.0, EYES, -2.0)) < 0.1, "{eye}");
        assert!(game.forward().z > 0.99 && game.eye.own.is_some_and(|o| o.seat.is_none() && o.room > REACH - 0.01));
        assert_eq!(game.own_eyes().map(|o| o.eye), Some(eye), "the figures get the same");
        game.head.crouch = 1.0;
        settle(&mut game, false);
        assert!((eye.y - game.eye.place.y - CROUCHED).abs() < 0.02, "{}", game.eye.place);

        let mut low = looks_out(vec![Obb::new(Vec3::new(3.0, 1.7, -2.0), Vec3::new(4.0, 0.4, 4.0), 0.0, 0.0, Kind::Solid)]);
        settle(&mut low, false);
        assert!(low.eye.place.y < 1.45, "{}", low.eye.place);
        // As near to a wall as somebody can stand, the eye is before it, and what they hold has that much room.
        let face = -2.0 + crate::player::RADIUS;
        let mut near = looks_out(vec![Obb::new(Vec3::new(3.0, 2.0, face + 0.2), Vec3::new(8.0, 4.0, 0.4), 0.0, 0.0, Kind::Solid)]);
        settle(&mut near, false);
        let room = near.eye.own.unwrap().room;
        assert!(near.eye.place.z < face - 0.1 && (0.1..0.35).contains(&room), "{} {room}", near.eye.place);
    }

    #[test]
    fn whatever_has_a_view_of_its_own_gives_it_back() {
        let mut game = looks_out(Vec::new());
        let own = |game: &mut Game, aiming: bool| {
            settle(game, aiming);
            game.eye.own.is_some()
        };
        assert!(own(&mut game, false) && own(&mut game, true), "the usual aim is from there too");
        game.eye.scope = Some(13.0);
        assert!(own(&mut game, false) && !own(&mut game, true), "the glass on a gun");
        game.eye.scope = None;
        game.eye.hold_phone(true);
        assert!(!own(&mut game, false));
        game.eye.hold_phone(false);
        assert!(own(&mut game, false));
        game.head.kept = true;
        assert!(!own(&mut game, false) && game.eye.place.distance(game.walker.position) > 2.0, "{}", game.eye.place);
        game.head.kept = false;
        assert!(own(&mut game, false));
        let over = Some(CoverView { normal: Vec2::NEG_Y, low: true, out: 1.0, towards: Vec2::X, round: false });
        game.look(1.0 / 60.0, 0.0, true, over);
        assert!(game.eye.own.is_none());
        game.eye.on_foot = 0;
        assert!(!own(&mut game, false));
    }

    #[test]
    fn a_seat_carries_the_eyes_round_and_leans_them() {
        let mut game = looks_out(Vec::new());
        game.eye.in_car = OWN_IN_CAR;
        let seat = |yaw: f32, roll: f32| {
            let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll);
            Some(SeatEye { at: Vec3::new(8.0, 1.2, 4.0), turn, leans: 1.0, wheel: None })
        };
        game.head.seat = seat(0.0, 0.0);
        settle(&mut game, false);
        assert!(game.eye.place == Vec3::new(8.0, 1.2, 4.0) && game.eye_transform().forward().z > 0.99);
        // The seat turns to the left, which is +x, and the look goes with it.
        game.head.seat = seat(0.5, 0.0);
        game.look(1.0 / 60.0, 0.0, false, None);
        assert!((game.eye.yaw - 0.5).abs() < 0.05 && (game.forward().x - 0.5f32.sin()).abs() < 0.05, "{}", game.eye.yaw);
        game.head.seat = seat(0.5, 0.2);
        game.look(1.0 / 60.0, 0.0, false, None);
        let leans = game.eye_transform().up().angle_between(Vec3::Y);
        assert!((leans - 0.2).abs() < 0.01, "{leans}");
        // Nobody turns their head right round.
        game.eye.turn(Vec2::new(-9.0, -9.0), true, false, 0.01);
        game.look(1.0 / 60.0, 0.0, false, None);
        assert!((game.eye.yaw - 0.5 - ROUND).abs() < 0.01 && game.eye.pitch <= OWN_SEAT.1, "{}", game.eye.yaw);
    }

    #[test]
    fn behind_the_glass_the_camera_is_at_the_eye() {
        let mut game = Game::new(Arc::default());
        game.solids = Arc::new(Solids::from_boxes(Vec::new()));
        game.walker = Walker::new(Vec3::new(3.0, 0.0, -2.0), 0.0);
        let eye = Vec3::new(3.0, 1.6, -2.0);
        let mut look = |scope: Option<f32>, aiming: bool| {
            game.eye.scope = scope;
            for _ in 0..90 {
                game.look(1.0 / 60.0, 0.0, aiming, None);
            }
            (game.eye.place.distance(eye), game.eye.fov.to_degrees())
        };
        let (far, wide) = look(None, true);
        assert!(far > 1.2 && wide > 45.0, "over the shoulder: {far} m, {wide} degrees");
        let (far, narrow) = look(Some(13.0), true);
        assert!(far < 0.05 && (12.9..13.5).contains(&narrow), "{far} m, {narrow} degrees");
        assert!(look(None, false).0 > 2.5, "and back again");
    }
}
