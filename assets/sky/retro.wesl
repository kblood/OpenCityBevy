// The game's main shader. All light is worked out in display (gamma) space, as the consoles this look remembers did, then cut to
// five bits a channel with an ordered 4 x 4 dither. docs/LOOK.md says what each part costs.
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

// The street lamps of the blocks a hacker has put out are dark: a soft disc of six metres at the edge, fully dark in its middle.
// Windows, shop signs and neon use `lamps_at` and stay lit.
fn blocks_dark(at: vec2<f32>) -> f32 {
    if (blocks[0].w + blocks[1].w + blocks[2].w + blocks[3].w <= 0.0) { return 1.0; }
    var lit = 1.0;
    for (var i = 0u; i < 4u; i++) {
        let b = blocks[i];
        if (b.w > 0.0) {
            lit *= 1.0 - b.w * (1.0 - smoothstep(b.z - 6.0, b.z, distance(at, b.xy)));
        }
    }
    return lit;
}

// The street lamps that are on at a place: `lamps_at` less the blocks that are out.
fn street_lamps_at(at: vec2<f32>) -> f32 {
    return lamps_at(at) * blocks_dark(at);
}

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var skins: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var skins_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var baked: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var baked_sampler: sampler;
// Four broken street lamps, two in each vector; then the square that `baked`, `neon` and `roofs` show: its middle, and one over its size.
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var<uniform> dark: array<vec4<f32>, 3>;
// Lamps that are not in the baked light: where the bulb is, and its reach on the ground. The first without one ends the list.
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var<uniform> bulbs: array<vec4<f32>, 24>;
const BULBS: u32 = 8u;
// Behind the bulbs in the list: who sits in the nearest cars, the head and how clear the glass before them is. 0 ends them.
const SEATED: u32 = 16u;
// The nearest three rooms: walls (x, z, x, z); ceiling, lamps along x and z, where the front looks; the lamps' colour, and how much
// daylight comes in. A ceiling at 0 ends the list.
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var<uniform> rooms: array<vec4<f32>, 9>;
// The light of signs and shop windows on the ground, the same square as `baked`. Alpha: how much of it burns all night.
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var neon: texture_2d<f32>;

// The shadows of what moves, eleven vectors each, as src/shade.rs writes them. First the bits of three vectors of numbers: where the
// thing stands and how strong its shadow is, 0 ends the list; one over the half axes of the round shade under it; and of the picture
// of its shadow the corner and how many cells a metre has. Then the picture, 32 rows of 32 bits.
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var<uniform> shades: array<vec4<u32>, 176>;
// Red: how high the highest roof over each place is, 0 to 51 metres: `citymesh::bake_roofs`. Only snow and leaves ask for it.
// Green: how much of the sky one sees from the ground there: `citymesh::with_air`.
@group(constants::MATERIAL_BIND_GROUP) @binding(10) var roofs: texture_2d<f32>;

// The blocks a hacker has put out: centre (x, z), the reach of the block, and how far it is out (0 to 1, fading in). The newest four.
// Nothing is out when every amount is 0.
@group(constants::MATERIAL_BIND_GROUP) @binding(11) var<uniform> blocks: array<vec4<f32>, 4>;
const ROOF_TOP: f32 = 51.0;

// Where in the pictures of the ground a place is.
fn on_square(at: vec2<f32>) -> vec2<f32> {
    return (at - dark[2].xy) * dark[2].z + 0.5;
}

const SHADES_END: u32 = 176u;
const SHADE_ROWS: u32 = 11u;

// Vertex codes; the same list is in src/look.rs.
const LIT_WARM: u32 = 1u;
const DARK_GLASS: u32 = 2u;
const CURTAIN: u32 = 3u;
// Layers of the skins.
const GRASS: u32 = 4u;
const EARTH: u32 = 14u;
// `GROUND` in src/citymesh.rs: the land between and round the blocks. Fields, paths and pens have other colours.
const WASTE: vec3<f32> = vec3<f32>(111.0, 112.0, 95.0) / 255.0;
const LEAF: u32 = 11u;
// The twig layer (`Layer::Twigs` in src/look.rs): bare branches for winter crowns, with alpha 0 in the gaps.
const TWIGS: u32 = 26u;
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
const DECAL: u32 = 14u;
const CABLE: u32 = 15u;
const SIGNAL: u32 = 16u;
const TWIG: u32 = 74u;
const TWIG_FAR: u32 = 75u;
const CHERRY: u32 = 76u;
const WINTER: u32 = 77u;
const CONE: u32 = 64u;
const HALO: u32 = 65u;
const LINING: u32 = 66u;
const INSIDE: u32 = 67u;
const CROWN: u32 = 68u;
const EYE: u32 = 69u;
const SEARCH: u32 = 70u;
const METAL: u32 = 71u;
const CLOTH: u32 = 72u;
const STRING_BULB: u32 = 73u;

// What the outside of a vehicle is made of. `shine` holds it in front of the point, and behind the point how much of the made-up skyline
// is in it in Low; 0 is any other pane. The first four stand in the alpha of its skin as 208 and eight times the number, see `made_of` in
// src/look.rs.
const PAINT: u32 = 1u;
const MATT: u32 = 2u;
const STEEL: u32 = 3u;
const CHROME: u32 = 4u;
const GLASS: u32 = 5u;

const TAG_DETAIL: u32 = 0x1000000u;
const TAG_BRAKE: u32 = 0x2000000u;
const TAG_LAMPS: u32 = 0x4000000u;
const TAG_SEE_THROUGH: u32 = 0x8000000u;
const TAG_TINT: u32 = 0x10000000u;
// 0 to 3 from here on: how dark the glass of a car is.
const SHADE_SHIFT: u32 = 29u;
const TAG_ROOM: u32 = 0x80000000u;
const TAG_FUR: u32 = 1u;

// What the car the player looks out of does not show of its own body: from so far ahead of the eye on, up to so far ahead, what is
// higher over the eye than this. Mirrors, posts and the windscreen's frame near by, high scoops farther on. src/cab.rs draws a slim
// frame instead and counts with the same numbers.
const OWN_FROM: f32 = 0.25;
const OWN_NEAR: vec2<f32> = vec2<f32>(1.1, -0.25);
const OWN_FAR: vec2<f32> = vec2<f32>(2.0, -0.13);
// And its own steering wheel, whose texture coordinates begin here: `cab::mark_wheel`. The one that src/cab.rs draws is in sight.
const OWN_WHEEL: f32 = 1.5;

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
    // Of the car the player looks out of: how far over the eye it is and how far ahead, along the car's own axes.
    @location(7) own: vec2<f32>,
};

// Whether the card blends this with what lies behind it, as `Retro::soft` says: light in the air, glass, turning blades. Low quality and
// the outlines have dots instead: a share of the pixels.
@if(SOFT) const BLENDED: bool = true;
@if(!SOFT) const BLENDED: bool = false;

// Low quality has a program of its own, without all that only the others draw: a program keeps room for its longest part in every dot,
// also where it skips that part. `Retro::low` in src/look.rs says which one is meant.
@if(LOW) const LOW_ONLY: bool = true;
@if(!LOW) const LOW_ONLY: bool = false;

// How much the picture may cost: 0 low, 1 middle, 2 high.
fn quality() -> f32 {
    return select(look.beam_dir.w, 0.0, LOW_ONLY);
}

// Of light in the air some pixels are drawn and some are not. Few bright ones look like a grid; so there are more of them, each as much
// darker: `melted(b)` of the pixels in a colour `melted(b)` of the way from what lies behind to the lamp add up to
// `b`. The last few that would stand alone are left out.
fn melted(bright: f32) -> f32 {
    let cover = sqrt(max(bright, 0.0));
    return cover * smoothstep(0.06, 0.20, cover);
}

// The share of a lamp's colour that looks the same where it is blended, which is done in linear light. It ends without a rim.
fn poured(bright: f32) -> f32 {
    return pow(clamp(bright, 0.0, 1.0), 1.6);
}

// Whether nothing of a sheer thing is drawn here, of which that share is seen: glass and turning blades.
fn left_out(share: f32, threshold: f32) -> bool {
    return select(threshold > share, share <= 0.0, BLENDED);
}

// Half the width of the light under a street lamp, from the bulb (0) to the ground (1).
fn cone_width(down: f32) -> f32 {
    return mix(0.16, 2.5, down);
}

// The same of a searchlight, from its lens (0) to where it falls (1).
fn search_width(along: f32) -> f32 {
    return mix(0.2, 3.2, along);
}

// Stuck on a wall (see `Plan::stick`): a picture, poster or fitting. Its depth goes 1% towards the eye, so that the snapped
// corners of a flat face on a wall do not sink behind the wall at a slant. Reverse depth: a larger z over w is nearer.
const STUCK_PULL: f32 = 1.01;

