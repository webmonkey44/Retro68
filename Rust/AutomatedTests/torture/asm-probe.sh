#!/bin/sh
# asm-probe.sh TOOLCHAIN_DIR [LIST]
#
# How much of the 68000 LLVM's M68k assembler knows, against GNU as.
# Each line of LIST (default asm-probe.txt) is assembled by both:
#   SAME     the same bytes
#   EQUIV    other bytes, but objdump reads both as the same
#            instruction (ADDI for ADDQ, AND #imm for ANDI...)
#   BAD      a different instruction
#   MISSING  LLVM does not take it (GNU as does)
# Then branch relaxation: a forward and a backward branch over 100
# bytes, 1000 bytes and 40000 bytes, for BRA, BSR and Bcc; LLVM must
# assemble each to something that reaches.
# Prints a table and the totals. Exit status 0 when nothing is BAD.
here=$(cd "$(dirname "$0")" && pwd)
tc=$1 list=${2:-$here/asm-probe.txt}
mc=$tc/bin/m68k-apple-macos-llvm-mc
as=$tc/bin/m68k-apple-macos-as
od=$tc/bin/m68k-apple-macos-objdump
[ -x "$mc" ] || { echo "no $mc (build-toolchain.bash --rust)" >&2; exit 2; }
w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT

# objdump's view of an object: the instruction words and the text,
# with the immediate/quick/address forms folded into the base name.
dis() {
	"$od" -d "$1" 2>/dev/null | awk -F'\t' '/^ +[0-9a-f]+:/ { print $3 }' |
		sed -E 's/^(add|sub|and|or|eor|cmp)[iqa]/\1/; s/^movea/move/; s/^moveq/movel/; s/ +$//'
}

same=0 equiv=0 bad=0 missing=0
while IFS= read -r ins; do
	case $ins in ''|'#'*) continue ;; esac
	printf '%s\n' "$ins" > "$w/i.s"
	if ! "$as" -m68000 "$w/i.s" -o "$w/g.o" 2>/dev/null; then
		printf '%-8s %s (GNU as does not take it either)\n' SKIP "$ins"
		continue
	fi
	if ! "$mc" -triple=m68k -mcpu=M68000 -filetype=obj "$w/i.s" -o "$w/l.o" 2>"$w/err"; then
		missing=$((missing + 1))
		printf '%-8s %s\n' MISSING "$ins"
		continue
	fi
	"$od" -s -j .text "$w/g.o" | sed -n '5,$p' > "$w/g.hex"
	"$od" -s -j .text "$w/l.o" | sed -n '5,$p' > "$w/l.hex"
	if cmp -s "$w/g.hex" "$w/l.hex"; then
		same=$((same + 1))
	elif [ "$(dis "$w/g.o")" = "$(dis "$w/l.o")" ]; then
		equiv=$((equiv + 1))
		printf '%-8s %s: %s\n' EQUIV "$ins" "$(dis "$w/l.o" | head -1)"
	else
		bad=$((bad + 1))
		printf '%-8s %s: GNU %s, LLVM %s\n' BAD "$ins" "$(dis "$w/g.o" | tr '\n' ';')" "$(dis "$w/l.o" | tr '\n' ';')"
	fi
done < "$list"

relax=0 rbad=0
for b in bra bsr bne; do
	for n in 50 500 20000; do
		for dir in fwd back; do
			if [ $dir = fwd ]; then
				{ echo "$b L1"; i=0; while [ $i -lt $n ]; do echo nop; i=$((i + 1)); done; echo "L1: rts"; } > "$w/r.s"
			else
				{ echo "L1: nop"; i=0; while [ $i -lt $n ]; do echo nop; i=$((i + 1)); done; echo "$b L1"; } > "$w/r.s"
			fi
			relax=$((relax + 1))
			if "$mc" -triple=m68k -mcpu=M68000 -filetype=obj "$w/r.s" -o "$w/r.o" 2>"$w/err"; then
				# The branch must land on L1.
				t=$("$od" -d "$w/r.o" | awk -v b=$b -F'\t' '$3 ~ "^"b { print $3 }' | head -1)
				l=$("$od" -t "$w/r.o" | awk '$NF == "L1" { print $1 }' | sed 's/^0*//; s/^$/0/')
				case $t in *" $l "*|*" $l <"*|*" $l") ;; *) rbad=$((rbad + 1)); printf '%-8s %s %s %d bytes: %s (L1 at %s)\n' BAD $b $dir $((n * 2)) "$t" "$l" ;; esac
			else
				rbad=$((rbad + 1))
				printf '%-8s %s %s %d bytes: %s\n' BAD $b $dir $((n * 2)) "$(grep -m1 -o 'Cannot relax[^,]*\|error:.*' "$w/err")"
			fi
		done
	done
done
echo "instructions: $same same, $equiv equivalent, $bad bad, $missing missing"
echo "branches: $((relax - rbad)) of $relax reach"
[ $bad -eq 0 ] && [ $rbad -eq 0 ]
