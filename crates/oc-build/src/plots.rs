//! The plots for sale: where they lie, how big they are, which way they face, what they cost, and what has to go from the ground
//! before they can be built on. Coordinates are metres, x and z, as in the city export.
//!
//! A plot has a frame of its own. `u` runs to the right as one stands at the road and looks into the plot; `v` runs from the front
//! edge into the plot. The middle of the plot is `(0, 0)`, the front edge is `v = -deep / 2`, and the pavement lies `drive` metres
//! beyond the front edge. The same turn numbers as `oc-city`'s `Lot` are used, so a plot reads the same way as a line of `lots.txt`.

use glam::Vec2;

/// From the front edge of a plot to the front wall of a building: the front band, for garage places and the driveway.
pub const SETBACK: f32 = 8.0;
/// A clear strip beside every building, so that somebody on foot can walk round it.
pub const SIDE: f32 = 3.0;
/// The driveway: half its width, the strip that stays clear from the pavement to the front door.
pub const DRIVE_HALF: f32 = 2.2;
/// The most a plot may lie from a road, from the middle of its front edge to the middle of the nearest lane, in metres.
pub const ROAD_NEAR: f32 = 35.0;
/// The clear ground a plot needs round it, so that nothing of the city stands right against a fence.
pub const MARGIN: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Town {
    PortWren,
    Larkhaven,
}

/// What the streets round a plot are like. It sets the price with the quiet of the road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Downtown,
    Midrise,
    Corridor,
    Suburb,
}

/// Something the city put on the ground, which a bought plot must lose: the lot's name as in `lots.txt` (`"Site"`, `"Plots"`, ...)
/// and its middle. The game clears it when the plot is bought; see `docs/BUILDING.md`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clearing {
    pub kind: &'static str,
    pub x: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Plot {
    pub id: &'static str,
    pub name: &'static str,
    pub town: Town,
    /// The middle of the plot.
    pub x: f32,
    pub z: f32,
    /// Along the front, and from the front to the back.
    pub wide: f32,
    pub deep: f32,
    /// Quarter turns, as `lots.txt`: 0 has the front to -z.
    pub turn: u8,
    /// From the front edge to the pavement, in metres. A car can drive straight in over it.
    pub drive: f32,
    pub zone: Zone,
    /// In pounds of the game's own money, as the other prices of the city.
    pub price: i64,
    pub clears: &'static [Clearing],
    /// Whether the water of a harbour, a lake or the bay lies beside the plot, so that a jetty can stand there.
    pub waterside: bool,
}

impl Plot {
    /// The place `(u, v)` of the frame, in the city's x and z.
    pub fn at(&self, u: f32, v: f32) -> Vec2 {
        let [u, v] = match self.turn % 4 {
            0 => [u, v],
            1 => [v, -u],
            2 => [-u, -v],
            _ => [-v, u],
        };
        Vec2::new(self.x + u, self.z + v)
    }

    /// The plot's own (u, v) of a point in the world: the inverse of `at`.
    pub fn local(&self, p: Vec2) -> [f32; 2] {
        let (dx, dz) = (p.x - self.x, p.y - self.z);
        match self.turn % 4 {
            0 => [dx, dz],
            1 => [-dz, dx],
            2 => [-dx, -dz],
            _ => [dz, -dx],
        }
    }

    /// Least and greatest corner of the plot, as `[x0, z0, x1, z1]`.
    pub fn rect(&self) -> [f32; 4] {
        let (a, b) = if self.turn.is_multiple_of(2) { (self.wide, self.deep) } else { (self.deep, self.wide) };
        [self.x - a / 2.0, self.z - b / 2.0, self.x + a / 2.0, self.z + b / 2.0]
    }

    /// The middle of the front edge: where the driveway meets the plot.
    pub fn front(&self) -> Vec2 {
        self.at(0.0, -self.deep / 2.0)
    }

    /// The pavement in front of the driveway.
    pub fn kerb(&self) -> Vec2 {
        self.at(0.0, -self.deep / 2.0 - self.drive)
    }

    /// Whether the frame point is inside the plot, in the frame's own numbers.
    pub fn holds(&self, u: f32, v: f32) -> bool {
        u.abs() <= self.wide / 2.0 && (-self.deep / 2.0..=self.deep / 2.0).contains(&v)
    }
}

