// The game's main shader. All light is worked out in display (gamma) space, as the consoles this look remembers did, then cut to
// five bits a channel with an ordered 4 x 4 dither. This is assets/shaders/retro.wesl with the whole day, weather and wet streets.
import bevy_pbr::render::mesh_functions::{get_world_from_local, mesh_position_local_to_world, mesh_normal_local_to_world, get_tag};
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::position_world_to_clip;

// ---- shared: assets/sky/retro.wesl and assets/sky/sky.wesl have the same lines from here ...
// `wants::Light::block` writes this, one vector after the other. Colours are display values.
struct Look {
    sun: vec4<f32>,          // direction to the light and to the baked shadows' sun, strength
    sun_colour: vec4<f32>,   // w: night, 0..1
    ambient_up: vec4<f32>,   // w: seconds
    ambient_down: vec4<f32>, // w: dither on
    fog: vec4<f32>,          // colour, w: end of the fog
    zenith: vec4<f32>,       // colour, w: start of the fog
    grid: vec4<f32>,         // the picture's size in pixels, vertex snap (0 off), detail distance
    beam: vec4<f32>,         // the driven car's head lamps: position, on
    beam_dir: vec4<f32>,
    disc: vec4<f32>,         // direction to the drawn sun, how clearly it shows
    moon: vec4<f32>,         // the same for the moon
    glow: vec4<f32>,         // the sky round a low sun, how much
    cloud_top: vec4<f32>,    // w: how much of the sky they cover
    cloud_low: vec4<f32>,    // w: how dark the baked shadows are
    lamps: vec4<f32>,        // street lamps, share of lit windows, stars, lightning
    wet: vec4<f32>,          // wet, puddles, rain
    drift: vec4<f32>,        // the clouds' way so far, z: the camera is under a roof
    shops: vec4<f32>,        // how open each opening-hours group is
    spots: array<vec4<f32>, 8>, // four lights: position and reach, colour
    drops: vec4<f32>,        // how far the rain has come in its box, w: how much of it falls
    fall: vec4<f32>,         // the rain's velocity, w: the colour filter of photo mode
    room: vec4<f32>,         // the walls (x, z, x, z) of the closed room nearest to the camera, or 0
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

const LAMP_LIGHT: vec3<f32> = vec3<f32>(1.0, 0.74, 0.42);

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1130) + 0.37);
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// 0..1, one step below each of the sixteen levels' centre.
fn bayer(pixel: vec2<f32>) -> f32 {
    let p = vec2<u32>(pixel) & vec2<u32>(3u);
    let x = p.x ^ p.y;
    let v = ((x & 1u) << 3u) | ((p.y & 1u) << 2u) | (x & 2u) | ((p.y & 2u) >> 1u);
    return (f32(v) + 0.5) / 16.0;
}

// The colour filters of photo mode, by the number in `fall.w`; 0 leaves the picture alone. `t` is the dither's threshold.
fn grade(c: vec3<f32>, t: f32) -> vec3<f32> {
    let kind = i32(look.fall.w + 0.5);
    if (kind == 0) { return c; }
    let grey = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    if (kind == 1) { return mix(vec3<f32>(0.16, 0.09, 0.05), vec3<f32>(1.0, 0.90, 0.70), smoothstep(0.0, 0.95, grey)); }
    if (kind == 2) { return vec3<f32>((grey - 0.5) * 1.25 + 0.52); }
    if (kind == 3) { return c * vec3<f32>(1.14, 0.96, 0.70) + vec3<f32>(0.05, 0.02, 0.0); }
    if (kind == 4) { return mix(c, vec3<f32>(grey), 0.3) * vec3<f32>(0.84, 0.98, 1.16) + vec3<f32>(0.0, 0.01, 0.05); }
    if (kind == 5) { return vec3<f32>(grey) + (c - vec3<f32>(grey)) * 1.9 + vec3<f32>(0.12, 0.0, 0.20) * (1.0 - grey); }
    if (kind == 6) {
        let level = floor(min(grey * 1.15, 1.0) * 3.0 + t);
        let dark = select(vec3<f32>(2.0, 6.0, 5.0), vec3<f32>(8.0, 14.0, 8.0), level > 0.5);
        let light = select(vec3<f32>(17.0, 21.0, 9.0), vec3<f32>(26.0, 28.0, 17.0), level > 2.5);
        return select(dark, light, level > 1.5) / 31.0;
    }
    if (kind == 7) { return select(vec3<f32>(4.0, 4.0, 6.0), vec3<f32>(28.0, 27.0, 23.0), grey * 1.2 > t * 0.9 + 0.05) / 31.0; }
    if (kind == 8) { return mix(c, vec3<f32>(grey), 0.45) * 0.70 + vec3<f32>(0.21, 0.18, 0.17); }
    return mix(vec3<f32>(0.04, 0.12, 0.34), vec3<f32>(0.84, 0.93, 1.0), smoothstep(0.05, 0.95, grey));
}

