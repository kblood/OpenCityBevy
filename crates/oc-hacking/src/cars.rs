//! A moving car brought to a stand: the brakes come on and it slows to a stop in a few seconds, and then its driver gets out and looks
//! at the engine. Nothing jumps; the speed falls with the time.

/// Seconds from the brakes coming on to a stand.
pub const BRAKE: f32 = 6.0;
/// How long a car must stand still before its driver is out.
pub const STILL: f32 = 1.0;

/// The speed, in metres a second, `t` seconds after the brakes come on from `v0`.
pub fn speed_after(v0: f32, t: f32) -> f32 {
    v0.max(0.0) * (1.0 - t.max(0.0) / BRAKE).clamp(0.0, 1.0)
}

/// Whether the driver has got out, after the car has stood still for `still_for` seconds.
pub fn driver_out(speed: f32, still_for: f32) -> bool {
    speed <= 0.1 && still_for >= STILL
}
