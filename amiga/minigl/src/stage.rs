//! A screen or window of our own for the 3D library to draw in, and what Warp3D says about its driver.
//!
//! The library can open a screen itself, but asks `BestCModeIDTagList` for one, which finds nothing on some systems although the
//! modes are there. So the list of modes is walked here, and the library is given a window.

use std::{
    ffi::{CStr, c_void},
    io::Write,
    ptr::null_mut,
};

type Any = *mut c_void;
unsafe extern "C" {
    #[link_name = "asm:jsr -552(%a6)|d0|a1,d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn open_library(name: *const u8, version: u32, exec: Any) -> Any;
    #[link_name = "asm:jsr -414(%a6)|d0|a1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn close_library(library: Any, exec: Any);
    // intuition.library
    #[link_name = "asm:jsr -612(%a6)|d0|a0,a1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn open_screen(new: Any, tags: *const u32, intuition: Any) -> Any;
    #[link_name = "asm:jsr -66(%a6)|d0|a0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn close_screen(screen: Any, intuition: Any) -> u32;
    #[link_name = "asm:jsr -606(%a6)|d0|a0,a1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn open_window(new: Any, tags: *const u32, intuition: Any) -> Any;
    #[link_name = "asm:jsr -72(%a6)|d0|a0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn close_window(window: Any, intuition: Any);
    #[link_name = "asm:jsr -510(%a6)|d0|a0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn lock_screen(name: *const u8, intuition: Any) -> Any;
    #[link_name = "asm:jsr -516(%a6)|d0|a0,a1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn unlock_screen(name: *const u8, screen: Any, intuition: Any);
    // graphics.library
    #[link_name = "asm:jsr -732(%a6)|d0|d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn next_mode(last: u32, graphics: Any) -> u32;
    // cybergraphics.library
    #[link_name = "asm:jsr -54(%a6)|d0|d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn is_card_mode(mode: u32, card: Any) -> u32;
    #[link_name = "asm:jsr -96(%a6)|d0|a0,d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn of_map(map: Any, what: u32, card: Any) -> u32;
    #[link_name = "asm:jsr -102(%a6)|d0|d0,d1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn of_mode(what: u32, mode: u32, card: Any) -> u32;
    // Warp3D.library
    #[link_name = "asm:jsr -54(%a6)|d0|a6|d0,d1,a0,a1,fp0,fp1"]
    fn check_driver(warp: Any) -> u32;
    #[link_name = "asm:jsr -384(%a6)|d0|a6|d0,d1,a0,a1,fp0,fp1"]
    fn formats(warp: Any) -> u32;
    #[link_name = "asm:jsr -402(%a6)|d0|a6|d0,d1,a0,a1,fp0,fp1"]
    fn drivers(warp: Any) -> *const *const Driver;
    #[link_name = "asm:jsr -438(%a6)|d0|d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn driver_of_mode(mode: u32, warp: Any) -> *const Driver;
}
fn exec() -> Any {
    unsafe { *std::hint::black_box(4 as *const Any) }
}

/// Says a step at once, in the Shell and in `steps.txt` beside the program, which is closed after every line: it is still there
/// when the next step stops the machine.
pub fn step(text: &str) {
    println!("{text}");
    let _ = std::io::stdout().flush();
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("PROGDIR:steps.txt") {
        let _ = writeln!(f, "{text}");
    }
}

/// An open library, closed when this goes.
struct Library(Any);
impl Library {
    fn open(name: &CStr, version: u32) -> Option<Library> {
        let library = unsafe { open_library(name.as_ptr().cast(), version, exec()) };
        (!library.is_null()).then_some(Library(library))
    }
    fn version(&self) -> (u16, u16) {
        unsafe { (self.0.cast::<u16>().add(10).read(), self.0.cast::<u16>().add(11).read()) }
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        unsafe { close_library(self.0, exec()) }
    }
}

/// The beginning of Warp3D's description of a driver.
#[repr(C)]
struct Driver {
    chip: u32,
    formats: u32,
    name: *const i8,
}
unsafe fn describe(driver: *const Driver) -> String {
    let Some(d) = (unsafe { driver.as_ref() }) else { return "no driver".into() };
    let name = if d.name.is_null() { "no name".into() } else { unsafe { CStr::from_ptr(d.name.cast()) }.to_string_lossy().into_owned() };
    format!("\"{name}\", chip {}, formats {:#x}", d.chip, d.formats)
}

const USER: u32 = 1 << 31;
const NO_MODE: u32 = !0;

#[derive(Clone, Copy)]
pub struct Mode {
    id: u32,
    width: u32,
    height: u32,
    /// 15, 16, or 24 for 32 bits a pixel too.
    depth: u32,
    /// 5 is 15 bits, 7 is 16; one more each with the bytes swapped is common. cybergraphics.library's numbers.
    format: u32,
}

/// The window the library draws in, on the Workbench or on a screen of our own.
pub struct Stage {
    pub window: Any,
    screen: Any,
    intuition: Library,
}
impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            if !self.window.is_null() {
                close_window(self.window, self.intuition.0);
            }
            if !self.screen.is_null() {
                close_screen(self.screen, self.intuition.0);
            }
        }
    }
}