fn finish(c: vec3<f32>, threshold: f32) -> vec4<f32> {
    var out = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    let t = select(0.5, threshold, look.ambient_down.w > 0.5);
    out = clamp(grade(out, t), vec3<f32>(0.0), vec3<f32>(1.0));
    out = min(floor(out * 31.0 + t), vec3<f32>(31.0)) / 31.0;
    // The target encodes to sRGB; undo that so the numbers above are what the screen gets.
    let low = out / 12.92;
    let high = pow((out + 0.055) / 1.055, vec3<f32>(2.4));
    return vec4<f32>(select(high, low, out <= vec3<f32>(0.04045)), 1.0);
}

// The corners of everything above the ground jump from pixel to pixel. The ground is left alone: moving the corners of its large
// flat pieces tilts their depth, and layers a few centimetres apart would show through each other.
fn wobble(clip: vec4<f32>, height: f32) -> vec4<f32> {
    if (look.grid.z <= 0.0 || clip.w <= 0.05 || height <= 0.2) { return clip; }
    let cells = look.grid.xy * 0.5 * look.grid.z;
    return vec4<f32>(floor(clip.xy / clip.w * cells + 0.5) / cells * clip.w, clip.zw);
}

// How lit the street lamps, signs and windows round a place are: one part of the city after another.
fn lamps_at(at: vec2<f32>) -> f32 {
    return clamp((look.lamps.x - 0.75 * noise(at * 0.021)) / 0.25, 0.0, 1.0);
}

// How much cloud there is (x), and how deep it is (y).
fn clouds(p: vec2<f32>) -> vec2<f32> {
    let way = look.drift.xy;
    let n = noise(p * 1.6 + way) * 0.6 + noise(p * 3.7 + way * 1.9) * 0.28 + noise(p * 8.0 + way * 3.1) * 0.12;
    let edge = mix(0.74, 0.12, look.cloud_top.w);
    return vec2<f32>(smoothstep(edge, edge + 0.2, n), smoothstep(edge + 0.04, edge + 0.42, n));
}

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    let cover = look.cloud_top.w;
    let to_sun = dot(dir, look.disc.xyz);
    var c = mix(look.fog.rgb, look.zenith.rgb, pow(up, 0.62));
    if (look.glow.w > 0.0) {
        let side = dot(normalize(dir.xz + 0.0001), normalize(look.disc.xz)) * 0.5 + 0.5;
        c = mix(c, look.glow.rgb, look.glow.w * side * side * side * pow(1.0 - up, 5.0));
    }
    if (look.lamps.z > 0.0 && dir.y > 0.05) {
        let star = hash(floor(dir.xz / (dir.y + 0.4) * 90.0));
        c += vec3<f32>(0.8, 0.85, 1.0) * step(0.994, star) * look.lamps.z * smoothstep(0.1, 0.4, dir.y);
    }
    let to_moon = dot(dir, look.moon.xyz);
    let marks = 0.78 + 0.22 * noise(dir.xy * 55.0);
    c = mix(c, vec3<f32>(0.88, 0.90, 0.94) * marks, smoothstep(0.99925, 0.9995, to_moon) * look.moon.w);
    c += vec3<f32>(0.30, 0.36, 0.50) * pow(max(to_moon, 0.0), 60.0) * 0.35 * look.moon.w * look.sun_colour.w;
    let disc = mix(vec3<f32>(1.0, 0.96, 0.80), vec3<f32>(1.0, 0.72, 0.42), min(look.glow.w * 1.6, 1.0));
    c = mix(c, disc, smoothstep(0.9988, 0.9992, to_sun) * look.disc.w);
    c += look.sun_colour.rgb * pow(max(to_sun, 0.0), 40.0) * 0.2 * look.disc.w;
    if (dir.y > 0.0) {
        let cloud = clouds(dir.xz / (dir.y + 0.12));
        var body = mix(look.cloud_top.rgb, look.cloud_low.rgb, cloud.y);
        body += look.glow.rgb * look.glow.w * pow(max(to_sun, 0.0), 6.0) * 0.4 * (1.0 - cloud.y);
        c = mix(c, body, cloud.x * smoothstep(0.0, mix(0.22, 0.08, cover), dir.y) * mix(0.75, 0.94, cover));
    }
    return c;
}

