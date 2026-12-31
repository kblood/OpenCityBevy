// Everything the sky crate draws itself: the dome, far buildings, signs, signal lamps, sprites, marks, rain and birds. One
// material, with the light and the dither of the game's main shader.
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
    beam_dir: vec4<f32>,     // where they shine, w: how much the picture may cost, 0 low, 1 middle, 2 high
    disc: vec4<f32>,         // direction to the drawn sun, how clearly it shows
    moon: vec4<f32>,         // the same for the moon
    glow: vec4<f32>,         // the sky round a low sun, how much
    cloud_top: vec4<f32>,    // w: how much of the sky they cover
    cloud_low: vec4<f32>,    // w: how dark the baked shadows are
    lamps: vec4<f32>,        // street lamps, share of lit windows, stars, lightning
    wet: vec4<f32>,          // wet, puddles, rain, w: outlines on
    drift: vec4<f32>,        // the clouds' way so far, z: the camera is under a roof, w: how much snow lies
    shops: vec4<f32>,        // how open each opening-hours group is
    spots: array<vec4<f32>, 8>, // four lights: position and reach, colour
    drops: vec4<f32>,        // how far the rain has come in its box, w: how much of it falls; below 0 it is snow
    fall: vec4<f32>,         // the rain's velocity; x and z are the wind, w: the colour filter of photo mode
    room: vec4<f32>,         // the walls (x, z, x, z) of the closed room nearest to the camera, or 0
    leaves: vec4<f32>,       // the season's tint for tree crowns (rgb, multiplier), w: how much; 0 is none
    grass: vec4<f32>,        // the same for the grass out of doors
    bare: vec4<f32>,         // x: how many crown texels fall away (winter), 0 is none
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

// What is brighter than the screen comes near white slowly, as on film, and keeps its colour for longer.
fn film(c: vec3<f32>) -> vec3<f32> {
    let top = max(c.r, max(c.g, c.b));
    if (top <= 0.82) { return c; }
    let held = 0.82 + 0.18 * (1.0 - exp((0.82 - top) / 0.18));
    return mix(c * held / top, vec3<f32>(held), 0.5 * (1.0 - held / top));
}

fn finish(c: vec3<f32>, threshold: f32) -> vec4<f32> {
    var out = clamp(film(max(c, vec3<f32>(0.0))), vec3<f32>(0.0), vec3<f32>(1.0));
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
    // By day, and when all of them are on, it is the same everywhere.
    if (look.lamps.x <= 0.0 || look.lamps.x >= 1.0) { return step(0.5, look.lamps.x); }
    return clamp((look.lamps.x - 0.75 * noise(at * 0.021)) / 0.25, 0.0, 1.0);
}

// How much cloud there is (x), and how deep it is (y).
fn clouds(p: vec2<f32>) -> vec2<f32> {
    let way = look.drift.xy;
    let n = noise(p * 1.6 + way) * 0.6 + noise(p * 3.7 + way * 1.9) * 0.28 + noise(p * 8.0 + way * 3.1) * 0.12;
    let edge = mix(0.74, 0.12, look.cloud_top.w);
    return vec2<f32>(smoothstep(edge, edge + 0.2, n), smoothstep(edge + 0.04, edge + 0.42, n));
}

// The haze over the ground. A low sun makes it warm on its own side and cool on the other.
fn haze(dir: vec3<f32>) -> vec3<f32> {
    if (look.glow.w <= 0.0) { return look.fog.rgb; }
    let side = dot(normalize(dir.xz + 0.0001), normalize(look.disc.xz)) * 0.5 + 0.5;
    let cool = dot(look.fog.rgb, vec3<f32>(0.30, 0.55, 0.15)) * vec3<f32>(0.80, 0.86, 1.18);
    let warm = look.fog.rgb * vec3<f32>(1.07, 1.0, 0.90);
    return mix(look.fog.rgb, mix(cool, warm, smoothstep(0.05, 0.80, side)), min(look.glow.w * 1.5, 1.0));
}

