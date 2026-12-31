//! macos-rt -- the runtime under Rust programs for Classic Mac OS.
//!
//! Rust builds a static library; Retro68 links it into an application
//! with its own linker, libc and Toolbox libraries. This crate gives
//! that library what `std` would: output, a heap and a panic handler.
//! All three go through Retro68's C library, so nothing here talks to
//! the Toolbox directly yet.
//!
//! The rule at the C boundary: only 32-bit integers and pointers.
//! Retro68's GCC passes a `short` in two bytes on the stack, LLVM in
//! four, so a 16-bit argument would arrive in the wrong place.
#![no_std]

extern crate alloc;

use core::fmt;

extern "C" {
    fn write(fd: i32, buf: *const u8, n: u32) -> i32;
    fn malloc(n: u32) -> *mut u8;
    fn free(p: *mut u8);
    fn exit(code: i32) -> !;
    fn getchar() -> i32;
}

/// Text to the console (stdout of Retro68's RetroConsole).
pub fn print_str(s: &str) {
    unsafe {
        write(1, s.as_ptr(), s.len() as u32);
    }
}

pub struct Console;

impl fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        print_str(s);
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($a:tt)*) => {{ let _ = core::fmt::Write::write_fmt(&mut $crate::Console, format_args!($($a)*)); }};
}

#[macro_export]
macro_rules! println {
    () => { $crate::print_str("\n") };
    ($($a:tt)*) => {{ $crate::print!($($a)*); $crate::print_str("\n"); }};
}

/// The heap: Retro68's malloc, which takes memory from the
/// application heap. On 68k malloc aligns to 4 bytes; larger
/// alignments are made by over-allocating and storing the real block
/// just before the pointer handed out.
pub struct MacHeap;

unsafe impl core::alloc::GlobalAlloc for MacHeap {
    unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
        if l.align() <= 4 {
            return malloc(l.size().max(1) as u32);
        }
        let raw = malloc((l.size() + l.align() + 4) as u32);
        if raw.is_null() {
            return raw;
        }
        let p = ((raw as usize + 4 + l.align() - 1) & !(l.align() - 1)) as *mut u8;
        *(p as *mut *mut u8).offset(-1) = raw;
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: core::alloc::Layout) {
        if l.align() <= 4 {
            free(p)
        } else {
            free(*(p as *mut *mut u8).offset(-1))
        }
    }
}

#[global_allocator]
static HEAP: MacHeap = MacHeap;

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("\nRust panic: {}", info);
    println!("(press Return to quit)");
    unsafe {
        getchar();          // the console closes with the program
        exit(1)
    }
}
