#!/bin/sh
# build-llc.sh SRC BUILDDIR PREFIX -- build Retro68's m68k llc.
#
# Copies SRC/llvm-project (pristine LLVM), applies Rust/llvm-patches/,
# builds llc for M68k only and installs it as
# PREFIX/bin/m68k-apple-macos-llc. RustRetro68.cmake uses it in place of
# the LLVM inside rustc. llvm-mc comes along as
# PREFIX/bin/m68k-apple-macos-llvm-mc, for the assembler tests
# (AutomatedTests/torture/asm-probe.sh). Assertions stay on: a backend bug then stops
# the build instead of producing wrong code.
#
# Skipped when the sources and patches have not changed since the last
# build (BUILDDIR/llc.stamp). Needs cmake and a C++17 compiler; ninja
# is used when there is one.
set -e
[ $# -eq 3 ] || { echo "usage: $0 SRC BUILDDIR PREFIX" >&2; exit 2; }
SRC=$1 B=$2 P=$3
R=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$B"
B=$(cd "$B" && pwd)

stamp=$( (cat "$R"/llvm-patches/*.patch; cat "$R/build-llc.sh"; \
	cd "$SRC/llvm-project" && find llvm/lib/Target/M68k -type f | sort | xargs cat) \
	| cksum | cut -d' ' -f1)
if [ -x "$P/bin/m68k-apple-macos-llc" ] && [ -x "$P/bin/m68k-apple-macos-llvm-mc" ] && [ "$(cat "$B/llc.stamp" 2>/dev/null)" = "$stamp" ]; then
	echo "build-llc: m68k-apple-macos-llc is up to date"
	exit 0
fi

rm -rf "$B/llvm-src"
cp -R "$SRC/llvm-project" "$B/llvm-src"
for p in "$R"/llvm-patches/*.patch; do
	echo "build-llc: applying $(basename "$p")"
	(cd "$B/llvm-src" && patch -p1 -s < "$p")
done

GEN=
command -v ninja >/dev/null 2>&1 && GEN=-GNinja
cmake $GEN -S "$B/llvm-src/llvm" -B "$B/llvm-build" \
	-DCMAKE_BUILD_TYPE=Release -DLLVM_ENABLE_ASSERTIONS=ON \
	-DLLVM_TARGETS_TO_BUILD= -DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=M68k \
	-DLLVM_INCLUDE_TESTS=OFF -DLLVM_INCLUDE_BENCHMARKS=OFF \
	-DLLVM_INCLUDE_EXAMPLES=OFF -DLLVM_ENABLE_ZLIB=OFF -DLLVM_ENABLE_ZSTD=OFF \
	-DLLVM_ENABLE_LIBXML2=OFF -DLLVM_PARALLEL_LINK_JOBS=1
cmake --build "$B/llvm-build" --target llc llvm-mc -j "${BUILD_JOBS:-$(nproc 2>/dev/null || echo 4)}"
mkdir -p "$P/bin"
cp "$B/llvm-build/bin/llc" "$P/bin/m68k-apple-macos-llc"
cp "$B/llvm-build/bin/llvm-mc" "$P/bin/m68k-apple-macos-llvm-mc"
echo "$stamp" > "$B/llc.stamp"
echo "build-llc: installed $P/bin/m68k-apple-macos-llc"
