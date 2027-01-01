# How Rust support for Retro68 was built

This is the story of Rust/ in order: what was tried, what broke, how
it was found and fixed, and how each step was tested. For how to use
it, see README.md. For the LLVM changes, see ../LLVM-PATCHES.md.

The work was done between 2026-12-31 and 2027-01-01, on the `rust`
branch of this fork. Commit ids are given where a step became one.


## Starting point

Retro68 builds Mac programs with GCC: m68k-apple-macos-gcc for 68k,
powerpc-apple-macos-gcc for PowerPC and Carbon, its own ld, Elf2Mac,
MakePEF and Rez. The aim was to write programs, or parts of them, in
Rust without replacing any of that: Rust becomes a static library and
Retro68 links it as if it were C.

Tools used throughout:

- rustc nightly with rust-src. There is no Rust target for Mac OS,
  so core and alloc are built from source for each target
  (-Zbuild-std=core,alloc). There is no std.
- The LLVM inside rustc (23.1.7) for PowerPC, and a patched llc built
  from the same LLVM release for 68k (see below).
- qemu-m68k running bare ELF test programs, for quick checks of 68k
  code generation without a Mac.
- Mac OS 9.1 in qemu-ppc as the test Mac. It runs PowerPC, Carbon
  (CarbonLib is installed) and 68k programs, the last through its
  68k emulator. Programs were copied over and started with an ssh
  server running on that Mac (MacShell), and screenshots were taken
  through qemu's QMP socket. Mouse clicks and key presses were sent
  the same way.
- unhfs, to read files straight from the test Mac's disk image.


## 1. A static library on the 68k (20ad3ec5fc)

First version: cargo builds a staticlib for m68k-unknown-none-elf,
and RustRetro68.cmake gives two functions:

    rust_staticlib(NAME CRATE_DIR)
    rust_link(APP NAME)

macos-rt is the runtime crate. It gives print!/println! (through
Retro68's write()), a global allocator (malloc), and a panic handler.

The first problem showed up at link time. Rust's compiler_builtins
defines memcpy, memset, __mulsi3 and more. Linked first, these copies
replaced newlib's and libgcc's everywhere, including in startup code
that runs before the program is relocated, so the program quit before
main. hide-builtins.sh makes those symbols local in the Rust archive,
so the C versions win.

Other rules found in this step:

- Code model large, relocation model static: absolute addresses,
  which Retro68's startup code relocates, as it does for GCC's code.
  LLVM's small model reaches data with 16-bit PC-relative offsets,
  too short for an application.
- One code segment (-Wl,--mac-single). Rust's read-only data holds
  code addresses with offsets (vtables, panic locations), which
  Elf2Mac's segmented model does not allow.
- Only 32-bit integers and pointers cross between C and Rust. GCC
  passes a short in 2 bytes on the stack, LLVM in 4.

HelloRust ran Rust code, then crashed further on.


## 2. Hunting LLVM m68k bugs (82d25b59ab, a33d80f680, 1c48e956e6)

LLVM's M68k backend is experimental upstream, and most of the crashes
came from it. Each bug was found the same way: shrink the failing
Rust code until it fits in a few lines, look at the machine code,
compare with what GCC makes, write a fix, then test it with an LLVM
lit test and in qemu-m68k on a 68000, a 68020 and a 68040.

Bugs found, all silent (wrong code, no error) unless noted:

1. A5 was used as a spare register, but the Toolbox needs A5 during
   every trap. Fixed with -Ctarget-feature=+reserve-a5.
2. Checked multiplies became MULU.L/MULS.L, which a 68000 does not
   have, and 16-bit ones never reported overflow. Patch 0003. Before
   the patch, rt/m68000-mul.c emulated those instructions on a 68000
   with an illegal-instruction handler.
3. "Stack slot + index register" lost the index: b[n] = x wrote b[0].
   This broke from_utf8, format! and more. Patch 0001.
4. Tail calls became BRA.L (68020 only) on a 68000. Patch 0003.
5. A register copy placed between a compare and its branch changed
   the flags the branch tested. Patch 0001.
6. A narrowed AND/ADD node had no condition-code result; llc with
   assertions stopped (core::unicode). Patch 0002.
7. LLVM kept values in D2 across calls, but GCC treats D2 as scratch,
   so calls into Retro68's C library lost them: write() returned
   junk and output was garbled. Patch 0004.

To get these fixes into Rust builds, LLVM 23.1.7 is vendored in
../llvm-project exactly as released (c1f9149ca6). Our changes stay
apart, as patches in llvm-patches/. build-toolchain.bash --rust
builds a patched llc (build-llc.sh) and installs it as
m68k-apple-macos-llc. cargo then emits LLVM bitcode and rust-llc.sh
turns it into machine code with that llc. Assertions are on, so a
backend bug stops the build instead of producing wrong code.

After patch 0004, HelloRust ran to the end on Mac OS 9's 68k
emulator: heap, format!, output and Toolbox calls.


## 3. Toolbox bindings: macos-sys (71b6217afd, afcd84c2d1, 322ac915e6)

Rust cannot call most 68k Toolbox routines directly: in the C headers
they are inline traps (A-line instructions), some with register
arguments or selector codes, and all use Pascal calling. So
macos-sys has two parts:

- Generated Rust (gen.py): records, constants, low-memory globals and
  one function per call, from the free multiversal definitions that
  Retro68 already ships. Record layouts follow GCC's 68k rules (2-byte
  alignment), and each size is checked when the crate compiles.
