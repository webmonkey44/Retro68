#!/bin/sh
# hide-builtins.sh PREFIX IN.a OUT.a CLIBS...
#
# Rust's compiler_builtins defines memcpy, memset, strlen, __mulsi3 and
# friends. Linked first, they would replace newlib's and libgcc's for
# the whole program, including Retro68's startup code, which runs
# before relocation and must not reach absolute-addressed Rust code.
# Make every such symbol local, so the C versions are used everywhere.
set -e
prefix=$1 in=$2 out=$3
shift 3
list=$out.hide
"${prefix}nm" -g --defined-only "$@" 2>/dev/null | awk 'NF==3{print $3}' | sort -u > "$list.c"
"${prefix}nm" -g --defined-only "$in" 2>/dev/null | awk 'NF==3{print $3}' | sort -u > "$list.r"
comm -12 "$list.r" "$list.c" > "$list"
"${prefix}objcopy" --localize-symbols="$list" "$in" "$out"
rm -f "$list.c" "$list.r"
