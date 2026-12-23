//! A screen or window of our own for the 3D library to draw in, and what Warp3D says about its driver.
//!
//! The library can open a screen itself, but asks `BestCModeIDTagList` for one, which finds nothing on some systems although the
//! modes are there. So the list of modes is walked here, and the library is given a window.

use std::{
    ffi::{CStr, c_void},
    io::Write,
    ptr::null_mut,
};

pub(crate) type Any = *mut c_void;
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
    // exec.library again
    #[link_name = "asm:jsr -372(%a6)|d0|a0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn next_message(port: Any, exec: Any) -> Any;
    #[link_name = "asm:jsr -378(%a6)|d0|a1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn answer(message: Any, exec: Any);
    #[link_name = "asm:jsr -198(%a6)|d0|d0,d1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn alloc(size: u32, kind: u32, exec: Any) -> Any;
    #[link_name = "asm:jsr -210(%a6)|d0|a1,d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn free(what: Any, size: u32, exec: Any);
    // intuition.library again
    #[link_name = "asm:jsr -270(%a6)|d0|a0,a1,d0,d1,d2,d3,a6|d0,d1,a0,a1,fp0,fp1"]
    fn set_pointer(window: Any, dots: Any, height: u32, width: u32, x: i32, y: i32, intuition: Any);
    // lowlevel.library
    #[link_name = "asm:jsr -30(%a6)|d0|d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn read_port(port: u32, lowlevel: Any) -> u32;
    // cybergraphics.library again
    #[link_name = "asm:jsr -198(%a6)|d0|a0,d0,d1,d2,a1,a2,d3,d4,d5,d6,d7,a6|d0,d1,a0,a1,fp0,fp1"]
    fn write_indexed(
        from: *const u8,
        x: u32,
        y: u32,
        row: u32,
        port: Any,
        colours: *const u32,
        to_x: u32,
        to_y: u32,
        width: u32,
        height: u32,
        format: u32,
        card: Any,
    ) -> u32;
}