- Generated C glue (glue/toolbox.c): one small C function per call,
  built by Retro68's GCC from Multiverse.h. The trap, the registers
  and Pascal calling stay with the C header, which is known to be
  right. The glue includes only Multiverse.h, so it builds with the
  free or the Apple interfaces.

Callbacks (Pascal routines the Toolbox calls back) go through a
trampoline in the glue: XProcPtr_from(f) stores a Rust extern "C"
function and returns a Pascal routine that calls it. RustWindow draws
its diagonal line through a QuickDraw bottleneck written in Rust this
way.

When Apple's Universal Interfaces are installed, gen_apple.py adds
about 3300 calls that only Apple's headers have (Appearance,
Navigation, QuickTime...). It runs at configure time and writes into
the build tree only: Apple's headers and anything made from them are
never committed or shipped.

Size: the glue first kept every call (333 KB), because 68k
applications are not built with -ffunction-sections. With it, and
--gc-sections, RustWindow is 6.6 KB.

Tested on Mac OS 9.1's 68k emulator: RustWindow with the free set,
and a variant calling RegisterAppearanceClient and DrawThemePlacard.


## 4. Porting the C samples (32eef806a0)

Each C sample in ../Samples got a Rust version that reuses its .r
file: RustDialog, RustLauncher, RustMPWTool (run inside MPW 3.6),
RustRaytracer, RustSystemExtension (an INIT) and RustWDEF (a window
definition, in the application and as a code resource). Each was run
on Mac OS 9.1's 68k emulator and compared with the C sample by eye.

Found on the way:

- RustWDEF stayed in the background until it answered the launch
  Apple event; its SIZE resource now says it is high-level-event
  aware.
- A panic in a program without a console showed nothing and quit.
  macos-rt now shows the message in a window.
- Code resources need FLAT in rust_link (no segment options).
- macos-sys gained the Pascal routines of libInterface that are not
  traps (Gestalt, FSRead, Eject...), 1426 calls in all.


## 5. PowerPC (5596fc4397, 070b960ad5)

Mac OS on PowerPC uses CFM: XCOFF objects with the AIX (PowerOpen)
calling convention, made into PEF by MakePEF. rustc's LLVM already
targets AIX, so a target file (targets/powerpc-apple-macos.json) was
enough, with no LLVM patches. Getting it right took several tries:

- vendor "apple" made rustc treat it like Darwin; changed.
- AIX requires relocation-model pic.
- The data layout needed f64:32:64 to match GCC's double alignment.
- Retro68's ar uses AIX big archives (<bigaf>), so archive-format
  aix_big.
- objcopy breaks XCOFF archives, so hide-builtins.sh is not run on
  PowerPC (there are no clashes there anyway).
- LLVM calls ___memmove and ___bzero; rt/ppc-aix-names.c forwards
  them to newlib.
- Retro68's GNU binutils read LLVM's XCOFF objects without trouble.

One ABI difference found by an ABI test program: rustc passes struct
arguments by pointer on 32-bit PowerPC, while Mac OS passes small
ones in registers. macos-sys passes records to its glue by pointer,
so it is not affected. For your own extern "C" calls, pass a 4-byte
struct as u32 and an 8-byte one as u64.

The same glue file, compiled for PowerPC, calls InterfaceLib.
Callbacks there need a routine descriptor, so the glue makes one with
New<X>UPP and keeps it.

