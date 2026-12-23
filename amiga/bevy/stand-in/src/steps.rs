//! Counts the processor instructions of one whole frame, by kind and by crate, by letting the processor stop after each
//! one. Only for a PC with Windows, only with the feature `measure`; a frame takes some ten seconds that way.
use std::{
    cell::UnsafeCell,
    collections::{BTreeMap, HashMap},
    ffi::c_void,
    sync::atomic::{
        AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize,
        Ordering::{self, Relaxed},
    },
};

const KINDS: [&str; 16] = [
    "float add/sub",
    "float mul",
    "float div",
    "float sqrt",
    "float compare/min/max",
    "float to or from whole",
    "float to double or back",
    "double arithmetic",
    "packed float (4 at once)",
    "other vector work and moves",
    "AVX (system's own copying)",
    "jumps",
    "calls and returns",
    "whole mul/div",
    "outside the program",
    "everything else",
];
const FLOATS: std::ops::Range<usize> = 0..9;
/// One counter per 16 bytes of the program, all instructions and only the float ones.
const SPANS: usize = 4 << 20;
struct Spans(UnsafeCell<[u32; SPANS]>);
// Only the stepped thread writes, and it reads after it has stopped.
unsafe impl Sync for Spans {}
static ALL: Spans = Spans(UnsafeCell::new([0; SPANS]));
static FLOAT: Spans = Spans(UnsafeCell::new([0; SPANS]));
/// Who calls whom, and how often: the place of the call and the function's, both within the program. A fixed table, as nothing
/// may ask for memory between two instructions of whoever is asking for memory.
const CALLS: usize = 1 << 16;
struct Calls(UnsafeCell<[(u32, u32, u32); CALLS]>);
unsafe impl Sync for Calls {}
static CALLED: Calls = Calls(UnsafeCell::new([(0, 0, 0); CALLS]));
static COUNT: [AtomicU64; KINDS.len()] = [const { AtomicU64::new(0) }; KINDS.len()];
/// All of them, and the float ones, for whoever wants to know how far it is.
static SO_FAR: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static ON: AtomicBool = AtomicBool::new(false);
static BASE: AtomicUsize = AtomicUsize::new(0);
static END: AtomicUsize = AtomicUsize::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
static HANDLER: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

#[repr(C)]
struct Pointers {
    record: *const u32,
    context: *mut u8,
}
#[repr(C)]
struct Symbol {
    size: u32,
    kind: u32,
    reserved: [u64; 2],
    index: u32,
    length: u32,
    module: u64,
    flags: u32,
    value: u64,
    address: u64,
    register: u32,
    scope: u32,
    tag: u32,
    name_len: u32,
    max: u32,
    name: [u8; 2000],
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn AddVectoredExceptionHandler(first: u32, handler: extern "system" fn(*mut Pointers) -> i32) -> *mut c_void;
    fn RemoveVectoredExceptionHandler(handler: *mut c_void) -> u32;
    fn GetModuleHandleW(name: *const u16) -> *const u8;
    fn GetCurrentThreadId() -> u32;
    fn GetCurrentProcess() -> *mut c_void;
}
#[link(name = "dbghelp")]
unsafe extern "system" {
    fn SymInitialize(process: *mut c_void, path: *const u8, all: i32) -> i32;
    fn SymFromAddr(process: *mut c_void, address: u64, off: *mut u64, symbol: *mut Symbol) -> i32;
}

unsafe fn kind(mut at: *const u8) -> usize {
    let (mut p66, mut rep) = (false, 0);
    unsafe {
        loop {
            match *at {
                0x66 => p66 = true,
                0xF2 | 0xF3 => rep = *at,
                0x2E | 0x36 | 0x3E | 0x26 | 0x64 | 0x65 | 0xF0 => {}
                _ => break,
            }
            at = at.add(1);
        }
        if *at & 0xF0 == 0x40 {
            at = at.add(1);
        }
        match *at {
            0xC4 | 0xC5 | 0x62 => 10,
            0x70..=0x7F | 0xEB | 0xE9 | 0xE3 => 11,
            0xE8 | 0xC3 | 0xC2 => 12,
            0xFF if matches!(*at.add(1) >> 3 & 7, 2 | 3) => 12,
            0xFF if matches!(*at.add(1) >> 3 & 7, 4 | 5) => 11,
            0xF6 | 0xF7 if *at.add(1) >> 3 & 7 >= 4 => 13,
            0x69 | 0x6B => 13,
            0x0F => {
                let op = *at.add(1);
                let one = rep == 0xF3;
                let double = rep == 0xF2 || rep == 0 && p66;
                match op {
                    0x80..=0x8F => 11,
                    0xAF => 13,
                    0x5A => 6,
                    0x5B | 0xE6 => 5,
                    0x2A | 0x2C | 0x2D => 5,
                    0x2E | 0x2F => {
                        if p66 {
                            7
                        } else {
                            4
                        }
                    }
                    0x51 | 0x58 | 0x59 | 0x5C | 0x5D | 0x5E | 0x5F | 0xC2 => {
                        if double {
                            7
                        } else if !one {
                            8
                        } else {
                            match op {
                                0x58 | 0x5C => 0,
                                0x59 => 1,
                                0x5E => 2,
                                0x51 => 3,
                                _ => 4,
                            }
                        }
                    }
                    0x10..=0x17 | 0x28 | 0x29 | 0x50 | 0x54..=0x57 | 0x60..=0x7F | 0xC4..=0xC6 | 0xD0..=0xFF => 9,
                    _ => 15,
                }
            }
            _ => 15,
        }
    }
}

