//! How the C runtime copies memory on Windows. From 8 kB to 1.5 MB it leaves that to one instruction, `rep movsb`, where the processor
//! says that it is quick at it. AMD's Zen 3 and 4 say so and are not, when the two places lie unluckily in their pages
//! (<https://sourceware.org/bugzilla/show_bug.cgi?id=30994>), and into memory for the graphics card that may be what holds a picture up
//! for 50 to 180 ms (docs/COSTS.md, "Windows"). The runtime's other way, 32 bytes at a time, has no such places.

/// The runtime's own note of what this processor is good at, and the bit in it for that instruction (`isa_availability.h`). Only a program
/// that carries its runtime has it in reach, as ours does (`.cargo/config.toml`). The runtime sets it before `main` and never again.
#[cfg(all(windows, target_env = "msvc", target_arch = "x86_64", target_feature = "crt-static"))]
mod runtime {
    use std::sync::atomic::{AtomicI32, Ordering};

    unsafe extern "C" {
        static mut __favor: i32;
    }
    const FAST_STRINGS: i32 = 1 << 1;

    fn note() -> &'static AtomicI32 {
        // SAFETY: it is an `int` of the C runtime that lives as long as the program, and Rust reaches it only here.
        unsafe { AtomicI32::from_ptr(&raw mut __favor) }
    }
    pub fn by_instruction() -> bool {
        note().load(Ordering::Relaxed) & FAST_STRINGS != 0
    }
    pub fn never() {
        note().fetch_and(!FAST_STRINGS, Ordering::Relaxed);
    }
}

#[cfg(not(all(windows, target_env = "msvc", target_arch = "x86_64", target_feature = "crt-static")))]
mod runtime {
    pub fn by_instruction() -> bool {
        false
    }
    pub fn never() {}
}

/// Whether a large copy goes by that instruction, as far as it is known.
pub fn by_instruction() -> bool {
    runtime::by_instruction()
}

/// To be called first of all. `--copies runtime` leaves it as the runtime has it, to compare the two.
pub fn settle(how: Option<&str>) {
    if how != Some("runtime") {
        runtime::never();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_copies_are_whole_either_way() {
        let from: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
        for how in [Some("runtime"), None] {
            settle(how);
            for shift in [0, 1, 16, 63] {
                let mut to = vec![0; from.len()];
                to[shift..].copy_from_slice(&from[..from.len() - shift]);
                assert!(to[shift..] == from[..from.len() - shift]);
            }
        }
        assert!(!by_instruction());
    }
}
