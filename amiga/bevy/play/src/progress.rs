//! Says how far the program has come, on the console and in `steps.txt` beside it. The file is closed after every line, so it
//! still tells the last step if the machine stops.

use crate::draw::Picture;
use bevy::{measure::held, prelude::*};
use opencity_bevy::game::{Game, Loader};
use std::{io::Write, path::PathBuf, time::Instant};

/// Where the program's files lie.
pub fn beside(name: &str) -> PathBuf {
    if cfg!(target_os = "amigaos") { format!("PROGDIR:{name}").into() } else { name.into() }
}

#[derive(Resource)]
pub struct Progress {
    began: Instant,
    file: bool,
    turns: u32,
    ready: bool,
    /// Pictures at the last word, and when that was.
    last: (usize, Instant),
}

impl Progress {
    pub fn new(file: bool) -> Progress {
        let now = Instant::now();
        Progress { began: now, file, turns: 0, ready: false, last: (0, now) }
    }
    pub fn say(&self, text: &str) {
        let line = format!("{:7.1} s  {text}", self.began.elapsed().as_secs_f32());
        eprintln!("{line}");
        if self.file
            && let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(beside("steps.txt"))
        {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// The first turn sets up the whole game, which takes an Amiga many seconds: says where in it the program is.
pub fn mark(app: &mut App) {
    fn say<const N: usize>(p: Res<Progress>) {
        if p.turns == 0 {
            p.say(["the systems that run once are done", "first turn: the rules", "first turn: the picture is gathered"][N]);
        }
    }
    app.add_systems(PostStartup, say::<0>).add_systems(PreUpdate, say::<1>).add_systems(PostUpdate, say::<2>);
}

/// Runs at the end of every turn of the game's loop.
pub fn watch(mut p: ResMut<Progress>, loader: Option<Res<Loader>>, game: Option<Res<Game>>, picture: Res<Picture>) {
    p.turns += 1;
    if p.turns == 1 {
        p.say("first turn done; the city is being read");
    }
    if let Some(error) = loader.and_then(|l| l.error.clone()) {
        p.say(&format!("the city cannot be read: {error}"));
    }
    if !p.ready && game.is_some_and(|g| g.ready) {
        p.ready = true;
        p.say(&format!("loaded after {} turns, {} MB held; the game begins", p.turns, held().0 >> 20));
        p.last = (picture.frames(), Instant::now());
    }
    let (frames, since) = (picture.frames(), p.last.1.elapsed().as_secs_f32());
    let new = frames - p.last.0;
    if p.ready && new > 0 && (frames == new || since > 5.0) {
        let each = since * 1000.0 / new as f32;
        p.say(&format!("{frames} pictures, {each:.0} ms each, {}; {:.1} MB", picture.lately(new), held().0 as f32 / 1048576.0));
        p.last = (frames, Instant::now());
    }
}
