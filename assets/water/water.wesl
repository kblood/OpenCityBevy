// The water, the shore's bed and jetties, boats and foam. Light, fog and dither are the game's: worked out in display space, then
// cut to five bits a channel with an ordered dither.
import bevy_pbr::render::mesh_functions::{get_world_from_local, mesh_position_local_to_world, mesh_normal_local_to_world, get_tag};
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::position_world_to_clip;

// The first 28 rows are `struct Look` of assets/sky/retro.wesl, and the functions down to `fog_at` are its copies.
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
    // From here on by crates/oc-water/src/plugin/draw.rs.
    waves: array<vec4<f32>, 5>, // wave vector, phase, height
    wind: vec4<f32>,         // z: how white the crests are, w: metres the camera is under water, below 0 in the air
    dry: array<vec4<f32>, 24>, // eight boats: place, sine and cosine; aft and fore end; six half widths of the deck
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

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

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var skins: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var skins_sampler: sampler;

// The shadows of what moves, as src/shade.rs writes them: the same list and the same three functions as in retro.wesl. Without them
// nobody on the beach would have a shadow, for the city leaves the round one out where the thing has a real one.
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> shades: array<vec4<u32>, 176>;
const SHADES_END: u32 = 176u;
const SHADE_ROWS: u32 = 11u;

fn shade_cell(shade: u32, x: i32, y: i32) -> f32 {
    if (x < 0 || y < 0 || x > 31 || y > 31) { return 0.0; }
    let four = shades[shade + 3u + u32(y) / 4u];
    return f32((four[u32(y) % 4u] >> u32(x)) & 1u);
}

fn from_middle(shade: u32, off: vec2<f32>) -> f32 {
    let axes = bitcast<vec4<f32>>(shades[shade + 1u]);
    return length(vec2<f32>(dot(off, axes.xy), dot(off, axes.zw)));
}

fn moving_shade(at: vec3<f32>) -> vec2<f32> {
    var left = vec2<f32>(1.0);
    let slope = look.sun.xz / max(look.sun.y, 0.2);
    let away = -normalize(look.sun.xz);
    let side = vec2<f32>(-away.y, away.x);
    for (var i = 0u; i < SHADES_END; i += SHADE_ROWS) {
        let place = bitcast<vec4<f32>>(shades[i]);
        if (place.w <= 0.0) { break; }
        let off = at - place.xyz;
        if (off.y < -0.6 || off.y > 3.0 || dot(off.xz, off.xz) > 100.0) { continue; }
        if (abs(off.y) < 0.35) {
            left.y = min(left.y, 1.0 - 0.55 * place.w * (1.0 - smoothstep(0.25, 1.0, from_middle(i, off.xz))));
        } else if (off.y > 0.0 && dot(off.xz, away) < 0.12) {
            // Between the thing and the sun.
            continue;
        }
        // Down the ray to the level the thing stands on: there its picture lies.
        let on = off.xz - slope * off.y;
        let map = bitcast<vec4<f32>>(shades[i + 2u]);
        let cell = (vec2<f32>(dot(on, side), dot(on, away)) - map.xy) * map.zw - 0.5;
        if (any(cell < vec2<f32>(-1.0)) || any(cell > vec2<f32>(32.0))) { continue; }
        let first = vec2<i32>(floor(cell));
        let part = fract(cell);
        let low = mix(shade_cell(i, first.x, first.y), shade_cell(i, first.x + 1, first.y), part.x);
        let high = mix(shade_cell(i, first.x, first.y + 1), shade_cell(i, first.x + 1, first.y + 1), part.x);
        left.x = min(left.x, 1.0 - place.w * smoothstep(0.15, 0.85, mix(low, high, part.y)));
    }
    return left;
}

// Vertex codes; the same list is in crates/oc-water/src/mesh.rs.
const WATER: u32 = 1u;
const BED: u32 = 2u;
const FOAM: u32 = 3u;
const SKIN: u32 = 4u;
const GLASS: u32 = 5u;
const BOARDS: u32 = 6u;
const GLOW: u32 = 7u;
const WEED: u32 = 8u;
const SHAFT: u32 = 9u;

const TAG_BRAKE: u32 = 0x2000000u;
const TAG_LAMPS: u32 = 0x4000000u;
const TAG_OWN: u32 = 0x8000000u;
// The texture coordinates of a boat's own wheel, bar or tiller begin here: `boat::mark_helm`. The player who looks out of the boat sees
// the one that src/cab/helm.rs draws.
const OWN_HELM: f32 = 1.5;

