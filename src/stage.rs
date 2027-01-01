//! Everything on the screen that core draws: the small picture and the plate it lies on, the city, the cars. People, sky and the
//! HUD come from their own systems and meet here. Nothing here changes the rules.

use crate::{
    cab,
    car::Car,
    citymesh,
    core::{Built, Fleet},
    game::{ARMY, Arrived, Game, Loader, car_file},
    join::{
        army,
        copter::{self, AIRCRAFT},
        doors::DoorsPlugin,
        rooms::RoomsPlugin,
        shapes::ShapesPlugin,
        solids::Dark,
        tuned,
    },
    look::*,
    stream::{CrownPart, GroundLight, Stream, forget_cleared, light_ground, reach, stream},
    warm::{Shaders, Warm, WarmPlugin},
    window_check::FreeMouse,
};
use bevy::{
    camera::RenderTarget,
    camera::primitives::Aabb,
    camera::visibility::{NoAutoAabb, NoFrustumCulling},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::ImageSampler,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    mesh::MeshTag,
    prelude::*,
    render::render_resource::TextureFormat,
    sprite_render::{Material2dPlugin, MeshMaterial2d},
    window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowFocused, WindowMode},
};
use oc_air::wants::{AirMesh, Skins};
use oc_contract::{Body, Cast, Clock, Filming, Focus, Phase, Player, Pressed, Seated, Vehicle, View};
use oc_figures::wants::FigureMesh;
use oc_hideouts::wants::Lamps;
use oc_hud::{
    settings::{PICTURES, TEXTS},
    wants::{HudPicture, Loading, Settings},
};
use oc_police::wants::Helicopter;
use oc_sky::{look::ROWS, wants as sky};
use oc_vehicles::{bike::Bike, damage::Damage, dent::dent};
use oc_water::{
    plugin::{Craft, Water, Yard},
    wants::{Shine, lanterns_burn},
};
use std::path::PathBuf;

/// Wheels turn only this near the camera, and dents show.
const WHEELS: f32 = 70.0;
/// Wheels larger than this are most of what is seen of a tractor: rounder, and drawn three times as far.
const LARGE: f32 = 0.6;
/// From this level of the street lamps on, driven cars have their lights on.
const DARK: f32 = 0.35;

/// Where the finished picture goes: the window, or an image in the smoke run.
#[derive(Resource, Clone)]
pub struct Output {
    pub size: UVec2,
    pub image: Option<Handle<Image>>,
}

#[derive(Resource, Default)]
pub struct Stage {
    pub retro: Handle<Retro>,
    /// The same, but blended: see [`Sheer`].
    pub blended: Handle<Retro>,
    scene: Handle<Image>,
    /// The plate with outlines.
    lines: Handle<Lines>,
    built: (UVec2, usize, usize),
    /// The plate with outlines is the one that is seen, and with what `focus`.
    lined: Option<Vec4>,
    pub picture: UVec2,
    pub scale: u32,
}

impl Stage {
    /// The small picture of the city, without the HUD. Another one after the picture's size has changed.
    pub fn scene(&self) -> Handle<Image> {
        self.scene.clone()
    }
}

#[derive(Component)]
pub struct SceneCamera;
#[derive(Component)]
struct ScenePlate;
/// Lies there instead while outlines are on or something is blurred.
#[derive(Component)]
struct LinePlate;
#[derive(Component)]
struct HudPlate;
/// A piece of the city that is drawn while the camera is near enough.
#[derive(Component)]
pub struct Patch {
    pub centre: Vec2,
    /// Only seen from the street in front of it.
    pub detail: bool,
    /// Broken just now.
    pub gone: bool,
}

/// The pieces a car is drawn from, as its children.
#[derive(Component)]
pub struct CarParts {
    pub body: Entity,
    /// Four wheels; of a bike the fork, then the front and the rear wheel, and the cranks, the pedals and the stand if it has any.
    pub(crate) wheels: Vec<Entity>,
    pub(crate) blob: Entity,
    /// The version of the damage the body shows.
    pub(crate) worn: u32,
}
#[derive(Component)]
pub(crate) struct Piece;
/// On a car whose body is drawn with openings by [`crate::join::bodywork`]; its dents are looked after there.
#[derive(Component)]
pub(crate) struct CutOpen;

/// On what shines in the air and on what one sees through: the card blends it where the picture may cost that, see [`thin`].
/// It is kept beside the tables: with one more table of meshes Bevy starts more tasks in every frame to look through them.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct Sheer;

/// What an entity needs to be drawn with the game's one material.
pub type Drawn = (Mesh3d, MeshMaterial3d<Retro>, Aabb, NoAutoAabb);

#[derive(Resource)]
pub(crate) struct Pieces {
    pub(crate) bodies: Vec<Drawn>,
    /// Right and left in front, then the same behind; of a bike the fork, both wheels, the cranks, the pedals and the stand.
    pub(crate) wheels: Vec<Vec<Drawn>>,
    blob: Drawn,
}

impl Pieces {
    /// The wheel number `k` of a car as the works made it.
    pub(crate) fn wheel(&self, built: usize, k: usize, left: bool) -> &Drawn {
        &self.wheels[built][(k >= 2) as usize * 2 + left as usize]
    }

    fn of(models: &[crate::car::Model], mut add: impl FnMut((Mesh, Aabb)) -> Drawn) -> Pieces {
        Pieces {
            bodies: models.iter().enumerate().map(|(i, m)| add(car_mesh(&m.vertices, i, &m.id))).collect(),
            wheels: (models.iter().enumerate())
                .map(|(i, m)| match &m.bike {
                    Some(b) => {
                        [&b.front, &b.wheels[0], &b.wheels[1]].into_iter().chain(&b.cranks).map(|v| add(car_mesh(v, i, ""))).collect()
                    }
                    None => {
                        let army = ARMY.contains(&m.id.as_str());
                        let mut pair = |k: usize| [-1.0, 1.0].map(|side| add(wheel_mesh(m.radius(k), side, army)));
                        let front = pair(0);
                        let rear = if m.radius(0) == m.radius(2) { front.clone() } else { pair(2) };
                        front.into_iter().chain(rear).collect()
                    }
                })
                .collect(),
            blob: add(blob_mesh()),
        }
    }
}

/// Draws the cars of a test, without a window or a picture.
#[cfg(test)]
pub(crate) fn draw_cars(app: &mut App) {
    // In the game bevy's plugin for visibility does this.
    app.register_required_components::<Mesh3d, Visibility>();
    let models = app.world().resource::<Fleet>().models.clone();
    let mut meshes = Assets::<Mesh>::default();
    let add = |(mesh, bounds): (Mesh, Aabb)| (Mesh3d(meshes.add(mesh)), MeshMaterial3d(Handle::default()), bounds, NoAutoAabb);
    let pieces = Pieces::of(&models, add);
    app.insert_resource(Stage { picture: UVec2::new(320, 180), scale: 4, ..default() })
        .insert_resource(pieces)
        .insert_resource(meshes)
        .init_resource::<sky::Light>()
        .add_systems(Update, (dress_cars, dent_cars, tuned::dress, show_cars).chain().in_set(Phase::Show));
}

