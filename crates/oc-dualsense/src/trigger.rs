//! The adaptive trigger effects, as the 11 bytes the pad reads for one trigger.
//!
//! Mode bytes and parameters follow the factories in the DualSense trigger generator of Nielk1's gist (ExtendInput, MIT); the place of
//! the bytes in the report is in `report.rs`. Read from the sources, not yet felt on a real pad: see `docs/DUALSENSE.md`.

/// One effect of one trigger. Out-of-range numbers are clamped, never refused: a bad number must not stop a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trigger {
    /// The trigger is loose: nothing pushes back.
    #[default]
    Off,
    /// Pushes back from `zone` on (0 to 9, the trigger's length in tenths), with `strength` 1 to 8.
    Feedback { zone: u8, strength: u8 },
    /// A click at the point of a gun: pushes back from `start` (2 to 7) to `end` (start + 1 to 8), with `strength` 1 to 8.
    Weapon { start: u8, end: u8, strength: u8 },
    /// Buzzes from `zone` on, at `amplitude` 1 to 8, `frequency` hertz (0 is still).
    Vibration { zone: u8, amplitude: u8, frequency: u8 },
}

pub const MODE_OFF: u8 = 0x05;
pub const MODE_FEEDBACK: u8 = 0x21;
pub const MODE_WEAPON: u8 = 0x25;
pub const MODE_VIBRATION: u8 = 0x26;

/// Three bits per zone from `zone` to the end, the same value in each: what the factories of zones do.
fn zones_from(zone: u8, value: u8) -> (u16, u32) {
    let (mut active, mut packed) = (0u16, 0u32);
    for i in zone..10 {
        active |= 1 << i;
        packed |= (value as u32) << (3 * i as u32);
    }
    (active, packed)
}

/// The bytes of one trigger, starting with its mode.
pub fn bytes(t: &Trigger) -> [u8; 11] {
    let mut b = [0u8; 11];
    match *t {
        Trigger::Off => b[0] = MODE_OFF,
        Trigger::Feedback { zone, strength } => {
            let (active, forces) = zones_from(zone.min(9), strength.clamp(1, 8) - 1);
            b[0] = MODE_FEEDBACK;
            b[1..3].copy_from_slice(&active.to_le_bytes());
            b[3..7].copy_from_slice(&forces.to_le_bytes());
        }
        Trigger::Weapon { start, end, strength } => {
            let start = start.clamp(2, 7);
            let end = end.clamp(start + 1, 8);
            let zones = (1u16 << start) | (1u16 << end);
            b[0] = MODE_WEAPON;
            b[1..3].copy_from_slice(&zones.to_le_bytes());
            b[3] = strength.clamp(1, 8) - 1;
        }
        Trigger::Vibration { zone, amplitude, frequency } => {
            let (active, strengths) = zones_from(zone.min(9), amplitude.clamp(1, 8) - 1);
            b[0] = MODE_VIBRATION;
            b[1..3].copy_from_slice(&active.to_le_bytes());
            b[3..7].copy_from_slice(&strengths.to_le_bytes());
            b[9] = frequency;
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_the_off_mode_and_nothing_else() {
        assert_eq!(bytes(&Trigger::Off), [0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn feedback_from_zone_three_on_with_strength_four() {
        // Zones 3..=9 are active (bits 3 to 9: 0x03f8), each at strength 4 - 1 = 3 in its own three bits.
        let forces: u32 = (3..10).map(|i| 3u32 << (3 * i)).sum();
        let mut want = [0x21, 0xf8, 0x03, 0, 0, 0, 0, 0, 0, 0, 0];
        want[3..7].copy_from_slice(&forces.to_le_bytes());
        assert_eq!(bytes(&Trigger::Feedback { zone: 3, strength: 4 }), want);
    }

    #[test]
    fn weapon_clicks_between_two_zones_with_strength_in_byte_three() {
        // Zones 3 and 7: bits 3 and 7, 0x0088; strength 5 is written as 4.
        assert_eq!(bytes(&Trigger::Weapon { start: 3, end: 7, strength: 5 }), [0x25, 0x88, 0x00, 4, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn vibration_carries_its_frequency_in_byte_nine() {
        let b = bytes(&Trigger::Vibration { zone: 0, amplitude: 8, frequency: 30 });
        // Zones 0..=9 all active (0x03ff), each at amplitude 8 - 1 = 7.
        let strengths: u32 = (0..10).map(|i| 7u32 << (3 * i)).sum();
        assert_eq!(&b[..3], &[0x26, 0xff, 0x03]);
        assert_eq!(&b[3..7], &strengths.to_le_bytes());
        assert_eq!(&b[7..9], &[0, 0]);
        assert_eq!(b[9], 30);
    }

    #[test]
    fn numbers_out_of_range_are_clamped_not_refused() {
        assert_eq!(bytes(&Trigger::Feedback { zone: 42, strength: 0 })[0], MODE_FEEDBACK);
        let w = bytes(&Trigger::Weapon { start: 0, end: 0, strength: 99 });
        assert_eq!((w[1], w[2], w[3]), (0x0c, 0x00, 7));
    }
}
