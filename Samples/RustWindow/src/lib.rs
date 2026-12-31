//! RustWindow: a window, some QuickDraw and an event loop, in Rust.
//! Click the close box or press q to quit.
#![no_std]

use macos_rt as _; // heap and panic handler
use macos_sys::*;

const TITLE: &[u8] = macos_sys::pstr!(b"Rust on the Mac");
const LINE1: &[u8] = macos_sys::pstr!(b"Hello from Rust and the Toolbox.");
const LINE2: &[u8] = macos_sys::pstr!(b"Click: a dot. q or the close box: quit.");

/// QuickDraw's line bottleneck, in Rust: every LineTo in the window
/// comes here (a Pascal call, through macos-sys's trampoline) and is
/// drawn three pixels wide.
unsafe extern "C" fn thick_line(to: *const Point) {
    PenSize(3, 3);
    StdLine(*to);
    PenSize(1, 1);
}

static mut PROCS: core::mem::MaybeUninit<QDProcs> = core::mem::MaybeUninit::uninit();

unsafe fn draw(w: WindowPtr, clicks: &[(i16, i16)]) {
    SetPort(w);
    let mut r = (*w).portRect;
    EraseRect(&r);
    TextFont(0); // system font
    TextSize(12);
    MoveTo(16, 24);
    DrawString(LINE1.as_ptr());
    MoveTo(16, 42);
    DrawString(LINE2.as_ptr());
    InsetRect(&mut r, 12, 12);
    r.top += 44;
    PenSize(2, 2);
    FrameRect(&r);
    PenSize(1, 1);
    MoveTo(r.left, r.bottom);
    LineTo(r.right, r.top); // through thick_line
    InsetRect(&mut r, 30, 20);
    FrameOval(&r);
    for &(h, v) in clicks {
        let mut d = Rect { top: 0, left: 0, bottom: 0, right: 0 };
        SetRect(&mut d, h - 4, v - 4, h + 4, v + 4);
        PaintOval(&d);
    }
}

#[no_mangle]
pub extern "C" fn rust_main() -> i32 {
    unsafe {
        InitGraf(&raw mut qd.thePort);
        InitFonts();
        InitWindows();
        InitMenus();
        TEInit();
        InitDialogs(core::ptr::null());
        InitCursor();
        FlushEvents(everyEvent as i16, 0);

        let mut bounds = Rect { top: 0, left: 0, bottom: 0, right: 0 };
        SetRect(&mut bounds, 60, 60, 420, 300);
        let w = NewWindow(core::ptr::null_mut(), &bounds, TITLE.as_ptr(), 1,
                          documentProc as i16, -1isize as WindowPtr, 1, 0);

        let procs = &raw mut PROCS as *mut QDProcs;
        SetStdProcs(procs);
        (*procs).lineProc = QDLineProcPtr_from(thick_line) as QDLineUPP;
        (*w).grafProcs = procs;

        let mut clicks: [(i16, i16); 32] = [(0, 0); 32];
        let mut n = 0usize;
        let mut ev: EventRecord = core::mem::zeroed();
        loop {
            if WaitNextEvent(everyEvent as i16, &mut ev, 30, core::ptr::null_mut()) == 0 {
                continue;
            }
            match ev.what as i32 {
                x if x == mouseDown => {
                    let mut hit: WindowPtr = core::ptr::null_mut();
                    match FindWindow(ev.where_, &mut hit) as i32 {
                        p if p == inGoAway => {
                            if TrackGoAway(w, ev.where_) != 0 {
                                break;
                            }
                        }
                        p if p == inDrag => {
                            let screen = qd.screenBits.bounds;
                            DragWindow(w, ev.where_, &screen);
                        }
                        p if p == inContent => {
                            SetPort(w);
                            let mut pt = ev.where_;
                            GlobalToLocal(&mut pt);
                            clicks[n % clicks.len()] = (pt.h, pt.v);
                            n += 1;
                            let r = (*w).portRect;
                            InvalRect(&r);
                        }
                        _ => {}
                    }
                }
                x if x == keyDown => {
                    let c = (ev.message & charCodeMask) as u8;
                    if c == b'q' || c == b'Q' {
                        break;
                    }
                }
                x if x == updateEvt => {
                    let uw = ev.message as u32 as usize as WindowPtr;
                    BeginUpdate(uw);
                    draw(uw, &clicks[..n.min(clicks.len())]);
                    EndUpdate(uw);
                }
                _ => {}
            }
        }
        DisposeWindow(w);
    }
    0
}
