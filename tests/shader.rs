//! The shader is parsed and type-checked with the compiler Bevy uses, without a graphics card. Bevy's own functions are
//! replaced by empty ones with the same signatures, so this finds mistakes in our code, not in how it fits Bevy.
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// How a browser gets the shader of the city.
#[path = "../src/look/shader.rs"]
mod browser;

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
    // Once as dots, once blended, and once as dots for low quality: `Retro::soft` asks for the second, `Retro::low` for the third.
    let retro = include_str!("../assets/sky/retro.wesl");
    for (soft, low) in [(false, false), (true, false), (false, true)] {
        let one = with(&with(retro, "SOFT", soft), "LOW", low);
        assert!(one.contains(&format!("\nconst BLENDED: bool = {soft};")) && one.contains(&format!("\nconst LOW_ONLY: bool = {low};")));
        assert!(["const BLENDED", "const LOW_ONLY"].iter().all(|c| one.matches(c).count() == 1) && !one.contains("@if("));
        compile(&one);
    }
    let sky = include_str!("../assets/sky/sky.wesl");
    // A browser gets them in WebGL2's language, which lacks some of what the others have, and that of the city as one for both.
    let both = browser::joined(retro);
    assert!(!both.contains("@if("));
    [&both, sky].iter().for_each(|s| for_webgl(&compile(s)));
}

fn for_webgl((module, info): &(naga::Module, naga::valid::ModuleInfo)) {
    use naga::back::glsl::{Options, PipelineOptions, Version, Writer};
    let options = Options { version: Version::Embedded { version: 300, is_webgl: true }, ..Default::default() };
    for entry in &module.entry_points {
        let pipeline = PipelineOptions { shader_stage: entry.stage, entry_point: entry.name.clone(), multiview: None };
        let mut text = String::new();
        Writer::new(&mut text, module, info, &options, &pipeline, naga::proc::BoundsCheckPolicies::default())
            .and_then(|mut writer| writer.write())
            .unwrap_or_else(|e| panic!("{}: {e}", entry.name));
        assert!(text.starts_with("#version 300 es"));
        // It chooses with `mix`, which takes whole numbers only in later versions. The compiler does not say so.
        let whole = |l: &&str| {
            l.contains("mix(ivec") || l.contains("mix(uvec") || (l.contains("ivec") || l.contains("uvec")) && l.contains("= mix(")
        };
        assert_eq!(text.lines().find(whole), None);
    }
}

/// As Bevy hands it to the card when it has asked for this, or has not. The question only stands before a declaration, in its line.
fn with(source: &str, name: &str, asked: bool) -> String {
    let (yes, no) = (format!("@if({name}) "), format!("@if(!{name}) "));
    let (kept, left) = if asked { (yes, no) } else { (no, yes) };
    source.lines().filter(|l| !l.starts_with(&left)).map(|l| format!("{}\n", l.strip_prefix(&kept).unwrap_or(l))).collect()
}

/// All that are built are parsed and checked by a test: these three here, that of the water in its own crate. A name the language keeps for
/// itself would once have left the city undrawn: the game is built with it all the same.
#[test]
fn no_shader_goes_without_a_test() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let (mut folders, mut found) = (vec![assets.clone()], Vec::new());
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "wesl" || e == "wgsl") {
                found.push(path.strip_prefix(&assets).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    assert_eq!(found, ["sky/lines.wesl", "sky/retro.wesl", "sky/sky.wesl", "water/water.wesl"], "a new one wants a test as well");
}

/// The outlines, for a window that wants light in gamma space and for one that does not.
#[test]
fn the_outline_shader_compiles_both_ways() {
    const BEVY_2D: &str = "
struct VertexOutput {
    @builtin(position) position: vec4<f32>, @location(0) world_position: vec4<f32>, @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};
fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> { return c; }
";
    let source = include_str!("../assets/sky/lines.wesl").replace("constants::MATERIAL_BIND_GROUP", "2");
    for srgb in [false, true] {
        let mut text = BEVY_2D.to_owned();
        let mut skip = false;
        for line in source.lines() {
            // It only stands before single lines here.
            if line.trim_start().starts_with("@if(SRGB_OUTPUT)") {
                skip = !srgb;
            } else {
                if !skip && !line.starts_with("import ") {
                    text += line;
                }
                text += "\n";
                skip = false;
            }
        }
        assert_eq!(text.matches("linear_to_srgb").count(), 1 + srgb as usize);
        let module = naga::front::wgsl::parse_str(&text).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
        Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
        assert_eq!(module.entry_points.len(), 1);
    }
}

fn compile(source: &str) -> (naga::Module, naga::valid::ModuleInfo) {
    let ours: String = source.lines().filter(|l| !l.starts_with("import ")).map(|l| format!("{l}\n")).collect();
    let text = format!("{BEVY}{}", ours.replace("constants::MATERIAL_BIND_GROUP", "3"));
    let module = naga::front::wgsl::parse_str(&text).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    assert_eq!(module.entry_points.len(), 2);
    (module, info)
}
