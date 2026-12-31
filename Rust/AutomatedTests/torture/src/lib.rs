//! torture -- Rust code aimed at the weak spots of LLVM's M68k backend.
//!
//! Pure Rust: the same code runs on the build host (the reference) and
//! on the Mac (or qemu-m68k); the output must be the same, line for
//! line. Inputs go through black_box, so the work is done at run time
//! by the code under test, not folded away by the compiler.
//!
//! The areas: indexing (the 68000 has no scaled index), odd addresses
//! (the 68000 faults on a word access at one), stack frames past 32 KB
//! (16-bit displacements), shifts, bit counts, arithmetic at every
//! width with overflow checks, soft floats and their formatting, big
//! structs by value, many arguments, jump tables, trait objects,
//! atomics (no CAS on a 68000), register pressure, alloc, and inline
//! asm (asm.rs; m68k only, with a Rust reference elsewhere).
#![no_std]
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

extern crate alloc;

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;
use core::hint::black_box as bb;

mod asm;

macro_rules! p {
    ($o:expr, $name:expr, $v:expr) => {
        let _ = writeln!($o, "{} {:?}", $name, $v);
    };
}

// Each area is a function of its own: inlined into one, they make a
// function past 32 KB, and LLVM cannot branch that far on a 68000
// (asm-probe.sh shows it; llc stops with "Cannot relax").
pub fn run(o: &mut dyn Write) {
    let _ = writeln!(o, "== torture");
    indexing(o);
    unaligned(o);
    big_frame(o);
    shifts(o);
    bits(o);
    arith(o);
    wide(o);
    floats(o);
    fmt(o);
    structs(o);
    dispatch(o);
    switches(o);
    collections(o);
    atomics(o);
    pressure(o);
    asm::run(o);
    let _ = writeln!(o, "== end");
}

// ---- indexing: base + index * size --------------------------------------

#[inline(never)]
fn idx_sum<T: Copy + Into<i64>>(a: &[T], step: usize) -> i64 {
    let mut s = 0i64;
    let mut i = bb(0usize);
    while i < a.len() {
        s = s.wrapping_mul(31).wrapping_add(a[i].into());
        i += step;
    }
    s
}

#[inline(never)]
fn indexing(o: &mut dyn Write) {
    let mut w = [0u32; 64];
    let mut h = [0i16; 64];
    let mut q = [0i64; 16];
    for i in 0..bb(64usize) {
        w[i] = (i as u32).wrapping_mul(0x01010101) ^ 0xA5A5_0000;
        h[i] = (i as i16 - 32) * 1000;
    }
    for i in 0..bb(16usize) {
        q[i] = -(i as i64) << 40 | i as i64;
    }
    p!(o, "idx u32", idx_sum(&w, bb(1)));
    p!(o, "idx i16", idx_sum(&h, bb(3)));
    p!(o, "idx i64", idx_sum(&q, bb(1)));
    let k = bb(37usize);
    w[k] = w[k - 1].wrapping_add(w[k + 1]);
    p!(o, "idx write", (w[k], w[bb(63)], h[bb(5)]));
    let mut m = [[0u16; 9]; 7];
    for r in 0..bb(7usize) {
        for c in 0..bb(9usize) {
            m[r][c] = (r * 100 + c) as u16;
        }
    }
    p!(o, "idx 2d", (m[bb(3)][bb(8)], m[bb(6)][bb(0)]));
}

// ---- odd addresses -------------------------------------------------------

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Packed {
    a: u8,
    b: u32,
    c: u16,
    d: u64,
    e: i16,
}

