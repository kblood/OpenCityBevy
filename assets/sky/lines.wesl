// Lays the small picture on the window with dark lines round houses, cars and corners, and blurs what is not sharp. Only used while
// outlines are on, or in photo mode and close pictures of a sequence. With outlines the other shaders leave in alpha what a pixel is
// (`edge_id` in retro.wesl): 3 bits the way its face looks, 5 bits how far it is. Else it is how far it is, in 8 bits (`far_id` there).
// `draw_plate` in src/look.rs does the same for a photo.
import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var scene: texture_2d<f32>;
// How far away it is sharp, in metres, 0 for what is in the middle of the picture; the radius of a point far behind that, in pixels, 0
// for no blur; whether there are lines.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> focus: vec4<f32>;

// Sprites, lamps, water and rain: no line on them or because of them.
const NOTHING: i32 = 255;
const FAR: i32 = 31;

fn id_at(p: vec2<i32>, last: vec2<i32>) -> i32 {
    return i32(textureLoad(scene, clamp(p, vec2<i32>(0), last), 0).a * 255.0 + 0.5);
}

// How far, in steps of a fifth: the sky is behind everything.
fn deep(id: i32) -> i32 {
    return select(id & 31, FAR, id == 0);
}

const TAPS: i32 = 64;
const NEVER: f32 = 1e6;

fn metres(id: i32) -> f32 {
    if (id == 0 || id == NOTHING) { return NEVER; }
    if (focus.z > 0.5) { return exp2((f32(id & 31) + 0.5) / 3.7); }
    return 0.25 * exp2((f32(id) - 0.5) / 18.0);
}

// Where it is sharp, and the radius far behind that. What is far away needs a longer lens than anybody has here.
fn sharp_at(size: vec2<i32>, last: vec2<i32>) -> vec2<f32> {
    var at = focus.x;
    if (at <= 0.0) {
        at = NEVER;
        for (var i = 0; i < 9; i++) { at = min(at, metres(id_at(size / 2 + vec2<i32>(i % 3 - 1, i / 3 - 1) * 2, last))); }
    }
    return vec2<f32>(at, focus.y * min(1.0, 12.0 / at));
}

fn radius(far: f32, sharp: vec2<f32>) -> f32 {
    return clamp(abs(1.0 - sharp.x / far) * 1.08 - 0.08, 0.0, 1.5) * sharp.y;
}

// Every pixel spreads over a disc. What lies behind something sharp does not run over it.
fn blurred(p: vec2<i32>, last: vec2<i32>, sharp: vec2<f32>) -> vec3<f32> {
    let own = textureLoad(scene, p, 0);
    let here = metres(i32(own.a * 255.0 + 0.5));
    let most = radius(here, sharp);
    var sum = vec4<f32>(own.rgb, 1.0);
    for (var i = 0; i < TAPS; i++) {
        let out = sqrt((f32(i) + 0.5) / f32(TAPS)) * 1.5 * sharp.y;
        let round = f32(i) * 2.399963;
        let q = clamp(p + vec2<i32>(floor(vec2<f32>(cos(round), sin(round)) * out + 0.5)), vec2<i32>(0), last);
        let there = textureLoad(scene, q, 0);
        let far = metres(i32(there.a * 255.0 + 0.5));
        var reach = radius(far, sharp);
        if (far > here * 1.05) { reach = min(reach, most); }
        sum += vec4<f32>(there.rgb, 1.0) * clamp(reach - out + 0.5, 0.0, 1.0);
    }
    return sum.rgb / sum.w;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(scene));
    let last = size - vec2<i32>(1);
    let p = clamp(vec2<i32>(in.uv * vec2<f32>(size)), vec2<i32>(0), last);
    var c = textureLoad(scene, p, 0).rgb;
    let own = id_at(p, last);
    var clear = 1.0;
    if (focus.y > 0.0) {
        let sharp = sharp_at(size, last);
        if (sharp.y >= 0.4) {
            c = blurred(p, last, sharp);
            clear = 1.0 - smoothstep(0.5, 2.0, radius(metres(own), sharp));
        }
    }
    if (focus.z > 0.5 && own != NOTHING && own != 0) {
        let here = deep(own);
        // The line lies on the nearer one of two things; between two faces at the same distance on the left or upper one.
        var line = 0.0;
        let right = id_at(p + vec2<i32>(1, 0), last);
        let below = id_at(p + vec2<i32>(0, 1), last);
        let left = id_at(p - vec2<i32>(1, 0), last);
        let above = id_at(p - vec2<i32>(0, 1), last);
        var around = vec4<i32>(right, below, left, above);
        for (var i = 0; i < 4; i++) {
            let other = around[i];
            if (other == NOTHING) { continue; }
            let step = deep(other) - here;
            if (step >= 2) {
                line = 1.0;
            } else if (i < 2 && abs(step) < 2 && (other >> 5u) != (own >> 5u)) {
                line = max(line, 0.6);
            }
        }
        // From 60 m on lines would only be dirt.
        c *= 1.0 - 0.78 * line * (1.0 - smoothstep(17.0, 23.0, f32(here))) * clear;
    }
    @if(SRGB_OUTPUT)
    c = linear_to_srgb(c);
    return vec4<f32>(c, 1.0);
}