/// What happened to the keys and the mouse.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// The number of the key on an Amiga keyboard, and whether it went down.
    Key(u8, bool),
    /// 0 left, 1 right, 2 middle.
    Button(u8, bool),
    /// To the right and down.
    Moved(i32, i32),
    /// The window came to the front or left it.
    Active(bool),
}
pub(crate) fn exec() -> Any {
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

/// What is open and AmigaOS would leave open for ever, should the program end without dropping it: a panic drops nothing.
/// One drawing at a time.
pub mod held {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    #[derive(Clone, Copy)]
    pub enum What {
        /// Of MiniGL, with the function that ends it.
        Context,
        Ends,
        Window,
        Screen,
    }
    static OPEN: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
    static NOTED: AtomicU32 = AtomicU32::new(0);

    unsafe extern "C" {
        /// In std: the function is called at the end of the program, however that comes.
        fn amiga_own(close: unsafe extern "C" fn(usize), value: usize) -> Any;
    }

    pub fn note(what: What, value: u32) {
        OPEN[what as usize].store(value, Relaxed);
        if NOTED.swap(1, Relaxed) == 0 {
            unsafe { amiga_own(close, 0) };
        }
    }
    pub fn forget(what: What) -> u32 {
        OPEN[what as usize].swap(0, Relaxed)
    }

    /// The libraries themselves stay open; they take little and the next program uses them again.
    unsafe extern "C" fn close(_: usize) {
        let [context, ends, window, screen] = [What::Context, What::Ends, What::Window, What::Screen].map(forget);
        unsafe {
            if context != 0 && ends != 0 {
                std::mem::transmute::<usize, unsafe extern "C" fn(u32)>(ends as usize)(context);
            }
            if window == 0 && screen == 0 {
                return;
            }
            let intuition = open_library(c"intuition.library".as_ptr().cast(), 39, exec());
            if intuition.is_null() {
                return;
            }
            if window != 0 {
                close_window(window as usize as Any, intuition);
            }
            if screen != 0 {
                close_screen(screen as usize as Any, intuition);
            }
            close_library(intuition, exec());
        }
    }
}
use held::What;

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
    card: Option<Library>,
    /// lowlevel.library, for the joystick.
    sticks: Option<Library>,
    /// A mouse pointer without a dot, in chip memory.
    pointer: Any,
    input: bool,
}
/// Of the empty pointer: one row and what lies around it.
const POINTER: u32 = 16;
impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            if !self.window.is_null() {
                held::forget(What::Window);
                close_window(self.window, self.intuition.0);
            }
            if !self.screen.is_null() {
                held::forget(What::Screen);
                close_screen(self.screen, self.intuition.0);
            }
            if !self.pointer.is_null() {
                free(self.pointer, POINTER, exec());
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
    fn new(input: bool) -> Result<Stage, String> {
        let intuition = Library::open(c"intuition.library", 39).ok_or("intuition.library 39 is not there")?;
        let card = Library::open(c"cybergraphics.library", 40);
        let sticks = if input { Library::open(c"lowlevel.library", 40) } else { None };
        if input && sticks.is_none() {
            step("lowlevel.library 40 is not there: no joystick");
        }
        Ok(Stage { window: null_mut(), screen: null_mut(), intuition, card, sticks, pointer: null_mut(), input })
    }

    /// Bits a pixel of a screen, 0 if it is not on the graphics card.
    fn depth_of(screen: Any) -> u32 {
        let Some(card) = Library::open(c"cybergraphics.library", 40) else { return 0 };
        // `RastPort.BitMap` of the screen.
        let map = unsafe { screen.cast::<u8>().add(88).cast::<Any>().read_unaligned() };
        if unsafe { of_map(map, USER + 8, card.0) } == 0 { 0 } else { unsafe { of_map(map, USER + 7, card.0) } }
    }

    /// A screen in the first mode that opens.
    pub fn screen(width: i32, height: i32, depth: u32, input: bool) -> Result<Stage, String> {
        let mut stage = Stage::new(input)?;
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
                held::note(What::Screen, stage.screen as u32);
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
    pub fn workbench(width: i32, height: i32, input: bool) -> Result<Stage, String> {
        let stage = Stage::new(input)?;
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
        // Raw keys, buttons, the mouse's way, becoming active and no longer so.
        let ask = if self.input { 1 << 10 | 1 << 3 | 1 << 4 | 1 << 20 | 1 << 18 | 1 << 19 } else { 0 };
        let tags = [
            place[0],
            [place[1][0], place[1][1] | (self.input as u32) << 9],
            [WA + 19, width as u32],
            [WA + 20, height as u32],
            [WA + 7, ask],
            [0, 0],
        ];
        self.window = unsafe { open_window(null_mut(), tags.as_ptr().cast(), self.intuition.0) };
        step(if self.window.is_null() { "window: does not open" } else { "window: open" });
        if self.window.is_null() {
            return Err("no window opens".into());
        }
        held::note(What::Window, self.window as u32);
        if self.input && !self.screen.is_null() {
            // Chip memory, cleared.
            self.pointer = unsafe { alloc(POINTER, 2 | 1 << 16, exec()) };
            if !self.pointer.is_null() {
                unsafe { set_pointer(self.window, self.pointer, 1, 16, 0, 0, self.intuition.0) };
            }
        }
        Ok(self)
    }

    /// The joystick or pad in the second port, as `ReadJoyPort` tells it: right 0, left 1, down 2, up 3, buttons from bit 17 on,
    /// the button of a joystick 22. 0 if there is none. And what the library takes it for: 1 a pad, 2 a mouse, 3 a joystick, 4 unknown.
    pub fn stick(&self) -> (u32, u32) {
        let Some(library) = &self.sticks else { return (0, 0) };
        let state = unsafe { read_port(1, library.0) };
        let kind = state >> 28;
        // After the machine is switched on a joystick is unknown until the stick is first moved. The two buttons are right all along.
        // For a mouse the lower bits count dots.
        let known = match kind {
            1 | 3 => 0x00FF_FFFF,
            2 | 4 => 0x00C0_0000,
            _ => 0,
        };
        (state & known, kind)
    }

    /// Everything since the last call, if the window was opened with `input`.
    pub fn events(&self) -> Vec<Event> {
        let mut all = Vec::new();
        // `UserPort` of the window; there is none if nothing was asked for.
        let port = unsafe { self.window.cast::<u8>().add(86).cast::<Any>().read_unaligned() };
        if !self.input || port.is_null() {
            return all;
        }
        loop {
            let message = unsafe { next_message(port, exec()) };
            if message.is_null() {
                return all;
            }
            let [class, code, x, y] = unsafe {
                let at = message.cast::<u8>();
                let short = |n| at.add(n).cast::<i16>().read_unaligned() as i32;
                [at.add(20).cast::<i32>().read_unaligned(), short(24) & 0xFFFF, short(32), short(34)]
            };
            unsafe { answer(message, exec()) };
            // The top bit of a code says that it went up.
            let (down, code) = (code & 0x80 == 0, code as u8 & 0x7F);
            all.push(match class as u32 {
                0x400 => Event::Key(code, down),
                0x8 if (0x68..0x6B).contains(&code) => Event::Button(code - 0x68, down),
                0x10 => Event::Moved(x, y),
                0x4_0000 => Event::Active(true),
                0x8_0000 => Event::Active(false),
                _ => continue,
            });
        }
    }

    /// Puts a picture of numbers of colours into the window.
    pub fn show(&self, pixels: &[u8], width: i32, height: i32, colours: &[u32; 256]) {
        assert!(pixels.len() >= (width * height) as usize);
        let Some(card) = &self.card else { return };
        // `RPort` of the window.
        let port = unsafe { self.window.cast::<u8>().add(50).cast::<Any>().read_unaligned() };
        let (w, h) = (width as u32, height as u32);
        unsafe { write_indexed(pixels.as_ptr(), 0, 0, w, port, colours.as_ptr(), 0, 0, w, h, 0, card.0) };
    }
}
const WA: u32 = USER + 99;
