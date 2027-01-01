# Rust for Retro68 (experimental)

Write the program, or parts of it, in Rust; build and link it with
Retro68's own tools. Rust compiles to a static library: with LLVM's
M68k backend for 68k, and as 32-bit XCOFF for PowerPC. Retro68's ld,
Elf2Mac or MakePEF, and Rez make the application, and the C side
(main, libc, RetroConsole, the Toolbox) stays as it is.

Status (2027-01-01): experimental. 68k, PowerPC and Carbon work.
HISTORY.md tells how it was built and tested, step by step.

68k:

- With the patched llc the sample runs to the end on the 68k emulator
  of Mac OS 9 (2026-12-31): heap, format!, output, Toolbox calls.
- LLVM m68k backend bugs found so far (LLVM 23.1.7; all silent unless
  noted). Retro68's own llc (built by build-toolchain.bash) has the fixes
  in llvm-patches/; rustc's own LLVM does not.
  1. A5 used as a spare register; the Toolbox needs it during every
     trap. -Ctarget-feature=+reserve-a5 (both paths).
  2. Checked multiplies became MULU.L/MULS.L (68020) on a 68000, and
     16-bit ones never reported overflow. Patch 0003. Without it,
     rt/m68000-mul.c emulates MULU.L/MULS.L on a 68000.
  3. "Stack slot + index register" lost the index: b[n] = x wrote b[0].
     Broke from_utf8, format! and more. Patch 0001.
  4. Tail calls became BRA.L (68020) on a 68000. Patch 0003.
  5. A register copy between a compare and its branch changed the
     flags the branch tests. Patch 0001.
  6. A narrowed AND/ADD/... node had no CCR result; llc with
     assertions stops (core::unicode). Patch 0002.
  7. D2 was kept across calls, but GCC (and so all of Retro68's C
     code) treats D2 as scratch. Calls into C lost values: write()
     returned junk and output came out garbled. Patch 0004.
  8. 16 to 32 bit extends ended in an address register, where the
     encoder used the data register of the same number (integer
     formatting). Patch 0005.
  9. Frames over 32 KB: offsets and LINK.W sizes cut to 16 bits.
     Patch 0006; the encoder now refuses such a displacement.
  10. The MOVEM collapser could swap two reloaded registers (128-bit
     division at -O0). Patch 0007.
  11. fastcc functions returning a struct popped a pointer passed in
     A0, overwriting a word of the caller's frame (a BTreeMap walk at
     opt-level z). Patch 0008.
  12. An extending load stored straight to memory became one wide
     memory to memory MOVE, with no extension (`b as char`). Patch
     0009.
  13. DIVS.L/DIVU.L (68020 code) were encoded as DIVSL/DIVUL with
     D0 as remainder register: every 32-bit divide also overwrote D0
     (float formatting, 32-bit arithmetic). Patch 0010.
- With the patches, Rust's core, alloc and compiler_builtins compile to
  68000 code with no 68020 instructions. The torture test (below)
  passes on a 68000 at every opt-level.
- 68020 code (RUST_M68K_CPU=M68020) passes the torture test at every
  opt-level too, under qemu (68020 to 68060) and in Basilisk II (a
  IIci with a 68020). It has had far less use than 68000 code.
- Atomics: LLVM calls __sync_* routines for them. rust_link adds
  rt/m68k-sync.c, which masks interrupts around each one.
- Fast test loop: a bare m68k ELF under qemu-m68k (no Mac needed).
  Note qemu's m68000 model accepts some 68020-only code.
- Toolbox bindings: macos-sys (generated from the free multiversal
  definitions; 1426 calls: the traps and the libInterface routines
  such as Gestalt and FSRead; types, constants, low-memory globals,
  Pascal callbacks). Works with either set of interfaces; with
  Apple's, the build also generates the calls only Apple's headers
  have (build tree only, never committed). See macos-sys/README.md.
- Samples, all tested on Mac OS 9.1's 68k emulator:
  - HelloRust: console output, heap, formatting.
  - RustWindow: a window, QuickDraw, an event loop, a QuickDraw
    bottleneck in Rust.
  - Ports of the C samples: RustDialog, RustLauncher, RustMPWTool
    (run in MPW 3.6), RustRaytracer, RustSystemExtension (an INIT;
    shows its icon at startup) and RustWDEF (a window definition,
    built into the application and as a code resource). Code
    resources link with `rust_link(TARGET LIB FLAT)` and need a small
    C entry (Pascal entry or RETRO68_RELOCATE).
  - NDRV and SharedLibrary are PowerPC only: see below.
  - RustRaytracer is about 20% slower than the C one (1367 against
    1721 pixels a second): its sqrt is Newton steps with software
    divisions.
PowerPC (2027-01-01):

- Target targets/powerpc-apple-macos.json: llvm-target powerpc-ibm-aix,
  32-bit XCOFF, AIX big archives. AIX's calling convention is the
  PowerOpen one Mac OS uses, so Retro68's ld and MakePEF take the
  objects as they are. rustc's own LLVM is used; no patches needed.
- Built with the same cmake calls: rust_staticlib and rust_link pick
  the target from the toolchain file (retroppc.toolchain.cmake).