#[inline(never)]
fn unaligned(o: &mut dyn Write) {
    let mut s = Packed { a: bb(1), b: bb(0x11223344), c: bb(0x5566), d: bb(0x778899AABBCCDDEE), e: bb(-2) };
    s.b = s.b.wrapping_add(bb(1));
    s.d ^= bb(0xFF);
    let (b, c, d, e) = (s.b, s.c, s.d, s.e);
    p!(o, "packed", (s.a, b, c, d, e));
    let mut buf = [0u8; 32];
    for i in 0..32 {
        buf[i] = i as u8 * 7;
    }
    let off = bb(3usize);
    unsafe {
        let p = buf.as_mut_ptr().add(off);
        // Big-endian values, so the host prints the same numbers.
        let v = u32::from_be((p as *const u32).read_unaligned());
        let w = u64::from_be((p.add(2) as *const u64).read_unaligned());
        (p.add(8) as *mut u16).write_unaligned(0xBEEFu16.to_be());
        (p.add(11) as *mut u32).write_unaligned((v ^ 0xFFFF_FFFF).to_be());
        p!(o, "unaligned read", (v, w));
    }
    p!(o, "unaligned write", &buf[8..18]);
    let mut dst = [0u8; 23];
    let n = bb(19usize);
    dst[1..1 + n].copy_from_slice(&buf[3..3 + n]);
    p!(o, "odd copy", &dst[..]);
}

// ---- stack frames past 32 KB --------------------------------------------

#[inline(never)]
fn big_frame_inner(seed: u32) -> (u32, u32, u8) {
    let mut big = [0u8; 40000];
    let mut tail = [0u32; 8];
    let n = bb(big.len());
    for i in 0..n {
        big[i] = (seed as usize).wrapping_add(i * 13) as u8;
    }
    for i in 0..8 {
        tail[i] = big[n - 1 - i * 4000] as u32 + seed;
    }
    let mut s = 0u32;
    for i in (0..n).step_by(bb(997)) {
        s = s.wrapping_mul(33) ^ big[i] as u32;
    }
    (s, tail[bb(7)], big[bb(39999)])
}

#[inline(never)]
fn deep(n: u32) -> u32 {
    let mut pad = [n; 64];
    pad[bb(5)] ^= 1;
    if n == 0 { pad[5] } else { deep(n - 1).wrapping_add(pad[bb(63)] ^ pad[5]) }
}

#[inline(never)]
fn big_frame(o: &mut dyn Write) {
    p!(o, "big frame", big_frame_inner(bb(77)));
    p!(o, "deep", deep(bb(60)));
}

// ---- shifts --------------------------------------------------------------

#[inline(never)]
fn shifts(o: &mut dyn Write) {
    let (a, b, c) = (bb(0x8123_4567u32), bb(-0x7654_3210i32), bb(0x8000_0000_0000_0001u64));
    let mut s = 0u64;
    for k in 0..bb(64u32) {
        let k32 = k & 31;
        s = s.rotate_left(5)
            ^ (a << k32) as u64
            ^ (a >> k32) as u64
            ^ (b >> k32) as u32 as u64
            ^ a.rotate_left(k) as u64
            ^ (c << k)
            ^ (c >> k)
            ^ ((c as i64) >> k) as u64
            ^ (bb(0xABCDu16) << (k & 15)) as u64
            ^ (bb(-3i8) >> (k & 7)) as u8 as u64;
    }
    p!(o, "shifts", s);
    let x = bb(0x0123_4567_89AB_CDEF_FEDC_BA98_7654_3210u128);
    p!(o, "shift128", (x << bb(67), x >> bb(13), (x as i128) >> bb(100)));
}

// ---- bit counts ----------------------------------------------------------

#[inline(never)]
fn bits(o: &mut dyn Write) {
    let v = bb(0x0F00_1230u32);
    p!(o, "bits u32", (v.count_ones(), v.leading_zeros(), v.trailing_zeros(), v.swap_bytes(), v.reverse_bits()));
    let w = bb(0x0000_0100_0000_0000u64);
    p!(o, "bits u64", (w.count_ones(), w.leading_zeros(), w.trailing_zeros(), w.swap_bytes()));
    let h = bb(0x00F0u16);
    let b = bb(0x10u8);
    p!(o, "bits small", (h.leading_zeros(), h.swap_bytes(), b.trailing_zeros(), b.reverse_bits(), bb(0u32).leading_zeros()));
    let x = bb(1u128 << 77);
    p!(o, "bits u128", (x.leading_zeros(), x.trailing_zeros(), x.count_ones()));
}

// ---- arithmetic at every width -------------------------------------------

