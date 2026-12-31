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
