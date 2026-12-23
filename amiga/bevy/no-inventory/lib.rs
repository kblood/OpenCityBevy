//! The names of `inventory` that `bevy_reflect` uses, over a list that is always empty. See `Cargo.toml`.
#![no_std]
#![allow(non_camel_case_types)]

use core::marker::PhantomData;

#[macro_export]
macro_rules! collect {
    ($t:ty) => {};
}

#[macro_export]
macro_rules! submit {
    ($($t:tt)*) => {};
}

mod list {
    use super::PhantomData;

    /// `iter::<T>` is a value to go through.
    pub enum List<T: 'static> {
        iter,
        #[doc(hidden)]
        _Of(PhantomData<T>),
    }
}
pub use list::List::iter;

impl<T: 'static> IntoIterator for list::List<T> {
    type Item = &'static T;
    type IntoIter = core::iter::Empty<&'static T>;
    fn into_iter(self) -> Self::IntoIter {
        core::iter::empty()
    }
}
