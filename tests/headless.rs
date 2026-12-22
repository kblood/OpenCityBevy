//! The whole game plays by itself for a minute, as the program that players get. Needs the city: `node tools/fetch-assets.mjs`.

use std::{path::Path, process::Command};

#[test]
fn the_joined_game_plays_a_minute_with_the_bot() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    if !root.join("assets/imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    // The build machine sends this folder back.
    let folder = root.join("test-results/smoke");
    std::fs::create_dir_all(&folder).unwrap();
    let out = folder.join("headless.json");
    let run = Command::new(env!("CARGO_BIN_EXE_opencity-bevy"))
        .args(["--headless", "--seconds", "60", "--seed", "1", "--bot", "--limit", "240", "--out"])
        .arg(&out)
        .current_dir(root)
        .output()
        .unwrap();
    let text =
        |b: &[u8]| String::from_utf8_lossy(b).lines().rev().take(150).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    assert!(run.status.success(), "{}\n{}\n{}", run.status, text(&run.stdout), text(&run.stderr));
    println!("{}", text(&run.stdout));
}