macro_rules! arith_w {
    ($o:expr, $t:ty, $name:expr) => {{
        let vals: [$t; 6] = [bb(<$t>::MAX), bb(<$t>::MIN), bb(7 as $t), bb((0 as $t).wrapping_sub(3)), bb(1 as $t), bb(<$t>::MAX / 3)];
        let mut acc: u64 = 0;
        let mut flags: u32 = 0;
        for &a in vals.iter() {
            for &b in vals.iter() {
                let mix = |acc: u64, v: $t| acc.rotate_left(7) ^ (v as u64);
                acc = mix(acc, a.wrapping_add(b));
                acc = mix(acc, a.wrapping_sub(b));
                acc = mix(acc, a.wrapping_mul(b));
                if let Some(q) = a.checked_div(b) { acc = mix(acc, q); } else { flags = flags.wrapping_add(1); }
                if let Some(r) = a.checked_rem(b) { acc = mix(acc, r); } else { flags = flags.wrapping_add(1); }
                flags = flags.rotate_left(1)
                    ^ a.checked_add(b).is_none() as u32
                    ^ (a.checked_sub(b).is_none() as u32) << 1
                    ^ (a.checked_mul(b).is_none() as u32) << 2
                    ^ (a.overflowing_mul(b).1 as u32) << 3;
                acc = mix(acc, a.saturating_add(b));
                acc = mix(acc, a.saturating_mul(b));
                acc = mix(acc, (a < b) as $t ^ (a == b) as $t);
            }
        }
        p!($o, $name, (acc, flags));
    }};
}

// Each operation of the wide types on its own (arith mixes them all),
// so a difference names the operation. 64 and 128 bit operations are
// mostly library calls (compiler_builtins) on the 68k.
macro_rules! wide_w {
    ($o:expr, $t:ty, $name:expr) => {{
        let vals: [$t; 7] = [bb(<$t>::MAX), bb(<$t>::MIN), bb(7 as $t), bb((0 as $t).wrapping_sub(3)),
                             bb(<$t>::MAX / 3), bb(0x1234_5678_9abc_def0u64 as $t), bb((1 as $t) << (<$t>::BITS - 2))];
        let mut h = [0u64; 9];
        for &a in vals.iter() {
            for &b in vals.iter() {
                let mix = |h: &mut u64, v: $t| *h = h.rotate_left(5) ^ (v as u64) ^ ((v >> (<$t>::BITS / 2)) as u64);
                mix(&mut h[0], a.wrapping_add(b));
                mix(&mut h[1], a.wrapping_sub(b));
                mix(&mut h[2], a.wrapping_mul(b));
                if b != 0 && !(a == <$t>::MIN && b == (0 as $t).wrapping_sub(1)) {
                    mix(&mut h[3], a / b);
                    mix(&mut h[4], a % b);
                }
                mix(&mut h[5], a.saturating_add(b));
                mix(&mut h[6], a.saturating_mul(b));
                let s = (b as u32) % <$t>::BITS;
                mix(&mut h[7], a << s);
                mix(&mut h[8], a >> s);
            }
        }
        p!($o, $name, h);
    }};
}

#[inline(never)]
fn wide(o: &mut dyn Write) {
    // add sub mul div rem sat_add sat_mul shl shr
    wide_w!(o, u64, "wide u64");
    wide_w!(o, i64, "wide i64");
    wide_w!(o, u128, "wide u128");
    wide_w!(o, i128, "wide i128");
}

#[inline(never)]
fn arith(o: &mut dyn Write) {
    arith_w!(o, u8, "arith u8");
    arith_w!(o, i8, "arith i8");
    arith_w!(o, u16, "arith u16");
    arith_w!(o, i16, "arith i16");
    arith_w!(o, u32, "arith u32");
    arith_w!(o, i32, "arith i32");
    arith_w!(o, u64, "arith u64");
    arith_w!(o, i64, "arith i64");
    arith_w!(o, u128, "arith u128");
    arith_w!(o, i128, "arith i128");
}

// ---- soft floats -----------------------------------------------------------

