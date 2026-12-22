use real::{ecs as bevy_ecs, prelude::*};

/// A picture laid flat on the screen: what a back end copies to the window at the end of a frame.
#[derive(Component, Clone, Debug, Default)]
pub struct Sprite {
    pub image: Handle<Image>,
    pub custom_size: Option<Vec2>,
}
impl Sprite {
    pub fn from_image(image: Handle<Image>) -> Self {
        Self { image, custom_size: None }
    }
}
