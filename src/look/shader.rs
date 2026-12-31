//! `assets/sky/retro.wesl` for a browser: the same shader with all its uniforms in one, see `joined.rs`, and without what
//! WebGL2 has not got. It is written anew when it is read, so that there is one source for all machines.

/// What there is in no WebGL2, and what stands for it: the packing of a colour, and choosing between whole numbers several at a time.
const INSTEAD: [(&str, &str); 2] = [
    ("= pack4x8unorm(", "= packed_4x8("),
    (
        "= select(vec2<i32>(-1), vec2<i32>(1), f >= vec2<f32>(0.0));",
        "= vec2<i32>(select(vec2<f32>(-1.0), vec2<f32>(1.0), f >= vec2<f32>(0.0)));",
    ),
];
/// What tells the program for blended things from the other. Here it is one program, and `live.soft` tells, see `joined.rs`.
const TWO: &str = "@if(SOFT) const BLENDED: bool = true;\n@if(!SOFT) const BLENDED: bool = false;\n";
/// Low quality has no program of its own here either: the one there is asks `live.look` how much the picture may cost.
const LOW: &str = "@if(LOW) const LOW_ONLY: bool = true;\n@if(!LOW) const LOW_ONLY: bool = false;\n";

/// What `pack4x8unorm` does; the shader compiler has the way back for WebGL2, but not this.
const PACKED: &str = "
fn packed_4x8(c: vec4<f32>) -> u32 {
    let b = vec4<u32>(floor(clamp(c, vec4<f32>(0.0), vec4<f32>(1.0)) * 255.0 + 0.5));
    return b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u);
}
";

fn is_letter(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The name and the type of a uniform, if the line declares one.
fn declared(line: &str) -> Option<(&str, &str)> {
    let (_, rest) = line.strip_prefix("@group(")?.split_once("var<uniform> ")?;
    rest.trim_end().strip_suffix(';')?.split_once(": ")
}

/// `name` becomes `live.name` wherever the uniform is meant: a word of its own that is followed by `after`. A local variable of the same
/// name is not indexed.
fn through_live(source: &str, name: &str, after: char) -> String {
    let (mut out, mut rest) = (String::with_capacity(source.len() + 4096), source);
    while let Some(at) = rest.find(name) {
        let end = at + name.len();
        let alone = !rest[..at].chars().next_back().or(out.chars().next_back()).is_some_and(|c| is_letter(c) || c == '.');
        out += &rest[..at];
        if alone && rest[end..].starts_with(after) {
            out += "live.";
        }
        out += name;
        rest = &rest[end..];
    }
    out + rest
}

pub fn joined(source: &str) -> String {
    let uniforms: Vec<(&str, &str)> = source.lines().filter_map(declared).collect();
    let mut text: String = source.lines().filter(|l| declared(l).is_none()).flat_map(|l| [l, "\n"]).collect();
    for (name, kind) in &uniforms {
        text = through_live(&text, name, if kind.starts_with("array") { '[' } else { '.' });
    }
    for (theirs, ours) in INSTEAD {
        text = text.replace(theirs, ours);
    }
    text = text.replace(TWO, "").replace("BLENDED", "(live.soft.x > 0.5)");
    text = text.replace(LOW, "const LOW_ONLY: bool = false;\n");
    text = text + PACKED + "\nstruct Live {\n";
    for (name, kind) in &uniforms {
        text += &format!("    {name}: {kind},\n");
    }
    text + "    soft: vec4<f32>,\n};\n@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> live: Live;\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_only_changed_where_it_is_the_uniform() {
        assert_eq!(
            through_live("dark[1] a.dark[2] (dark, dark_[0]) x+dark[i] adark[1]", "dark", '['),
            "live.dark[1] a.dark[2] (dark, dark_[0]) x+live.dark[i] adark[1]"
        );
    }

    /// The street lamps go out with a block, and the windows, signs and neon round them stay lit.
    #[test]
    fn the_pool_of_a_street_lamp_goes_out_and_the_neon_does_not() {
        let source = include_str!("../../assets/sky/retro.wesl");
        let pool: Vec<&str> = source.lines().filter(|l| l.contains("LAMP_LIGHT * pool")).collect();
        assert_eq!(pool.len(), 1, "one line gives the light on the ground");
        let (lamp, neon) = pool[0].split_once(" + ").expect("the pool and the neon are added");
        assert!(lamp.contains("street_lamps_at(in.world.xz)"), "{lamp}");
        assert!(!neon.contains("street_lamps_at") && neon.contains("neon_light(in.world.xz) * low * 1.05 * lamps * lit"), "{neon}");
        assert!(source.contains("let street = street_lamps_at(in.world.xz);"), "the bulb uses the street lamps too");
        assert!(source.contains("return lamps_at(at) * blocks_dark(at);"), "the street lamps are the windows' lamps less the blocks out");
    }

    /// The bulb's glow keeps a floor by night, but a hacked block's bulbs go out for good, floor and all.
    #[test]
    fn a_hacked_bulb_has_no_glow_floor() {
        let source = include_str!("../../assets/sky/retro.wesl");
        assert!(source.contains("glow = max(street, 0.35 * blocks_dark(in.world.xz));"), "the floor goes with the blackout");
        assert!(!source.contains("glow = max(street, 0.35);"), "no floor without the blackout");
    }


    #[test]
    fn the_browser_gets_one_uniform_with_all_that_is_in_five() {
        let source = include_str!("../../assets/sky/retro.wesl");
        let web = joined(source);
        assert_eq!(source.matches("var<uniform>").count(), 6);
        assert_eq!(web.matches("var<uniform>").count(), 1);
        for (theirs, ours) in INSTEAD {
            assert_eq!([source, &web].map(|s| (s.matches(theirs).count(), s.matches(ours).count())), [(1, 0), (0, 1)], "{theirs}");
        }
        // The order is that of the struct in `joined.rs`.
        let fields = "struct Live {\n    look: Look,\n    dark: array<vec4<f32>, 3>,\n    bulbs: array<vec4<f32>, 24>,\n    rooms: array<vec4<f32>, 9>,\n    shades: array<vec4<u32>, 176>,\n    blocks: array<vec4<f32>, 4>,\n    soft: vec4<f32>,\n};";
        assert!(web.contains(fields), "{}", &web[web.len() - 400..]);
        // And one program for both materials.
        assert_eq!([TWO, LOW].map(|t| source.matches(t).count()), [1, 1]);
        assert!(!web.contains("SOFT") && !web.contains("BLENDED") && !web.contains("@if("));
        assert!(web.contains("\nconst LOW_ONLY: bool = false;\n") && web.contains("select(live.look.beam_dir.w, 0.0, LOW_ONLY)"));
        assert_eq!(web.matches("(live.soft.x > 0.5)").count(), source.matches("BLENDED").count() - 2);
        // Nothing names a uniform on its own, where this would miss it: code words are followed by a point or a bracket.
        for (word, after) in [("look", '.'), ("bulbs", '['), ("rooms", '['), ("shades", '['), ("blocks", '[')] {
            for line in source.lines().filter(|l| declared(l).is_none()).map(|l| l.split("//").next().unwrap()) {
                for (at, _) in line.match_indices(word) {
                    let (before, next) = (line[..at].chars().next_back(), line[at + word.len()..].chars().next());
                    let whole = !before.is_some_and(is_letter) && !next.is_some_and(is_letter);
                    assert!(!whole || next == Some(after), "{line}");
                }
            }
        }
    }
}
