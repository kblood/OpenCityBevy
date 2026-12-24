//! The browser's side. The page (`web/boot.js`) puts an object `opencity` beside the game's own before it starts; that is all the game
//! knows of it.

use crate::store::{Store, name};
use std::sync::{Mutex, MutexGuard, PoisonError};

static STORE: Mutex<Store> = Mutex::new(Store::new());

fn store() -> MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the player keeps lies under this folder. It goes to the browser's storage too.
const KEPT: &str = "save";
/// What is written into this folder is for the player's own use, outside the game: the browser hands it over as a download.
const GIVEN: &str = "/pictures/";

/// What the page does for the game, and what it tells it.
pub mod page {
    use super::{KEPT, store};
    use wasm_bindgen::{JsCast, prelude::wasm_bindgen};

    #[wasm_bindgen]
    extern "C" {
        /// The packs as pairs of a folder and the bytes, once.
        #[wasm_bindgen(js_namespace = opencity, js_name = takePacks)]
        fn take_packs() -> js_sys::Array;
        /// Writes one of the player's files into the browser's storage; without bytes it is taken out.
        #[wasm_bindgen(js_namespace = opencity)]
        pub(super) fn keep(name: &str, bytes: Option<&[u8]>);
        /// What became of that: nothing while the browser is at it, no text if it is stored, otherwise why it is not.
        #[wasm_bindgen(js_namespace = opencity)]
        pub(super) fn kept(name: &str) -> Option<String>;
        /// Gives the player a file as a download.
        #[wasm_bindgen(js_namespace = opencity)]
        pub(super) fn give(name: &str, bytes: &[u8]);
        /// The game's arguments.
        #[wasm_bindgen(js_namespace = opencity)]
        pub(super) fn arguments() -> Vec<String>;
        /// A variable of the environment, if the page has set it.
        #[wasm_bindgen(js_namespace = opencity)]
        pub(super) fn variable(name: &str) -> Option<String>;
        /// The game cannot go on, and why.
        #[wasm_bindgen(js_namespace = opencity)]
        pub fn stopped(why: &str);
        /// The player has left the game.
        #[wasm_bindgen(js_namespace = opencity)]
        pub fn left();
        /// The game draws for itself from now on.
        #[wasm_bindgen(js_namespace = opencity)]
        pub fn drawing();
        /// How far the loading is, 0 to 1.
        #[wasm_bindgen(js_namespace = opencity)]
        pub fn loading(part: f32);
        /// Whether the page still has shaders built. What the game asks for meanwhile would be built twice, and everything waits for it.
        #[wasm_bindgen(js_namespace = opencity)]
        pub fn building() -> bool;
        /// Whether the browser itself has left full screen since this was last asked, for example with its own Escape.
        #[wasm_bindgen(js_namespace = opencity)]
        pub fn shrunk() -> bool;
        /// How many frames of sound the page wants now, at 48 kHz; nothing while nobody can hear it.
        #[wasm_bindgen(js_namespace = opencity, js_name = soundWanted)]
        pub fn sound_wanted() -> Option<u32>;
        /// The next of them, left and right in turn.
        #[wasm_bindgen(js_namespace = opencity)]
        pub fn sound(wave: &[f32]);
        /// The samples of a sound file (the channels in turn), how many channels and which rate; or nothing.
        #[wasm_bindgen(js_namespace = opencity, js_name = decode)]
        async fn decode_there(bytes: &js_sys::Uint8Array) -> wasm_bindgen::JsValue;
        /// Comes back when the browser has done what it had to, to each in turn.
        #[wasm_bindgen(js_namespace = opencity)]
        async fn rest();
    }

    pub struct Wave {
        pub samples: Vec<f32>,
        pub channels: usize,
        pub rate: u32,
    }

    /// Decodes a sound file beside the game. `done` gets nothing if the browser does not know the format.
    pub fn decode(bytes: impl AsRef<[u8]>, done: impl FnOnce(Option<Wave>) + 'static) {
        let bytes = js_sys::Uint8Array::from(bytes.as_ref());
        wasm_bindgen_futures::spawn_local(async move {
            let answer = decode_there(&bytes).await.dyn_into::<js_sys::Array>().ok();
            done(answer.map(|a| {
                let number = |i| a.get(i).as_f64().unwrap_or_default() as u32;
                Wave { samples: js_sys::Float32Array::new(&a.get(0)).to_vec(), channels: number(1) as usize, rate: number(2) }
            }));
        });
    }

