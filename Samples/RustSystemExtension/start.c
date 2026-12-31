/* start.c -- entry of the INIT. The System calls offset 0 of the code
 * resource; Retro68 puts _start there. The code must first fix its
 * own absolute addresses (it was loaded anywhere), then src/lib.rs
 * does the work. */
#include "Retro68Runtime.h"

void rust_init(void);

void _start(void)
{
    RETRO68_RELOCATE();
    Retro68CallConstructors();
    rust_init();
    Retro68FreeGlobals();
}
