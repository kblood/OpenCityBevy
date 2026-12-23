//! What a player with a window is told when the game cannot go on. The finished program has no console, so without this the window
//! would just be gone. The same text is left in `last-fault.txt` beside the settings.

use crate::{faults, smoke};
use oc_platform::fs;
use std::{panic::PanicHookInfo, path::Path, sync::Mutex, sync::PoisonError};

/// Where the first panic was. Later ones only follow from it.
static PLACE: Mutex<Option<String>> = Mutex::new(None);

/// Writes down where a panic happens, before Bevy's own answer to it. To be called after Bevy's plugins are added.
pub fn listen() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info: &PanicHookInfo| {
        let mut place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
        if place.is_none() {
            let what = info.payload_as_str().unwrap_or("no words");
            let at = info.location().map_or(String::new(), |l| format!(" ({}:{})", l.file().replace('\\', "/"), l.line()));
            let text = format!("{what}{at}");
            // Nothing runs after a panic in a browser, so the page has to know now.
            #[cfg(target_arch = "wasm32")]
            show(&format!("The game had to stop.\n\n{text}"));
            *place = Some(text);
        }
        // Bevy's answer may take its time and may panic itself.
        drop(place);
        before(info);
    }));
}

/// What to say: the panic if there was one, or else the error that was logged last.
fn reason(panic: Option<String>, errors: &[String]) -> String {
    panic.or_else(|| errors.last().cloned()).unwrap_or("it did not say why".into())
}

fn letter(reason: &str, errors: &[String], faults: &[faults::Fault]) -> String {
    let mut text = format!("OpenCityBevy {} had to stop: {reason}\n", env!("CARGO_PKG_VERSION"));
    for e in errors {
        text += &format!("error: {e}\n");
    }
    for f in faults {
        text += &format!("engine fault, {} times: {}\n", f.times, f.text);
    }
    text
}

/// After a run that ended badly: writes the file, then, if somebody sits there (`shown`), shows the reason and waits until it was
/// read. `file` is where to write it.
pub fn say_why(file: Option<&Path>, shown: bool) {
    let panic = PLACE.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let errors = smoke::errors();
    let reason = reason(panic, &errors);
    let written = file.is_some_and(|f| {
        let _ = f.parent().map(fs::create_dir_all);
        fs::write(f, letter(&reason, &errors, &faults::all())).is_ok()
    });
    if !shown {
        eprintln!("OpenCityBevy had to stop: {reason}");
        return;
    }
    let more = file.filter(|_| written).map_or(String::new(), |f| format!("\n\nMore is written in {}", f.display()));
    show(&format!("The game had to stop.\n\n{reason}{more}"));
}

/// A plain box with an OK button, which needs nothing of the game or the graphics card.
#[cfg(windows)]
pub fn show(text: &str) {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    const ERROR_IN_FRONT: u32 = 0x10 | 0x1_0000;
    let wide = |s: &str| s.encode_utf16().filter(|c| *c != 0).chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("OpenCityBevy"));
    // SAFETY: both texts end with a zero and live until the box is closed; no window owns it.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), ERROR_IN_FRONT) };
}
#[cfg(target_arch = "wasm32")]
pub fn show(text: &str) {
    oc_platform::page::stopped(text);
}
#[cfg(not(any(windows, target_arch = "wasm32")))]
pub fn show(text: &str) {
    eprintln!("OpenCityBevy: {text}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panic_is_told_before_what_was_only_logged() {
        let errors = ["a".to_owned(), "the city is missing".to_owned()];
        assert_eq!(reason(Some("boom (src/a.rs:3)".into()), &errors), "boom (src/a.rs:3)");
        assert_eq!(reason(None, &errors), "the city is missing");
        assert_eq!(reason(None, &[]), "it did not say why");
        let faults = [faults::Fault { text: "gone".into(), times: 4 }];
        let text = letter("boom", &errors, &faults);
        assert!(text.contains("had to stop: boom\n") && text.contains("error: a\n") && text.contains("4 times: gone\n"), "{text}");
    }
}
