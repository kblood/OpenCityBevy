//! [`Gl`] on minigl.library 29: MiniGL for the 3D parts of PiStorm (Pi 4, CM4) and BigMig 3Dx2.
//!
//! The library has one call of its own, which returns a table of C functions; everything goes through that table, so no file
//! of MiniGL is needed to build this. The numbers below are places in the table and constants of its public interface
//! (dispatch ABI 5).
//!
//! Every argument crosses as 32 bits on the stack, floating point as its bits, which is how a C compiler for 68k passes them.

use crate::stage::{
    self, Stage,
    held::{self, What},
    step,
};
use oc_amiga_render::{
    gl::*,
    overlay::{Area, TILE},
};
use std::{
    ffi::c_void,
    ptr::null_mut,
    slice,
    time::{Duration, Instant},
};

unsafe extern "C" {
    #[link_name = "asm:jsr -552(%a6)|d0|a1,d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn open_library(name: *const u8, version: u32, exec: *mut c_void) -> *mut c_void;
    #[link_name = "asm:jsr -414(%a6)|d0|a1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn close_library(library: *mut c_void, exec: *mut c_void);
    #[link_name = "asm:jsr -216(%a6)|d0|d1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn avail_mem(flags: u32, exec: *mut c_void) -> u32;
    /// The only call of minigl.library.
    #[link_name = "asm:jsr -30(%a6)|d0|a6|d0,d1,a0,a1,fp0,fp1"]
    fn table_of(library: *mut c_void) -> *const u32;
}
fn exec() -> *mut c_void {
    unsafe { *std::hint::black_box(4 as *const *mut c_void) }
}
/// Bytes of memory that are free.
pub fn free() -> u32 {
    unsafe { avail_mem(0, exec()) }
}

/// Places in the table, in units of four bytes.
#[allow(non_upper_case_globals)]
mod at {
    pub const BindTexture: usize = 9;
    pub const BlendFunc: usize = 10;
    pub const Clear: usize = 11;
    pub const ClearColor: usize = 12;
    pub const ColorPointer: usize = 21;
    pub const CullFace: usize = 23;
    pub const DeleteTextures: usize = 24;
    pub const DepthFunc: usize = 25;
    pub const DepthMask: usize = 26;
    pub const DrawArrays: usize = 29;
    pub const DrawElements: usize = 31;
    pub const EnableClientState: usize = 32;
    pub const Finish: usize = 34;
    pub const Fogf: usize = 36;
    pub const Fogfv: usize = 37;
    pub const GenTextures: usize = 40;
    pub const GetError: usize = 42;
    pub const GetString: usize = 45;
    pub const LoadMatrixf: usize = 50;
    pub const MatrixMode: usize = 52;
    pub const MultMatrixf: usize = 54;
    pub const PopMatrix: usize = 62;
    pub const PushMatrix: usize = 63;
    pub const ReadPixels: usize = 64;
    pub const ShadeModel: usize = 72;
    pub const TexCoordPointer: usize = 77;
    pub const TexEnvi: usize = 78;
    pub const TexImage2D: usize = 80;
    pub const TexParameteri: usize = 81;
    pub const TexSubImage2D: usize = 82;
    pub const VertexPointer: usize = 92;
    pub const Viewport: usize = 93;
    pub const CreateContext: usize = 95;
    pub const CreateContextFromID: usize = 96;
    pub const DeleteContext: usize = 97;
    pub const EnableSync: usize = 99;
    pub const LockDisplay: usize = 106;
    pub const LockMode: usize = 107;
    pub const SetState: usize = 115;
    pub const SwitchDisplay: usize = 118;
    pub const UnlockDisplay: usize = 120;
    pub const ChooseNumberOfBuffers: usize = 124;
    pub const ChoosePixelDepth: usize = 125;
    pub const ChooseVertexBufferSize: usize = 127;
    pub const ChooseWindowMode: usize = 128;
    pub const GetSupportedScreenModes: usize = 129;
    pub const MultiDrawArrays: usize = 136;
    pub const CreateContextFromWindow: usize = 156;
}
const ABI: u32 = 5;
/// Bytes of the table up to the last place used here.
const NEEDED: u32 = 157 * 4;

const TEXTURE_2D: u32 = 0x0DE1;
const FOG: u32 = 0x0B60;
const BLEND: u32 = 0x0BE2;
const DEPTH_TEST: u32 = 0x0B71;
const CULL_FACE: u32 = 0x0B44;
const RGBA: u32 = 0x1908;
const BYTES: u32 = 0x1401;
const FLOAT: u32 = 0x1406;
const MODELVIEW: u32 = 0x1700;
const PROJECTION: u32 = 0x1701;
const QUADS: u32 = 7;
const NEAREST: u32 = 0x2600;
const NEAREST_MIPMAP_NEAREST: u32 = 0x2700;
const REPEAT: u32 = 0x2901;
const CLAMP: u32 = 0x2900;