#[inline(never)]
fn floats(o: &mut dyn Write) {
    let xs = [bb(0.0f64), bb(-0.0), bb(1.5), bb(-2.75), bb(1e300), bb(-1e-300), bb(f64::INFINITY), bb(f64::NAN), bb(4503599627370497.0)];
    let mut acc = 0u64;
    for &a in xs.iter() {
        for &b in xs.iter() {
            for v in [a + b, a - b, a * b, a / b] {
                acc = acc.rotate_left(3) ^ if v.is_nan() { 0x7FF8 } else { v.to_bits() };
            }
            acc ^= ((a < b) as u64) << 1 | ((a == b) as u64) << 2 | ((a >= b) as u64) << 3;
        }
        acc = acc.rotate_left(1) ^ (a as i32) as u32 as u64 ^ (a as u64) ^ (a as i64) as u64 ^ (a as f32).to_bits() as u64;
    }
    p!(o, "f64 ops", acc);
    let fs = [bb(0.1f32), bb(-3.5), bb(16777217.0), bb(f32::MIN_POSITIVE), bb(f32::MAX)];
    let mut a32 = 0u32;
    for &a in fs.iter() {
        for &b in fs.iter() {
            a32 = a32.rotate_left(5) ^ (a * b).to_bits() ^ (a / b).to_bits() ^ (a - b).to_bits();
        }
        a32 ^= (a as u8) as u32 ^ (a as i16) as u32 ^ (a as f64 * 3.0) as i64 as u32;
    }
    p!(o, "f32 ops", a32);
    p!(o, "int to float", (bb(u64::MAX) as f64, bb(i64::MIN) as f64, bb(0xFFFF_FFFFu32) as f32, bb(-7i8) as f64, bb(u128::MAX) as f32));
    // (min of -0.0 and 0.0 may be either: left out.)
    p!(o, "float min max", (bb(1.0f64).max(bb(f64::NAN)), bb(-1.5f64).min(bb(0.0)), bb(2.5f64).clamp(0.0, 1.0)));
    let big = [bb(u64::MAX), bb(u64::MAX - 1024), bb(u64::MAX - 1025), bb((1u64 << 63) + 1), bb((1u64 << 53) + 1), bb(0x8000_0000_0000_0401)];
    let mut fb = [0u64; 6];
    for (d, &x) in fb.iter_mut().zip(big.iter()) {
        *d = (x as f64).to_bits();
    }
    p!(o, "u64 to f64 bits", fb);
    let ib = [bb(i64::MAX), bb(i64::MIN + 1), bb(-(1i64 << 53) - 1), bb(0x7FFF_FFFF_FFFF_FC01)];
    let mut gb = [0u64; 4];
    for (d, &x) in gb.iter_mut().zip(ib.iter()) {
        *d = (x as f64).to_bits();
    }
    p!(o, "i64 to f64 bits", gb);
    p!(o, "u32 to f32 bits", ((bb(0xFFFF_FFFFu32) as f32).to_bits(), (bb(0x0100_0001u32) as f32).to_bits(), (bb(0x0100_0003u32) as f32).to_bits()));
}

// ---- formatting (u128 math inside core) ------------------------------------

#[inline(never)]
fn fmt(o: &mut dyn Write) {
    let mut s = String::new();
    let _ = write!(s, "{} {} {:x} {:o} {:b} {:#010x}|", bb(u64::MAX), bb(i64::MIN), bb(0xDEADBEEFu32), bb(511u16), bb(5u8), bb(255u32));
    let _ = write!(s, "{} {}|", bb(u128::MAX), bb(i128::MIN));
    let _ = write!(s, "{:>8}|{:<6}|{:^7}|{:+}|{:08.3}|", "ab", 12, "mid", 5, bb(-3.14159f64));
    let _ = write!(s, "{} {} {} {:e} {}|", bb(0.1f64), bb(1e21f64), bb(5e-324f64), bb(123456.789f64), bb(1.0f32 / 3.0));
    let _ = write!(s, "{:?} {:?}", "tab\there \"q\" \u{e9}", [Some(1u8), None]);
    p!(o, "fmt", s);
}

// ---- structs by value, many arguments --------------------------------------

#[derive(Clone, Copy, Debug)]
struct Big {
    a: [u32; 12],
    b: u8,
    c: i64,
    d: f64,
}

#[inline(never)]
fn big_in_out(mut x: Big, k: u32) -> Big {
    for i in 0..12 {
        x.a[i] = x.a[i].wrapping_mul(k) ^ i as u32;
    }
    x.b = x.b.wrapping_add(k as u8);
    x.c -= k as i64;
    x.d *= 0.5;
    x
}

