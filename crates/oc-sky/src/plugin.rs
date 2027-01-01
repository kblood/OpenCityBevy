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
    snow::Tracks,
    wants::*,
    weather::{self, Kind, Skies, Strike},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, NoFrustumCulling},
    },
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    math::{DVec2, DVec3},
    mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues},
    pbr::{MaterialPipeline, MaterialPipelineKey, MeshPipelineKey, PbrPlugin},
    prelude::*,
    reflect::TypePath,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, AsBindGroupError, BindGroupBuilder, BindGroupLayout, BindGroupLayoutEntry, BindingType, BlendComponent,
            BlendFactor, BlendOperation, BlendState, BufferBindingType, Extent3d, RenderPipelineDescriptor, SamplerBindingType,
            ShaderStages, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
            TextureViewDimension, UniformBuffer, UnpreparedBindingResource, VertexFormat,
        },
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
    shader::ShaderRef,
};
use oc_contract::{
    Body, Cast, Clock, Crash, Dead, Effect, Filming, Fired, Fx, OnRoad, Pedals, Person, Phase, Player, Restored, SaveParts, Saving, Seated,
    Town, Unstarted, Vehicle, View, Weather,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// [`Light`] is ready after this set, in `Phase::Show`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Lit;
/// Here the sky is drawn, in `Phase::Show`: what core writes into [`Picture`] before it counts in the same frame.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Drawn;

pub struct SkyPlugin;
impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Light>()
            .init_resource::<Seasons>()
            .init_resource::<SeasonEase>()
            .init_resource::<Told>()
            .init_resource::<Picture>()
            .init_resource::<Beacons>()
            .init_resource::<Beams>()
            .init_resource::<Flashes>()
            .init_resource::<Veil>()
            .init_resource::<Signals>()
            .init_resource::<Posts>()
            .init_resource::<Here>()
            .init_resource::<Indoors>()
            .init_resource::<SceneAir>()
            .init_resource::<Sky>()
            .init_resource::<Effects>()
            .init_resource::<Snowed>()
            .init_resource::<Streets>()
            .add_message::<SkyOrder>()
            .add_message::<Lightning>()
            .add_message::<Fired>()
            .add_message::<Firework>()
            .configure_sets(Update, Lit.in_set(Phase::Show))
            .add_systems(
                Update,
                (
                    go_on.in_set(Phase::Think),
                    (save, restore, effects, holes, skids, wheels, wind, show_smoke, winter).chain().in_set(Phase::React),
                    (open_town.run_if(resource_added::<Town>), street_name).chain().in_set(Phase::Show),
                    show_light.in_set(Lit),
                ),
            );
        // Without a renderer only the rules run.
        if app.is_plugin_added::<PbrPlugin>() {
            app.init_resource::<Live>().add_plugins(MaterialPlugin::<SkyMaterial>::default()).add_systems(
                Update,
                (set_stage.run_if(resource_added::<Town>), draw.in_set(Drawn)).chain().after(street_name).after(Lit).in_set(Phase::Show),
            );
            // Without a graphics card there is nothing to build.
            if let Some(render) = app.get_sub_app_mut(RenderApp) {
                render
                    .init_resource::<LiveBuffers>()
                    .add_systems(ExtractSchedule, extract_live)
                    .add_systems(Render, write_live.before(RenderSystems::PrepareAssets));
                app.add_systems(Startup, warm_up);
            }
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

/// Whether the seasons are on, and the lock in the settings (an index into `season::LOCKS`). Off, the sky is the old one.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Seasons {
    pub on: bool,
    pub lock: usize,
}

/// The season as the sky shows it, faded over a few seconds when it changes (see `season::Ease`). Written by the sky every frame; the
/// sea's swell reads it.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct SeasonEase(pub crate::season::Ease);

fn go_on(
    mut sky: ResMut<Sky>,
    mut clock: ResMut<Clock>,
    mut weather: ResMut<Weather>,
    (season, told): (Option<Res<Season>>, Res<Told>),
    seasons: Res<Seasons>,
    mut orders: MessageReader<SkyOrder>,
    mut lightning: MessageWriter<Lightning>,
    mut new: Local<Vec<Strike>>,
) {
    let sky = &mut *sky;
    if !sky.begun {
        sky.begun = true;
        clock.hour = FIRST_HOUR;
    }
    if told.0 {
        orders.clear();
        let (dt, wind) = (clock.dt, weather.wind);
        let air = Air {
            rain: weather.rain,
            fog: weather.fog,
            cloud: weather.cloud,
            wet: weather.wet,
            wind,
            snow: weather.snow,
            cover: weather.cover,
            cold: weather.cold,
            ..default()
        };
        let Clock { day, hour, .. } = &mut *clock;
        look::tick(day, hour, dt);
        sky.drift_on(&air, dt);
        return;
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
    // Nobody has said yet how much winter there is: a day of snow from a save waits for that.
    if let Some(season) = season {
        sky.skies.set_season(*season);
    }
    // While the seasons are on, the turns of the weather pick from that season's odds (or the lock's).
    sky.skies.set_odds(seasons.on.then(|| crate::season::season_now(clock.day, seasons.lock)));
    let dt = clock.dt;
    let Clock { day, hour, .. } = &mut *clock;
    look::tick(day, hour, dt);

    new.clear();
    sky.skies.advance(dt, &mut new);
    lightning.write_batch(new.iter().map(|s| Lightning { distance: s.distance, strength: s.power }));

    let air = sky.skies.air();
    *weather = Weather {
        rain: air.rain,
        fog: air.fog,
        cloud: air.cloud,
        wet: air.wet,
        wind: air.wind,
        snow: air.snow,
        cover: air.cover,
        cold: air.cold,
    };
    sky.drift_on(&air, dt);
}

impl Sky {
    /// Clouds and drops go on with the wind.
    fn drift_on(&mut self, air: &Air, dt: f32) {
        self.drift += air.wind.as_dvec2() * 0.0014 * dt as f64;
        self.fall = fall(air);
        let come = self.drops + come(air) * dt as f64;
        self.drops = come - come.floor();
    }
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
    (picture, flashes): (Res<Picture>, Res<Flashes>),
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
        // Fewer sparks in the smallest picture. The light goes through roofs, so there is none while the camera is under one.
        let glow = if sky.roof { 0.0 } else { flashes.0.clamp(0.0, 1.0) };
        pool.firework(f.at, f.colour, f.size, picture.size.y > 200.0, glow);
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
        // Snow shows no rubber, and nothing burns on it.
        let dry = 1.0 - (0.7 * weather.wet).max(0.85 * weather.cover);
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

/// Bullet marks a frame, at most, and how far off one still sees them.
const HOLES: usize = 4;
const HOLES_SEEN: f32 = 60.0;

/// Shots that end in a wall or in the ground leave a mark there that fades.
fn holes(view: Res<View>, town: Option<Res<Town>>, mut shots: MessageReader<Fired>, mut pool: ResMut<Effects>) {
    let Some(town) = town else {
        shots.clear();
        return;
    };
    let near = |s: &&Fired| s.hit.is_none() && s.to.distance_squared(view.eye) < HOLES_SEEN * HOLES_SEEN;
    for shot in shots.read().filter(near).take(HOLES) {
        if let Some((at, normal)) = wall_hit(&town.solids, shot.from, shot.to) {
            pool.0.hole(at, normal);
        }
    }
}

/// Where the city stopped a shot, and which way that wall looks. Nothing if a car or the air did.
fn wall_hit(solids: &oc_city::collide::World, from: Vec3, to: Vec3) -> Option<(Vec3, Vec3)> {
    let long = from.distance(to);
    let way = (to - from).normalize_or_zero();
    if way == Vec3::ZERO {
        return None;
    }
    let cast = |from: Vec3| from + way * solids.sweep(from, way, long + 0.6, 0.0);
    let at = cast(from);
    if at.y < -0.5 || (from.distance(at) - long).abs() > 0.4 {
        return None;
    }
    // Two more rays beside it give the plane it hit. At an edge they miss it, and the mark just faces the shooter.
    let (a, b) = way.any_orthonormal_pair();
    let normal = (cast(from + a * 0.03) - at).cross(cast(from + b * 0.03) - at).normalize_or_zero();
    let slant = normal.dot(way);
    let normal = if slant.abs() < 0.12 { -way } else { -normal * slant.signum() };
    Some((at, normal))
}

/// Cars whose wheels and tailpipes throw something, the nearest first, and how often each does.
const WHEELS: usize = 6;
const WHEELS_SEEN: f32 = 50.0;
const PUFF_EVERY: f32 = 0.14;

/// Exhaust while they stand or start, smoke from tyres that spin, spray on wet roads and dust off the paving.
fn wheels(
    clock: Res<Clock>,
    weather: Res<Weather>,
    view: Res<View>,
    picture: Res<Picture>,
    streets: Res<Streets>,
    cars: Query<(&Body, &Pedals, &Vehicle), (OnRoad, Without<Unstarted>)>,
    mut pool: ResMut<Effects>,
    mut wait: Local<f32>,
    mut near: Local<Vec<(f32, Body, Pedals)>>,
) {
    *wait -= clock.dt;
    if *wait > 0.0 || clock.dt <= 0.0 {
        return;
    }
    *wait = PUFF_EVERY;
    near.clear();
    // A bicycle has no tailpipe, and its thin tyres throw nothing.
    near.extend(cars.iter().filter(|(.., car)| !car.pedalled()).filter_map(|(body, pedals, car)| {
        let far = body.at.distance_squared(view.eye);
        let runs = car.lights || car.seats[0].is_some() || pedals.drive != 0.0 || body.velocity.length_squared() > 0.3;
        (runs && far < WHEELS_SEEN * WHEELS_SEEN).then_some((far, *body, *pedals))
    }));
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    for (_, body, pedals) in near.iter().take(if picture.quality == 0 { 2 } else { WHEELS }) {
        let ahead = crate::mesh::facing(body.yaw);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let speed = body.velocity.dot(ahead);
        if body.velocity.y.abs() > 1.5 {
            continue;
        }
        let rear = body.at - ahead * body.half.z * 0.62;
        let both = [rear - right * body.half.x * 0.8, rear + right * body.half.x * 0.8];
        if speed.abs() < 6.0 {
            let pipe = body.at - ahead * (body.half.z + 0.05) + right * body.half.x * 0.5 + Vec3::Y * 0.28;
            let hard = 0.8 + 0.6 * pedals.drive.abs();
            pool.0.burst(Burst::Exhaust, pipe, body.velocity * 0.5 - ahead * 0.7 * hard + Vec3::Y * 0.25, hard);
        }
        if pedals.drive > 0.95 && (0.2..4.5).contains(&speed) && body.half.y < 1.0 && weather.wet.max(weather.cover) < 0.4 {
            pool.0.burst(Burst::Smoke, both[0].midpoint(both[1]) + Vec3::Y * 0.15, Vec3::Y * 0.5 - ahead * 0.6, 0.25);
        }
        if speed.abs() > 6.0 {
            let paved = streets.paved.at(Vec2::new(rear.x, rear.z));
            let back = body.velocity * 0.25 + Vec3::Y * 1.1;
            for at in both {
                let at = at + Vec3::Y * 0.1;
                if weather.cover > 0.5 {
                    // Loose snow flies like water, and more of it where nobody clears it.
                    let much = if paved { 0.6 } else { 1.0 };
                    pool.0.burst(Burst::Spray, at, back, (speed.abs() / 25.0).min(0.6) * weather.cover * much);
                } else if !paved && weather.wet < 0.5 {
                    pool.0.burst(Burst::Dirt, at, back, (speed.abs() / 14.0).clamp(0.6, 1.5));
                } else if paved && weather.wet > 0.45 && speed.abs() > 8.0 {
                    pool.0.burst(Burst::Spray, at, back, (speed.abs() / 40.0).min(0.6) * weather.wet);
                }
            }
        }
    }
}

/// The wind takes leaves off the crowns near by and breaks waves at the quay.
fn wind(
    clock: Res<Clock>,
    weather: Res<Weather>,
    view: Res<View>,
    picture: Res<Picture>,
    town: Option<Res<Town>>,
    mut pool: ResMut<Effects>,
    mut crowns: Local<Vec<Vec3>>,
    mut turn: Local<(usize, f32, u32)>,
) {
    /// Trees looked at each time.
    const LOOKS: usize = 96;
    let Some(town) = town else { return };
    if town.is_added() {
        let of = |t: &oc_city::export::Tree| Vec3::new(t.x, 4.2 * t.scale, t.z);
        *crowns = town.city.tiles.iter().flat_map(|t| &t.trees).map(of).collect();
    }
    let blows = weather.wind.length();
    turn.1 -= clock.dt;
    if blows < 5.0 || weather.cover > 0.5 || turn.1 > 0.0 || clock.dt <= 0.0 || picture.quality == 0 {
        return;
    }
    turn.1 = 0.1;
    let flies = Vec3::new(weather.wind.x, 0.0, weather.wind.y);
    for _ in 0..LOOKS.min(crowns.len()) {
        turn.0 = (turn.0 + 1) % crowns.len();
        let at = crowns[turn.0];
        if at.distance_squared(view.eye) < 38.0 * 38.0 {
            pool.0.burst(Burst::Leaf, at, flies * 0.3, 1.0);
        }
    }
    // The quay runs along x = 611 from the beach to the south end.
    if blows > 8.0 && (560.0..700.0).contains(&view.eye.x) && view.eye.y < 40.0 {
        turn.2 = turn.2.wrapping_add(1);
        let mut roll = crate::Roll(turn.2 as u64);
        let z = view.eye.z + view.forward.z * 20.0 + roll.both() * 45.0;
        if roll.unit() < 0.35 && (-140.0..605.0).contains(&z) {
            let up = Vec3::Y * (3.0 + 0.25 * blows * roll.unit());
            pool.0.burst(Burst::Spray, Vec3::new(612.3, -1.0, z), up - Vec3::X * 0.8, 1.0 + blows * 0.05);
        }
    }
}

/// Tracks in the snow.
#[derive(Resource, Default)]
struct Snowed(Tracks);

/// Who and what trod the snow last, and where.
#[derive(Default)]
struct Treads {
    wait: f32,
    /// How often this has run, for breath.
    turns: u32,
    near: Vec<(f32, Entity, Body, bool)>,
    feet: HashMap<Entity, (Vec3, bool)>,
    wheels: HashMap<Entity, [Vec3; 2]>,
}
const TREAD_EVERY: f32 = 0.1;
/// People who leave footprints and whose breath is seen, the nearest first; and cars that leave ruts.
const FEET: usize = 7;
const FEET_SEEN: f32 = 25.0;
const BREATH_SEEN: f32 = 12.0;
const RUTTERS: usize = 3;
const RUTTERS_SEEN: f32 = 60.0;

/// In the cold: breath, footprints and ruts, all only near the camera, ten times a second, and none in the smallest picture.
fn winter(
    (clock, weather, view, picture): (Res<Clock>, Res<Weather>, Res<View>, Res<Picture>),
    town: Option<Res<Town>>,
    people: Query<(Entity, &Body), (With<Person>, Without<Seated>, Without<Dead>)>,
    cars: Query<(Entity, &Body, &Vehicle), OnRoad>,
    (mut pool, mut tracks): (ResMut<Effects>, ResMut<Snowed>),
    mut treads: Local<Treads>,
) {
    let t = &mut *treads;
    t.wait -= clock.dt;
    if t.wait > 0.0 || clock.dt <= 0.0 {
        return;
    }
    t.wait = TREAD_EVERY;
    t.turns = t.turns.wrapping_add(1);
    tracks.0.step(TREAD_EVERY, weather.snow);
    let Some(town) = town.filter(|_| weather.cold > 0.5 && picture.quality > 0) else { return };
    let solids = &town.solids;
    let lies = weather.cover > 0.3;

    // ---- people
    t.near.clear();
    t.near.extend(people.iter().filter_map(|(id, body)| {
        let far = body.at.distance_squared(view.eye);
        (far < FEET_SEEN * FEET_SEEN).then_some((far, id, *body, false))
    }));
    t.near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    t.near.truncate(FEET);
    t.feet.retain(|id, _| t.near.iter().any(|n| n.1 == *id));
    for (far, id, body, _) in &t.near {
        // Somebody who runs breathes twice as fast, and no two at once.
        let every = if body.velocity.length_squared() > 12.0 { 13 } else { 26 };
        if *far < BREATH_SEEN * BREATH_SEEN && (t.turns + id.index_u32() * 7).is_multiple_of(every) {
            let ahead = crate::mesh::facing(body.yaw);
            let mouth = body.at + Vec3::Y * body.half.y * 1.76 + ahead * 0.18;
            // One's own, seen through one's own eyes, is smaller: it must not hide the street.
            let size = if mouth.distance_squared(view.eye) < 0.7 * 0.7 { 0.4 } else { 1.0 };
            pool.0.burst(Burst::Breath, mouth, body.velocity * 0.7 + ahead * 0.6 + Vec3::Y * 0.1, size);
        }
        let (last, left) = *t.feet.entry(*id).or_insert((body.at, false));
        let moved = (body.at - last).with_y(0.0);
        if moved.length_squared() < 0.7 * 0.7 {
            continue;
        }
        t.feet.insert(*id, (body.at, !left));
        // Farther than that nobody walks in the time: they were put there.
        if lies
            && moved.length_squared() < 9.0
            && let Some(at) = snowed(solids, body.at)
        {
            tracks.0.print(at, moved, left);
        }
    }

    // ---- cars
    t.near.clear();
    t.near.extend(cars.iter().filter(|_| lies).filter_map(|(id, body, car)| {
        let far = body.at.distance_squared(view.eye);
        let rolls = body.velocity.with_y(0.0).length_squared() > 0.5;
        (rolls && far < RUTTERS_SEEN * RUTTERS_SEEN).then_some((far, id, *body, car.pedalled()))
    }));
    t.near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    t.near.truncate(RUTTERS);
    t.wheels.retain(|id, _| t.near.iter().any(|n| n.1 == *id));
    for (_, id, body, thin) in &t.near {
        let ahead = crate::mesh::facing(body.yaw);
        let rear = body.at - ahead * body.half.z * 0.62;
        let right = Vec3::new(-ahead.z, 0.0, ahead.x) * body.half.x * 0.8;
        let now = [rear - right, rear + right];
        let old = *t.wheels.entry(*id).or_insert(now);
        let moved = old[0].distance(now[0]).max(old[1].distance(now[1]));
        if moved < 2.5 {
            continue;
        }
        t.wheels.insert(*id, now);
        if moved > 9.0 || body.velocity.y.abs() > 1.5 {
            continue;
        }
        // Two wheels in a line leave one rut.
        let single = body.half.x < 0.55;
        let half = if *thin { 0.03 } else { (0.12 * body.half.x).clamp(0.06, 0.18) };
        for (from, to) in old.into_iter().zip(now).take(if single { 1 } else { 2 }) {
            let middle = if single { right } else { Vec3::ZERO };
            if let (Some(from), Some(to)) = (snowed(solids, from + middle), snowed(solids, to + middle)) {
                tracks.0.rut(from, to, half);
            }
        }
    }
}

/// Where that stands on the ground, if snow lies there: under the open sky and above the sea.
fn snowed(solids: &oc_city::collide::World, p: Vec3) -> Option<Vec3> {
    let flat = Vec2::new(p.x, p.z);
    let y = solids.ground(flat, p.y + 0.4, 0.0);
    let stands = (p.y - y).abs() < 0.25 && y > oc_city::outland::SEA + 0.4;
    (stands && solids.ceiling(flat, y + 0.5) > 60.0).then_some(p.with_y(y))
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
    paved: Paved,
}

/// Where wheels throw up no dust, in squares of 4 m.
#[derive(Default)]
struct Paved(Vec<bool>);
impl Paved {
    const SQUARE: f32 = 4.0;
    const SIDE: usize = 360;

    fn plan(city: &oc_city::export::City) -> Paved {
        let mut out = Paved(vec![false; Paved::SIDE * Paved::SIDE]);
        for t in &city.tiles {
            t.roads.iter().chain(&t.slabs).for_each(|r| out.fill([r.x0, r.z0, r.x1, r.z1], true));
        }
        // Lawns and verges lie on the blocks.
        for f in city.tiles.iter().flat_map(|t| &t.flats).filter(|f| f.kind != 0) {
            let (w, d) = (f.width / 2.0, f.depth / 2.0);
            out.fill([f.x - w, f.z - d, f.x + w, f.z + d], f.kind == 2);
        }
        out
    }
    fn index(v: f32) -> f32 {
        v / Paved::SQUARE + Paved::SIDE as f32 / 2.0
    }
    fn fill(&mut self, [x0, z0, x1, z1]: [f32; 4], yes: bool) {
        // The squares whose middle lies inside.
        let span = |a: f32, b: f32| {
            let edge = |v: f32| (Paved::index(v) + 0.5).floor().clamp(0.0, Paved::SIDE as f32) as usize;
            edge(a)..edge(b)
        };
        for z in span(z0, z1) {
            for x in span(x0, x1) {
                self.0[z * Paved::SIDE + x] = yes;
            }
        }
    }
    /// Without a city everything is paved.
    fn at(&self, p: Vec2) -> bool {
        let (x, z) = (Paved::index(p.x), Paved::index(p.y));
        let inside = x >= 0.0 && z >= 0.0 && x < Paved::SIDE as f32 && z < Paved::SIDE as f32;
        if inside { self.0.get(z as usize * Paved::SIDE + x as usize).copied().unwrap_or(true) } else { self.0.is_empty() }
    }
}

fn open_town(town: Res<Town>, mut streets: ResMut<Streets>, mut posts: ResMut<Posts>) {
    let roads = Roads::read(&town.folder).unwrap_or_else(|e| {
        warn!("no street names, traffic signs or signals: {e}");
        Roads::default()
    });
    let mut boards = signs::city().unwrap_or_else(|e| {
        error!("{e}");
        Vec::new()
    });
    // The bus stops, the stations of the hanging tram and the ferry's landings.
    boards.extend(signs::read(include_str!("../../../assets/transit/signs.json")).unwrap_or_else(|e| {
        error!("{e}");
        Vec::new()
    }));
    boards.extend(signs::places().unwrap_or_else(|e| {
        error!("{e}");
        Vec::new()
    }));
    let layout = signals::layout(&town.city, &roads);
    let signs = signs::build(&town.city, &town.solids, &roads, &boards, &layout);
    let [boards, names, traffic, billboards] = signs.count;
    info!("signs: {boards} boards, {names} street names, {traffic} traffic signs, {billboards} billboards");
    posts.0 = signs.solids.clone();
    *streets = Streets { roads, layout, signs: Some(signs), paved: Paved::plan(&town.city) };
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
/// How much of their box the drops cross in a second, or the flakes: those sink slowly, and between houses the wind takes them only
/// half as far.
fn come(air: &Air) -> DVec3 {
    if air.snow > air.rain {
        (Vec3::new(air.wind.x * 0.45, -1.3 - 0.6 * air.snow, air.wind.y * 0.45) / (far::RAIN_BOX * far::SNOW_BOX)).as_dvec3()
    } else {
        fall(air).as_dvec3() / far::RAIN_BOX.as_dvec3()
    }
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
        sign: car.for_hire(),
        beam: player.is_some() && car.seats[0] == player,
        own: id.index_u32(),
    }
}

fn show_light(
    mut sky: ResMut<Sky>,
    mut light: ResMut<Light>,
    clock: Res<Clock>,
    seasons: Res<Seasons>,
    mut ease: ResMut<SeasonEase>,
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
    let target = crate::season::Shown {
        dress: crate::season::dress(seasons.on, clock.day, clock.hour, seasons.lock),
        window: crate::season::window(seasons.on, clock.day, clock.hour, seasons.lock),
        swell: crate::season::swell(seasons.on, clock.day, clock.hour, seasons.lock),
    };
    let shown = ease.0.step((seasons.on, seasons.lock), clock.dt, target);
    let look = look::look_in(clock.hour, &air, shown.window);
    let dress = shown.dress;
    // In a sequence the game's sky waits; its rain still falls, by the sequence's own clock.
    let (fall, drops) = if filming.on {
        let come = come(&air) * clock.seconds;
        (fall(&air), come - come.floor())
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
        drift: Vec4::new(sky.drift.x as f32, sky.drift.y as f32, sky.roof as u8 as f32, look.cover),
        // The city's own smoke, fire and sparks stand still in a sequence and are left out, with the light they throw.
        spots: if filming.hides(false) { fx::brightest(sirens.iter(), view.eye) } else { pool.0.spots(view.eye, &sirens) },
        drops: drops.as_vec3().extend(look.rain - look.snow),
        fall,
        filter: light.filter,
        room: room.0,
        leaves: Vec4::from_array(dress.leaves),
        grass: Vec4::from_array(dress.grass),
        // x: how many crown texels fall away; y: how many meadow flowers stay shut (0 is every flower, as before the seasons);
        // z: how much of the grass turns grey before its tint (0 is the tint alone, as before); w: how much blossom (spring).
        bare: Vec4::new(dress.bare, 1.0 - dress.bloom, dress.desat, dress.blossom),
    };
}

// ---- drawing ------------------------------------------------------------------------------------------------------------

/// `struct Look` in `assets/sky/sky.wesl`.
#[derive(ShaderType, Clone, Copy, Debug)]
struct Block {
    rows: [Vec4; BLOCK],
}

/// One material for all this crate draws. It only names its picture: a material that changes makes Bevy extract and check every mesh
/// that wears it again. What changes from frame to frame is in [`Live`].
#[derive(Asset, TypePath, Debug, Clone)]
struct SkyMaterial {
    atlas: Handle<Image>,
    /// The card blends what it draws; else some of its pixels are left out.
    soft: bool,
}

/// The numbers of the shader for this frame. They go straight into buffers that the materials already hold.
#[derive(Resource, Clone, Copy, Debug)]
struct Live(Block);
impl Default for Live {
    fn default() -> Live {
        Live(Block { rows: Light::default().block() })
    }
}
impl Live {
    /// The last number of a row tells the shader whether the card blends.
    fn of(&self, soft: bool) -> Block {
        let Live(mut block) = *self;
        block.rows[6].w = soft as u8 as f32;
        block
    }
}

/// [`Live`] on the graphics card: for what has dots, and for what is blended.
#[derive(Resource)]
struct LiveBuffers([UniformBuffer<Block>; 2]);
impl Default for LiveBuffers {
    fn default() -> LiveBuffers {
        LiveBuffers([false, true].map(|soft| Live::default().of(soft).into()))
    }
}

fn extract_live(live: Extract<Res<Live>>, mut buffers: ResMut<LiveBuffers>) {
    for (buffer, soft) in buffers.0.iter_mut().zip([false, true]) {
        buffer.set(live.of(soft));
    }
}

/// The first time this makes the buffers, so it runs before the materials ask for them; later it writes into them.
fn write_live(mut buffers: ResMut<LiveBuffers>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    buffers.0.iter_mut().for_each(|b| b.write_buffer(&device, &queue));
}

/// What `derive(AsBindGroup)` writes, but for the buffer, which is not made anew. The numbers are those of `assets/sky/sky.wesl`.
impl AsBindGroup for SkyMaterial {
    type Data = ();
    type Param = (SRes<RenderAssets<GpuImage>>, SRes<LiveBuffers>);

    fn label() -> &'static str {
        "SkyMaterial"
    }

    fn bind_group_data(&self) -> Self::Data {}

    fn build_bind_group(
        &self,
        _: &BindGroupLayout,
        _: &RenderDevice,
        (images, live): &mut SystemParamItem<'_, '_, Self::Param>,
        _: bool,
        output: &mut BindGroupBuilder,
    ) -> Result<(), AsBindGroupError> {
        // Both are looked up before anything is handed over: the picture may not be there yet.
        let later = || AsBindGroupError::RetryNextUpdate;
        let atlas = images.get(&self.atlas).ok_or_else(later)?;
        let block = live.0[self.soft as usize].buffer().ok_or_else(later)?;
        let to = &mut output.binding_resources;
        to.push((0, UnpreparedBindingResource::Buffer(block.clone())));
        to.push((1, UnpreparedBindingResource::TextureView(TextureViewDimension::D2, atlas.texture_view.clone())));
        to.push((2, UnpreparedBindingResource::Sampler(SamplerBindingType::Filtering, atlas.sampler.clone())));
        Ok(())
    }

    fn bind_group_layout_entries(_: &RenderDevice, _: bool) -> Vec<BindGroupLayoutEntry> {
        layout()
    }
}

fn layout() -> Vec<BindGroupLayoutEntry> {
    let entry = |binding, ty| BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX_FRAGMENT, ty, count: None };
    vec![
        entry(
            0,
            BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: Some(Block::min_size()) },
        ),
        entry(
            1,
            BindingType::Texture {
                multisampled: false,
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2,
            },
        ),
        entry(2, BindingType::Sampler(SamplerBindingType::Filtering)),
    ]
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
    fn alpha_mode(&self) -> AlphaMode {
        if self.soft { AlphaMode::Blend } else { AlphaMode::Opaque }
    }
    /// After everything else that is blended.
    fn depth_bias(&self) -> f32 {
        if self.soft { 1e6 } else { 0.0 }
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
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.mesh_key.intersection(MeshPipelineKey::BLEND_RESERVED_BITS) == MeshPipelineKey::BLEND_ALPHA
            && let Some(target) = descriptor.fragment.as_mut().and_then(|f| f.targets.first_mut()?.as_mut())
        {
            // Alpha says what a pixel is, for the lines and for photos: it stays at 255.
            let alpha = BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
            target.blend = Some(BlendState { alpha, ..BlendState::ALPHA_BLENDING });
        }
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
/// On that part of a patch which the card blends where it may: glows, streaks on wet ground and panes.
/// It is kept beside the tables: with one more table of meshes Bevy starts more tasks in every frame to look through them.
#[derive(Component)]
#[component(storage = "SparseSet")]
struct Sheer;

#[derive(Resource)]
struct Stage {
    material: Handle<SkyMaterial>,
    /// The same one, blended, for what moves and what is [`Sheer`]; not in low quality, and not with outlines, which want to know of each
    /// pixel what it is.
    soft: Handle<SkyMaterial>,
    moving: Handle<Mesh>,
    shape: Shape,
    order: Vec<(f32, u32)>,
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

/// On the one thing that is drawn with this material while the city loads.
#[derive(Component)]
struct Warm;

/// A quad without a size.
fn nothing() -> Shape {
    let mut shape = Shape::default();
    shape.quad([Vec3::ZERO; 4], Vec3::Y, [0.0; 4], crate::mesh::Paint::new(0, 0));
    shape
}

/// The shader is built for the graphics card when something is first drawn with it, which may take seconds. So that happens while the
/// city loads, and the sky is there in the first picture.
fn warm_up(
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    mut commands: Commands,
) {
    let (one, fixed) = (Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, RenderAssetUsages::RENDER_WORLD);
    let atlas = images.add(Image::new_fill(one, TextureDimension::D2, &[255; 4], TextureFormat::Rgba8Unorm, fixed));
    let quad = meshes.add(mesh(nothing(), fixed));
    // What is blended is a program of its own.
    for soft in [false, true] {
        let material = materials.add(SkyMaterial { atlas: atlas.clone(), soft });
        commands.spawn((Mesh3d(quad.clone()), MeshMaterial3d(material), NoFrustumCulling, Warm));
    }
}

/// Puts everything that is made once on the stage.
fn set_stage(
    town: Res<Town>,
    warm: Query<Entity, With<Warm>>,
    mut streets: ResMut<Streets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    mut commands: Commands,
) {
    warm.iter().for_each(|e| commands.entity(e).despawn());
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
    let atlas = images.add(image);
    let soft = materials.add(SkyMaterial { atlas: atlas.clone(), soft: true });
    let material = materials.add(SkyMaterial { atlas, soft: false });

    let fixed = RenderAssetUsages::RENDER_WORLD;
    for (_, mut solid) in std::mem::take(&mut signs.patches).0 {
        // A streak has no size here, as it lies between its foot and the eye. So both parts count as in sight when any of the patch is.
        let (low, high) = solid.bounds();
        let middle = (low + high) / 2.0;
        let sheer = solid.take_sheer();
        for (shape, is_sheer) in [(solid, false), (sheer, true)] {
            if shape.quads() == 0 {
                continue;
            }
            let looks = (Mesh3d(meshes.add(mesh(shape, fixed))), MeshMaterial3d(material.clone()));
            let patch = Patch(Vec2::new(middle.x, middle.z));
            let mut part = commands.spawn((looks, Aabb::from_min_max(low, high), NoAutoAabb, patch));
            if is_sheer {
                part.insert(Sheer);
            }
        }
    }
    let mut boats = far::skyline(&town.city);
    boats.add(far::sea_things());
    let moving = meshes.add(mesh(nothing(), RenderAssetUsages::default()));
    for (part, handle) in [
        (Part::Dome, meshes.add(mesh(far::dome(), fixed))),
        (Part::Rain, meshes.add(mesh(far::rain(), fixed))),
        (Part::Birds, meshes.add(mesh(far::birds(), fixed))),
        (Part::Far, meshes.add(mesh(boats, fixed))),
        (Part::Moving, moving.clone()),
    ] {
        commands.spawn((Mesh3d(handle), MeshMaterial3d(material.clone()), NoFrustumCulling, part));
    }
    commands.insert_resource(Stage { material, soft, moving, shape: Shape::default(), order: Vec::new() });
}

#[allow(clippy::type_complexity)]
fn draw(
    (clock, view, light, picture, veil): (Res<Clock>, Res<View>, Res<Light>, Res<Picture>, Res<Veil>),
    (sky, streets, signals, pool, tracks): (Res<Sky>, Res<Streets>, Res<Signals>, Res<Effects>, Res<Snowed>),
    (beacons, beams): (Res<Beacons>, Res<Beams>),
    stage: Option<ResMut<Stage>>,
    (mut meshes, mut live): (ResMut<Assets<Mesh>>, ResMut<Live>),
    (cars, filming): (Cars, Option<Res<Filming>>),
    player: Query<Entity, With<Player>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, &mut MeshMaterial3d<SkyMaterial>), Without<Patch>>,
    (mut patches, mut sheer): (Query<(&Patch, &mut Visibility)>, Query<&mut MeshMaterial3d<SkyMaterial>, (With<Patch>, With<Sheer>)>),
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
        .filter(|(d, c)| *d < 140.0 * 140.0 && (c.on || c.brake || c.siren || c.sign || c.blinker != 0))
        .collect();
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(CARS);

    // ---- what is new each frame
    let mut shape = std::mem::take(&mut stage.shape);
    shape.clear();
    shape.soft = picture.blends();
    let dark = look.night.max(look.lamps * 0.5);
    for (_, car) in &near {
        car.draw(seconds, dark, eye, axes, &signs.atlas, &mut shape);
    }
    let lamps = streets.layout.lamps(&signals, seconds);
    streets.layout.light(&lamps, seconds, look.night, eye, axes, &signs.atlas, &mut shape);
    if look.wet > 0.1 && look.lamps > 0.05 && picture.quality > 0 {
        near.iter().filter(|(d, _)| *d < 80.0 * 80.0).for_each(|(_, car)| car.mirrors(seconds, eye, &mut shape));
        streets.layout.mirrors(&lamps, seconds, eye, &mut shape);
    }
    if !filming.hides(false) {
        pool.0.draw(eye, axes, &signs.atlas, &mut shape);
    }
    let beacon = far::beacon(seconds) * dark;
    if beacon > 0.05 {
        fx::halo(&mut shape, eye, far::BEACON, 11.0, [255, 246, 214], beacon, axes, &signs.atlas);
    }
    let haze = picture.haze(look, eye);
    for &(at, colour) in beacons.0.iter().filter(|_| dark > 0.05) {
        let far = eye.distance(at);
        if far < haze.1 {
            let [_, r, g, b] = colour.to_be_bytes();
            fx::halo(&mut shape, eye, at, 0.35 + far * 0.004, [r, g, b], dark, axes, &signs.atlas);
        }
    }
    for beam in beams.0.iter().filter(|b| dark > 0.05 && eye.distance(b.at) < haze.1 + b.long) {
        fx::beam(&mut shape, eye, beam, dark, axes, &signs.atlas);
    }
    for s in sky.skies.strikes.iter().filter(|s| s.distance < 3500.0) {
        let bright = s.flash(sky.skies.now());
        if bright > 0.1 {
            fx::bolt(&mut shape, eye, s.way(), (s.seconds * 4.0) as u64, (bright * 1.6).min(1.0), &signs.atlas);
        }
    }
    // Last, so that they are what is left out when there is too much.
    if !filming.hides(false) {
        tracks.0.draw(eye, look.cover, &signs.atlas, &mut shape);
    }
    shape.cut(MOVING);
    if shape.soft {
        shape.sort(eye, &mut stage.order);
    }
    let anything = shape.quads() > 0;
    if let Some(mut m) = meshes.get_mut(&stage.moving).filter(|_| anything) {
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, shape.at.clone());
        m.insert_attribute(NORMAL_EXTRA, VertexAttributeValues::Snorm8x4(shape.normal.clone()));
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, shape.uv.clone());
        m.insert_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(shape.colour.clone()));
        m.insert_indices(Indices::U32(shape.index.clone()));
    }
    let soft = shape.soft;
    stage.shape = shape;

    // ---- the light
    let mut rows = light.block();
    (rows[5].w, rows[4].w) = haze;
    rows[2].w = (seconds % 3600.0) as f32;
    rows[3].w = picture.dither as u8 as f32;
    if let Some((_, car)) = near.iter().find(|(_, c)| c.beam && c.on) {
        let ahead = car.way();
        rows[7] = (car.at + ahead * car.half.z + Vec3::Y * 0.7).extend(dark);
        rows[8] = (ahead - Vec3::Y * 0.1).normalize().extend(0.0);
    }
    picture.mark(&mut rows);
    veil.over(&mut rows);
    rows[6] = picture.size.extend(picture.snap).extend(0.0);
    live.0.rows = rows;

    // ---- what is seen at all
    let shown = |yes: bool| if yes { Visibility::Inherited } else { Visibility::Hidden };
    let blended = if soft { &stage.soft } else { &stage.material };
    for (part, mut place, mut visible, mut material) in &mut parts {
        if *part == Part::Dome {
            place.translation = eye;
        } else if *part == Part::Moving {
            material.set_if_neq(MeshMaterial3d(blended.clone()));
        }
        visible.set_if_neq(shown(match part {
            Part::Dome | Part::Far => true,
            Part::Rain => look.rain.max(look.snow) > 0.01,
            Part::Birds => look.night < 0.75 && look.rain < 0.75 && look.fog_end > 200.0,
            Part::Moving => anything,
        }));
    }
    for mut material in &mut sheer {
        if material.0 != *blended {
            material.0 = blended.clone();
        }
    }
    let reach = haze.1.min(look.fog_end).min(430.0) + 115.0;
    for (patch, mut visible) in &mut patches {
        visible.set_if_neq(shown(patch.0.distance(Vec2::new(eye.x, eye.z)) < reach));
    }
}

#[cfg(test)]
mod tests;
