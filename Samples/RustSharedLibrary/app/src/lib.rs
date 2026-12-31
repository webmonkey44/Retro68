//! The application: imports beep and is_computer_on from RustLibrary.
//! The Code Fragment Manager finds the library by its 'cfrg' name, in
//! the application's folder or the Extensions folder.
#![no_std]

use macos_rt::println;
use macos_sys::Boolean;

extern "C" {
    fn beep();
    fn is_computer_on() -> Boolean;
}

#[no_mangle]
pub extern "C" fn rust_main() -> i32 {
    // wait until computer is turned on ;-)
    while unsafe { is_computer_on() } == 0 {}
    println!("is_computer_on() says yes; beep() from the library:");
    unsafe { beep() };
    0
}