/// So many vertices at most in one call; the library is asked for a buffer of that size, and cuts off what is longer.
const PIECE: u32 = 1024;

/// How tiles are handed over. The library looks at a picture to choose how it keeps it, and once a texture was solid all over, its dots
/// are only there or not, whatever comes later. [`MiniGl::choose`] finds out what helps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// Nothing is done about it.
    Bare,
    /// A picture without half see-through dots gets one: its first, with this cover in place of 255, or as far from 0.
    Speck(u8),
    /// The texture is made anew when the first half see-through dots come after a picture without any.
    Anew,
}

/// Dot `i` of a tile that tells the place of each: across in blue and two bits of red, down in green and the other two.
fn pattern(i: i32) -> u16 {
    let (x, y) = (i % TILE, i / TILE);
    ((x & 15 | (y & 15) << 4 | (x >> 4 | (y >> 4) << 2) << 8) << 4 | 15) as u16
}

/// How the library comes to something to draw in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// In a window we open, on a screen of our own or on the Workbench.
    Ours,
    /// On a screen it opens itself in one of the modes it lists.
    Listed,
    /// On a screen or in a window it chooses itself. Finds nothing where `BestCModeIDTagList` finds nothing.
    Its,
}
pub struct Wish {
    pub width: i32,
    pub height: i32,
    /// Bits a pixel: 16 or 32.
    pub depth: u32,
    pub way: Way,
    pub window: bool,
    /// Seconds to wait before each step that could stop the machine, so that `steps.txt` reaches the disk.
    pub wait: u64,
    /// Whether our window collects keys and mouse, see [`Stage::events`].
    pub input: bool,
}

/// A mode as the library tells it.
#[repr(C)]
struct Listed {
    id: u32,
    width: u32,
    height: u32,
    depth: u32,
    name: [u8; 80],
}
static LISTED: std::sync::Mutex<Vec<[u32; 4]>> = std::sync::Mutex::new(Vec::new());
extern "C" fn listed(mode: *const Listed) -> u32 {
    if let (Some(m), Ok(mut all)) = (unsafe { mode.as_ref() }, LISTED.lock()) {
        all.push([m.id, m.width, m.height, m.depth]);
    }
    0
}

pub struct MiniGl {
    /// What the library draws in. Goes after the context, see `drop`.
    stage: Option<Stage>,
    library: *mut c_void,
    table: *const u32,
    context: u32,
    pub version: (u16, u16),
    width: i32,
    height: i32,
    skins: Vec<u32>,
    tiles: Vec<u32>,
    /// Which of them once had a picture without half see-through dots.
    hard: Vec<bool>,
    vertices: Vec<Vertex>,
    placed: bool,
    laid: Vec<(u16, i32, i32)>,
    /// Squares of one colour in place of a tile.
    evens: Vec<([u8; 4], i32, i32)>,
    form: Form,
    /// Whether the library was seen to put a part of a tile where it belongs, and to leave the rest alone.
    parts: bool,
    /// So far, in dots, a tile's picture is shifted on the tile, for each dot to get its own colour. Found out by [`MiniGl::aim`].
    nudge: [f32; 2],
    /// The corners of the tiles.
    corners: Vec<Vertex>,
    rgba: Vec<u8>,
    /// Of a tile, red in the lowest byte in memory.
    dots: Vec<u32>,
    /// Of the quads in a list, for the library.
    corners_of: Vec<u32>,
    /// Calls and triangles since the picture began.
    pub sent: [u32; 2],
    /// Pieces of texts and map sent anew since the picture began, and the time for that, for laying all over and for the change
    /// of pictures.
    pub fresh: u32,
    pub spent: [Duration; 3],
    /// Whether to keep the next picture, and the last one kept.
    pub keep: bool,
    pub kept: Vec<[u8; 3]>,
}

/// Calls the function at a place of the table. Those with a context get it first.
macro_rules! call {
    ($s:expr, bare $at:ident $(, $a:expr)*) => {{
        type F = unsafe extern "C" fn($(call!(@ $a)),*) -> u32;
        #[allow(unused_unsafe, clippy::macro_metavars_in_unsafe)]
        unsafe { std::mem::transmute::<usize, F>(*$s.table.add(at::$at) as usize)($($a as u32),*) }
    }};
    ($s:expr, $at:ident $(, $a:expr)*) => { call!($s, bare $at, $s.context $(, $a)*) };
    (@ $a:expr) => { u32 };
}

mod costs;