    /// Does this between two pictures.
    pub fn later(work: impl FnOnce() + 'static) {
        wasm_bindgen_futures::spawn_local(async move {
            rest().await;
            work();
        });
    }

    /// Takes over all files the page has fetched. To be called before anything is read.
    pub fn unpack() -> Result<usize, String> {
        let (packs, mut files) = (take_packs(), 0);
        for pack in packs.iter() {
            let pack: js_sys::Array = pack.unchecked_into();
            let (under, bytes) = (pack.get(0).as_string().unwrap_or_default(), js_sys::Uint8Array::new(&pack.get(1)));
            files += store().unpack(&under, bytes.to_vec()).map_err(|e| format!("{under}: {e}"))?;
        }
        Ok(files)
    }

    /// One file, if it is there.
    pub fn file(path: &std::path::Path) -> Option<Vec<u8>> {
        store().get(&super::name(path)).map(<[u8]>::to_vec)
    }

    /// Lets go of a folder that is not needed again.
    pub fn forget(folder: &std::path::Path) {
        let folder = super::name(folder);
        if !folder.starts_with(KEPT) {
            store().forget(&folder);
        }
    }
}

pub mod fs {
    use super::*;
    use std::{
        cell::Cell,
        ffi::OsString,
        io::{Cursor, Error, ErrorKind, Read, Result, Seek, SeekFrom, Write},
        path::{Path, PathBuf},
    };

    fn missing() -> Error {
        Error::new(ErrorKind::NotFound, "there is no such file")
    }
    /// The browser stores a file whole or not at all, so one that is only to take another's place later is not worth storing.
    fn mirror(name: &str, bytes: Option<&[u8]>) {
        if !name.starts_with(KEPT) || [".tmp", ".part", ".new"].iter().any(|end| name.ends_with(end)) {
            return;
        }
        match (name.split_once(GIVEN), bytes) {
            (Some((_, file)), Some(bytes)) => page::give(file, bytes),
            (Some(_), None) => {}
            (None, bytes) => page::keep(name, bytes),
        }
    }

    /// What became of the last file written under this name, once it is known: the game goes on while the browser stores it.
    pub fn kept(path: impl AsRef<Path>) -> Option<Result<()>> {
        let end = page::kept(&name(path.as_ref()))?;
        Some(if end.is_empty() { Ok(()) } else { Err(Error::other(end)) })
    }

    pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        page::file(path.as_ref()).ok_or_else(missing)
    }
    pub fn read_to_string(path: impl AsRef<Path>) -> Result<String> {
        String::from_utf8(read(path)?).map_err(|e| Error::new(ErrorKind::InvalidData, e))
    }
    pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> Result<()> {
        let name = name(path.as_ref());
        mirror(&name, Some(bytes.as_ref()));
        store().put(&name, bytes.as_ref().to_vec());
        Ok(())
    }
    pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
        let bytes = read(&from)?;
        write(to, bytes)?;
        remove_file(from)
    }
    pub fn remove_file(path: impl AsRef<Path>) -> Result<()> {
        let name = name(path.as_ref());
        mirror(&name, None);
        if store().remove(&name) { Ok(()) } else { Err(missing()) }
    }
    /// A folder is there when something is in it.
    pub fn create_dir_all(_: impl AsRef<Path>) -> Result<()> {
        Ok(())
    }
    pub fn exists(path: impl AsRef<Path>) -> Result<bool> {
        let (store, name) = (store(), name(path.as_ref()));
        Ok(store.get(&name).is_some() || store.is_dir(&name))
    }
    pub fn is_dir(path: impl AsRef<Path>) -> bool {
        store().is_dir(&name(path.as_ref()))
    }

    pub struct Metadata(u64);
    impl Metadata {
        pub fn len(&self) -> u64 {
            self.0
        }
    }
    pub fn metadata(path: impl AsRef<Path>) -> Result<Metadata> {
        store().get(&name(path.as_ref())).map(|b| Metadata(b.len() as u64)).ok_or_else(missing)
    }

    pub struct DirEntry(PathBuf);
    impl DirEntry {
        pub fn path(&self) -> PathBuf {
            self.0.clone()
        }
        pub fn file_name(&self) -> OsString {
            self.0.file_name().unwrap_or_default().into()
        }
    }
    pub fn read_dir(folder: impl AsRef<Path>) -> Result<impl Iterator<Item = Result<DirEntry>>> {
        let folder = folder.as_ref();
        let names = store().list(&name(folder));
        if names.is_empty() {
            return Err(missing());
        }
        let entries: Vec<_> = names.into_iter().map(|n| Ok(DirEntry(folder.join(n)))).collect();
        Ok(entries.into_iter())
    }

    /// One that is written is kept when it is let go.
    pub struct File {
        at: Option<PathBuf>,
        bytes: Cursor<Vec<u8>>,
        /// There is something in it that is not kept yet.
        fresh: Cell<bool>,
    }
    impl File {
        pub fn open(path: impl AsRef<Path>) -> Result<File> {
            Ok(File { at: None, bytes: Cursor::new(read(path)?), fresh: Cell::new(false) })
        }
        pub fn create(path: impl AsRef<Path>) -> Result<File> {
            Ok(File { at: Some(path.as_ref().into()), bytes: Cursor::default(), fresh: Cell::new(true) })
        }
        pub fn sync_all(&self) -> Result<()> {
            let fresh = self.fresh.replace(false);
            self.at.as_ref().filter(|_| fresh).map_or(Ok(()), |at| write(at, self.bytes.get_ref()))
        }
    }
    impl Drop for File {
        fn drop(&mut self) {
            let _ = self.sync_all();
        }
    }
    impl Read for File {
        fn read(&mut self, to: &mut [u8]) -> Result<usize> {
            self.bytes.read(to)
        }
    }
    impl Write for File {
        fn write(&mut self, from: &[u8]) -> Result<usize> {
            self.fresh.set(true);
            self.bytes.write(from)
        }
        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }
    impl Seek for File {
        fn seek(&mut self, to: SeekFrom) -> Result<u64> {
            self.bytes.seek(to)
        }
    }
}

pub mod time {
    pub use std::time::Duration;
    pub use web_time::{Instant, SystemTime, UNIX_EPOCH};
}

/// There is one thread. Whoever starts another does its work first.
pub mod thread {
    pub use std::thread::Result;
    use std::{io, time::Duration};

    pub struct JoinHandle<T>(T);
    pub type ScopedJoinHandle<T> = JoinHandle<T>;
    impl<T> JoinHandle<T> {
        pub fn is_finished(&self) -> bool {
            true
        }
        pub fn join(self) -> Result<T> {
            Ok(self.0)
        }
    }

    pub fn spawn<T>(work: impl FnOnce() -> T) -> JoinHandle<T> {
        JoinHandle(work())
    }

    pub struct Scope;
    impl Scope {
        pub fn spawn<T>(&self, work: impl FnOnce() -> T) -> ScopedJoinHandle<T> {
            JoinHandle(work())
        }
    }
    pub fn scope<T>(work: impl FnOnce(&Scope) -> T) -> T {
        work(&Scope)
    }

    #[derive(Default)]
    pub struct Builder;
    impl Builder {
        pub fn new() -> Builder {
            Builder
        }
        pub fn name(self, _: String) -> Builder {
            self
        }
        pub fn spawn<T>(self, work: impl FnOnce() -> T) -> io::Result<JoinHandle<T>> {
            Ok(JoinHandle(work()))
        }
    }

    /// The browser would stand still with the game, so nobody sleeps here.
    pub fn sleep(_: Duration) {}
    pub fn yield_now() {}
}

pub mod env {
    use super::KEPT;
    use std::{ffi::OsString, io, path::PathBuf};

    /// The name of the program comes first, as everywhere.
    pub fn args() -> impl Iterator<Item = String> {
        std::iter::once("OpenCityBevy".to_string()).chain(super::page::arguments())
    }
    /// The player's own folder has a name; everything else is up to the page.
    pub fn var_os(name: &str) -> Option<OsString> {
        if name == "HOME" { Some(format!("/{KEPT}").into()) } else { super::page::variable(name).map(Into::into) }
    }
    pub fn temp_dir() -> PathBuf {
        "/tmp".into()
    }
    pub fn current_dir() -> io::Result<PathBuf> {
        Ok(PathBuf::new())
    }
    pub fn current_exe() -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

pub mod process {
    pub use std::process::ExitCode;

    pub fn id() -> u32 {
        1
    }
}
