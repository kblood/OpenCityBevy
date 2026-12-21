//! Everything on the screen that core draws: the small picture and its plate, the city, the cars, and simple stand-ins for people,
//! sky and text until their own systems take over ([`Fallbacks`]). Nothing here changes the rules.

use crate::{
    car::{Car, Model},
    citymesh,
    core::{Built, Fleet, Moves},
    game::{Arrived, CARS, Game, Loader, PICTURES},
    hud::{self, Canvas, Shown},
    input::{self, Controls},
    look::*,
    player::{Part, Walker},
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
use oc_contract::{Act, Body, Clock, Dead, Focus, Keeper, Notice, Person, Phase, Player, Pressed, Prompt, Seated, Vehicle, View};
use std::path::PathBuf;

const DETAIL_DISTANCE: f32 = 125.0;
/// Wheels turn and stand-in figures walk only this near the camera.
const WHEELS: f32 = 70.0;
const FIGURES: f32 = 90.0;

/// What core still does itself because the system for it is not in the program. Switched off one by one as they join.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Fallbacks {
    /// Keys into `Pressed`, and the pause key.
    pub keys: bool,
    pub hud: bool,
    pub figures: bool,
    /// Day, dusk and night on a key.
    pub sky: bool,
}
impl Default for Fallbacks {
    fn default() -> Self {
        Fallbacks { keys: true, hud: true, figures: true, sky: true }
    }
}

/// The chosen row of the stand-in pause menu.
#[derive(Resource, Default)]
pub struct PauseMenu(pub usize);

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

/// The pieces a car is drawn from, as its children.
#[derive(Component)]
struct CarParts {
    body: Entity,
    wheels: [Entity; 4],
    blob: Entity,
}
/// The pieces of a stand-in figure.
#[derive(Component)]
struct Figure {
    limbs: [Entity; 11],
    blob: Entity,
}
#[derive(Component)]
struct Piece;

type Drawn = (Mesh3d, MeshMaterial3d<Retro>, Aabb, NoAutoAabb);

#[derive(Resource)]
struct Pieces {
    bodies: Vec<Drawn>,
    /// Right and left side.
    wheels: Vec<[Drawn; 2]>,
    limbs: Vec<Drawn>,
    blob: Drawn,
}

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

fn setup(
    mut commands: Commands,
    at: Res<AssetsAt>,
    output: Res<Output>,
    fleet: Res<Fleet>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Retro>>,
    mut exit: MessageWriter<AppExit>,
) {
    let read = CARS.iter().map(|id| read_skin(&at.0.join(format!("cars/{id}.png")))).collect::<Result<Vec<_>, _>>();
    let skin_data = match read {
        Ok(all) => all,
        Err(e) => {
            error!("{e}");
            exit.write(AppExit::error());
            return;
        }
    };
    let retro = materials.add(Retro {
        look: hour(0.0),
        skins: images.add(skins(&skin_data)),
        baked: images.add(citymesh::bake_image(vec![0; 2 * 4 * 4], 4)),
    });
    let mut add = |(mesh, bounds): (Mesh, Aabb)| (Mesh3d(meshes.add(mesh)), MeshMaterial3d(retro.clone()), bounds, NoAutoAabb);

    // The sky's dome and the land and water beyond the city.
    commands.spawn((add(citymesh::dome()), NoFrustumCulling, Dome));
    commands.spawn((add(citymesh::surroundings()), NoFrustumCulling));

    let models = &fleet.models;
    commands.insert_resource(Pieces {
        bodies: models.iter().enumerate().map(|(i, m)| add(car_mesh(m, i))).collect(),
        wheels: models.iter().map(|m| [add(wheel_mesh(m.wheel_radius, -1.0)), add(wheel_mesh(m.wheel_radius, 1.0))]).collect(),
        limbs: Part::ALL.iter().map(|p| add(part_mesh(*p))).collect(),
        blob: add(blob_mesh()),
    });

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
}

/// Puts the finished parts of the city on the graphics card, a few a frame.
fn take_city(
    mut commands: Commands,
    mut loader: ResMut<Loader>,
    mut arrived: ResMut<Arrived>,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Retro>>,
) {
    if loader.done {
        return;
    }
    if let Some(image) = arrived.baked.take() {
        let image = images.add(image);
        if let Some(mut m) = materials.get_mut(&stage.retro) {
            m.baked = image;
        }
        loader.baked = true;
    }
    let now = loader.waiting.len().min(40);
    let batch: Vec<citymesh::Chunk> = loader.waiting.drain(..now).collect();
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
}