impl MiniGl {
    /// Says every step.
    pub fn open(wish: &Wish) -> Result<MiniGl, String> {
        let &Wish { width, height, depth, way, window, wait, input } = wish;
        stage::report(width, height, depth);
        let step = |text: &str| {
            step(text);
            std::thread::sleep(std::time::Duration::from_secs(wait));
        };
        let library = unsafe { open_library(c"minigl.library".as_ptr().cast(), 29, exec()) };
        if library.is_null() {
            return Err("minigl.library 29 or newer is not there".into());
        }
        // Closes the library again whatever goes wrong.
        let mut gl = MiniGl {
            stage: None,
            library,
            table: null_mut(),
            context: 0,
            version: unsafe { (library.cast::<u16>().add(10).read(), library.cast::<u16>().add(11).read()) },
            width,
            height,
            skins: Vec::new(),
            tiles: Vec::new(),
            hard: Vec::new(),
            vertices: Vec::new(),
            placed: false,
            laid: Vec::new(),
            evens: Vec::new(),
            form: Form::Bare,
            parts: false,
            nudge: [0.0; 2],
            corners: Vec::new(),
            rgba: Vec::new(),
            dots: Vec::new(),
            corners_of: Vec::with_capacity(PIECE as usize),
            sent: [0; 2],
            fresh: 0,
            spent: [Duration::ZERO; 3],
            keep: false,
            kept: Vec::new(),
        };
        gl.table = unsafe { table_of(library) };
        if gl.table.is_null() {
            return Err("minigl.library gives no table of its functions".into());
        }
        let (abi, size) = unsafe { (*gl.table, *gl.table.add(1)) };
        if abi != ABI || size < NEEDED {
            return Err(format!("minigl.library {}.{} has interface {abi}, this program needs {ABI}", gl.version.0, gl.version.1));
        }
        step(&format!("minigl.library {}.{}, back end {}, table of {size} bytes", gl.version.0, gl.version.1, gl.flags()));
        call!(gl, bare ChoosePixelDepth, depth);
        call!(gl, bare ChooseNumberOfBuffers, 2);
        call!(gl, bare ChooseVertexBufferSize, PIECE);
        call!(gl, bare ChooseWindowMode, window && way == Way::Its);
        gl.context = match way {
            Way::Ours => {
                let stage = if window { Stage::workbench(width, height, input) } else { Stage::screen(width, height, depth, input) }?;
                let window = stage.window;
                gl.stage = Some(stage);
                step("next: a context in our window");
                call!(gl, bare CreateContextFromWindow, window)
            }
            Way::Listed => {
                step("next: the library's own list of modes");
                let answer = call!(gl, bare GetSupportedScreenModes, listed as extern "C" fn(*const Listed) -> u32 as usize);
                let all = LISTED.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
                step(&format!("the library lists {} modes, answer {answer:#x}", all.len()));
                for [id, w, h, bits] in &all {
                    stage::step(&format!("  {id:#010x} {w}x{h}, {bits} bits"));
                }
                let fits = all.iter().filter(|m| m[1] >= width as u32 && m[2] >= height as u32 && m[3] >= 15);
                let far = |bits: u32| (bits >= 24) != (depth >= 24);
                let Some(&[id, ..]) = fits.min_by_key(|m| (far(m[3]), m[1] * m[2])) else {
                    return Err(format!("none of the library's modes has room for {width}x{height} in 15 bits or more"));
                };
                let (mut w, mut h) = (width, height);
                step(&format!("next: a context in mode {id:#010x}"));
                let context = call!(gl, bare CreateContextFromID, id, &raw mut w, &raw mut h);
                stage::step(&format!("the library makes it {w}x{h}"));
                (gl.width, gl.height) = if context != 0 && w > 0 && h > 0 { (w, h) } else { (width, height) };
                context
            }
            Way::Its => {
                step("next: a context as the library chooses");
                call!(gl, bare CreateContext, 0, 0, width, height)
            }
        };
        if gl.context == 0 {
            return Err(format!("no 3D picture of {width}x{height}: the library gives no context"));
        }
        held::note(What::Ends, unsafe { *gl.table.add(at::DeleteContext) });
        held::note(What::Context, gl.context);
        step("context: there; next: the settings");
        // The library's own macros note it here too.
        unsafe { *(*gl.table.add(4) as usize as *mut u32) = gl.context };
        call!(gl, EnableSync, 0);
        call!(gl, Viewport, 0, 0, gl.width, gl.height);
        call!(gl, ShadeModel, 0x1D00); // flat
        call!(gl, DepthFunc, 0x0203); // nearer or as near
        call!(gl, CullFace, 0x0405); // the back
        call!(gl, BlendFunc, 0x0302, 0x0303);
        call!(gl, TexEnvi, 0x2300, 0x2200, 0x2100); // texture times colour
        call!(gl, SetState, TEXTURE_2D, 1);
        call!(gl, Fogf, 0x0B65, 9729f32.to_bits()); // evenly between start and end
        for array in [0x8074, 0x8076, 0x8078] {
            call!(gl, EnableClientState, array);
        }
        match gl.error() {
            0 => {
                step("settings: done");
                // White, for whatever has no skin; the city hands over its own later.
                gl.texture(0, 0, 8, &[0xFFFF; 64]);
                gl.choose();
                stage::step(&gl.aim());
                stage::step(&gl.try_parts());
                gl.forget_tiles();
                Ok(gl)
            }
            e => Err(format!("the library reports error {e:#x} while it is set up")),
        }
    }