fn blank(size: UVec2, format: TextureFormat) -> Image {
    let mut image = Image::new_target_texture(size.x, size.y, format, None);
    image.sampler = ImageSampler::nearest();
    image
}

pub(crate) fn car_mesh(vertices: &[[f32; 8]], skin: usize, model: &str) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let paint = Paint { colour: [255; 3], code: CAR, layer: Layer::Cars as u8 + skin as u8, stuck: false };
    // Faces that meet at less than 40 degrees shine as one panel and not as folded paper: at each corner they share the mean of their
    // normals, in which large ones count more.
    let at = |c: &[f32; 8]| Vec3::new(c[0], c[1], c[2]);
    let place = |c: &[f32; 8]| (at(c) * 500.0).round().as_ivec3().to_array();
    let faces: Vec<Vec3> = vertices.chunks_exact(3).map(|t| (at(&t[1]) - at(&t[0])).cross(at(&t[2]) - at(&t[0]))).collect();
    let mut met: Vec<([i32; 3], usize)> = vertices[..faces.len() * 3].iter().enumerate().map(|(i, c)| (place(c), i / 3)).collect();
    met.sort_unstable();
    for (t, face) in vertices.chunks_exact(3).zip(&faces) {
        let own = face.normalize_or(Vec3::Y);
        let normal = |c: &[f32; 8]| {
            let here = place(c);
            let all = met[met.partition_point(|m| m.0 < here)..].iter().take_while(|m| m.0 == here).map(|m| faces[m.1]);
            all.filter(|n| n.normalize_or_zero().dot(own) > 0.766).sum::<Vec3>().normalize_or(own)
        };
        b.rounded([0, 1, 2].map(|i| (at(&t[i]), normal(&t[i]), Vec2::new(t[i][6], t[i][7]))), paint);
    }
    tuned::parcel_van(&mut b, vertices, model);
    b.finish()
}

/// Half the width of a tyre: lorries have broad ones, and a tractor's have to fit under its mudguards.
pub(crate) fn tyre_half(radius: f32) -> f32 {
    (radius * 0.5 - 0.1).clamp(0.105, 0.19)
}

fn wheel_mesh(radius: f32, outward: f32, army: bool) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let half = tyre_half(radius);
    let tyre = Paint::new(0x232428, Layer::Plain);
    // The army has painted steel, others have spokes.
    let (rim, dark) = if army { (0x5c6344, 0x525a3d) } else { (0xb4b8bc, 0x4a4d52) };
    let code = if army { PLAIN } else { METAL };
    let (rim, dark) = (Paint::new(rim, Layer::Plain).code(code), Paint::new(dark, Layer::Plain).code(code));
    let sides = if radius > LARGE { 16 } else { 10 };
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

/// The skins in the texture array after the paintings, in order of their layers: the fleet, the aircraft and the army's helicopter. Each
/// one is a layer, so there are `Layer::Cars` plus this many layers, and they must stay under 128 (layers are kept in seven bits).
pub fn skin_files(assets: &std::path::Path, models: &[crate::car::Model]) -> Vec<PathBuf> {
    let cars = models.iter().map(|m| car_file(assets, &m.id, "png"));
    cars.chain(AIRCRAFT.map(|id| assets.join(format!("aircraft/{id}.png")))).chain([assets.join("army/army_heli.png")]).collect()
}

