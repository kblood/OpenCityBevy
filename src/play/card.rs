//! What the graphics card itself takes for a picture, by its own clock. `frames` measures all of a frame, the game's work and the
//! waiting too, and that goes up and down by more than what a line in a shader costs.

use crate::smoke;
use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{
        RenderApp,
        diagnostic::RenderDiagnosticsPlugin,
        render_resource::PollType,
        renderer::{RenderDevice, RenderQueue},
    },
};
use oc_platform::time::Instant;
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

/// Whether the card may be a picture behind (the step `ahead`).
pub static AHEAD: AtomicBool = AtomicBool::new(false);

type Waits = Box<dyn FnOnce(&RenderDevice) + Send + Sync>;

/// Waits until the card has drawn this picture, so that `frames` sees what it takes. With [`AHEAD`] only until it has drawn the one
/// before, as in a window: card and processor then work side by side, and a frame takes as long as the slower of them.
pub fn wait(device: Res<RenderDevice>, queue: Res<RenderQueue>, mut before: Local<Option<Waits>>) {
    if !AHEAD.load(Ordering::Relaxed) {
        *before = None;
        return smoke::wait_for_gpu(device);
    }
    // Nothing more to draw, only a mark behind all of this picture.
    let mark = queue.submit([]);
    let this = move |device: &RenderDevice| _ = device.poll(PollType::Wait { submission_index: Some(mark), timeout: None });
    if let Some(before) = before.replace(Box::new(this)) {
        before(&device);
    }
}

/// Only in a run whose script has the step `card`: asking costs a little too. Every `frames` then tells this as well.
#[derive(Resource, Default)]
pub struct Card {
    counts: bool,
    /// Milliseconds of every picture, by pass, and when the last of them came.
    passes: BTreeMap<String, (Option<Instant>, Vec<f32>)>,
}

impl Card {
    pub fn begin(&mut self) {
        self.passes.clear();
        self.counts = true;
    }

    fn add(&mut self, pass: &str, at: Instant, ms: f32) {
        let row = self.passes.entry(pass.to_string()).or_default();
        if row.0.replace(at) != Some(at) {
            row.1.push(ms);
        }
    }

    /// Ends the counting, and what came out: the sum of all passes, and each that takes more than a hundredth.
    pub fn stop(&mut self, name: &str) -> String {
        self.counts = false;
        let rows: Vec<(String, f32, f32)> = std::mem::take(&mut self.passes)
            .into_iter()
            .filter_map(|(pass, (_, mut all))| {
                // The first ones still belong to what was before.
                all.drain(..all.len().min(10));
                all.sort_by(f32::total_cmp);
                let half = *all.get(all.len() / 2)?;
                Some((pass, all.iter().sum::<f32>() / all.len() as f32, half))
            })
            .collect();
        if rows.is_empty() {
            return format!("CARD {name}: its clock cannot be read");
        }
        let (mean, half) = rows.iter().fold((0.0, 0.0), |sum, r| (sum.0 + r.1, sum.1 + r.2));
        let each: Vec<String> = rows.iter().filter(|r| r.1 > 0.01).map(|(pass, mean, _)| format!("{pass} {mean:.3}")).collect();
        format!("CARD {name}: mean {mean:.3} ms, median {half:.3}; {}", each.join(", "))
    }
}

/// The name of a pass, of what Bevy calls `render/main_opaque_pass_3d/elapsed_gpu`. One inside another is part of that one.
fn pass(path: &str) -> Option<&str> {
    path.strip_prefix("render/")?.strip_suffix("/elapsed_gpu").filter(|name| !name.contains('/'))
}

fn count(store: Res<DiagnosticsStore>, mut card: ResMut<Card>) {
    if !card.counts {
        return;
    }
    for row in store.iter() {
        if let (Some(name), Some(last)) = (pass(row.path().as_str()), row.measurement()) {
            // Two cameras have a pass of the same name each.
            let all = row.measurements().filter(|m| m.time == last.time);
            card.add(name, last.time, all.map(|m| m.value as f32).sum());
        }
    }
}

/// Asks the card for the time of every pass, if there is one.
pub fn add(app: &mut App) {
    if app.get_sub_app(RenderApp).is_some() {
        app.init_resource::<Card>().add_plugins(RenderDiagnosticsPlugin).add_systems(Last, count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_pass_is_counted_once_a_picture() {
        let (mut card, start) = (Card::default(), Instant::now());
        assert_eq!(card.stop("none"), "CARD none: its clock cannot be read");
        card.begin();
        for i in 0..40 {
            let at = start + Duration::from_millis(i);
            // The first ten are left out. The card's answer stays in the store until the next one comes.
            let ms = if i < 10 { 9.0 } else { 0.5 };
            card.add("main_opaque_pass_3d", at, ms);
            card.add("main_opaque_pass_3d", at, ms);
            card.add("upscaling", at, 0.004);
        }
        assert_eq!(card.passes["main_opaque_pass_3d"].1.len(), 40);
        assert_eq!(card.stop("street"), "CARD street: mean 0.504 ms, median 0.504; main_opaque_pass_3d 0.500");
        assert!(card.passes.is_empty() && !card.counts);
    }

    #[test]
    fn only_the_cards_own_clock_is_read() {
        assert_eq!(pass("render/main_opaque_pass_3d/elapsed_gpu"), Some("main_opaque_pass_3d"));
        assert!(pass("render/main_opaque_pass_3d/elapsed_cpu").is_none() && pass("fps").is_none());
        assert!(pass("render/prepass/first/elapsed_gpu").is_none());
    }
}
