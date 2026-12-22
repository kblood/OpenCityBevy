//! Joins the rules to the game: the clock and the weather in `Phase::Think`, effects in `Phase::React`, all drawing in
//! `Phase::Show`. The order of plugins does not matter, but Bevy's own come first.

use crate::{
    far,
    fx::{self, Burst, CarLamps, Pool, Spot},
    look::{self, Air, FIRST_HOUR},
    mesh::Shape,
    roads::Roads,
    signals::{self, Layout},
    signs,
    wants::*,
    weather::{self, Kind, Skies, Strike},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, NoFrustumCulling},
    },
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    math::{DVec2, DVec3},
    mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues},
    pbr::{MaterialPipeline, MaterialPipelineKey, PbrPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat,
        TextureUsages, VertexFormat,
    },
    shader::ShaderRef,
};
use oc_contract::{
    Body, Cast, Clock, Crash, Effect, Filming, Fx, OnRoad, Pedals, Phase, Player, Restored, SaveParts, Saving, Town, Vehicle, View, Weather,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// [`Light`] is ready after this set, in `Phase::Show`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Lit;

pub struct SkyPlugin;
impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Light>()
            .init_resource::<Picture>()
            .init_resource::<Beacons>()
            .init_resource::<Flashes>()
            .init_resource::<Veil>()
            .init_resource::<Signals>()
            .init_resource::<Posts>()
            .init_resource::<Here>()
            .init_resource::<Indoors>()
            .init_resource::<SceneAir>()
            .init_resource::<Sky>()
            .init_resource::<Effects>()
            .init_resource::<Streets>()
            .add_message::<SkyOrder>()
            .add_message::<Lightning>()
            .add_message::<Firework>()
            .configure_sets(Update, Lit.in_set(Phase::Show))
            .add_systems(
                Update,
                (
                    go_on.in_set(Phase::Think),
                    (save, restore, effects, skids, show_smoke).chain().in_set(Phase::React),
                    (open_town.run_if(resource_added::<Town>), street_name).chain().in_set(Phase::Show),
                    show_light.in_set(Lit),
                ),
            );
        // Without a renderer only the rules run.
        if app.is_plugin_added::<PbrPlugin>() {
            app.add_plugins(MaterialPlugin::<SkyMaterial>::default()).add_systems(
                Update,
                (set_stage.run_if(resource_added::<Town>), draw).chain().after(street_name).after(Lit).in_set(Phase::Show),
            );
        }
    }
}

// ---- the clock and the weather ------------------------------------------------------------------------------------------

const SEED: u64 = 1704;

#[derive(Resource)]
struct Sky {
    skies: Skies,
    begun: bool,
    drift: DVec2,
    drops: DVec3,
    fall: Vec3,
    /// Something is over the camera; looked up a few times a second.
    roof: bool,
    look_up: f32,
}
impl Default for Sky {
    fn default() -> Sky {
        let (drift, drops) = (DVec2::ZERO, DVec3::ZERO);
        Sky { skies: Skies::new(SEED), begun: false, drift, drops, fall: Vec3::NEG_Y, roof: false, look_up: 0.0 }
    }
}

fn go_on(
    mut sky: ResMut<Sky>,
    mut clock: ResMut<Clock>,
    mut weather: ResMut<Weather>,
    mut orders: MessageReader<SkyOrder>,
    mut lightning: MessageWriter<Lightning>,
    mut new: Local<Vec<Strike>>,
) {
    let sky = &mut *sky;
    if !sky.begun {
        sky.begun = true;
        clock.hour = FIRST_HOUR;
    }
    for order in orders.read() {
        if let Some(hour) = order.hour {
            let hour = hour.rem_euclid(24.0);
            clock.day += (hour < clock.hour) as u32;
            clock.hour = hour;
        }
        match order.weather.as_deref() {
            None => {}
            Some("plan") => sky.skies.release(),
            Some(name) => match Kind::named(name) {
                Some(kind) => sky.skies.order(kind, order.seconds, true),
                None => warn!("no such weather: {name}"),
            },
        }
    }
    let dt = clock.dt;
    let Clock { day, hour, .. } = &mut *clock;
    look::tick(day, hour, dt);

    new.clear();
    sky.skies.advance(dt, &mut new);
    lightning.write_batch(new.iter().map(|s| Lightning { distance: s.distance, strength: s.power }));

    let air = sky.skies.air();
    *weather = Weather { rain: air.rain, fog: air.fog, cloud: air.cloud, wet: air.wet, wind: air.wind };
    sky.drift += air.wind.as_dvec2() * 0.0014 * dt as f64;
    sky.fall = fall(&air);
    let come = sky.drops + sky.fall.as_dvec3() / far::RAIN_BOX.as_dvec3() * dt as f64;
    sky.drops = come - come.floor();
}