// What far things fade into: in Middle and High the sky they stand before, which is bluer higher up. In haze of one colour a tower would
// be a white ghost on it. Under thick clouds the haze is all there is.
fn far_air(dir: vec3<f32>) -> vec3<f32> {
    let low = haze(dir);
    if (look.beam_dir.w < 0.5) { return low; }
    return mix(low, look.zenith.rgb, pow(clamp(dir.y, 0.0, 1.0), 0.62) * (1.0 - 0.8 * smoothstep(0.45, 0.85, look.cloud_top.w)));
}

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    let cover = look.cloud_top.w;
    let to_sun = dot(dir, look.disc.xyz);
    var c = mix(haze(dir), look.zenith.rgb, pow(up, 0.62));
    if (look.glow.w > 0.0) {
        // Three bands round a low sun: gold on the horizon, orange, and rose over it.
        // Straight opposite the sun rounding makes it a hair less than 0, and a power of that is no number: black points in the sky.
        let side = max(dot(normalize(dir.xz + 0.0001), normalize(look.disc.xz)) * 0.5 + 0.5, 0.0);
        let low = 1.0 - up;
        c = mix(c, look.glow.rgb, look.glow.w * side * side * side * pow(low, 5.0));
        c = mix(c, vec3<f32>(0.80, 0.42, 0.50), look.glow.w * 0.6 * side * smoothstep(0.02, 0.16, up) * (1.0 - smoothstep(0.16, 0.46, up)));
        c += vec3<f32>(0.26, 0.14, 0.02) * look.glow.w * pow(side, 10.0) * pow(low, 9.0);
    }
    if (look.lamps.z > 0.0 && dir.y > 0.05) {
        // Round points in cells that keep their shape everywhere on the dome.
        let at = dir.xz / (1.0 + dir.y) * 150.0;
        let star = hash(floor(at));
        let point = 1.0 - smoothstep(0.10, 0.36, length(fract(at) - 0.5));
        let twinkle = 0.7 + 0.3 * sin(look.ambient_up.w * 2.3 + star * 900.0);
        c += vec3<f32>(0.8, 0.85, 1.0) * step(0.982, star) * point * twinkle * look.lamps.z * smoothstep(0.1, 0.4, dir.y);
    }
    let to_moon = dot(dir, look.moon.xyz);
    if (to_moon > 0.99925) {
        let marks = 0.78 + 0.22 * noise(dir.xy * 55.0);
        c = mix(c, vec3<f32>(0.88, 0.90, 0.94) * marks, smoothstep(0.99925, 0.9995, to_moon) * look.moon.w);
    }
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
    // A broad low light with a hot middle, so that the pool on the road has an edge.
    let aim = dot(d / l, look.beam_dir.xyz);
    let cone = 0.42 * smoothstep(0.80, 0.90, aim) + 0.85 * smoothstep(0.955, 0.992, aim);
    let far = pow(clamp(1.0 - l / 55.0, 0.0, 1.0), 1.4);
    return vec3<f32>(1.0, 0.93, 0.74) * cone * look.beam.w * (0.38 + 0.62 * max(dot(n, -d / l), 0.0)) * far * 2.6;
}

fn fog_at(distance: f32) -> f32 {
    return smoothstep(look.zenith.w, look.fog.w, distance);
}
// ---- ... to here

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var atlas_sampler: sampler;

// The same list is in crates/oc-sky/src/mesh.rs.
const LIT: u32 = 0u;
const SIGN: u32 = 1u;
const CUT: u32 = 2u;
const GLOW: u32 = 3u;
const PUFF: u32 = 4u;
const DOME: u32 = 5u;
const RAIN: u32 = 6u;
const FAR: u32 = 7u;
const MARK: u32 = 8u;
const NIGHT: u32 = 9u;
const BIRD: u32 = 10u;
const MIRROR: u32 = 11u;
const MIST: u32 = 12u;
// Added to the group of a sign whose letters are dark by day and take the colour of its paint while it is lit; `art::DIM` of its panel
// glows then.
const TURNS: u32 = 8u;
const DIM: f32 = 30.0 / 255.0;

