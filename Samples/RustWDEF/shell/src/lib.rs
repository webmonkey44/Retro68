//! RustWDEF: Samples/WDEF (wdefshell.c) in Rust.
//!
//! A classic application with an Apple, File and Edit menu and desk
//! accessories. File opens four kinds of window: a plain document
//! window, a rounded one, and the custom window of ../wdef.rs twice:
//! built into this application and as a separate code resource.
//!
//! Unlike the C sample it handles Apple events: its SIZE resource
//! (shared with the C sample) says it understands them, and an
//! application that leaves the launch event unanswered stays in the
//! background on Mac OS 9.
#![no_std]

use core::ptr::null_mut;
use macos_rt as _; // heap and panic handler
use macos_sys::*;

#[path = "../../wdef.rs"]
mod wdef;

const MENU_APPLE: i16 = 128;
const MENU_FILE: i16 = 129;
const MENU_EDIT: i16 = 130;

const ITEM_ABOUT: i16 = 1;
const ITEM_NEW_DOC: i16 = 1;
const ITEM_NEW_ROUNDED: i16 = 2;
const ITEM_NEW_CUSTOM_STUB: i16 = 3;
const ITEM_NEW_CUSTOM_RES: i16 = 4;
const ITEM_CLOSE: i16 = 5;
const ITEM_QUIT: i16 = 7;

extern "C" {
    /// The built-in window definition's Pascal entry (entry.c); Pascal
    /// names are upper case.
    fn MYWINDOWDEFPROC();
}

/// Set by the 'quit' Apple event (the Finder's Shut Down, or a script).
static mut QUIT: bool = false;

/// The Apple event handler for 'oapp' (refcon 0) and 'quit' (1). The
/// SIZE resource says this application understands high-level events,
/// so it must take them: the Finder sends 'oapp' at launch.
unsafe extern "C" fn core_event(_e: *const AppleEvent, _reply: *mut AppleEvent, refcon: i32) -> i32 {
    if refcon == 1 {
        QUIT = true;
    }
    0
}

/// Apple events came with System 7; older systems have none.
unsafe fn init_apple_events() -> bool {
    let mut attr: LONGINT = 0;
    if Gestalt(ostype(b"evnt"), &mut attr) != 0 || attr & 1 == 0 {
        return false;
    }
    let h = AEEventHandlerProcPtr_from(core_event) as AEEventHandlerUPP;
    AEInstallEventHandler(kCoreEventClass as _, kAEOpenApplication as _, h, 0, 0);
    AEInstallEventHandler(kCoreEventClass as _, kAEQuitApplication as _, h, 1, 0);
    true
}

static mut INITIAL_RECT: Rect = Rect { top: 60, left: 20, bottom: 260, right: 400 };
static mut NEXT_RECT: Rect = Rect { top: 60, left: 20, bottom: 260, right: 400 };

unsafe fn make_new_window(title: *const u8, proc_id: i16) {
    let screen = qd.screenBits.bounds;
    if NEXT_RECT.bottom > screen.bottom || NEXT_RECT.right > screen.right {
        NEXT_RECT = INITIAL_RECT;
    }
    NewWindow(null_mut(), &raw const NEXT_RECT, title, 1, proc_id, -1isize as WindowPtr, 1, 0);
    OffsetRect(&raw mut NEXT_RECT, 15, 15);
}

/// 'WDEF' 128 is ten bytes of 68k code: move.l L1(pc),-(sp); rts;
/// L1: dc.l 0. Putting the address of our window definition at L1
/// makes the Window Manager call it like any WDEF resource.
unsafe fn init_custom_wdef() {
    let h = GetResource(ostype(b"WDEF"), 128);
    HLock(h);
    ((*h).add(6) as *mut usize).write_unaligned(MYWINDOWDEFPROC as *const () as usize);
}

unsafe fn window_kind(w: WindowPtr) -> i16 {
    (*(w as WindowPeek)).windowKind
}

unsafe fn show_about_box() {
    let w = GetNewWindow(128, null_mut(), -1isize as WindowPtr);
    let screen = qd.screenBits.bounds;
    let pr = (*w).portRect;
    MoveWindow(w, screen.right / 2 - pr.right / 2, screen.bottom / 2 - pr.bottom / 2, 0);
    ShowWindow(w);
    SetPort(w);

    let h = GetResource(ostype(b"TEXT"), 128);
    HLock(h);
    let mut r = (*w).portRect;
    InsetRect(&mut r, 10, 10);
    TETextBox(*h, GetHandleSize(h), &r, teJustLeft as i16);
    ReleaseResource(h);

    while Button() == 0 {}
    while Button() != 0 {}
    FlushEvents(everyEvent as i16, 0);
    DisposeWindow(w);
}

