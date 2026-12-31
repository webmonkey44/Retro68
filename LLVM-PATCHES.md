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

- 0001: two silent m68k miscompiles, on every CPU.
  1. "stack slot + register + constant" lost the register.
  2. A register copy between a compare and its branch changed the flags.

The m68k backend is still experimental upstream. More fixes will follow
as Rust code finds them; each comes with an LLVM lit test and a run of the
qemu-m68k test (see Rust/README.md).

Build an llc with the patches (M68k only):

    cp -r llvm-project /tmp/llvm-src && cd /tmp/llvm-src
    for p in .../Retro68/Rust/llvm-patches/*.patch; do patch -p1 < "$p"; done
    cmake -G Ninja -S llvm -B build -DCMAKE_BUILD_TYPE=Release \
        -DLLVM_TARGETS_TO_BUILD= -DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=M68k
    ninja -C build llc
