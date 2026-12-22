//! The upper side of a car as a floor: how high it is along its middle, for people who climb on it.

use crate::cut::Vertex;

const N: usize = 24;
/// Nothing on a car is a step lower than this.
const LOW: f32 = 0.6;

/// Heights over the road from the rear end to the front end, in equal pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    heights: [f32; N],
    long: f32,
}
impl Default for Profile {
    fn default() -> Profile {
        Profile { heights: [LOW; N], long: 1.0 }
    }
}

impl Profile {
    /// Measured on the triangles of the body: `z` is where it begins and ends, `width` how wide it is.
    pub fn of(vertices: &[Vertex], z: [f32; 2], width: f32) -> Profile {
        let mut heights = [0.0f32; N];
        let long = (z[1] - z[0]).max(0.1);
        let piece = long / N as f32;
        for t in vertices.chunks_exact(3) {
            let [a, b, c] = [&t[0], &t[1], &t[2]];
            let (low, high) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2]));
            let area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
            if area.abs() < 1e-6 {
                continue;
            }
            let first = ((low - z[0]) / piece - 0.5).ceil().max(0.0) as usize;
            for (i, height) in heights.iter_mut().enumerate().skip(first) {
                let at = z[0] + (i as f32 + 0.5) * piece;
                if at > high {
                    break;
                }
                for x in [0.013, 0.24 * width] {
                    let u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (at - a[2])) / area;
                    let v = ((b[0] - a[0]) * (at - a[2]) - (x - a[0]) * (b[2] - a[2])) / area;
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                        *height = height.max(a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]));
                    }
                }
            }
        }
        Profile { heights: heights.map(|h| h.max(LOW)), long }
    }

    /// How high it is `z` metres before the middle of the car.
    pub fn at(&self, z: f32) -> f32 {
        let x = ((z / self.long + 0.5) * N as f32 - 0.5).clamp(0.0, (N - 1) as f32);
        let i = (x as usize).min(N - 2);
        self.heights[i] + (self.heights[i + 1] - self.heights[i]) * (x - i as f32)
    }

    /// For feet at this height that are inside the car at `z`: the nearest place where they stand on it, as before the
    /// windscreen of a van.
    pub fn back(&self, feet: f32, z: f32) -> Option<f32> {
        let place = |i: usize| ((i as f32 + 0.5) / N as f32 - 0.5) * self.long;
        let free = (0..N).filter(|i| self.heights[*i] < feet + 0.15).map(place);
        free.min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs())).filter(|p| (p - z).abs() < 0.6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cut::tests::saloon;

    #[test]
    fn a_saloon_is_climbed_from_the_bonnet_to_the_roof_and_down_the_other_end() {
        let roof = Profile::of(&saloon().0, [-2.2, 2.2], 1.8);
        for (z, high) in [(2.0, 0.87), (0.0, 1.4), (-0.5, 1.4), (-1.0, 1.2), (-2.0, 0.96)] {
            assert!((roof.at(z) - high).abs() < 0.05, "{z}: {}", roof.at(z));
        }
        assert!((roof.at(9.0) - roof.at(2.2)).abs() < 1e-3);
        // Somebody who walks up the windscreen has a slope before them, no step.
        let steps = (0..440).map(|i| roof.at(i as f32 * 0.01 - 2.2) - roof.at(i as f32 * 0.01 - 2.19));
        assert!(steps.fold(0.0f32, |a, s| a.max(s.abs())) < 0.015);
        assert_eq!(roof.back(0.0, 0.5), None, "from the street there is no way in");
    }

    #[test]
    fn the_cabin_of_a_van_is_a_wall_for_who_stands_on_its_bonnet() {
        let mut roof = Profile { heights: [2.1; N], long: 4.8 };
        roof.heights[19..].fill(1.0);
        let back = roof.back(1.0, 1.3).unwrap();
        assert!((1.4..1.6).contains(&back) && roof.at(back) < 1.15, "{back}");
        assert_eq!(roof.back(1.0, -1.0), None);
    }
}