@vertex
fn vertex(v: Vertex) -> Varying {
    var out: Varying;
    let world_from_local = get_world_from_local(v.instance);
    var world = mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    let code = u32(v.colour.a * 255.0 + 0.5);
    // A negative w is a layer stuck on a wall, stored as -(layer + 1): see `Builder::vertex`.
    let stuck = v.normal.w < 0.0;
    let layer = u32(abs(v.normal.w) * 127.0 + 0.5) - select(0u, 1u, stuck);
    let to_eye = view.world_position.xyz - world.xyz;
    out.uv = v.uv;
    if (code == TRUNK || code == CABLE || code == WINTER) {
        // Far away a trunk is thinner than a pixel and would come and go: it grows to a bit more than one.
        let pixel = length(to_eye) * 2.0 / (view.clip_from_view[1][1] * look.grid.y);
        let more = pixel * 0.55 - select(0.1, 0.014, code == CABLE);
        world = vec4<f32>(world.xyz + mesh_normal_local_to_world(v.normal.xyz, v.instance) * max(more, 0.0), 1.0);
    } else if (code == CONE || code == HALO || code == SEARCH) {
        // The light in the air under a lamp and round its bulb. Both turn to the eye, and are gone by day and in low quality.
        if (look.lamps.x <= 0.0 || look.beam_dir.w < 0.5) {
            world = vec4<f32>(view.world_position.xyz - vec3<f32>(0.0, 500.0, 0.0), 1.0);
        } else if (code == CONE) {
            let right = normalize(vec3<f32>(to_eye.z, 0.0, -to_eye.x) + vec3<f32>(0.0001, 0.0, 0.0));
            out.uv.x = v.uv.x * cone_width(v.uv.y);
            world = vec4<f32>(world.xyz + right * out.uv.x, 1.0);
        } else if (code == SEARCH) {
            // It slants, so it turns about its own line, which is the mesh's z: both ends the same way, also for an eye that is in it.
            let right = normalize(cross(to_eye, world_from_local[2].xyz) + vec3<f32>(0.0001, 0.0, 0.0));
            out.uv.x = v.uv.x * search_width(v.uv.y);
            world = vec4<f32>(world.xyz + right * out.uv.x, 1.0);
        } else {
            let far = max(length(to_eye), 0.01);
            let back = to_eye / far;
            let right = normalize(vec3<f32>(back.z, 0.0, -back.x) + vec3<f32>(0.0001, 0.0, 0.0));
            // Blended, its thin rest is seen as well, so there is more of it.
            let half = (0.5 + 0.006 * far) * select(1.0, 1.6, BLENDED);
            world = vec4<f32>(world.xyz + (right * v.uv.x + cross(back, right) * v.uv.y) * half + back * 0.25, 1.0);
        }
    } else if (code == TWIG_FAR) {
        // A crown under 40 pixels across has no room for its extra cards: they are put out of sight here. Two cards stay.
        let pixels = 2.5 * view.clip_from_view[1][1] * look.grid.y / (2.0 * max(length(to_eye), 0.01));
        if (pixels < 40.0) {
            world = vec4<f32>(view.world_position.xyz - vec3<f32>(0.0, 500.0, 0.0), 1.0);
        }
    } else if (layer == LEAF && look.beam_dir.w > 0.5) {
        // Crowns lean before the wind and their leaves shake.
        let wind = look.fall.xz;
        let seconds = look.ambient_up.w;
        let high = clamp(world.y - 1.5, 0.0, 12.0);
        let lean = (0.55 + 0.45 * sin(seconds * 1.7 + world.x * 0.09 + world.z * 0.13)) * high * 0.0035;
        let shake = sin(seconds * 5.3 + world.x * 1.9 + world.z * 2.3 + world.y * 1.4) * min(high, 3.0) * 0.004 * min(length(wind), 14.0);
        world = vec4<f32>(world.x + wind.x * lean + shake, world.y, world.z + wind.y * lean - shake, 1.0);
    }
    let face = mesh_normal_local_to_world(v.normal.xyz, v.instance);
    out.clip = wobble(position_world_to_clip(world.xyz), world.y);
    if (stuck) { out.clip.z *= STUCK_PULL; }
    // The wall behind a lining wobbles by itself; this keeps it behind. Floors do not wobble.
    if ((get_tag(v.instance) & TAG_ROOM) != 0u && world.y > 0.2) { out.clip.z *= 1.01; }
    out.world = world.xyz;
    out.normal = face;
    out.colour = v.colour.rgb;
    out.code = code;
    out.layer = layer;
    out.tag = get_tag(v.instance);
    out.own = vec2<f32>(0.0);
    if ((out.tag & TAG_SEE_THROUGH) != 0u) {
        out.own = vec2<f32>(dot(-to_eye, normalize(world_from_local[1].xyz)), dot(-to_eye, normalize(world_from_local[2].xyz)));
    }
    return out;
}

// Red: how much sun the ground misses. Green: street lamp light.
fn ground_light(at: vec2<f32>) -> vec2<f32> {
    var light = textureSampleLevel(baked, baked_sampler, on_square(at), 0.0).rg;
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
    for (var i = 0u; i < BULBS; i++) {
        let bulb = bulbs[i];
        if (bulb.w <= 0.0) { break; }
        let way = bulb.xyz - at;
        if (abs(way.y) > 6.0) { continue; }
        let pool = clamp(1.6 * (1.0 - length(way.xz) / bulb.w), 0.0, 1.0);
        best = max(best, pool * (0.45 + 0.55 * max(dot(n, normalize(way + vec3<f32>(0.0, 0.01, 0.0))), 0.0)));
    }
    return best;
}

// One cell of the picture of a shadow, 0 outside of it.
fn shade_cell(shade: u32, x: i32, y: i32) -> f32 {
    if (x < 0 || y < 0 || x > 31 || y > 31) { return 0.0; }
    let four = shades[shade + 3u + u32(y) / 4u];
    return f32((four[u32(y) % 4u] >> u32(x)) & 1u);
}

// How far a place is from the middle of the round shade under a thing, 1 at its edge.
fn from_middle(shade: u32, off: vec2<f32>) -> f32 {
    let axes = bitcast<vec4<f32>>(shades[shade + 1u]);
    return length(vec2<f32>(dot(off, axes.xy), dot(off, axes.zw)));
}

// People, animals and cars throw their own shape on the ground, on kerbs and on walls. x: how much of the sun they leave, y: how much
// of all light, for close under a thing it is dark at any hour.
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

// How strong the real shadow is of the thing whose round one a place belongs to.
fn has_shade(at: vec3<f32>) -> f32 {
    var most = 0.0;
    for (var i = 0u; i < SHADES_END; i += SHADE_ROWS) {
        let place = bitcast<vec4<f32>>(shades[i]);
        if (place.w <= 0.0) { break; }
        let off = at - place.xyz;
        if (abs(off.y) < 0.35 && from_middle(i, off.xz) < 1.05) { most = max(most, place.w); }
    }
    return most;
}

