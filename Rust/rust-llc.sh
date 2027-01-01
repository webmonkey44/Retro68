#!/bin/sh
# rust-llc.sh LLC AR RAW.a CARGO_TARGET_DIR OUT.a [LLC FLAGS...]
#
# Machine code for a Rust static library from Retro68's own (patched)
# llc instead of the LLVM inside rustc, which has m68k bugs we fixed
# (see LLVM-PATCHES.md).
#
# cargo builds with -Clinker-plugin-lto, so RAW.a holds LLVM bitcode:
# every member that is bitcode goes through LLC. compiler_builtins is
# never LTO'd and arrives as rustc's machine code; it is replaced by its
# bitcode (cargo also passes --emit=llvm-bc), compiled the same way.
set -e
[ $# -ge 5 ] || { echo "usage: $0 LLC AR RAW.a CARGO_TARGET_DIR OUT.a [FLAGS]" >&2; exit 2; }
LLC=$1 AR=$2 RAW=$3 TDIR=$4 OUT=$5
shift 5
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
mkdir "$W/in" "$W/out"
(cd "$W/in" && "$AR" x "$RAW")
n=0
for f in "$W"/in/*.o; do
	b=$(basename "$f")
	if [ "$(head -c4 "$f" | od -An -tx1 | tr -d ' \n')" = 4243c0de ]; then
		"$LLC" "$@" -filetype=obj "$f" -o "$W/out/$b"
		n=$((n + 1))
	else
		case $b in
		compiler_builtins-*) ;;			# replaced below
		*) cp "$f" "$W/out/$b" ;;
		esac
	fi
done
cb=$(find "$TDIR" -name 'compiler_builtins-*.bc' -exec ls -t {} + 2>/dev/null | head -1)
[ -n "$cb" ] || { echo "rust-llc: no compiler_builtins bitcode in $TDIR" >&2; exit 1; }
"$LLC" "$@" -filetype=obj "$cb" -o "$W/out/compiler_builtins.o"
[ "$n" -gt 0 ] || { echo "rust-llc: no bitcode in $RAW (-Clinker-plugin-lto?)" >&2; exit 1; }
rm -f "$OUT"
"$AR" rcs "$OUT" "$W"/out/*.o
