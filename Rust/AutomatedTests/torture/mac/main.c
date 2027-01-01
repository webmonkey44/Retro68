/* main.c -- runs the Rust torture tests (src/lib.rs).
 *
 * One test has a 40 KB stack frame: make the stack bigger than the
 * default first. Built with -DTEST_SHUTDOWN, the Mac shuts down
 * when done, for emulator runs driven by a script. */
#include <Memory.h>
#if defined(TEST_SHUTDOWN) && !TARGET_API_MAC_CARBON
#include <ShutDown.h>
#endif

int rust_main(void);

int main(void)
{
#if !TARGET_API_MAC_CARBON
    /* Carbon has no SetApplLimit; its stack is big enough. */
    SetApplLimit((Ptr)GetApplLimit() - 256 * 1024);
    MaxApplZone();
#endif
    int r = rust_main();
#if defined(TEST_SHUTDOWN) && !TARGET_API_MAC_CARBON
    ShutDwnPower();
#endif
    return r;
}
