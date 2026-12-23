//! What the heap of an Amiga program would take from the system, worked out on a PC: `amiga`'s heap keeps small blocks in lists by
//! size and never gives them back, so a list stays as long as it was at its longest. Only with the feature `spans`.
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering::Relaxed},
};

const LARGEST: usize = 32768;
const CLASSES: usize = 8 + 9 * 4;
/// Bytes asked for in small blocks, and in large ones, which go back at once.
static ASKED: AtomicUsize = AtomicUsize::new(0);
static LARGE: AtomicUsize = AtomicUsize::new(0);

/// One way to do it: the largest block that comes from the lists, and whether a longer free block is cut up before the system is
/// asked for more.
struct Way {
    largest: usize,
    cut: bool,
    free: [usize; CLASSES],
    left: usize,
    piece: usize,
    /// Bytes had from the system in pieces, bytes in larger blocks, the most of both together, and how often the system was asked.
    pieces: usize,
    large: usize,
    most: usize,
    calls: usize,
}
impl Way {
    const fn new(largest: usize, cut: bool) -> Way {
        Way { largest, cut, free: [0; CLASSES], left: 0, piece: 128 << 10, pieces: 0, large: 0, most: 0, calls: 0 }
    }
    fn rest(&mut self, mut left: usize) {
        while left >= 8 {
            let mut c = class(left);
            if class_size(c) > left {
                c -= 1;
            }
            self.free[c] += 1;
            left -= class_size(c);
        }
    }
    fn add(&mut self, size: usize) {
        if size > self.largest {
            self.large += size + 16;
            self.calls += 1;
        } else {
            let c = class(size);
            let longer = if self.cut { (c + 1..CLASSES).find(|d| self.free[*d] > 0) } else { None };
            if self.free[c] > 0 {
                self.free[c] -= 1;
            } else if let Some(d) = longer.filter(|_| self.left < class_size(c)) {
                self.free[d] -= 1;
                self.rest(class_size(d) - class_size(c));
            } else {
                if self.left < class_size(c) {
                    let left = std::mem::take(&mut self.left);
                    self.rest(left);
                    self.left = self.piece - 16;
                    self.pieces += self.piece;
                    self.calls += 1;
                    self.piece = (self.piece * 2).min(2 << 20);
                }
                self.left -= class_size(c);
            }
        }
        self.most = self.most.max(self.pieces + self.large);
    }
    fn gone(&mut self, size: usize) {
        if size > self.largest {
            self.large -= size + 16;
            self.calls += 1;
        } else {
            self.free[class(size)] += 1;
        }
    }
    fn stays(&self, old: usize, new: usize) -> bool {
        old.max(new) <= self.largest && class(old) == class(new)
    }
}
static WAYS: Mutex<[Way; 6]> = Mutex::new([
    Way::new(32768, false),
    Way::new(32768, true),
    Way::new(8192, false),
    Way::new(2048, false),
    Way::new(2048, true),
    Way::new(1024, false),
]);

fn class(size: usize) -> usize {
    if size <= 64 {
        return size.saturating_sub(1) >> 3;
    }
    let top = (size - 1).ilog2() as usize;
    ((top - 6) << 2) + (((size - 1) >> (top - 2)) & 3) + 8
}
fn class_size(c: usize) -> usize {
    if c < 8 { (c + 1) << 3 } else { (5 + ((c - 8) & 3)) << (((c - 8) >> 2) + 4) }
}

fn note(asked: isize, large: isize) {
    ASKED.fetch_add(asked as usize, Relaxed);
    LARGE.fetch_add(large as usize, Relaxed);
}
fn count(size: usize, sign: isize) {
    if size > LARGEST { note(0, size as isize * sign) } else { note(size as isize * sign, 0) }
}
pub fn add(size: usize) {
    count(size, 1);
    WAYS.lock().unwrap().iter_mut().for_each(|w| w.add(size));
}
pub fn gone(size: usize) {
    count(size, -1);
    WAYS.lock().unwrap().iter_mut().for_each(|w| w.gone(size));
}
/// A block of another size: it stays where it is if the size falls into the same list.
pub fn moved(old: usize, new: usize) {
    count(new, 1);
    count(old, -1);
    for w in WAYS.lock().unwrap().iter_mut().filter(|w| !w.stays(old, new)) {
        w.add(new);
        w.gone(old);
    }
}

/// KB asked for, and for every way what it has from the system, the most it ever had, and how often it asked for a block or gave one back.
pub fn tell() -> String {
    // The text asks for memory itself, so the lists must be free again before it is written.
    let ways = WAYS.lock().unwrap().each_ref().map(|w| (w.largest, w.cut, (w.pieces + w.large) >> 10, w.most >> 10, w.calls));
    let told = ways.map(|(largest, cut, now, most, calls)| {
        format!("up to {largest} {}: {now} now, {most} most, {calls} calls", if cut { "cut" } else { "keep" })
    });
    format!("asked {} small, {} large KB; {}", ASKED.load(Relaxed) >> 10, LARGE.load(Relaxed) >> 10, told.join("; "))
}
