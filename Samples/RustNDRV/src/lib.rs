//! RustNDRV: the NDRV sample in Rust. A PowerPC native driver: the
//! Driver Loader reads TheDriverDescription and calls DoDriverIO.
//!
//! It loads only if some device in the Name Registry is called
//! "retro68,sample"; a driver for a real PCI card puts the name Open
//! Firmware gave the card there, e.g. "pci1234,5678". It answers
//! every request and does nothing.
//!
//! No macos-rt: a driver has no console and no application heap.
#![no_std]

use core::ffi::c_void;
use macos_sys::*;

const NDRV_TYPE_GENERIC: OSType = ostype(b"genr");
const DRIVER_VERSION: NumVersion = 0x0100_8000; // 1.0, final

// DoDriverIO's command codes and kinds (DriverServices; not in the
// free interfaces).
const OPEN: u32 = 0;
const CLOSE: u32 = 1;
const READ: u32 = 2;
const WRITE: u32 = 3;
const CONTROL: u32 = 4;
const STATUS: u32 = 5;
const INITIALIZE: u32 = 7;
const FINALIZE: u32 = 8;
const REPLACE: u32 = 9;
const SUPERSEDED: u32 = 10;
const IMMEDIATE: u32 = 4;

extern "C" {
    // DriverServicesLib
    fn IOCommandIsComplete(id: *mut c_void, result: OSErr) -> OSErr;
}

/// A Pascal string in a Str31.
const fn str31(s: &[u8]) -> Str31 {
    let mut p = [0u8; 32];
    p[0] = s.len() as u8;
    let mut i = 0;
    while i < s.len() {
        p[i + 1] = s[i];
        i += 1;
    }
    p
}

#[no_mangle]
pub static TheDriverDescription: DriverDescription = DriverDescription {
    driverDescSignature: kTheDescriptionSignature as OSType,
    driverDescVersion: kInitialDriverDescriptor as DriverDescVersion,
    driverType: DriverType { nameInfoStr: str31(b"retro68,sample"), version: DRIVER_VERSION },
    driverOSRuntimeInfo: DriverOSRuntime {
        driverRuntime: (kDriverIsLoadedUponDiscovery | kDriverIsOpenedUponLoad) as RuntimeOptions,
        driverName: str31(b".Retro68Sample"),
        driverDescReserved: [0; 8],
    },
    driverServices: DriverOSService {
        nServices: 1,
        service: [DriverServiceInfo {
            serviceCategory: kServiceCategoryNdrvDriver as OSType,
            serviceType: NDRV_TYPE_GENERIC,
            serviceVersion: DRIVER_VERSION,
        }],
    },
};

/// `contents` is a union of pointers (the parameter block, or the
/// initialize/finalize info); one register, so a pointer here.
#[no_mangle]
pub extern "C" fn DoDriverIO(
    _space: AddressSpaceID,
    id: *mut c_void,
    _contents: *mut c_void,
    code: u32,
    kind: u32,
) -> OSErr {
    let err = match code {
        INITIALIZE | REPLACE | FINALIZE | SUPERSEDED | OPEN | CLOSE => noErr,
        CONTROL => controlErr,
        STATUS => statusErr,
        READ => readErr,
        WRITE => writErr,
        _ => paramErr,
    } as OSErr;
    // Initialize, finalize, replace and supersede return their result;
    // an immediate request does too. Anything else is completed by
    // IOCommandIsComplete, whether it was made synchronously or not.
    if matches!(code, INITIALIZE | REPLACE | FINALIZE | SUPERSEDED) || kind & IMMEDIATE != 0 {
        return err;
    }
    unsafe { IOCommandIsComplete(id, err) }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