// Which of the rooms a place is in, or 9.
fn room_of(at: vec3<f32>) -> u32 {
    for (var i = 0u; i < 9u; i += 3u) {
        let top = rooms[i + 1u].x;
        if (top <= 0.0) { break; }
        let walls = rooms[i];
        // Upstairs there is another storey below.
        if (at.y < top + 0.05 && at.y > abs(rooms[i + 1u].w) - 1.15 && all(at.xz > walls.xy) && all(at.xz < walls.zw)) { return i; }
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

// What signs and shop windows throw on the ground, and on whatever stands low over it.
fn neon_light(at: vec2<f32>) -> vec3<f32> {
    let c = textureSampleLevel(neon, baked_sampler, on_square(at), 0.0);
    return c.rgb * mix(max(look.shops.y, look.shops.w), 1.0, c.a);
}

// What a smooth thing shows: all but the sky, and how much of the sky comes to that and on which way. The sky is the dearest part of a
// mirror. It is made in one place for all of them, and last, so that nothing but these has to be kept meanwhile.
struct Seen {
    own: vec3<f32>,
    way: vec3<f32>,
    above: vec3<f32>,
}

// What a wet street shows: the sky, a dark row of houses under it, and the street lamps, signs and shop windows as long streaks.
// Nothing is traced: the baked light of the ground a few steps farther on stands for what hangs over it. Far away (`soft` 1) only
// the mean of it, as the waves are smaller than a pixel there.
fn mirror(at: vec3<f32>, eye: vec3<f32>, n: vec3<f32>, soft: f32) -> Seen {
    var r = reflect(eye, n);
    r = normalize(vec3<f32>(r.x, max(r.y, 0.015), r.z));
    let rich = quality();
    let above = mix(smoothstep(0.02, 0.18, r.y), 0.62, soft);
    var c = look.ambient_down.rgb * 0.5 * (1.0 - above);
    if (rich < 0.5) { c += mix(look.fog.rgb, look.zenith.rgb, r.y) * above; }
    if (look.lamps.x > 0.0) {
        let ahead = r.xz / max(r.y, 0.09);
        let steps = select(select(1u, 3u, rich > 0.5), 5u, rich > 1.5);
        var shine = 0.0;
        var signs = vec3<f32>(0.0);
        for (var i = 0u; i < steps; i++) {
            let on = at.xz + ahead * (1.4 + (5.2 / f32(steps)) * f32(i));
            let g = ground_light(on).y;
            shine += g * g * g;
            if (rich > 0.5) { signs += neon_light(on); }
        }
        let share = 3.0 / f32(steps);
        let dark = lamps_at(at.xz) * (0.45 + 0.55 * look.sun_colour.w);
        c += (LAMP_LIGHT * shine * 0.62 + signs * 0.75) * share * dark;
    }
    return Seen(c, r, vec3<f32>(above));
}

// `c` with what is mirrored in it, in Middle and High, by what it is made of (`kind`): a street 24 metres wide, a row of houses of uneven
// heights on its other side, each with windows, and the sky over them. Nothing is traced. Panes that stand still do not lie in quite the
// same plane.
// A vehicle mirrors the same street without its houses one by one: a dark band that goes over into the sky and the road. A bonnet
// or a windscreen shows so little of the street that a window over there was a dark square on it. What is smooth on it has a clear picture
// and a small, strong light of the sun; what is rough has only the mean of both, wide and weak.
// `gloss` is how much a pane mirrors, `bow` which way a flat bar of chrome looks because it is really round, `sunlit` how much sun gets
// there, `bare` how much of it no snow covers, `lamps` how far the street lamps are on.
fn surfaced(c: vec3<f32>, kind: u32, gloss: f32, at: vec3<f32>, eye: vec3<f32>, n: vec3<f32>, still: bool, bow: f32, distance: f32,
    sunlit: f32, bare: f32, lamps: f32) -> Seen {
    let away = 1.0 - clamp(dot(-eye, n), 0.0, 1.0);
    let aslant = away * away * away;
    var r = reflect(eye, n);
    if (kind == CHROME) {
        // From near each bar has the sky over the road in it.
        r = reflect(eye, normalize(vec3<f32>(n.x, n.y + 0.36 * bow * (1.0 - smoothstep(6.0, 16.0, distance)), n.z)));
    }
    let sun = look.sun_colour.rgb * look.disc.w * sunlit * bare;
    let to_sun = max(dot(r, look.disc.xyz), 0.0);
    if (kind == MATT || kind == STEEL) {
        // Metal gives what it mirrors its own colour.
        let steel = kind == STEEL;
        let over = mix(look.ambient_down.rgb * 0.62, mix(look.fog.rgb, look.zenith.rgb, 0.35), smoothstep(-0.35, 0.75, r.y));
        let own = select(vec3<f32>(1.0), min(c * 1.9, vec3<f32>(1.0)), steel);
        let much = (select(0.02, 0.34, steel) + 0.20 * aslant) * bare;
        let light = pow(to_sun, select(6.0, 20.0, steel)) * select(0.10, 0.60, steel);
        return Seen(mix(c, over * own, much) + sun * own * light, r, vec3<f32>(0.0));
    }
    if (still) {
        let pane = hash(floor(vec2<f32>(dot(at.xz, abs(n.zx)) * 0.5, at.y / 3.2))) - 0.5;
        r = normalize(r + pane * 0.05 * vec3<f32>(abs(n.z), 1.0, abs(n.x)));
    }
    let hit = at + r * (24.0 / max(length(r.xz), 0.06));
    var roof = 11.0 + 2.5 * sin(hit.x * 0.13) + 2.5 * sin(hit.z * 0.11);
    var bright = 0.56;
    // How many metres one takes to go over into the other: few for what is polished.
    var soft = 5.0;
    if (kind != 0u) { soft = select(2.4, 1.0, kind == CHROME) + 0.15 * distance; }
    if (still) {
        let own = hash(floor(hit.xz / 17.0));
        roof = 6.0 + 17.0 * own * own;
        bright = 0.42 + 0.38 * fract(own * 7.3);
        if (fract(hit.y / 3.2) > 0.45 && fract((hit.x + hit.z) / 2.6) > 0.5) { bright *= 0.62; }
        soft = 0.4;
    }
    var above = smoothstep(-soft, soft, hit.y - roof);
    var seen = look.ambient_up.rgb * vec3<f32>(1.04, 1.0, 0.94) * bright;
    seen = mix(look.ambient_down.rgb * 0.62, seen, smoothstep(-soft, soft, hit.y)) * (1.0 - above);
    var much = gloss * (0.93 + 0.57 * aslant);
    var tint = vec3<f32>(1.0);
    var light = 0.0;
    if (kind != 0u) {
        // The road, which is white under snow.
        let road = smoothstep(0.02, 0.35, -r.y);
        seen = mix(seen, (look.ambient_up.rgb * 0.42 + sun * 0.34) * (1.0 + 0.9 * min(look.drift.w, 1.0)), road);
        above *= 1.0 - road;
        if (lamps > 0.0) {
            // Where the way of the light meets the road, or the height of the bulbs: the baked light of that place says whether one hangs
            // there.
            let up = r.y > 0.0;
            let reach = select(at.y, 5.3 - at.y, up) / max(abs(r.y), 0.12);
            let pool = ground_light(at.xz + r.xz * clamp(reach, 0.0, 45.0)).y;
            let bulb = select(0.4 * pool * pool, 1.5 * smoothstep(0.86, 0.98, pool) * smoothstep(0.10, 0.22, r.y), up);
            seen += (LAMP_LIGHT * bulb + neon_light(at.xz + r.xz * 6.0) * 0.6 * (1.0 - abs(r.y))) * lamps;
        }
        // Whoever looks straight at paint sees its colour, and along it the street; that has much of the colour in it, or a yellow bonnet
        // would be grey under a blue sky. The wide light of the sun on it is white, so it stays weak.
        much = 0.05 + 0.54 * aslant * away * away;
        light = pow(to_sun, 9.0) * 0.07;
        if (kind == CHROME) {
            // The sky in it is a little darker than the sky, or the thin frame of a windscreen would outshine the car.
            much = 0.85;
            above *= 0.75;
            tint = vec3<f32>(1.15, 1.12, 1.06);
            light = pow(to_sun, 30.0) * 0.30;
        } else if (kind == GLASS) {
            // The sky is brighter all round the sun, and glass shows it.
            much = 0.27 + 0.50 * aslant;
            light = pow(to_sun, 14.0) * 0.20;
        } else {
            tint = mix(vec3<f32>(1.0), c / max(max(c.r, max(c.g, c.b)), 0.01), 0.75);
        }
        much *= bare;
        // The farther off, the more of the curve lies in one dot of the picture: the light on it gets wider and weaker, and does not jump.
        let blur = 0.01 * distance;
        let sharp = 1.0 / (0.0028 + blur * blur);
        light += pow(to_sun, sharp) * min(sharp / 70.0, 3.0) * 0.6;
    }
    return Seen(mix(c, seen * tint, much) + sun * light, vec3<f32>(r.x, max(r.y, 0.015), r.z), above * much * tint);
}

// The sun behind leaves and cloth: what comes through to the eye, as light on the thing itself, warmest for who looks towards it. Nothing
// under the skin is reckoned; it is one light more, from the other side. The sun is the one in the sky, not that of the baked shadows, and
// the roofs on the way to it are asked whether it gets there at all. `green` is how green the thing is.
fn is_crown(code: u32) -> bool {
    return code == CROWN || code == CHERRY;
}

fn lit_through(green: f32, at: vec3<f32>, eye: vec3<f32>, n: vec3<f32>, code: u32) -> vec3<f32> {
    let sun = look.disc.xyz;
    let towards = max(dot(eye, sun), 0.0);
    var behind = 1.0 - smoothstep(-0.65, 0.25, dot(n, sun));
    // The bright leaves are the thin ones; between them it stays dark, or a crown would be one flat patch.
    var colour = vec3<f32>(2.2, 1.85, 0.7) * (0.45 + 1.5 * green);
    if (is_crown(code)) {
        // Thin at its edge, where one looks through few leaves.
        let edge = 1.0 - max(dot(n, -eye), 0.0);
        behind *= 0.22 + 0.85 * edge * edge;
    } else if (code == CLOTH) {
        colour = vec3<f32>(0.77, 0.64, 0.48);
    } else {
        // Leaves of palms stand every way, and are greener than one would think. A hedge is thick.
        colour *= vec3<f32>(0.50, 0.58, 0.60);
        behind = (0.30 + 0.50 * behind) * (0.35 + 0.65 * smoothstep(1.5, 3.0, at.y));
    }
    var much = behind * (0.12 + 0.75 * towards * towards * towards) * look.disc.w;
    if (much < 0.02) { return vec3<f32>(0.0); }
    for (var i = 1u; i < 5u; i++) {
        let on = at + sun * (4.5 * f32(i * i));
        let roof = textureSampleLevel(roofs, baked_sampler, on_square(on.xz), 0.0).r * ROOF_TOP;
        much *= 1.0 - smoothstep(-1.5, 1.5, roof - on.y);
    }
    return colour * look.sun_colour.rgb * much;
}

// Grass in Middle and High: greener and drier stretches, tussocks, worn spots and flowers, from the place in the world, so that nothing
// comes back every eight metres. In High the grass close by stands up. `grain` is the texel.
// The season's grass: a tint over the colour, and where desat is above 0 part of it turned to grey first, so that green grass and
// red earth both come out the same straw. With desat 0 it is the tint, as it was before.
fn season_grass(c: vec3<f32>, tint: vec3<f32>, desat: f32) -> vec3<f32> {
    let lum = dot(c, vec3<f32>(0.3, 0.59, 0.11));
    return mix(c * tint, vec3<f32>(lum) * tint, desat);
}

fn meadow(grass: vec3<f32>, grain: f32, at: vec2<f32>, eye: vec3<f32>, distance: f32, tint: vec3<f32>, desat: f32) -> vec3<f32> {
    let mid = noise(at * 0.17 + 7.0) * 0.65 + noise(at * 0.61) * 0.35;
    let dry = smoothstep(0.35, 0.75, noise(at * 0.021) * 0.55 + mid * 0.45);
    var c = grass * mix(vec3<f32>(0.90, 0.99, 0.86), vec3<f32>(1.07, 1.01, 0.89), dry);
    // The season's tint goes on the grass alone: before the worn earth and the flowers, which keep their own colour.
    c = season_grass(c, tint, desat);
    c *= 1.0 + (mid - 0.5) * 0.30 + (noise(at * 2.1) - 0.5) * 0.28 * (1.0 - smoothstep(35.0, 110.0, distance));
    let worn = smoothstep(0.66, 0.84, noise(at * 0.23 + 31.0) * 0.62 + noise(at * 1.3) * 0.38) * (0.75 - 0.5 * smoothstep(30.0, 120.0, distance));
    c = mix(c, vec3<f32>(0.52, 0.47, 0.35) * (0.75 + 0.5 * grain), worn);
    let near = 1.0 - smoothstep(12.0, 24.0, distance);
    if (look.beam_dir.w > 1.5 && near > 0.0) {
        // The look goes down through 17 cm of grass in eight steps, until it meets a blade that is tall enough: light tips, dark ground.
        let way = eye.xz / max(-eye.y, 0.05) * 0.17;
        let tall = (0.45 + 0.95 * noise(at * 0.9)) * (1.0 - worn);
        var bright = 0.74;
        for (var k = 0u; k < 8u; k++) {
            let high = 1.0 - (f32(k) + 0.5) / 8.0;
            let blade = floor((at - way * high) * 20.0);
            let h = hash(blade);
            if ((h * h * 0.8 + 0.2) * tall > high) {
                bright = 0.59 + 0.50 * high + 0.30 * hash(blade + 77.0);
                break;
            }
        }
        c *= mix(1.0, bright, near);
    }
    // Flowers, more of them in some places. Farther away each is wider, or it would come and go.
    // The share of flowers that bloom: the season sets it (bloom 1 is every flower, as before), in the Look's free slot as one less.
    let bloom = 1.0 - look.bare.y;
    let cell = floor(at * 2.6);
    if (distance < 30.0 && hash(cell + 5.0) > 1.02 - 0.11 * noise(at * 0.09 + 3.0) && hash(cell + 21.0) < bloom && length(at * 2.6 - cell - 0.5) < 0.17 + 0.012 * distance) {
        c = select(vec3<f32>(0.93, 0.80, 0.28), vec3<f32>(0.95, 0.93, 0.85), hash(cell + 9.0) > 0.5);
    }
    // Spring: a few small white and yellow flowers in patches, about a quarter of the meadow's flowers. The pink is on the trees.
    let spring = look.bare.w;
    let blot = noise(at * 0.05 + 11.0);
    if (distance < 30.0 && spring > 0.0 && blot > 0.5 && hash(cell + 41.0) > 1.0 - 0.1 * spring && length(at * 2.6 - cell - 0.5) < 0.14 + 0.008 * distance) {
        c = select(vec3<f32>(0.93, 0.80, 0.28), vec3<f32>(0.95, 0.95, 0.90), hash(cell + 43.0) > 0.5);
    }
    return c;
}

// Where the country ends towards the west, the north and the south, which are the three parts of what follows. Behind it stand the trees
// of `rim` in oc-wilds, whose front wanders by the same waves; from the corner of the west one its way is counted.
const LAND_ENDS: vec3<f32> = vec3<f32>(-1875.0, -1675.0, 1675.0);
const RIM_CORNER: f32 = 130.0;
fn rim_bay(along: vec3<f32>) -> vec3<f32> {
    let side = vec3<f32>(0.0, 1.0, 2.0);
    return 10.0 * (1.0 + sin(along * 0.019 + side * 2.1)) + 6.5 * (1.0 + sin(along * 0.047 + side * 1.0))
        + 2.5 * (1.0 + sin(along * 0.13 + side * 0.0));
}

// Behind those trees the ground itself is a wood seen from above, dark and uneven, with clearings farther out: its colour, and how much
// of the ground it covers. Nobody gets there, so within the country one question is all it costs.
fn woodland(at: vec2<f32>, distance: f32) -> vec4<f32> {
    let past = vec3<f32>(LAND_ENDS.x - at.x, LAND_ENDS.y - at.y, at.y - LAND_ENDS.z);
    if (max(past.x, max(past.y, past.z)) <= 0.0) { return vec4<f32>(0.0); }
    let behind = past - rim_bay(vec3<f32>(at.y - LAND_ENDS.y + RIM_CORNER, vec2<f32>(at.x - LAND_ENDS.x)));
    let deep = max(behind.x, max(behind.y, behind.z));
    let crowns = noise(at * 0.16);
    let front = smoothstep(0.0, 8.0, deep + 12.0 * (crowns - 0.5));
    let open = smoothstep(0.52, 0.64, noise(at * 0.0047 + 17.0) * 0.6 + noise(at * 0.019 + 5.0) * 0.4) * smoothstep(80.0, 260.0, deep);
    // Far away the crowns are smaller than a pixel.
    let light = 0.72 + 0.56 * mix(crowns, 0.5, smoothstep(300.0, 900.0, distance));
    let green = mix(vec3<f32>(0.21, 0.31, 0.185), vec3<f32>(0.33, 0.415, 0.225), noise(at * 0.027 + 9.0));
    return vec4<f32>(green * light, front * (1.0 - open));
}

// Bare land in Middle and High: trodden dust, dry and green weeds in tufts, and between them the earth it was all of.
fn waste(earth: vec3<f32>, grain: f32, at: vec2<f32>, distance: f32) -> vec3<f32> {
    let near = 1.0 - smoothstep(35.0, 110.0, distance);
    let mid = noise(at * 0.19 + 3.0) * 0.62 + noise(at * 0.71) * 0.38;
    let dust = smoothstep(0.46, 0.80, noise(at * 0.083 + 40.0) * 0.7 + mid * 0.3);
    let c = mix(earth * (0.86 + 0.28 * mid), vec3<f32>(0.57, 0.54, 0.46) * (0.75 + 0.5 * grain), 0.7 * dust);
    let grown = smoothstep(0.38, 0.62, noise(at * 0.037 + 11.0) * 0.5 + (1.0 - mid) * 0.5) * (1.0 - 0.8 * dust);
    let tuft = noise(at * 2.3);
    let weeds = mix(vec3<f32>(0.49, 0.465, 0.345), vec3<f32>(0.40, 0.44, 0.31), noise(at * 0.051 + 23.0)) * (0.70 + 0.6 * grain);
    return mix(c, weeds * (1.0 + (tuft - 0.5) * 0.4 * near), grown * (0.55 + 0.45 * smoothstep(0.30, 0.55, tuft + 0.35 * (1.0 - near))));
}

// A lit room behind its glass, in Middle and High: one ray through a box. Nothing of it is built, and only a lit pane asks. `at` is the
// place on the pane, across and up, and `way` the look, both in rooms: 0 to 1 is the whole of one, and into it is z. `own` tells rooms apart.
fn chamber(at: vec2<f32>, way: vec3<f32>, own: vec2<f32>) -> f32 {
    let a = hash(own + vec2<f32>(17.0, 5.0));
    let b = hash(own.yx + vec2<f32>(3.0, 29.0));
    // Curtains to both sides, or a blind that is partly down.
    if (a < 0.38 && abs(at.x - 0.5) > 0.12 + 0.24 * b) { return 0.66 + 0.10 * sin(at.x * 75.0); }
    if (a > 0.38 && a < 0.55 && at.y > 0.45 + 0.4 * b) { return 0.74; }
    // Somebody stands there and looks out.
    let there = at + way.xy * 0.3 / max(way.z, 0.25) - vec2<f32>(0.25 + 0.5 * b, 0.41);
    if (a > 0.86 && ((abs(there.x) < 0.055 && there.y < -0.05) || dot(there, there) < 0.0011)) { return 0.16; }
    let side = select(way.xy, vec2<f32>(0.001), abs(way.xy) < vec2<f32>(0.001));
    let ends = (step(vec2<f32>(0.0), side) - at) / side;
    let back = 1.0 / max(way.z, 0.05);
    let t = min(min(ends.x, ends.y), back);
    let hit = at + side * t;
    let deep = way.z * t;
    var c = 0.70 * (0.75 + 0.25 * hit.y);
    if (t == ends.y) {
        let lamp = abs(hit.x - 0.5) < 0.09 && abs(deep - 0.45) < 0.32;
        c = select(0.40, select(0.98, 1.5, lamp), side.y > 0.0);
    } else if (t == back) {
        // Against the wall stands a cupboard, or a table.
        let thing = abs(hit.x - 0.2 - 0.6 * a) < 0.07 + 0.12 * b && hit.y < 0.32 + 0.36 * a * b;
        c = select(0.88, 0.44, thing) * (0.72 + 0.28 * hit.y);
    }
    return c * (1.05 - 0.30 * deep);
}

// How white snow makes this place. It lies on the city, its trees and what stands there, and on cars; not on people, animals and
// moving parts, which carry a colour of their own, nor on lamps and glass. Grass and roofs go first and the asphalt last; at the
// beginning and the end it is patchy, and well below a roof there is none. `grain` is the texel. Low has no noise here. A crown gets
// it from the top down and stays dark below; its tufts lean `n` to and fro, which leaves leaves between the white.
fn snow_on(at: vec3<f32>, n: vec3<f32>, code: u32, layer: u32, tag: u32, grain: f32, distance: f32) -> f32 {
    let car = code == CAR || code == COAT;
    let still = (tag & (TAG_TINT | TAG_ROOM)) == 0u && tag != TAG_FUR && (code == 0u || code == TRUNK || code == DECAL || code >= METAL);
    if (is_crown(code)) {
        let least = mix(1.4, -0.10, min(look.drift.w * 1.15, 1.0));
        return smoothstep(least, least + 0.42, n.y + 0.7 * (grain - 0.5)) * 0.92;
    }
    // An aircraft has none up there.
    if (n.y < 0.35 || !(still || (car && at.y < 6.0))) { return 0.0; }
    let roof = textureSampleLevel(roofs, baked_sampler, on_square(at.xz), 0.0).r * ROOF_TOP;
    let open = 1.0 - smoothstep(1.2, 2.2, roof - at.y);
    if (car) {
        // One with its lamps on drives, and has lost most of it.
        let left = look.drift.w * select(1.0, 0.55, (tag & TAG_LAMPS) != 0u);
        return smoothstep(grain * 0.5, grain * 0.5 + 0.4, left) * smoothstep(0.75, 0.95, n.y) * open;
    }
    let own = select(select(1.15, 1.04, layer == 2u || layer == 3u), 0.72, layer == 1u || code == DECAL);
    let lies = look.drift.w * own;
    var patches = 0.25 + 0.5 * grain;
    // Where enough of it lies there are none, whatever the noise says.
    if (quality() > 0.5 && lies < 1.0) {
        patches = mix(noise(at.xz * 0.27 + 5.0) * 0.6 + noise(at.xz * 1.4) * 0.4, 0.5, smoothstep(40.0, 130.0, distance));
    }
    return smoothstep(patches * 0.6, patches * 0.6 + 0.4, lies) * smoothstep(0.35, 0.75, n.y) * open;
}

// How far something is, in the 8 bits of alpha that are free while the plate blurs what is not sharp (`metres` in lines.wesl): steps of
// a twenty-fifth, from a quarter of a metre.
fn far_id(distance: f32) -> f32 {
    return (1.0 + floor(clamp(log2(max(distance, 0.25) * 4.0) * 18.0, 0.0, 253.0))) / 255.0;
}

// What the line drawer (assets/sky/lines.wesl) wants to know of a pixel: which way its face looks and how far it is, in 8 bits.
fn edge_id(n: vec3<f32>, distance: f32, thing: bool, leaf: bool) -> f32 {
    var kind = 1u;
    if (thing) {
        kind = 7u;
    } else if (leaf) {
        kind = 6u;
    } else if (n.y > 0.7) {
        kind = 0u;
    } else if (abs(n.x) > 0.7) {
        kind = select(3u, 2u, n.x > 0.0);
    } else if (abs(n.z) > 0.7) {
        kind = select(5u, 4u, n.z > 0.0);
    }
    return f32(kind * 32u + u32(clamp(log2(max(distance, 1.0)) * 3.7, 1.0, 30.0))) / 255.0;
}

// Panes on the skin of a car: opaque, and bluer than red by what the skins have for clear and for dark glass. Lamps and stripes have
// another alpha, and the blue of the police and of beacons lies between and over these.
fn is_glass(t: vec4<f32>) -> bool {
    let blue = t.b - t.r;
    return t.a > 0.82 && ((blue > 0.066 && blue < 0.145) || (blue > 0.24 && blue < 0.32));
}

// How clear a car's pane is here, 0 to 1, because somebody sits behind it on the ray from the eye. src/glass.rs writes who does.
fn looked_into(at: vec3<f32>, eye: vec3<f32>) -> f32 {
    var most = 0.0;
    for (var i = BULBS; i < BULBS + SEATED; i++) {
        let who = bulbs[i];
        if (who.w <= 0.0) { break; }
        let to = who.xyz - at;
        if (dot(to, to) > 9.0) { continue; }
        // The point that the ray comes nearest to, from the middle of the head down to the hips. No more than they fill is clear: beside
        // them one would see right through the car.
        let along = dot(to.xz, eye.xz) / max(dot(eye.xz, eye.xz), 0.01);
        let low = clamp(along * eye.y - to.y, -0.6, 0.0);
        let back = to + vec3<f32>(0.0, low, 0.0);
        if (dot(back, eye) < 0.0) { continue; }
        let wide = mix(0.13, 0.21, smoothstep(0.10, 0.24, -low));
        most = max(most, who.w * (1.0 - smoothstep(wide, wide + 0.08, length(cross(back, eye)))));
    }
    return most;
}

// The texel of a skin as one number, red lowest. The three lowest bits of its alpha say how much of a second colour the texel has: here
// from 0 for none to 7 for half of it with every code, in the picture 255 to 248 for a plain one. `Skin` in tools/lib/skin.mjs writes them.
fn skin_key(x: i32, y: i32, layer: u32) -> u32 {
    let key = pack4x8unorm(textureLoad(skins, vec2<i32>(x, y), layer, 0));
    return select(key, key ^ 0x07000000u, key >= 0xf8000000u);
}

// Which of four texels that may win look like the one with this `key`, and how much it counts for them at a place with that `weight`: less
// with more of a second colour in it.
fn alike(looks: vec4<u32>, key: u32, weight: f32) -> vec4<f32> {
    let counts = weight * (7.0 - f32((key >> 24u) & 7u));
    return select(vec4<f32>(0.0), vec4<f32>(counts), looks == vec4<u32>(key & 0xf8ffffffu));
}

// Close by a texel of a car's skin is bigger than a dot, and where the body slopes it is drawn out long: the edges of panes and lamps would
// be stairs. Of the nine texels round a place that one wins which has most of them on its side, the nearest counting most, and those
// that are wholly of their colour more than those an edge goes through. So a slanting edge is a line, and there is no colour the skin
// has not got, for its alpha is a code and glass is known by its colour.
// Only the texel itself and the three at the nearest corner can win: the other five hardly ever would, and where the four are the same
// nobody asks them. They are read one after the other, and there is no array here, on purpose: what this keeps at the same time makes
// every dot of the picture dearer, also those that never come here.
fn voted(uv: vec2<f32>, layer: u32) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(skins));
    let at = fract(uv) * vec2<f32>(size);
    let f = fract(at) - 0.5;
    let own = min(vec2<i32>(at), size - 1);
    let side = select(vec2<i32>(-1), vec2<i32>(1), f >= vec2<f32>(0.0));
    let near = clamp(own + side, vec2<i32>(0), size - 1);
    let four = vec4<u32>(skin_key(own.x, own.y, layer), skin_key(near.x, own.y, layer), skin_key(own.x, near.y, layer),
        skin_key(near.x, near.y, layer));
    let looks = four & vec4<u32>(0xf8ffffffu);
    var best = looks.x;
    if (any(looks != looks.xxxx)) {
        // What the row and the column of the texel itself count, those towards the corner, and those away from it.
        let off = abs(f);
        let here = 0.75 - off * off;
        let there = 0.5 * (0.5 + off) * (0.5 + off);
        let away = 0.5 * (0.5 - off) * (0.5 - off);
        var votes = alike(looks, four.x, here.x * here.y) + alike(looks, four.y, there.x * here.y);
        votes += alike(looks, four.z, here.x * there.y) + alike(looks, four.w, there.x * there.y);
        let far = clamp(own - side, vec2<i32>(0), size - 1);
        votes += alike(looks, skin_key(near.x, far.y, layer), there.x * away.y);
        votes += alike(looks, skin_key(own.x, far.y, layer), here.x * away.y);
        votes += alike(looks, skin_key(far.x, far.y, layer), away.x * away.y);
        votes += alike(looks, skin_key(far.x, own.y, layer), away.x * here.y);
        votes += alike(looks, skin_key(far.x, near.y, layer), away.x * there.y);
        if (votes.y > votes.x) { best = looks.y; votes.x = votes.y; }
        if (votes.z > votes.x) { best = looks.z; votes.x = votes.z; }
        if (votes.w > votes.x) { best = looks.w; }
    }
    return unpack4x8unorm(best);
}

