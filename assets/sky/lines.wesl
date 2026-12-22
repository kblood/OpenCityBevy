// Lays the small picture on the window with dark lines round houses, cars and corners. Only used while outlines are on: then the
// other shaders leave in alpha what a pixel is (`edge_id` in retro.wesl): 3 bits the way its face looks, 5 bits how far it is.
import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var scene: texture_2d<f32>;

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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(scene));
    let last = size - vec2<i32>(1);
    let p = clamp(vec2<i32>(in.uv * vec2<f32>(size)), vec2<i32>(0), last);
    var c = textureLoad(scene, p, 0).rgb;
    let own = id_at(p, last);
    if (own != NOTHING && own != 0) {
        let here = deep(own);
        // The line lies on the nearer one of two things; between two faces at the same distance on the left or upper one.
        var line = 0.0;
        let right = id_at(p + vec2<i32>(1, 0), last);
        let below = id_at(p + vec2<i32>(0, 1), last);
        let left = id_at(p - vec2<i32>(1, 0), last);
        let above = id_at(p - vec2<i32>(0, 1), last);
        let around = vec4<i32>(right, below, left, above);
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
        c *= 1.0 - 0.78 * line * (1.0 - smoothstep(17.0, 23.0, f32(here)));
    }
    @if(SRGB_OUTPUT)
    c = linear_to_srgb(c);
    return vec4<f32>(c, 1.0);
}
