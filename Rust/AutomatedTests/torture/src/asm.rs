//! Inline asm on m68k (asm_experimental_arch), against a Rust version
//! of each instruction's meaning on other targets. Covers LLVM's M68k
//! assembler parser and encoder: instruction forms, addressing modes,
//! operand classes (reg, reg_data, reg_addr), inout and late outputs,
//! fixed registers, clobbers, condition codes and local labels.
//!
//! Only forms LLVM's assembler takes today. What it does not take
//! (swap, exg, abcd, dbra, addq, tst, clr...) is tracked by
//! asm-probe.sh, against GNU as.

use core::fmt::Write;
use core::hint::black_box as bb;

#[cfg(target_arch = "m68k")]
use core::arch::asm;

macro_rules! t {
    ($o:expr, $name:expr, $v:expr) => {
        let _ = writeln!($o, "asm {} {:?}", $name, $v);
    };
}

// Each test: fn NAME(inputs) -> outputs, m68k body and reference body.
macro_rules! both {
    (fn $name:ident($($a:ident: $t:ty),*) -> $r:ty { m68k: $m:block ref: $f:block }) => {
        #[inline(never)]
        #[allow(unused_mut, unused_assignments)]
        fn $name($(mut $a: $t),*) -> $r {
            #[cfg(target_arch = "m68k")]
            unsafe { $m }
            #[cfg(not(target_arch = "m68k"))]
            { $f }
        }
    };
}



both! { fn rol_imm(x: u32) -> u32 {
    m68k: { asm!("rol.l #5, {x}", x = inout(reg_data) x); x }
    ref: { x.rotate_left(5) }
} }

both! { fn ror_reg(x: u32, n: u32) -> u32 {
    m68k: { asm!("ror.l {n}, {x}", x = inout(reg_data) x, n = in(reg_data) n); x }
    ref: { x.rotate_right(n) }
} }

both! { fn add64(ah: u32, al: u32, bh: u32, bl: u32) -> (u32, u32) {
    m68k: {
        asm!("add.l {bl}, {al}", "addx.l {bh}, {ah}",
             al = inout(reg_data) al, ah = inout(reg_data) ah,
             bl = in(reg_data) bl, bh = in(reg_data) bh);
        (ah, al)
    }
    ref: {
        let s = (((ah as u64) << 32) | al as u64).wrapping_add(((bh as u64) << 32) | bl as u64);
        ((s >> 32) as u32, s as u32)
    }
} }

both! { fn mulu(a: u32, b: u32) -> u32 {
    m68k: { asm!("mulu {b}, {a}", a = inout(reg_data) a, b = in(reg_data) b); a }
    ref: { (a & 0xFFFF) * (b & 0xFFFF) }
} }

both! { fn divu(a: u32, b: u32) -> u32 {
    m68k: { asm!("divu {b}, {a}", a = inout(reg_data) a, b = in(reg_data) b); a }
    ref: { let d = b & 0xFFFF; (a / d) | (a % d) << 16 }
} }

both! { fn ext(x: u32) -> u32 {
    m68k: { asm!("ext.w {x}", "ext.l {x}", x = inout(reg_data) x); x }
    ref: { x as u8 as i8 as i32 as u32 }
} }

both! { fn neg_not(a: u32, b: u32) -> (u32, u32) {
    m68k: { asm!("neg.l {a}", "not.l {b}", a = inout(reg_data) a, b = inout(reg_data) b); (a, b) }
    ref: { (a.wrapping_neg(), !b) }
} }

both! { fn moveq() -> u32 {
    m68k: { let x: u32; asm!("moveq #-5, {x}", x = out(reg_data) x); x }
    ref: { -5i32 as u32 }
} }

both! { fn bset_mem(v: u8) -> u8 {
    m68k: {
        let mut b = v;
        let p = &raw mut b;
        asm!("bset #3, ({p})", "bclr #0, ({p})", p = in(reg_addr) p);
        b
    }
    ref: { (v | 8) & !1 }
} }

both! { fn btst_sne(x: u32, n: u32) -> u32 {
    m68k: {
        let r: u32;
        asm!("moveq #0, {r}", "btst {n}, {x}", "sne {r}",
             r = out(reg_data) r, n = in(reg_data) n, x = in(reg_data) x);
        r
    }
    ref: { if x & (1 << (n & 31)) != 0 { 0xFF } else { 0 } }
} }

both! { fn lea_index(a: u32, i: u32) -> u32 {
    m68k: {
        let r: u32;
        asm!("lea (6, {a}, {i}.l), {r}", a = in(reg_addr) a, i = in(reg_data) i, r = out(reg_addr) r);
        r
    }
    ref: { a.wrapping_add(6).wrapping_add(i) }
} }

both! { fn label_loop(s: u32, n: u32) -> u32 {
    m68k: {
        let mut acc = 0u32;
        let mut c = n;
        asm!("2:", "add.l {s}, {acc}", "sub.l #1, {c}", "bne 2b",
             acc = inout(reg_data) acc, c = inout(reg_data) c, s = in(reg_data) s);
        acc
    }
    ref: { s.wrapping_mul(n) }
} }


