/* m68000-mul.c -- the 68020 32-bit multiply, emulated on a 68000.
 *
 * LLVM's m68k backend (up to at least LLVM 23) turns a checked 32-bit
 * multiply (Rust's checked_mul, overflowing_mul, and the size checks
 * in Vec and Layout) into MULU.L/MULS.L even for -Ctarget-cpu=M68000.
 * A 68000 or 68010 stops there with "illegal instruction".
 *
 * Until LLVM is fixed, this catches the illegal-instruction exception,
 * does the multiply, sets the flags and goes on after the instruction.
 * Anything else goes to the handler that was there before. It is put
 * in place before main, only on a 68000 or 68010 (CPUFlag), and taken
 * out again at exit. On a 68020 or later it is never installed.
 *
 * rust_link() adds this file to every Rust application for 68k.
 */
#include <stdint.h>
#include <stdlib.h>

#define VEC_ILLEGAL ((volatile uint32_t *)0x10)
#define CPU_FLAG    (*(volatile uint8_t *)0x12F)

uint32_t macos_rt_old_illegal;
void macos_rt_illegal(void);

/* d0-d7/a0-a6 pushed, then the 68000 exception frame: SR, PC. */
__asm__(
    "    .text\n"
    "    .globl macos_rt_illegal\n"
    "macos_rt_illegal:\n"
    "    moveml %d0-%d7/%a0-%a6,%sp@-\n"
    "    pea %sp@(60)\n"                /* the frame: SR, then PC */
    "    pea %sp@(4)\n"                 /* the saved registers */
    "    jsr macos_rt_mul\n"
    "    addql #8,%sp\n"
    "    tstl %d0\n"
    "    moveml %sp@+,%d0-%d7/%a0-%a6\n"   /* leaves the flags alone */
    "    beqs 1f\n"
    "    rte\n"
    "1:  movel macos_rt_old_illegal,%sp@-\n"
    "    rts\n");

static uint32_t rd32(uint32_t a)
{
    const volatile uint16_t *p = (const volatile uint16_t *)a;
    return ((uint32_t)p[0] << 16) | p[1];
}

static uint16_t rd16(uint32_t a) { return *(const volatile uint16_t *)a; }

/* r: d0-d7 then a0-a6. f: SR, PC high, PC low. 1 = done. */
int macos_rt_mul(uint32_t *r, uint16_t *f)
{
    uint32_t pc = ((uint32_t)f[1] << 16) | f[2];
    uint16_t op = rd16(pc), ext;
    unsigned mode = (op >> 3) & 7, reg = op & 7, len = 4;
    unsigned dl, dh;
    uint32_t src, lo, hi;
    uint16_t sr;
    int v = 0;

    if ((op & 0xFFC0) != 0x4C00) return 0;        /* not MULx.L */
    ext = rd16(pc + 2);
    if (ext & 0x83F8) return 0;
    if (mode >= 2 && mode <= 6 && reg == 7) return 0;   /* (sp): leave it */
    switch (mode) {
    case 0: src = r[reg]; break;
    case 2: src = rd32(r[8 + reg]); break;
    case 3: src = rd32(r[8 + reg]); r[8 + reg] += 4; break;
    case 4: r[8 + reg] -= 4; src = rd32(r[8 + reg]); break;
    case 5: src = rd32(r[8 + reg] + (int16_t)rd16(pc + 4)); len = 6; break;
    case 7:
        switch (reg) {
        case 0: src = rd32((uint32_t)(int32_t)(int16_t)rd16(pc + 4)); len = 6; break;
        case 1: src = rd32(rd32(pc + 4)); len = 8; break;
        case 2: src = rd32(pc + 4 + (int16_t)rd16(pc + 4)); len = 6; break;
        case 4: src = rd32(pc + 4); len = 8; break;
        default: return 0;
        }
        break;
    default: return 0;
    }
    dl = (ext >> 12) & 7;
    dh = ext & 7;
    if (ext & 0x0800) {
        int64_t p = (int64_t)(int32_t)src * (int32_t)r[dl];
        lo = (uint32_t)p;
        hi = (uint32_t)((uint64_t)p >> 32);
        v = p != (int64_t)(int32_t)lo;
    } else {
        uint64_t p = (uint64_t)src * r[dl];
        lo = (uint32_t)p;
        hi = (uint32_t)(p >> 32);
        v = hi != 0;
    }
    sr = f[0] & ~0x000F;                            /* X stays */
    if (ext & 0x0400) {                             /* 64-bit result */
        r[dh] = hi;
        r[dl] = lo;
        if (hi & 0x80000000UL) sr |= 8;
        if (!hi && !lo) sr |= 4;
    } else {
        r[dl] = lo;
        if (lo & 0x80000000UL) sr |= 8;
        if (!lo) sr |= 4;
        if (v) sr |= 2;
    }
    f[0] = sr;
    pc += len;
    f[1] = (uint16_t)(pc >> 16);
    f[2] = (uint16_t)pc;
    return 1;
}

static void macos_rt_mul_off(void)
{
    if (*VEC_ILLEGAL == (uint32_t)macos_rt_illegal)
        *VEC_ILLEGAL = macos_rt_old_illegal;
}

__attribute__((constructor)) static void macos_rt_mul_on(void)
{
    if (CPU_FLAG >= 2) return;                      /* 68020 or later */
    macos_rt_old_illegal = *VEC_ILLEGAL;
    *VEC_ILLEGAL = (uint32_t)macos_rt_illegal;
    atexit(macos_rt_mul_off);
}