// ---- the water's shape: the same numbers as in crates/oc-water/src/water.rs, but for the deep hollow, which nobody sees from above
const SEA: f32 = -2.0;
const POND: f32 = -0.25;
const QUAY: f32 = 612.0;
const EDGE: f32 = 659.0;
const NORTH: f32 = 612.0;
const SOUTH: f32 = -659.0;
const MOLE: f32 = -150.0;

fn lake_ring(p: vec2<f32>) -> f32 {
    return length((p - vec2<f32>(-190.0, 600.0)) / vec2<f32>(126.0, 31.0));
}

// About so many metres from the lake's waterline: its bed is so gentle that a foot of depth is a strip many metres wide.
// 3.73 is how much deeper it gets there from ring to ring.
fn lake_shore(p: vec2<f32>, depth: f32) -> f32 {
    let steepest = length((p - vec2<f32>(-190.0, 600.0)) / vec2<f32>(15876.0, 961.0));
    return depth * lake_ring(p) / (3.73 * max(steepest, 0.0001));
}

// The wetland south of the city: crates/oc-city/src/outland.rs. Its ground is drawn by itself; here it is evenly deep and calm.
fn marsh(p: vec2<f32>) -> bool {
    return p.x >= 84.0 && p.x <= EDGE && p.y >= -1000.0 && p.y <= -700.0;
}

// The channel through the headland into the wetland.
fn mouth(z: f32) -> f32 {
    return -3.6 + 0.45 * max(abs(z + 935.0) - 5.6, 0.0);
}

// How high an island's ground is `inland` metres from its shore, over the water.
fn beach(inland: f32, slope: f32, top: f32) -> f32 {
    return select(0.25 * inland, min(slope * inland, top - SEA), inland > 0.0);
}

// The three islands of outland.rs.
fn isles(p: vec2<f32>) -> f32 {
    if (p.x < 700.0) { return -99.0; }
    let light = beach((1.0 - length((p - vec2<f32>(1090.0, -640.0)) / vec2<f32>(46.0, 40.0))) * 40.0, 0.3, 2.6);
    let manor = beach((1.0 - length((p - vec2<f32>(1060.0, 760.0)) / vec2<f32>(80.0, 62.0))) * 62.0, 0.17, 1.6);
    let bare = beach((1.0 - length((p - vec2<f32>(830.0, -800.0)) / vec2<f32>(44.0, 34.0))) * 34.0, 0.17, 0.9);
    return SEA + max(light, max(manor, bare));
}

fn in_bay(p: vec2<f32>) -> bool {
    return (p.x > QUAY && (p.x > EDGE || (p.y >= SOUTH && p.y < NORTH))) || marsh(p);
}

fn level_at(p: vec2<f32>) -> f32 {
    return select(POND, SEA, p.x > 300.0 || p.y < -600.0);
}

fn bottom(p: vec2<f32>) -> f32 {
    if (marsh(p)) { return SEA - 0.9; }
    if (in_bay(p)) {
        let sand = min(-0.05 * (p.x - QUAY), -2.6 - 0.2 * (p.x - 664.0));
        let shelf = -6.5 - 0.0185 * max(p.x - EDGE, 0.0);
        if (p.x <= EDGE) { return select(-6.5, max(sand, -6.5), p.y < MOLE); }
        let ground = max(shelf + (max(sand, shelf) - shelf) * (1.0 - smoothstep(MOLE, MOLE + 30.0, p.y)), isles(p));
        return select(ground, min(ground, mouth(p.y)), p.x < 720.0 && abs(p.y + 935.0) < 35.0);
    }
    let ring = lake_ring(p);
    if (ring < 1.0) { return -3.75 * smoothstep(0.0, 0.8, 1.0 - ring); }
    return 0.0;
}

fn exposure(p: vec2<f32>) -> f32 {
    let bay = in_bay(p);
    if (!bay && lake_ring(p) >= 1.0) { return 0.0; }
    let deep = smoothstep(0.0, 2.2, level_at(p) - bottom(p));
    if (!bay) { return 0.13 * deep; }
    if (marsh(p)) {
        let sea = smoothstep(0.0, 2.2, SEA - mouth(p.y));
        return 0.06 + max(sea - 0.06, 0.0) * smoothstep(625.0, EDGE, p.x);
    }
    let along = smoothstep(MOLE - 6.0, MOLE + 14.0, p.y) * (1.0 - smoothstep(NORTH, NORTH + 40.0, p.y));
    let inside = along * (1.0 - smoothstep(620.0, EDGE + 40.0, p.x));
    return (1.0 - 0.76 * inside) * deep;
}

