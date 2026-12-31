// Carbon's accessors, on both APIs.
//
// Carbon hides the Toolbox records; programs read them through calls
// such as GetWindowPort and GetPortBounds. Classic has the records but
// not (all of) the calls. The classic versions here read the records
// directly, as Apple's CarbonAccessors.o does, so one source builds
// for 68k, PowerPC and Carbon.
//
// Items here shadow the generated ones of the same name. The rest of
// the calls Carbon adds (EnableMenuItem, InvalWindowRect...) are in
// generated.rs, from Multiverse.h.

// ---- classic versions of calls the free interfaces give Carbon only ----

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetWindowPort(w: WindowRef) -> CGrafPtr {
    w as CGrafPtr
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetPortBounds(p: CGrafPtr, r: *mut Rect) {
    *r = (*(p as GrafPtr)).portRect;
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetPortVisibleRegion(p: CGrafPtr, rgn: RgnHandle) {
    generated::CopyRgn((*(p as GrafPtr)).visRgn, rgn);
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetPortBitMapForCopyBits(p: CGrafPtr) -> *mut BitMap {
    &raw mut (*(p as GrafPtr)).portBits
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetPortTextFont(p: CGrafPtr) -> i16 {
    (*(p as GrafPtr)).txFont
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetPortTextSize(p: CGrafPtr) -> i16 {
    (*(p as GrafPtr)).txSize
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetPortTextFace(p: CGrafPtr) -> i16 {
    (*(p as GrafPtr)).txFace as i16
}

/// Classic draws to the screen at once: nothing to flush.
#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn QDFlushPortBuffer(_p: CGrafPtr, _rgn: RgnHandle) {}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetRegionBounds(rgn: RgnHandle, r: *mut Rect) {
    *r = (**rgn).rgnBBox;
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetQDGlobalsScreenBits(bm: *mut BitMap) {
    *bm = qd.screenBits;
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetGrayRgn() -> RgnHandle {
    generated::LMGetGrayRgn()
}

#[cfg(not(macos_carbon))]
pub unsafe fn InvalWindowRect(w: WindowRef, r: *const Rect) {
    let mut old: GrafPtr = core::ptr::null_mut();
    generated::GetPort(&mut old);
    generated::SetPort(w);
    generated::InvalRect(r);
    generated::SetPort(old);
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn EnableMenuItem(mh: MenuHandle, item: INTEGER) {
    generated::EnableItem(mh, item);
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn DisableMenuItem(mh: MenuHandle, item: INTEGER) {
    generated::DisableItem(mh, item);
}

// ---- calls the free interfaces do not have at all ----
//
// Carbon: straight to CarbonLib. Every argument is a pointer, and
// PowerPC passes those the same way in C and Pascal, so no glue.

#[cfg(macos_carbon)]
mod carbon_only {
    use super::*;
    extern "C" {
        pub fn GetDialogWindow(d: DialogRef) -> WindowRef;
        pub fn GetDialogFromWindow(w: WindowRef) -> DialogRef;
        pub fn GetDialogPort(d: DialogRef) -> CGrafPtr;
        pub fn GetWindowFromPort(p: CGrafPtr) -> WindowRef;
        pub fn GetPortGrafProcs(p: CGrafPtr) -> CQDProcsPtr;
        pub fn SetPortGrafProcs(p: CGrafPtr, procs: CQDProcsPtr);
        pub fn GetQDGlobalsArrow(c: *mut Cursor) -> *mut Cursor;
        pub fn GetQDGlobalsThePort() -> CGrafPtr;
    }
}
#[cfg(macos_carbon)]
pub use carbon_only::{
    GetDialogFromWindow, GetDialogPort, GetDialogWindow, GetPortGrafProcs,
    GetQDGlobalsArrow, GetQDGlobalsThePort, GetWindowFromPort, SetPortGrafProcs,
};

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetDialogWindow(d: DialogRef) -> WindowRef {
    d
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetDialogFromWindow(w: WindowRef) -> DialogRef {
    w
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetDialogPort(d: DialogRef) -> CGrafPtr {
    d as CGrafPtr
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetWindowFromPort(p: CGrafPtr) -> WindowRef {
    p as WindowRef
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetPortGrafProcs(p: CGrafPtr) -> CQDProcsPtr {
    (*p).grafProcs
}

/// A classic GrafPort and CGrafPort keep grafProcs at the same place.
#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn SetPortGrafProcs(p: CGrafPtr, procs: CQDProcsPtr) {
    (*p).grafProcs = procs;
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetQDGlobalsArrow(c: *mut Cursor) -> *mut Cursor {
    *c = qd.arrow;
    c
}

#[cfg(not(macos_carbon))]
#[inline]
pub unsafe fn GetQDGlobalsThePort() -> CGrafPtr {
    qd.thePort as CGrafPtr
}
