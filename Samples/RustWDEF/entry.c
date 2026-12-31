/* entry.c -- the Pascal entry of the window definition; the work is
 * in wdef.rs (rust_wdef). The Window Manager calls a WDEF with Pascal
 * conventions, which Rust cannot declare.
 *
 * As a code resource, the code was loaded anywhere: it fixes its own
 * absolute addresses on each call (only the first one does work). */
#include <Windows.h>
#ifdef COMPILING_AS_CODE_RESOURCE
#include "Retro68Runtime.h"
#endif

long rust_wdef(long varCode, WindowPtr window, long message, long param);

pascal long MyWindowDefProc(short varCode, WindowRef window, short message, long param)
{
#ifdef COMPILING_AS_CODE_RESOURCE
    RETRO68_RELOCATE();
#endif
    return rust_wdef(varCode, window, message, param);
}