Tested on Mac OS 9.1: the ABI test (no failures), HelloRust,
RustWindow (clicks, keys), RustDialog (user item frame through a
UPP), RustLauncher and RustRaytracer (107329 pixels a second against
C's 122019; most of the gap is sqrt).

Then the two samples that only exist on PowerPC:

- RustSharedLibrary: an import library written in Rust, and an
  application that imports beep and is_computer_on from it. Tested:
  the application calls the library.
- RustNDRV: a native driver. Its TheDriverDescription is byte for
  byte the C sample's. A driver must not import InterfaceLib, so
  rust_link got NO_GLUE, which leaves the Toolbox glue out. The VM
  has no device for it to drive, so a test program loaded it as a
  code fragment and sent it every DoDriverIO command; it answered
  each as the C driver does.


## 6. Carbon (2027-01-01)

Carbon is the same PowerPC code linked with CarbonLib.
RustRetro68.cmake sets `--cfg macos_carbon` for Carbon builds, so
programs and crates can pick Carbon code with `#[cfg(macos_carbon)]`.

The bindings had a gap: gen.py only bound traps and libInterface
routines, so every Carbon-only call (GetWindowPort, GetPortBounds,
InvalWindowRect...) was missing. gen.py now reads which API region of
Multiverse.h each call is in, and which stub library exports it, and
marks each call with where it exists: 68k, classic PowerPC (any
classic library in libppc: InterfaceLib, DragLib, ObjectSupportLib...)
or Carbon (CarbonLib). The free and the Apple stub libraries must
both have a routine, so programs link with either set. A call that
is missing somewhere gets a cfg, so using it there is a compile
error, not a link error.

Carbon hides the Toolbox records behind accessor calls; classic has
the records but not all of the calls. src/accessors.rs gives the
common accessors classic versions as well, so one source builds for
68k, PowerPC and Carbon. RustWindow was changed to use them. There is
no `qd` under Carbon.

Tested on Mac OS 9.1 with CarbonLib: RustWindow (drawing, the Rust
line callback through a Carbon UPP, clicks, quitting).


## 7. Tests: Rust against C (2027-01-01)

Rust/AutomatedTests follows ../AutomatedTests: ctest tests named
M68K./PPC./Carbon. plus Rust.<test>, built with
-DRETRO68_BUILD_RUST_TESTS=ON.

- Rust.ApiStatic (static.py) checks every record size, every field
  offset and every constant of macos-sys against C. The same list is
  compiled as C (GCC, Multiverse.h) and as Rust (macos-sys) for the
  target, both to assembly, and the numbers are read back and
  compared. Nothing has to run on a Mac. 3524 checks per target; all
  pass on 68k, PowerPC and Carbon. APITEST_SELFTEST=1 adds a check
  that must fail, to show that the checker catches a mismatch.
- Rust.ApiCalls (gen_calls.py, cases/*.txt) checks behaviour. Each
  test case is written once in a small C-like language; from it
  gen_calls.py writes a C program and a Rust program that make the
  same calls in the same order and write one line per result to the
  file "out", which LaunchAPPL hands back. The two outputs must be
  equal. The cases cover rectangles and points, regions, Fixed math,
  bit and string utilities, memory, dates, files, offscreen QuickDraw
  drawing (checked by a sum of the pixels) and TextEdit. Equal on
  all three targets.

The tests found real problems on their first runs:

- The free Multiverse.h declares HiWord and LoWord as routines on
  PowerPC, where no library has them, so even C calling them does
  not link there. Apple's headers make them macros on PowerPC. This
  is a bug in multiversal, to be fixed on its own.
- macos-sys offered those same routines to PowerPC programs; the new
  per-target marks (section 6) now keep them 68k only.
- gen_apple.py stopped seeing calls with a cfg in front and bound
  them a second time, so 68k programs failed to link with "multiple
  definition". Fixed.


## 8. Optimization levels and the weak points (2027-01-01)

The m68k backend was experimental for a reason, so the next step was
to look for trouble on purpose, in four ways.

Optimization levels. RustRetro68.cmake used to hand cargo the crate's
opt-level but always ran llc at -O2. Now llc follows the crate
(-O0 to -O3, s and z as -O2) and RUST_OPT_LEVEL / RUST_LTO override
both for a build. optlevels.sh builds ApiCalls (C and Rust) in 12
mixes of Rust opt-level, LTO and C -O and runs them all on the Mac;
every output must be the same. The Rust sizes now follow the level
(68k: 150 KB at 0, 47 KB at z). This found two harness problems: the
PowerPC C library lacks the AIX names ___memcmp and friends that LLVM
calls at some levels (now in rt/ppc-aix-names.c), and Retro68's newlib
printf has no %lld (the C side of the tests now formats 64-bit numbers
itself).

Torture test. torture/ is a Rust library that exercises what the
backend gets wrong most easily: address modes with index registers,
unaligned data, a 40 KB stack frame, shifts and bit counts, every
integer width up to 128 bits, floats, formatting, big structs passed
by value, dynamic dispatch, jump tables, collections, atomics, high
register pressure and inline assembly. qemu.sh builds it as a bare
program for qemu-m68k, the way RustRetro68.cmake builds for a Mac, at
every opt-level, as 68000 and as 68020 code, and compares the output
with the same library built for the build host. At first 27 of 30
runs differed. Atomics needed __sync_* routines (rt/m68k-sync.c).

The failures were narrowed down with two tools: a bisection that
compiles some functions of the program at a good setting and the
rest at a bad one until one function is left, and llvm-reduce for
the smallest IR. Four LLVM bugs came out, all silent:

8. 16 to 32 bit extends were done in place in address registers;
   EXT and AND have no such form and the encoder used the data
   register of the same number. Integer formatting. Patch 0005.
9. Frames over 32 KB: (d16,An) offsets and LINK.W sizes were cut to
   16 bits. Now a scratch address register is walked there with LEAs,
   and the encoder refuses a displacement that does not fit. Patch
   0006.
10. The MOVEM collapser merged spill reloads in the wrong register
   order, swapping two of them: 128-bit division at -O0. Patch 0007.
11. fastcc functions returning a struct popped a pointer that came in
   A0, overwriting the caller's saved register: a BTreeMap walk at
   opt-level z. Patch 0008.

The Mac run of the optlevels matrix then found one more, which the
qemu test could not see as it showed only in Toolbox test code:

12. An extending load stored straight to memory became one wide
   memory to memory MOVE: a byte read as four bytes, not extended.
   Every opt-level; `b as char` at -O0 printed garbage. Patch 0009.

With it, all 36 builds of the matrix (12 per target, C and Rust) give
the same output on Mac OS 9.1: 68k, PowerPC and Carbon.

Upstream's register-spills.ll test had bug 8 written into its
expected output.

After the fixes, 68000 code matches the host at every opt-level.
68020 code does not yet (32-bit arithmetic, float formatting, a
crash at -O1 and up): the default stays 68000 code. 68000 code run on
a 68020 also reads SR, which is privileged from the 68010 on; a Mac
runs programs in supervisor mode, so this only matters in qemu.

Inline assembly. asm-probe.sh assembles about 120 68000 instruction
forms with LLVM and with GNU as. 64 match, 2 are equivalent, 1 is
wrong ((d8,An,Dn.w) is encoded as Dn.l) and 53 are missing from
LLVM's assembler, among them pea, link, clr, tst, cmp #imm, addq,
subq, swap, exg, the word forms of mulu/divu and all BCD, ccr and sr
forms. Branches farther than 32 KB stop llc ("Cannot relax"): a
68000 needs an inverted Bcc around a JMP. The torture test keeps each
area in its own function to stay under that limit. Inline assembly
in Rust is usable for simple code but needs care.

Encoder check. encoder-check.sh compiles each module of a program
both straight to an object and through GNU as, and compares the
instructions. This is how bugs 8 and 9 were first seen.

## 9. A 68020 Mac in Basilisk II, and soft float (2027-01-01)

qemu's user mode is not a Mac, so the torture test also became a Mac
application (torture/mac, ctest Rust.Torture). It first ran on Mac OS
9.1 on PowerPC and matched the host.

For 68k the test needed a 68020, which Mini vMac does not have.
Basilisk II does: a IIci ROM, CPU 68020 with FPU, Mac OS 7.6. It runs
headless on a virtual kwin_wayland display (SDL blocks until its
window is shown, which never happens on a locked screen). The test
program becomes the boot shell: the Finder name in the boot blocks is
changed to its name. Built with RETRO68_TEST_SHUTDOWN=ON it calls
ShutDwnPower when done; hfsutils copies "out" back. A run takes
seconds.

Two findings:

- 68000 code matched the host except the two float lines. Rust's
  soft float came from libgcc, not compiler_builtins:
  hide-builtins.sh made every clashing compiler_builtins symbol local,
  floats included. libgcc's m68k soft float (lb1sf68.S) is not IEEE.
  A C test against x86 showed x/0 = NaN, inf*NaN = inf,
  -3.5f - -3.5f = -0, and results one ulp off. qemu never saw this:
  its bare link has no libgcc. The soft-float helpers now stay global.
  Plain C programs still use libgcc's.

  The causes, found in lb1sf68.S (the same file as GCC master):
  - __divdf3: finite / 0 gave NaN when the dividend's low mantissa
    word was not zero (1e300 / 0). Ldivdf$b$0 tests that word for NaN
    without first checking for an infinite high word.
  - __muldf3: inf * NaN gave inf. Lmuldf$a$nf returns overflow
    without looking at b.
  - __subsf3: x - x gave -0 for negative x. Lsubsf$0 keeps a's sign
    for a zero result.
  - Some products, quotients and a denormal tie are not correctly
    rounded (up to 0.75 ulp; the tie rounds away, not to even). Not
    tracked down.
  A fix for the first three was tested on qemu-m68k (ColdFire builds
  assemble too). It goes to GCC with a bug report, not into this
  tree.

- 68020 code failed as under qemu. A split of the program by function
  (68010 code for one half, 68020 for the other) found Grisu's float
  formatter. Called alone from an IR driver under qemu, it gave wrong
  digits. llvm-reduce (with a check that rejects loads through
  poison) cut it to one sdiv. GNU objdump showed the cause: DIVS.L
  and DIVU.L were encoded with Dr = D0, which is DIVSL/DIVUL, so every
  32-bit divide also wrote its remainder to D0. Patch 0010. The lit
  test used D0 as the destination, which hid it.

After the fix the torture test passes at every opt-level as 68000
code and as 68020 code (68020 to 68060) under qemu, and both builds
match the host in Basilisk II. The 12-way opt-level matrix also runs
there now (RUST_M68K_CPU picks the CPU; optlevels.sh passes CMake
arguments through): 24 programs, all equal.

PowerPC on System 7 came next, in SheepShaver: Mac OS 7.6 boots with
the Power Mac 9500 ROM (the 7300-9600 ROM is newer than 7.6 and is
refused). The lowmem binary of the SheepShaver AppImage runs without
root, so no sysctl change is needed. With the JIT a test run,
boot included, takes about two seconds. TortureRust matched the host,
and the PowerPC opt-level matrix gave 24 equal programs. Carbon needs
Mac OS 8.1 or later, so it is not tested on 7.6.

Then every PowerPC sample ran on 7.6, with screenshots: HelloRust,
RustWindow, RustDialog, RustRaytracer, RustLauncher and RustLibApp
all draw what they should. Edge cases:

- A Carbon build on 7.6 without CarbonLib: the Finder says CarbonLib
  is missing. A clean refusal.
- RustLibApp without RustLibrary: the Finder names the missing
  library. With the library in Extensions it works.
- 16 MB of RAM: the raytracer runs as before.
- HelloRust showed "free memory: 4000 bytes". That is right for a
  heap that has not grown yet. The sample now calls MaxApplZone first
  and shows about 940 KB.

One run with the library in Extensions, launched from Startup Items,
failed with "an unexpected error". The C SharedLibrary sample failed
the same way once ("not found"), and both worked on a second run. It
looks like a startup-time race in the system, not our code.
Quitting works: under Xvfb (kwin's headless session drops XTest
input), RustWindow quits on q, RustDialog on its Quit button and
HelloRust on Return, each back to the Finder without a bomb.

## 10. A real program: Jazz Jackrabbit (2027-01-01)

The Jazz Jackrabbit 1 Rust port (jazz1-rs-classicmacos, about 50,000
lines) got a Toolbox front end in place of SDL2 and a small std
stand-in (macstd). It is the first big program built with this. It
runs in Basilisk II (Quadra 650 ROM, 68040, Mac OS 7.6) through the
intro and menus, with keys, in 4 MB of game memory. Three bugs came
out of it:

- llc stopped with "Cannot relax the instruction" on a branch over
  32 KB. The 68000 has no Bcc.L, and the relaxation had nothing to
  turn a 16-bit branch into. Patch 0011: below the 68020 a far branch
  is an opposite short branch over an absolute JMP. Only the
  assertions in our llc caught it; a release llc would have written
  a wrapped offset.

- Some builds quit at once with error type 3 (illegal instruction),
  before main. A build one line different ran. No debugger was at
  hand, so a launcher app hooked the illegal-instruction, bus and
  address error vectors, started the game and saved the PC, the code
  around it and the stack. The crash was in Retro68Relocate: the
  relocations were read 4 bytes off. Elf2Mac wrote .data straight
  after .text, but the link put it at its alignment: Rust data needs
  8 bytes, so when .text was not a multiple of 8 every .data byte
  and the relocation table moved. Retro68's own C never has data
  aligned to more than 4. Elf2Mac now pads each section to its link
  address (Elf2Mac/Object.cc).

- The game's log was rewritten at each flush and most key presses
  were lost. AtomicBool::swap stored 0. The build had used an old
  installed RustRetro68.cmake, from before rt/m68k-sync.c, so the
  __sync_* helpers came from libretrocrt instead (upstream's new
  atomic.c). Those take 1- and 2-byte values as GCC passes them;
  LLVM passes 4 bytes, so they read the wrong byte. rust_link links
  m68k-sync.c, whose versions win. Reinstalling fixed it: rebuild
  the toolchain's Rust/ part after pulling.

Then the check that matters: the game has a test mode that writes a
hash of every frame, as the desktop build does. With the same start
and clock, every build matched the desktop frame for frame: 68k in
Basilisk II (4550 frames), PowerPC in SheepShaver on 7.6 (7349) and
Carbon in QEMU on Mac OS 9.1 (7000). The PowerPC and Carbon builds
came from the same code with no change and run at full speed. The
one fault on the way was the game's own front end (it blanked the
320x199 gameplay picture).

68k speed is the open problem. A sampling profiler (a Time Manager
task that finds the interrupted PC in the exception frame) showed
where the time went: a multiply call per pixel, memcpy calls for 2-
and 4-byte copies, strings formatted on every call, and
WaitNextEvent every 15 ms. With those fixed the intro keeps up on a
68040, but menus and gameplay still run at a tenth of real time: the
port keeps the original's emulated PC memory and VGA, which costs
more than a 68040 has.

## 11. Jazz Jackrabbit 2 (2027-01-01)

The second real program: the Jazz Jackrabbit 2 Rust port (about
100,000 lines: the game logic, an AngelScript engine, a module player,
the menus and a software renderer in f32). The game's own main.rs is
built as the Mac library with a feature that leaves out SDL and the
network; a Toolbox front end takes their place. It compiled for
PowerPC with eleven small gaps in macstd (float functions,
thread::scope, a few file calls) and none in the compiler.

On the first run under SheepShaver, a 600-frame trace of a level
(positions, speeds and states of everything, each frame) matched the
desktop build line for line, and two rendered frames matched byte for
byte.

Carbon quit without a message while loading the level. The cause was
the stack: the classic build grows it with SetApplLimit, which Carbon
does not have, and the game's call chains overflow the default one. A
Carbon program that needs a big stack has to run on a Thread Manager
thread with its own stack (NewThread with a stack size, the main
thread yielding until it ends). With that, the Carbon trace under QEMU
(Mac OS 9.1) matched too.

Other things a real Mac program needs, found on the way: HFS names are
at most 31 bytes (even on HFS+ through the FSSpec calls), so long file
names need a fixed short form; and the Quit Apple Event has to be
handled, or the Finder's Shut Down cannot end the program.

Both builds are slow for now (a few frames a second): the renderer
draws a 720x405 frame in f32 every frame.

## Layout

All of this is kept so that merging it upstream later stays simple:
Rust work only in Rust/ and the Samples/Rust* and HelloRust folders,
following upstream's own layout, with few and small changes outside.
The changes outside are listed in README.md under "Merging". The four
C fixes made along the way for MacShell are each on a branch of their
own as well.


## Still to do

- The Apple-only part of macos-sys on PowerPC and Carbon (it is 68k
  only now).
- Port the other samples to Carbon.
- Run the tests through LaunchAPPL on the test Mac, not by hand.
- More call test cases, toward every safe call.
- Test on a real 68k Mac.
- Keep finding and fixing LLVM m68k bugs, each with a lit test and a
  qemu run. Open now: the missing assembler forms.
- Jazz Jackrabbit: sound (Sound Manager), and 68k speed.
- Jazz Jackrabbit 2: speed, sound, and a 68k build for fast
  emulators (QEMU q800) as a test.
- One install: build-toolchain.bash alone gives a working Rust
  toolchain, proven by a clean build from a fresh clone.
- File the lb1sf68.S report with GCC (Bugzilla needs an account).
