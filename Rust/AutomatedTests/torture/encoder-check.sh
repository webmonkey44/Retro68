#!/bin/sh
# encoder-check.sh TOOLCHAIN_DIR ARCHIVE CPU [LLC FLAGS...]
#
# LLVM's M68k object writer against GNU as. Every LLVM bitcode member
# of ARCHIVE (a Rust staticlib built with -Clinker-plugin-lto, so core,
# alloc and the program) is compiled twice by Retro68's llc: straight
# to an object, and to assembly that GNU as assembles. The two
# disassemblies must agree, instruction by instruction. A difference
# is an encoding bug (or a printing bug) in LLVM's M68k backend.
# CPU is the llc -mcpu (M68000, M68020...).
tc=$1 ar=$2 cpu=$3
shift 3 || { echo "usage: $0 TOOLCHAIN_DIR ARCHIVE CPU [LLC FLAGS]" >&2; exit 2; }
llc=$tc/bin/m68k-apple-macos-llc
as=$tc/bin/m68k-apple-macos-as
od=$tc/bin/m68k-apple-macos-objdump
w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
ar=$(cd "$(dirname "$ar")" && pwd)/$(basename "$ar")
(cd "$w" && "$tc/bin/m68k-apple-macos-ar" x "$ar")
gas_cpu=${cpu#M}
# Instruction words and text, without addresses and symbol offsets.
dis() {
	"$od" -d "$1" | awk -F'\t' '/^[0-9a-f]+ <.*>:$/ { print } /^ +[0-9a-f]+:/ { print $2 "\t" $3 }' |
		sed -E 's/ +\t/\t/; s/<[^>]*>//g; s/ +$//'
}
n=0 bad=0
for f in "$w"/*.o; do
	[ "$(head -c4 "$f" | od -An -tx1 | tr -d ' \n')" = 4243c0de ] || continue
	n=$((n + 1))
	b=$(basename "$f" .o)
	"$llc" -mcpu="$cpu" "$@" -filetype=obj "$f" -o "$w/$b.llvm.o" 2>"$w/$b.err" || { echo "$b: llc failed: $(grep -m1 -i 'error\|cannot' "$w/$b.err")"; bad=$((bad + 1)); continue; }
	"$llc" -mcpu="$cpu" "$@" -filetype=asm "$f" -o "$w/$b.s" 2>>"$w/$b.err"
	# LLVM writes comments with ';', which GNU as reads as a separator.
	sed -i 's/[[:space:]]*;.*$//' "$w/$b.s"
	if ! "$as" -m"$gas_cpu" "$w/$b.s" -o "$w/$b.gas.o" 2>"$w/$b.aserr"; then
		echo "$b: GNU as does not take LLVM's assembly:"
		grep -m5 -i 'error' "$w/$b.aserr" | sed 's/^/    /'
		bad=$((bad + 1))
		continue
	fi
	dis "$w/$b.llvm.o" > "$w/$b.l"
	dis "$w/$b.gas.o" > "$w/$b.g"
	if ! cmp -s "$w/$b.l" "$w/$b.g"; then
		d=$(diff "$w/$b.g" "$w/$b.l" | grep -c '^>')
		echo "$b: $d instructions differ, first ones (< GNU, > LLVM):"
		diff "$w/$b.g" "$w/$b.l" | grep '^[<>]' | head -8 | sed 's/^/    /'
		bad=$((bad + 1))
	fi
done
echo "$n modules, $bad with differences"
[ $bad -eq 0 ]