const RAIN_BOX: vec3<f32> = vec3<f32>(38.0, 26.0, 38.0);
const SNOW_BOX: f32 = 0.6;
const BIRD_BOX: f32 = 500.0;
// No street mirrors a lamp or a sign from farther off than this. Between it and the eye may be a lawn or a beach.
const STREAK_END: f32 = 45.0;
const TURN: f32 = 6.2831853;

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
    @location(5) @interpolate(flat) extra: f32,
    // How lit the lamps are here; a whole sign goes on at once.
    @location(6) @interpolate(flat) lamps: f32,
};

// A streak of the rain or a flake, repeated in a box round the camera. At least a pixel wide, or it would flicker.
fn rain_at(seed: vec3<f32>, corner: vec2<f32>, rank: f32) -> vec3<f32> {
    let eye = view.world_position.xyz;
    let snows = look.drops.w < 0.0;
    let size = RAIN_BOX * select(1.0, SNOW_BOX, snows);
    var at = (fract(seed + look.drops.xyz - eye / size) - 0.5) * size + eye;
    // Every flake sways its own way as it sinks. A weak machine draws fewer of them.
    if (snows) { at += vec3<f32>(0.35, 0.0, 0.35) * sin(look.ambient_up.w * (0.8 + seed.yzx) + seed.zxy * 50.0); }
    let amount = abs(look.drops.w) * select(1.0, 0.4 + 0.3 * look.beam_dir.w, snows);
    let to = at - eye;
    let far = length(to);
    // It never falls in a room. From inside one, it falls right before the window; under any other roof, not close by.
    let indoors = all(at.xz > look.room.xy) && all(at.xz < look.room.zw) && at.y < eye.y + 5.0;
    let looks_out = all(eye.xz > look.room.xy) && all(eye.xz < look.room.zw);
    if (rank >= amount || indoors || (look.drift.z > 0.5 && far < 9.0 && !looks_out)) { return eye - vec3<f32>(0.0, 500.0, 0.0); }
    if (snows) {
        let right = normalize(cross(to, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(0.0001, 0.0, 0.0));
        let up = cross(right, to / max(far, 0.01));
        return at + (right * corner.x + up * (corner.y * 2.0 - 1.0)) * max(0.016 + 0.010 * seed.x, far / max(look.grid.x, 160.0) * 0.75);
    }
    let way = normalize(look.fall.xyz + vec3<f32>(0.0, -0.001, 0.0));
    let side = normalize(cross(way, to) + vec3<f32>(0.0001, 0.0, 0.0));
    return at + way * corner.y * (0.35 + 0.05 * length(look.fall.xyz)) + side * corner.x * max(0.004, far / max(look.grid.x, 160.0) * 0.55);
}

// A wing of a gull. Its flock circles and moves along slowly.
fn bird_at(flock: vec3<f32>, own: vec3<f32>, corner: vec2<f32>, beat: f32) -> vec3<f32> {
    let eye = view.world_position.xyz;
    let seconds = look.ambient_up.w;
    let turn = seconds * 0.16 + flock.x * 40.0;
    let glide = vec2<f32>(seconds * 0.007, seconds * 0.004);
    let square = (fract(flock.xz + glide - eye.xz / BIRD_BOX) - 0.5) * BIRD_BOX + eye.xz;
    let ahead = vec3<f32>(cos(turn), 0.0, -sin(turn));
    let right = vec3<f32>(-ahead.z, 0.0, ahead.x);
    let middle = vec3<f32>(square.x, flock.y, square.y) + vec3<f32>(sin(turn), 0.0, cos(turn)) * 34.0 + own * vec3<f32>(13.0, 5.0, 13.0);
    // They beat for a while, then glide.
    let beating = smoothstep(-0.1, 0.5, sin(seconds * 0.7 + beat * 40.0));
    let lift = sin((seconds * 2.6 + beat) * TURN) * 0.42 * beating + 0.12;
    // Far away a wing is still two pixels long.
    let size = max(0.85, distance(middle, eye) / max(look.grid.x, 160.0) * 2.4);
    return middle + (right * corner.x + vec3<f32>(0.0, abs(corner.x) * lift, 0.0) + ahead * corner.y * (0.31 - 0.21 * abs(corner.x))) * size;
}

// The streak a lamp or a sign leaves on wet ground or on the water. `foot` is the place below it on the mirror; `size` half its
// width and its height over the mirror, and their signs say which corner this is. w: half the streak's width here.
fn mirror_at(foot: vec3<f32>, faces: vec3<f32>, size: vec2<f32>) -> vec4<f32> {
    let eye = view.world_position.xyz;
    let to = eye.xz - foot.xz;
    let far = max(length(to), 0.1);
    let way = to / far;
    let high = abs(size.y);
    let water = faces.y > 0.5;
    // In low quality, under the ground, behind the sign, too far or nothing to mirror in: gone.
    if (look.beam_dir.w < 0.5 || eye.y < foot.y + 0.3 || (!water && (dot(faces.xz, way) < 0.05 || look.wet.x < 0.1 || far > STREAK_END))) {
        return vec4<f32>(eye - vec3<f32>(0.0, 500.0, 0.0), 1.0);
    }
    let middle = far * high / (high + eye.y - foot.y);
    let half = min(min(0.5 + far * 0.15, middle * 0.8), (far - middle) * 0.9);
    let on = middle + sign(size.y) * half;
    // On a street a mirrored sign gets narrower towards the eye, so neighbours lie side by side. Waves spread a lamp anyhow.
    let wide = abs(size.x) * select(1.0 - on / far, 1.0, water) + select(0.05, 0.0, water);
    let p = foot.xz + way * on + vec2<f32>(-way.y, way.x) * sign(size.x) * wide;
    // Each at its own height, or the first of two in one place would be another one in every picture.
    return vec4<f32>(p.x, foot.y + 0.03 + 0.02 * hash(foot.xz + high), p.y, wide);
}

@vertex
fn vertex(v: Vertex) -> Varying {
    var out: Varying;
    out.code = u32(v.colour.a * 255.0 + 0.5);
    out.extra = v.normal.w * 127.0;
    out.colour = v.colour.rgb;
    out.uv = v.uv;
    out.normal = v.normal.xyz;
    var world = mesh_position_local_to_world(get_world_from_local(v.instance), vec4<f32>(v.position, 1.0)).xyz;
    var steady = false;
    if (out.code == RAIN) {
        world = rain_at(v.position, v.uv, v.normal.w);
        steady = true;
    } else if (out.code == BIRD) {
        world = bird_at(v.position, v.normal.xyz, v.uv, v.normal.w);
        out.normal = vec3<f32>(0.0, 1.0, 0.0);
        steady = true;
    } else if (out.code == MIRROR) {
        let streak = mirror_at(v.position, v.normal.xyz, v.uv);
        world = streak.xyz;
        // How far across and how wide, both straight along the streak; the pixel divides them.
        out.uv = sign(v.uv) * vec2<f32>(streak.w, 1.0);
        out.normal = vec3<f32>(streak.w, v.normal.y, 0.0);
        steady = true;
    } else if (out.code == DOME || out.code == MARK || out.code == PUFF || out.code == MIST) {
        steady = true;
    }
    out.world = world;
    out.lamps = lamps_at(v.position.xz);
    if (out.code == MIRROR && v.normal.y < 0.5) {
        out.lamps *= 1.0 - smoothstep(STREAK_END * 0.45, STREAK_END, distance(view.world_position.xz, v.position.xz));
    }
    let clip = position_world_to_clip(world);
    out.clip = wobble(clip, select(world.y, 0.0, steady));
    return out;
}

// The coast: east of it, and nowhere else, the horizon is the sea's.
const COAST: f32 = 659.0;

// Out in the west the land goes on towards the east for longer than anybody sees.
fn inland(dir: vec3<f32>) -> f32 {
    let shore = (COAST - view.world_position.x) / max(dir.x, 0.001);
    return smoothstep(1.8, 2.8, shore / look.fog.w);
}
fn high_up() -> f32 { return smoothstep(8.0, 40.0, view.world_position.y); }

// Hills on the land side, with the lamps of other towns by night, and before them the woods in which the fields end.
fn hills(dir: vec3<f32>, behind: vec3<f32>, clear: f32, lamps: f32) -> vec3<f32> {
    if (dir.y > 0.09) { return behind; }
    let land = max(smoothstep(-0.30, 0.15, -dir.x), inland(dir));
    let round = atan2(dir.z, -dir.x);
    let way = normalize(dir.xz + 0.0001);
    // The angle has a seam in the east, where the hills go by the way itself.
    let east = smoothstep(0.30, 0.60, dir.x);
    let ridge = mix(noise(vec2<f32>(round * 4.0 + 20.0, 1.0)), noise(way * 4.0 + 31.0), east);
    let knobs = mix(noise(vec2<f32>(round * 15.0 + 60.0, 5.0)), noise(way * 15.0 + 47.0), east);
    let height = land * (0.016 + 0.052 * ridge + 0.016 * knobs);
    // Below the horizon lies haze, up to where land that is drawn ends; it has no edge against the sky.
    let ground = haze(dir);
    var c = mix(ground, behind, smoothstep(-0.05, 0.0, dir.y));
    if (dir.y < height) {
        let deep = mix(ground, look.zenith.rgb * 0.55 + look.fog.rgb * 0.2, 0.34 * clear);
        c = mix(mix(c, ground, land), deep, smoothstep(-0.012, 0.012, dir.y) * smoothstep(0.0, 0.25, land));
        let cell = floor(vec2<f32>(round * 210.0, dir.y * 230.0));
        let lit = step(0.955, hash(cell + 400.0)) * step(0.0, dir.y) * smoothstep(height, height * 0.4, dir.y);
        c += LAMP_LIGHT * lit * lamps * look.sun_colour.w * clear * 0.6;
    }
    // Who stands on the ground sees woods where the fields end, some near, some far, with gaps. From higher up one looks over them.
    let low = (1.0 - high_up()) * smoothstep(0.5, 0.9, land);
    if (low > 0.0 && dir.y < 0.03) {
        let far = noise(way * 6.0 + 11.0);
        let crowns = 0.55 * noise(way * 34.0 + 90.0) + 0.45 * noise(way * 120.0 + 200.0);
        let tops = low * (0.003 + smoothstep(0.25, 0.75, far) * (0.004 + 0.016 * crowns));
        if (dir.y < tops) {
            // Darker than the haze they stand in, by day and by night, and greener; it is thickest at their feet.
            let thin = 0.4 + 0.6 * smoothstep(0.0, 0.007, dir.y);
            c = mix(ground, ground * vec3<f32>(0.44, 0.55, 0.42), clear * thin * (0.42 + 0.33 * far));
        }
    }
    return c;
}

fn horizon(dir: vec3<f32>, clear: f32) -> vec3<f32> {
    var c = sky(dir);
    if (look.beam_dir.w > 1.5 && look.glow.w > 0.02 && look.disc.w > 0.05 && dir.y > 0.0) {
        // Rays between the clouds round a low sun: one noise by the angle round it, on the dome only.
        let across = normalize(vec3<f32>(look.disc.z, 0.0, -look.disc.x));
        let turn = atan2(dot(dir, across), dot(dir, cross(look.disc.xyz, across)));
        let ray = smoothstep(0.42, 0.80, noise(vec2<f32>(turn * 7.0 + 40.0, look.ambient_up.w * 0.05)));
        c += look.glow.rgb * ray * pow(max(dot(dir, look.disc.xyz), 0.0), 7.0) * look.glow.w * look.disc.w * 0.45;
    }
    // Over the sea a pale layer of haze lies on the horizon.
    let over = smoothstep(0.1, 0.8, dir.x) * pow(1.0 - clamp(dir.y, 0.0, 1.0), 16.0) * (1.0 - 0.8 * look.sun_colour.w);
    // High up one sees the haze the sea ends in, which must meet the sky without an edge.
    let pale = over * mix(1.0, smoothstep(0.0, 0.08, dir.y), high_up());
    c = mix(c, haze(dir) * 1.05 + 0.02, pale * 0.7 * (1.0 - inland(dir)));
    return hills(dir, c, clear, look.lamps.x);
}

// Letters stay readable at any size: sharp edges between the texels near by, the mean of what a pixel covers far away.
fn picture(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(atlas));
    let at = uv * size;
    let seam = floor(at + 0.5);
    let sharp = seam + clamp((at - seam) / max(fwidth(at), vec2<f32>(0.001)), vec2<f32>(-0.5), vec2<f32>(0.5));
    return textureSampleGrad(atlas, atlas_sampler, sharp / size, dpdx(uv) * 0.7, dpdy(uv) * 0.7);
}

