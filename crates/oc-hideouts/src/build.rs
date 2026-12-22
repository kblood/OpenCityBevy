//! What a hideout is built of: plain boxes. Core draws them with the city's material and makes the solid ones solid.

use glam::Vec3;

/// The same as the economy's `Block`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB.
    pub colour: u32,
    /// False only for paint on the ground.
    pub solid: bool,
}