/// Notes a direct call.
unsafe fn call(at: usize, base: usize) {
    unsafe {
        if *(at as *const u8) != 0xE8 {
            return;
        }
        let to = (at as i64 + 5 + ((at + 1) as *const i32).read_unaligned() as i64) as usize;
        let pair = ((at - base) as u32, to.wrapping_sub(base) as u32);
        let table = &mut *CALLED.0.get();
        let mut slot = (pair.0.wrapping_mul(0x9E37_79B1) >> 16) as usize;
        for _ in 0..64 {
            let entry = &mut table[slot % CALLS];
            if entry.2 == 0 || (entry.0, entry.1) == pair {
                *entry = (pair.0, pair.1, entry.2 + 1);
                return;
            }
            slot += 1;
        }
    }
}

extern "system" fn step(p: *mut Pointers) -> i32 {
    unsafe {
        let p = &*p;
        if *p.record != 0x8000_0004 || GetCurrentThreadId() != THREAD.load(Relaxed) {
            return 0;
        }
        if ON.load(Relaxed) {
            let at = *(p.context.add(0xF8) as *const usize);
            let (base, end) = (BASE.load(Relaxed), END.load(Relaxed));
            let kind = if (base..end).contains(&at) {
                let kind = kind(at as *const u8);
                if kind == 12 {
                    call(at, base);
                }
                let span = (at - base) >> 4;
                if span < SPANS {
                    (*ALL.0.get())[span] += 1;
                    if FLOATS.contains(&kind) {
                        (*FLOAT.0.get())[span] += 1;
                    }
                }
                kind
            } else {
                14
            };
            COUNT[kind].fetch_add(1, Relaxed);
            SO_FAR[0].fetch_add(1, Relaxed);
            if FLOATS.contains(&kind) {
                SO_FAR[1].fetch_add(1, Relaxed);
            }
            *(p.context.add(0x44) as *mut u32) |= 0x100;
        }
        -1
    }
}

pub fn begin() {
    unsafe {
        let base = GetModuleHandleW(std::ptr::null());
        let header = base.add(*(base.add(0x3C) as *const u32) as usize);
        BASE.store(base as usize, Relaxed);
        END.store(base as usize + *(header.add(0x50) as *const u32) as usize, Relaxed);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        HANDLER.store(AddVectoredExceptionHandler(1, step), Relaxed);
        (*ALL.0.get()).fill(0);
        (*FLOAT.0.get()).fill(0);
        (*CALLED.0.get()).fill((0, 0, 0));
        COUNT.iter().chain(&SO_FAR).for_each(|c| c.store(0, Relaxed));
        ON.store(true, Ordering::SeqCst);
        std::arch::asm!("pushfq", "or qword ptr [rsp], 0x100", "popfq", "nop");
    }
}

/// Instructions since [`begin`], and the float ones among them.
#[allow(dead_code)]
pub fn so_far() -> [u64; 2] {
    [SO_FAR[0].load(Relaxed), SO_FAR[1].load(Relaxed)]
}

/// Millions of instructions since [`begin`], and the KB of code they were in.
#[allow(dead_code)]
pub fn sum() -> (f64, usize) {
    stop();
    let used = unsafe { (*ALL.0.get()).iter().filter(|n| **n > 0).count() };
    (COUNT.iter().map(|c| c.load(Relaxed)).sum::<u64>() as f64 / 1e6, used * 16 / 1024)
}

fn stop() {
    ON.store(false, Ordering::SeqCst);
    unsafe { std::arch::asm!("nop", "nop") };
    unsafe { RemoveVectoredExceptionHandler(HANDLER.load(Relaxed)) };
}