/// The eight plots, as the plan proposes them (`OPENCITY-EJENDOMME.md`, 2.1), before the checks in `city_tests` moved some of them.
pub const PLOTS: [Plot; 8] = [
    Plot {
        id: "fuel-row",
        name: "Fuel Row plot",
        town: Town::PortWren,
        x: -328.0,
        z: -269.0,
        wide: 36.0,
        deep: 30.0,
        turn: 3,
        drive: 0.9,
        zone: Zone::Corridor,
        price: 1800,
        clears: &[Clearing { kind: "Site", x: -328.0, z: -269.0 }],
        waterside: false,
    },
    Plot {
        id: "works-road",
        name: "Works Road plot",
        town: Town::PortWren,
        x: -31.0,
        z: -267.0,
        wide: 40.0,
        deep: 30.0,
        turn: 3,
        drive: 1.3,
        zone: Zone::Corridor,
        price: 1800,
        clears: &[Clearing { kind: "Site", x: -31.0, z: -267.0 }],
        waterside: false,
    },
    Plot {
        id: "cellar-street",
        name: "Cellar Street plot",
        town: Town::PortWren,
        x: 36.0,
        z: 221.0,
        wide: 40.0,
        deep: 30.0,
        turn: 2,
        drive: 6.9,
        zone: Zone::Downtown,
        price: 2500,
        clears: &[Clearing { kind: "Site", x: 36.0, z: 221.0 }],
        waterside: false,
    },
    Plot {
        id: "tide-gardens",
        name: "Tide Gardens plot",
        town: Town::PortWren,
        x: 275.0,
        z: 26.0,
        wide: 34.0,
        deep: 20.0,
        turn: 0,
        drive: 0.0,
        zone: Zone::Downtown,
        price: 2200,
        clears: &[Clearing { kind: "Plots", x: 275.0, z: 26.0 }],
        waterside: false,
    },
    Plot {
        id: "sawgrass-gap",
        name: "Sawgrass Gap plot",
        town: Town::PortWren,
        x: 477.0,
        z: 155.0,
        wide: 22.0,
        deep: 36.0,
        turn: 1,
        drive: 0.0,
        zone: Zone::Downtown,
        price: 2500,
        clears: &[Clearing { kind: "Plots", x: 477.0, z: 155.0 }],
        waterside: false,
    },
    // The plan puts it 46 m from the road, measured from its middle. From its front edge the lane is 9 m away, and it passes every check.
    Plot {
        id: "alder-lane",
        name: "Alder Lane plot",
        town: Town::PortWren,
        x: -255.0,
        z: 235.0,
        wide: 34.0,
        deep: 24.0,
        turn: 0,
        drive: 0.0,
        zone: Zone::Midrise,
        price: 1400,
        clears: &[Clearing { kind: "Plots", x: -255.0, z: 235.0 }],
        waterside: false,
    },
    // The plan puts it 45 m from the road, measured from its middle. From its front edge the lane is 6.5 m away, and it passes.
    Plot {
        id: "lantern-end",
        name: "Lantern End plot",
        town: Town::PortWren,
        x: 320.0,
        z: -226.0,
        wide: 16.0,
        deep: 24.0,
        turn: 2,
        drive: 0.0,
        zone: Zone::Suburb,
        price: 1000,
        clears: &[Clearing { kind: "Plots", x: 320.0, z: -226.0 }],
        waterside: false,
    },
    Plot {
        id: "harrow-point",
        name: "Harrow Point plot",
        town: Town::Larkhaven,
        // Moved 11 m from the plan's (2335, 139): there a road runs 1.6 m from the front, and a car park and three boxes stand inside.
        x: 2340.0,
        z: 148.0,
        wide: 30.0,
        deep: 40.0,
        turn: 1,
        drive: 0.0,
        zone: Zone::Downtown,
        price: 2000,
        clears: &[],
        waterside: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_is_on_the_edge_the_turn_says() {
        let p = PLOTS[0];
        // Turn 3: the front edge faces +x, as `lots.txt` lays it.
        let f = p.front();
        assert!((f.x - (p.x + p.deep / 2.0)).abs() < 1e-4, "{f:?}");
        assert!((f.y - p.z).abs() < 1e-3);
    }

    #[test]
    fn rect_is_the_plot_in_any_turn() {
        for p in PLOTS {
            let [x0, z0, x1, z1] = p.rect();
            assert!(((x1 - x0) * (z1 - z0) - p.wide * p.deep).abs() < 1e-2, "{}", p.id);
            for (u, v) in [(-p.wide / 2.0, -p.deep / 2.0), (p.wide / 2.0, p.deep / 2.0)] {
                let c = p.at(u, v);
                assert!(c.x >= x0 - 1e-3 && c.x <= x1 + 1e-3 && c.y >= z0 - 1e-3 && c.y <= z1 + 1e-3, "{}", p.id);
            }
        }
    }
}

#[cfg(test)]
mod plot_tests {
    use super::*;

    fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
    }

    #[test]
    fn no_two_plots_share_ground() {
        for (i, a) in PLOTS.iter().enumerate() {
            for b in &PLOTS[i + 1..] {
                assert!(!overlap(a.rect(), b.rect()), "{} and {}", a.id, b.id);
            }
        }
    }

    #[test]
    fn ids_and_names_are_unique() {
        for (i, a) in PLOTS.iter().enumerate() {
            for b in &PLOTS[i + 1..] {
                assert_ne!(a.id, b.id);
                assert_ne!(a.name, b.name);
            }
        }
    }

    #[test]
    fn a_quiet_plot_costs_less_than_one_in_the_middle_of_town() {
        let price = |z: Zone| PLOTS.iter().filter(|p| p.zone == z).map(|p| p.price).max();
        assert!(price(Zone::Suburb) < price(Zone::Downtown));
        assert!(PLOTS.iter().all(|p| (1000..=2500).contains(&p.price)), "the plan's range is $1.000 to $2.500");
    }
}
