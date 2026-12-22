//! The whole game plays by itself for some minutes, as the program that players get. Needs the city: `node tools/fetch-assets.mjs`.

use std::{path::Path, process::Command};

#[test]
fn the_bot_plays_two_minutes() {
    play("1");
}
#[test]
fn the_bot_plays_two_other_minutes() {
    play("2");
}

fn play(seed: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    if !root.join("assets/imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    // The build machine sends this folder back.
    let folder = root.join("test-results/smoke");
    std::fs::create_dir_all(&folder).unwrap();
    let out = folder.join(format!("headless-{seed}.json"));
    let run = Command::new(env!("CARGO_BIN_EXE_OpenCityBevy"))
        .args(["--headless", "--seconds", "120", "--seed", seed, "--bot", "--limit", "240", "--out"])
        .arg(&out)
        .current_dir(root)
        .output()
        .unwrap();
    let text =
        |b: &[u8]| String::from_utf8_lossy(b).lines().rev().take(150).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    assert!(run.status.success(), "{}\n{}\n{}", run.status, text(&run.stdout), text(&run.stderr));
    println!("{}", text(&run.stdout));
}
