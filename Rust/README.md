# Rust for Retro68 (experimental)

Write the program, or parts of it, in Rust; build and link it with
Retro68's own tools. Rust compiles to a static library: with LLVM's
M68k backend for 68k, and as 32-bit XCOFF for PowerPC. Retro68's ld,
Elf2Mac or MakePEF, and Rez make the application, and the C side
(main, libc, RetroConsole, the Toolbox) stays as it is.

Status (2027-01-01): experimental. 68k and PowerPC work; Carbon not
yet.

68k:

- With the patched llc the sample runs to the end on the 68k emulator
  of Mac OS 9 (2026-12-31): heap, format!, output, Toolbox calls.
- LLVM m68k backend bugs found so far (LLVM 23.1.7; all silent unless
  noted). Retro68's own llc (build-toolchain.bash --rust) has the fixes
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
- With the patches, Rust's core, alloc and compiler_builtins compile to
  68000 code with no 68020 instructions, and the qemu test (heap,
  String, format!) passes on the 68000, 68020 and 68040.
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
- Not yet: Carbon.

## Needs

    rustup toolchain install nightly
    rustup component add rust-src --toolchain nightly

and a toolchain built with `build-toolchain.bash --rust`, which adds
toolchain/bin/m68k-apple-macos-llc (LLVM 23.1.7 with our m68k fixes).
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

## Merging

Everything is in Rust/ and the Samples/Rust* and HelloRust folders.
The ports reuse the C samples' .r files. The only change outside
is add_subdirectory(Rust) in the top CMakeLists.txt. Nothing is built
unless RETRO68_BUILD_RUST_SAMPLES is on; installing adds RustRetro68.cmake
and the rust/ folder to each 68k, PowerPC and Carbon toolchain.
