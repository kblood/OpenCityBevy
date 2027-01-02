//! The fine haptics on the pad's own audio device: the two voice coils of the grips, which a DualSense has as its 3rd and 4th output
//! channels (its speaker is the 1st and 2nd, and they are never written). Only a device whose name has "DualSense" and which has at
//! least four output channels is used; without one, or without four channels at 48 kHz, nothing is opened and nothing happens.
//!
//! The pure parts ([`pick`], [`fill`]) are what the tests run, with a fake list of devices and a fake buffer. [`Fine::open`] is the
//! only place that opens a device, and no test calls it.

use crate::haptic::{Mix, RATE, Voices};
use cpal::{
    BufferSize, SampleFormat, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
};

/// What the pad's audio device is called, in its name (Windows shows "Wireless Controller" or "DualSense" depending on the driver).
pub const PAD_NAME: &str = "DualSense";
/// The first channel the voice coils use, counted from 0: channels 2 and 3 of the device, which are the 3rd and 4th.
const COILS: usize = 2;

/// The index of the pad's audio device in a list of `(name, output channels)`: the first whose name has [`PAD_NAME`] and which has at
/// least four channels. Any other device is never the pad's.
pub fn pick(devices: &[(String, u16)]) -> Option<usize> {
    devices.iter().position(|(name, channels)| name.contains(PAD_NAME) && *channels as usize >= COILS + 2)
}

/// Writes the two voice coils into channels 3 and 4 of an interleaved buffer with `channels` samples a frame. Channels 1 and 2 (the
/// pad's speaker) and any other channel stay silent, and a device with fewer than four channels gets nothing at all.
pub fn fill(voices: &mut Voices, mix: &Mix, channels: usize, out: &mut [f32], coils: &mut Vec<[f32; 2]>) {
    out.iter_mut().for_each(|s| *s = 0.0);
    if channels < COILS + 2 {
        return;
    }
    let frames = out.len() / channels;
    coils.resize(frames, [0.0; 2]);
    voices.render(mix, coils);
    for (frame, [left, right]) in out.chunks_exact_mut(channels).zip(coils.iter()) {
        frame[COILS] = *left;
        frame[COILS + 1] = *right;
    }
}