#[allow(dead_code)]
pub fn end() {
    stop();
    let count = |k: usize| COUNT[k].load(Relaxed);
    let all: u64 = (0..KINDS.len()).map(count).sum();
    println!("  one frame, instruction by instruction: {:.2} million", all as f64 / 1e6);
    for (k, name) in KINDS.iter().enumerate() {
        println!("    {name}: {:.0} thousand, {:.1} of 100", count(k) as f64 / 1e3, count(k) as f64 / all as f64 * 100.0);
    }
    let (spans, floats) = unsafe { (&*ALL.0.get(), &*FLOAT.0.get()) };
    let mut used: Vec<u32> = spans.iter().copied().filter(|n| *n > 0).collect();
    used.sort_unstable_by(|a, b| b.cmp(a));
    let inside: u64 = used.iter().map(|n| *n as u64).sum();
    let mut sum = 0u64;
    let most = used.iter().position(|n| {
        sum += *n as u64;
        sum * 10 >= inside * 9
    });
    println!("    code touched: {} KB, nine tenths of the work in {} KB", used.len() * 16 / 1024, most.unwrap_or(0) * 16 / 1024);

    // Whose code it was.
    let mut names = Names::new();
    let mut crates: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut functions: HashMap<String, (u64, u64)> = HashMap::new();
    let mut pieces: HashMap<String, Vec<u32>> = HashMap::new();
    let mut name_at = |within: usize| names.at(BASE.load(Relaxed) + within);
    let mut callers: HashMap<String, HashMap<String, u32>> = HashMap::new();
    for (from, to, n) in unsafe { &*CALLED.0.get() }.iter().filter(|c| c.2 > 0) {
        *callers.entry(name_at(*to as usize)).or_default().entry(name_at(*from as usize)).or_default() += n;
    }
    for (i, n) in spans.iter().enumerate().filter(|s| *s.1 > 0) {
        let name = name_at(i * 16 + 8);
        pieces.entry(name.clone()).or_default().push(*n);
        for f in [crates.entry(whose(&name)).or_default(), functions.entry(name).or_default()] {
            f.0 += *n as u64;
            f.1 += floats[i] as u64;
        }
    }
    let mut crates: Vec<_> = crates.into_iter().collect();
    crates.sort_by_key(|c| std::cmp::Reverse(c.1.0));
    for (name, (n, f)) in crates.iter().take(24) {
        println!("    {name}: {:.0} thousand, of it float {:.0}", *n as f64 / 1e3, *f as f64 / 1e3);
    }
    let mut functions: Vec<_> = functions.into_iter().collect();
    functions.sort_by_key(|c| std::cmp::Reverse(c.1.0));
    for (name, (n, f)) in functions.iter().take(400) {
        let short: String = name.chars().take(400).collect();
        println!("      {:.0} ({:.0}) {short}", *n as f64 / 1e3, *f as f64 / 1e3);
    }
    // How often each piece of a function ran tells what its loops go through.
    println!("    the dearest of the game's own rules, every 16 bytes of them with how often it ran:");
    let own = |name: &&(String, (u64, u64))| !whose(&name.0).starts_with("oc_amiga") && whose(&name.0).starts_with("oc_");
    for (name, _) in functions.iter().filter(own).take(6) {
        let ran = pieces.get(name).into_iter().flatten().map(|n| n.to_string()).collect::<Vec<_>>();
        println!("      {name:.120}: {}", ran.join(" "));
    }
    println!("    who calls the first of these, and how often:");
    for (name, _) in functions.iter().take(40) {
        let Some(from) = callers.get(name) else { continue };
        let mut from: Vec<_> = from.iter().collect();
        from.sort_by_key(|c| std::cmp::Reverse(*c.1));
        println!("      {:.100}", name);
        for (who, n) in from.iter().take(8) {
            println!("        {n} from {who:.120}");
        }
    }
}

/// The names of functions by address, from the .pdb beside the program.
pub(crate) struct Names {
    process: *mut c_void,
    symbol: Box<Symbol>,
}
impl Names {
    pub(crate) fn new() -> Names {
        let symbol = Box::new(Symbol {
            size: 88,
            kind: 0,
            reserved: [0; 2],
            index: 0,
            length: 0,
            module: 0,
            flags: 0,
            value: 0,
            address: 0,
            register: 0,
            scope: 0,
            tag: 0,
            name_len: 0,
            max: 1999,
            name: [0; 2000],
        });
        let process = unsafe { GetCurrentProcess() };
        unsafe { SymInitialize(process, std::ptr::null(), 1) };
        Names { process, symbol }
    }
    pub(crate) fn at(&mut self, address: usize) -> String {
        let mut off = 0;
        if unsafe { SymFromAddr(self.process, address as u64, &mut off, &mut *self.symbol) } != 0 {
            String::from_utf8_lossy(&self.symbol.name[..(self.symbol.name_len as usize).min(1999)]).into_owned()
        } else {
            "?".into()
        }
    }
}

/// The first crate of the game in the name, or else the first other one known.
fn whose(name: &str) -> String {
    let at = |s: &str| name.find(s);
    if let Some(i) = at("oc_") {
        let end = name[i + 3..].find(|c: char| !c.is_ascii_lowercase()).map_or(name.len(), |e| i + 3 + e);
        return name[i..end].into();
    }
    let known = [
        "opencity_bevy",
        "bevy_ecs",
        "bevy_transform",
        "bevy_camera",
        "bevy_mesh",
        "bevy_asset",
        "bevy_app",
        "bevy_time",
        "bevy_input",
        "bevy_image",
        "bevy_window",
    ];
    let other = ["bevy", "glam", "hashbrown", "libm", "serde", "tracing", "alloc", "core", "std"];
    known.iter().chain(&other).find(|k| at(k).is_some()).map_or_else(|| "system and other".into(), |k| k.to_string())
}
