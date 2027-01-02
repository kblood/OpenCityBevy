//! What the game asks of the machine: files, a clock, threads, arguments. The names are those of the standard library, so whoever
//! uses it writes `use oc_platform::fs` instead of `use std::fs` and nothing else.
//!
//! - **On a desktop** these *are* the standard library's own, passed on. Nothing is added and nothing costs anything.
//! - **In a browser** (`wasm32-unknown-unknown`, where the standard library's own fail) files are in memory ([`store`]), the clock is the
//!   browser's, and a thread's work is done at once by whoever starts it.
//!
//! Another machine without a full standard library gets a module of its own beside `web`, with the same names. The crate depends on
//! nothing of the game, and on Bevy's tasks only with the feature `task`.

#[cfg(any(test, target_arch = "wasm32"))]
pub mod store;

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::{env, fs, page, process, thread, time};

#[cfg(not(target_arch = "wasm32"))]
pub use std::{env, process, thread, time};

/// Whether work can go on beside the game. Where it cannot, whoever starts a thread that waits for the starter waits for ever, and so
/// does whoever stands still until something is finished: ask again in the next frame.
pub const THREADS: bool = cfg!(not(target_arch = "wasm32"));

#[cfg(not(target_arch = "wasm32"))]
pub mod fs {
    pub use std::fs::*;

    /// Whether there is a folder of this name. (`Path::is_dir` asks the standard library, which sees nothing in a browser.)
    pub fn is_dir(path: impl AsRef<std::path::Path>) -> bool {
        path.as_ref().is_dir()
    }

    /// What became of the last file written under this name, once it is known. Here whoever wrote it knows already.
    pub fn kept(_: impl AsRef<std::path::Path>) -> Option<std::io::Result<()>> {
        Some(Ok(()))
    }
}

/// Whether the machine has taken full screen from the game since this was last asked. Only a browser does that.
pub fn shrunk() -> bool {
    #[cfg(target_arch = "wasm32")]
    return page::shrunk();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Whether there is a file or folder of this name; as `Path::exists`, on every machine.
pub fn exists(path: impl AsRef<std::path::Path>) -> bool {
    fs::exists(path).unwrap_or(false)
}

/// Work that is done beside the game and waited for later.
#[cfg(feature = "task")]
pub mod task {
    #[cfg(not(target_arch = "wasm32"))]
    pub use bevy_tasks::Task;
    use bevy_tasks::block_on;

    #[cfg(not(target_arch = "wasm32"))]
    pub fn begin<T: Send + 'static>(work: impl Future<Output = T> + Send + 'static) -> Task<T> {
        bevy_tasks::AsyncComputeTaskPool::get().spawn(work)
    }

    /// Stands still until the work is done.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait<T>(work: Task<T>) -> T {
        block_on(work)
    }

    /// The result of the work, once it is done; `None` while it is not. It never waits.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn ready<T>(work: &mut Task<T>) -> Option<T> {
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match std::pin::Pin::new(work).poll(&mut cx) {
            std::task::Poll::Ready(value) => Some(value),
            std::task::Poll::Pending => None,
        }
    }

    /// With one thread nobody could do the work while the game waits for it, so it is done when it begins.
    #[cfg(target_arch = "wasm32")]
    pub struct Task<T>(Option<T>);

    #[cfg(target_arch = "wasm32")]
    pub fn begin<T>(work: impl Future<Output = T>) -> Task<T> {
        Task(Some(block_on(work)))
    }

    #[cfg(target_arch = "wasm32")]
    pub fn wait<T>(work: Task<T>) -> T {
        work.0.expect("the work was taken already")
    }

    /// On wasm the work is done at once, so it is ready when it is first asked for.
    #[cfg(target_arch = "wasm32")]
    pub fn ready<T>(work: &mut Task<T>) -> Option<T> {
        work.0.take()
    }
}
