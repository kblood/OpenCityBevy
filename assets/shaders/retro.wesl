// The one shader of the game. All light is worked out in display (gamma) space, as the consoles this look remembers did,
// then cut to five bits a channel with an ordered 4 x 4 dither.
import bevy_pbr::render::mesh_functions::{get_world_from_local, mesh_position_local_to_world, mesh_normal_local_to_world, get_tag};
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::position_world_to_clip;

struct Look {
    sun: vec4<f32>,          // direction to the light, strength
    sun_colour: vec4<f32>,   // w: night, 0..1
    ambient_up: vec4<f32>,   // w: seconds
    ambient_down: vec4<f32>, // w: dither on
    fog: vec4<f32>,          // colour, w: end of the fog
    zenith: vec4<f32>,       // colour, w: start of the fog
    grid: vec4<f32>,         // the picture's size in pixels, vertex snap (0 off), detail distance
    beam: vec4<f32>,         // the driven car's head lamps: position, on
    beam_dir: vec4<f32>,
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var skins: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var skins_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var baked: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var baked_sampler: sampler;

// Vertex codes; the same list is in src/look.rs.
const LIT_WARM: u32 = 1u;
const DARK_GLASS: u32 = 2u;
const CURTAIN: u32 = 3u;
const LAMP: u32 = 4u;
const SKY: u32 = 5u;
const CAR: u32 = 6u;
const BLOB: u32 = 7u;
const WATER: u32 = 8u;
const LIT_COOL: u32 = 9u;
const SIGNAL: u32 = 16u;

const TAG_DETAIL: u32 = 0x1000000u;
const TAG_BRAKE: u32 = 0x2000000u;
const TAG_LAMPS: u32 = 0x4000000u;
const TAG_SEE_THROUGH: u32 = 0x8000000u;
const TAG_TINT: u32 = 0x10000000u;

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
    let world = mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    out.clip = position_world_to_clip(world.xyz);
    // The ground is left alone: moving the corners of its large flat pieces tilts their depth, and layers a few centimetres
    // apart would show through each other.
    if (look.grid.z > 0.0 && out.clip.w > 0.05 && world.y > 0.2) {
        let cells = look.grid.xy * 0.5 * look.grid.z;
        out.clip = vec4<f32>(floor(out.clip.xy / out.clip.w * cells + 0.5) / cells * out.clip.w, out.clip.zw);
    }
    out.world = world.xyz;
    out.normal = mesh_normal_local_to_world(v.normal.xyz, v.instance);
    out.uv = v.uv;
    out.colour = v.colour.rgb;
    out.code = u32(v.colour.a * 255.0 + 0.5);
    out.layer = u32(v.normal.w * 127.0 + 0.5);
    out.tag = get_tag(v.instance);
    return out;
}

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

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let night = look.sun_colour.w;
    let up = clamp(dir.y, 0.0, 1.0);
    var c = mix(look.fog.rgb, look.zenith.rgb, pow(up, 0.62));
    if (dir.y > 0.02) {
        let p = dir.xz / (dir.y + 0.12);
        let drift = look.ambient_up.w * 0.006;
        let n = noise(p * 1.6 + drift) * 0.6 + noise(p * 3.7 - drift) * 0.28 + noise(p * 8.0) * 0.12;
        let cloud = smoothstep(0.52, 0.72, n) * smoothstep(0.02, 0.2, dir.y);
        c = mix(c, mix(vec3<f32>(0.97, 0.95, 0.92), look.fog.rgb * 1.25, night), cloud * mix(0.75, 0.35, night));
        let star = hash(floor(dir.xz / (dir.y + 0.4) * 90.0));
        c += vec3<f32>(0.8, 0.85, 1.0) * step(0.994, star) * smoothstep(0.7, 1.0, night) * (1.0 - cloud) * smoothstep(0.1, 0.4, dir.y);
    }
    let disc = dot(dir, look.sun.xyz);
    c = mix(c, vec3<f32>(1.0, 0.96, 0.8), smoothstep(0.9988, 0.9992, disc) * step(night, 0.98));
    c += look.sun_colour.rgb * pow(max(disc, 0.0), 40.0) * 0.18 * (1.0 - night);
    return c;
}

