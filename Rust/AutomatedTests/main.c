/* main.c -- hands over to the generated Rust test (calls/rust). */
#ifdef TEST_SHUTDOWN
#include <ShutDown.h>
#endif

int rust_main(void);

int main(void)
{
    int r = rust_main();
#ifdef TEST_SHUTDOWN
    /* For emulator runs: power off when done (RETRO68_TEST_SHUTDOWN). */
    ShutDwnPower();
#endif
    return r;
}
