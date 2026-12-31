/* main.c -- hands over to Rust (app/src/lib.rs), then waits, so the
 * console window stays up. */
#include <stdio.h>

int rust_main(void);

int main(void)
{
    int r = rust_main();
    printf("\nPress Return to quit.\n");
    getchar();
    return r;
}
