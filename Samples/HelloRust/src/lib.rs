//! HelloRust: formatting, the heap and a few Toolbox calls from Rust.
#![no_std]

extern crate alloc;

use alloc::{string::String, vec::Vec};
use macos_rt::println;

extern "C" {
    // shim.c; 32-bit arguments and results only
    fn shim_ticks() -> u32;
    fn shim_free_mem() -> i32;
    fn shim_beep();
}

#[no_mangle]
pub extern "C" fn rust_main() -> i32 {
    println!("Hello from Rust on Classic Mac OS!");
    let t0 = unsafe { shim_ticks() };

    let mut primes: Vec<u32> = Vec::new();
    let mut n = 2;
    while primes.len() < 200 {
        if primes.iter().take_while(|&&p| p * p <= n).all(|&p| n % p != 0) {
            primes.push(n);
        }
        n += 1;
    }
    let mut s = String::new();
    for p in primes.iter().rev().take(5) {
        s.push_str(&alloc::format!("{} ", p));
    }
    println!("200 primes, the last five backwards: {}", s);
    println!("sum {} in {} ticks", primes.iter().sum::<u32>(), unsafe { shim_ticks() } - t0);
    println!("free memory: {} bytes", unsafe { shim_free_mem() });
    unsafe { shim_beep() };
    0
}
