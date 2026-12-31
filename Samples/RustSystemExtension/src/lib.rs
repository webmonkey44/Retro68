//! RustSystemExtension: Samples/SystemExtension in Rust.
//!
//! An INIT runs at startup, before the Finder, with no application
//! around it: no QuickDraw globals of its own, no console, no heap of
//! its own. It shows its icon in the row of startup icons, flashes a
//! second icon first, and is done.
#![no_std]

use macos_sys::*;

/// No console here: a panic is a system error (bomb).
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        unsafe { SysError(32767) } // dsSysErr
    }
}

#[no_mangle]
pub extern "C" fn rust_init() {
    unsafe {
        show_init_icon(130, false);
        Delay(20, core::ptr::null_mut());
        show_init_icon(128, true);
        Delay(40, core::ptr::null_mut());
    }
}

// ShowInitIcon, after the C version by Peter N Lewis, Jim Walker and
// François Pottier (1995). Every INIT that shows an icon shares the next
// position through four low-memory words, each checked with a checksum
// so that leftovers from elsewhere are not taken for a position.

const V_CHECKSUM: *mut u16 = 0x928 as *mut u16;
const V_COORD: *mut i16 = 0x92A as *mut i16;
const H_COORD: *mut i16 = 0x92C as *mut i16;
const H_CHECKSUM: *mut u16 = 0x92E as *mut u16;

fn checksum(x: i16) -> u16 {
    (x as u16).rotate_left(1) ^ 0x1021
}

/// QuickDraw globals of our own: A5 points just past them while we
/// draw, as QuickDraw expects.
#[repr(C, packed(2))]
struct QdStorage {
    qd: QDGlobals,
    qd_globals_ptr: i32,
}

/// Draw icon family `id` at the next startup-icon position; with
/// `advance`, the next INIT draws to the right of it.
pub unsafe fn show_init_icon(id: i16, advance: bool) {
    let mut qds: QdStorage = core::mem::zeroed();
    let old_a5 = SetA5(&raw mut qds.qd_globals_ptr as i32);
    InitGraf(&raw mut qds.qd.thePort);

    let mut env: SysEnvRec = core::mem::zeroed();
    SysEnvirons(curSysEnvVers as i16, &mut env);

    let screen = qds.qd.screenBits.bounds;
    let r = icon_rect(&screen);
    if env.systemVersion >= 0x0700 && env.hasColorQD != 0 {
        let mut port: CGrafPort = core::mem::zeroed();
        OpenCPort(&mut port);
        PlotIconID(&r, atNone as IconAlignmentType, ttNone as IconTransformType, id);
        CloseCPort(&mut port);
    } else {
        let mut port: GrafPort = core::mem::zeroed();
        OpenPort(&mut port);
        draw_bw_icon(id, &r);
        ClosePort(&mut port);
    }
    if advance {
        H_COORD.write_volatile(r.left + 40);
        V_COORD.write_volatile(r.top);
        H_CHECKSUM.write_volatile(checksum(r.left + 40));
        V_CHECKSUM.write_volatile(checksum(r.top));
    }
    SetA5(old_a5);
}

/// Where the icon goes: the shared position, wrapped to a new row
/// above when the screen is full.
unsafe fn icon_rect(screen: &Rect) -> Rect {
    if checksum(H_COORD.read_volatile()) != H_CHECKSUM.read_volatile() {
        H_COORD.write_volatile(8); // we are the first
    }
    if checksum(V_COORD.read_volatile()) != V_CHECKSUM.read_volatile() {
        V_COORD.write_volatile(screen.bottom - 40);
    }
    let (h, v) = (H_COORD.read_volatile(), V_COORD.read_volatile());
    let (left, top) = if h + 34 > screen.right { (8, v - 40) } else { (h, v) };
    Rect { top, left, bottom: top + 32, right: left + 32 }
}

/// The 'ICN#' (mask, then icon) with CopyBits: works on System 6 and
/// without Color QuickDraw.
unsafe fn draw_bw_icon(id: i16, r: &Rect) {
    let icon = Get1Resource(ostype(b"ICN#"), id);
    if icon.is_null() {
        return;
    }
    HLock(icon);
    let mut src = BitMap {
        baseAddr: (*icon).add(128),
        rowBytes: 4,
        bounds: Rect { top: 0, left: 0, bottom: 32, right: 32 },
    };
    let mut port: GrafPtr = core::ptr::null_mut();
    GetPort(&mut port);
    let mut dst = (*port).portBits;
    let b = src.bounds;
    CopyBits(&mut src, &mut dst, &b, r, srcBic as i16, core::ptr::null_mut());
    src.baseAddr = *icon;
    CopyBits(&mut src, &mut dst, &b, r, srcOr as i16, core::ptr::null_mut());
}