#[derive(Serialize, Deserialize)]
struct Save {
    day: u32,
    hour: f32,
    weather: weather::Saved,
}
const KEY: &str = "sky";

fn save(mut asked: MessageReader<Saving>, sky: Res<Sky>, clock: Res<Clock>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() > 0 {
        let save = Save { day: clock.day, hour: clock.hour, weather: sky.skies.saved() };
        match serde_json::to_value(save) {
            Ok(v) => drop(parts.0.insert(KEY.into(), v)),
            Err(e) => error!("sky: not saved: {e}"),
        }
    }
}

fn restore(mut told: MessageReader<Restored>, mut sky: ResMut<Sky>, mut clock: ResMut<Clock>, parts: Res<SaveParts>) {
    if told.read().count() == 0 {
        return;
    }
    let Some(part) = parts.0.get(KEY) else { return };
    match Save::deserialize(part) {
        Ok(s) => {
            (clock.day, clock.hour) = (s.day, s.hour.rem_euclid(24.0));
            sky.begun = true;
            sky.skies = Skies::resume(SEED ^ (((s.day as u64) << 8) | s.hour as u64), s.weather);
        }
        Err(e) => warn!("sky: its part of the save is not readable: {e}"),
    }
}

// ---- effects ------------------------------------------------------------------------------------------------------------

#[derive(Resource, Default)]
struct Effects(Pool);

/// Farther away nobody sees them.
const SEEN: f32 = 160.0;

fn burst(kind: Fx) -> Burst {
    match kind {
        Fx::Muzzle => Burst::Muzzle,
        Fx::Tracer => Burst::Tracer,
        Fx::Dust => Burst::Dust,
        Fx::Spark => Burst::Spark,
        Fx::Glass => Burst::Glass,
        Fx::Smoke => Burst::Smoke,
        Fx::Flame => Burst::Flame,
        Fx::Splash => Burst::Splash,
        Fx::Skid => Burst::Skid,
        Fx::Blast => Burst::Blast,
    }
}

fn effects(
    clock: Res<Clock>,
    view: Res<View>,
    weather: Res<Weather>,
    sky: Res<Sky>,
    town: Option<Res<Town>>,
    mut asked: MessageReader<Effect>,
    mut crashes: MessageReader<Crash>,
    mut fireworks: MessageReader<Firework>,
    mut pool: ResMut<Effects>,
) {
    let pool = &mut pool.0;
    pool.step(clock.dt, weather.wind);
    for e in asked.read() {
        let reach = if e.kind == Fx::Blast { 3.0 * SEEN } else { SEEN };
        if e.at.distance(view.eye) < reach || e.kind == Fx::Tracer {
            pool.burst(burst(e.kind), e.at, e.way, e.size);
        }
    }
    for f in fireworks.read() {
        pool.firework(f.at, f.colour, f.size);
    }
    for c in crashes.read().filter(|c| c.speed > 3.0 && c.at.distance(view.eye) < SEEN) {
        let hard = (c.speed / 9.0).min(2.0);
        pool.burst(Burst::Spark, c.at, Vec3::Y, hard);
        if c.speed > 7.0 {
            pool.burst(Burst::Dust, c.at, Vec3::Y, hard);
        }
    }
    if let Some(town) = town.filter(|_| weather.rain > 0.05 && view.eye.y < 14.0 && !sky.roof) {
        pool.rain(view.eye, view.forward, weather.rain, clock.dt, |p| {
            let ground = town.solids.ground(p, view.eye.y, 0.0);
            (town.solids.ceiling(p, ground + 0.5) > 60.0).then_some(ground)
        });
    }
}

