/* main.c -- hands over to Rust (src/lib.rs). */
int rust_main(void);

int main(void)
{
    return rust_main();
}