    /// Tries every form with pictures that have no half see-through dots and one that has, lays the last one over white and reads it
    /// back. Takes the quickest form that comes out right.
    fn choose(&mut self) {
        const PART: usize = (TILE * TILE / 4) as usize;
        let rows = |of: [u16; 4]| of.into_iter().flat_map(|p| [p; PART]).collect::<Vec<u16>>();
        // From the top: black, black at 8 of 15, nothing, red.
        let (parts, solid, holes) = (rows([0x000F, 0x0008, 0x0000, 0xF00F]), rows([0x000F; 4]), rows([0x000F, 0, 0, 0x000F]));
        let worst = [&solid, &parts, &holes, &parts, &solid, &parts];
        // The first two only tell what the library does: a new tile, and one after the other.
        let tries: [(Form, &[&Vec<u16>]); 6] = [
            (Form::Bare, &worst[5..]),
            (Form::Bare, &worst),
            (Form::Bare, &worst[2..4]),
            (Form::Speck(254), &worst),
            (Form::Speck(238), &worst),
            (Form::Anew, &worst),
        ];
        let across = self.width / TILE;
        if across == 0 || (tries.len() as i32 + across - 1) / across * TILE > self.height {
            self.form = Form::Anew;
            return stage::step("tiles: no room to try their forms");
        }
        let one = 1f32.to_bits();
        call!(self, ClearColor, one, one, one, one);
        call!(self, Clear, 0x4100);
        let mut took = Vec::new();
        for (n, (form, pictures)) in tries.iter().enumerate() {
            self.form = *form;
            call!(self, Finish);
            let begun = Instant::now();
            for picture in *pictures {
                self.tile(n as u16, picture);
            }
            self.laid.push((n as u16, n as i32 % across * TILE, n as i32 / across * TILE));
            self.lay();
            call!(self, Finish);
            took.push((begun.elapsed().as_secs_f32() * 1000.0 / pictures.len() as f32, self.error()));
        }
        let all = self.read();
        self.form = Form::Anew;
        let mut best = f32::MAX;
        for (n, ((form, pictures), (ms, error))) in tries.iter().zip(took).enumerate() {
            let place = |part: i32| (n as i32 / across * TILE + part * TILE / 4 + 8) * self.width + n as i32 % across * TILE + TILE / 2;
            let seen = [0, 1, 2, 3].map(|part| all[place(part) as usize]);
            let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 40);
            let right = error == 0 && seen.iter().zip([[0; 3], [119; 3], [255; 3], [255, 0, 0]]).all(|(a, b)| near(*a, b));
            let word = if right { "right" } else { "wrong" };
            stage::step(&format!("tiles, {form:?}, {} pictures: {ms:.2} ms each, error {error:#x}, {word}, {seen:?}", pictures.len()));
            if right && *form != Form::Bare && ms < best {
                (self.form, best) = (*form, ms);
            }
        }
        stage::step(&format!("tiles: {:?}{}", self.form, if best == f32::MAX { ", though none is right" } else { "" }));
        self.forget_tiles();
    }

    fn forget_tiles(&mut self) {
        for name in std::mem::take(&mut self.tiles) {
            call!(self, DeleteTextures, 1, &raw const name);
        }
        self.hard.clear();
    }

    /// Cards differ in where inside a dot they read its colour, and BigMig's rounds down at the left edge: every tile then lies a dot
    /// too far right and loses its last column. So a tile that tells each dot's place is laid once with every shift, and read back.
    fn aim(&mut self) -> String {
        const TRIES: i32 = 12;
        let across = self.width / TILE;
        if across == 0 || (TRIES + across - 1) / across * TILE > self.height {
            return "tiles: no room for a try".into();
        }
        let shift = |n: i32| (n - 4) as f32 / 8.0;
        let pixels: Vec<u16> = (0..TILE * TILE).map(pattern).collect();
        self.tile(0, &pixels);
        let black = 0f32.to_bits();
        call!(self, ClearColor, black, black, black, 1f32.to_bits());
        call!(self, Clear, 0x4100);
        for n in 0..TRIES {
            self.nudge = [shift(n); 2];
            self.laid.push((0, n % across * TILE, n / across * TILE));
            self.lay();
        }
        let all = self.read();
        self.nudge = [0.0; 2];
        // Of each shift: how many dots are in the right column, and in the right row.
        let right: Vec<[i32; 2]> = (0..TRIES)
            .map(|n| {
                let mut right = [0; 2];
                for (x, y) in (0..TILE).flat_map(|y| (0..TILE).map(move |x| (x, y))) {
                    let dot = all[((n / across * TILE + y) * self.width + n % across * TILE + x) as usize];
                    let [r, g, b] = dot.map(|c| (c as i32 + 8) / 17);
                    // As packed above: red is the highest.
                    right[0] += (b == x & 15 && r & 3 == x >> 4) as i32;
                    right[1] += (g == y & 15 && r >> 2 == y >> 4) as i32;
                }
                right
            })
            .collect();
        for way in 0..2 {
            // The middle of the longest stretch where all are right.
            let (mut best, mut begun) = (0..0, 0);
            for n in 0..=TRIES {
                if n == TRIES || right[n as usize][way] < TILE * TILE {
                    if n - begun > best.len() as i32 {
                        best = begun..n;
                    }
                    begun = n + 1;
                }
            }
            if !best.is_empty() {
                self.nudge[way] = (shift(best.start) + shift(best.end - 1)) / 2.0;
            }
        }
        format!("tiles: shifted by {:?} dots; right by eighths from -4 on: {right:?} of {}", self.nudge, TILE * TILE)
    }

    /// A picture of nothing, for tiles alone.
    pub fn blank(&mut self) {
        (self.fresh, self.spent) = (0, [Duration::ZERO; 3]);
        let black = 0f32.to_bits();
        call!(self, ClearColor, black, black, black, 1f32.to_bits());
        call!(self, Clear, 0x4100);
    }

    /// Our window, if we opened it.
    pub fn stage(&self) -> Option<&Stage> {
        self.stage.as_ref()
    }
    /// Of the picture. May be larger than asked for.
    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }
    pub fn error(&self) -> u32 {
        call!(self, GetError)
    }
    /// Who draws, in the library's words.
    pub fn name(&self) -> String {
        let text = call!(self, GetString, 0x1F01) as usize as *const i8;
        if text.is_null() { "no name".into() } else { unsafe { std::ffi::CStr::from_ptr(text.cast()) }.to_string_lossy().into_owned() }
    }
    /// Which back end the library has: 2 is the classic one over Warp3D, 4 that of PiStorm3D.
    pub fn flags(&self) -> u32 {
        unsafe { *self.table.add(2) }
    }

    /// The picture as it stands, red, green, blue, from the top. Ask before [`Gl::end`].
    pub fn read(&mut self) -> Vec<[u8; 3]> {
        self.lay();
        call!(self, Finish);
        let (w, h) = (self.width as usize, self.height as usize);
        let mut all = vec![0u8; w * h * 4];
        call!(self, ReadPixels, 0, 0, w, h, RGBA, BYTES, all.as_mut_ptr());
        all.chunks_exact(w * 4).rev().flat_map(|row| row.chunks_exact(4).map(|p| [p[0], p[1], p[2]])).collect()
    }

    fn point(&self, from: *const Vertex) {
        const STRIDE: u32 = size_of::<Vertex>() as u32;
        let from = from as u32;
        call!(self, VertexPointer, 3, FLOAT, STRIDE, from);
        call!(self, TexCoordPointer, 2, FLOAT, STRIDE, from + 12);
        call!(self, ColorPointer, 4, BYTES, STRIDE, from + 20);
    }

    /// Makes a texture, or says which it is.
    fn bind(&mut self, tile: bool, id: u16) -> bool {
        let id = id as usize;
        let names = if tile { &mut self.tiles } else { &mut self.skins };
        if names.len() <= id {
            names.resize(id + 1, 0);
        }
        let fresh = names[id] == 0;
        if fresh {
            let mut name = 0u32;
            call!(self, GenTextures, 1, &raw mut name);
            (if tile { &mut self.tiles } else { &mut self.skins })[id] = name;
        }
        call!(self, BindTexture, TEXTURE_2D, if tile { self.tiles[id] } else { self.skins[id] });
        fresh
    }

    fn image(&self, level: u32, size: u32) {
        call!(self, TexImage2D, TEXTURE_2D, level, RGBA, size, size, 0, RGBA, BYTES, self.rgba.as_ptr());
    }

    /// A byte for each colour of each dot into `dots`. Returns whether any of them is half see-through.
    fn widen(&mut self, pixels: impl Iterator<Item = u16>) -> bool {
        self.dots.clear();
        // Whole words, and neighbours are mostly alike: a map that turns comes through here again and again.
        let (mut last, mut soft) = ((0, 0u32), false);
        self.dots.extend(pixels.map(|p| {
            if p != last.0 {
                last = (p, u32::from_ne_bytes([p >> 12, p >> 8 & 15, p >> 4 & 15, p & 15].map(|c| c as u8 * 17)));
                soft |= !matches!(p & 15, 0 | 15);
            }
            last.1
        }));
        soft
    }

    fn send(&self, a: Area) {
        call!(self, TexSubImage2D, TEXTURE_2D, 0, a.x, a.y, a.w, a.h, RGBA, BYTES, self.dots.as_ptr());
    }

    /// See [`Form::Speck`].
    fn speck(&mut self, soft: bool) {
        if let (Form::Speck(cover), false) = (self.form, soft) {
            let mut dot = self.dots[0].to_ne_bytes();
            dot[3] = if dot[3] == 0 { 255 - cover } else { cover };
            self.dots[0] = u32::from_ne_bytes(dot);
        }
    }

    /// Whether a part of a tile can be sent alone: the pattern of [`MiniGl::aim`] goes into the middle of a tile of one colour, and then
    /// half see-through dots into a corner of that. Every dot is read back.
    fn try_parts(&mut self) -> String {
        let across = self.width / TILE;
        if !matches!(self.form, Form::Speck(_)) || across == 0 || TILE > self.height {
            return "tiles: always whole".into();
        }
        const MIDDLE: Area = Area::new(12, 5, 40, 50);
        const CORNER: Area = Area::new(12, 5, 8, 8);
        let inside = |a: Area, i: i32| (a.x..a.x + a.w).contains(&(i % TILE)) && (a.y..a.y + a.h).contains(&(i / TILE));
        let mut all: Vec<u16> = vec![0x0F0F; (TILE * TILE) as usize];
        self.tile(0, &all);
        self.parts = true;
        call!(self, Finish);
        let begun = Instant::now();
        for (area, of) in [(MIDDLE, pattern), (CORNER, |_: i32| 0x0008)] as [(Area, fn(i32) -> u16); 2] {
            (0..TILE * TILE).filter(|&i| inside(area, i)).for_each(|i| all[i as usize] = of(i));
            self.part(0, &all, area);
        }
        let ms = begun.elapsed().as_secs_f32() * 1000.0;
        let one = 1f32.to_bits();
        call!(self, ClearColor, one, one, one, one);
        call!(self, Clear, 0x4100);
        self.laid.push((0, 0, 0));
        self.lay();
        let seen = self.read();
        let wrong = (0..TILE * TILE)
            .filter(|&i| {
                let p = all[i as usize];
                let cover = (p & 15) as i32;
                let want = [12, 8, 4].map(|at| ((p >> at & 15) as i32 * 17 * cover + 255 * (15 - cover)) / 15);
                let dot = seen[(i / TILE * self.width + i % TILE) as usize];
                // The speck itself is let off.
                !dot.iter().zip(want).all(|(a, b)| (*a as i32 - b).abs() <= 24)
            })
            .count();
        self.parts = wrong <= 3 && self.error() == 0;
        let word = if self.parts { "sent alone" } else { "not sent alone" };
        format!("tiles: parts are {word}, {wrong} dots wrong; {} and {} dots took {ms:.2} ms", MIDDLE.w * MIDDLE.h, CORNER.w * CORNER.h)
    }

    /// Lays the tiles over the picture.
    fn lay(&mut self) {
        if self.laid.is_empty() && self.evens.is_empty() {
            return;
        }
        let laid = std::mem::take(&mut self.laid);
        let evens = std::mem::take(&mut self.evens);
        self.corners.clear();
        for &(_, x, y) in &laid {
            for (i, j) in [(0, 1), (1, 1), (1, 0), (0, 0)] {
                let place = [((x + i * TILE) as f32).to_bits(), ((y + j * TILE) as f32).to_bits(), 0];
                let uv = [(i, 0), (j, 1)].map(|(c, way)| (c as f32 + self.nudge[way] / TILE as f32).to_bits());
                self.corners.push(Vertex { place, uv, rgba: [255; 4] });
            }
        }
        for &(rgba, x, y) in &evens {
            for (i, j) in [(0, 1), (1, 1), (1, 0), (0, 0)] {
                let place = [((x + i * TILE) as f32).to_bits(), ((y + j * TILE) as f32).to_bits(), 0];
                self.corners.push(Vertex { place, uv: [0; 2], rgba });
            }
        }
        // Pixels from the top left.
        let mut flat = [0f32; 16];
        (flat[0], flat[5], flat[10], flat[12], flat[13], flat[15]) =
            (2.0 / self.width as f32, -2.0 / self.height as f32, -1.0, -1.0, 1.0, 1.0);
        let flat = flat.map(f32::to_bits);
        const STILL: Matrix = [0x3F80_0000, 0, 0, 0, 0, 0x3F80_0000, 0, 0, 0, 0, 0x3F80_0000, 0, 0, 0, 0, 0x3F80_0000];
        call!(self, MatrixMode, PROJECTION);
        call!(self, LoadMatrixf, flat.as_ptr());
        call!(self, MatrixMode, MODELVIEW);
        call!(self, LoadMatrixf, STILL.as_ptr());
        self.depth(false);
        call!(self, SetState, FOG, 0);
        call!(self, SetState, CULL_FACE, 0);
        call!(self, SetState, BLEND, 1);
        self.point(self.corners.as_ptr());
        for (n, &(id, ..)) in laid.iter().enumerate() {
            self.bind(true, id);
            call!(self, DrawArrays, QUADS, n * 4, 4);
        }
        if !evens.is_empty() {
            self.bind(false, 0);
            for (n, part) in evens.chunks(PIECE as usize / 4).enumerate() {
                call!(self, DrawArrays, QUADS, laid.len() * 4 + n * PIECE as usize, part.len() * 4);
            }
        }
        call!(self, SetState, BLEND, 0);
        self.point(self.vertices.as_ptr());
    }
}

