//! Who holds the memory. With `HOLDERS=600,18000` in the environment it notes at picture 600 what is held, and tells at picture 18000
//! by whom the rest was asked for that is held by then. `HOLDERS_MB=78` tells it as soon as so much is held. Only for a PC with Windows, only with the feature `spans`.
use crate::steps::Names;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    collections::HashMap,
    ffi::c_void,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
};

const DEEP: usize = 24;
/// Smaller ones are not looked at.
const LEAST: usize = 64;
const SLOTS: usize = 1 << 20;

#[derive(Clone, Copy)]
struct Slot {
    /// 0: free, 1: was used once.
    at: usize,
    size: usize,
    stack: [usize; DEEP],
}
struct Table(*mut Slot);
unsafe impl Send for Table {}
/// So many bytes held are told at once.
static LIMIT: AtomicUsize = AtomicUsize::new(usize::MAX);
static ON: AtomicBool = AtomicBool::new(false);
static TABLE: Mutex<Table> = Mutex::new(Table(std::ptr::null_mut()));

#[link(name = "kernel32")]
unsafe extern "system" {
    fn RtlCaptureStackBackTrace(skip: u32, count: u32, out: *mut *mut c_void, hash: *mut u32) -> u16;
}

fn slot(at: usize) -> usize {
    (at >> 4).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 44
}

pub fn add(at: *mut u8, size: usize) {
    if size < LEAST || !ON.load(Relaxed) || at.is_null() {
        return;
    }
    let mut stack = [0usize; DEEP];
    unsafe { RtlCaptureStackBackTrace(2, DEEP as u32, stack.as_mut_ptr().cast(), std::ptr::null_mut()) };
    let table = TABLE.lock().unwrap();
    let mut i = slot(at as usize);
    unsafe {
        while (*table.0.add(i)).at > 1 {
            i = (i + 1) % SLOTS;
        }
        *table.0.add(i) = Slot { at: at as usize, size, stack };
    }
    drop(table);
    if crate::measure::held().0 > LIMIT.load(Relaxed) && ON.swap(false, Relaxed) {
        tell(0, 0);
    }
}

pub fn gone(at: *mut u8, size: usize) {
    if size < LEAST || !ON.load(Relaxed) {
        return;
    }
    let table = TABLE.lock().unwrap();
    let mut i = slot(at as usize);
    unsafe {
        while (*table.0.add(i)).at != 0 {
            if (*table.0.add(i)).at == at as usize {
                (*table.0.add(i)).at = 1;
                return;
            }
            i = (i + 1) % SLOTS;
        }
    }
}

/// Called after every picture.
pub fn frame(n: u32) {
    let Ok(list) = std::env::var("HOLDERS") else { return };
    let mut at = list.split(',').filter_map(|n| n.parse::<u32>().ok());
    let (from, to) = (at.next().unwrap_or(0), at.next().unwrap_or(0));
    if n == from {
        // What is held already is not in the table, so all in it is new.
        let table = unsafe { System.alloc_zeroed(Layout::array::<Slot>(SLOTS).unwrap()) };
        TABLE.lock().unwrap().0 = table.cast();
        let limit = std::env::var("HOLDERS_MB").ok().and_then(|n| n.parse::<usize>().ok());
        LIMIT.store(limit.map_or(usize::MAX, |n| n << 20), Relaxed);
        ON.store(true, Relaxed);
    }
    if n == to && to != 0 && ON.swap(false, Relaxed) {
        tell(from, to);
    }
}

fn tell(from: u32, to: u32) {
    let table = TABLE.lock().unwrap();
    let mut by: HashMap<[usize; DEEP], (usize, usize)> = HashMap::new();
    for i in 0..SLOTS {
        let s = unsafe { *table.0.add(i) };
        if s.at > 1 {
            let e = by.entry(s.stack).or_default();
            *e = (e.0 + s.size, e.1 + 1);
        }
    }
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by_key(|(_, (size, _))| std::cmp::Reverse(*size));
    println!("holders: {} KB asked for since picture {from} and held at {to}", by.iter().map(|b| b.1.0).sum::<usize>() >> 10);
    let mut names = Names::new();
    for (stack, (size, count)) in by.iter().take(120) {
        let dull = ["alloc", "core::", "std::", "hashbrown", "holders", "__rust", "call_once"];
        let line: Vec<String> = stack
            .iter()
            .filter(|a| **a != 0)
            .map(|a| names.at(*a))
            .filter(|n| !dull.iter().any(|d| n.starts_with(d) || n.starts_with(&format!("<{d}"))))
            .take(5)
            .map(|n| n.chars().take(110).collect())
            .collect();
        println!("  {:>6} KB in {count}: {}", size >> 10, line.join(" < "));
    }
}