fn setup(
    mut commands: Commands,
    at: Res<AssetsAt>,
    output: Res<Output>,
    fleet: Res<Fleet>,
    hud: Res<HudPicture>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut materials, mut lines): (ResMut<Assets<Retro>>, ResMut<Assets<Lines>>),
    mut exit: MessageWriter<AppExit>,
) {
    let skin_data = match skin_files(&at.0, &fleet.models).iter().map(|f| read_skin(f)).collect::<Result<Vec<_>, _>>() {
        Ok(all) => all,
        Err(e) => {
            error!("{e}");
            exit.write(AppExit::error());
            return;
        }
    };
    let hard = Retro {
        skins: images.add(skins(&skin_data)),
        baked: images.add(citymesh::bake_image(vec![0; 2 * 4 * 4], 4)),
        neon: images.add(citymesh::bake_image(vec![0; 4 * 4 * 4], 4)),
        roofs: images.add(citymesh::bake_image([0, 255].repeat(4 * 4), 4)),
        soft: false,
        low: false,
    };
    // What is blended is a program of its own, and so is Low: they are built while the city loads, for the quality may change at any time.
    let blended = materials.add(Retro { soft: true, ..hard.clone() });
    let programs = [blended.clone(), materials.add(hard.clone()), materials.add(Retro { low: Retro::plain(0), ..hard.clone() })];
    let light = meshes.add(citymesh::lamp_light(&[Vec3::ZERO]).0);
    commands.spawn_batch(programs.map(|program| (Mesh3d(light.clone()), MeshMaterial3d(program), NoFrustumCulling, Warm)));
    let retro = materials.add(hard);
    let plate_mesh = Mesh2d(meshes.add(Rectangle::new(1.0, 1.0)));
    let mut add = |(mesh, bounds): (Mesh, Aabb)| (Mesh3d(meshes.add(mesh)), MeshMaterial3d(retro.clone()), bounds, NoAutoAabb);

    // The land and water beyond the city.
    commands.spawn((add(citymesh::surroundings()), NoFrustumCulling));

    let models = &fleet.models;
    match copter::read(&at.0, models.len(), &mut add) {
        Ok(copter) => commands.insert_resource(copter),
        Err(e) => {
            error!("{e}");
            exit.write(AppExit::error());
        }
    }
    commands.insert_resource(Skins { first: Layer::Cars as u8 + models.len() as u8 });
    match army::read(&at.0, models, models.len() + AIRCRAFT.len(), &mut add) {
        Ok(army) => commands.insert_resource(army),
        Err(e) => {
            error!("{e}");
            exit.write(AppExit::error());
        }
    }
    commands.insert_resource(Pieces::of(models, add));

    // The picture is drawn small, then laid on the screen by a second camera with the HUD over it.
    let scene = images.add(blank(UVec2::new(320, 180), TextureFormat::Rgba8UnormSrgb));
    commands.spawn((
        Camera3d::default(),
        Camera { order: -1, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
        RenderTarget::Image(scene.clone().into()),
        Projection::Perspective(PerspectiveProjection { near: 0.08, far: 4000.0, ..default() }),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        SceneCamera,
    ));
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
    commands.spawn((Sprite::from_image(scene.clone()), Transform::from_xyz(0.0, 0.0, 0.0), Visibility::Inherited, ScenePlate));
    let lines = lines.add(Lines { scene: scene.clone(), focus: Vec4::ZERO });
    // Behind everything, until the town opens: the outlines may be switched on at any time.
    commands.spawn((plate_mesh.clone(), MeshMaterial2d(lines.clone()), Transform::from_xyz(0.0, 0.0, -1.0), Warm));
    commands.spawn((plate_mesh, MeshMaterial2d(lines.clone()), Transform::default(), Visibility::Hidden, LinePlate));
    commands.spawn((Sprite::from_image(hud.image.clone()), Transform::from_xyz(0.0, 0.0, 5.0), HudPlate));
    let (built, picture) = ((UVec2::ZERO, 9, 9), UVec2::new(320, 180));
    commands.insert_resource(Stage { retro, blended, scene, lines, built, lined: None, picture, scale: 4 });
}

/// Puts the finished parts of the city on the graphics card, a few a frame.
fn take_city(
    mut commands: Commands,
    mut loader: ResMut<Loader>,
    mut arrived: ResMut<Arrived>,
    (mut stream, mut light): (ResMut<Stream>, ResMut<GroundLight>),
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Retro>>,
) {
    if loader.done {
        return;
    }
    if let Some(pictures) = arrived.baked.take() {
        let [baked, neon, roofs] = pictures.map(|p| images.add(p));
        for of in [&stage.retro, &stage.blended] {
            if let Some(mut m) = materials.get_mut(of) {
                (m.baked, m.neon, m.roofs) = (baked.clone(), neon.clone(), roofs.clone());
            }
        }
        light.sets[0] = Some([baked, neon, roofs]);
        loader.baked = true;
    }
    let now = loader.waiting.len().min(40);
    let batch: Vec<_> = loader.waiting.drain(..now).collect();
    for (tile, chunk) in batch {
        loader.triangles += chunk.triangles;
        loader.chunks += 1;
        stream.take(&mut commands, &mut meshes, &stage, tile, chunk);
    }
}

/// So many frames of the game the loading screen still hides. In the first two everybody comes and is dressed; on a slow computer they
/// take a second and a tenth of one, and the picture stands still.
const SETTLES: u8 = 3;

/// The HUD shows its loading screen until everything is on the graphics card. The last part is for the shaders.
fn show_loading(game: Res<Game>, loader: Res<Loader>, shaders: Option<Res<Shaders>>, mut loading: ResMut<Loading>, mut frames: Local<u8>) {
    let now = match (loader.built, shaders) {
        _ if game.ready => shown(&mut frames),
        (Some(_), Some(shaders)) => 0.95 + 0.04 * shaders.part(),
        _ => (loader.percent() as f32 / 100.0).min(0.99),
    };
    if loading.0 != now {
        loading.0 = now;
    }
}

/// How much of the loading is done, once a frame when the game is there already.
fn shown(frames: &mut u8) -> f32 {
    *frames = frames.saturating_add(1);
    if *frames > SETTLES { 1.0 } else { 0.99 }
}

type Naked = (Or<(With<FigureMesh>, With<AirMesh>)>, Without<MeshMaterial3d<Retro>>);

/// The crowd and the player are two meshes that the figures fill; they and the aircraft wear the city's material.
fn clothe(mut commands: Commands, stage: Res<Stage>, figures: Query<(Entity, Option<&AirMesh>), Naked>) {
    for (e, air) in &figures {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
        if air.is_some_and(|a| a.sheer) {
            commands.entity(e).try_insert(Sheer);
        }
    }
}

/// Whether a crown is drawn: the bare one (`bare`) from the first moment of winter's fade, the leaf one until the fade is over. At rest
/// exactly one of the two is drawn; during the fade both are, and the shader dithers one into the other.
fn crown_shown(bare: bool, winter: f32) -> bool {
    if bare { winter > 0.0 } else { winter < 1.0 }
}

/// Whether a car has its lamps on. The player's own key turns round what the dark decides.
fn lit(vehicle: &Vehicle, players: bool, driven: bool, dark: bool) -> bool {
    if players { vehicle.lights != dark } else { vehicle.lights || driven && dark }
}

/// The lamps of the hideouts, of the places for fun, out in the wilds and in the zoo that the shader lights: the nearest ones, not
/// too far away.
fn nearest(lamps: &Lamps, fun: &oc_leisure::wants::Lamps, eye: Vec3, dark: bool) -> [Vec4; BULBS] {
    let fun = fun.0.iter().map(|(at, reach)| at.extend(*reach));
    let night = oc_wilds::lamps::near(eye).chain(oc_zoo::lamps::near(eye)).filter(|_| dark);
    let all = lamps.0.iter().map(|l| l.at.extend(l.reach)).chain(fun).chain(night);
    // One without a reach would end the shader's list.
    let mut near: Vec<(f32, Vec4)> = all.filter(|l| l.w > 0.0).map(|l| (l.truncate().distance(eye), l)).filter(|l| l.0 < 150.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut bulbs = [Vec4::ZERO; BULBS];
    for (to, from) in bulbs.iter_mut().zip(near) {
        *to = from.1;
    }
    bulbs
}

/// The light of the hour and the weather, the headlamps, and which pieces of the city are near enough.
fn show_world(
    game: Res<Game>,
    clock: Res<Clock>,
    fleet: Res<Fleet>,
    stage: Res<Stage>,
    (light, veil, mut shine): (Res<sky::Light>, Res<sky::Veil>, ResMut<Shine>),
    broken: Res<Dark>,
    lamps: (Res<Lamps>, Res<oc_leisure::wants::Lamps>),
    (settings, blur, ease): (Res<Settings>, Res<Blur>, Option<Res<oc_sky::plugin::SeasonEase>>),
    mut picture: ResMut<sky::Picture>,
    mut live: ResMut<Live>,
    mut camera: Single<(&mut Transform, &mut Projection), With<SceneCamera>>,
    cars: Query<&Vehicle>,
    helicopters: Query<&Helicopter>,
    (player, boats, yard): (Query<&Seated, With<Player>>, Query<(&Craft, &Body, &Vehicle)>, Option<Res<Yard>>),
    mut patches: Query<(&Patch, Option<&CrownPart>, &mut Visibility)>,
    mut logged_snap: Local<Option<f32>>,
) {
    let eye = game.eye_transform();
    *camera.0 = eye;
    if let Projection::Perspective(p) = &mut *camera.1 {
        p.fov = game.eye.fov;
    }

    let snap = if settings.calm { 0.0 } else { [0.0, 1.0, 0.4][settings.wobble.min(2)] };
    if *logged_snap != Some(snap) {
        debug!("wobble: the corners snap with strength {snap} (0 = off)");
        *logged_snap = Some(snap);
    }
    let size = stage.picture.as_vec2();
    picture.set_if_neq(sky::Picture {
        size,
        snap,
        dither: settings.dither,
        quality: settings.quality.min(2) as u8,
        outline: settings.outline,
        depth: blur.0.is_some(),
    });
    let mut rows = light.block();
    rows[2].w = clock.seconds as f32;
    rows[3].w = settings.dither as u8 as f32;
    let (from, to) = picture.haze(&light.look, eye.translation);
    (rows[5].w, rows[4].w) = (from, to);
    rows[6] = Vec4::new(size.x, size.y, snap, picture.detail());
    let dark = light.look.lamps > DARK;
    if let Some(v) = game.driving.map(|i| &game.vehicles[i])
        && cars.get(v.entity).is_ok_and(|vehicle| lit(vehicle, true, true, dark))
    {
        let turn = v.car.rotation();
        let nose = v.car.position + turn * Vec3::new(0.0, 0.7, fleet.models[v.model].z[1]);
        rows[7] = nose.extend(light.look.lamps.max(0.25));
        rows[8] = (turn * Vec3::new(0.0, -0.10, 1.0)).normalize().extend(0.0);
    }
    if let (Some(yard), Ok(seat)) = (yard, player.single())
        && let Ok((craft, body, vehicle)) = boats.get(seat.car)
        && lanterns_burn(vehicle, seat.seat == 0, dark)
    {
        let mut boat = craft.boat;
        (boat.at, boat.yaw) = (body.at, body.yaw);
        let turn = boat.turned();
        let bow = yard.0[craft.kind].model.lanterns()[3];
        rows[7] = (body.at + turn * (bow + Vec3::new(0.0, 0.45, 0.15))).extend(light.look.lamps.max(0.25));
        rows[8] = (turn * Vec3::new(0.0, -0.07, 1.0)).normalize().extend(0.0);
    }
    if let Some(h) = helicopters.iter().find(|h| h.lit) {
        // The last of the sky's spots of light is lent to the searchlight.
        let last = ROWS + 2 * (sky::SPOTS - 1);
        rows[last] = (h.beam + Vec3::Y * 2.5).extend(11.0);
        rows[last + 1] = Vec4::new(1.0, 1.0, 0.92, 0.0) * (0.25 + 1.3 * light.look.night);
    }
    picture.mark(&mut rows);
    // The water dims its own.
    let own = shine.rows.len();
    shine.rows.copy_from_slice(&rows[..own]);
    veil.over(&mut rows);
    let at = Vec2::new(eye.translation.x, eye.translation.z);
    // The rooms are written by their own system.
    live.look.rows = rows;
    live.dark = broken.nearest(at);
    live.bulbs = nearest(&lamps.0, &lamps.1, eye.translation, dark);
    // The crowns: the leaves go as the winter comes in, and the bare ones come with it; the shader dithers one into the other.
    let winter = ease.map_or(0.0, |e| e.0.shown().dress.bare);
    for (patch, crown, mut visible) in &mut patches {
        let reach = reach(patch.detail, picture.detail(), to);
        let mut want = !patch.gone && patch.centre.distance(at) < reach;
        if let Some(crown) = crown {
            want &= crown_shown(crown.0, winter);
        }
        visible.set_if_neq(if want { Visibility::Visible } else { Visibility::Hidden });
    }
}

/// Has the card blend what is sheer. Where it may not, that wears the very material of the city: one that were only equal to it would
/// make the card begin anew for it, and that is dear in Low.
fn thin(stage: Res<Stage>, picture: Res<sky::Picture>, mut all: Query<&mut MeshMaterial3d<Retro>, With<Sheer>>) {
    let wanted = if picture.blends() { &stage.blended } else { &stage.retro };
    for mut material in &mut all {
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

/// Low draws the city with a program of its own. A material that changes has all of the city chosen anew, so only when the quality does.
fn choose_program(stage: Res<Stage>, picture: Res<sky::Picture>, mut materials: ResMut<Assets<Retro>>) {
    let low = Retro::plain(picture.quality);
    if materials.get(&stage.retro).is_some_and(|m| m.low != low)
        && let Some(mut material) = materials.get_mut(&stage.retro)
    {
        material.low = low;
    }
}

/// Gives every new car its body, wheels and shadow.
fn dress_cars(mut commands: Commands, pieces: Res<Pieces>, fleet: Res<Fleet>, cars: Query<(Entity, &Built, &Vehicle), Without<CarParts>>) {
    for (entity, built, vehicle) in &cars {
        let model = &fleet.models[built.model];
        let mut piece = |drawn: &Drawn, tag: u32| commands.spawn((drawn.clone(), MeshTag::new(tag), Piece, ChildOf(entity))).id();
        let parts = CarParts {
            body: piece(&pieces.bodies[built.model], TAG_TINT | vehicle.paint),
            wheels: match &model.bike {
                Some(_) => pieces.wheels[built.model].iter().map(|p| piece(p, TAG_TINT | vehicle.paint)).collect(),
                None => (model.wheels.iter().enumerate())
                    .map(|(k, place)| piece(pieces.wheel(built.model, k, place[0] > 0.0), TAG_TINT | 0xffffff))
                    .collect(),
            },
            blob: piece(&pieces.blob, 0),
            worn: 0,
        };
        commands.entity(entity).try_insert(parts);
    }
}

/// Crumples the bodies that were hit, at most two a frame.
fn dent_cars(
    mut commands: Commands,
    view: Res<View>,
    fleet: Res<Fleet>,
    stage: Res<Stage>,
    pieces: Res<Pieces>,
    mut meshes: ResMut<Assets<Mesh>>,
    // Open ones are drawn by the bodywork's join, tuned ones by the workshop's, dents and all.
    mut cars: Query<(&Car, &Built, &Damage, &mut CarParts), (Without<CutOpen>, Without<tuned::Coated>)>,
) {
    let near = |c: &Car| c.position.distance_squared(view.eye) < WHEELS * WHEELS;
    for (_, built, damage, mut parts) in cars.iter_mut().filter(|(car, _, d, p)| d.version != p.worn && near(car)).take(2) {
        parts.worn = damage.version;
        let model = &fleet.models[built.model];
        let drawn = if damage.dents.is_empty() {
            pieces.bodies[built.model].clone()
        } else {
            let (mesh, bounds) = car_mesh(&dent(&model.vertices, &damage.dents, Vec3::from(model.size)), built.model, &model.id);
            (Mesh3d(meshes.add(mesh)), MeshMaterial3d(stage.retro.clone()), bounds, NoAutoAabb)
        };
        commands.entity(parts.body).try_insert(drawn);
    }
}

/// Paint under soot, 0 to 1.
pub(crate) fn sooty(paint: u32, soot: f32) -> u32 {
    let mix = |shift: u32| (((paint >> shift & 0xff) as f32 * (1.0 - soot) + 26.0 * soot) as u32) << shift;
    mix(16) | mix(8) | mix(0)
}

type CarDrawn = (
    Entity,
    Ref<'static, Car>,
    &'static Built,
    &'static Vehicle,
    Ref<'static, CarParts>,
    Option<&'static Damage>,
    Option<&'static Bike>,
    &'static mut Visibility,
    (tuned::Shown, Has<Cast>),
);
type PieceRow = (&'static mut Transform, &'static mut MeshTag, &'static mut Visibility);

pub(crate) fn show_cars(
    game: Res<Game>,
    view: Res<View>,
    fleet: Res<Fleet>,
    light: Res<sky::Light>,
    filming: Option<Res<Filming>>,
    mut cars: Query<CarDrawn, Without<Piece>>,
    mut pieces: Query<PieceRow, With<Piece>>,
) {
    let dark = light.look.lamps > DARK;
    let fog = light.look.haze(view.eye).1 + 10.0;
    let filming = filming.map_or_else(default, |f| *f);
    for (entity, car, built, vehicle, parts, damage, bike, mut visible, (fitted, cast)) in &mut cars {
        let distance = car.position.distance(view.eye);
        if distance > fog || filming.hides(cast) {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        visible.set_if_neq(Visibility::Inherited);
        let model = &fleet.models[built.model];
        let middle = (model.z[0] + model.z[1]) / 2.0;
        let driven = game.at_wheel == Some(entity) || vehicle.seats[0].is_some();
        let players = game.at_wheel == Some(entity);
        let broken = damage.is_some_and(|d| d.lamps == [true; 4]);
        let lamps = if lit(vehicle, players, driven, dark) && !broken && !car.tip.over() { TAG_LAMPS } else { 0 };
        let paint = tuned::paint(vehicle, fitted);
        let paint = damage.map_or(paint, |d| sooty(paint, d.soot()));
        let (shade, drop) = tuned::glass_and_drop(fitted);
        let brake = if driven && car.braking { TAG_BRAKE } else { 0 };
        let moved = car.is_changed() || parts.is_added();
        let (off, low) = tuned::settle(car.tip.offset(&model.hull), car.tip.angle, drop);
        if let (Some(bike), Some(shape)) = (bike, &model.bike) {
            let tags = TAG_TINT | paint & 0xff_ffff | lamps | brake;
            let level = Quat::from_rotation_y(-bike.yaw);
            let whole =
                Transform::from_translation(level * (bike.point(shape.spec, Vec3::ZERO) - bike.at)).with_rotation(level * bike.turned());
            let bars = Quat::from_axis_angle(shape.axis, bike.steer);
            let front = whole * Transform::from_translation(shape.through - bars * shape.through).with_rotation(bars);
            let wheel = |i: usize| Transform::from_translation(shape.axles[i]).with_rotation(Quat::from_rotation_x(bike.turn[i]));
            let places = [whole, front, front * wheel(0), whole * wheel(1)];
            // The cranks turn with the chain; the pedals stay level; the stand is out while nobody is on.
            let stands = bike.fall.is_none() && bike.foot_down && !players && vehicle.seats[0].is_none();
            let stand = if stands { Quat::IDENTITY } else { Quat::from_rotation_y(0.36) * Quat::from_rotation_x(1.5) };
            let turning = shape.spec.legs.as_ref().map(|legs| {
                let [left, right] = bike.pedals(legs).map(|p| whole * Transform::from_translation(p));
                let cranks = Transform::from_translation(legs.crank).with_rotation(Quat::from_rotation_x(bike.crank));
                let stand = Transform::from_translation(legs.stand).with_rotation(stand);
                [whole * cranks, left, right, whole * stand]
            });
            let places = places.into_iter().chain(turning.into_iter().flatten());
            // Whoever rides it and looks out of their own eyes has raised bars before them, and does not see these.
            let own = if players && game.eye.own.is_some() && vehicle.seats[0] == Some(game.me) { TAG_SEE_THROUGH } else { 0 };
            for (k, (entity, place)) in std::iter::once(&parts.body).chain(&parts.wheels).zip(places).enumerate() {
                if let Ok((mut at, mut tag, _)) = pieces.get_mut(*entity) {
                    tag.set_if_neq(MeshTag::new(if k == 1 { tags | own } else { tags }));
                    if moved || shape.spec.legs.is_some() {
                        at.set_if_neq(place);
                    }
                }
            }
            if moved && let Ok((mut at, ..)) = pieces.get_mut(parts.blob) {
                let wide = 0.7 + 0.9 * bike.lean.sin().abs();
                *at = Transform::from_xyz(bike.lean.sin() * 0.4, 0.028, 0.0).with_scale(Vec3::new(wide, 1.0, model.size[2] * 1.1));
            }
            continue;
        }
        if let Ok((mut at, mut tag, _)) = pieces.get_mut(parts.body) {
            // Whoever looks out of it sees through its glass.
            let open = if players && game.eye.own.is_some() { TAG_SEE_THROUGH } else { 0 };
            tag.set_if_neq(MeshTag::new(TAG_TINT | paint & 0xff_ffff | lamps | brake | shade | open));
            let place = low.extend(-middle);
            if moved || at.translation != place {
                // The parent stands level; the body leans on it.
                *at = Transform::from_translation(place).with_rotation(Quat::from_rotation_y(-car.yaw) * car.rotation());
            }
        }
        for (k, wheel) in parts.wheels.iter().enumerate() {
            let Ok((mut at, _, mut shown)) = pieces.get_mut(*wheel) else { continue };
            let near = distance < if model.radius(k) > LARGE { 3.0 * WHEELS } else { WHEELS };
            let turned = shown.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
            if near && (moved || turned) {
                let [x, hub, z] = model.wheels[k];
                let front = k < 2;
                // Off the ground the wheels hang from the body.
                let y = (car.wheel_height[k] - car.position.y).max(-0.12) + hub;
                let turn =
                    Quat::from_rotation_y(if front { car.steer } else { 0.0 }) * Quat::from_rotation_x(car.wheel_turn[!front as usize]);
                *at = Transform::from_xyz(x, y, z - middle).with_rotation(turn);
                if car.tip.on() {
                    *at = Transform::from_translation(off.extend(0.0)).with_rotation(Quat::from_rotation_z(car.tip.angle)) * *at;
                }
            }
        }
        if moved && let Ok((mut at, ..)) = pieces.get_mut(parts.blob) {
            let wide = if car.tip.on() { car.tip.half(&model.hull) * 2.2 } else { model.size[0] * 1.25 };
            *at = Transform::from_xyz(0.0, 0.028, 0.0)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.0, car.pitch, car.roll))
                .with_scale(Vec3::new(wide, 1.0, model.size[2] * 1.14));
        }
    }
}

/// Sizes the small picture and the HUD to the output, and lays both on whole pixels from the top left corner.
fn show_plates(
    (settings, blur): (Res<Settings>, Res<Blur>),
    mut output: ResMut<Output>,
    mut stage: ResMut<Stage>,
    mut hud: ResMut<HudPicture>,
    mut images: ResMut<Assets<Image>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut target: Single<&mut RenderTarget, With<SceneCamera>>,
    mut scene: Single<(&mut Sprite, &mut Transform, &mut Visibility), (With<ScenePlate>, Without<HudPlate>)>,
    mut line_plate: Single<(&mut Transform, &mut Visibility), (With<LinePlate>, Without<ScenePlate>, Without<HudPlate>)>,
    mut lines: ResMut<Assets<Lines>>,
    mut hud_plate: Single<(&mut Sprite, &mut Transform), (With<HudPlate>, Without<ScenePlate>)>,
) {
    if let Some(window) = window {
        output.size = window.physical_size();
    }
    // Another size of it is another picture.
    if hud_plate.0.image != hud.image {
        hud_plate.0.image = hud.image.clone();
    }
    let size = output.size;
    let wanted = settings.picture.min(PICTURES.len() - 1);
    if size.x < 16 || size.y < 16 {
        return; // minimised
    }
    if stage.built != (size, wanted, settings.text) {
        stage.built = (size, wanted, settings.text);
        // Whole-number scale nearest to the wanted height; the picture then fills the window, cut at the far edges.
        let scale = ((size.y as f32 / PICTURES[wanted] as f32).round() as u32).max(1);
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
        if let Some(mut m) = lines.get_mut(&stage.lines) {
            m.scene = stage.scene.clone();
        }
        *line_plate.0 = Transform::from_translation(corner(big, 0.0)).with_scale(big.extend(1.0));

        let (dots, dot) = hud_dots(size, settings.text);
        (hud.size, hud.dot) = (dots, dot as f32);
        hud_plate.0.custom_size = Some((dots * dot).as_vec2());
        hud_plate.1.translation = corner((dots * dot).as_vec2(), 5.0);
    }
    let lined = (settings.outline || blur.0.is_some()).then(|| blur.focus(stage.picture.y, settings.outline));
    if stage.lined != lined {
        stage.lined = lined;
        let shown = |yes: bool| if yes { Visibility::Inherited } else { Visibility::Hidden };
        (*scene.2, *line_plate.1) = (shown(lined.is_none()), shown(lined.is_some()));
        if let (Some(focus), Some(mut m)) = (lined, lines.get_mut(&stage.lines)) {
            m.focus = focus;
        }
    }
}

/// How many dots the HUD has on an output of this size, and how many pixels one is wide.
pub(crate) fn hud_dots(size: UVec2, text: usize) -> (UVec2, u32) {
    // Larger text is a HUD of fewer dots, but always of enough for everything to have its place.
    let tall = TEXTS[text.min(TEXTS.len() - 1)] as f32;
    let dot = ((size.y as f32 / tall).round() as u32).min(size.x / 320).min(size.y / 180).max(1);
    // The HUD never draws smaller than this; on a tiny window its far edges are cut.
    (UVec2::new(size.x.div_ceil(dot), size.y.div_ceil(dot)).max(UVec2::new(320, 180)), dot)
}

/// The real window's side: the mouse is caught while playing and let go in every menu, and the game pauses when the window loses
/// the keyboard, by the player's own pause key.
fn mind_window(
    game: Res<Game>,
    pressed: Res<Pressed>,
    settings: Res<Settings>,
    mut focus: MessageReader<WindowFocused>,
    mut keys: MessageWriter<KeyboardInput>,
    mut pausing: Local<bool>,
    (free_mouse, photo, film): (Option<Res<FreeMouse>>, Option<Res<oc_hud::wants::PhotoMode>>, Option<Res<oc_hud::wants::Film>>),
    window: Option<Single<(Entity, &mut Window, &mut CursorOptions), With<PrimaryWindow>>>,
) {
    let Some(window) = window else { return };
    let (entity, mut window, mut cursor) = window.into_inner();
    if settings.full_screen != matches!(window.mode, WindowMode::BorderlessFullscreen(_)) {
        let full = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
        window.mode = if settings.full_screen { full } else { WindowMode::Windowed };
    }
    // The free camera of photo mode is turned with the mouse too, and no pointer stands in a sequence.
    let film = film.is_some_and(|f| f.on);
    let playing = game.ready && (matches!(pressed.focus, Focus::Game | Focus::Play) || film || photo.is_some_and(|p| p.on));
    let left = focus.read().any(|f| !f.focused) && playing && free_mouse.is_none();
    if left || *pausing {
        let state = if left { ButtonState::Pressed } else { ButtonState::Released };
        let (key_code, logical_key) = (KeyCode::Escape, Key::Escape);
        keys.write(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window: entity });
        *pausing = left;
    }
    let catch = playing && free_mouse.is_none();
    let grab = if catch { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !catch;
    }
}

/// Draws the game, into the window or into an image.
pub struct StagePlugin {
    pub assets: PathBuf,
    pub output: UVec2,
    /// Draw into an image instead of a window.
    pub offscreen: bool,
}

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        let image = self.offscreen.then(|| {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            images.add(blank(self.output, TextureFormat::Rgba8UnormSrgb))
        });
        app.add_plugins((crate::shade::ShadePlugin, crate::glass::GlassPlugin, crate::join::pilots::PilotsPlugin, WarmPlugin));
        app.add_plugins((RetroPlugin, Material2dPlugin::<Lines>::default(), ShapesPlugin, RoomsPlugin, DoorsPlugin))
            .insert_resource(AssetsAt(self.assets.clone()))
            .insert_resource(Output { size: self.output, image })
            .init_resource::<cab::helm::Grasp>()
            .init_resource::<Blur>()
            .init_resource::<Stream>()
            .init_resource::<GroundLight>()
            .add_systems(Startup, setup.run_if(resource_exists::<Fleet>))
            .add_systems(Update, cab::helm::hold.after(Phase::React).before(Phase::Show).run_if(resource_exists::<Stage>))
            .add_systems(
                Update,
                (
                    take_city.before(Phase::Input),
                    show_loading.before(Phase::Input),
                    (mind_window, show_plates, clothe).chain().in_set(Phase::Show),
                    // The size, the quality and the outlines are the same for the plates, the city, the sky and the water: in one frame.
                    (
                        (forget_cleared, stream, light_ground).chain().after(show_plates),
                        show_world.after(show_plates).before(Water::Drawn).before(oc_sky::plugin::Drawn),
                        (thin, choose_program),
                        dress_cars,
                        dent_cars,
                        tuned::dress,
                        show_cars,
                        cab::show,
                        cab::deck::show,
                        cab::helm::show,
                        cab::dials::turn,
                    )
                        .chain()
                        .in_set(Phase::Show)
                        .after(oc_sky::plugin::Lit),
                )
                    .run_if(resource_exists::<Stage>),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Winter's crowns: at rest one of the two is drawn, and during the fade both are (the dither hides the other).
    #[test]
    fn at_rest_one_crown_is_drawn_and_during_the_fade_both() {
        for (winter, leaves, bare) in [(0.0, true, false), (1.0, false, true)] {
            assert_eq!(crown_shown(false, winter), leaves, "leaves at {winter}");
            assert_eq!(crown_shown(true, winter), bare, "bare at {winter}");
        }
        for winter in [0.001, 0.25, 0.5, 0.75, 0.999] {
            assert!(crown_shown(false, winter) && crown_shown(true, winter), "both during the fade at {winter}");
        }
    }
    use bevy::ecs::system::RunSystemOnce;
    use oc_hideouts::wants::Lamp;

    /// Counted from the fleet as the game reads it, not from a number: every skin of the texture array must have a layer under 128, which
    /// is what a vertex can hold (seven bits), and the last one of them must leave some room for what comes later.
    #[test]
    fn the_skins_after_the_paintings_all_fit_in_a_layer_of_seven_bits() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let fleet = crate::game::read_fleet(&assets).unwrap();
        let skins = skin_files(&assets, &fleet);
        assert_eq!(skins.len(), fleet.len() + AIRCRAFT.len() + 1);
        let last = Layer::Cars as usize + skins.len() - 1;
        assert!(last < 128, "the last skin is layer {last}");
        assert!(127 - last >= 15, "only {} layers are free after the last skin", 127 - last);
        assert!(skins.iter().all(|f| f.exists()), "a skin is missing");
    }

    #[test]
    fn the_loading_screen_hides_the_first_long_frames_and_no_more() {
        let mut frames = 0;
        let all: Vec<f32> = (0..300).map(|_| shown(&mut frames)).collect();
        assert_eq!(all[..4], [0.99, 0.99, 0.99, 1.0]);
        assert!(all[3..].iter().all(|part| *part == 1.0), "it never comes back");
    }

    /// A second material would cost the card a second batch, and Low may not be dearer for what it does not show.
    #[test]
    fn what_is_sheer_wears_the_citys_own_material_where_nothing_is_blended() {
        let materials = Assets::<Retro>::default();
        let (retro, blended) = (materials.reserve_handle(), materials.reserve_handle());
        let mut world = World::new();
        world.insert_resource(Stage { retro: retro.clone(), blended: blended.clone(), ..default() });
        let glass = world.spawn((MeshMaterial3d(retro.clone()), Sheer)).id();
        let wall = world.spawn(MeshMaterial3d(retro.clone())).id();
        let [one, other] = [glass, wall].map(|e| world.entity(e).archetype().table_id());
        assert_eq!(one, other, "a table of its own would cost every frame");
        for (quality, outline, wanted) in [(2, false, &blended), (1, false, &blended), (0, false, &retro), (2, true, &retro)] {
            world.insert_resource(sky::Picture { quality, outline, ..default() });
            world.run_system_once(thin).unwrap();
            let worn = [glass, wall].map(|e| world.get::<MeshMaterial3d<Retro>>(e).unwrap().0.clone());
            assert_eq!(worn, [wanted.clone(), retro.clone()], "quality {quality}, outlines {outline}");
        }
    }

    /// The city changes its program with the quality and at no other time, for that costs a look at everything that wears it.
    #[test]
    fn the_city_wears_the_program_of_its_quality() {
        let mut materials = Assets::<Retro>::default();
        let none = Handle::<Image>::default();
        let material = Retro { skins: none.clone(), baked: none.clone(), neon: none.clone(), roofs: none, soft: false, low: false };
        let retro = materials.add(material);
        let mut world = World::new();
        world.insert_resource(materials);
        world.insert_resource(Stage { retro: retro.clone(), ..default() });
        for (quality, low, changes) in [(2, false, false), (1, false, false), (0, true, true), (0, true, false), (2, false, true)] {
            world.insert_resource(sky::Picture { quality, ..default() });
            world.clear_trackers();
            world.run_system_once(choose_program).unwrap();
            assert_eq!(world.is_resource_changed::<Assets<Retro>>(), changes, "quality {quality}");
            assert_eq!(world.resource::<Assets<Retro>>().get(&retro).unwrap().low, low, "quality {quality}");
        }
    }

    #[test]
    fn panels_of_a_car_shine_as_one_and_its_edges_stay() {
        // A roof of two faces with a bend of about 23 degrees, and a side that hangs straight down from it.
        let (a, b, c, d) = ([0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.2, 1.0], [1.0, 1.2, 0.0]);
        let (e, f, g, h) = ([2.0, 1.0, 1.0], [2.0, 1.0, 0.0], [2.0, 0.0, 1.0], [2.0, 0.0, 0.0]);
        let quads = [[a, b, c, d], [d, c, e, f], [f, e, g, h]];
        let corners = quads.iter().flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q[i]));
        let vertices: Vec<[f32; 8]> = corners.map(|p| [p[0], p[1], p[2], 0.0, 0.0, 0.0, 0.5, 0.5]).collect();
        let mesh = car_mesh(&vertices, 0, "").0;
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let Some(bevy::mesh::VertexAttributeValues::Snorm8x4(normals)) = mesh.attribute(crate::look::NORMAL_LAYER) else {
            panic!("no normals")
        };
        let of = |p: [f32; 3], faces: std::ops::Range<usize>| -> Vec<Vec3> {
            let all =
                faces.filter(|i| at[*i] == p).map(|i| Vec3::new(normals[i][0] as f32, normals[i][1] as f32, normals[i][2] as f32) / 127.0);
            all.collect()
        };
        assert_eq!(at.len(), 18, "as many corners as before");
        // On the ridge both faces look nearly straight up; at the gutter the roof looks to the sky and the side to the side.
        assert!(of(c, 0..12).iter().all(|n| n.abs_diff_eq(Vec3::Y, 0.08)), "{:?}", of(c, 0..12));
        assert!(of(e, 6..12).iter().all(|n| n.y > 0.95) && of(e, 12..18).iter().all(|n| n.x > 0.99));
        assert!(of(a, 0..6).iter().all(|n| n.x < -0.15 && n.y > 0.95));
    }

    /// Lamps and panes are where they belong on the body itself, not only in the picture; and the picture has no crumbs, which are the
    /// jagged patches one saw at every edge. `tools/convert-cars.mjs` makes both.
    #[test]
    fn a_car_has_its_lamps_on_both_sides_and_no_crumbs_in_its_paint() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cars");
        for id in ["mote_hatch", "vireo_coupe", "halden_suv", "linden_saloon", "skarv_gt", "tolvan_box"] {
            let car = crate::car::Model::read(&folder.join(format!("{id}.json"))).unwrap();
            let skin = crate::look::read_skin(&folder.join(format!("{id}.png"))).unwrap();
            let texel = |i: usize| [skin[i * 4], skin[i * 4 + 1], skin[i * 4 + 2], crate::look::skin_code(skin[i * 4 + 3])];

            // Square metres of lamps (front left, front right, rear left, rear right) and of glass that looks ahead.
            const N: usize = 12;
            let (mut lamps, mut ahead) = ([0.0f32; 4], 0.0);
            for t in car.vertices.chunks_exact(3) {
                let p = [0, 1, 2].map(|k| Vec3::new(t[k][0], t[k][1], t[k][2]));
                let piece = (p[1] - p[0]).cross(p[2] - p[0]).length() / (N * (N + 1)) as f32;
                for (a, b) in (0..N).flat_map(|a| (0..N - a).map(move |b| (a, b))) {
                    let (a, b) = ((a as f32 + 0.33) / N as f32, (b as f32 + 0.33) / N as f32);
                    let mix = |k: usize| t[0][k] * a + t[1][k] * b + t[2][k] * (1.0 - a - b);
                    let c = texel((mix(7) * 128.0) as usize * 128 + (mix(6) * 128.0) as usize);
                    let (left, rear) = (mix(0) > 0.0, mix(2) < 0.0);
                    if (c[3] == 64 && !rear) || (c[3] == 32 && rear) {
                        lamps[usize::from(rear) * 2 + usize::from(!left)] += piece;
                    }
                    if c == [42, 54, 70, 255] && t[0][5] > 0.2 {
                        ahead += piece;
                    }
                }
            }
            assert!(lamps.iter().all(|l| (0.02..0.3).contains(l)), "{id}: {lamps:?}");
            let even = |a: f32, b: f32| (a - b).abs() < 0.2 * a.max(b);
            assert!(even(lamps[0], lamps[1]) && even(lamps[2], lamps[3]), "{id}: {lamps:?}");
            assert!(ahead > 0.7, "{id}: a windscreen of {ahead} square metres");

            // Crumbs: patches of one or two texels.
            let (mut seen, mut crumbs) = (vec![false; 128 * 128], 0);
            for start in 0..128usize * 128 {
                if std::mem::replace(&mut seen[start], true) {
                    continue;
                }
                let (mut patch, mut next) = (vec![start], 0);
                while let Some(&i) = patch.get(next) {
                    next += 1;
                    let (x, y) = (i % 128, i / 128);
                    for (inside, j) in [(x > 0, i.wrapping_sub(1)), (x < 127, i + 1), (y > 0, i.wrapping_sub(128)), (y < 127, i + 128)] {
                        if inside && !seen[j] && texel(j) == texel(i) {
                            seen[j] = true;
                            patch.push(j);
                        }
                    }
                }
                crumbs += usize::from(patch.len() < 3);
            }
            assert!(crumbs <= 16, "{id}: {crumbs} crumbs, and there were 35 to 121 of them");

            // The black seal of a pane, but for a post, which has glass on its left and its right.
            let glass = |x: i32, y: i32| (0..128).contains(&x) && texel((y * 128 + x) as usize) == [42, 54, 70, 255];
            let view = |y: i32| [42, 84, 128].iter().position(|end| y < *end);
            let seal = (0..128 * 128).filter(|i| texel(*i as usize) == [30, 31, 35, 255]).filter(|i| {
                let (x, y) = (i % 128, i / 128);
                let above = [y - 1, y + 1].iter().any(|to| *to >= 0 && view(*to) == view(y) && glass(x, *to));
                let beside = |way: i32, far: i32| (1..=far).any(|d| glass(x + way * d, y));
                (above || beside(-1, 1) || beside(1, 1)) && !(beside(-1, 5) && beside(1, 5))
            });
            let seal = seal.count();
            assert!(seal <= 8, "{id}: {seal} black texels round its panes, and there were 27 to 131 of them");
        }
    }

    #[test]
    fn torches_and_lamps_together_never_are_too_many_for_the_shader() {
        let lamp = |far: f32| Lamp { at: Vec3::X * far, reach: 5.0, colour: 0xffffff };
        // As the police write them: four torches first. Then a hideout with more lamps than there is room for, and one far away.
        let torches = [30.0, 10.0, 20.0, 40.0].map(lamp);
        let theirs = [5.0, 15.0, 25.0, 35.0, 45.0, 55.0, 65.0, 75.0, 200.0].map(lamp);
        let bulbs = nearest(&Lamps([&torches[..], &theirs].concat()), &default(), Vec3::ZERO, false);
        assert_eq!(bulbs.map(|b| b.x), [5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0]);
        // Alone, the rest is dark: the shader stops at the first without a reach.
        let bulbs = nearest(&Lamps(torches.to_vec()), &default(), Vec3::ZERO, false);
        assert_eq!(bulbs.map(|b| b.w), [5.0, 5.0, 5.0, 5.0, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_shader_gets_the_nearest_lamps_and_a_list_that_ends() {
        let lamp = |x: f32, reach: f32| Lamp { at: Vec3::new(x, 3.0, 0.0), reach, colour: 0 };
        let none = oc_leisure::wants::Lamps::default();
        let of = |all: Vec<Lamp>| nearest(&Lamps(all), &none, Vec3::new(0.0, 3.0, 0.0), true).map(|v| (v.x, v.w));
        // Torches and hideouts together may be more than there is room for.
        let many = of((1..=12).rev().map(|i| lamp(i as f32 * 5.0, 5.0)).collect());
        assert_eq!(many, [5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0].map(|x| (x, 5.0)));
        let few = of(vec![lamp(200.0, 9.0), lamp(20.0, 6.0), lamp(10.0, 0.0)]);
        assert!(
            few[0] == (20.0, 6.0) && few[1..].iter().all(|v| v.1 == 0.0),
            "the far one is not lit, the one that is out ends nothing: {few:?}"
        );
        let fun = oc_leisure::wants::Lamps(vec![(Vec3::new(3.0, 3.0, 0.0), 0.0), (Vec3::new(5.0, 3.0, 0.0), 4.0)]);
        let both = nearest(&Lamps(vec![lamp(20.0, 6.0)]), &fun, Vec3::new(0.0, 3.0, 0.0), true).map(|v| (v.x, v.w));
        assert!(both[..2] == [(5.0, 4.0), (20.0, 6.0)] && both[2].1 == 0.0, "those of the places for fun are in the same list: {both:?}");
    }
}