impl Gl for MiniGl {
    fn texture(&mut self, id: u16, level: u8, size: u16, pixels: &[u16]) {
        self.bind(false, id);
        // One texel is one byte each of red, green, blue and cover: the form every program for this library uses.
        self.rgba.clear();
        for &p in pixels {
            let (r, g, b) = (p >> 11, p >> 5 & 63, p & 31);
            self.rgba.extend_from_slice(&[(r << 3 | r >> 2) as u8, (g << 2 | g >> 4) as u8, (b << 3 | b >> 2) as u8, 255]);
        }
        let single = level == 0 && size <= 8;
        if level == 0 {
            let small = if single { NEAREST } else { NEAREST_MIPMAP_NEAREST };
            for (what, how) in [(0x2802, REPEAT), (0x2803, REPEAT), (0x2800, NEAREST), (0x2801, small)] {
                call!(self, TexParameteri, TEXTURE_2D, what, how);
            }
        }
        self.image(level as u32, size as u32);
        if single || size != 4 {
            return;
        }
        // The core's levels end at four texels; a card wants them down to one.
        for (level, size) in [(level as u32 + 1, 2usize), (level as u32 + 2, 1)] {
            let from = std::mem::take(&mut self.rgba);
            for (y, x) in (0..size).flat_map(|y| (0..size).map(move |x| (y, x))) {
                for c in 0..4 {
                    let of = |i: usize, j: usize| from[((y * 2 + j) * size * 2 + x * 2 + i) * 4 + c] as u16;
                    self.rgba.push(((of(0, 0) + of(1, 0) + of(0, 1) + of(1, 1)) / 4) as u8);
                }
            }
            self.image(level, size as u32);
        }
    }

