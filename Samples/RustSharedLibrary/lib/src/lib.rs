//! RustLibrary: a PowerPC shared library (a CFM import library) in
//! Rust. It exports the two functions of the C sample's library
//! (../SharedLibrary/library.h); library.exp lists them.
#![no_std]

extern crate macos_rt;
use macos_sys::*;

/// Beeps.
#[no_mangle]
pub extern "C" fn beep() {
    unsafe { SysBeep(20) };
}

/// For compatibility with BeOS ;-) True if the computer is on.
#[no_mangle]
pub extern "C" fn is_computer_on() -> Boolean {
    1
}
