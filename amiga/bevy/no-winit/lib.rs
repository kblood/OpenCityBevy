//! The names of `winit` the game mentions. There is never a window, so nothing here is ever called.

pub mod dpi {
    pub struct PhysicalSize(pub u32, pub u32);
    impl PhysicalSize {
        pub fn new(wide: u32, high: u32) -> Self {
            Self(wide, high)
        }
    }
}

pub mod window {
    pub struct Icon;
    impl Icon {
        pub fn from_rgba(_: Vec<u8>, _: u32, _: u32) -> Result<Self, ()> {
            Ok(Self)
        }
    }
    pub struct Window;
    impl Window {
        pub fn scale_factor(&self) -> f64 {
            1.0
        }
        pub fn set_window_icon(&self, _: Option<Icon>) {}
    }
}

pub mod platform {
    pub mod windows {
        use crate::{dpi::PhysicalSize, window::*};
        pub trait IconExtWindows: Sized {
            fn from_resource(_: u16, _: Option<PhysicalSize>) -> Result<Self, ()> {
                Err(())
            }
        }
        impl IconExtWindows for Icon {}
        pub trait WindowExtWindows {
            fn set_taskbar_icon(&self, _: Option<Icon>) {}
        }
        impl WindowExtWindows for Window {}
    }
}