    fn vertices(&mut self, all: Vec<Vertex>) {
        self.vertices = all;
        self.point(self.vertices.as_ptr());
    }

    fn repaint(&mut self, first: u32, colours: &[[u8; 4]]) {
        for (quad, c) in self.vertices[first as usize * 4..].chunks_exact_mut(4).zip(colours) {
            quad.iter_mut().for_each(|v| v.rgba = *c);
        }
    }
    fn replace(&mut self, first: u32, with: &[Vertex]) {
        self.vertices[first as usize * 4..][..with.len()].copy_from_slice(with);
    }

    fn begin(&mut self, projection: &Matrix, view: &Matrix, fog: &Fog) {
        self.sent = [0; 2];
        (self.fresh, self.spent) = (0, [Duration::ZERO; 3]);
        let c = fog.colour.map(|c| (c as f32 / 255.0).to_bits());
        let one = 1f32.to_bits();
        let colour = [c[0], c[1], c[2], one];
        call!(self, ClearColor, c[0], c[1], c[2], one);
        call!(self, DepthMask, 1);
        call!(self, Clear, 0x4100);
        call!(self, Fogfv, 0x0B66, colour.as_ptr());
        call!(self, Fogf, 0x0B63, fog.start);
        call!(self, Fogf, 0x0B64, fog.end);
        call!(self, SetState, FOG, 1);
        call!(self, SetState, CULL_FACE, 1);
        call!(self, MatrixMode, PROJECTION);
        call!(self, LoadMatrixf, projection.as_ptr());
        call!(self, MatrixMode, MODELVIEW);
        call!(self, LoadMatrixf, view.as_ptr());
    }