/// Tyres that slide sideways or are locked draw black lines, and smoke on a dry road.
fn skids(
    weather: Res<Weather>,
    view: Res<View>,
    cars: Query<(Entity, &Body, &Pedals, Option<&TyreSmoke>), (With<Vehicle>, OnRoad)>,
    mut pool: ResMut<Effects>,
    mut last: Local<HashMap<Entity, [Vec3; 2]>>,
) {
    last.retain(|e, _| cars.contains(*e));
    for (id, body, pedals, smoke) in &cars {
        let ahead = crate::mesh::facing(body.yaw);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let (along, side) = (body.velocity.dot(ahead), body.velocity.dot(right));
        let slides = side.abs() > 2.4 || pedals.handbrake && along.abs() > 3.0;
        if !slides || body.velocity.y.abs() > 1.5 || body.at.distance(view.eye) > 90.0 {
            last.remove(&id);
            continue;
        }
        let rear = body.at - ahead * body.half.z * 0.62;
        let now = [rear - right * body.half.x * 0.8, rear + right * body.half.x * 0.8];
        let old = *last.entry(id).or_insert(now);
        let moved = old[0].distance(now[0]);
        if moved < 0.5 {
            continue;
        }
        last.insert(id, now);
        if moved > 4.0 {
            continue;
        }
        let dry = 1.0 - 0.7 * weather.wet;
        for (from, to) in old.into_iter().zip(now) {
            pool.0.skid(from, to, 0.11, 0.75 * dry);
        }
        if along.hypot(side) > 7.0 && dry > 0.6 {
            let way = Vec3::Y * 0.5 + body.velocity * 0.15;
            if let Some(own) = smoke {
                for at in now {
                    pool.0.coloured(at + Vec3::Y * 0.2, way, own.colour);
                }
            } else {
                pool.0.burst(Burst::Smoke, now[0].midpoint(now[1]) + Vec3::Y * 0.2, way, 0.3);
            }
        }
    }
}

/// The smoke of a car on the workshop's lift, to be looked at.
fn show_smoke(clock: Res<Clock>, cars: Query<(&Body, &TyreSmoke)>, mut pool: ResMut<Effects>, mut wait: Local<f32>) {
    let Some((body, smoke)) = cars.iter().find(|c| c.1.shown) else { return };
    *wait -= clock.dt;
    if *wait > 0.0 {
        return;
    }
    *wait = 0.16;
    let ahead = crate::mesh::facing(body.yaw);
    let side = Vec3::new(-ahead.z, 0.0, ahead.x) * body.half.x * 0.8;
    for side in [-side, side] {
        pool.0.coloured(body.at - ahead * body.half.z * 0.7 + side + Vec3::Y * 0.2, Vec3::Y * 0.6 - ahead * 1.2, smoke.colour);
    }
}

// ---- the city's signs and signals ---------------------------------------------------------------------------------------

/// What this crate knows about the streets. Empty until there is a `Town`.
#[derive(Resource, Default)]
struct Streets {
    roads: Roads,
    layout: Layout,
    signs: Option<signs::Signs>,
}

fn open_town(town: Res<Town>, mut streets: ResMut<Streets>, mut posts: ResMut<Posts>) {
    let roads = Roads::read(&town.folder).unwrap_or_else(|e| {
        warn!("no street names, traffic signs or signals: {e}");
        Roads::default()
    });
    let mut boards = signs::read(include_str!("../../../assets/sky/signs.json")).unwrap_or_else(|e| {
        error!("{e}");
        Vec::new()
    });
    // The bus stops, the stations of the hanging tram and the ferry's landings.
    boards.extend(signs::read(include_str!("../../../assets/transit/signs.json")).unwrap_or_else(|e| {
        error!("{e}");
        Vec::new()
    }));
    let layout = signals::layout(&town.city, &roads);
    let signs = signs::build(&town.city, &town.solids, &roads, &boards, &layout);
    let [boards, names, traffic, billboards] = signs.count;
    info!("signs: {boards} boards, {names} street names, {traffic} traffic signs, {billboards} billboards");
    posts.0 = signs.solids.clone();
    *streets = Streets { roads, layout, signs: Some(signs) };
}

