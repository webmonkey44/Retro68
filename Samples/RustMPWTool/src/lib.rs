//! RustMPWTool: Samples/MPWTool in Rust.
//!
//! The MPW Shell points the low-memory global at 0x316 to a block
//! with argc/argv, the tool's exit code and a table of open files.
//! Writing to a file is a call through that table; file 1 is the
//! tool's standard output (the worksheet, or a redirection).
#![no_std]

use core::ptr::null_mut;
use macos_rt as _; // heap and panic handler

#[repr(C, packed(2))]
struct FsysTable {
    quit: usize,
    access: usize,
    close: usize,
    read: usize,
    write: unsafe extern "C" fn(*mut MpwFile),
    ioctl: usize,
}

#[repr(C, packed(2))]
struct MpwFile {
    flags: i16,
    err: i16,
    functions: *mut FsysTable,
    cookie: i32,
    count: i32,
    buffer: *const u8,
}

#[repr(C, packed(2))]
struct PgmInfo2 {
    magic2: i16,
    argc: i32,
    argv: *const *const u8,
    envp: *const *const u8,
    exit_code: i32,
    x: i32,
    y: i32,
    table_size: i16,
    ioptr: *mut MpwFile,
    devptr: usize,
}

#[repr(C, packed(2))]
struct PgmInfo {
    magic: u32,
    rest: *mut PgmInfo2,
}

const _: () = assert!(core::mem::size_of::<MpwFile>() == 20);
const _: () = assert!(core::mem::offset_of!(PgmInfo2, exit_code) == 0x0e);
const _: () = assert!(core::mem::offset_of!(PgmInfo2, table_size) == 0x1a);

/// MPW's block, or null when not run by the MPW Shell.
unsafe fn pgm_info() -> *mut PgmInfo2 {
    let p = core::ptr::read_volatile(0x316 as *const *mut PgmInfo);
    if p.is_null() || p as isize == -1 || (*p).magic != u32::from_be_bytes(*b"MPGM") {
        return null_mut();
    }
    let r = (*p).rest;
    if r.is_null() || (*r).magic2 != 0x5348 {
        return null_mut();
    }
    r
}

/// Write bytes to MPW file `fd` (0 in, 1 out, 2 diagnostics).
unsafe fn mpw_write(pgm: *mut PgmInfo2, fd: usize, s: &[u8]) {
    let f = (*pgm).ioptr.add(fd);
    (*f).count = s.len() as i32;
    (*f).buffer = s.as_ptr();
    let write = (*(*f).functions).write;
    write(f);
}

/// The tool. Returns the exit status MPW sees ({Status}).
#[no_mangle]
pub extern "C" fn rust_tool() -> i32 {
    unsafe {
        let pgm = pgm_info();
        if pgm.is_null() {
            return 1;
        }
        mpw_write(pgm, 1, b"Hello, world.\r");
        // The arguments, one per line (argv[0] is the tool's name).
        for i in 1..(*pgm).argc as usize {
            let a = *(*pgm).argv.add(i);
            let n = (0..).take_while(|&k| *a.add(k) != 0).count();
            mpw_write(pgm, 1, b"  ");
            mpw_write(pgm, 1, core::slice::from_raw_parts(a, n));
            mpw_write(pgm, 1, b"\r");
        }
    }
    0
}

/// Called by exit(): hand the status to MPW.
#[no_mangle]
pub extern "C" fn rust_tool_exit(status: i32) {
    unsafe {
        let pgm = pgm_info();
        if !pgm.is_null() {
            (*pgm).exit_code = status;
        }
    }
}