/// The pad's fine haptics, playing on the pad's own audio device in a thread of its own. Set the mix with [`Fine::set`] every frame.
pub struct Fine {
    mix: Arc<Mutex<Mix>>,
    playing: Arc<AtomicBool>,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Fine {
    /// Looks for the pad's audio device and plays on it. Never fails and never blocks: without the device, nothing plays.
    pub fn open() -> Fine {
        let mix = Arc::new(Mutex::new(Mix::default()));
        let playing = Arc::new(AtomicBool::new(false));
        let (stop, wait) = mpsc::channel();
        let (shared, flag) = (mix.clone(), playing.clone());
        let thread = thread::Builder::new().name("dualsense-fine".into()).spawn(move || run(shared, flag, wait)).ok();
        Fine { mix, playing, stop: Some(stop), thread }
    }

    /// Whether the pad's audio device is playing the coils now.
    pub fn playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    /// A stand-in that plays nothing and opens no device: for tests, and for a game that has no pad to write to.
    pub fn silent() -> Fine {
        Fine { mix: Arc::new(Mutex::new(Mix::default())), playing: Arc::new(AtomicBool::new(false)), stop: None, thread: None }
    }

    /// The mix for the coils from now on. Never waits for the device.
    pub fn set(&self, mix: Mix) {
        if let Ok(mut m) = self.mix.try_lock() {
            *m = mix;
        }
    }
}

impl Drop for Fine {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(mix: Arc<Mutex<Mix>>, playing: Arc<AtomicBool>, wait: Receiver<()>) {
    let Some(stream) = start(mix, &playing) else {
        return;
    };
    // Until the game lets go of it: a closed channel ends the wait as well.
    let _ = wait.recv();
    drop(stream);
    playing.store(false, Ordering::Relaxed);
}

/// Opens the pad's device and starts the coils, if there is one with four channels that takes 32-bit floats at 48 kHz.
fn start(mix: Arc<Mutex<Mix>>, playing: &AtomicBool) -> Option<cpal::Stream> {
    let host = cpal::default_host();
    let devices: Vec<cpal::Device> = host.output_devices().ok()?.collect();
    let named: Vec<(String, u16)> = devices
        .iter()
        .map(|d| {
            let name = d.description().map(|x| x.name().to_owned()).unwrap_or_default();
            let channels = d.supported_output_configs().ok().and_then(|ranges| ranges.map(|r| r.channels()).max()).unwrap_or(0);
            (name, channels)
        })
        .collect();
    let device = devices.get(pick(&named)?)?;
    let range = device.supported_output_configs().ok()?.find(|r| {
        r.channels() as usize >= COILS + 2
            && r.sample_format() == SampleFormat::F32
            && r.min_sample_rate() <= RATE as u32
            && r.max_sample_rate() >= RATE as u32
    })?;
    let channels = range.channels() as usize;
    let config = StreamConfig { channels: range.channels(), sample_rate: RATE as u32, buffer_size: BufferSize::Default };
    let mut voices = Voices::new();
    let mut coils = Vec::new();
    let stream = device
        .build_output_stream(
            &config,
            move |out: &mut [f32], _| {
                let now = mix.try_lock().map(|m| *m).unwrap_or_default();
                fill(&mut voices, &now, channels, out, &mut coils);
            },
            |_| {},
            None,
        )
        .ok()?;
    stream.play().ok()?;
    playing.store(true, Ordering::Relaxed);
    Some(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Mix {
        Mix { engine: 0.8, revs: 0.6, ..Mix::default() }
    }

    #[test]
    fn only_the_pads_own_device_with_four_channels_is_picked() {
        let list = |items: &[(&str, u16)]| items.iter().map(|(n, c)| (n.to_string(), *c)).collect::<Vec<_>>();
        let devices = list(&[("Speakers (Realtek)", 8), ("Headphones", 2), ("DualSense Wireless Controller", 4)]);
        assert_eq!(pick(&devices), Some(2));
        assert_eq!(pick(&list(&[("DualSense", 2), ("Speakers", 8)])), None, "a stereo DualSense is not the coils");
        assert_eq!(pick(&list(&[("Speakers", 8)])), None, "no pad, nothing opened");
    }

    #[test]
    fn the_coils_take_channels_three_and_four_and_nothing_else_sounds() {
        let mut voices = Voices::new();
        let mut coils = Vec::new();
        let mut out = vec![9.0f32; 4 * 64];
        fill(&mut voices, &engine(), 4, &mut out, &mut coils);
        for frame in out.chunks_exact(4) {
            assert_eq!((frame[0], frame[1]), (0.0, 0.0), "the pad's speaker is never written");
        }
        assert!(out.chunks_exact(4).any(|f| f[2] != 0.0 && f[3] != 0.0), "the coils do sound");
        assert!(out.chunks_exact(4).any(|f| f[2] != f[3]), "two coils, not one copy");
    }

    #[test]
    fn a_device_with_fewer_than_four_channels_gets_silence() {
        let mut voices = Voices::new();
        let mut coils = Vec::new();
        let mut out = vec![9.0f32; 2 * 32];
        fill(&mut voices, &engine(), 2, &mut out, &mut coils);
        assert!(out.iter().all(|s| *s == 0.0));
        assert!(coils.is_empty(), "nothing was rendered at all");
    }

    #[test]
    fn a_still_pad_writes_silence_on_its_coils_too() {
        let mut voices = Voices::new();
        let mut coils = Vec::new();
        let mut out = vec![1.0f32; 4 * 16];
        fill(&mut voices, &Mix::default(), 4, &mut out, &mut coils);
        assert!(out.iter().all(|s| *s == 0.0));
    }
}