- LLVM calls memmove and bzero by their AIX names (___memmove,
  ___bzero); rt/ppc-aix-names.c forwards them to newlib.
- Structs by value: rustc passes every struct argument by pointer on
  32-bit PowerPC (the SysV rule), but Mac OS passes small ones in
  registers. Returning structs agrees. macos-sys passes records to its
  C glue by pointer, so it is not affected; in your own extern "C"
  calls, pass a 4-byte struct as u32 and an 8-byte one as u64
  (big-endian: first field in the high bits).
- macos-sys: the same glue file, compiled for PowerPC, calls
  InterfaceLib. Callbacks get a routine descriptor (New<X>UPP), as the
  PowerPC Toolbox needs.
- Samples, tested on Mac OS 9.1 (qemu, PowerPC): HelloRust,
  RustWindow, RustDialog (user item callback), RustLauncher and
  RustRaytracer. RustRaytracer: 107329 pixels a second, C 122019
  (12% slower, the sqrt again). RustMPWTool, RustSystemExtension and
  RustWDEF stay 68k: those are 68k code on a PowerPC Mac too.
- CFM fragments: RustSharedLibrary (an import library in Rust and an
  application that imports from it) and RustNDRV (a native driver;
  its TheDriverDescription is byte for byte the C sample's). Tested
  on Mac OS 9.1: the application calls the library; the driver,
  loaded as a fragment by a test program, answers every DoDriverIO
  command as the C one does.
- `rust_link(TARGET LIB NO_GLUE)` leaves out the Toolbox glue, for
  code that uses only macos-sys's types and constants. Drivers need
  it: the glue makes the fragment import InterfaceLib.

Carbon:

- Same PowerPC code, linked with CarbonLib. RustRetro68.cmake sets
  `--cfg macos_carbon`; `#[cfg(macos_carbon)]` picks Carbon code in a
  program.
- macos-sys marks each call with where it exists (68k, classic
  PowerPC, Carbon), from the stub libraries; using a call where it
  does not exist is a compile error. Carbon-only calls such as
  GetWindowPort are bound too.
- src/accessors.rs gives Carbon's accessors (GetWindowPort,
  GetPortBounds, GetQDGlobalsScreenBits, SetPortGrafProcs...) classic
  versions as well, so one source builds for all three. RustWindow
  does this. No `qd` under Carbon: use the accessors.
- Tested on Mac OS 9.1 with CarbonLib: HelloRust, RustWindow (the
  Rust line bottleneck through a Carbon UPP), the call tests below.
  The other samples are not ported to Carbon yet.

## Needs

rustup, and a toolchain built with build-toolchain.bash (Rust is on
unless `--no-rust`). The script installs the nightly named in
Rust/rust-toolchain with rust-src, and adds
toolchain/bin/m68k-apple-macos-llc (LLVM 23.1.7 with our m68k fixes).
The nightly is pinned because rustc hands LLVM bitcode to that llc,
which reads only its own LLVM version's: change the pin only together
with llvm-project/. The builds call `cargo +<pin>`; the default rustup
toolchain is not touched.

How the machine code is made:

- 68k: rustc emits LLVM bitcode; m68k-apple-macos-llc (our LLVM,
  built for the M68k target only) turns it into code. rustc's own m68k
  backend is not used: it has the bugs listed above.
- PowerPC and Carbon: rustc's own LLVM makes the code (its PowerPC
  backend is mature); our llc is not involved. The PowerPC sources are
  in llvm-project/ too, so PowerPC could be added to build-llc.sh if a
  PowerPC miscompile is ever found.

Without it RustRetro68.cmake warns and falls back to rustc's own LLVM,
whose m68k bugs are listed above. Bug 7 has no workaround there: any
Rust code that calls C may lose a value. Use the fallback only to try
the build, not to run programs.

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
- libretrocrt has __sync_* helpers (atomic.c) that take 1- and
  2-byte values as GCC passes them. LLVM passes 4 bytes, so Rust
  needs rt/m68k-sync.c, which rust_link adds. An old installed
  RustRetro68.cmake does not: reinstall Rust/ after pulling.
- Except soft float. libgcc's m68k soft float (lb1sf68.S) is not
  IEEE: x/0 gives NaN instead of infinity, inf*NaN gives infinity,
  -3.5f - -3.5f gives -0, and some products, quotients and underflows
  are one ulp off. compiler_builtins' versions stay global, so a Rust
  program (and the C code linked into it) uses those. Plain C
  programs still get libgcc's.

## Optimization

A crate's [profile.release] opt-level and lto are used for both cargo
and, on 68k, llc (-O0 to -O3; s and z give -O2). The cache variables
RUST_OPT_LEVEL (0 1 2 3 s z) and RUST_LTO (ON or OFF) override them
for a whole build.

RUST_M68K_CPU (default M68000) sets the CPU for the Rust code on 68k
(M68000, M68010, M68020, M68030, M68040). C code keeps its own -m flag.

## Tests

Rust/AutomatedTests, in the style of ../AutomatedTests (ctest, names
<target>.Rust.<test>). Build with -DRETRO68_BUILD_RUST_TESTS=ON.

