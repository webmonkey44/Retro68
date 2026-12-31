# Rust for Retro68 (experimental)

Write the program, or parts of it, in Rust; build and link it with
Retro68's own tools. Rust compiles to a static library with LLVM's
M68k backend. Retro68's ld, Elf2Mac and Rez make the application, and
the C side (main, libc, RetroConsole, the Toolbox) stays as it is.

Status (2026-12-31): 68k only, and not working yet.

- The sample builds and starts on a Mac Plus, a Mac II and the 68k
  emulator of Mac OS 9. Rust code runs: calls, the heap, plain output.
- Five LLVM m68k backend bugs found so far (LLVM 23.1.7):
  1. A5 is used as a spare register; the Toolbox needs it during
     every trap. Fixed with -Ctarget-feature=+reserve-a5.
  2. Checked 32-bit multiplies become MULU.L/MULS.L (68020) even for
     -Ctarget-cpu=M68000. rt/m68000-mul.c emulates them on a 68000.
  3. An access to "stack slot + index register" drops the index:
     every b[n] = x writes b[0]. Silent, on every CPU. Breaks
     from_utf8, format! and more. Fixed by llvm-patches/.
  4. compiler_builtins' C-named entry points jump on with BRA.L
     (68020). Harmless today (unused ones are dropped at link time).
  5. A register copy placed between a compare and its branch is a
     MOVE, which changes the flags the branch tests. Silent, on every
     CPU. Fixed by llvm-patches/ (LLVM main has a partial workaround
     that reads SR, which traps in user mode on a 68010 or later).
- With llvm-patches/ applied to LLVM 23.1.7 and the Rust code compiled
  by that llc, the qemu test (heap, String, format!) passes on the
  68000, 68020 and 68040. RustRetro68.cmake does not use a patched llc
  yet; see llvm-patches/README.
- Fast test loop: a bare m68k ELF under qemu-m68k (no Mac needed).
  Note qemu's m68000 model accepts some 68020-only code.
- PowerPC is not started. The plan: a target JSON for 32-bit XCOFF
  (llvm-target powerpc-ibm-aix, which is the PowerOpen ABI Mac OS
  uses), linked with Retro68's PowerPC ld and MakePEF.

## Needs

    rustup toolchain install nightly
    rustup component add rust-src --toolchain nightly

core and alloc are built from source for the Mac (-Zbuild-std).
There is no std.

## Use

    include(RustRetro68)
    rust_staticlib(mylib ${CMAKE_CURRENT_SOURCE_DIR})   # Cargo crate
    add_application(MyApp main.c CONSOLE)
    rust_link(MyApp mylib)

The crate is a staticlib with panic = "abort" and depends on macos-rt:

    [lib]
    crate-type = ["staticlib"]
    [dependencies]
    macos-rt = { path = "/path/to/Retro68-build/toolchain/m68k-apple-macos/rust/macos-rt" }

macos-rt gives print!/println!, a global allocator (malloc) and a
panic handler. Toolbox calls go through small C functions for now:
on 68k they are inline traps in the headers, not functions Rust can
link to. See Samples/HelloRust; build it in the tree with
-DRETRO68_BUILD_RUST_SAMPLES=ON.

## Rules learned so far

- Only 32-bit integers and pointers cross between C and Rust. GCC
  passes a short in 2 bytes on the stack, LLVM in 4. Struct layout
  matches (int aligned to 2 bytes).
- Code model large, relocation model static: absolute addresses,
  which Retro68's startup relocates, as GCC's code does. LLVM's small
  model uses 16-bit PC-relative offsets, too short for an application.
- One code segment (-Wl,--mac-single). Rust's read-only data holds
  code addresses with an offset, which the segmented model rejects.
- Rust's compiler_builtins defines memcpy, memset, __mulsi3 and more.
  Linked first, they would replace newlib's and libgcc's everywhere,
  including startup code that runs before relocation: the program
  exits before main. hide-builtins.sh makes them local, so the C
  versions are used.

## Merging

Everything is in Rust/ and Samples/HelloRust. The only change outside
is add_subdirectory(Rust) in the top CMakeLists.txt. Nothing is built
unless RETRO68_BUILD_RUST_SAMPLES is on; installing adds RustRetro68.cmake
and the rust/ folder to each 68k, PowerPC and Carbon toolchain.
