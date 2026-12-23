//! What somebody has before them who drives, rides, sails or flies: steering wheels, dials with needles, dashboards and mirrors. All
//! of it is coloured triangles, made once and shared by vehicles of the same kind; the game puts them where a vehicle needs them.
//!
//! As everywhere x is to the LEFT, y up and z ahead: whoever looks at it looks along z, and a turn about z by a positive angle goes
//! with the clock. Sizes are metres.

mod dash;
mod dial;
mod grips;
mod kit;
mod wheel;

pub use dash::{Dash, mirror};
pub use dial::{DIAL_TURNS, Face, dial, needle, pod, row};
pub use grips::{BAR_DIALS, BAR_DIPS, HELM_DIALS, PANEL_TOP, YOKE_DIPS, bar, panel, post, stick, yoke};
pub use kit::{Parts, Triangle, shade};
pub use wheel::{Rim, wheel};

/// Vehicles of one kind share all of this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    /// Most cars.
    Family,
    Sport,
    /// Older ones: thin rims, chrome and a strip of wood.
    Classic,
    /// Vans, lorries and the bus.
    Work,
    Army,
}

/// The colours of a dashboard.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    /// The upper side, the edge towards the driver, what is below it, and the strip between them.
    pub top: u32,
    pub lip: u32,
    pub low: u32,
    pub trim: u32,
}

impl Style {
    pub const ALL: [Style; 5] = [Style::Family, Style::Sport, Style::Classic, Style::Work, Style::Army];

    pub fn tone(self) -> Tone {
        match self {
            Style::Family => Tone { top: 0x67655f, lip: 0xa09d95, low: 0xb8ab92, trim: 0xd8d6d0 },
            Style::Sport => Tone { top: 0x4e4d50, lip: 0x858487, low: 0x615f63, trim: 0xc8402f },
            Style::Classic => Tone { top: 0x78614f, lip: 0xa58a6e, low: 0x9a7a60, trim: 0xb87a40 },
            Style::Work => Tone { top: 0x6e6f6e, lip: 0xa3a4a3, low: 0x8b8c8b, trim: 0x505152 },
            Style::Army => Tone { top: 0x646a49, lip: 0x8f966c, low: 0x787f58, trim: 0x4e533a },
        }
    }

    pub fn rim(self) -> Rim {
        match self {
            Style::Family => Rim::Family,
            Style::Sport => Rim::Sport,
            Style::Classic => Rim::Classic,
            Style::Work | Style::Army => Rim::Work,
        }
    }
}

#[cfg(test)]
mod tests;
