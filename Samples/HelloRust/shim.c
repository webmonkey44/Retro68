/*
 * shim.c -- the C side of HelloRust: main(), and Toolbox calls Rust
 * cannot make yet (on 68k they are inline A-line traps in the headers,
 * not functions to link against). Only 32-bit values cross between C
 * and Rust: see Rust/README.md.
 */
#include <MacMemory.h>
#include <Sound.h>
#include <Events.h>
#include <stdio.h>

long rust_main(void);

unsigned long shim_ticks(void) { return TickCount(); }
long shim_free_mem(void) { return FreeMem(); }
void shim_beep(void) { SysBeep(10); }

int main(void)
{
    long rc;

#if !TARGET_API_MAC_CARBON
    MaxApplZone();      /* grow the heap first, or FreeMem shows ~4 KB */
#endif
    rc = rust_main();
    printf("\n(rust_main returned %ld; press Return to quit)\n", rc);
    getchar();
    return (int)rc;
}
