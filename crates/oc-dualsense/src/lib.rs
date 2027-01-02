//! A PS5 DualSense pad, over HID: the adaptive triggers, the fine and the plain rumble, the light bar and the player lights.
//!
//! - [`report`] builds the output report, over USB and over Bluetooth (with its checksum). Pure bytes.
//! - [`trigger`] builds the 11 bytes of one adaptive trigger effect.
//! - [`feel`] says what the pad should do for what the game knows: a gun, the pedals, a heartbeat, the police's light.
//! - [`device`] (feature `hid`, Windows and Linux only) finds the pad and writes to it from a thread of its own.
//! - [`audio`] (feature `audio`) plays the fine haptics on the pad's own audio device, its 3rd and 4th channels only.
//!
//! Nothing here is on the web: the game adds the `hid` feature for native builds only. Without a pad, nothing is written.
//! The layouts and the sources are in `docs/DUALSENSE.md`.

pub mod feel;
pub mod haptic;
pub mod report;
pub mod trigger;

#[cfg(feature = "hid")]
pub mod device;

#[cfg(feature = "audio")]
pub mod audio;

pub use report::Output;
pub use trigger::Trigger;