// Fires, muzzles, blasts and sirens.
fn spots(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < 4u; i++) {
        let spot = look.spots[i * 2u];
        if (spot.w > 0.0) {
            let way = spot.xyz - at;
            let far = max(length(way), 0.01);
            let near = max(1.0 - far / spot.w, 0.0);
            sum += look.spots[i * 2u + 1u].rgb * near * near * (0.4 + 0.6 * max(dot(n, way / far), 0.0));
        }
    }
    return sum;
}

fn beam(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (look.beam.w <= 0.0) { return vec3<f32>(0.0); }
    let d = at - look.beam.xyz;
    let l = max(length(d), 0.01);
    let cone = smoothstep(0.84, 0.975, dot(d / l, look.beam_dir.xyz));
    let part = cone * look.beam.w * (0.35 + 0.65 * max(dot(n, -d / l), 0.0)) * clamp(1.0 - l / 48.0, 0.0, 1.0) * 2.4;
    return vec3<f32>(1.0, 0.95, 0.8) * part;
}

fn fog_at(distance: f32) -> f32 {
    return smoothstep(look.zenith.w, look.fog.w, distance);
}
// ---- ... to here

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var skins: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var skins_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var baked: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var baked_sampler: sampler;
// Four broken street lamps, two in each vector.
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var<uniform> dark: array<vec4<f32>, 2>;
// Lamps that are not in the baked light: where the bulb is, and its reach on the ground. The first without one ends the list.
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var<uniform> bulbs: array<vec4<f32>, 8>;
// The nearest three rooms: walls (x, z, x, z); ceiling, lamps along x and z, where the front looks; the lamps' colour, and how much
// daylight comes in. A ceiling at 0 ends the list.
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var<uniform> rooms: array<vec4<f32>, 9>;

// Vertex codes; the same list is in src/look.rs.
const LIT_WARM: u32 = 1u;
const DARK_GLASS: u32 = 2u;
const CURTAIN: u32 = 3u;
// A layer of the skins.
const GRASS: u32 = 4u;
const LAMP: u32 = 4u;
const SKY: u32 = 5u;
const CAR: u32 = 6u;
const BLOB: u32 = 7u;
const COAT: u32 = 8u;
const LIT_COOL: u32 = 9u;
const PANE: u32 = 10u;
const TRUNK: u32 = 11u;
const DISC: u32 = 12u;
const GLOW: u32 = 13u;
const SIGNAL: u32 = 16u;

const TAG_DETAIL: u32 = 0x1000000u;
const TAG_BRAKE: u32 = 0x2000000u;
const TAG_LAMPS: u32 = 0x4000000u;
const TAG_SEE_THROUGH: u32 = 0x8000000u;
const TAG_TINT: u32 = 0x10000000u;
// 0 to 3 from here on: how dark the glass of a car is.
const SHADE_SHIFT: u32 = 29u;
const TAG_ROOM: u32 = 0x80000000u;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) colour: vec4<f32>,
};

struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) colour: vec3<f32>,
    @location(4) @interpolate(flat) code: u32,
    @location(5) @interpolate(flat) layer: u32,
    @location(6) @interpolate(flat) tag: u32,
};

