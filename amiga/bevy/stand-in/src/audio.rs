//! The game mixes all its sound itself, into blocks of numbers. So a back end only has to take the samples of one endless
//! [`Source`] and hand them to the machine, such as AHI on an Amiga.
use core::time::Duration;
use real::{asset as bevy_asset, ecs as bevy_ecs, prelude::*, reflect as bevy_reflect};
use std::{num::NonZero, sync::Arc};

pub type ChannelCount = NonZero<u16>;
pub type SampleRate = NonZero<u32>;

pub trait Source: Iterator<Item = f32> {
    fn current_span_len(&self) -> Option<usize>;
    fn channels(&self) -> ChannelCount;
    fn sample_rate(&self) -> SampleRate;
    fn total_duration(&self) -> Option<Duration>;
}
pub trait Decodable: Send + Sync + 'static {
    type Decoder: Source + Send;
    fn decoder(&self) -> Self::Decoder;
}

/// A sound file as it was read. Its decoder is still to be made; on an Amiga the converter should write plain samples.
#[derive(Asset, TypePath, Clone, Debug)]
pub struct AudioSource {
    pub bytes: Arc<[u8]>,
}
pub struct Silence;
impl Iterator for Silence {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        None
    }
}
impl Source for Silence {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        NonZero::<u16>::MIN
    }
    fn sample_rate(&self) -> SampleRate {
        NonZero::<u32>::MIN
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
impl Decodable for AudioSource {
    type Decoder = Silence;
    fn decoder(&self) -> Silence {
        Silence
    }
}

#[derive(Component, Clone, Debug)]
pub struct AudioPlayer<S: Asset>(pub Handle<S>);
#[derive(Component)]
pub struct AudioSink;

#[derive(Default)]
pub struct AudioPlugin;
impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<AudioSource>();
    }
}
pub trait AddAudioSource {
    fn add_audio_source<S: Asset + Decodable>(&mut self) -> &mut Self;
}
impl AddAudioSource for App {
    fn add_audio_source<S: Asset + Decodable>(&mut self) -> &mut Self {
        self.init_asset::<S>()
    }
}