    fn depth(&mut self, on: bool) {
        call!(self, SetState, DEPTH_TEST, on);
        call!(self, DepthMask, on);
    }

    fn skin(&mut self, id: u16) {
        self.sent[0] += 1;
        self.bind(false, id);
    }

    fn model(&mut self, matrix: Option<&Matrix>) {
        self.sent[0] += 1;
        if std::mem::replace(&mut self.placed, matrix.is_some()) {
            call!(self, PopMatrix);
        }
        if let Some(m) = matrix {
            call!(self, PushMatrix);
            call!(self, MultMatrixf, m.as_ptr());
        }
    }

    fn quads(&mut self, first: u32, vertices: u32) {
        self.sent = [self.sent[0] + 1, self.sent[1] + vertices / 2];
        for from in (0..vertices).step_by(PIECE as usize) {
            call!(self, DrawArrays, QUADS, first + from, (vertices - from).min(PIECE));
        }
    }

    fn list(&mut self, quads: &[u32]) {
        self.sent = [self.sent[0] + 1, self.sent[1] + quads.len() as u32 * 2];
        for part in quads.chunks(PIECE as usize / 4) {
            self.corners_of.clear();
            self.corners_of.extend(part.iter().flat_map(|q| [q * 4, q * 4 + 1, q * 4 + 2, q * 4 + 3]));
            call!(self, DrawElements, QUADS, self.corners_of.len(), 0x1405, self.corners_of.as_ptr());
        }
    }

