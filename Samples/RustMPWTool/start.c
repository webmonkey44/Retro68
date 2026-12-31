/* start.c -- startup for an MPW tool written in Rust.
 *
 * As in Samples/MPWTool: MPW tools must return to the MPW Shell, so
 * exit() longjmps back here instead of calling ExitToShell. The tool
 * itself, and MPW's I/O, are in src/lib.rs (rust_tool).
 */
#include <setjmp.h>
#include <stdlib.h>
#include <Retro68Runtime.h>

int rust_tool(void);
void rust_tool_exit(int status);

static jmp_buf exit_buf;

void _exit(int status)
{
    rust_tool_exit(status);
    longjmp(exit_buf, 1);
}

void _start(void)
{
    RETRO68_RELOCATE();
    if (!setjmp(exit_buf)) {
        atexit(&Retro68CallDestructors);
        Retro68CallConstructors();
        exit(rust_tool());
    }
}
