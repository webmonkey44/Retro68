//! The window definition (../wdef.rs) as a code resource, 'WDEF' 129.
#![no_std]

#[path = "../../wdef.rs"]
mod wdef;

/// No console here: a panic is a system error (bomb).
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        unsafe { macos_sys::SysError(32767) } // dsSysErr
    }
}
