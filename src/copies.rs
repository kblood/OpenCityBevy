//! How the C runtime copies memory on Windows. From 8 kB to 1.5 MB it leaves that to one instruction, `rep movsb`, where the processor
//! says that it is quick at it. AMD's Zen 3 and 4 say so and are not, when the two places lie unluckily in their pages
//! (<https://sourceware.org/bugzilla/show_bug.cgi?id=30994>), and into memory for the graphics card that may be what holds a picture up
//! for 50 to 180 ms (docs/COSTS.md, "Windows"). The runtime's other way, 32 bytes at a time, has no such places. On those processors it is
//! told to take that way; on all others nothing is changed.
//!
//! This reaches into the runtime: bit 1 of its variable `__favor`, which `isa_availability.h` calls `__FAVOR_ENFSTRG`. Read for it were
//! Visual C++ 14.39.33519 and 14.29.30133, the sources of `memcpy` and `memset` and the compiled `libcmt.lib` and `libvcruntime.lib`:
//!
//! - Only `__isa_available_init` writes it, once, before `main`: the bit is what `cpuid` says (leaf 7, EBX bit 9), whoever made the processor.
//! - Only `memcpy`, `memmove` with it, and `memset` read it, each time anew, and nothing but this bit. Either way copies the same.
//! - So any thread may copy while it is changed: it sees the old number or the new one, and both are right.
//!
//! A runtime without the variable does not link: "unresolved external symbol `__favor`". One in which the bit is not what `cpuid` says is left
//! alone, and the game says so. One that no longer asks it copies as it likes, as if this file were not there; `blocks try` in a play script
//! shows that.

/// Whether the processor is one of those that say more than they do: `vendor` as leaf 0 of `cpuid` has it in EBX, EDX and ECX, `signature`
/// as leaf 1 has it in EAX. Later ones are not known to have it.
pub fn crawls(vendor: [u32; 3], signature: u32) -> bool {
    let amd = vendor.map(u32::to_le_bytes).as_flattened() == b"AuthenticAMD";
    // Family 25 is Zen 3 and 4. What lies above 15 is in a place of its own.
    let (base, more) = ((signature >> 8) & 15, (signature >> 20) & 255);
    amd && base == 15 && base + more == 25
}

/// Only a program that carries its runtime has the variable in reach, as ours does (`.cargo/config.toml`).
#[cfg(all(windows, target_env = "msvc", target_arch = "x86_64", target_feature = "crt-static"))]
mod runtime {
    use std::{
        arch::x86_64::{__cpuid, __cpuid_count},
        sync::atomic::{AtomicI32, Ordering},
    };

    unsafe extern "C" {
        static mut __favor: i32;
    }
    const FAST_STRINGS: i32 = 1 << 1;

    fn note() -> &'static AtomicI32 {
        // SAFETY: it is an aligned `int` of the C runtime that lives as long as the program, and Rust reaches it only here. The runtime
        // itself writes it only before `main`.
        unsafe { AtomicI32::from_ptr(&raw mut __favor) }
    }
    pub fn by_instruction() -> bool {
        note().load(Ordering::Relaxed) & FAST_STRINGS != 0
    }
    /// Whether the bit still says what the processor says.
    pub fn known() -> bool {
        by_instruction() == (__cpuid(0).eax >= 7 && __cpuid_count(7, 0).ebx & (1 << 9) != 0)
    }
    pub fn crawls() -> bool {
        let who = __cpuid(0);
        super::crawls([who.ebx, who.edx, who.ecx], __cpuid(1).eax)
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
    pub fn known() -> bool {
        true
    }
    pub fn crawls() -> bool {
        false
    }
    pub fn never() {}
}

/// Whether a large copy goes by that instruction, as far as it is known.
pub fn by_instruction() -> bool {
    runtime::by_instruction()
}

/// To be called once, first of all; says what is wrong, if anything. `--copies runtime` leaves it as the runtime has it, and `--copies loop`
/// has every processor do without the instruction, both to compare.
pub fn settle(how: Option<&str>) -> Option<&'static str> {
    if how == Some("runtime") || (how != Some("loop") && !runtime::crawls()) {
        return None;
    }
    if !runtime::known() {
        return Some("the C runtime's __favor does not mean what src/copies.rs takes it for: left alone, large copies may be slow");
    }
    runtime::never();
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_zen_3_and_4_do_without_the_instruction() {
        let name = |name: &[u8; 12]| [0, 4, 8].map(|i| u32::from_le_bytes([name[i], name[i + 1], name[i + 2], name[i + 3]]));
        let (amd, intel) = (name(b"AuthenticAMD"), name(b"GenuineIntel"));
        // Ryzen 7 5700G, Ryzen 9 7950X; Ryzen 7 3700X, Ryzen 9 9950X.
        assert_eq!([0x00A5_0F00, 0x00A6_0F12, 0x0087_0F10, 0x00B4_0F40].map(|s| crawls(amd, s)), [true, true, false, false]);
        assert!(!crawls(intel, 0x0008_06E9) && !crawls(intel, 0x00A5_0F00));
    }

    #[test]
    fn large_copies_are_whole_either_way() {
        let from: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
        for how in ["runtime", "loop"] {
            assert_eq!(settle(Some(how)), None);
            for shift in [0, 1, 16, 63] {
                let mut to = vec![0; from.len()];
                to[shift..].copy_from_slice(&from[..from.len() - shift]);
                assert!(to[shift..] == from[..from.len() - shift]);
            }
        }
        assert!(!by_instruction());
    }
}