both! { fn movem(a: u32, b: u32) -> (u32, u32) {
    m68k: {
        asm!("movem.l %d3-%d4, -(%sp)", "moveq #0, %d3", "moveq #0, %d4", "movem.l (%sp)+, %d3-%d4",
             inout("d3") a, inout("d4") b);
        (a, b)
    }
    ref: { (a, b) }
} }

both! { fn mem_ops(p: *mut u32) -> () {
    m68k: {
        asm!("move.l ({p}), %d0", "add.l #1, %d0", "move.l %d0, (4, {p})", "add.l #3, (8, {p})",
             p = in(reg_addr) p, out("d0") _);
    }
    ref: { unsafe { *p.add(1) = (*p).wrapping_add(1); *p.add(2) = (*p.add(2)).wrapping_add(3); } }
} }

both! { fn postinc_copy(s: *const u8, d: *mut u8) -> () {
    m68k: {
        let (mut s, mut d) = (s, d);
        asm!("move.b ({s})+, ({d})+", "move.b ({s})+, ({d})+", "move.w ({s})+, ({d})+",
             s = inout(reg_addr) s, d = inout(reg_addr) d);
    }
    ref: { unsafe { core::ptr::copy_nonoverlapping(s, d, 4); } }
} }

// Values live in callee-saved and scratch registers around asm that
// clobbers every scratch register the C ABI has.
both! { fn clobbers(a: u32, b: u32, c: u32) -> u32 {
    m68k: {
        asm!("moveq #1, %d0", "moveq #2, %d1", "moveq #3, %d2", "move.l %d0, %a0", "move.l %d1, %a1",
             out("d0") _, out("d1") _, out("d2") _, out("a0") _, out("a1") _);
        a.wrapping_mul(3) ^ b.rotate_left(7) ^ c
    }
    ref: { a.wrapping_mul(3) ^ b.rotate_left(7) ^ c }
} }

// out: written while inputs are still read, so it gets its own
// register. lateout: written last, so it may share one with an input.
both! { fn lateout(a: u32, b: u32) -> (u32, u32) {
    m68k: {
        let (x, y): (u32, u32);
        asm!("move.l {a}, {x}", "add.l {b}, {x}", "move.l {b}, %d0", "sub.l {a}, %d0", "move.l %d0, {y}",
             a = in(reg_data) a, b = in(reg_data) b, x = out(reg_data) x, y = lateout(reg_data) y,
             out("d0") _);
        (x, y)
    }
    ref: { (a.wrapping_add(b), b.wrapping_sub(a)) }
} }

both! { fn const_op(x: u32) -> u32 {
    m68k: { asm!("add.l #{k}, {x}", "eori.l #{m}, {x}", x = inout(reg_data) x, k = const 1000, m = const 0x5A5A); x }
    ref: { x.wrapping_add(1000) ^ 0x5A5A }
} }

#[inline(never)]
pub fn run(o: &mut dyn Write) {
    t!(o, "rol", rol_imm(bb(0x8000_0001)));
    t!(o, "ror", ror_reg(bb(0x0000_00F1), bb(4)));
    t!(o, "add64", add64(bb(1), bb(0xFFFF_FFFF), bb(2), bb(1)));
    t!(o, "mulu", mulu(bb(0x0003_FFFF), bb(0x1234_FFFE)));
    t!(o, "divu", divu(bb(100000), bb(7)));
    t!(o, "ext", ext(bb(0x1234_56F0)));
    t!(o, "neg not", neg_not(bb(5), bb(0x0F0F_0F0F)));
    t!(o, "moveq", moveq());
    t!(o, "bset", bset_mem(bb(0x81)));
    t!(o, "btst", (btst_sne(bb(0x10), bb(4)), btst_sne(bb(0x10), bb(3))));
    t!(o, "lea", lea_index(bb(0x1000), bb(0x20)));
    t!(o, "loop", label_loop(bb(7), bb(4)));
    t!(o, "movem", movem(bb(0xAAAA), bb(0x5555)));
    let mut m = [bb(41u32), 0, 10];
    mem_ops(m.as_mut_ptr());
    t!(o, "mem", m);
    // Word moves need even addresses on a 68000: u16 buffers.
    let s = [bb(0x0102u16).to_be(), 0x0304u16.to_be()];
    let mut d = [0u16; 3];
    postinc_copy(s.as_ptr() as *const u8, d.as_mut_ptr() as *mut u8);
    let b = unsafe { core::slice::from_raw_parts(d.as_ptr() as *const u8, 6) };
    t!(o, "postinc", b);
    t!(o, "clobbers", clobbers(bb(11), bb(22), bb(33)));
    t!(o, "lateout", lateout(bb(100), bb(30)));
    t!(o, "const", const_op(bb(1)));
}
