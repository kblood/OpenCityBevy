//! BigMig's processor is Emu68, a program that translates 68k code a piece at a time into a store of 64 MB. This game is larger
//! than that store, so pieces are thrown out and translated again while it is played, which is quicker with shorter pieces.
//! How long they get stands in a control register of Emu68's own, which belongs to the whole machine: it is touched only where
//! Emu68 shows itself, and its old value is put back however the program ends. After a crash of the machine a restart does it.
//!
//! It shows itself in two ways. BigMig's Emu68 puts a board into the Amiga that no hardware has, with the driver of BigMig's hard
//! disk in it; the board's maker, product and serial number are asked for. Others hand the Amiga a tree of devices that names it.

use crate::stage::{Any, exec};
use std::{
    ptr::null_mut,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};

/// 68k instructions in a piece at most, in the top byte of the register. 0 there is 256, as Emu68 begins.
const SHORT: u32 = 128;
const LENGTH: u32 = 0xff00_0000;

unsafe extern "C" {
    #[link_name = "asm:jsr -498(%a6)|d0|a1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn open_resource(name: *const u8, exec: Any) -> Any;
    #[link_name = "asm:jsr -552(%a6)|d0|a1,d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn open_library(name: *const u8, version: u32, exec: Any) -> Any;
    #[link_name = "asm:jsr -414(%a6)|d0|a1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn close_library(library: Any, exec: Any);
    /// expansion.library: the next board of that maker and product after `old`, or null.
    #[link_name = "asm:jsr -72(%a6)|d0|a0,d0,d1,a6|d0,d1,a0,a1,fp0,fp1"]
    fn find_board(old: Any, maker: u32, product: u32, expansion: Any) -> Any;
    /// devicetree.resource: the node of that name, or null. Nothing has to be closed.
    #[link_name = "asm:jsr -6(%a6)|d0|a0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn open_key(name: *const u8, tree: Any) -> Any;
    /// exec's Supervisor, which wants the function in A5 and hands D0 through both ways.
    #[link_name = "asm:move.l %a5,-(%sp); move.l %a0,%a5; jsr -30(%a6); move.l (%sp)+,%a5|d0|a0,d0,a6|d0,d1,a0,a1,fp0,fp1"]
    fn supervisor(code: *const u16, value: u32, exec: Any) -> u32;
    /// In std: the function is called at the end of the program, however that comes.
    fn amiga_own(close: unsafe extern "C" fn(usize), value: usize) -> Any;
}

/// `movec JITCTRL,d0; rte` and `movec d0,JITCTRL; rte`. Any processor but Emu68 stops at them.
static READ: [u16; 3] = [0x4e7a, 0x00eb, 0x4e73];
static WRITE: [u16; 3] = [0x4e7b, 0x00eb, 0x4e73];
static OLD: AtomicU32 = AtomicU32::new(0);

/// The board with BigMig's hard disk, which is a part of Emu68: "bm" 1, serial number "BIGH".
const BOARD: (u32, u32, u32) = (0x626d, 1, 0x4249_4748);
/// Where a `ConfigDev` has the serial number of its board: in `cd_Rom`, `er_SerialNumber`.
const SERIAL: usize = 16 + 6;

/// How Emu68 shows itself, or none.
fn emu68() -> Option<&'static str> {
    unsafe {
        let expansion = open_library(c"expansion.library".as_ptr().cast(), 36, exec());
        if !expansion.is_null() {
            let board = find_board(null_mut(), BOARD.0, BOARD.1, expansion);
            let known = !board.is_null() && board.cast::<u8>().add(SERIAL).cast::<u32>().read_unaligned() == BOARD.2;
            close_library(expansion, exec());
            if known {
                return Some("BigMig's board");
            }
        }
        let tree = open_resource(c"devicetree.resource".as_ptr().cast(), exec());
        (!tree.is_null() && !open_key(c"/emu68".as_ptr().cast(), tree).is_null()).then_some("the tree of devices")
    }
}

unsafe extern "C" fn put_back(_: usize) {
    unsafe { supervisor(WRITE.as_ptr(), OLD.load(Relaxed), exec()) };
}

/// Has Emu68 make shorter pieces until the program ends, and says what was done. Once at the start.
pub fn shorten() -> String {
    let Some(shown) = emu68() else { return "pieces: no Emu68, nothing is set".into() };
    let old = unsafe { supervisor(READ.as_ptr(), 0, exec()) };
    let length = old >> 24;
    if length != 0 && length <= SHORT {
        return format!("pieces: Emu68 makes short ones already ({old:08x}), nothing is set");
    }
    OLD.store(old, Relaxed);
    if unsafe { amiga_own(put_back, 0) }.is_null() {
        return "pieces: no memory, nothing is set".into();
    }
    let new = old & !LENGTH | SHORT << 24;
    unsafe { supervisor(WRITE.as_ptr(), new, exec()) };
    format!("pieces: Emu68, known by {shown}, had {old:08x}, now {:08x}; put back at the end", unsafe {
        supervisor(READ.as_ptr(), 0, exec())
    })
}
