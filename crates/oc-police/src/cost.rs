//! Only for measuring, never for the game: how long each system of the tactics takes.

use bevy::ecs::system::{Adapt, IntoAdapterSystem, RunSystemError, System, SystemIn, SystemInput};
use std::{collections::BTreeMap, sync::Mutex, time::Instant};

/// Sum and most, in microseconds, and how often.
pub type Costs = BTreeMap<&'static str, (f64, f64, u32)>;
static COSTS: Mutex<Costs> = Mutex::new(BTreeMap::new());

pub fn add(name: &'static str, micros: f64) {
    let mut all = COSTS.lock().unwrap();
    let c = all.entry(name).or_default();
    *c = (c.0 + micros, c.1.max(micros), c.2 + 1);
}
pub fn take() -> Costs {
    std::mem::take(&mut *COSTS.lock().unwrap())
}

pub struct Timed(&'static str);
impl<S: System> Adapt<S> for Timed {
    type In = S::In;
    type Out = S::Out;
    fn adapt(
        &mut self,
        input: <Self::In as SystemInput>::Inner<'_>,
        run: impl FnOnce(SystemIn<'_, S>) -> Result<S::Out, RunSystemError>,
    ) -> Result<Self::Out, RunSystemError> {
        let begin = Instant::now();
        let out = run(input);
        add(self.0, begin.elapsed().as_secs_f64() * 1e6);
        out
    }
}
pub const fn timed<S>(name: &'static str, system: S) -> IntoAdapterSystem<Timed, S> {
    IntoAdapterSystem::new(Timed(name), system)
}