    fn tile(&mut self, id: u16, pixels: &[u16]) {
        let begun = Instant::now();
        let soft = self.widen(pixels.iter().copied());
        self.speck(soft);
        let at = id as usize;
        if self.hard.len() <= at {
            self.hard.resize(at + 1, false);
        }
        if self.form == Form::Anew && soft && self.hard[at] {
            let name = std::mem::take(&mut self.tiles[at]);
            call!(self, DeleteTextures, 1, &raw const name);
            self.hard[at] = false;
        }
        self.hard[at] |= !soft;
        if self.bind(true, id) {
            for (what, how) in [(0x2802, CLAMP), (0x2803, CLAMP), (0x2800, NEAREST), (0x2801, NEAREST)] {
                call!(self, TexParameteri, TEXTURE_2D, what, how);
            }
            call!(self, TexImage2D, TEXTURE_2D, 0, RGBA, TILE, TILE, 0, RGBA, BYTES, self.dots.as_ptr());
        } else {
            self.send(Area::new(0, 0, TILE, TILE));
        }
        self.fresh += 1;
        self.spent[0] += begun.elapsed();
    }

    fn part(&mut self, id: u16, pixels: &[u16], area: Area) {
        // Whole groups of four dots in a row.
        let (from, to) = (area.x & !3, (area.x + area.w + 3 & !3).min(TILE));
        let area = Area::new(from, area.y, to - from, area.h);
        // One that is not there yet goes over whole.
        if !self.parts || self.tiles.get(id as usize).is_none_or(|name| *name == 0) || area.w * area.h > TILE * TILE * 7 / 8 {
            return self.tile(id, pixels);
        }
        let begun = Instant::now();
        let rows = pixels.chunks_exact(TILE as usize).skip(area.y as usize).take(area.h as usize);
        let soft = self.widen(rows.flat_map(|row| row[from as usize..to as usize].iter().copied()));
        self.speck(soft);
        self.bind(true, id);
        self.send(area);
        self.fresh += 1;
        self.spent[0] += begun.elapsed();
    }

    fn flat(&mut self, id: u16, x: i32, y: i32) {
        self.laid.push((id, x, y));
    }

    fn even(&mut self, _: u16, colour: u16, x: i32, y: i32) {
        self.evens.push(([12, 8, 4, 0].map(|at| (colour >> at & 15) as u8 * 17), x, y));
    }

    fn end(&mut self) {
        let begun = Instant::now();
        self.lay();
        self.spent[1] = begun.elapsed();
        if std::mem::take(&mut self.keep) {
            self.kept = self.read();
        }
        let begun = Instant::now();
        call!(self, SwitchDisplay);
        self.spent[2] = begun.elapsed();
    }
}

impl Drop for MiniGl {
    fn drop(&mut self) {
        if self.context != 0 {
            for names in [&self.skins, &self.tiles] {
                for name in names.iter().filter(|n| **n != 0) {
                    call!(self, DeleteTextures, 1, slice::from_ref(name).as_ptr());
                }
            }
            held::forget(What::Context);
            call!(self, DeleteContext);
        }
        // Our window and screen, now that nothing draws in them.
        self.stage = None;
        unsafe { close_library(self.library, exec()) }
    }
}