// Slope along x and z, height over still water.
fn swell(p: vec2<f32>) -> vec3<f32> {
    let open = exposure(p);
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < 5u; i++) {
        let w = look.waves[i];
        let a = dot(w.xy, p) - w.z;
        sum += vec3<f32>(w.xy * cos(a), sin(a)) * w.w * open;
    }
    return sum;
}

// Far away the surface is flat and only shaded: its cells are wider than the waves there.
fn near_waves(p: vec2<f32>) -> f32 {
    return 1.0 - smoothstep(46.0, 68.0, distance(p, view.world_position.xz));
}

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
    var world = mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0)).xyz;
    let code = u32(v.colour.a * 255.0 + 0.5);
    if (code == WATER || code == FOAM) {
        world.y = level_at(world.xz) + swell(world.xz).z * near_waves(world.xz);
    }
    if (code == WEED) {
        let sway = look.ambient_up.w * 1.1 + world.x * 0.7 + world.z * 0.4;
        world += vec3<f32>(sin(sway), 0.0, cos(sway * 0.8)) * 0.11 * v.uv.y;
    }
    out.clip = position_world_to_clip(world);
    if (code == FOAM) {
        // One hundredth nearer, so that it lies on the water. Depth runs backwards.
        out.clip.z *= 1.01;
    } else if (code == SKIN || code == GLASS) {
        out.clip = wobble(out.clip, 1.0);
    }
    out.world = world;
    out.normal = mesh_normal_local_to_world(v.normal.xyz, v.instance);
    out.uv = v.uv;
    out.colour = v.colour.rgb;
    out.code = code;
    out.layer = u32(max(v.normal.w, 0.0) * 127.0 + 0.5);
    out.tag = get_tag(v.instance);
    return out;
}

// Whether a place lies inside a boat's deck, where no water may show.
fn inside_boat(p: vec2<f32>) -> bool {
    for (var i = 0u; i < 8u; i++) {
        let place = look.dry[i * 3u];
        let d = p - place.xy;
        if (dot(d, d) > 64.0) { continue; }
        let q = vec2<f32>(d.x * place.w - d.y * place.z, d.x * place.z + d.y * place.w);
        let ends = look.dry[i * 3u + 1u];
        if (q.y < ends.x || q.y > ends.y) { continue; }
        let more = look.dry[i * 3u + 2u];
        var wide = array<f32, 6>(ends.z, ends.w, more.x, more.y, more.z, more.w);
        let t = clamp((q.y - ends.x) / (ends.y - ends.x), 0.0, 0.9999) * 5.0;
        let k = u32(t);
        if (abs(q.x) < mix(wide[k], wide[k + 1u], fract(t))) { return true; }
    }
    return false;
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

fn day_on(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    // As on land: the clouds' shadows are not in the cheapest picture.
    let open = 1.0 - smoothstep(0.45, 0.85, look.cloud_top.w);
    var shadow = 1.0;
    if (open > 0.0 && look.disc.w > 0.0 && look.beam_dir.w > 0.5) { shadow -= 0.38 * open * look.disc.w * clouds(at.xz * 0.0042).x; }
    var light = mix(look.ambient_down.rgb, look.ambient_up.rgb, n.y * 0.5 + 0.5);
    light += look.sun_colour.rgb * max(dot(n, look.sun.xyz), 0.0) * shadow * look.sun.w;
    return light;
}

fn light_on(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    return day_on(at, n) + beam(at, n) + spots(at, n);
}

const FOAM_COLOUR: vec3<f32> = vec3<f32>(0.90, 0.95, 0.94);

// How far the nearest upright wall in the water is: the quay, and the sea walls beside the city.
fn wall_at(p: vec2<f32>) -> f32 {
    // The wetland has banks of earth, and in its mouth there is no wall.
    if (marsh(p) || abs(p.y + 935.0) < 15.0) { return 9.0; }
    if (p.x < QUAY - 0.5 || (p.x > EDGE + 6.0 && abs(p.y) < 640.0)) { return 9.0; }
    if (p.y > SOUTH && p.y < NORTH) { return max(p.x - QUAY, 0.0); }
    return max(p.x - EDGE, 0.0);
}

// Foam along the hulls: 1 at the planks, 0 half a metre and more away.
fn hull_foam(p: vec2<f32>) -> f32 {
    var most = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let place = look.dry[i * 3u];
        let d = p - place.xy;
        if (dot(d, d) > 100.0) { continue; }
        let q = vec2<f32>(d.x * place.w - d.y * place.z, d.x * place.z + d.y * place.w);
        let ends = look.dry[i * 3u + 1u];
        if (ends.y <= ends.x) { continue; }
        let more = look.dry[i * 3u + 2u];
        var wide = array<f32, 6>(ends.z, ends.w, more.x, more.y, more.z, more.w);
        let t = clamp((q.y - ends.x) / (ends.y - ends.x), 0.0, 0.9999) * 5.0;
        let k = u32(t);
        let side = abs(q.x) - mix(wide[k], wide[k + 1u], fract(t));
        let end = max(ends.x - q.y, q.y - ends.y);
        most = max(most, 1.0 - smoothstep(0.05, 0.75, max(side, end)));
    }
    return most;
}

