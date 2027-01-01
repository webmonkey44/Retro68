#!/bin/sh
# hide-builtins.sh PREFIX IN.a OUT.a CLIBS...
#
# Rust's compiler_builtins defines memcpy, memset, strlen, __mulsi3 and
# friends. Linked first, they would replace newlib's and libgcc's for
# the whole program, including Retro68's startup code, which runs
# before relocation and must not reach absolute-addressed Rust code.
# Make every such symbol local, so the C versions are used everywhere.
#
# Soft float is the exception: libgcc's m68k versions (lb1sf68.S) are
# not IEEE (x/0 gives NaN, not inf; inf*NaN gives inf; -3.5f - -3.5f
# gives -0; some results are one ulp off). compiler_builtins' are, and
# the startup code uses no floats, so they stay global and the whole
# program (newlib included) uses them.
set -e
softfloat='^__(add|sub|mul|div|neg|cmp|eq|ne|lt|le|gt|ge|unord|pow[i]?)[sdtx]f[23]$|^__(fix|fixuns|float|floatun)[a-z]*$|^__(extend|trunc)[a-z]*[sdtx]f2$'

prefix=$1 in=$2 out=$3
shift 3
list=$out.hide
"${prefix}nm" -g --defined-only "$@" 2>/dev/null | awk 'NF==3{print $3}' | sort -u > "$list.c"
"${prefix}nm" -g --defined-only "$in" 2>/dev/null | awk 'NF==3{print $3}' | sort -u > "$list.r"
comm -12 "$list.r" "$list.c" | grep -Ev "$softfloat" > "$list" || true
"${prefix}objcopy" --localize-symbols="$list" "$in" "$out"
rm -f "$list.c" "$list.r"