// An eye of a person: white, iris, pupil, lashes and lid, and from afar the dark spot that is all there is room for. The same as
// `eyes::eye` in crates/oc-figures, which says what the coordinates are: whoever changes one changes the other. `cover` is how much of
// them a dot covers. Alpha is 0 beside the eye.
fn eye_at(uv: vec2<f32>, cover: vec2<f32>, lid: vec3<f32>) -> vec4<f32> {
    let band = floor((uv + 2.0) * 0.25);
    let p = uv - 4.0 * band;
    let wide = 2.0 / max(min(cover.x, cover.y * 0.8333), 0.001);
    let whole = smoothstep(2.6, 4.4, wide);
    let few = 1.0 - smoothstep(4.4, 8.8, wide);
    let bow = 1.0 - p.x * p.x;
    let low = -0.60 * bow;
    let high = mix(0.68 * bow, low, 0.5 * min(band.y, 2.0));
    let shown = p.y > low - 0.5 * cover.y && p.y < max(high + 0.24, 0.98 * sqrt(max(bow, 0.0)));
    if (!select(shown, abs(p.x) < 0.77, whole < 0.5)) { return vec4<f32>(0.0); }
    var iris = vec3<f32>(116.0, 136.0, 150.0);
    if (band.x < 0.5) { iris = vec3<f32>(90.0, 54.0, 32.0); }
    else if (band.x < 1.5) { iris = vec3<f32>(122.0, 78.0, 40.0); }
    else if (band.x < 2.5) { iris = vec3<f32>(138.0, 108.0, 52.0); }
    else if (band.x < 3.5) { iris = vec3<f32>(85.0, 128.0, 78.0); }
    else if (band.x < 4.5) { iris = vec3<f32>(72.0, 120.0, 168.0); }
    let soft = 1.0 / max(cover, vec2<f32>(0.001));
    let from_middle = length(vec2<f32>(p.x, (p.y - 0.04) * 0.8333));
    let dark = vec3<f32>(0.090, 0.094, 0.110);
    var c = vec3<f32>(0.92, 0.91, 0.88) * mix(0.72, 1.0, clamp((high - p.y) * 2.0, 0.0, 1.0));
    c = mix(c, iris / 255.0, clamp((0.45 - from_middle) * soft.x + 0.5, 0.0, 1.0));
    c = mix(c, dark, clamp((0.21 + 0.17 * few - from_middle) * soft.x + 0.5, 0.0, 1.0));
    c = mix(c, lid, clamp((low - p.y) * soft.y + 0.5, 0.0, 1.0));
    c = mix(c, vec3<f32>(0.12, 0.09, 0.09), clamp((p.y - high + 0.06 + 0.12 * few) * soft.y + 0.5, 0.0, 1.0));
    c = mix(c, lid, clamp((p.y - high - 0.22) * soft.y + 0.5, 0.0, 1.0));
    return vec4<f32>(mix(dark, c, whole), 1.0);
}

