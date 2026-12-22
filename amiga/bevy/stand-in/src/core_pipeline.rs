pub mod tonemapping {
    use real::{ecs as bevy_ecs, prelude::*};

    #[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum Tonemapping {
        #[default]
        None,
    }
    #[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum DebandDither {
        #[default]
        Disabled,
    }
}
