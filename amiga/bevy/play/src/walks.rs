//! Where people can walk in the hideouts. The game finds that out from the walls when the player comes near, on another thread. A
//! 68k has none, and there it stops everything for many seconds. So a PC finds it out once, `--walks FILE` writes it down, and
//! slow machines read it with the city.

use crate::progress::beside;
use bevy::prelude::*;
use oc_contract::Town;
use oc_hideouts::{layout::LAYOUTS, nav::Nav, plugin::Walks};
use opencity_bevy::game::Game;
use std::{path::PathBuf, sync::Arc};

const MARK: &[u8; 4] = b"OCW1";

pub fn read() -> Result<Walks, String> {
    let path = beside("data/walks.bin");
    let all = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    unpack(&all).ok_or(format!("{} is damaged", path.display()))
}

fn unpack(all: &[u8]) -> Option<Walks> {
    let mut rest = all.strip_prefix(MARK)?;
    let mut walks = Walks::default();
    while !rest.is_empty() {
        let (head, more) = rest.split_at_checked(8)?;
        let long = |k: usize| u32::from_le_bytes([head[k], head[k + 1], head[k + 2], head[k + 3]]) as usize;
        let (name, more) = more.split_at_checked(long(0))?;
        let (nav, more) = more.split_at_checked(long(4))?;
        walks.0.insert(String::from_utf8(name.to_vec()).ok()?, Arc::new(Nav::unpack(nav)?.into()));
        rest = more;
    }
    Some(walks)
}

/// Where to write them.
#[derive(Resource)]
pub struct Wanted(pub PathBuf);

/// Writes them once all hideouts stand, and ends the program.
pub fn write(
    wanted: Res<Wanted>,
    game: Option<Res<Game>>,
    town: Option<Res<Town>>,
    mut turns: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    let (true, Some(town)) = (game.is_some_and(|g| g.ready), town) else { return };
    *turns += 1;
    let begun = std::time::Instant::now();
    let found = Walks::find(&town.solids);
    if found.len() < LAYOUTS.len() && *turns < 30 {
        return;
    }
    let mut out = MARK.to_vec();
    for (name, nav) in &found {
        let bytes = nav.pack();
        let back = Nav::unpack(&bytes).map(|n| n.nodes.iter().map(|n| (n.at, n.next.clone())).collect::<Vec<_>>());
        let same = back.is_some_and(|b| b == nav.nodes.iter().map(|n| (n.at, n.next.clone())).collect::<Vec<_>>());
        println!(
            "{name}: {} places, {} bytes, {}",
            nav.nodes.len(),
            bytes.len(),
            if same { "reads back the same" } else { "READS BACK WRONG" }
        );
        out.extend((name.len() as u32).to_le_bytes());
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(name.bytes());
        out.extend(bytes);
    }
    println!("{} of {} hideouts, {} bytes, {:.1} s", found.len(), LAYOUTS.len(), out.len(), begun.elapsed().as_secs_f32());
    if let Err(e) = std::fs::write(&wanted.0, out) {
        eprintln!("{}: {e}", wanted.0.display());
    }
    exit.write(AppExit::Success);
}
