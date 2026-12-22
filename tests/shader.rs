//! The shader is parsed and type-checked with the compiler Bevy uses, without a graphics card. Bevy's own functions are
//! replaced by empty ones with the same signatures, so this finds mistakes in our code, not in how it fits Bevy.
use naga::valid::{Capabilities, ValidationFlags, Validator};

const BEVY: &str = "
struct View { clip_from_view: mat4x4<f32>, world_position: vec3<f32> };
@group(0) @binding(0) var<uniform> view: View;
fn get_world_from_local(i: u32) -> mat4x4<f32> { return mat4x4<f32>(); }
fn mesh_position_local_to_world(m: mat4x4<f32>, p: vec4<f32>) -> vec4<f32> { return m * p; }
fn mesh_normal_local_to_world(n: vec3<f32>, i: u32) -> vec3<f32> { return n; }
fn get_tag(i: u32) -> u32 { return i; }
fn position_world_to_clip(p: vec3<f32>) -> vec4<f32> { return vec4<f32>(p, 1.0); }
";

#[test]
fn the_shaders_compile() {
    compile(include_str!("../assets/sky/retro.wesl"));
    compile(include_str!("../assets/sky/sky.wesl"));
}

fn compile(source: &str) {
    let ours: String = source.lines().filter(|l| !l.starts_with("import ")).map(|l| format!("{l}\n")).collect();
    let text = format!("{BEVY}{}", ours.replace("constants::MATERIAL_BIND_GROUP", "3"));
    let module = naga::front::wgsl::parse_str(&text).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    assert_eq!(module.entry_points.len(), 2);
}