/// Day, dusk and night on a key, with a short fade.
fn stand_in_sky(
    controls: Res<Controls>,
    time: Res<Time>,
    mut game: ResMut<Game>,
    mut clock: ResMut<Clock>,
    mut notice: MessageWriter<Notice>,
) {
    if controls.hour && game.ready {
        game.hour = (game.hour + 1) % HOURS.len();
        notice.write(Notice { text: HOURS[game.hour].into(), big: false });
    }
    let dt = time.delta_secs().min(0.1);
    let towards = game.hour as f32 - game.hour_now;
    // Day follows night by jumping back.
    game.hour_now = if towards < -1.5 { game.hour as f32 } else { game.hour_now + towards.clamp(-dt * 1.2, dt * 1.2) };
    clock.hour = [13.0, 19.5, 23.0][game.hour];
}

/// The pause key and the stand-in menu's keys.
fn stand_in_pause(
    controls: Res<Controls>,
    game: Res<Game>,
    mut pressed: ResMut<Pressed>,
    mut menu: ResMut<PauseMenu>,
    mut exit: MessageWriter<AppExit>,
) {
    if !game.ready {
        return;
    }
    if controls.pause {
        pressed.focus = if pressed.focus == Focus::Paused { Focus::Game } else { Focus::Paused };
        menu.0 = 0;
    } else if pressed.focus == Focus::Paused {
        if controls.up || controls.down {
            menu.0 = 1 - menu.0.min(1);
        }
        if controls.confirm {
            if menu.0 == 1 {
                exit.write(AppExit::Success);
            }
            pressed.focus = Focus::Game;
            // The key that chose "resume" must not also make the player jump.
            pressed.just.clear();
        }
    }
}

