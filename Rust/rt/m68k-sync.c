/* m68k-sync.c -- the __sync_* atomics for 68k Macs.
 *
 * The 68000 has no compare-and-swap, so LLVM (and GCC) turn atomic
 * operations into calls to __sync_* functions. Retro68's libgcc has
 * none, so a Rust program using atomics would not link. These do the
 * operation with interrupts masked: a Mac has one CPU, and the only
 * other code that can run in between is an interrupt (VBL task, Time
 * Manager, I/O completion). 68k Mac programs run in supervisor mode,
 * so they may set the interrupt mask.
 *
 * Built with -DM68K_SYNC_NO_MASK for tests under qemu-m68k's user mode,
 * where SR cannot be written (one thread there, nothing to mask).
 *
 * The names are LLVM's; it also wants max/min/umax/umin, which GCC
 * does not have.
 *
 * Values are taken as 32-bit arguments even for the 1- and 2-byte
 * forms: LLVM passes every integer argument in 4 bytes on the stack,
 * GCC would read a char or short from the wrong half (the rule in
 * README.md). Results come back in D0 either way.
 */
#include <stdint.h>

/* GCC knows these names as built-ins with void * arguments. */
#pragma GCC diagnostic ignored "-Wbuiltin-declaration-mismatch"

#ifdef M68K_SYNC_NO_MASK
#define LOCK()   unsigned short sr_ = 0; (void)sr_
#define UNLOCK() do { } while (0)
#else
#define LOCK()                                                          \
    unsigned short sr_;                                                 \
    __asm__ volatile("move.w %%sr, %0\n\tori.w #0x0700, %%sr"          \
                     : "=d"(sr_) : : "memory")
#define UNLOCK() __asm__ volatile("move.w %0, %%sr" : : "d"(sr_) : "memory")
#endif

#define FETCH_OP(name, op, n, T)                                        \
    T __sync_fetch_and_##name##_##n(volatile T *p, uint32_t v_)         \
    {                                                                   \
        T v = (T)v_;                                                    \
        LOCK();                                                         \
        T old = *p;                                                     \
        *p = op;                                                        \
        UNLOCK();                                                       \
        return old;                                                     \
    }                                                                   \
    T __sync_##name##_and_fetch_##n(volatile T *p, uint32_t v_)         \
    {                                                                   \
        T v = (T)v_;                                                    \
        LOCK();                                                         \
        T old = *p;                                                     \
        T new_ = op;                                                    \
        *p = new_;                                                      \
        UNLOCK();                                                       \
        (void)old;                                                      \
        return new_;                                                    \
    }

#define ALL(n, T, S)                                                    \
    FETCH_OP(add, old + v, n, T)                                        \
    FETCH_OP(sub, old - v, n, T)                                        \
    FETCH_OP(and, old & v, n, T)                                        \
    FETCH_OP(or, old | v, n, T)                                         \
    FETCH_OP(xor, old ^ v, n, T)                                        \
    FETCH_OP(nand, ~(old & v), n, T)                                    \
    FETCH_OP(max, (S)old > (S)v ? old : v, n, T)                        \
    FETCH_OP(min, (S)old < (S)v ? old : v, n, T)                        \
    FETCH_OP(umax, old > v ? old : v, n, T)                             \
    FETCH_OP(umin, old < v ? old : v, n, T)                             \
    T __sync_val_compare_and_swap_##n(volatile T *p, uint32_t expect_,  \
                                      uint32_t v_)                      \
    {                                                                   \
        T expect = (T)expect_, v = (T)v_;                               \
        LOCK();                                                         \
        T old = *p;                                                     \
        if (old == expect)                                              \
            *p = v;                                                     \
        UNLOCK();                                                       \
        return old;                                                     \
    }                                                                   \
    _Bool __sync_bool_compare_and_swap_##n(volatile T *p, uint32_t e,   \
                                           uint32_t v)                  \
    {                                                                   \
        return __sync_val_compare_and_swap_##n(p, e, v) == (T)e;        \
    }                                                                   \
    T __sync_lock_test_and_set_##n(volatile T *p, uint32_t v_)          \
    {                                                                   \
        T v = (T)v_;                                                    \
        LOCK();                                                         \
        T old = *p;                                                     \
        *p = v;                                                         \
        UNLOCK();                                                       \
        return old;                                                     \
    }                                                                   \
    void __sync_lock_release_##n(volatile T *p)                         \
    {                                                                   \
        *p = 0;                                                         \
    }

ALL(1, uint8_t, int8_t)
ALL(2, uint16_t, int16_t)
ALL(4, uint32_t, int32_t)

void __sync_synchronize(void)
{
    __asm__ volatile("" : : : "memory");
}
