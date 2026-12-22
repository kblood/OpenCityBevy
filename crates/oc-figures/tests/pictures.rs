//! THROW-AWAY: draws the contact sheets with the example that was built beside this test.

use std::{path::Path, process::Command};

#[test]
fn contact_sheets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let out = root.join("test-results/smoke");
    std::fs::create_dir_all(&out).unwrap();
    let sheet = std::env::current_exe().unwrap().with_file_name("../examples/sheet");
    let jobs: Vec<_> = ["pastimes", "pavement", "street", "walk", "acts", "rides"]
        .map(|name| Command::new(&sheet).arg(name).arg(out.join(format!("{name}.png"))).current_dir(&root).spawn().unwrap())
        .into();
    for mut job in jobs {
        assert!(job.wait().unwrap().success());
    }
}