fn show_world(
    game: Res<Game>,
    clock: Res<Clock>,
    fleet: Res<Fleet>,
    stage: Res<Stage>,
    mut materials: ResMut<Assets<Retro>>,
    mut camera: Single<(&mut Transform, &mut Projection), With<SceneCamera>>,
    mut dome: Single<&mut Transform, (With<Dome>, Without<SceneCamera>)>,
    mut patches: Query<(&Patch, &mut Visibility)>,
) {
    let eye = game.eye_transform();
    *camera.0 = eye;
    if let Projection::Perspective(p) = &mut *camera.1 {
        p.fov = game.eye.fov;
    }
    dome.translation = eye.translation;

    let mut look = hour(game.hour_now);
    look.ambient_up.w = clock.seconds as f32;
    look.ambient_down.w = game.dither as u8 as f32;
    look.grid = Vec4::new(stage.picture.x as f32, stage.picture.y as f32, [0.0, 1.0, 0.4][game.snap], DETAIL_DISTANCE);
    if let Some(i) = game.driving.filter(|_| game.hour_now > 0.4) {
        let v = &game.vehicles[i];
        let turn = v.car.rotation();
        let nose = v.car.position + turn * Vec3::new(0.0, 0.7, fleet.models[v.model].z[1]);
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

/// Gives every new car its body, wheels and shadow.
fn dress_cars(mut commands: Commands, pieces: Res<Pieces>, fleet: Res<Fleet>, cars: Query<(Entity, &Built, &Vehicle), Without<CarParts>>) {
    for (entity, built, vehicle) in &cars {
        let model = &fleet.models[built.model];
        let mut piece = |drawn: &Drawn, tag: u32| commands.spawn((drawn.clone(), MeshTag::new(tag), Piece, ChildOf(entity))).id();
        let parts = CarParts {
            body: piece(&pieces.bodies[built.model], TAG_TINT | vehicle.paint),
            wheels: model.wheels.map(|place| piece(&pieces.wheels[built.model][(place[0] > 0.0) as usize], TAG_TINT | 0xffffff)),
            blob: piece(&pieces.blob, 0),
        };
        commands.entity(entity).try_insert(parts);
    }
}

type PieceRow = (&'static mut Transform, &'static mut MeshTag, &'static mut Visibility);

fn show_cars(
    game: Res<Game>,
    view: Res<View>,
    fleet: Res<Fleet>,
    mut cars: Query<(Entity, Ref<Car>, &Built, &Vehicle, Ref<CarParts>, &mut Visibility), Without<Piece>>,
    mut pieces: Query<PieceRow, With<Piece>>,
) {
    let night = game.hour_now > 0.4;
    let fog = hour(game.hour_now).fog.w + 10.0;
    for (entity, car, built, vehicle, parts, mut visible) in &mut cars {
        let distance = car.position.distance(view.eye);
        if distance > fog {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        visible.set_if_neq(Visibility::Inherited);
        let model = &fleet.models[built.model];
        let middle = (model.z[0] + model.z[1]) / 2.0;
        let driven = game.at_wheel == Some(entity) || vehicle.keeper != Keeper::Nobody && vehicle.seats[0].is_some();
        let lamps = if vehicle.lights || driven && night { TAG_LAMPS } else { 0 };
        let brake = if driven && car.braking { TAG_BRAKE } else { 0 };
        let moved = car.is_changed() || parts.is_added();
        if let Ok((mut at, mut tag, _)) = pieces.get_mut(parts.body) {
            tag.set_if_neq(MeshTag::new(TAG_TINT | vehicle.paint & 0xff_ffff | lamps | brake));
            if moved {
                // The parent stands level; the body leans on it.
                *at = Transform::from_xyz(0.0, 0.0, -middle).with_rotation(Quat::from_rotation_y(-car.yaw) * car.rotation());
            }
        }
        let near = distance < WHEELS;
        for (k, wheel) in parts.wheels.iter().enumerate() {
            let Ok((mut at, _, mut shown)) = pieces.get_mut(*wheel) else { continue };
            let turned = shown.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
            if near && (moved || turned) {
                let [x, _, z] = model.wheels[k];
                let front = k < 2;
                // Off the ground the wheels hang from the body.
                let y = (car.wheel_height[k] - car.position.y).max(-0.12) + model.wheel_radius;
                let turn =
                    Quat::from_rotation_y(if front { car.steer } else { 0.0 }) * Quat::from_rotation_x(car.wheel_turn[!front as usize]);
                *at = Transform::from_xyz(x, y, z - middle).with_rotation(turn);
            }
        }
        if moved && let Ok((mut at, ..)) = pieces.get_mut(parts.blob) {
            *at = Transform::from_xyz(0.0, 0.028, 0.0)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.0, car.pitch, car.roll))
                .with_scale(Vec3::new(model.size[0] * 1.25, 1.0, model.size[2] * 1.14));
        }
    }
}

/// Clothes for the stand-ins, laid over the one set of colours the figure has.
const TINTS: [u32; 8] = [0xffffff, 0x9fb4d8, 0xd8a0a0, 0xa6cfa8, 0xd9cf9a, 0xb9a3d6, 0x8f9aa6, 0xe6b58a];

fn dress_people(
    mut commands: Commands,
    pieces: Res<Pieces>,
    view: Res<View>,
    people: Query<(Entity, &Person, &Body, Has<Player>), Without<Figure>>,
) {
    for (entity, person, body, player) in &people {
        if !player && body.at.distance_squared(view.eye) > FIGURES * FIGURES {
            continue;
        }
        let mut limbs = [Entity::PLACEHOLDER; 11];
        let tint = if player { TAG_SEE_THROUGH | 0xffffff } else { TINTS[person.seed as usize % TINTS.len()] };
        for (i, part) in Part::ALL.into_iter().enumerate() {
            let parent = part.parent().and_then(|p| Part::ALL.iter().position(|q| *q == p)).map_or(entity, |p| limbs[p]);
            let piece = (pieces.limbs[i].clone(), NoFrustumCulling, MeshTag::new(TAG_TINT | tint), Piece, ChildOf(parent));
            limbs[i] = commands.spawn(piece).id();
        }
        let blob = commands.spawn((pieces.blob.clone(), MeshTag::new(0), Piece, ChildOf(entity))).id();
        commands.entity(entity).try_insert(Figure { limbs, blob });
    }
}

fn show_people(
    game: Res<Game>,
    view: Res<View>,
    clock: Res<Clock>,
    mut people: Query<(&Body, &Walker, &Act, &Figure, Has<Seated>, Has<Dead>, &mut Visibility), Without<Piece>>,
    mut pieces: Query<PieceRow, With<Piece>>,
) {
    for (body, walker, act, figure, seated, dead, mut visible) in &mut people {
        let hidden = seated || body.at.distance_squared(view.eye) > FIGURES * FIGURES;
        visible.set_if_neq(if hidden { Visibility::Hidden } else { Visibility::Inherited });
        if hidden {
            continue;
        }
        let down = dead || *act == Act::Limp;
        for (part, limb) in Part::ALL.into_iter().zip(figure.limbs) {
            let Ok((mut at, ..)) = pieces.get_mut(limb) else { continue };
            let (mut place, mut turn) = part.pose(walker, clock.seconds as f32);
            if down && part == Part::Hips {
                (place, turn) = (Vec3::new(0.0, 0.16, 0.0), Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2) * turn);
            }
            *at = Transform::from_translation(place).with_rotation(turn);
        }
        if let Ok((mut at, ..)) = pieces.get_mut(figure.blob) {
            let p = body.at;
            let y = game.solids.ground(Vec2::new(p.x, p.z), p.y + 0.2, 0.05);
            let size = 0.95 / (1.0 + (p.y - y).max(0.0) * 0.6);
            *at = Transform::from_xyz(0.0, y - p.y + 0.028, 0.0).with_scale(Vec3::new(size, 1.0, if down { size * 1.9 } else { size }));
        }
    }
}

/// Sizes the small picture and the HUD to the output, and lays both on whole pixels from the top left corner.
fn show_plates(
    game: Res<Game>,
    loader: Res<Loader>,
    (fallbacks, pressed, menu, prompt, time): (Res<Fallbacks>, Res<Pressed>, Res<PauseMenu>, Res<Prompt>, Res<Time<Real>>),
    mut notices: MessageReader<Notice>,
    mut notice: Local<(String, f32)>,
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
    if !fallbacks.hud {
        return;
    }
    if let Some(news) = notices.read().last() {
        *notice = (news.text.clone(), 2.4);
    }
    notice.1 -= time.delta_secs();
    let shown = Shown {
        loading: (!game.ready).then(|| loader.percent()),
        paused: (pressed.focus == Focus::Paused).then_some(menu.0),
        hidden: game.hud_hidden,
        speed: game.driving.map(|i| {
            let car = &game.vehicles[i].car;
            let gear = if car.gear == 0 { 'R' } else { char::from(b'0' + car.gear as u8) };
            ((car.speed().abs() * 3.6).round() as u32, gear)
        }),
        prompt: prompt.text.clone(),
        notice: if notice.1 > 0.0 { notice.0.clone() } else { String::new() },
        hour: HOURS[game.hour],
        picture: format!("{} X {}  X{}", stage.picture.x, stage.picture.y, stage.scale),
        controls: true,
        driving: game.driving.is_some(),
    };
    if stage.shown.as_ref() != Some(&shown) {
        hud::draw(&mut stage.canvas, &shown);
        if let Some(mut image) = images.get_mut(&stage.hud) {
            image.data = Some(stage.canvas.dots.clone());
        }
        stage.shown = Some(shown);
    }
}

/// The real window's side: the mouse is caught while playing, and let go in the menu or when the window loses focus.
fn mind_window(
    controls: Res<Controls>,
    game: Res<Game>,
    mut pressed: ResMut<Pressed>,
    mut menu: ResMut<PauseMenu>,
    fallbacks: Res<Fallbacks>,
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
        (pressed.focus, menu.0) = (Focus::Paused, 0);
    }
    if fallbacks.hud && pressed.focus == Focus::Paused {
        let dot = window.physical_height() as f32 / stage.canvas.height as f32;
        if let Some(p) = window.physical_cursor_position().map(|p| p / dot) {
            let over = (0..hud::MENU.len()).find(|&i| {
                let [x, y, w, h] = hud::menu_box(stage.canvas.width, stage.canvas.height, i).map(|v| v as f32);
                p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
            });
            if let Some(entry) = over {
                menu.0 = entry;
                if buttons.just_pressed(MouseButton::Left) {
                    pressed.focus = Focus::Game;
                    if entry == 1 {
                        exit.write(AppExit::Success);
                    }
                }
            }
        }
    }
    let catch = game.ready && pressed.focus == Focus::Game && free_mouse.is_none();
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
        app.add_plugins(MaterialPlugin::<Retro>::default())
            .insert_resource(AssetsAt(self.assets.clone()))
            .insert_resource(Output { size: self.output, image })
            .add_systems(Startup, setup.run_if(resource_exists::<Fleet>))
            .add_systems(
                Update,
                (
                    take_city.before(Phase::Input),
                    (mind_window, show_plates, show_world, dress_cars, show_cars).chain().in_set(Phase::Show),
                    (dress_people, show_people).chain().in_set(Phase::Show).run_if(|f: Res<Fallbacks>| f.figures),
                )
                    .run_if(resource_exists::<Stage>),
            );
    }
}

/// Keys and stand-ins that also a run without a picture needs.
pub struct StandInPlugin;

impl Plugin for StandInPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Fallbacks>().init_resource::<PauseMenu>().add_systems(
            Update,
            (
                input::read,
                input::play_keys.run_if(|f: Res<Fallbacks>| f.keys),
                stand_in_pause.run_if(|f: Res<Fallbacks>| f.keys),
                stand_in_sky.run_if(|f: Res<Fallbacks>| f.sky),
            )
                .chain()
                .in_set(Phase::Input)
                .run_if(resource_exists::<Game>),
        );
    }
}