unsafe fn update_menus() {
    let w = FrontWindow();
    let m = GetMenu(MENU_FILE);
    if w.is_null() { DisableItem(m, ITEM_CLOSE) } else { EnableItem(m, ITEM_CLOSE) }

    // The Edit menu is for desk accessories (negative window kind).
    let m = GetMenu(MENU_EDIT);
    let da = !w.is_null() && window_kind(w) < 0;
    for item in [1, 3, 4, 5, 6] {
        if da { EnableItem(m, item) } else { DisableItem(m, item) }
    }
}

unsafe fn do_menu_command(cmd: i32) {
    let mut s = [0u8; 256];
    let (menu, item) = ((cmd >> 16) as i16, cmd as i16);
    match menu {
        MENU_APPLE if item == ITEM_ABOUT => show_about_box(),
        MENU_APPLE => {
            GetMenuItemText(GetMenu(MENU_APPLE), item, s.as_mut_ptr());
            OpenDeskAcc(s.as_ptr());
        }
        MENU_FILE => {
            let new = |n: i16, proc_id: i16| {
                let mut s = [0u8; 256];
                GetIndString(s.as_mut_ptr(), 128, n);
                make_new_window(s.as_ptr(), proc_id);
            };
            match item {
                ITEM_NEW_DOC => new(1, documentProc as i16),
                ITEM_NEW_ROUNDED => new(2, 16),
                ITEM_NEW_CUSTOM_STUB => new(3, 128 * 16), // WDEF 128: the stub
                ITEM_NEW_CUSTOM_RES => new(4, 129 * 16),  // WDEF 129: code resource
                ITEM_CLOSE => {
                    let w = FrontWindow();
                    if !w.is_null() {
                        if window_kind(w) < 0 {
                            CloseDeskAcc(window_kind(w));
                        } else {
                            DisposeWindow(w);
                        }
                    }
                }
                ITEM_QUIT => ExitToShell(),
                _ => {}
            }
        }
        MENU_EDIT => {
            SystemEdit(item - 1);
        }
        _ => {}
    }
    HiliteMenu(0);
}

unsafe fn do_update(w: WindowPtr) {
    SetPort(w);
    BeginUpdate(w);
    let mut r = Rect { top: 20, left: 20, bottom: 120, right: 120 };
    FrameOval(&r);
    OffsetRect(&mut r, 32, 32);
    FillRoundRect(&r, 16, 16, &raw const qd.ltGray);
    FrameRoundRect(&r, 16, 16);
    OffsetRect(&mut r, 32, 32);
    FillRect(&r, &raw const qd.gray);
    FrameRect(&r);
    MoveTo(100, 100);
    DrawString(pstr!(b"Hello, world.").as_ptr());
    EndUpdate(w);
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

        SetMenuBar(GetNewMBar(128));
        AppendResMenu(GetMenu(MENU_APPLE), ostype(b"DRVR"));
        DrawMenuBar();
        init_custom_wdef();
        let apple_events = init_apple_events();
        InitCursor();

        while !QUIT {
            let mut e: EventRecord = core::mem::zeroed();
            SystemTask();
            if GetNextEvent(everyEvent as i16, &mut e) == 0 {
                continue;
            }
            match e.what as i32 {
                x if x == keyDown => {
                    if e.modifiers as i32 & cmdKey != 0 {
                        update_menus();
                        do_menu_command(MenuKey((e.message & charCodeMask) as CharParameter));
                    }
                }
                x if x == mouseDown => {
                    let mut win: WindowPtr = null_mut();
                    match FindWindow(e.where_, &mut win) as i32 {
                        p if p == inGoAway => {
                            if TrackGoAway(win, e.where_) != 0 {
                                DisposeWindow(win);
                            }
                        }
                        p if p == inDrag => {
                            let screen = qd.screenBits.bounds;
                            DragWindow(win, e.where_, &screen);
                        }
                        p if p == inMenuBar => {
                            update_menus();
                            do_menu_command(MenuSelect(e.where_));
                        }
                        p if p == inContent => SelectWindow(win),
                        p if p == inSysWindow => SystemClick(&mut e, win),
                        _ => {}
                    }
                }
                x if x == updateEvt => do_update(e.message as u32 as usize as WindowPtr),
                x if x == kHighLevelEvent && apple_events => {
                    AEProcessAppleEvent(&mut e);
                }
                _ => {}
            }
        }
    }
    0
}
