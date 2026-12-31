//! RustLauncher: Samples/Launcher in Rust.
//!
//! Waits for a disk. If the disk holds exactly one application, it is
//! launched; the disk is ejected again the next time the launcher runs
//! (its refNum is kept in an 'LNCH' resource meanwhile). Any key quits.
#![no_std]

use core::ptr::null;
use macos_rt::println;
use macos_sys::*;

extern "C" {
    fn getchar() -> i32;
}

const LNCH: ResType = ostype(b"LNCH");

fn explain() {
    println!("*********************************************************");
    println!("This program is intended to make developing software");
    println!("using Retro68K and Mini vMac a little more convenient.");
    println!();
    println!("If you insert a disk that contains a single application");
    println!("(= drag a disk image created by Retro68K to this window),");
    println!("the application will be automatically launched and the");
    println!("disk image unmounted again afterwards.");
    println!();
    println!("It just saves a few repetitive clicks.");
    println!("*********************************************************");
}

unsafe fn eject_old_disk() {
    let h = GetResource(LNCH, 128);
    if !h.is_null() {
        let refnum = *(*h as *const i16);
        println!("Ejecting disk (refNum = {})", refnum);
        Eject(null(), refnum);
        UnmountVol(null(), refnum);
        RemoveResource(h);
    }
}

/// The name of the only application at the top of volume `vref`, or
/// None (after saying why).
unsafe fn only_app(vref: i16) -> Option<[u8; 256]> {
    let mut name = [0u8; 256];
    let mut best = [0u8; 256];
    let mut apps = 0;
    for i in 1.. {
        let mut pb: CInfoPBRec = core::mem::zeroed();
        pb.dirInfo.ioVRefNum = vref;
        pb.dirInfo.ioFDirIndex = i;
        pb.dirInfo.ioNamePtr = name.as_mut_ptr();
        if PBGetCatInfoSync(&mut pb) != 0 {
            break;
        }
        if pb.hFileInfo.ioFlFndrInfo.fdType == ostype(b"APPL") {
            let s = &name[1..1 + name[0] as usize];
            println!("Application: {}", core::str::from_utf8(s).unwrap_or("?"));
            best = name;
            apps += 1;
        }
    }
    match apps {
        0 => println!("No applications found on disk."),
        1 => return Some(best),
        _ => println!("Multiple applications found on disk."),
    }
    None
}

unsafe fn disk_inserted(msg: i32) -> bool {
    let refnum = msg as i16;
    let err = (msg >> 16) as i16;
    println!("Disk Inserted (refNum = {}, error = {})", refnum, err);
    if err != 0 {
        Eject(null(), refnum);
        return false;
    }
    let h = NewHandle(2);
    *(*h as *mut i16) = refnum;
    AddResource(h, LNCH, 128, pstr!(b"").as_ptr());
    SetVol(null(), refnum);

    let Some(name) = only_app(refnum) else {
        eject_old_disk();
        return false;
    };
    let mut lpb: LaunchParamBlockRec = core::mem::zeroed();
    lpb.reserved1 = name.as_ptr() as i32;
    lpb.launchBlockID = extendedBlock as i16;
    lpb.launchEPBLength = 6;
    lpb.launchControlFlags = 0xC000u16 as i16;
    println!("Launching...");
    let err = LaunchApplication(&mut lpb);
    println!("Still here after launch (err = {}). Press Enter to exit.", err);
    getchar();
    true
}

#[no_mangle]
pub extern "C" fn rust_main() -> i32 {
    unsafe {
        explain();
        eject_old_disk();
        println!("Insert a disk or hit any key to abort.");
        FlushEvents(everyEvent as i16, 0);
        loop {
            let mut e: EventRecord = core::mem::zeroed();
            GetNextEvent(everyEvent as i16, &mut e);
            match e.what as i32 {
                x if x == keyDown => return 0,
                x if x == diskEvt => {
                    if disk_inserted(e.message) {
                        return 0;
                    }
                }
                _ => {}
            }
        }
    }
}
