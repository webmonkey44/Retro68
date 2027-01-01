# LLVM for Rust on the 68k

`llvm-project/` is LLVM 23.1.7 exactly as released (tag llvmorg-23.1.7,
commit 6532c21545). It matches the LLVM inside the nightly rustc that
Rust/ uses, so rustc's bitcode can be fed to an llc built from here.

What was left out, to keep the tree small: everything but llvm/, cmake/,
third-party/ and libc/ (cmake needs libc), and of llvm/test everything
but the lit setup and the M68k tests.

Our changes are kept apart, as patches against that tree, in
Rust/llvm-patches/. Nothing in llvm-project/ is edited by hand: to change
LLVM, add or update a patch there.

Current patches (see each patch's message for details):

- 0001: "stack slot + register + constant" lost the register; a register
  copy between a compare and its branch changed the flags.
- 0002: narrowed arithmetic nodes had no CCR result (assertion).
- 0003: no 68020 instructions on a 68000 (checked multiply, tail jumps);
  16-bit checked multiplies reported no overflow.
- 0004: D2 is call clobbered, as in GCC; LLVM kept values in D2 across
  calls into GCC-built code and lost them.
- 0005: 16 to 32 bit extends ended in address registers, where the
  encoder silently used the data register of the same number.
- 0006: frames over 32 KB: (d16,An) offsets and LINK.W sizes were cut
  to 16 bits. The encoder now refuses a displacement that does not fit.
- 0007: the MOVEM collapser could swap two registers (128-bit division
  in compiler_builtins at -O0 came out wrong).
- 0008: fastcc functions returning a struct popped a pointer that was
  passed in A0, overwriting a word of the caller's frame.
- 0009: an extending load stored straight to memory became one wide
  memory to memory MOVE, with no extension.
- 0010: DIVS.L/DIVU.L (68020+) were encoded with Dr = D0, which made
  them DIVSL/DIVUL: the remainder overwrote D0.
- 0011: far branches below the 68020. A 16-bit branch out of range had
  nothing to relax to (no Bcc.L on the 68000). It becomes an opposite
  short branch over an absolute JMP.

The m68k backend is still experimental upstream. More fixes will follow
as Rust code finds them; each comes with an LLVM lit test and a run of the
qemu-m68k test (see Rust/README.md).

build-toolchain.bash --rust builds llc with the patches (Rust/build-llc.sh)
and installs it as toolchain/bin/m68k-apple-macos-llc. RustRetro68.cmake
uses it when it is there: cargo emits LLVM bitcode (-Clinker-plugin-lto,
--emit=llvm-bc) and Rust/rust-llc.sh makes the machine code with it.
Assertions are on, so a backend bug stops the build instead of producing
wrong code.

To work on a patch: copy llvm-project/, apply the patches with
`patch -p1`, commit them in a git repository there, change and test
(ninja llc FileCheck; llvm-lit llvm/test/CodeGen/M68k), and write the
series back with `git format-patch` into Rust/llvm-patches/.