// Noise drawn out along the wind.
fn streaks(p: vec2<f32>, seconds: f32) -> f32 {
    let way = normalize(look.wind.xy + vec2<f32>(0.001, 0.0));
    let q = vec2<f32>(dot(p, way) * 0.22 - seconds * 0.35, dot(p, vec2<f32>(-way.y, way.x)) * 1.7);
    return noise(q) * 0.7 + noise(q * 2.7 + 5.0) * 0.3;
}

// The colour of the bottom as it is seen through so much water; red goes first. Where it is drawn: crates/oc-water/src/mesh.rs, and for
// the wetland crates/oc-wilds/src/land.rs.
fn bed_through(p: vec2<f32>, depth: f32) -> vec3<f32> {
    var floor_colour = vec3<f32>(0.43, 0.42, 0.30);
    if (marsh(p)) {
        floor_colour = vec3<f32>(0.35, 0.32, 0.22);
    } else if (in_bay(p)) {
        floor_colour = mix(vec3<f32>(0.79, 0.70, 0.51), vec3<f32>(0.57, 0.52, 0.38), smoothstep(655.0, 675.0, p.x));
    }
    return floor_colour * exp(-depth * vec3<f32>(0.15, 0.045, 0.04));
}

// The colour, and how much of the pixel is water.
fn water(in: Varying, eye: vec3<f32>, distance: f32, threshold: f32) -> vec4<f32> {
    let p = in.world.xz;
    let seconds = look.ambient_up.w;
    let soft = smoothstep(50.0, 260.0, distance);
    let wave = swell(p);
    let depth = level_at(p) + wave.z - bottom(p);
    // Small waves the grid does not have.
    let quick = vec2<f32>(noise(p * 0.9 + seconds * 0.5), noise(p.yx * 1.1 - seconds * 0.43)) - 0.5;
    var finer = vec2<f32>(0.0);
    if (look.beam_dir.w > 0.5) { finer = vec2<f32>(noise(p * 2.3 - seconds * 0.8), noise(p.yx * 2.6 + seconds * 0.7)) - 0.5; }
    let wind = min(length(look.wind.xy) / 12.0, 1.0);
    var slope = wave.xy * (1.0 - 0.7 * soft) + (quick * 0.14 + finer * 0.10) * (0.35 + 0.65 * wind) / (1.0 + distance * 0.025);
    if (look.drops.w > 0.0 && distance < 26.0) { slope += ripples(p * 1.7, seconds) * look.drops.w * 0.25; }
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    if (eye.y > 0.0) {
        // From below: a bright round overhead, the dark mirror of the deep around it.
        let window = smoothstep(0.55, 0.80, eye.y + dot(slope, eye.xz) * 0.8);
        return vec4<f32>(mix(look.fog.rgb * 1.15, sky(normalize(eye + vec3<f32>(-slope.x, 0.4, -slope.y))) * vec3<f32>(0.7, 0.95, 0.95), window), 1.0);
    }

    let steep = pow(1.0 - clamp(dot(-eye, n), 0.0, 1.0), 3.0);
    // Near the shore one looks through it on to the sand.
    let clear = exp(-max(depth, 0.0) * 0.8) * 0.8 * (1.0 - steep) * (1.0 - smoothstep(35.0, 80.0, distance));
    let shallow = exp(-max(depth, 0.0) * 0.55);
    var base = mix(in.colour, vec3<f32>(0.40, 0.60, 0.54), shallow);
    // The bottom also shines through what stays water, or where the card does not blend every shallow would be a grid of two colours.
    if (look.beam_dir.w > 0.5) { base = mix(base, bed_through(p, max(depth, 0.0)), 0.9 * exp(-max(depth, 0.0) * 0.5)); }
    base *= 0.92 + 0.30 * clamp(wave.z, -0.6, 0.8);
    let light = light_on(in.world, n);

    // White at the water's edge, and on the crests when it blows.
    let speckle = noise(p * 1.9 + seconds * 0.25) * 0.65 + noise(p * 5.3 - seconds * 0.4) * 0.35;
    var edge = 1.0 - smoothstep(0.02, 0.30, depth);
    // No surf on a still lake: a thin broken line.
    if (lake_ring(p) < 1.0) { edge = 0.5 * (1.0 - smoothstep(0.05, 0.40, lake_shore(p, depth))); }
    edge *= 0.55 + 0.45 * sin(seconds * 1.1 + p.y * 0.35);
    var high = 0.0;
    for (var i = 0u; i < 5u; i++) { high += look.waves[i].w; }
    let crest = smoothstep(0.35, 0.80, wave.z / max(high, 0.05)) * look.wind.z * exposure(p) * (1.0 - 0.75 * soft);
    // Where a wall or a hull stands in the water it washes up and down.
    let wash = max(1.0 - smoothstep(0.0, 1.5 + 0.5 * wind, wall_at(p)), hull_foam(p)) * (0.62 + 0.38 * sin(seconds * 1.4 + p.y * 0.55 + p.x * 0.4));
    let foamy = max(max(edge, crest), wash);
    var white = smoothstep(0.62, 0.82, speckle + 0.5 * foamy) * smoothstep(0.05, 0.35, foamy);
    if (distance < 60.0) {
        // Long thin lines of foam down the wind, so that one sees the water move; more of them when it blows.
        white = max(white, (0.22 + 0.35 * wind) * smoothstep(0.80, 0.92, streaks(p, seconds)) * (1.0 - smoothstep(12.0, 60.0, distance)));
    }
    // The card blends it, except in low quality and with outlines: `sheer` in the crate says the same.
    let open = clear * (1.0 - white);
    let blends = look.beam_dir.w > 0.5 && look.wet.w != 1.0;
    if (!blends && threshold < open) { discard; }

    var r = reflect(eye, n);
    r = normalize(vec3<f32>(r.x, max(r.y, 0.015), r.z));
    let mirrored = mix(look.ambient_down.rgb * 0.5, sky(r), mix(smoothstep(0.02, 0.18, r.y), 0.62, soft * 0.8));
    let c = mix(base * light, mirrored, 0.10 + 0.72 * steep);
    // Glitter, only on the way to the sun or the moon.
    let sunny = pow(max(dot(r, look.disc.xyz), 0.0), 22.0) * look.disc.w * (1.0 - look.sun_colour.w);
    let moonlit = pow(max(dot(r, look.moon.xyz), 0.0), 22.0) * look.moon.w * look.sun_colour.w * 0.45;
    let sparks = smoothstep(0.52, 0.80, noise(p * 3.1 + seconds * 1.3) * 0.6 + noise(p.yx * 4.7 - seconds * 1.7) * 0.4);
    let glitter = sparks * (1.0 - 0.6 * soft) * min(sunny + moonlit, 0.8);
    let seen = mix(mix(c, vec3<f32>(1.0, 0.97, 0.86), glitter), FOAM_COLOUR * min(light, vec3<f32>(1.15)), white);
    return vec4<f32>(seen, select(1.0, 1.0 - open, blends));
}