- Rust.ApiStatic (static.py): every record size, field offset and
  constant of macos-sys against C, compiled for the target. Runs on
  the build host. 3524 checks per target; all pass on 68k, PowerPC
  and Carbon. APITEST_SELFTEST=1 adds a check that must fail.
- Rust.ApiCalls (gen_calls.py, cases/*.txt): each case is written
  once; it becomes a C program (Multiverse.h) and a Rust program
  (macos-sys) that make the same Toolbox calls and write the results
  to "out". LaunchAPPL runs both; the outputs must be equal. Covers
  rectangles, regions, Fixed math, bit and string utilities, memory,
  dates, files, offscreen QuickDraw and TextEdit; equal on all three
  targets (Mac OS 9.1). Add calls by adding cases.

The tests found that PowerPC has no HiWord/LoWord routines: the free
Multiverse.h declares them, so C calling them does not link on
PowerPC either (Apple's headers make them macros there).

By hand, not in ctest:

- optlevels.sh builds ApiCalls with 12 mixes of Rust opt-level, LTO
  and C -O and checks that all outputs are equal on the Mac.
- torture/qemu.sh runs torture/ (indexing, big frames, shifts, bit
  counts, all integer widths, floats, formatting, structs, dynamic
  dispatch, collections, atomics, inline assembly) under qemu-m68k at
  every opt-level, as 68000 and 68020 code, against the build host.
- torture/asm-probe.sh assembles about 120 68000 instruction forms
  with LLVM and with GNU as and compares, and checks long branches.
- torture/encoder-check.sh compiles a program's bitcode with llc
  both straight to an object and through GNU as, and compares.
- Rust.Torture (ctest) runs torture/ as a Mac application
  (torture/mac) and compares it with the build host.
- RETRO68_TEST_SHUTDOWN=ON makes the test programs power the Mac off
  when done. With it they run in Basilisk II, which quits then: make
  the program the boot shell (the "Finder" name in the boot blocks),
  boot, read "out" back with hfsutils. This is how 68020 Macs were
  tested (IIci ROM, CPU 68020, Mac OS 7.6). Mac OS 7.6 may stop at
  its "switch off now" screen instead: kill the emulator then (it
  ignores SIGTERM). Run it on a virtual display (kwin_wayland
  --virtual): SDL waits for the window to be shown, which never
  happens on a locked screen.
- The same way in SheepShaver for PowerPC on Mac OS 7.6 (Power Mac
  9500 ROM; the 7300-9600 ROM is too new for 7.6). The AppImage's
  SheepShaver-lowmem binary needs no root (MACEMU_MMAP_MODE=patched).

## Real programs (dogfooding)

Big Rust programs built with this, to find what the small tests miss:

- [jazz1-rs-classicmacos](https://github.com/webmonkey44/jazz1-rs-classicmacos):
  the Jazz Jackrabbit 1 Rust port (about 50,000 lines) for Mac OS 7 to
  9, 68k, PowerPC and Carbon, with a Toolbox front end in place of
  SDL2. Its behaviour is known to the frame from the desktop build, so
  a compiler or runtime fault shows at once. It also has macstd, a
  stand-in for the part of std it needs, over core, alloc, macos-rt
  and macos-sys (files, time, one-thread sync). The 68k, PowerPC and
  Carbon builds all match the desktop build frame for frame (Basilisk
  II on 7.6, SheepShaver on 7.6, QEMU on 9.1). PowerPC and Carbon run
  at full speed; 68k is too slow to play. It found three bugs so far
  (HISTORY.md, part 10).
- jazz2-extended-rs-classicmacos (not published yet): the Jazz
  Jackrabbit 2 Rust port (about 100,000 lines) for Mac OS 8 and 9,
  PowerPC and Carbon, with plenty of memory. A level's 600-frame
  trace matches the desktop build on both (SheepShaver on 7.6, QEMU
  on 9.1); slow for now. HISTORY.md, part 11.

## Merging

Everything Rust is in Rust/ and the Samples/Rust* and HelloRust
folders. The ports reuse the C samples' .r files. Outside them:

- add_subdirectory(Rust) in the top CMakeLists.txt.
- build-toolchain.bash: Rust on by default (`--no-rust`): installs the
  pinned nightly, builds the patched llc and the Rust samples.
- llvm-project/ (pristine LLVM, like gcc/ and binutils/), with our
  changes as patches in Rust/llvm-patches/ and LLVM-PATCHES.md, and
  its line in .gitattributes.
- README.md: the fork notice; not for upstream.
- Four C fixes MacShell needed, each also on a branch of its own
  (makepef-page-align, console-skip-reinit, console-menu-events,
  open-read-permission).
- Elf2Mac: pad each section to its link address in flat code (data
  aligned past the end of .text); branch elf2mac-flat-align.

Nothing is built unless RETRO68_BUILD_RUST_SAMPLES or
RETRO68_BUILD_RUST_TESTS is on; installing adds RustRetro68.cmake and
the rust/ folder to each 68k, PowerPC and Carbon toolchain.