@fragment
fn fragment(raw: Varying) -> @location(0) vec4<f32> {
    // The workshop sets bit 7 on matt paint and bits 7 and 6 on metallic paint.
    // Keep the original car code for lamps, glass, snow and the rest of the skin.
    var in = raw;
    if (raw.code >= 128u) { in.code = raw.code & 63u; }
    let threshold = bayer(in.clip.xy);
    let to_eye = view.world_position.xyz - in.world;
    let distance = length(to_eye);
    let eye = -to_eye / max(distance, 0.001);
    let night = look.sun_colour.w;
    let seconds = look.ambient_up.w;
    // Bodywork flags a broken pane per face, even when two windows share skin texels.
    let smashed = (in.code == CAR || in.code == COAT) && in.uv.y > 1.5;
    let skin_uv = in.uv - vec2<f32>(0.0, select(0.0, 2.0, smashed));
    var texel = textureSample(skins, skins_sampler, skin_uv, in.layer);
    // Winter: a crown is its leaves, which dither out as the winter comes, and its bare wood (twig cards and limbs), which dithers in.
    // `threshold` is the same for both, so a pixel is one or the other and the fade is a pattern, not a blur.
    let winter = look.bare.x;
    let twigs = in.code == TWIG || in.code == TWIG_FAR;
    if (is_crown(in.code) && threshold < winter) { discard; }
    if ((twigs || in.code == WINTER) && threshold >= winter) { discard; }
    if (twigs) {
        texel = textureSample(skins, skins_sampler, skin_uv, TWIGS);
        if (texel.a < 0.5) { discard; }
    }
    let uv_right = dpdx(in.uv);
    let uv_down = dpdy(in.uv);
    if (in.code == CAR || in.code == COAT || in.code == PANE || in.code == INSIDE) {
        // How many texels go into a dot, along the body where it slopes away and across. Farther off they do not show.
        let most = 128.0 * max(length(uv_right), length(uv_down));
        let least = 128.0 * 128.0 * abs(uv_right.x * uv_down.y - uv_right.y * uv_down.x) / max(most, 0.0001);
        if (least < 1.0 && most < 3.0) { texel = voted(skin_uv, in.layer); }
    } else if (in.code == EYE) {
        texel = eye_at(in.uv, abs(uv_right) + abs(uv_down), in.colour);
        if (texel.a < 0.5) { discard; }
    }
    // From the air the same few metres of grass over and over would look like a quilt.
    let across = uv_right * 0.13;
    let down = uv_down * 0.13;
    if (in.layer == GRASS) {
        let share = smoothstep(30.0, 170.0, distance) * select(1.0, 0.4, quality() > 0.5);
        texel = mix(texel, textureSampleGrad(skins, skins_sampler, in.uv * 0.13, in.layer, across, down), share);
    }

    if (in.code == SKY) { return finish(sky(eye), threshold); }
    if (in.code == BLOB) {
        // A contact shadow: dark pixels, thinning outwards. Where the thing has a real shadow there is none of these.
        let d = length(in.uv * 2.0 - 1.0);
        var dots = (1.0 - smoothstep(0.35, 1.0, d)) * 0.62;
        if (quality() > 0.5) { dots *= 1.0 - has_shade(in.world); }
        if (threshold > dots) { discard; }
        return finish(vec3<f32>(0.07, 0.075, 0.10) * (1.0 - 0.5 * night), threshold);
    }
    if (in.code == CONE) {
        let across = in.uv.x / cone_width(in.uv.y);
        let air = 0.17 + 0.16 * look.wet.z + 0.20 * (1.0 - smoothstep(110.0, 420.0, look.fog.w));
        let down = pow(clamp(1.0 - in.uv.y, 0.0, 1.0), 1.5);
        let shaft = max(1.0 - across * across, 0.0) * down * air * 1.5 * lamps_at(in.world.xz) * night;
        if (BLENDED) {
            // Who stands in it sees none of it, and far away the glow round the bulb is enough.
            let seen = smoothstep(1.5, 9.0, distance) * (1.0 - smoothstep(90.0, 190.0, distance)) * (1.0 - fog_at(distance));
            return vec4<f32>(finish(LAMP_LIGHT * 0.85, threshold).rgb, poured(shaft) * seen);
        }
        // Close by it would be a wall of dots before everything.
        let near = smoothstep(6.0, 20.0, distance);
        let bright = shaft * near;
        let cover = melted(bright * (1.0 - smoothstep(55.0, 110.0, distance)));
        if (threshold > cover) { discard; }
        let behind = haze(eye) + LAMP_LIGHT * (0.04 + 0.10 * in.uv.y);
        return finish(mix(mix(behind, LAMP_LIGHT * 0.85, cover), haze(eye), fog_at(distance)), threshold);
    }
    if (in.code == HALO) {
        // It is still seen a little beyond the fog's end, and `BEYOND` in src/join/lamplight.rs says how far.
        let ends = (1.0 - 0.8 * fog_at(distance)) * (1.0 - smoothstep(look.fog.w, look.fog.w + 70.0, distance));
        let bright = pow(max(1.0 - length(in.uv), 0.0), 1.5) * lamps_at(in.world.xz) * (0.25 + 0.65 * night) * ends;
        if (BLENDED) { return vec4<f32>(finish(vec3<f32>(1.0, 0.82, 0.50), threshold).rgb, poured(bright * sqrt(bright))); }
        let cover = melted(bright);
        if (threshold > cover) { discard; }
        return finish(mix(haze(eye) + LAMP_LIGHT * 0.06, vec3<f32>(1.0, 0.82, 0.50), cover), threshold);
    }
    if (in.code == SEARCH) {
        // Down to the ground, unlike a street lamp's, but fainter there, where the player is. Its last metres melt into the spot.
        let across = in.uv.x / search_width(in.uv.y);
        let along = mix(1.0, 0.6, in.uv.y) * (1.0 - smoothstep(0.94, 1.0, in.uv.y));
        let shaft = max(1.0 - across * across, 0.0) * along * (0.26 + 0.10 * look.wet.z) * night;
        let clear = 1.0 - max(fog_at(distance), smoothstep(220.0, 400.0, distance));
        let white = vec3<f32>(1.0, 0.95, 0.82) * 0.85;
        if (BLENDED) { return vec4<f32>(finish(white, threshold).rgb, poured(shaft) * smoothstep(2.0, 12.0, distance) * clear); }
        let cover = melted(shaft * 0.6 * smoothstep(6.0, 24.0, distance) * clear);
        if (threshold > cover) { discard; }
        return finish(mix(haze(eye) + white * 0.06, white, cover), threshold);
    }
    if (in.code == DECAL && threshold > texel.a) { discard; }
    if ((in.tag & TAG_DETAIL) != 0u && threshold < smoothstep(look.grid.w * 0.8, look.grid.w, distance)) { discard; }
    let car = in.code == CAR || in.code == COAT || in.code == LINING;
    if (car && (in.tag & TAG_SEE_THROUGH) != 0u && in.own.y > OWN_FROM && in.own.y < OWN_FAR.x) {
        if (in.own.x > select(OWN_FAR.y, OWN_NEAR.y, in.own.y < OWN_NEAR.x)) { discard; }
    }
    if (car && (in.tag & TAG_SEE_THROUGH) != 0u && in.uv.x > OWN_WHEEL) { discard; }
    // The player looks out of this car: its glass is open, from both sides.
    if ((in.code == INSIDE || ((in.tag & TAG_SEE_THROUGH) != 0u && (in.code == CAR || in.code == COAT))) && is_glass(texel)) { discard; }
    if (smashed && is_glass(texel)) {
        // Keep jagged remnants at the frame. Empty space between them shows the cabin.
        let cell = skin_uv * vec2<f32>(textureDimensions(skins));
        let tooth = abs(fract((cell.x + cell.y) * 0.23) - 0.5);
        let edge = vec2<f32>(0.7 + 4.0 * tooth) / vec2<f32>(textureDimensions(skins));
        let upper = textureSampleLevel(skins, skins_sampler, skin_uv + edge, in.layer, 0.0);
        let lower = textureSampleLevel(skins, skins_sampler, skin_uv - edge, in.layer, 0.0);
        if (is_glass(upper) && is_glass(lower)) { discard; }
        texel = vec4<f32>(0.57, 0.70, 0.76, 1.0);
    }
    if ((in.tag & TAG_SEE_THROUGH) != 0u && in.code != CAR && in.code != COAT && threshold > distance * 1.1 - 0.35) { discard; }
    // Whoever sits behind a pane shows through it, less through a darker one.
    if ((in.code == CAR || in.code == COAT) && distance < 54.0 && is_glass(texel)) {
        let left = 1.0 - looked_into(in.world, eye) * (0.72 - 0.10 * f32((in.tag >> SHADE_SHIFT) & 3u));
        if (threshold > left) { discard; }
    }

    let lamps = lamps_at(in.world.xz);
    let rich = quality();
    var n = normalize(in.normal);
    var room = room_of(in.world);
    // The bare walls lie on the room's edge and the windows a hand's breadth behind it; what looks into the room belongs to it.
    if (room > 8u) { room = room_of(in.world + n * 0.26); }
    let indoors = room < 9u;
    var base = select(in.colour * texel.rgb * 2.0, texel.rgb * 2.0, twigs);
    var glow = 0.0;
    var shine = select(0.0, 3.0, in.code == METAL);

    if (is_crown(in.code) && rich > 0.5) {
        // Tufts of two sizes stand out of the leaves. Where a crown turns away from the eye only some of them are there, which frays its
        // outline; far away both end, or it would glitter.
        let fade = 1.0 - smoothstep(70.0, 160.0, distance);
        let tuft = 0.5 + (noise(in.uv * 19.0) * 0.6 + noise(in.uv * 47.0 + 3.0) * 0.4 - 0.5) * fade;
        if (tuft > 1.24 - fade + 0.85 * max(dot(n, -eye), 0.0)) { discard; }
        base *= 1.55 - 1.1 * tuft;
        n = normalize(n + vec3<f32>(0.0, (0.5 - tuft) * 1.6, 0.0));
    }
    // How much of what lies behind it a sheer thing hides. Who sits right behind glass looks through it, and not at a grid; so it is with
    // the blades below. The flatter one looks at glass, the more of the sky is in it and the less of what is inside.
    var hides = 1.0;
    if (in.code == PANE) {
        hides = 0.5 * smoothstep(1.0, 3.5, distance);
        if (BLENDED) { hides *= 1.0 + 0.7 * pow(max(1.0 - abs(dot(n, eye)), 0.0), 3.0); }
        // Tinted panes are the aircraft's. Room panes keep their own glass.
        if ((in.tag & TAG_TINT) != 0u && distance < 54.0) {
            hides *= 1.0 - 0.65 * looked_into(in.world, eye);
        }
        if (left_out(hides, threshold)) { discard; }
    }
    if (in.code == DISC) {
        // Turning blades: mostly air, a little more of it to the outside, and two faint arms that go round. Texture coordinates run
        // from -1 to 1 across, the colour says where on the skin the tip of a blade is, the tag how fast it turns.
        let r = length(in.uv);
        let arms = in.uv.x * in.uv.y / max(r * r, 0.01);
        let there = f32(in.tag & 255u) / 255.0 * smoothstep(1.0, 8.0, distance);
        hides = select(there * (0.30 - 0.13 * r + 0.16 * arms), 0.0, r > 1.0);
        if (left_out(hides, threshold)) { discard; }
        let tip = textureSampleLevel(skins, skins_sampler, in.colour.rg, in.layer, 0.0).rgb;
        base = mix(vec3<f32>(0.24, 0.25, 0.27), tip, 0.6 * step(0.955, r));
    } else if (in.code == CAR || in.code == PANE || in.code == COAT) {
        base = texel.rgb;
        // Matt paint is of the matt kind; the metallic one is paint with more of the sky in it.
        let polish = select(1.16, select(2.0, 1.39, raw.code >= 192u), raw.code >= 128u);
        let a = u32(texel.a * 255.0 + 0.5);
        if (a > 100u && a < 160u) {
            base = texel.rgb * vec3<f32>(f32((in.tag >> 16u) & 255u), f32((in.tag >> 8u) & 255u), f32(in.tag & 255u)) / 255.0;
            if (in.code == COAT) { base = texel.rgb * in.colour; }
            shine = polish;
        } else if (a > 190u && a < 210u) {
            // Stripes from the works: a second colour goes over them as over the paint (232 of 255 in the skins).
            if (in.code == COAT) {
                base = in.colour * 0.91;
                shine = polish;
            }
        } else if (a > 50u && a < 80u) {
            shine = 1.0;
            glow = select(0.0, 1.0, (in.tag & TAG_LAMPS) != 0u);
        } else if (a > 20u && a < 45u) {
            shine = 1.0;
            glow = select(0.0, 0.62, (in.tag & TAG_LAMPS) != 0u);
            if ((in.tag & TAG_BRAKE) != 0u) { glow = 1.0; base = vec3<f32>(1.0, 0.16, 0.1); }
        } else if (rich > 0.5 && a > 210u && a < 248u) {
            // Low does not ask: it goes by the colour alone, also where that is the paint of a patrol car.
            shine = f32((a - 208u) >> 3u);
        } else if (texel.b > texel.r + 0.05) {
            shine = 5.35;
            base *= 1.0 - 0.36 * f32((in.tag >> SHADE_SHIFT) & 3u);
        }
    } else if (in.code == INSIDE) {
        base = in.colour;
    } else if (in.code == EYE) {
        base = texel.rgb;
    } else if ((in.tag & TAG_TINT) != 0u && in.code != LINING) {
        base *= vec3<f32>(f32((in.tag >> 16u) & 255u), f32((in.tag >> 8u) & 255u), f32(in.tag & 255u)) / 255.0;
    }

    if (in.code == CURTAIN) {
        // A glass front: 2 x 2 rooms in each texture tile, each with its own lamp switch. In homes one room after another goes dark
        // when `look.lamps.y` falls; offices light whole floors while the shops are open, and then only a cleaner's lamp.
        let room = floor(in.uv * 2.0);
        let house = floor(in.world.xz * 0.02);
        let r = hash(room + house);
        let office = step(0.55, hash(house + 31.0));
        let floor_on = hash(vec2<f32>(room.y + 5.0, house.x + house.y * 7.0)) < 0.75 * look.shops.x;
        let share = mix(look.lamps.y, select(0.05, 0.72, floor_on), office);
        shine = 0.4 * texel.a;
        let on = clamp((look.lamps.x - 0.75 * hash(room.yx + 3.7)) / 0.25, 0.0, 1.0);
        if (on > 0.0 && texel.a > 0.5 && r < share) {
            glow = on * mix(0.55, 1.0, night);
            let cool = max(step(0.27, r), office);
            base = mix(vec3<f32>(0.98, 0.84, 0.52), vec3<f32>(0.72, 0.86, 0.92), cool) * (0.62 + min(r, 0.48) * 0.8);
            // Somebody watches a film.
            if (office < 0.5 && r < 0.05 && night > 0.5) {
                base = vec3<f32>(0.40, 0.55, 0.98) * (0.45 + 0.55 * noise(vec2<f32>(seconds * 2.6, r * 900.0)));
            } else if (rich > 0.5) {
                // Lamps are not all of two colours.
                let other = mix(vec3<f32>(1.0, 0.92, 0.76), vec3<f32>(0.98, 0.95, 0.86), cool);
                base = mix(base, other * (0.74 + min(r, 0.48) * 0.7), hash(room + 41.0));
            }
            if (rich > 0.5) {
                // Four metres wide and high, and a little deeper. Far away only its light is left.
                let place = fract(in.uv * 2.0);
                let way = vec3<f32>(dot(eye.xz, vec2<f32>(n.z, -n.x)) / 4.0, eye.y / 4.0, -dot(eye, n) / 4.5);
                base *= mix(chamber(vec2<f32>(place.x, 1.0 - place.y), way, room), 0.75, smoothstep(90.0, 200.0, distance));
            }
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
        var bright = 0.72 + 0.28 * hash(floor(in.world.xz * 0.6));
        if (rich > 0.5 && on > 0.0 && abs(n.y) < 0.3) {
            // Six metres wide and a storey high, counted from the pavement.
            let along = vec2<f32>(n.z, -n.x);
            let place = vec2<f32>(dot(in.world.xz, along) / 6.0, (in.world.y - 0.16) / 3.2);
            let way = vec3<f32>(dot(eye.xz, along) / 6.0, eye.y / 3.2, -dot(eye, n) / 5.0);
            let own = floor(place) + floor(in.world.xz * abs(n.xz) * 0.25 + 0.3137);
            bright = mix(chamber(fract(place), way, own), 0.75, smoothstep(90.0, 200.0, distance)) * 1.05;
        }
        base = mix(base, warm * bright, on);
        glow = on;
    } else if (in.code == GLOW) {
        glow = 1.0;
    } else if (in.code == STRING_BULB) {
        // Lit while the block's lamps burn. Where a hacker has put them out the bulb is dull, the colour the dull bulbs have by day.
        let live = blocks_dark(in.world.xz);
        glow = live;
        base *= mix(0.55, 1.0, live);
    } else if (in.code == DARK_GLASS) {
        shine = 0.45;
    } else if (in.code == LAMP) {
        let street = street_lamps_at(in.world.xz);
        base = mix(vec3<f32>(0.85, 0.84, 0.78), vec3<f32>(1.0, 0.86, 0.55), street);
        // A hacked block's bulbs go out for good: the glow floor goes with them. By day and with nothing hacked the floor is unchanged.
        glow = max(street, 0.35 * blocks_dark(in.world.xz));

    } else if (in.code >= SIGNAL && in.code < CONE) {
        // Signal lamps: 16 + phase * 6 + axis * 3 + lamp, on one forty-second cycle.
        let s = in.code - SIGNAL;
        let lamp = s % 3u;
        let axis = f32((s / 3u) % 2u);
        let t = (seconds + f32(s / 6u) * 5.0 + axis * 20.0) % 40.0;
        let now = select(select(0u, 1u, t < 19.0), 2u, t < 16.0);
        glow = select(0.0, 1.0, lamp == now);
        base *= select(0.22, 1.0, lamp == now);
    }

    var snowed = 0.0;
    if (look.drift.w > 0.0 && !indoors) { snowed = snow_on(in.world, n, in.code, in.layer, in.tag, texel.g, distance); }

    var woods = vec4<f32>(0.0);
    if (in.layer == GRASS && snowed < 0.97) { woods = woodland(in.world.xz, distance); }

    // ---- wear: walls are dark at the foot and streaked by the rain, wide pavements and streets are uneven
    if (in.layer >= 5u && in.layer <= 7u && abs(n.y) < 0.3) {
        let along = dot(in.world.xz, abs(n.zx));
        var uneven = 0.5;
        if (rich > 0.5) {
            uneven = noise(vec2<f32>(along * 0.9, 3.0));
            base *= 0.90 + 0.17 * noise(vec2<f32>(along * 1.1, in.world.y * 0.10 + 7.0));
        }
        base *= mix(0.72, 1.0, smoothstep(0.0, 1.8, in.world.y + 0.5 * uneven));
    } else if (woods.a >= 1.0) {
        // Nothing of the meadow is seen under it.
        base = woods.rgb;
    } else if (rich > 0.5 && snowed < 0.97 && n.y > 0.7) {
        if (in.layer >= 1u && in.layer <= 2u) {
            base *= 0.83 + 0.22 * noise(in.world.xz * 0.085) + 0.11 * noise(in.world.xz * 0.77 + 4.0);
            if (in.layer == 2u) {
                // Narrow bands of darker stone every eight metres.
                let band = abs(fract(in.world.xz / 8.0) - 0.5);
                base *= 1.0 - 0.07 * step(0.4845, max(band.x, band.y)) * (1.0 - smoothstep(40.0, 90.0, distance));
            }
        } else if (in.layer == GRASS) {
            base = meadow(base, texel.g, in.world.xz, eye, distance, mix(vec3<f32>(1.0), look.grass.rgb, look.grass.w * (1.0 - snowed)), look.bare.z * (1.0 - snowed));
        } else if (in.layer == EARTH && all(abs(in.colour - WASTE) < vec3<f32>(0.004))) {
            base = waste(base, texel.g, in.world.xz, distance);
        }
    }
    base = mix(base, woods.rgb, woods.a);

    // ---- the season: crowns turn and the grass dries, out of doors only. Palms are not crowns, and with no season this is a no-op.
    if (!indoors && woods.a < 1.0) {
        if (is_crown(in.code) && in.layer == LEAF && look.leaves.w > 0.0) {
            let mottle = 0.88 + 0.24 * noise(in.world.xz * 0.4 + in.world.y * 0.6);
            base *= mix(vec3<f32>(1.0), look.leaves.rgb * mottle, look.leaves.w * (1.0 - snowed));
        }
        // Spring: a cherry blossoms in clusters of single texels and pairs of them, white and pale pink, about a fifth of its crown. The
        // other trees keep their fresh green. Cells are 14 cm, so a flower is a texel or two at the distance a crown is looked at.
        if (in.code == CHERRY && in.layer == LEAF && look.bare.w > 0.0) {
            let cluster = noise(in.world.xz * 0.7 + in.world.y * 0.5 + 4.0);
            let cell = floor(in.world.xz * 7.0) + vec2<f32>(floor(in.world.y * 7.0) * 1.7, 9.0);
            if (cluster > 0.58 && hash(cell) < 0.45 * look.bare.w) {
                let pink = hash(cell + 5.0) > 0.5;
                base = select(vec3<f32>(0.98, 0.72, 0.80), vec3<f32>(0.98, 0.97, 0.99), pink);
            }
        }
        // Where the meadow is drawn, its tint is already in: the rich ground above. The rest of the grass (Low) gets it here.
        let meadowed = rich > 0.5 && snowed < 0.97 && n.y > 0.7;
        if (in.layer == GRASS && look.grass.w > 0.0 && !meadowed) {
            base = season_grass(base, mix(vec3<f32>(1.0), look.grass.rgb, look.grass.w * (1.0 - snowed)), look.bare.z * (1.0 - snowed));
        }
    }

    // ---- what is wet mirrors `reflects` of what stands over it
    let flat_ground = in.world.y < 2.4 && n.y > 0.7;
    var tilt = vec2<f32>(0.0);
    var reflects = 0.0;
    var soft = 0.0;
    if (look.wet.x > 0.0 && !indoors && n.y > 0.7 && (in.tag & TAG_TINT) == 0u && in.code != CAR && in.code != COAT) {
        let street = (in.layer >= 1u && in.layer <= 3u) || in.code == DECAL;
        base *= 1.0 - look.wet.x * select(0.14, 0.40, street);
        if (street && flat_ground && snowed < 0.97) {
            let hollow = noise(in.world.xz * 0.21) * 0.68 + noise(in.world.xz * 0.83) * 0.32;
            let edge = mix(1.02, 0.50, look.wet.y) + select(0.0, 0.08, in.layer != 1u);
            soft = smoothstep(16.0, 75.0, distance);
            let puddle = mix(smoothstep(edge, edge + 0.05, hollow), look.wet.y * 0.4, soft);
            let rough = vec2<f32>(noise(in.world.xz * 3.3), noise(in.world.zx * 3.7 + 9.0)) - 0.5;
            tilt = rough * mix(0.16, 0.015, puddle) / (1.0 + distance * 0.06);
            if (look.wet.z > 0.0 && distance < 26.0) { tilt += ripples(in.world.xz * 1.7, seconds) * look.wet.z * mix(0.05, 0.22, puddle); }
            let steep = pow(1.0 - clamp(-eye.y, 0.0, 1.0), 3.0);
            reflects = look.wet.x * mix(0.10 + 0.52 * steep, 0.24 + 0.70 * steep, puddle) * (1.0 - smoothstep(120.0, 240.0, distance));
            // What is only damp is rough: it has the mean of the sky, and a puddle its picture.
            if (rich > 0.5) { soft = max(soft, 0.45 * (1.0 - puddle)); }
        }
    }

    if (snowed > 0.0) {
        // Under clouds it is as bright as they are, or it would look grey. On the street it is dirty.
        let dirty = select(1.0, 0.84, in.layer == 1u || in.code == DECAL);
        let white = vec3<f32>(0.92, 0.95, 1.0) * dirty * (1.0 + 0.30 * look.cloud_top.w * (1.0 - night));
        base = mix(base, white, snowed);
        reflects *= 1.0 - snowed;
    }

    // ---- light
    let ground = ground_light(in.world.xz);
    var shadow = 1.0;
    if (in.world.y < 2.4 && (n.y > 0.7 || (in.tag & TAG_TINT) != 0u)) { shadow = 1.0 - look.cloud_low.w * smoothstep(0.30, 0.46, ground.x); }
    var under = 1.0;
    let still = (in.tag & TAG_TINT) == 0u && in.code != CAR && in.code != COAT && in.code != PANE && in.code != INSIDE && in.code != LINING;
    if (rich > 0.5 && still) {
        let shade = moving_shade(in.world);
        shadow = min(shadow, 1.0 - look.cloud_low.w * (1.0 - shade.x));
        under = shade.y;
    }
    // Clouds draw their own shadows over the city while there is sun between them.
    let open = 1.0 - smoothstep(0.45, 0.85, look.cloud_top.w);
    if (open > 0.0 && look.disc.w > 0.0 && rich > 0.5) { shadow *= 1.0 - 0.38 * open * look.disc.w * clouds(in.world.xz * 0.0042).x; }
    let facing = select(max(dot(n, look.sun.xyz), 0.0), 0.0, in.code == INSIDE);
    var light = mix(look.ambient_down.rgb, look.ambient_up.rgb, n.y * 0.5 + 0.5);
    if (rich > 0.5 && in.world.y < 16.0) {
        // Less of the sky gets into alleys, gateways and corners. A wall has what the ground before it has, and more higher up.
        let air = textureSampleLevel(roofs, baked_sampler, on_square(in.world.xz + n.xz * 1.3), 0.0).g;
        light *= mix(mix(0.55, 1.0, smoothstep(0.05, 0.62, air)), 1.0, max(smoothstep(3.0, 16.0, in.world.y), 0.35 * night));
    }
    light += look.sun_colour.rgb * facing * shadow * look.sun.w;
    // By day the lamps count little, and least on snow, which is nearly as bright as they are.
    let lit = mix(mix(0.35, 0.10, snowed), 1.0, night);
    if (lamps > 0.0) {
        // Bright right under the lamp and soon less: a pool, not a carpet.
        let low = clamp(1.15 - in.world.y / 6.5, 0.0, 1.0) * (0.62 + 0.38 * max(n.y, 0.0));
        let pool = ground.y * (0.45 + 0.95 * ground.y) * low;
        light += LAMP_LIGHT * pool * 1.15 * street_lamps_at(in.world.xz) * lit + neon_light(in.world.xz) * low * 1.05 * lamps * lit;
    }
    light += beam(in.world, n) + LAMP_LIGHT * bulb_light(in.world, n) * 0.85 * lit;
    if (indoors) { light = room_light(room, in.world, n); }
    light += spots(in.world, n);
    // Searchlight, street lamps and torches on one spot do not burn it out at night: the paving stays to be seen.
    let peak = max(light.r, max(light.g, light.b));
    if (peak > 1.0) { light *= mix(1.0, (1.15 - 0.15 * exp(1.0 - peak)) / peak, night); }
    // After that, or nothing would be left under a street lamp of the shadow at somebody's feet.
    light *= under;
    if (in.tag == TAG_FUR && rich > 0.5) {
        // Most animals are coloured like the ground they live on. Fur and feathers catch light at their edges, and more of it far away.
        let edge = 1.0 - max(dot(n, -eye), 0.0);
        let lift = smoothstep(4.0, 22.0, distance);
        light = light * (1.0 + 0.3 * lift) + look.ambient_up.rgb * edge * edge * (0.25 + 0.55 * lift);
    }
    if (rich > 0.5 && look.disc.w > 0.0 && (in.layer == LEAF || in.code == CLOTH) && !indoors) {
        light += lit_through(base.g, in.world, eye, n, in.code) * (1.0 - snowed);
    }
    var c = base * mix(light, vec3<f32>(1.0), glow);
    if (snowed > 0.0) {
        // Snow in the sun, or under a lamp at night, comes near white and never gets there, or its shades and its grain would be gone.
        let top = max(max(c.r, max(c.g, c.b)), 0.001);
        let knee = mix(0.80, 0.50, night);
        let rest = mix(0.17, 0.26, night);
        let held = select(top, knee + rest * (1.0 - exp((knee - top) / rest)), top > knee);
        c *= mix(1.0, held / top * (0.93 + 0.14 * texel.g), snowed);
    }

    // ---- what shines. The sky in it comes last, see `Seen`
    let gloss = fract(shine) * (1.0 - snowed);
    var way = eye;
    var above = vec3<f32>(0.0);
    if (reflects > 0.0) {
        let seen = mirror(in.world, eye, normalize(vec3<f32>(tilt.x, 1.0, tilt.y)), soft);
        c = mix(c, seen.own, reflects);
        way = seen.way;
        above = seen.above * reflects;
        if (rich > 0.5 && look.disc.w > 0.0) {
            let light = pow(max(dot(way, look.disc.xyz), 0.0), mix(260.0, 14.0, soft)) * mix(1.6, 0.25, soft);
            c += look.sun_colour.rgb * look.disc.w * light * reflects * shadow;
        }
    } else if ((gloss > 0.0 || (rich > 0.5 && shine >= 1.0)) && glow < 0.5 && !indoors) {
        let r = reflect(eye, n);
        if (rich > 0.5) {
            // Zero where a bike has its chrome, and in the middle of that of a car, where all corners of its thick parts are: `round_off`.
            let high = in.uv.y * 128.0 - 126.0032;
            let bow = sin(high * select(0.7987, 7.987, abs(high) < 1.0));
            let seen = surfaced(c, u32(shine), gloss, in.world, eye, n, still && shine < 1.0, bow, distance, shadow, 1.0 - snowed, lamps);
            c = seen.own;
            way = seen.way;
            above = seen.above;
        } else {
            // A made-up skyline: dark below, then the sky.
            let aslant = pow(1.0 - clamp(dot(-eye, n), 0.0, 1.0), 3.0);
            let sky_part = mix(look.fog.rgb, look.zenith.rgb, clamp(r.y, 0.0, 1.0));
            c = mix(c, mix(look.ambient_down.rgb * 0.55, sky_part, smoothstep(0.02, 0.16, r.y)), gloss * (0.19 + 0.56 * aslant));
        }
        c += look.sun_colour.rgb * pow(max(dot(r, look.sun.xyz), 0.0), 48.0) * gloss * shadow * (1.0 - night);
    } else if (rich > 0.5 && in.layer == 1u && look.disc.w > 0.0 && n.y > 0.7 && !indoors) {
        // Dry asphalt is rough: towards a low sun it has a wide, weak shine.
        let to_sun = max(dot(vec3<f32>(eye.x, -eye.y, eye.z), look.disc.xyz), 0.0);
        let flat_on = (1.0 + eye.y) * (1.0 + eye.y);
        c += c * look.sun_colour.rgb * look.disc.w * pow(to_sun, 8.0) * flat_on * 0.6 * shadow * (1.0 - snowed);
    }
    if (rich > 0.5 && above.x > 0.0) { c += sky(normalize(way)) * above; }

    // ---- fog, thinner higher up; lamps shine through it a little further
    var fog = select(fog_at(distance), 0.0, indoors);
    fog *= 1.0 - 0.28 * smoothstep(8.0, 60.0, in.world.y) * (1.0 - fog);
    let out = finish(mix(c, far_air(eye), mix(fog, fog * fog, glow)), threshold);
    if (BLENDED) { return vec4<f32>(out.rgb, hides); }
    if (look.wet.w > 1.5) { return vec4<f32>(out.rgb, far_id(distance)); }
    if (look.wet.w > 0.5) {
        let thing = (in.tag & TAG_TINT) != 0u || in.code == CAR || in.code == COAT || in.code == PANE;
        return vec4<f32>(out.rgb, edge_id(n, distance, thing, in.layer == LEAF));
    }
    return out;
}
