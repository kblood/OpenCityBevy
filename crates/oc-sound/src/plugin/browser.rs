//! In a browser the page takes the finished mix, and decodes the files. Bevy's own way hands over some 40 ms at a time and only when the
//! last piece has ended: a picture that takes longer would be heard. Here the page says after every picture how much it wants, and that
//! is more when the pictures come slowly.

use super::{CityMix, MixSource, Output, Studio, send};
use crate::desk::RATE;
use bevy::audio::{AudioLoader, Decodable};
use bevy::prelude::*;
use oc_contract::Phase;
use oc_platform::page;

#[derive(Resource)]
struct Heard(MixSource);

pub fn plug(app: &mut App) {
    app.init_asset_loader::<AudioLoader>()
        .add_systems(Startup, open)
        .add_systems(Update, hear.after(send).in_set(Phase::Show).run_if(resource_exists::<Heard>));
}

fn open(mut commands: Commands, mut studio: ResMut<Studio>, server: Res<AssetServer>) {
    let mix = CityMix::default();
    commands.insert_resource(Heard(mix.decoder()));
    commands.insert_resource(Output(mix.0));
    studio.bank.open(&server);
}

/// Before the first click no page may make a sound. The mix goes on all the same, or everything since the start would be heard at once.
fn hear(mut heard: ResMut<Heard>, time: Res<Time<Real>>, mut wave: Local<Vec<f32>>) {
    let wanted = page::sound_wanted();
    let frames = wanted.unwrap_or((time.delta_secs().min(0.25) * RATE as f32) as u32) as usize;
    wave.clear();
    wave.extend(heard.0.by_ref().take(frames * 2));
    if wanted.is_some() && frames > 0 {
        page::sound(&wave);
    }
}
