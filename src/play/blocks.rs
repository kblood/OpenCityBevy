//! The memory for the graphics card: the driver gives it in large blocks, and both giving one and taking it back can hold the drawing up
//! for as long as many frames take. The step `blocks begin` counts them and `blocks end <name>` tells in how many frames that happened and
//! how long those were beside the others. `blocks try` asks for some blocks and writes into one, and tells how long each takes; then it copies
//! from many places and tells from which it takes long (`src/copies.rs`).

use crate::copies;
use bevy::{
    prelude::*,
    render::{
        Render, RenderSystems,
        render_resource::{BufferDescriptor, BufferUsages, PollType},
        renderer::RenderDevice,
    },
};
use oc_platform::time::Instant;
use std::sync::Mutex;

const MB: f32 = (1 << 20) as f32;
/// So many blocks are told one by one.
const MOST: usize = 40;
/// How Bevy lays a corner of our meshes into the card's memory: place, normal, place in the texture, colour.
const COLUMNS: [usize; 4] = [12, 4, 8, 4];

/// What the driver has given at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
struct Seen {
    /// The size of every block in bytes, the largest first.
    blocks: Vec<u64>,
    /// How many pieces lie ready to be copied to the card, and their bytes together.
    ready: (usize, u64),
}

#[derive(Default)]
struct Tally {
    counts: bool,
    tries: bool,
    seen: Option<Seen>,
    /// When the drawing of this picture began, and whether blocks came or went since.
    began: Option<Instant>,
    changed: bool,
    told: usize,
    /// Milliseconds of the pictures in which blocks came or went, and of all others.
    frames: [Vec<f32>; 2],
    ready: (usize, u64),
}
impl Tally {
    /// What came and what went since the last look, if something did.
    fn look(&mut self, seen: Seen) -> Option<(Vec<u64>, Vec<u64>)> {
        let before = self.seen.replace(seen.clone()).unwrap_or(seen.clone());
        let less = |a: &[u64], b: &[u64]| {
            let mut left = a.to_vec();
            b.iter().for_each(|b| _ = left.iter().position(|l| l == b).map(|i| left.remove(i)));
            left
        };
        let (came, went) = (less(&seen.blocks, &before.blocks), less(&before.blocks, &seen.blocks));
        let any = !(came.is_empty() && went.is_empty());
        self.changed |= any;
        any.then_some((came, went))
    }

    fn end_picture(&mut self, ms: f32) {
        self.frames[usize::from(!std::mem::take(&mut self.changed))].push(ms);
        if let Some(seen) = &self.seen {
            self.ready = (self.ready.0 + seen.ready.0, self.ready.1 + seen.ready.1);
        }
    }

    fn stop(&mut self, name: &str) -> String {
        let done = std::mem::take(self);
        let count = done.frames.iter().map(Vec::len).sum::<usize>().max(1);
        let told = |ms: &[f32]| {
            let worst = ms.iter().copied().fold(0.0, f32::max);
            format!("{} pictures of {:.2} ms, worst {worst:.1}", ms.len(), ms.iter().sum::<f32>().abs() / ms.len().max(1) as f32)
        };
        let blocks = done.seen.unwrap_or_default().blocks;
        format!(
            "BLOCKS {name}: blocks came or went in {}; not in {}; {} blocks at the end, {}; ready to copy {} pieces of {:.2} MB together a picture",
            told(&done.frames[0]),
            told(&done.frames[1]),
            blocks.len(),
            sizes(&blocks),
            done.ready.0 / count,
            done.ready.1 as f32 / MB / count as f32,
        )
    }
}

static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

