//! The torture tests as a bare m68k Linux program, for qemu-m68k
//! (-cpu m68000, m68020, m68040...): quick to run, no Mac needed.
#![no_std]
#![feature(asm_experimental_arch)]

use core::arch::asm;

fn sys3(n: u32, a: u32, b: u32, c: u32) -> u32 {
    let r: u32;
    unsafe { asm!("trap #0", inlateout("d0") n => r, in("d1") a, in("d2") b, in("d3") c) };
    r
}

struct Out;
impl core::fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        sys3(4, 1, s.as_ptr() as u32, s.len() as u32);
        Ok(())
    }
}

struct Bump;
static mut HEAP: [u8; 1 << 20] = [0; 1 << 20];
static mut TOP: usize = 0;
unsafe impl core::alloc::GlobalAlloc for Bump {
    unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
        let a = l.align().max(4);
        TOP = (TOP + a - 1) & !(a - 1);
        let r = (&raw mut HEAP as *mut u8).add(TOP);
        TOP += l.size();
        if TOP > 1 << 20 {
            sys3(4, 1, b"heap full\n".as_ptr() as u32, 10);
            sys3(1, 3, 0, 0);
        }
        r
    }
    unsafe fn dealloc(&self, _: *mut u8, _: core::alloc::Layout) {}
}
#[global_allocator]
static A: Bump = Bump;

#[panic_handler]
fn panic(i: &core::panic::PanicInfo) -> ! {
    let _ = core::fmt::Write::write_fmt(&mut Out, format_args!("panic: {}\n", i));
    sys3(1, 2, 0, 0);
    loop {}
}

// Where a Mac has newlib's.
#[no_mangle]
pub extern "C" fn abort() -> ! {
    sys3(1, 134, 0, 0);
    loop {}
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    torture::run(&mut Out);
    sys3(1, 0, 0, 0);
    loop {}
}
