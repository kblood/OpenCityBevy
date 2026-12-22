//! Filling up and paying for it, and the can.

/// Litres a second from the hose. A lorry's tank gets more, or it would take all day.
const FLOW: f32 = 6.5;
/// The longest that a whole tank takes, in seconds.
const LONGEST: f32 = 14.0;
/// Less than this is not worth taking the hose for.
pub const WORTH: f32 = 1.0;

/// What a can holds, what a full one costs, and how long it takes to pour.
pub const CAN: f32 = 10.0;
pub const CAN_COSTS: i64 = 12;
pub const POURS: f32 = 3.0;

/// The hose is in a tank.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Filling {
    pub cents: i64,
    pub litres: f32,
}
impl Filling {
    /// In whole dollars, rounded up.
    pub fn costs(&self) -> i64 {
        // A hair less than a cent does not make another dollar.
        (f64::from(self.litres) * self.cents as f64 / 100.0 - 1e-3).ceil().max(0.0) as i64
    }
    /// So much runs in now, into a tank of `full` litres with room for `room`. The player never owes more than they have.
    pub fn runs(&mut self, full: f32, room: f32, cash: i64, dt: f32) -> f32 {
        let pays = (cash.max(0) * 100) as f32 / self.cents.max(1) as f32 - self.litres;
        let more = (FLOW.max(full / LONGEST) * dt).min(room).min(pays).max(0.0);
        self.litres += more;
        more
    }
}

/// `$0.58`
pub fn a_litre(cents: i64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}