#[inline(never)]
fn many_args(a: u8, b: i16, c: u32, d: i64, e: u8, f: f64, g: u16, h: i32, i: u64, j: i8, k: f32, l: u32) -> u64 {
    (a as u64) ^ (b as u64) << 3 ^ (c as u64) << 7 ^ d as u64 ^ (e as u64) << 11 ^ f.to_bits()
        ^ (g as u64) << 13 ^ (h as u64) << 17 ^ i ^ (j as u64) << 19 ^ (k.to_bits() as u64) << 23 ^ (l as u64) << 29
}

#[inline(never)]
fn tuple_ret(x: u32) -> (u64, u8, u32, i16) {
    (x as u64 * 0x1_0000_0001, x as u8, !x, -(x as i16))
}

#[inline(never)]
fn structs(o: &mut dyn Write) {
    let b = Big { a: [bb(3); 12], b: 250, c: -5, d: 7.0 };
    let r = big_in_out(bb(b), bb(9));
    p!(o, "big struct", (r.a[0], r.a[11], r.b, r.c, r.d));
    p!(o, "many args", many_args(bb(1), bb(-2), bb(3), bb(-4), bb(5), bb(6.5), bb(7), bb(-8), bb(9), bb(-10), bb(11.25), bb(12)));
    p!(o, "tuple ret", tuple_ret(bb(0x1234_5678)));
}

// ---- trait objects, closures, function pointers ----------------------------

trait Shape {
    fn area(&self) -> u32;
    fn name(&self) -> &'static str;
}
struct Sq(u32);
struct Re(u32, u32);
impl Shape for Sq {
    fn area(&self) -> u32 { self.0 * self.0 }
    fn name(&self) -> &'static str { "sq" }
}
impl Shape for Re {
    fn area(&self) -> u32 { self.0 * self.1 }
    fn name(&self) -> &'static str { "re" }
}

#[inline(never)]
fn dispatch(o: &mut dyn Write) {
    let v: Vec<Box<dyn Shape>> = alloc::vec![Box::new(Sq(bb(4))), Box::new(Re(bb(3), bb(7))), Box::new(Sq(bb(11)))];
    let mut s = String::new();
    for x in v.iter() {
        let _ = write!(s, "{}{} ", x.name(), x.area());
    }
    p!(o, "dyn", s);
    let k = bb(5u32);
    let fs: [&dyn Fn(u32) -> u32; 3] = [&|x| x + k, &|x| x * k, &|x| x ^ k];
    let ptrs: [fn(u32) -> u32; 2] = [u32::reverse_bits, u32::swap_bytes];
    p!(o, "closures", (fs[bb(0)](10), fs[bb(1)](10), fs[bb(2)](10), ptrs[bb(1)](0x11223344)));
}

// ---- jump tables -----------------------------------------------------------

#[inline(never)]
fn dense(x: u32) -> u32 {
    match x {
        0 => 17, 1 => 3, 2 => 99, 3 => 4, 4 => 1000, 5 => 6, 6 => 77, 7 => 8, 8 => 123,
        9 => 10, 10 => 555, 11 => 12, 12 => 13, 13 => 1, 14 => 15, 15 => 16, 16 => 4242,
        17 => 18, 18 => 19, 19 => 20, 20 => 21, 21 => 9, 22 => 23, 23 => 24, _ => 0,
    }
}

#[inline(never)]
fn sparse(x: i32) -> i32 {
    match x {
        -100000 => 1, -7 => 2, 0 => 3, 9 => 4, 1000 => 5, 65536 => 6, i32::MAX => 7, _ => -1,
    }
}

#[inline(never)]
fn switches(o: &mut dyn Write) {
    let mut s = 0u32;
    for i in 0..bb(30u32) {
        s = s.wrapping_mul(7).wrapping_add(dense(i));
    }
    let mut t = 0i32;
    for x in [-100000, -7, 0, 9, 1000, 65536, i32::MAX, 5, -1] {
        t = t * 3 + sparse(bb(x));
    }
    let word = bb("Mac OS 9, 68k & PowerPC!");
    let mut c = [0u32; 4];
    for ch in word.bytes() {
        match ch {
            b'A'..=b'Z' => c[0] += 1,
            b'a'..=b'z' => c[1] += 1,
            b'0'..=b'9' => c[2] += 1,
            _ => c[3] += 1,
        }
    }
    p!(o, "switch", (s, t, c));
}