/// Modes of the graphics card in true colour with room for the picture: those of the wished depth first, then the smallest.
pub fn modes(width: i32, height: i32, depth: u32) -> Result<Vec<Mode>, String> {
    let graphics = Library::open(c"graphics.library", 39).ok_or("graphics.library 39 is not there")?;
    let card = Library::open(c"cybergraphics.library", 40).ok_or("cybergraphics.library 40 is not there: no graphics card")?;
    let (mut all, mut id) = (Vec::new(), NO_MODE);
    loop {
        id = unsafe { next_mode(id, graphics.0) };
        if id == NO_MODE {
            break;
        }
        if unsafe { is_card_mode(id, card.0) } == 0 {
            continue;
        }
        let [format, w, h, bits] = [1, 2, 3, 4].map(|what| unsafe { of_mode(USER + what, id, card.0) });
        if bits >= 15 && w >= width as u32 && h >= height as u32 {
            all.push(Mode { id, width: w, height: h, depth: bits, format });
        }
    }
    let near = |bits: u32| if bits >= 24 { 32 } else { 16 };
    all.sort_by_key(|m| (near(m.depth) != near(depth), m.width * m.height, m.depth != depth, m.id));
    Ok(all)
}

/// What Warp3D and the card's list of modes say. Opens nothing on the screen.
pub fn report(width: i32, height: i32, depth: u32) {
    match modes(width, height, depth) {
        Err(e) => step(&e),
        Ok(all) => {
            step(&format!("modes of the card with room for {width}x{height} in 15 bits or more: {}", all.len()));
            let warp = Library::open(c"Warp3D.library", 2);
            for m in all.iter().take(8) {
                let with = warp.as_ref().map_or("no Warp3D".into(), |w| unsafe { describe(driver_of_mode(m.id, w.0)) });
                step(&format!("  {:#010x} {}x{}, {} bits, pixel format {}: {with}", m.id, m.width, m.height, m.depth, m.format));
            }
        }
    }
    let Some(warp) = Library::open(c"Warp3D.library", 2) else {
        return step("Warp3D.library 2 or newer is not there");
    };
    let (version, revision) = warp.version();
    step(&format!("Warp3D.library {version}.{revision}"));
    unsafe {
        step(&format!(
            "  driver check {:#x} (1 none, 2 best, 4 hardware, 8 processor), picture formats {:#x}",
            check_driver(warp.0),
            formats(warp.0)
        ));
        let mut all = drivers(warp.0);
        for _ in 0..8 {
            if all.is_null() || (*all).is_null() {
                break;
            }
            step(&format!("  driver {}", describe(*all)));
            all = all.add(1);
        }
    }
}

impl Stage {
    fn new() -> Result<Stage, String> {
        let intuition = Library::open(c"intuition.library", 39).ok_or("intuition.library 39 is not there")?;
        Ok(Stage { window: null_mut(), screen: null_mut(), intuition })
    }

    /// Bits a pixel of a screen, 0 if it is not on the graphics card.
    fn depth_of(screen: Any) -> u32 {
        let Some(card) = Library::open(c"cybergraphics.library", 40) else { return 0 };
        // `RastPort.BitMap` of the screen.
        let map = unsafe { screen.cast::<u8>().add(88).cast::<Any>().read_unaligned() };
        if unsafe { of_map(map, USER + 8, card.0) } == 0 { 0 } else { unsafe { of_map(map, USER + 7, card.0) } }
    }

    /// A screen in the first mode that opens.
    pub fn screen(width: i32, height: i32, depth: u32) -> Result<Stage, String> {
        let mut stage = Stage::new()?;
        for m in modes(width, height, depth)?.iter().take(4) {
            const SA: u32 = USER + 32;
            let tags = [
                [SA + 18, m.id],
                [SA + 3, m.width],
                [SA + 4, m.height],
                [SA + 5, m.depth],
                [SA + 13, 15], // a screen of one's own
                [SA + 24, 1],  // without a title
                [SA + 22, 0],
                [0, 0],
            ];
            stage.screen = unsafe { open_screen(null_mut(), tags.as_ptr().cast(), stage.intuition.0) };
            step(&format!(
                "screen {:#010x} {}x{}, {} bits: {}",
                m.id,
                m.width,
                m.height,
                m.depth,
                if stage.screen.is_null() { "does not open" } else { "open" }
            ));
            if !stage.screen.is_null() {
                break;
            }
        }
        if stage.screen.is_null() {
            return Err("no true colour screen of the card opens".into());
        }
        // Backdrop, borderless, active, no menus, no refresh.
        let screen = stage.screen as u32;
        stage.window(&[[WA + 13, screen], [WA + 8, 1 << 8 | 1 << 11 | 1 << 12 | 1 << 16 | 1 << 17]], width, height)
    }

    /// A window on the Workbench, if that is on the card in true colour.
    pub fn workbench(width: i32, height: i32) -> Result<Stage, String> {
        let stage = Stage::new()?;
        let base = stage.intuition.0;
        let public = unsafe { lock_screen(null_mut(), base) };
        if public.is_null() {
            return Err("no Workbench screen".into());
        }
        let depth = Stage::depth_of(public);
        step(&format!("Workbench screen: {depth} bits on the card (0: not on the card)"));
        let stage = match depth {
            15.. => stage.window(&[[WA + 22, public as u32], [WA + 8, 1 << 1 | 1 << 2 | 1 << 12 | 1 << 16 | 1 << 17]], width, height),
            _ => Err("a window needs a Workbench on the graphics card with 15 bits a pixel or more; leave `window` away".into()),
        };
        unsafe { unlock_screen(null_mut(), public, base) };
        stage
    }

    fn window(mut self, place: &[[u32; 2]; 2], width: i32, height: i32) -> Result<Stage, String> {
        let tags = [place[0], place[1], [WA + 19, width as u32], [WA + 20, height as u32], [0, 0]];
        self.window = unsafe { open_window(null_mut(), tags.as_ptr().cast(), self.intuition.0) };
        step(if self.window.is_null() { "window: does not open" } else { "window: open" });
        if self.window.is_null() { Err("no window opens".into()) } else { Ok(self) }
    }
}
const WA: u32 = USER + 99;