fn street_name(view: Res<View>, time: Res<Time>, streets: Res<Streets>, mut here: ResMut<Here>, mut wait: Local<f32>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.5;
    if let Some(name) = streets.roads.street_at(Vec2::new(view.eye.x, view.eye.z), 15.0).filter(|n| here.0 != *n) {
        here.0 = name.into();
    }
}

fn fall(air: &Air) -> Vec3 {
    Vec3::new(air.wind.x, -10.0 - 4.0 * air.rain, air.wind.y)
}

// ---- light --------------------------------------------------------------------------------------------------------------

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Vehicle, Option<&'static Pedals>, Has<Cast>), OnRoad>;

fn lamps_of(id: Entity, body: &Body, car: &Vehicle, pedals: Option<&Pedals>, player: Option<Entity>) -> CarLamps {
    let ahead = body.velocity.dot(crate::mesh::facing(body.yaw));
    CarLamps {
        at: body.at,
        yaw: body.yaw,
        half: body.half,
        on: car.lights,
        brake: pedals.is_some_and(|p| p.drive < 0.0 && ahead > 0.5 || p.handbrake),
        blinker: car.blinker,
        siren: car.siren,
        beam: player.is_some() && car.seats[0] == player,
        own: id.index_u32(),
    }
}

fn show_light(
    mut sky: ResMut<Sky>,
    mut light: ResMut<Light>,
    clock: Res<Clock>,
    view: Res<View>,
    time: Res<Time>,
    town: Option<Res<Town>>,
    (pool, flashes): (Res<Effects>, Res<Flashes>),
    (room, scene, filming): (Res<Indoors>, Res<SceneAir>, Option<Res<Filming>>),
    cars: Cars,
) {
    let filming = filming.map_or_else(default, |f| *f);
    sky.look_up -= time.delta_secs();
    // In photo mode time stands still and the camera moves.
    if let Some(town) = town.filter(|_| sky.look_up <= 0.0 || clock.dt == 0.0) {
        sky.look_up = 0.2;
        sky.roof = town.solids.ceiling(Vec2::new(view.eye.x, view.eye.z), view.eye.y) < 60.0;
    }
    let mut air = scene.0.and_then(Air::of).unwrap_or_else(|| sky.skies.air());
    air.flash *= flashes.0.clamp(0.0, 1.0);
    let look = look::look(clock.hour, &air);
    // In a sequence the game's sky waits; its rain still falls, by the sequence's own clock.
    let (fall, drops) = if filming.on {
        let fall = fall(&air);
        let come = fall.as_dvec3() / far::RAIN_BOX.as_dvec3() * clock.seconds;
        (fall, come - come.floor())
    } else {
        (sky.fall, sky.drops)
    };
    let sirens: Vec<Spot> = cars
        .iter()
        .filter(|c| flashes.0 >= 0.5 && c.2.siren && !filming.hides(c.4) && c.1.at.distance(view.eye) < 120.0)
        .filter_map(|(id, body, car, pedals, _)| lamps_of(id, body, car, pedals, None).flash(clock.seconds, look.night))
        .collect();
    *light = Light {
        look,
        drift: Vec4::new(sky.drift.x as f32, sky.drift.y as f32, sky.roof as u8 as f32, 0.0),
        spots: pool.0.spots(view.eye, &sirens),
        drops: drops.as_vec3().extend(look.rain),
        fall,
        filter: light.filter,
        room: room.0,
    };
}

// ---- drawing ------------------------------------------------------------------------------------------------------------

/// `struct Look` in `assets/sky/sky.wesl`.
#[derive(ShaderType, Clone, Copy, Debug)]
struct Block {
    rows: [Vec4; BLOCK],
}

/// One material for all this crate draws.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct SkyMaterial {
    #[uniform(0)]
    block: Block,
    #[texture(1)]
    #[sampler(2)]
    atlas: Handle<Image>,
}