// ---- alloc -----------------------------------------------------------------

#[inline(never)]
fn collections(o: &mut dyn Write) {
    let mut v: Vec<u32> = (0..bb(500u32)).map(|i| i.wrapping_mul(2654435761) >> 7).collect();
    v.sort_unstable();
    let mut w = v.clone();
    w.sort_by(|a, b| b.cmp(a));
    w.dedup();
    let mut m = BTreeMap::new();
    for (i, x) in v.iter().enumerate().take(100) {
        *m.entry(x % 17).or_insert(0u32) += i as u32;
    }
    let mut d: VecDeque<i16> = VecDeque::new();
    for i in 0..bb(50i16) {
        if i % 3 == 0 { d.push_front(i) } else { d.push_back(-i) }
    }
    d.rotate_left(7);
    let mut s = String::from("Retro68");
    s.insert_str(bb(5), " and Rust ");
    s = s.replace("Rust", "\u{1F980}");
    p!(o, "vec", (v[0], v[499], w.len(), w[0]));
    p!(o, "btree", m.iter().map(|(k, v)| k * 1000 + v).fold(0u32, |a, x| a.wrapping_mul(13) ^ x));
    p!(o, "deque", (d[0], d[49], d.iter().map(|&x| x as i32).sum::<i32>()));
    p!(o, "string", (s.len(), s.chars().count(), &s));
}

// ---- atomics -----------------------------------------------------------------

#[inline(never)]
fn atomics(o: &mut dyn Write) {
    use core::sync::atomic::{AtomicBool, AtomicI16, AtomicU32, AtomicU8, Ordering::SeqCst};
    let a = AtomicU32::new(bb(10));
    let r1 = a.fetch_add(bb(5), SeqCst);
    let r2 = a.compare_exchange(bb(15), bb(100), SeqCst, SeqCst);
    let r3 = a.compare_exchange(bb(15), bb(200), SeqCst, SeqCst);
    let r4 = a.swap(bb(7), SeqCst);
    let r5 = a.fetch_xor(bb(0xFF), SeqCst);
    let b = AtomicU8::new(bb(250));
    let r6 = b.fetch_add(bb(10), SeqCst);
    let h = AtomicI16::new(bb(-5));
    let r7 = h.fetch_max(bb(3), SeqCst);
    let f = AtomicBool::new(bb(false));
    let r8 = f.fetch_or(true, SeqCst);
    p!(o, "atomics", (r1, r2, r3, r4, r5, a.load(SeqCst), r6, b.load(SeqCst), r7, h.load(SeqCst), r8, f.load(SeqCst)));
}

// ---- register pressure across calls ----------------------------------------

#[inline(never)]
fn opaque(x: u32) -> u32 {
    bb(x).rotate_left(3) ^ 0x5A5A
}

#[inline(never)]
fn pressure(o: &mut dyn Write) {
    let mut v = [0u32; 20];
    for i in 0..20 {
        v[i] = bb(i as u32 * 0x01020304 + 1);
    }
    let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]);
    let (mut i, mut j, mut k, mut l, mut m, mut n) = (v[8], v[9], v[10], v[11], v[12], v[13]);
    for r in 0..bb(10u32) {
        a = a.wrapping_add(opaque(b ^ r));
        b ^= c.rotate_left(a & 31);
        c = c.wrapping_mul(d | 1);
        d = d.wrapping_sub(opaque(e));
        e ^= f >> 3;
        f = f.wrapping_add(g);
        g = g.rotate_right(h & 31);
        h ^= opaque(i);
        i = i.wrapping_add(j);
        j ^= k << 1;
        k = k.wrapping_mul(l | 3);
        l ^= m;
        m = m.wrapping_add(opaque(n));
        n ^= a;
    }
    p!(o, "pressure", [a, b, c, d, e, f, g, h, i, j, k, l, m, n]);
}
