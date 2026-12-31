//! RustDialog: Samples/Dialog in Rust.
//!
//! A modal dialog from 'DLOG' 128: an edit text, a check box, two
//! radio buttons and a Quit button with a default-button ring, which
//! is a user item drawn by `button_frame`.
#![no_std]

use core::ptr::null_mut;
use macos_rt as _; // heap and panic handler
use macos_sys::*;

/// Draws the thick round frame around item 1 (Quit). The Dialog
/// Manager calls it, through macos-sys's Pascal trampoline, whenever
/// the user item (2) needs drawing.
unsafe extern "C" fn button_frame(dlg: DialogPtr, _item: i32) {
    let mut kind: INTEGER = 0;
    let mut h: Handle = null_mut();
    let mut r: Rect = core::mem::zeroed();
    GetDialogItem(dlg, 1, &mut kind, &mut h, &mut r);
    InsetRect(&mut r, -4, -4);
    PenSize(3, 3);
    FrameRoundRect(&r, 16, 16);
}

/// The control handle of dialog item `n`.
unsafe fn control(dlg: DialogPtr, n: i16) -> ControlHandle {
    let mut kind: INTEGER = 0;
    let mut h: Handle = null_mut();
    let mut r: Rect = core::mem::zeroed();
    GetDialogItem(dlg, n, &mut kind, &mut h, &mut r);
    h as ControlHandle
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

        let dlg = GetNewDialog(128, null_mut(), -1isize as WindowPtr);
        InitCursor();
        SelectDialogItemText(dlg, 4, 0, 32767);

        let mut kind: INTEGER = 0;
        let mut h: Handle = null_mut();
        let mut r: Rect = core::mem::zeroed();
        GetDialogItem(dlg, 2, &mut kind, &mut h, &mut r);
        SetDialogItem(dlg, 2, kind, UserItemProcPtr_from(button_frame) as Handle, &r);

        let check = control(dlg, 5);
        let radio1 = control(dlg, 6);
        let radio2 = control(dlg, 7);
        SetControlValue(radio1, 1);

        loop {
            let mut item: INTEGER = 0;
            ModalDialog(core::ptr::null(), &mut item);
            match item {
                1 => break,
                5 => SetControlValue(check, (GetControlValue(check) == 0) as i16),
                6 | 7 => {
                    SetControlValue(radio1, (item == 6) as i16);
                    SetControlValue(radio2, (item == 7) as i16);
                }
                _ => {}
            }
        }
        FlushEvents(everyEvent as i16, -1);
    }
    0
}
