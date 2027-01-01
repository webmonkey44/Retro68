//! The torture tests as a Mac application: results go to the file
//! "out", as LaunchAPPL expects.
#![no_std]

use macos_rt as _;

extern "C" {
    fn fopen(name: *const u8, mode: *const u8) -> *mut u8;
    fn fwrite(p: *const u8, size: usize, n: usize, f: *mut u8) -> usize;
    fn fclose(f: *mut u8) -> i32;
}

struct Out(*mut u8);
impl core::fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        unsafe { fwrite(s.as_ptr(), 1, s.len(), self.0) };
        Ok(())
    }
}

#[no_mangle]
pub extern "C" fn rust_main() -> i32 {
    let f = unsafe { fopen(b"out\0".as_ptr(), b"w\0".as_ptr()) };
    if f.is_null() {
        return 1;
    }
    torture::run(&mut Out(f));
    unsafe { fclose(f) };
    0
}
