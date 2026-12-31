//! macos-rt -- the runtime under Rust programs for Classic Mac OS.
//!
//! Rust builds a static library; Retro68 links it into an application
//! with its own linker, libc and Toolbox libraries. This crate gives
//! that library what `std` would: output, a heap and a panic handler.
//! All three go through Retro68's C library. A panic in a program
//! without a console (any GUI application) is shown in a window.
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

/// The panic message, kept for a window when there is no console.
struct PanicText {
    buf: [u8; 512],
    len: usize,
}

impl fmt::Write for PanicText {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let n = s.len().min(self.buf.len() - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let mut t = PanicText { buf: [0; 512], len: 0 };
    let _ = fmt::Write::write_fmt(&mut t, format_args!("Rust panic: {}", info));
    unsafe {
        // write() fails (-1) when the program has no console.
        if write(1, b"\n".as_ptr(), 1) >= 0 {
            print_str(core::str::from_utf8_unchecked(&t.buf[..t.len]));
            println!("\n(press Return to quit)");
            getchar(); // the console closes with the program
        } else {
            panic_window(&t.buf[..t.len]);
        }
        exit(1)
    }
}

/// Show the panic message in a window until a click or a key.
unsafe fn panic_window(text: &[u8]) {
    use macos_sys::*;
    #[cfg(not(macos_carbon))]
    if qd.thePort.is_null() {
        // QuickDraw is not set up yet: panic before InitGraf.
        InitGraf(&raw mut qd.thePort);
        InitFonts();
        InitWindows();
        InitCursor();
    }
    let mut r = Rect { top: 60, left: 40, bottom: 200, right: 500 };
    let w = NewWindow(core::ptr::null_mut(), &r, pstr!(b"Rust panic").as_ptr(), 1,
                      dBoxProc as i16, -1isize as WindowPtr, 0, 0);
    SetPortWindowPort(w);
    TextFont(0);
    TextSize(12);
    GetWindowPortBounds(w, &mut r);
    // Wrap at 56 characters a line.
    let (mut y, mut rest) = (20i16, text);
    while !rest.is_empty() && y < r.bottom - 24 {
        let n = rest.len().min(56);
        let mut line = [0u8; 56];
        for (d, &c) in line.iter_mut().zip(&rest[..n]) {
            *d = if c < b' ' { b' ' } else { c }; // no control characters
        }
        MoveTo(10, y);
        DrawText(line.as_mut_ptr() as Ptr, 0, n as i16);
        rest = &rest[n..];
        y += 16;
    }
    MoveTo(10, r.bottom - 10);
    DrawString(pstr!(b"Click or press a key to quit.").as_ptr());
    #[cfg(macos_carbon)]
    QDFlushPortBuffer(GetWindowPort(w), core::ptr::null_mut());
    FlushEvents(everyEvent as i16, 0);
    let mut ev: EventRecord = core::mem::zeroed();
    loop {
        if WaitNextEvent(everyEvent as i16, &mut ev, 30, core::ptr::null_mut()) != 0
            && (ev.what as i32 == mouseDown || ev.what as i32 == keyDown) {
            break;
        }
    }
}
