//! Only on this branch: the same places with and without the repairs of the traffic.

use std::{
    io::Write,
    path::Path,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

const PLACES: [(&str, &str, &str); 7] = [
    ("248,260", "1", ""),
    ("150.6,160", "1", ""),
    ("126,84", "1", ""),
    ("", "3", "--bot"),
    ("248,260", "2", ""),
    ("150.6,160", "2", ""),
    ("126,84", "2", ""),
];

#[test]
fn before_and_after() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(root.join("assets/imported/city-export/layout.json").exists(), "the city is not there");
    let folder = root.join("test-results/smoke");
    std::fs::create_dir_all(&folder).unwrap();
    let (next, begin) = (AtomicUsize::new(0), Instant::now());
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    // The machine stops a step after 15 minutes; what is done by then counts.
                    if n >= PLACES.len() * 2 || begin.elapsed() > Duration::from_secs(600) {
                        return;
                    }
                    let ((at, seed, bot), old) = (PLACES[n / 2], n % 2 == 0);
                    let name = format!("{}-{}", if old { "before" } else { "after" }, n / 2);
                    let mut run = Command::new(env!("CARGO_BIN_EXE_OpenCityBevy"));
                    run.args(["--headless", "--seconds", "180", "--limit", "190", "--threads", "2", "--seed", seed]);
                    if !at.is_empty() {
                        run.args(["--at", at]);
                    }
                    if !bot.is_empty() {
                        run.arg(bot);
                    }
                    if old {
                        run.env("OLD_TRAFFIC", "1");
                    }
                    run.arg("--out").arg(folder.join(format!("{name}.json"))).current_dir(root);
                    let done = run.output().unwrap();
                    // The files stay on the machine; only the log of the step comes back, and that without what a test prints.
                    let mut tell = format!("@{name} ended with {} at {:.0} s\n", done.status, begin.elapsed().as_secs_f32());
                    let json = std::fs::read_to_string(folder.join(format!("{name}.json"))).unwrap_or_default();
                    json.lines().for_each(|l| tell += &format!("@{name} json {l}\n"));
                    let log = String::from_utf8_lossy(&[done.stdout, done.stderr].concat()).into_owned();
                    let told = |l: &&str| ["stands for", "a siren stands", "backs off", "panicked"].iter().any(|w| l.contains(w));
                    log.lines().filter(told).for_each(|l| tell += &format!("@{name} log {l}\n"));
                    std::io::stderr().lock().write_all(tell.as_bytes()).unwrap();
                }
            });
        }
    });
}