// Smoke, shine and marks let through what lies behind them. Where the card blends them (`look.grid.w`, only what `SkyMaterial::soft`
// draws) each covers every pixel by its share; else it covers that share of the pixels, and the rest are left out.
fn left_out(cover: f32, threshold: f32) -> bool {
    return select(threshold > cover, (cover < 0.004), (look.grid.w > 0.5));
}
fn sheer(c: vec3<f32>, cover: f32, threshold: f32) -> vec4<f32> {
    return vec4<f32>(finish(c, threshold).rgb, select(1.0, min(cover, 1.0), look.grid.w > 0.5));
}

// How far something is, in the 8 bits of alpha that are free while the plate blurs what is not sharp (`metres` in lines.wesl): steps of
// a twenty-fifth, from a quarter of a metre.
fn far_id(distance: f32) -> f32 {
    return (1.0 + floor(clamp(log2(max(distance, 0.25) * 4.0) * 18.0, 0.0, 253.0))) / 255.0;
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let c = drawn(in);
    // What the card blends leaves alpha as it is, and the sky is 0.
    if (look.wet.w < 1.5 || look.grid.w > 0.5 || in.code == DOME) { return c; }
    return vec4<f32>(c.rgb, far_id(length(view.world_position.xyz - in.world)));
}

fn drawn(in: Varying) -> vec4<f32> {
    let threshold = bayer(in.clip.xy);
    var texel = picture(in.uv);
    // Smoke is no sign: close by it must not show the squares of its picture.
    let across = dpdx(in.uv);
    let down = dpdy(in.uv);
    if (in.code == PUFF || in.code == MIST) { texel = textureSampleGrad(atlas, atlas_sampler, in.uv, across, down); }
    let to_eye = view.world_position.xyz - in.world;
    let distance = length(to_eye);
    let night = look.sun_colour.w;
    let solid = in.extra / 127.0;
    let fog = fog_at(distance);
    // 1 in clear air, 0 in thick fog.
    let clear = smoothstep(110.0, 420.0, look.fog.w);
    let n = normalize(in.normal + vec3<f32>(0.0, 0.00001, 0.0));
    // A box has no picture.
    if (in.uv.x + in.uv.y <= 0.0) { texel = vec4<f32>(1.0); }

    if (in.code == DOME) {
        let c = finish(horizon(-to_eye / distance, clear), threshold);
        // For the line drawer the sky is 0, and what this shader draws else is left alone.
        return vec4<f32>(c.rgb, select(1.0, 0.0, look.wet.w > 0.5));
    }
    let far_haze = far_air(-to_eye / max(distance, 0.001));
    if (in.code == MIRROR) {
        let water = in.normal.y > 0.5;
        let side = in.uv.x / max(in.normal.x, 0.001);
        // Waves cut it into pieces, and so does rough ground, where the pieces stay in their places.
        var broken = 0.3 + 0.7 * smoothstep(0.25, 0.75, noise(in.world.xz * 4.6));
        if (water) { broken = 0.55 + 0.45 * sin(in.world.x * 7.0 + in.world.z * 9.0 + look.ambient_up.w * 2.6); }
        let bright = (1.0 - side * side) * (1.0 - in.uv.y * in.uv.y) * broken * in.lamps * (0.3 + 0.7 * night);
        // More pixels, each as much darker, or it would be a grid of bright dots: see `melted` in retro.wesl. Behind it lies what is
        // wet and unlit, or the water with the sky in it.
        // Snow on the ground mirrors nothing.
        let wet = look.wet.x * 0.5 * (1.0 - 0.9 * look.drift.w);
        var cover = sqrt(max(bright * select(wet, 0.75, water) * (1.0 - fog), 0.0));
        cover *= smoothstep(0.06, 0.20, cover);
        if (left_out(cover, threshold)) { discard; }
        let behind = select(look.ambient_up.rgb * 0.16, far_haze * 0.7, water);
        return sheer(mix(behind, in.colour * select(0.75, 1.0, water), cover), cover, threshold);
    }
    if (in.code == RAIN) {
        let shine = LAMP_LIGHT * 0.16 * look.lamps.x * night + spots(in.world, vec3<f32>(0.0, 1.0, 0.0)) * 0.5;
        if (look.drops.w < 0.0) {
            // Round where it is large enough to show that, and lost in the snow behind it farther off.
            let off = vec2<f32>(in.uv.x, in.uv.y * 2.0 - 1.0);
            if (length(off) > 1.0 + length(across) * 0.5 || threshold > 1.1 - distance * 0.045) { discard; }
            let white = look.ambient_up.rgb * 1.4 + look.sun_colour.rgb * 0.35 + 0.08 - 0.06 * night;
            let lamps = shine * 1.6 + beam(in.world, to_eye / distance) * 0.35;
            return finish(mix(white + lamps, far_haze, fog), threshold);
        }
        if (threshold > 0.52) { discard; }
        return finish(mix(look.fog.rgb, look.ambient_up.rgb, 0.5) * 1.22 + 0.03 + shine, threshold);
    }

    var light = mix(look.ambient_down.rgb, look.ambient_up.rgb, n.y * 0.5 + 0.5) + look.sun_colour.rgb * max(dot(n, look.sun.xyz), 0.0);

    if (in.code == FAR) {
        // Shapes in the haze. Near by the real house stands round this one.
        if (distance < 150.0) { discard; }
        // The haze lies thickest on the ground, so no foot is seen.
        let low = smoothstep(-6.0, 42.0, in.world.y);
        // From the edge of the country they are lost in the hills behind them, or they would be paler than those. Nearer the line of the
        // hills would be seen through the walls.
        var behind = far_haze;
        let lost = smoothstep(1300.0, 1900.0, distance);
        if (lost > 0.0) { behind = mix(behind, hills(-to_eye / distance, far_haze, clear, 0.0), lost); }
        var c = mix(behind, in.colour * light, clear * low * mix(0.46, 0.16, smoothstep(250.0, 850.0, distance)));
        // Rows of windows; far away each fills its whole place, or they would flicker.
        let place = in.world / vec3<f32>(3.8, 3.5, 3.8) * (1.0 - abs(n)) + n * 7.0;
        let cell = floor(place);
        let inside = abs(place - cell - 0.5) * (1.0 - abs(n));
        let edge = mix(0.27, 0.5, smoothstep(380.0, 620.0, distance));
        if (n.y < 0.5 && max(inside.x, max(inside.y, inside.z)) <= edge && hash(cell.xz + cell.y * 17.0 + in.extra * 3.0) < look.lamps.y * 0.6) {
            c = mix(c, vec3<f32>(1.0, 0.82, 0.52), look.lamps.x * night * clear * low * mix(0.75, 0.35, smoothstep(300.0, 900.0, distance)));
        }
        return finish(c, threshold);
    }
    if (in.code == GLOW || in.code == NIGHT) {
        let on = select(1.0, in.lamps, in.code == NIGHT);
        // Where light is blended a thin rest of it is still seen: the glow has to end softer than dots do, or it has a rim.
        // The board hides the brightest part of the glow round neon letters, so that has to be strong at the board's rim.
        let ends = select(1.0, texel.a * select(1.0, 2.5, in.code == NIGHT), look.grid.w > 0.5);
        let cover = texel.a * ends * solid * on * (1.0 - 0.85 * fog);
        if (left_out(cover, threshold)) { discard; }
        return sheer(in.colour * texel.rgb, cover, threshold);
    }

    let up = vec3<f32>(0.0, 1.0, 0.0);
    // The baked lamp light is not at hand here, so everything low gets some.
    light += LAMP_LIGHT * 0.26 * in.lamps * (0.35 + 0.65 * night) * clamp(1.15 - in.world.y / 6.5, 0.0, 1.0);
    if (in.code == PUFF || in.code == MARK) {
        if (left_out(texel.a * solid, threshold)) { discard; }
        light = mix(look.ambient_down.rgb, look.ambient_up.rgb, 0.75) + look.sun_colour.rgb * 0.42 + spots(in.world, up)
            + LAMP_LIGHT * 0.2 * in.lamps * night + beam(in.world, up) * 0.6;
        return sheer(mix(in.colour * texel.rgb * light, far_haze, fog), texel.a * solid, threshold);
    }
    if (in.code == MIST) {
        // Lit as the snow it is seen against, and somewhat more, at any hour: lit like smoke it would be a dark spot there.
        if (left_out(texel.a * solid, threshold)) { discard; }
        light = (look.ambient_up.rgb + look.sun_colour.rgb * look.sun.y) * (1.1 + 0.33 * look.cloud_top.w * (1.0 - night)) + 0.08;
        light += LAMP_LIGHT * 0.3 * in.lamps * night + spots(in.world, up) + beam(in.world, up) * 0.6;
        return sheer(mix(in.colour * mix(vec3<f32>(1.0), texel.rgb, 0.4) * light, far_haze, fog), texel.a * solid, threshold);
    }
    if (in.code == BIRD) {
        if (night > 0.75 || look.drops.w > 0.75) { discard; }
        return finish(mix(in.colour * light, far_haze, fog * 0.8), threshold);
    }

    light += beam(in.world, n) + spots(in.world, n);
    var base = in.colour;
    var glow = 0.0;
    if (in.code == CUT) {
        if (texel.a < 0.5) { discard; }
        base *= texel.rgb;
    } else if (in.code == SIGN) {
        let kind = u32(in.extra + 0.5);
        let group = kind % TURNS;
        let open = select(1.0, look.shops[(group + 3u) % 4u], group > 0u);
        let lit = in.lamps * open;
        if (kind >= TURNS) {
            base = mix(texel.rgb, base, clamp((texel.a - DIM) / (1.0 - DIM), 0.0, 1.0) * lit);
        } else {
            base *= texel.rgb;
        }
        glow = texel.a * lit;
    }
    let c = base * mix(light, vec3<f32>(1.06), glow);
    return finish(mix(c, far_haze, mix(fog, fog * fog, glow)), threshold);
}
