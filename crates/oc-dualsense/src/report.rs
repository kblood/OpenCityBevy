//! The output report that drives a DualSense: motors, triggers, light bar and player lights. Pure: bytes in, bytes out.
//!
//! The layout comes from the kernel's `hid-playstation.c` (GPL: read for the offsets, no code copied) and from SDL's
//! `SDL_hidapi_ps5.c` (zlib), which agree on them. Everything after the first byte(s) is one block of 47 bytes, the "common"
//! block: its offsets are the same over USB and Bluetooth, only the place of the block in the report differs.
//! See `docs/DUALSENSE.md` for the table and the sources.

use crate::trigger::{self, Trigger};

/// The USB report: id 0x02, then the common block. SDL sends 48 bytes; the kernel sends 63. Every field we use is below 48.
pub const USB_LEN: usize = 48;
/// The Bluetooth report: id 0x31, a sequence byte, the tag 0x10, the common block, 24 reserved bytes and a CRC32.
pub const BT_LEN: usize = 78;
pub const USB_ID: u8 = 0x02;
pub const BT_ID: u8 = 0x31;
/// The tag that the Bluetooth report must carry in its third byte.
pub const BT_TAG: u8 = 0x10;
/// The first byte of the CRC: the HID header of a Bluetooth output report, which is part of the sum.
pub const BT_CRC_SEED: u8 = 0xA2;

// Offsets inside the common block (47 bytes), as the kernel's `dualsense_output_report_common` has them.
const FLAGS0: usize = 0;
const FLAGS1: usize = 1;
const MOTOR_WEAK: usize = 2;
const MOTOR_STRONG: usize = 3;
const RIGHT_TRIGGER: usize = 10;
const LEFT_TRIGGER: usize = 21;
const PLAYERS: usize = 43;
const LIGHT_RGB: usize = 44;
const COMMON_LEN: usize = 47;

// Bits of the two flag bytes. The first two are the kernel's names; the trigger bits are not in the kernel and are unverified.
const FLAG0_RUMBLE: u8 = 0x01;
const FLAG0_NO_AUDIO_HAPTICS: u8 = 0x02;
const FLAG0_RIGHT_TRIGGER: u8 = 0x04;
const FLAG0_LEFT_TRIGGER: u8 = 0x08;
const FLAG1_LIGHT: u8 = 0x04;
const FLAG1_RELEASE_LEDS: u8 = 0x08;
const FLAG1_PLAYERS: u8 = 0x10;

/// What the pad should do now. A value is sent whole: the writer compares two of them and sends only a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Output {
    /// The weak motor (right, high pitch) and the strong one (left, low), 0 to 255.
    pub weak: u8,
    pub strong: u8,
    pub right: Trigger,
    pub left: Trigger,
    /// The light bar's colour, red, green and blue; `None` hands the light bar back to the pad, which shows its own.
    pub light: Option<[u8; 3]>,
    /// The five player lights, bit 0 the outermost. 0b00100 is the middle one, as player 1 has it. `None`: the pad's own.
    pub players: Option<u8>,
}

/// The colour and the lights a pad has as it is handed out: blue, with the middle light lit (player 1).
pub const NORMAL_LIGHT: [u8; 3] = [0, 0, 255];
pub const NORMAL_PLAYERS: u8 = 0b00100;

impl Output {
    /// Motors off, triggers loose, and the lights back with the pad: what it must be left with, at exit, in pause and when the
    /// settings want nothing from it.
    pub const REST: Output = Output { weak: 0, strong: 0, right: Trigger::Off, left: Trigger::Off, light: None, players: None };
}

impl Default for Output {
    fn default() -> Output {
        Output::REST
    }
}

/// Writes the common block at `at` in `report`: the block's byte 0 is `report[at]`.
fn common(report: &mut [u8], at: usize, o: &Output) {
    let c = &mut report[at..at + COMMON_LEN];
    let mut flags0 = FLAG0_RUMBLE | FLAG0_NO_AUDIO_HAPTICS;
    if o.right != Trigger::Off {
        flags0 |= FLAG0_RIGHT_TRIGGER;
    }
    if o.left != Trigger::Off {
        flags0 |= FLAG0_LEFT_TRIGGER;
    }
    c[FLAGS0] = flags0;
    // Lights we do not give back to the pad, or hand them back with a release: the pad then shows its own state.
    c[FLAGS1] = match (o.light, o.players) {
        (None, None) => FLAG1_RELEASE_LEDS,
        (light, players) => {
            (if light.is_some() { FLAG1_LIGHT } else { 0 }) | (if players.is_some() { FLAG1_PLAYERS } else { 0 })
        }
    };
    c[MOTOR_WEAK] = o.weak;
    c[MOTOR_STRONG] = o.strong;
    // A trigger that is Off is written too, so that it goes loose as soon as the effect is taken away.
    c[RIGHT_TRIGGER..RIGHT_TRIGGER + 11].copy_from_slice(&trigger::bytes(&o.right));
    c[LEFT_TRIGGER..LEFT_TRIGGER + 11].copy_from_slice(&trigger::bytes(&o.left));
    if let Some(players) = o.players {
        c[PLAYERS] = players & 0x1f;
    }
    if let Some(light) = o.light {
        c[LIGHT_RGB..LIGHT_RGB + 3].copy_from_slice(&light);
    }
}