@vertex
fn vertex(v: Vertex) -> Varying {
    var out: Varying;
    let world_from_local = get_world_from_local(v.instance);
    var world = mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    if (u32(v.colour.a * 255.0 + 0.5) == TRUNK) {
        // Far away a trunk is thinner than a pixel and would come and go: it grows to a bit more than one.
        let pixel = distance(world.xyz, view.world_position.xyz) * 2.0 / (view.clip_from_view[1][1] * look.grid.y);
        world = vec4<f32>(world.xyz + mesh_normal_local_to_world(v.normal.xyz, v.instance) * max(pixel * 0.55 - 0.1, 0.0), 1.0);
    }
    out.clip = wobble(position_world_to_clip(world.xyz), world.y);
    // The wall behind a lining wobbles by itself; this keeps it behind. Floors do not wobble.
    if ((get_tag(v.instance) & TAG_ROOM) != 0u && world.y > 0.2) { out.clip.z *= 1.01; }
    out.world = world.xyz;
    out.normal = mesh_normal_local_to_world(v.normal.xyz, v.instance);
    out.uv = v.uv;
    out.colour = v.colour.rgb;
    out.code = u32(v.colour.a * 255.0 + 0.5);
    out.layer = u32(v.normal.w * 127.0 + 0.5);
    out.tag = get_tag(v.instance);
    return out;
}

// Red: how much sun the ground misses. Green: street lamp light.
fn ground_light(at: vec2<f32>) -> vec2<f32> {
    var light = textureSampleLevel(baked, baked_sampler, at / 1360.0 + 0.5, 0.0).rg;
    // A broken lamp's own light is taken out again, as `citymesh::bake` put it in.
    for (var i = 0u; i < 2u; i++) {
        let a = max(1.0 - dot(at - dark[i].xy, at - dark[i].xy) / 132.25, 0.0);
        let b = max(1.0 - dot(at - dark[i].zw, at - dark[i].zw) / 132.25, 0.0);
        light.y -= a * a + b * b;
    }
    return max(light, vec2<f32>(0.0));
}

// What `bulbs` give. The guards see as well by them as `light_at` in the hideouts crate says: the same pools.
fn bulb_light(at: vec3<f32>, n: vec3<f32>) -> f32 {
    var best = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let bulb = bulbs[i];
        if (bulb.w <= 0.0) { break; }
        let way = bulb.xyz - at;
        if (abs(way.y) > 6.0) { continue; }
        let pool = clamp(1.6 * (1.0 - length(way.xz) / bulb.w), 0.0, 1.0);
        best = max(best, pool * (0.45 + 0.55 * max(dot(n, normalize(way + vec3<f32>(0.0, 0.01, 0.0))), 0.0)));
    }
    return best;
}

// Which of the rooms a place is in, or 9.
fn room_of(at: vec3<f32>) -> u32 {
    for (var i = 0u; i < 9u; i += 3u) {
        let top = rooms[i + 1u].x;
        if (top <= 0.0) { break; }
        let walls = rooms[i];
        if (at.y < top + 0.05 && all(at.xz > walls.xy) && all(at.xz < walls.zw)) { return i; }
    }
    return 9u;
}

// The light in a room: the lamps stand in even rows, so only the nearest one is asked. By day some comes in at the front.
fn room_light(room: u32, at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let walls = rooms[room];
    let plan = rooms[room + 1u];
    let colour = rooms[room + 2u];
    let apart = (walls.zw - walls.xy) / plan.yz;
    let off = (fract((at.xz - walls.xy) / apart) - 0.5) * apart;
    let down = max(plan.x - 0.2 - at.y, 0.0);
    let near = 1.0 / (1.0 + 0.16 * (dot(off, off) + 0.45 * down * down));
    let facing = 0.60 + 0.22 * n.y + 0.10 * abs(n.x);
    let front = select(at.z - walls.y, walls.w - at.z, plan.w > 0.0);
    return colour.rgb * facing * (0.62 + 0.85 * near) + look.ambient_up.rgb * colour.w * exp(-max(front, 0.0) / 3.0);
}

// Rings of raindrops: how they tilt the water.
fn ripples(p: vec2<f32>, seconds: f32) -> vec2<f32> {
    let cell = floor(p);
    let own = hash(cell);
    let away = fract(p) - 0.5 - (vec2<f32>(own, hash(cell + 7.3)) - 0.5) * 0.5;
    let age = fract(seconds * 1.4 + own * 9.0);
    let d = max(length(away), 0.01);
    return away / d * (1.0 - age) * smoothstep(0.09, 0.0, abs(d - age * 0.45));
}