// How far something is, in the 8 bits of alpha that are free while the plate blurs what is not sharp (`metres` in lines.wesl): steps of
// a twenty-fifth, from a quarter of a metre.
fn far_id(distance: f32) -> f32 {
    return (1.0 + floor(clamp(log2(max(distance, 0.25) * 4.0) * 18.0, 0.0, 253.0))) / 255.0;
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let c = drawn(in);
    // What the card blends leaves alpha as it is.
    if (look.wet.w < 1.5 || (look.beam_dir.w > 0.5 && (in.code == WATER || in.code == GLASS))) { return c; }
    return vec4<f32>(c.rgb, far_id(length(view.world_position.xyz - in.world)));
}

fn drawn(in: Varying) -> vec4<f32> {
    let threshold = bayer(in.clip.xy);
    let to_eye = view.world_position.xyz - in.world;
    let distance = length(to_eye);
    let eye = -to_eye / max(distance, 0.001);
    let night = look.sun_colour.w;
    let seconds = look.ambient_up.w;
    let texel = textureSample(skins, skins_sampler, in.uv, in.layer);
    let fog = fog_at(distance);

    if (in.code == WATER) {
        if (inside_boat(in.world.xz)) { discard; }
        let seen = water(in, eye, distance, threshold);
        return vec4<f32>(finish(mix(seen.rgb, haze(eye), fog), threshold).rgb, seen.a);
    }

    if (in.code == SHAFT) {
        // Narrow and soft, and never quite still.
        let own = in.world.x * 0.31 + in.world.z * 0.23;
        let flicker = 0.7 + 0.3 * sin(seconds * 0.9 + own);
        let bright = (1.0 - abs(in.uv.x * 2.0 - 1.0)) * (1.0 - in.uv.y) * flicker * smoothstep(1.5, 5.0, distance) * (1.0 - fog);
        if (threshold > bright * 0.42) { discard; }
        return finish(look.fog.rgb * 1.25 + vec3<f32>(0.10, 0.16, 0.14), threshold);
    }

    var n = normalize(in.normal);
    // Sheets have one normal and two sides.
    if (in.code != FOAM && in.code != BED && dot(n, eye) > 0.0) { n = -n; }
    var base = in.colour;
    var glow = 0.0;
    var shine = 0.0;
    var hides = 1.0;
    let level = level_at(in.world.xz);
    var deep = level - in.world.y;
    // Inside a boat it is dry, also where the deck lies lower than the sea around it: at speed the stern sinks in. A boat full of
    // water has no dry deck.
    if (deep > 0.0 && (in.code == SKIN || in.code == GLASS) && n.y > -0.1 && inside_boat(in.world.xz)) { deep = 0.0; }

    if (in.code == FOAM) {
        if (inside_boat(in.world.xz)) { discard; }
        let speckle = noise(in.world.xz * 2.1) * 0.6 + noise(in.world.xz * 6.3 + seconds * 0.6) * 0.4;
        let rim = 1.0 - pow(abs(in.uv.x * 2.0 - 1.0), 3.0);
        if ((1.0 - in.uv.y) * (0.35 + 0.65 * rim) * (0.45 + 1.1 * speckle) < 0.12 + 0.88 * threshold) { discard; }
        n = vec3<f32>(0.0, 1.0, 0.0);
    } else if (in.code == SKIN || in.code == GLASS) {
        if ((in.tag & TAG_OWN) != 0u && in.uv.x > OWN_HELM) { discard; }
        if (in.code == GLASS) {
            // It hides half of what lies behind it, and right before the eye nothing. The card blends that, and the flatter one looks at
            // it the more of the sky is in it; or every other pixel is open.
            let blends = look.beam_dir.w > 0.5 && look.wet.w != 1.0;
            hides = 0.5 * smoothstep(2.5, 5.0, distance);
            if (select(threshold > hides, hides <= 0.0, blends)) { discard; }
            hides = select(1.0, hides * (1.0 + 0.7 * pow(max(1.0 - abs(dot(n, eye)), 0.0), 3.0)), blends);
        }
        base = texel.rgb;
        let a = u32(texel.a * 255.0 + 0.5);
        if (a > 100u && a < 160u) {
            base = texel.rgb * vec3<f32>(f32((in.tag >> 16u) & 255u), f32((in.tag >> 8u) & 255u), f32(in.tag & 255u)) / 255.0;
            shine = 0.16;
        } else if (a > 50u && a < 80u) {
            glow = select(0.0, night, (in.tag & TAG_LAMPS) != 0u);
        } else if (a > 20u && a < 45u) {
            glow = select(0.0, 0.62 * night, (in.tag & TAG_LAMPS) != 0u);
            if ((in.tag & TAG_BRAKE) != 0u) { glow = 1.0; }
        } else if (texel.b > texel.r + 0.05) {
            shine = 0.35;
        }
    } else if (in.code == GLOW) {
        glow = 1.0;
    } else if (in.code == BOARDS) {
        let board = in.uv.x / 0.14;
        base *= 0.86 + 0.28 * hash(vec2<f32>(floor(board), floor(in.uv.y * 0.3))) - select(0.0, 0.35, fract(board) < 0.1 && distance < 40.0);
    } else if (in.code == WEED) {
        base *= 0.72 + 0.16 * min(in.uv.y, 2.5);
    } else {
        base *= 0.90 + 0.20 * hash(floor(in.world.xz * 8.0) + floor(in.world.y * 8.0));
        if (in.code == BED) { base *= mix(1.0, 0.70, smoothstep(-0.32, -0.05, deep + 0.10 * noise(in.world.xz * 0.4))); }
        if (in.code == BED && deep > 0.5) {
            // Ripples in the sand, and darker patches of it.
            let p = in.world.xz;
            let ripple = sin(dot(p, vec2<f32>(6.3, 2.1)) + 3.0 * noise(p * 0.45));
            base *= 1.0 + 0.13 * ripple * smoothstep(0.5, 1.5, deep) * (1.0 - smoothstep(10.0, 26.0, distance));
            base *= 0.84 + 0.32 * noise(p * 0.16);
        }
        if (look.wet.x > 0.0 && n.y > 0.7) { base *= 1.0 - 0.18 * look.wet.x; }
    }
    var snowed = 0.0;
    if (look.drift.w > 0.0 && n.y > 0.5 && (in.code == BED || in.code == BOARDS)) {
        // Snow on the sand and on the piers, down to where the waves come.
        let patches = noise(in.world.xz * 0.5) * 0.5;
        let dry = 1.0 - smoothstep(-0.55, -0.15, deep + patches * 0.4);
        snowed = smoothstep(patches, patches + 0.4, look.drift.w) * dry;
        base = mix(base, vec3<f32>(0.92, 0.95, 1.0) * (1.0 + 0.30 * look.cloud_top.w * (1.0 - night)), snowed);
    }

    var light = day_on(in.world, n);
    if (look.beam_dir.w > 0.5 && in.code != FOAM && in.code != GLASS && in.code != GLOW && in.code != WEED) {
        // Sand, jetties and decks take the shadows of what moves, as dark as the city's ground does.
        let shade = moving_shade(in.world);
        let without_sun = mix(look.ambient_down.rgb, look.ambient_up.rgb, n.y * 0.5 + 0.5);
        light = mix(light, without_sun, look.cloud_low.w * (1.0 - shade.x)) * shade.y;
    }
    if (deep > 0.0 && glow == 0.0) {
        // Under water red goes first, and the waves throw nets of light.
        let net = noise(in.world.xz * 1.3 + seconds * 0.5) + noise(in.world.zx * 1.7 - seconds * 0.6) - 1.0;
        light *= 1.0 + 1.2 * smoothstep(0.12, 0.0, abs(net)) * exp(-deep * 0.14) * look.disc.w * max(n.y, 0.0);
        light *= exp(-deep * vec3<f32>(0.15, 0.045, 0.04));
    }
    light += beam(in.world, n) + spots(in.world, n);
    var c = base * mix(light, vec3<f32>(1.0), glow);
    if (snowed > 0.0) {
        // Never quite white, as in the city.
        let top = max(max(c.r, max(c.g, c.b)), 0.001);
        let knee = mix(0.80, 0.50, night);
        let rest = mix(0.17, 0.26, night);
        c *= mix(1.0, select(top, knee + rest * (1.0 - exp((knee - top) / rest)), top > knee) / top, snowed);
    }
    if (shine > 0.0 && glow < 0.5) {
        let r = reflect(eye, n);
        let fresnel = 0.25 + 0.75 * pow(1.0 - clamp(dot(-eye, n), 0.0, 1.0), 3.0);
        let sky_part = mix(look.fog.rgb, look.zenith.rgb, clamp(r.y, 0.0, 1.0));
        c = mix(c, mix(look.ambient_down.rgb * 0.55, sky_part, smoothstep(0.02, 0.16, r.y)), shine * fresnel * 0.75);
        c += look.sun_colour.rgb * pow(max(dot(r, look.sun.xyz), 0.0), 48.0) * shine * (1.0 - night);
    }
    return vec4<f32>(finish(mix(c, haze(eye), mix(fog, fog * fog, glow)), threshold).rgb, hides);
}