fn tally<T>(with: impl FnOnce(&mut Tally) -> T) -> T {
    with(TALLY.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

/// The step of a script; what it has to say, if anything.
pub fn step(what: &str, name: &str) -> Option<String> {
    tally(|t| match what {
        "end" => Some(t.stop(name)),
        "try" => {
            t.tries = true;
            None
        }
        _ => {
            *t = Tally { counts: true, ..default() };
            None
        }
    })
}

fn sizes(blocks: &[u64]) -> String {
    let all: Vec<String> = blocks.iter().map(|b| format!("{:.0}", *b as f32 / MB)).collect();
    if all.is_empty() { "none".into() } else { all.join(" + ") + " MB" }
}

fn began(device: Res<RenderDevice>) {
    if tally(|t| std::mem::take(&mut t.tries)) {
        info!("BLOCKS tried: {}", tried(&device));
        info!("BLOCKS tried: {}", copied(&device));
    }
    look(device);
    tally(|t| t.began = t.counts.then(Instant::now));
}

fn look(device: Res<RenderDevice>) {
    if !tally(|t| t.counts) {
        return;
    }
    let Some(all) = device.wgpu_device().generate_allocator_report() else { return };
    let ready = all.allocations.iter().filter(|a| a.name.contains("Staging")).map(|a| a.size);
    let mut seen = Seen { blocks: all.blocks.iter().map(|b| b.size).collect(), ready: (ready.clone().count(), ready.sum()) };
    seen.blocks.sort_by(|a, b| b.cmp(a));
    let line = tally(|t| {
        let (came, went) = t.look(seen)?;
        t.told += 1;
        let ms = t.began.map_or(0.0, |b| b.elapsed().as_secs_f32() * 1000.0);
        (t.told <= MOST).then_some((ms, came, went))
    });
    let Some((ms, came, went)) = line else { return };
    // The new one is most likely the one of its size with the least in it.
    let new = came.first().and_then(|size| all.blocks.iter().filter(|b| b.size == *size).min_by_key(|b| b.allocations.len()));
    let mut within: Vec<_> = new.and_then(|b| all.allocations.get(b.allocations.clone())).unwrap_or_default().iter().collect();
    within.sort_by_key(|a| std::cmp::Reverse(a.size));
    let within: Vec<String> = within.iter().take(3).map(|a| format!("{} {:.2} MB", a.name, a.size as f32 / MB)).collect();
    info!("BLOCKS came {}, went {}, {ms:.1} ms after the drawing began; within: {}", sizes(&came), sizes(&went), within.join(", "));
}

fn ended(device: Res<RenderDevice>) {
    look(device);
    tally(|t| {
        if let Some(began) = t.began.take() {
            t.end_picture(began.elapsed().as_secs_f32() * 1000.0);
        }
    });
}

/// Milliseconds.
fn took(what: impl FnOnce()) -> f32 {
    let from = Instant::now();
    what();
    from.elapsed().as_secs_f32() * 1000.0
}

/// How long a block of each size takes to come and to go, and a megabyte of corners to be written.
fn tried(device: &RenderDevice) -> String {
    let mut told = Vec::new();
    let sides = [("the computer's side", BufferUsages::MAP_WRITE | BufferUsages::COPY_SRC), ("the card", BufferUsages::COPY_DST)];
    for ((side, usage), size) in sides.into_iter().flat_map(|side| [16u64, 60, 120, 250].map(|mb| (side, mb << 20))) {
        if size > device.limits().max_buffer_size {
            continue;
        }
        let mut buffer = None;
        let come =
            took(|| buffer = Some(device.create_buffer(&BufferDescriptor { label: Some("try"), size, usage, mapped_at_creation: false })));
        let go = took(|| {
            drop(buffer);
            _ = device.poll(PollType::Poll);
        });
        told.push(format!("{} MB for {side} {come:.1} to come, {go:.1} to go", size >> 20));
    }
    let corners = 100_000;
    let row: usize = COLUMNS.iter().sum();
    let from = vec![1u8; corners * row];
    let desc = BufferDescriptor { label: Some("try"), size: from.len() as u64, usage: sides[0].1, mapped_at_creation: true };
    let buffer = device.create_buffer(&desc);
    if let Ok(mut to) = buffer.slice(..).get_mapped_range_mut() {
        let columns = took(|| {
            let mut to = to.slice(..);
            in_columns(&from, |at, bytes| to.slice(at..at + bytes.len()).copy_from_slice(bytes));
        });
        let whole = took(|| to.slice(..).copy_from_slice(&from));
        // Not zeros: those would only be fetched from the system while they are written.
        let mut own = vec![1u8; from.len()];
        let ordinary = took(|| in_columns(&from, |at, bytes| own[at..at + bytes.len()].copy_from_slice(bytes)));
        let mb = std::hint::black_box(&own).len() as f32 / MB;
        told.push(format!(
            "a megabyte of corners, column by column as Bevy does {:.2}, in one go {:.2}, column by column in ordinary memory {:.2}",
            columns / mb,
            whole / mb,
            ordinary / mb
        ));
    }
    told.join("; ") + " (ms)"
}

const PAGE: usize = 4096;
/// Large enough for the C runtime's own instruction and small enough to be tried from everywhere.
const COPY: usize = 64 << 10;
/// About as much as the HUD's picture, still within what that instruction gets.
const LARGE: usize = 1 << 20;

/// How long the same copy takes from every sixteenth place in a page, into memory for the card and into ordinary memory.
fn copied(device: &RenderDevice) -> String {
    let from = vec![1u8; LARGE + 2 * PAGE];
    let start = from.as_ptr().align_offset(PAGE).min(PAGE);
    let usage = BufferUsages::MAP_WRITE | BufferUsages::COPY_SRC;
    let buffer = device.create_buffer(&BufferDescriptor { label: Some("try"), size: COPY as u64, usage, mapped_at_creation: true });
    let mut told =
        vec![format!("copies of 64 kB {} the processor's own instruction", if copies::by_instruction() { "by" } else { "not by" })];
    let places = || (0..PAGE).step_by(16).map(|shift| (shift, &from[start + shift..][..COPY]));
    if let Ok(mut to) = buffer.slice(..).get_mapped_range_mut() {
        let at = to.slice(..).as_raw_element_ptr().addr().get();
        let whole = places().map(|(shift, from)| (shift, took(|| to.slice(..).copy_from_slice(from)))).collect();
        told.push(slow_places("for the card in one go", at, whole));
        let pieces = places().map(|(shift, from)| {
            let copy = || (0..COPY).step_by(PAGE).for_each(|i| to.slice(i..i + PAGE).copy_from_slice(&from[i..i + PAGE]));
            (shift, took(copy))
        });
        told.push(slow_places("in pieces of 4 kB", at, pieces.collect()));
    }
    // What the other way costs where the instruction is quick.
    for (what, size, step) in [("in ordinary memory in one go", COPY, 16), ("1 MB of it", LARGE, 256)] {
        let mut own = vec![1u8; size];
        let at = own.as_ptr().addr();
        let mut copy = |shift: usize| took(|| std::hint::black_box(&mut own).copy_from_slice(&from[start + shift..][..size]));
        told.push(slow_places(what, at, (0..PAGE).step_by(step).map(|shift| (shift, copy(shift))).collect()));
    }
    told.join("; ")
}

/// `all`: from where in its page something was copied, and how long that took; `to`: the address it was copied to.
fn slow_places(what: &str, to: usize, all: Vec<(usize, f32)>) -> String {
    let mut sorted: Vec<f32> = all.iter().map(|a| a.1).collect();
    sorted.sort_by(f32::total_cmp);
    let (middle, worst) = (sorted.get(sorted.len() / 2).copied().unwrap_or(0.0), sorted.last().copied().unwrap_or(0.0));
    // How far the target lies behind the source, each within its page.
    let mut far: Vec<usize> = all.iter().filter(|a| a.1 > (middle * 5.0).max(0.2)).map(|a| (to + PAGE - a.0) % PAGE).collect();
    far.sort_unstable();
    let count = far.len();
    let some: Vec<String> = far.iter().take(12).map(usize::to_string).collect();
    let last = far.last().filter(|_| count > 12).map_or(String::new(), |l| format!(" … {l}"));
    let far = if count > 0 { format!(", with the target {}{last} bytes further in its page", some.join(" ")) } else { String::new() };
    format!("{what} {middle:.3} ms, at worst {worst:.3}, {count} of {} slow{far}", all.len())
}

fn in_columns(from: &[u8], mut write: impl FnMut(usize, &[u8])) {
    let row: usize = COLUMNS.iter().sum();
    let mut left = 0;
    for column in COLUMNS {
        for at in (left..from.len()).step_by(row) {
            write(at, &from[at..at + column]);
        }
        left += column;
    }
}

pub fn add(render: &mut SubApp) {
    let there = resource_exists::<RenderDevice>;
    render.add_systems(
        Render,
        (
            began.in_set(RenderSystems::ExtractCommands).run_if(there),
            look.after(RenderSystems::PrepareBindGroups).before(RenderSystems::Render).run_if(there),
            // Before that wait two pictures' pieces would lie ready, and the wait would be missing in the time.
            ended.after(RenderSystems::Cleanup).after(super::card::wait).run_if(there),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_in_which_a_block_comes_or_goes_are_counted_apart() {
        let mb = |all: &[u64]| Seen { blocks: all.iter().map(|b| b << 20).collect(), ready: (3, 2 << 20) };
        let mut tally = Tally { counts: true, ..default() };
        // The first look only learns what is there.
        for (seen, change, ms) in [
            (mb(&[128, 64]), None, 5.0),
            (mb(&[128, 128, 64]), Some((vec![128 << 20], vec![])), 60.0),
            (mb(&[128, 128, 64]), None, 6.0),
            (mb(&[128, 64]), Some((vec![], vec![128 << 20])), 40.0),
        ] {
            assert_eq!(tally.look(seen), change);
            tally.end_picture(ms);
        }
        assert_eq!(
            tally.stop("street"),
            "BLOCKS street: blocks came or went in 2 pictures of 50.00 ms, worst 60.0; not in 2 pictures of 5.50 ms, worst 6.0; 2 blocks at \
             the end, 128 + 64 MB; ready to copy 3 pieces of 2.00 MB together a picture"
        );
        assert!(!tally.counts && tally.frames.iter().all(Vec::is_empty));
    }

    #[test]
    fn slow_places_are_told_by_how_far_the_target_lies_behind() {
        let all = vec![(0, 0.05), (16, 0.05), (32, 12.0), (48, 0.06), (4080, 11.0)];
        assert_eq!(
            slow_places("so", 3 * PAGE + 40, all),
            "so 0.060 ms, at worst 12.000, 2 of 5 slow, with the target 8 56 bytes further in its page"
        );
        assert_eq!(slow_places("so", 0, vec![(0, 0.05)]), "so 0.050 ms, at worst 0.050, 0 of 1 slow");
    }

    #[test]
    fn columns_fill_every_corner() {
        let from: Vec<u8> = (0..28 * 5).collect();
        let mut to = vec![255; from.len()];
        in_columns(&from, |at, bytes| to[at..at + bytes.len()].copy_from_slice(bytes));
        assert_eq!(to, from);
    }
}
