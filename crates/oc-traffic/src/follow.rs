//! How a driver keeps speed and distance (the intelligent driver model) and when a lane change pays (MOBIL).

/// The hardest a car brakes.
pub const MAX_BRAKE: f32 = 8.5;
/// Brakes for a line or a bend that is known in time.
pub const SOFT_BRAKE: f32 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Driving {
    /// Seconds to the car in front.
    pub headway: f32,
    /// Metres to it when standing.
    pub gap: f32,
    pub accel: f32,
    pub brake: f32,
}
impl Default for Driving {
    fn default() -> Driving {
        Driving { headway: 1.05, gap: 1.8, accel: 2.2, brake: 3.2 }
    }
}
impl Driving {
    pub fn free(&self, speed: f32, limit: f32) -> f32 {
        (self.accel * (1.0 - (speed / limit.max(0.1)).powi(4))).max(-3.0)
    }
    /// The acceleration behind something `gap` metres ahead that moves at `lead`.
    pub fn follow(&self, speed: f32, limit: f32, gap: f32, lead: f32) -> f32 {
        let closing = speed * (speed - lead) / (2.0 * (self.accel * self.brake).sqrt());
        let wish = self.gap + (speed * self.headway + closing).max(0.0);
        let near = wish / gap.max(0.05);
        (self.free(speed, limit) - self.accel * near * near).clamp(-MAX_BRAKE, self.accel)
    }
}

/// The acceleration that keeps a car able to be at `speed_there` after `distance` metres.
pub fn slow_for(speed: f32, distance: f32, speed_there: f32, brake: f32, dt: f32) -> f32 {
    let allowed = (speed_there * speed_there + 2.0 * brake * distance.max(0.0)).sqrt();
    ((allowed - speed) / dt.max(1e-3)).max(-MAX_BRAKE)
}

/// What a lane change would do, as accelerations.
#[derive(Clone, Copy, Debug)]
pub struct Change {
    pub mine_now: f32,
    pub mine_there: f32,
    /// The car that would be behind, before and after.
    pub theirs_now: f32,
    pub theirs_there: f32,
}
impl Change {
    /// `None` when it is not safe; otherwise how much it is worth over the threshold.
    pub fn worth(&self, politeness: f32) -> Option<f32> {
        const SAFE: f32 = -3.4;
        const THRESHOLD: f32 = 0.24;
        if self.theirs_there < SAFE || self.mine_there < SAFE {
            return None;
        }
        let gain = self.mine_there - self.mine_now + politeness * (self.theirs_there - self.theirs_now);
        (gain > THRESHOLD).then_some(gain - THRESHOLD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_stops_behind_a_standing_one_and_never_touches_it() {
        let d = Driving::default();
        let (mut gap, mut speed) = (120.0f32, 14.0f32);
        for _ in 0..600 {
            speed = (speed + d.follow(speed, 14.0, gap, 0.0) * 0.05).max(0.0);
            gap -= speed * 0.05;
            assert!(gap > 1.2);
        }
        assert!(speed < 0.05 && gap < 3.0, "{gap} m at {speed} m/s");
    }

    #[test]
    fn a_lane_change_must_pay_and_be_safe() {
        let good = Change { mine_now: -1.0, mine_there: 1.5, theirs_now: 0.5, theirs_there: 0.2 };
        assert!(good.worth(0.3).is_some());
        assert!(Change { theirs_there: -4.0, ..good }.worth(0.3).is_none());
        assert!(Change { mine_there: -0.9, ..good }.worth(0.3).is_none());
    }
}
