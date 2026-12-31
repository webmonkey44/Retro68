//! A very simple custom window definition (WDEF): a frame 10 pixels
//! wide around the content, white when the window is active and gray
//! when not, with the title on a tab above it.
//!
//! Shared by the application (shell/) and the code resource
//! (resource/). A code resource has no QuickDraw globals of its own,
//! so the real ones are found through the application's A5 world.

use macos_sys::*;

/// The application's QuickDraw globals: CurrentA5 points to a pointer
/// to their last field, thePort.
unsafe fn qd() -> *mut QDGlobals {
    let a5 = LMGetCurrentA5() as *const usize;
    (*a5 + 4 - core::mem::size_of::<QDGlobals>()) as *mut QDGlobals
}

#[no_mangle]
pub unsafe extern "C" fn rust_wdef(_var: i32, window: WindowPtr, message: i32, param: i32) -> i32 {
    let peek = window as WindowPeek;
    let qd = qd();
    match message {
        x if x == kWindowMsgDraw => {
            let rgn = NewRgn();
            DiffRgn((*peek).strucRgn, (*peek).contRgn, rgn);
            FillRgn(rgn, if (*peek).hilited != 0 { &(*qd).white } else { &(*qd).ltGray });
            let save = (*(*qd).thePort).pnSize;
            if (*peek).hilited != 0 {
                PenSize(3, 3);
            }
            FrameRgn(rgn);
            PenSize(save.h, save.v);
            DisposeRgn(rgn);

            let r = (**(*peek).contRgn).rgnBBox;
            MoveTo(r.left, r.top - 10);
            let title = (*peek).titleHandle as Handle;
            HLock(title);
            DrawString(*(*peek).titleHandle);
            HUnlock(title);
        }
        x if x == kWindowMsgHitTest => {
            let p = Point { v: (param >> 16) as i16, h: param as i16 };
            if PtInRgn(p, (*peek).strucRgn) == 0 {
                return wNoHit;
            }
            return if PtInRgn(p, (*peek).contRgn) != 0 { wInContent } else { wInDrag };
        }
        x if x == kWindowMsgCalculateShape => {
            let mut r = (*window).portRect;
            let b = (*window).portBits.bounds;
            OffsetRect(&mut r, -b.left, -b.top);
            RectRgn((*peek).contRgn, &r);
            InsetRect(&mut r, -10, -10);
            RectRgn((*peek).strucRgn, &r);

            let title = (*peek).titleHandle as Handle;
            HLock(title);
            let width = (StringWidth(*(*peek).titleHandle) + 20).min(r.right - r.left - 10);
            HUnlock(title);

            let rgn = NewRgn();
            SetRectRgn(rgn, r.left, r.top - 20, r.left + width, r.top);
            UnionRgn(rgn, (*peek).strucRgn, (*peek).strucRgn);
            DisposeRgn(rgn);
        }
        _ => {} // initialize, clean up, grow box: nothing to do
    }
    0
}