// What a wet street or the sea shows: the sky, a dark row of houses under it, and the street lamps as long streaks. Far away
// (`soft` 1) only the mean of it, as the waves are smaller than a pixel there.
fn mirror(at: vec3<f32>, eye: vec3<f32>, n: vec3<f32>, soft: f32) -> vec3<f32> {
    var r = reflect(eye, n);
    r = normalize(vec3<f32>(r.x, max(r.y, 0.015), r.z));
    var c = mix(look.ambient_down.rgb * 0.5, sky(r), mix(smoothstep(0.02, 0.18, r.y), 0.62, soft));
    if (look.lamps.x > 0.0) {
        let ahead = r.xz / max(r.y, 0.09);
        var shine = 0.0;
        for (var i = 0u; i < 3u; i++) {
            let g = ground_light(at.xz + ahead * (1.4 + 1.9 * f32(i))).y;
            shine += g * g * g;
        }
        c += LAMP_LIGHT * shine * 0.62 * lamps_at(at.xz) * (0.45 + 0.55 * look.sun_colour.w);
    }
    return c;
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let threshold = bayer(in.clip.xy);
    let to_eye = view.world_position.xyz - in.world;
    let distance = length(to_eye);
    let eye = -to_eye / max(distance, 0.001);
    let night = look.sun_colour.w;
    let seconds = look.ambient_up.w;
    var texel = textureSample(skins, skins_sampler, in.uv, in.layer);
    // From the air the same few metres of grass over and over would look like a quilt.
    let wide = textureSample(skins, skins_sampler, in.uv * 0.13, in.layer);
    if (in.layer == GRASS) { texel = mix(texel, wide, smoothstep(30.0, 170.0, distance)); }

    if (in.code == SKY) { return finish(sky(eye), threshold); }
    if (in.code == BLOB) {
        // A contact shadow: dark pixels, thinning outwards.
        let d = length(in.uv * 2.0 - 1.0);
        if (threshold > (1.0 - smoothstep(0.35, 1.0, d)) * 0.62) { discard; }
        return finish(vec3<f32>(0.07, 0.075, 0.10) * (1.0 - 0.5 * night), threshold);
    }
    if ((in.tag & TAG_DETAIL) != 0u && threshold < smoothstep(look.grid.w * 0.8, look.grid.w, distance)) { discard; }
    if ((in.tag & TAG_SEE_THROUGH) != 0u && threshold > distance * 1.1 - 0.35) { discard; }

    let lamps = lamps_at(in.world.xz);
    var n = normalize(in.normal);
    var room = room_of(in.world);
    // The bare walls lie on the room's edge and the windows a hand's breadth behind it; what looks into the room belongs to it.
    if (room > 8u) { room = room_of(in.world + n * 0.26); }
    let indoors = room < 9u;
    var base = in.colour * texel.rgb * 2.0;
    var glow = 0.0;
    var shine = 0.0;

    if (in.code == PANE && threshold > 0.5) { discard; }
    if (in.code == DISC) {
        // Turning blades: mostly air, a little more of it to the outside, and two faint arms that go round. Texture coordinates run
        // from -1 to 1 across, the colour says where on the skin the tip of a blade is, the tag how fast it turns.
        let r = length(in.uv);
        let arms = in.uv.x * in.uv.y / max(r * r, 0.01);
        if (r > 1.0 || threshold > f32(in.tag & 255u) / 255.0 * (0.30 - 0.13 * r + 0.16 * arms)) { discard; }
        let tip = textureSampleLevel(skins, skins_sampler, in.colour.rg, in.layer, 0.0).rgb;
        base = mix(vec3<f32>(0.24, 0.25, 0.27), tip, 0.6 * step(0.955, r));
    } else if (in.code == CAR || in.code == PANE || in.code == COAT) {
        base = texel.rgb;
        let a = u32(texel.a * 255.0 + 0.5);
        if (a > 100u && a < 160u) {
            base = texel.rgb * vec3<f32>(f32((in.tag >> 16u) & 255u), f32((in.tag >> 8u) & 255u), f32(in.tag & 255u)) / 255.0;
            if (in.code == COAT) { base = texel.rgb * in.colour; }
            shine = 0.16;
        } else if (a > 190u && a < 210u) {
            // Stripes from the works: a second colour goes over them as over the paint (232 of 255 in the skins).
            if (in.code == COAT) {
                base = in.colour * 0.91;
                shine = 0.16;
            }
        } else if (a > 50u && a < 80u) {
            glow = select(0.0, 1.0, (in.tag & TAG_LAMPS) != 0u);
        } else if (a > 20u && a < 45u) {
            glow = select(0.0, 0.62, (in.tag & TAG_LAMPS) != 0u);
            if ((in.tag & TAG_BRAKE) != 0u) { glow = 1.0; base = vec3<f32>(1.0, 0.16, 0.1); }
        } else if (texel.b > texel.r + 0.05) {
            shine = 0.35;
            base *= 1.0 - 0.36 * f32((in.tag >> SHADE_SHIFT) & 3u);
        }
    } else if ((in.tag & TAG_TINT) != 0u) {
        base *= vec3<f32>(f32((in.tag >> 16u) & 255u), f32((in.tag >> 8u) & 255u), f32(in.tag & 255u)) / 255.0;
    }

    if (in.code == CURTAIN) {
        // A glass front: 2 x 2 rooms in each texture tile, each with its own lamp switch.
        let room = floor(in.uv * 2.0);
        let r = hash(room + floor(in.world.xz * 0.02));
        shine = 0.4 * texel.a;
        let on = clamp((look.lamps.x - 0.75 * hash(room.yx + 3.7)) / 0.25, 0.0, 1.0);
        if (on > 0.0 && texel.a > 0.5 && r < look.lamps.y) {
            glow = on * mix(0.55, 1.0, night);
            base = mix(vec3<f32>(0.98, 0.84, 0.52), vec3<f32>(0.72, 0.86, 0.92), step(0.27, r)) * (0.62 + r * 0.8);
        }
    } else if (indoors && (in.code == LIT_WARM || in.code == LIT_COOL || in.code == DARK_GLASS)) {
        // The same pane from inside: the street as a blur, light above and dark below. Glass with the room behind it is a show case.
        if (room_of(in.world - n * 0.5) > 8u) {
            base = mix(look.ambient_down.rgb * 0.8, mix(look.fog.rgb, look.zenith.rgb, 0.3), smoothstep(-0.16, 0.10, eye.y));
            glow = 1.0;
        }
    } else if (indoors && in.code == LAMP) {
        base = min(rooms[room + 2u].rgb * 1.1 + 0.08, vec3<f32>(1.0));
        glow = 1.0;
    } else if (in.code == LIT_WARM || in.code == LIT_COOL) {
        // A front at street level. Late at night most go dark.
        shine = 0.4;
        let warm = select(vec3<f32>(0.70, 0.86, 0.92), vec3<f32>(1.0, 0.80, 0.44), in.code == LIT_WARM);
        let on = lamps * smoothstep(0.0, 0.08, look.lamps.y * 2.2 - hash(floor(in.world.xz * 0.08)));
        base = mix(base, warm * (0.72 + 0.28 * hash(floor(in.world.xz * 0.6))), on);
        glow = on;
    } else if (in.code == GLOW) {
        glow = 1.0;
    } else if (in.code == DARK_GLASS) {
        shine = 0.45;
    } else if (in.code == LAMP) {
        base = mix(vec3<f32>(0.85, 0.84, 0.78), vec3<f32>(1.0, 0.86, 0.55), lamps);
        glow = max(lamps, 0.35);
    } else if (in.code >= SIGNAL) {
        // Signal lamps: 16 + phase * 6 + axis * 3 + lamp, on one forty-second cycle.
        let s = in.code - SIGNAL;
        let lamp = s % 3u;
        let axis = f32((s / 3u) % 2u);
        let t = (seconds + f32(s / 6u) * 5.0 + axis * 20.0) % 40.0;
        let now = select(select(0u, 1u, t < 19.0), 2u, t < 16.0);
        glow = select(0.0, 1.0, lamp == now);
        base *= select(0.22, 1.0, lamp == now);
    }

    // ---- what is wet mirrors `reflects` of what stands over it
    let flat_ground = in.world.y < 2.4 && n.y > 0.7;
    var tilt = vec2<f32>(0.0);
    var reflects = 0.0;
    var soft = 0.0;
    let steep = pow(1.0 - clamp(-eye.y, 0.0, 1.0), 3.0);
    if (look.wet.x > 0.0 && !indoors && n.y > 0.7 && (in.tag & TAG_TINT) == 0u && in.code != CAR && in.code != COAT) {
        let street = in.layer >= 1u && in.layer <= 3u;
        base *= 1.0 - look.wet.x * select(0.14, 0.30, street);
        if (street && flat_ground) {
            let hollow = noise(in.world.xz * 0.21) * 0.68 + noise(in.world.xz * 0.83) * 0.32;
            let edge = mix(1.02, 0.50, look.wet.y) + select(0.0, 0.08, in.layer != 1u);
            soft = smoothstep(16.0, 75.0, distance);
            let puddle = mix(smoothstep(edge, edge + 0.05, hollow), look.wet.y * 0.4, soft);
            let rough = vec2<f32>(noise(in.world.xz * 3.3), noise(in.world.zx * 3.7 + 9.0)) - 0.5;
            tilt = rough * mix(0.16, 0.015, puddle) / (1.0 + distance * 0.06);
            if (look.wet.z > 0.0 && distance < 26.0) { tilt += ripples(in.world.xz * 1.7, seconds) * look.wet.z * mix(0.05, 0.22, puddle); }
            reflects = look.wet.x * mix(0.05 + 0.42 * steep, 0.16 + 0.70 * steep, puddle) * (1.0 - smoothstep(120.0, 240.0, distance));
        }
    }

    // ---- light
    let ground = ground_light(in.world.xz);
    var shadow = 1.0;
    if (in.world.y < 2.4 && (n.y > 0.7 || (in.tag & TAG_TINT) != 0u)) { shadow = 1.0 - look.cloud_low.w * smoothstep(0.30, 0.46, ground.x); }
    // Clouds draw their own shadows over the city while there is sun between them.
    let open = 1.0 - smoothstep(0.45, 0.85, look.cloud_top.w);
    if (open > 0.0 && look.disc.w > 0.0) { shadow *= 1.0 - 0.38 * open * look.disc.w * clouds(in.world.xz * 0.0042).x; }
    let facing = max(dot(n, look.sun.xyz), 0.0);
    var light = mix(look.ambient_down.rgb, look.ambient_up.rgb, n.y * 0.5 + 0.5);
    light += look.sun_colour.rgb * facing * shadow * look.sun.w;
    if (lamps > 0.0) {
        let pool = ground.y * clamp(1.15 - in.world.y / 6.5, 0.0, 1.0) * (0.62 + 0.38 * max(n.y, 0.0));
        light += LAMP_LIGHT * pool * 0.95 * lamps * (0.35 + 0.65 * night);
    }
    light += beam(in.world, n) + LAMP_LIGHT * bulb_light(in.world, n) * 0.85 * (0.35 + 0.65 * night);
    if (indoors) { light = room_light(room, in.world, n); }
    light += spots(in.world, n);
    var c = base * mix(light, vec3<f32>(1.0), glow);

    if (reflects > 0.0) {
        c = mix(c, mirror(in.world, eye, normalize(vec3<f32>(tilt.x, 1.0, tilt.y)), soft), reflects);
    } else if (shine > 0.0 && glow < 0.5 && !indoors) {
        let r = reflect(eye, n);
        let fresnel = 0.25 + 0.75 * pow(1.0 - max(dot(-eye, n), 0.0), 3.0);
        // A made-up skyline: dark below, then the sky.
        let sky_part = mix(look.fog.rgb, look.zenith.rgb, clamp(r.y, 0.0, 1.0));
        c = mix(c, mix(look.ambient_down.rgb * 0.55, sky_part, smoothstep(0.02, 0.16, r.y)), shine * fresnel * 0.75);
        c += look.sun_colour.rgb * pow(max(dot(r, look.sun.xyz), 0.0), 48.0) * shine * shadow * (1.0 - night);
    }

    // ---- fog, lamps shine through it a little further
    let fog = select(fog_at(distance), 0.0, indoors);
    return finish(mix(c, look.fog.rgb, mix(fog, fog * fog, glow)), threshold);
}