fn finish(c: vec3<f32>, threshold: f32) -> vec4<f32> {
    var out = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    let t = select(0.5, threshold, look.ambient_down.w > 0.5);
    out = min(floor(out * 31.0 + t), vec3<f32>(31.0)) / 31.0;
    // The target encodes to sRGB; undo that so the numbers above are what the screen gets.
    let low = out / 12.92;
    let high = pow((out + 0.055) / 1.055, vec3<f32>(2.4));
    return vec4<f32>(select(high, low, out <= vec3<f32>(0.04045)), 1.0);
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let threshold = bayer(in.clip.xy);
    let to_eye = view.world_position.xyz - in.world;
    let distance = length(to_eye);
    let night = look.sun_colour.w;
    let seconds = look.ambient_up.w;
    let texel = textureSample(skins, skins_sampler, in.uv, in.layer);

    if (in.code == SKY) {
        return finish(sky(normalize(in.world - view.world_position.xyz)), threshold);
    }
    if (in.code == BLOB) {
        // A contact shadow: dark pixels, thinning outwards.
        let d = length(in.uv * 2.0 - 1.0);
        if (threshold > (1.0 - smoothstep(0.35, 1.0, d)) * 0.62) { discard; }
        return finish(vec3<f32>(0.07, 0.075, 0.10) * (1.0 - 0.5 * night), threshold);
    }
    if ((in.tag & TAG_DETAIL) != 0u && threshold < smoothstep(look.grid.w * 0.8, look.grid.w, distance)) { discard; }
    if ((in.tag & TAG_SEE_THROUGH) != 0u && threshold > distance * 1.1 - 0.35) { discard; }

    var n = normalize(in.normal);
    var base = in.colour * texel.rgb * 2.0;
    var glow = 0.0;
    var shine = 0.0;

    if (in.code == CAR) {
        base = texel.rgb;
        let a = u32(texel.a * 255.0 + 0.5);
        if (a > 100u && a < 160u) {
            base = texel.rgb * vec3<f32>(f32((in.tag >> 16u) & 255u), f32((in.tag >> 8u) & 255u), f32(in.tag & 255u)) / 255.0;
            shine = 0.16;
        } else if (a > 50u && a < 80u) {
            glow = select(0.0, 1.0, (in.tag & TAG_LAMPS) != 0u);
        } else if (a > 20u && a < 45u) {
            glow = select(0.0, 0.62, (in.tag & TAG_LAMPS) != 0u);
            if ((in.tag & TAG_BRAKE) != 0u) { glow = 1.0; base = vec3<f32>(1.0, 0.16, 0.1); }
        } else if (texel.b > texel.r + 0.05) {
            shine = 0.35;
        }
    } else if ((in.tag & TAG_TINT) != 0u) {
        base *= vec3<f32>(f32((in.tag >> 16u) & 255u), f32((in.tag >> 8u) & 255u), f32(in.tag & 255u)) / 255.0;
    }

    if (in.code == CURTAIN) {
        // A glass front: 2 x 2 rooms in each texture tile, each with its own lamp switch.
        let room = floor(in.uv * 2.0);
        let r = hash(room + floor(in.world.xz * 0.02));
        shine = 0.4 * texel.a;
        if (night > 0.0 && texel.a > 0.5 && r < 0.42) {
            glow = night;
            base = mix(vec3<f32>(0.98, 0.84, 0.52), vec3<f32>(0.72, 0.86, 0.92), step(0.27, r)) * (0.62 + r * 0.8);
        }
    } else if (in.code == LIT_WARM || in.code == LIT_COOL) {
        shine = 0.4;
        let warm = select(vec3<f32>(0.70, 0.86, 0.92), vec3<f32>(1.0, 0.80, 0.44), in.code == LIT_WARM);
        base = mix(base, warm * (0.72 + 0.28 * hash(floor(in.world.xz * 0.6))), night);
        glow = night;
    } else if (in.code == DARK_GLASS) {
        shine = 0.45;
    } else if (in.code == LAMP) {
        base = mix(vec3<f32>(0.85, 0.84, 0.78), vec3<f32>(1.0, 0.86, 0.55), night);
        glow = max(night, 0.35);
    } else if (in.code == WATER) {
        let wave = noise(in.world.xz * 0.35 + seconds * 0.35) + noise(in.world.zx * 0.8 - seconds * 0.5);
        n = normalize(vec3<f32>((wave - 1.0) * 0.10, 1.0, (wave - 1.0) * 0.13));
        shine = 0.6;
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

    // ---- light
    let ground = textureSampleLevel(baked, baked_sampler, in.world.xz / 1360.0 + 0.5, 0.0);
    let low = in.world.y < 2.4;
    var shadow = 1.0;
    if (low && (n.y > 0.7 || (in.tag & TAG_TINT) != 0u)) { shadow = 1.0 - 0.92 * smoothstep(0.30, 0.46, ground.r); }
    let facing = max(dot(n, look.sun.xyz), 0.0);
    var light = mix(look.ambient_down.rgb, look.ambient_up.rgb, n.y * 0.5 + 0.5);
    light += look.sun_colour.rgb * facing * shadow * look.sun.w;
    if (night > 0.0) {
        let pool = ground.g * clamp(1.15 - in.world.y / 6.5, 0.0, 1.0) * (0.62 + 0.38 * max(n.y, 0.0));
        light += vec3<f32>(1.0, 0.74, 0.42) * pool * 0.95 * night;
    }
    if (look.beam.w > 0.0) {
        let d = in.world - look.beam.xyz;
        let l = length(d);
        let cone = smoothstep(0.84, 0.975, dot(d / l, look.beam_dir.xyz));
        light += vec3<f32>(1.0, 0.95, 0.8) * cone * look.beam.w * (0.35 + 0.65 * max(dot(n, -d / l), 0.0)) * clamp(1.0 - l / 48.0, 0.0, 1.0) * 1.25;
    }
    var c = base * mix(light, vec3<f32>(1.0), glow);

    if (shine > 0.0 && glow < 0.5) {
        let eye = -to_eye / distance;
        let r = reflect(eye, n);
        let fresnel = 0.25 + 0.75 * pow(1.0 - max(dot(-eye, n), 0.0), 3.0);
        // A made-up skyline: dark below, then the sky.
        let mirror = mix(look.ambient_down.rgb * 0.55, mix(look.fog.rgb, look.zenith.rgb, clamp(r.y, 0.0, 1.0)), smoothstep(0.02, 0.16, r.y));
        c = mix(c, mirror, shine * fresnel * 0.75);
        c += look.sun_colour.rgb * pow(max(dot(r, look.sun.xyz), 0.0), 48.0) * shine * shadow * (1.0 - night);
    }

    // ---- fog, lamps shine through it a little further
    var fog = smoothstep(look.zenith.w, look.fog.w, distance);
    fog = mix(fog, fog * fog, glow);
    return finish(mix(c, look.fog.rgb, fog), threshold);
}