/// The USB report for `o`.
pub fn usb(o: &Output) -> [u8; USB_LEN] {
    let mut r = [0u8; USB_LEN];
    r[0] = USB_ID;
    common(&mut r, 1, o);
    r
}

/// The Bluetooth report for `o`, with sequence number `seq` (0 to 15, counted up by the caller) and its CRC32 at the end.
pub fn bluetooth(o: &Output, seq: u8) -> [u8; BT_LEN] {
    let mut r = [0u8; BT_LEN];
    r[0] = BT_ID;
    r[1] = (seq & 0x0f) << 4;
    r[2] = BT_TAG;
    common(&mut r, 3, o);
    let crc = crc32_seeded(BT_CRC_SEED, &r[..BT_LEN - 4]);
    r[BT_LEN - 4..].copy_from_slice(&crc.to_le_bytes());
    r
}

/// The standard CRC-32 (zlib, reflected 0xEDB88320) of `seed` followed by `data`.
pub fn crc32_seeded(seed: u8, data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in std::iter::once(&seed).chain(data) {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crc_is_the_standard_one() {
        // The check value of CRC-32 is for "123456789"; with no seed byte it is the plain CRC.
        let mut crc = !0u32;
        for &b in b"123456789" {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        assert_eq!(!crc, 0xCBF4_3926);
        // The seed byte is hashed first, before the data: "1" after seed 0xA2 is the plain CRC of the two bytes 0xA2 and '1'.
        let mut two = !0u32;
        for &b in &[0xA2u8, b'1'] {
            two ^= b as u32;
            for _ in 0..8 {
                two = if two & 1 != 0 { (two >> 1) ^ 0xEDB8_8320 } else { two >> 1 };
            }
        }
        assert_eq!(crc32_seeded(0xA2, b"1"), !two);
    }

    #[test]
    fn resting_usb_report_has_blue_and_the_middle_light_and_nothing_else() {
        let r = usb(&Output::REST);
        let mut want = [0u8; USB_LEN];
        want[0] = 0x02;
        want[1] = 0x03; // rumble path and no audio haptics; no trigger bits, as both triggers are Off
        want[2] = 0x08; // the lights go back to the pad
        want[1 + RIGHT_TRIGGER] = 0x05;
        want[1 + LEFT_TRIGGER] = 0x05;
        assert_eq!(r, want);
    }

    #[test]
    fn motors_and_trigger_bits_land_where_the_kernel_puts_them() {
        let o = Output {
            weak: 200,
            strong: 90,
            right: Trigger::Weapon { start: 3, end: 7, strength: 5 },
            left: Trigger::Off,
            light: Some([10, 20, 30]),
            players: Some(0b11111),
        };
        let r = usb(&o);
        assert_eq!(r[1], 0x07); // the right trigger bit is set, the left is not
        assert_eq!((r[3], r[4]), (200, 90));
        assert_eq!(&r[1 + RIGHT_TRIGGER..1 + RIGHT_TRIGGER + 4], &[0x25, 0x88, 0x00, 4]);
        assert_eq!(r[1 + LEFT_TRIGGER], 0x05);
        assert_eq!(&r[45..48], &[10, 20, 30]);
        assert_eq!(r[44], 0x1f);
    }

    #[test]
    fn a_bluetooth_report_has_its_header_tag_sequence_and_a_crc_that_checks() {
        let o = Output { weak: 1, strong: 2, light: Some(NORMAL_LIGHT), players: Some(NORMAL_PLAYERS), ..Output::REST };
        let r = bluetooth(&o, 0x0b);
        assert_eq!(&r[..3], &[0x31, 0xb0, 0x10]);
        // The body is the same common block, three bytes further on.
        assert_eq!((r[3 + MOTOR_WEAK], r[3 + MOTOR_STRONG]), (1, 2));
        assert_eq!(r[3 + PLAYERS], 0b00100);
        // The checksum: the seed 0xA2 and the first 74 bytes, stored little-endian in the last four.
        let want = crc32_seeded(0xA2, &r[..74]);
        assert_eq!(&r[74..], &want.to_le_bytes());
    }

    #[test]
    fn the_bluetooth_sequence_wraps_at_sixteen() {
        assert_eq!(bluetooth(&Output::REST, 16)[1], 0x00);
        assert_eq!(bluetooth(&Output::REST, 15)[1], 0xf0);
    }
}