// The same ids as the game's other material has.
const NORMAL_EXTRA: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);

impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef {
        "sky/sky.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "sky/sky.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            NORMAL_EXTRA.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            COLOUR_CODE.at_shader_location(3),
        ])?];
        // Sprites, wings and drops are seen from both sides.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// What moves by itself in the shader or changes each frame.
#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    Dome,
    Rain,
    Birds,
    /// Skyline and boats.
    Far,
    /// Effects and lamps, new each frame.
    Moving,
}
/// Signs and poles in one square of the ground.
#[derive(Component)]
struct Patch(Vec2);

#[derive(Resource)]
struct Stage {
    material: Handle<SkyMaterial>,
    moving: Handle<Mesh>,
    shape: Shape,
}

/// Quads in the moving mesh, at most.
const MOVING: usize = 2400;
/// Cars whose lamps are drawn.
const CARS: usize = 40;

fn mesh(shape: Shape, usage: RenderAssetUsages) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, usage)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, shape.at)
        .with_inserted_attribute(NORMAL_EXTRA, VertexAttributeValues::Snorm8x4(shape.normal))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, shape.uv)
        .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(shape.colour))
        .with_inserted_indices(Indices::U32(shape.index))
}

/// Puts everything that is made once on the stage.
fn set_stage(
    town: Res<Town>,
    mut streets: ResMut<Streets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    mut commands: Commands,
) {
    let Some(signs) = &mut streets.signs else { return };
    let atlas = &signs.atlas;
    let mut image = Image::new_uninit(
        Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(atlas.levels.concat());
    image.texture_descriptor.mip_level_count = atlas.levels.len() as u32;
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    let material = materials.add(SkyMaterial { block: Block { rows: Light::default().block() }, atlas: images.add(image) });

    let fixed = RenderAssetUsages::RENDER_WORLD;
    for (_, shape) in std::mem::take(&mut signs.patches).0 {
        let (low, high) = shape.bounds();
        let middle = (low + high) / 2.0;
        commands.spawn((
            Mesh3d(meshes.add(mesh(shape, fixed))),
            MeshMaterial3d(material.clone()),
            Aabb::from_min_max(low, high),
            NoAutoAabb,
            Patch(Vec2::new(middle.x, middle.z)),
        ));
    }
    let mut boats = far::skyline(&town.city);
    boats.add(far::sea_things());
    let mut nothing = Shape::default();
    nothing.quad([Vec3::ZERO; 4], Vec3::Y, [0.0; 4], crate::mesh::Paint::new(0, 0));
    let moving = meshes.add(mesh(nothing, RenderAssetUsages::default()));
    for (part, handle) in [
        (Part::Dome, meshes.add(mesh(far::dome(), fixed))),
        (Part::Rain, meshes.add(mesh(far::rain(), fixed))),
        (Part::Birds, meshes.add(mesh(far::birds(), fixed))),
        (Part::Far, meshes.add(mesh(boats, fixed))),
        (Part::Moving, moving.clone()),
    ] {
        commands.spawn((Mesh3d(handle), MeshMaterial3d(material.clone()), NoFrustumCulling, part));
    }
    commands.insert_resource(Stage { material, moving, shape: Shape::default() });
}

#[allow(clippy::type_complexity)]
fn draw(
    (clock, view, light, picture, veil): (Res<Clock>, Res<View>, Res<Light>, Res<Picture>, Res<Veil>),
    (sky, streets, signals, pool, beacons): (Res<Sky>, Res<Streets>, Res<Signals>, Res<Effects>, Res<Beacons>),
    stage: Option<ResMut<Stage>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    (cars, filming): (Cars, Option<Res<Filming>>),
    player: Query<Entity, With<Player>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility), Without<Patch>>,
    mut patches: Query<(&Patch, &mut Visibility)>,
) {
    let (Some(mut stage), Some(signs)) = (stage, &streets.signs) else { return };
    let (eye, seconds, look) = (view.eye, clock.seconds, &light.look);
    let forward = view.forward.normalize_or(Vec3::Z);
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let axes = [right, right.cross(forward)];
    let player = player.iter().next();

    // ---- cars, the nearest first
    let filming = filming.map_or_else(default, |f| *f);
    let mut near: Vec<(f32, CarLamps)> = cars
        .iter()
        .filter(|c| !filming.hides(c.4))
        .map(|(id, body, car, pedals, _)| (body.at.distance_squared(eye), lamps_of(id, body, car, pedals, player)))
        .filter(|(d, c)| *d < 140.0 * 140.0 && (c.on || c.brake || c.siren || c.blinker != 0))
        .collect();
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(CARS);

    // ---- what is new each frame
    let mut shape = std::mem::take(&mut stage.shape);
    shape.clear();
    let dark = look.night.max(look.lamps * 0.5);
    for (_, car) in &near {
        car.draw(seconds, dark, eye, axes, &signs.atlas, &mut shape);
    }
    streets.layout.light(&streets.layout.lamps(&signals, seconds), seconds, look.night, eye, axes, &signs.atlas, &mut shape);
    pool.0.draw(eye, axes, &signs.atlas, &mut shape);
    let beacon = far::beacon(seconds) * dark;
    if beacon > 0.05 {
        fx::halo(&mut shape, eye, far::BEACON, 11.0, [255, 246, 214], beacon, axes, &signs.atlas);
    }
    let haze = look.haze(eye.y);
    for &(at, colour) in beacons.0.iter().filter(|_| dark > 0.05) {
        let far = eye.distance(at);
        if far < haze.1 {
            let [_, r, g, b] = colour.to_be_bytes();
            fx::halo(&mut shape, eye, at, 0.35 + far * 0.004, [r, g, b], dark, axes, &signs.atlas);
        }
    }
    for s in sky.skies.strikes.iter().filter(|s| s.distance < 3500.0) {
        let bright = s.flash(sky.skies.now());
        if bright > 0.1 {
            fx::bolt(&mut shape, eye, s.way(), (s.seconds * 4.0) as u64, (bright * 1.6).min(1.0), &signs.atlas);
        }
    }
    shape.cut(MOVING);
    let anything = shape.quads() > 0;
    if let Some(mut m) = meshes.get_mut(&stage.moving).filter(|_| anything) {
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, shape.at.clone());
        m.insert_attribute(NORMAL_EXTRA, VertexAttributeValues::Snorm8x4(shape.normal.clone()));
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, shape.uv.clone());
        m.insert_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(shape.colour.clone()));
        m.insert_indices(Indices::U32(shape.index.clone()));
    }
    stage.shape = shape;

    // ---- the light
    if let Some(mut m) = materials.get_mut(&stage.material) {
        let rows = &mut m.block.rows;
        *rows = light.block();
        (rows[5].w, rows[4].w) = haze;
        rows[2].w = (seconds % 3600.0) as f32;
        rows[3].w = picture.dither as u8 as f32;
        rows[6] = picture.size.extend(picture.snap).extend(0.0);
        if let Some((_, car)) = near.iter().find(|(_, c)| c.beam && c.on) {
            let ahead = car.way();
            rows[7] = (car.at + ahead * car.half.z + Vec3::Y * 0.7).extend(dark);
            rows[8] = (ahead - Vec3::Y * 0.1).normalize().extend(0.0);
        }
        veil.over(rows);
    }

    // ---- what is seen at all
    let shown = |yes: bool| if yes { Visibility::Inherited } else { Visibility::Hidden };
    for (part, mut place, mut visible) in &mut parts {
        if *part == Part::Dome {
            place.translation = eye;
        }
        visible.set_if_neq(shown(match part {
            Part::Dome | Part::Far => true,
            Part::Rain => look.rain > 0.01,
            Part::Birds => look.night < 0.75 && look.rain < 0.75 && look.fog_end > 200.0,
            Part::Moving => anything,
        }));
    }
    let reach = look.fog_end.min(430.0) + 115.0;
    for (patch, mut visible) in &mut patches {
        visible.set_if_neq(shown(patch.0.distance(Vec2::new(eye.x, eye.z)) < reach));
    }
}

#[cfg(test)]
mod tests;
