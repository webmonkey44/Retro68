#!/bin/sh
# qemu.sh TOOLCHAIN_DIR OUT_DIR [OPT_LEVEL...]
#
# The torture tests on qemu-m68k, against the build host. For each
# opt-level (default: 0 1 2 3 s z): build the bare m68k program the
# way RustRetro68.cmake builds Rust for a Mac (bitcode, Retro68's
# patched llc at the matching -O, A5 reserved), link it with
# Retro68's ld and run it. 68000 code runs on a 68000; 68020 code on
# a 68020, 68030, 68040 and 68060. (68000 code on a 68020 traps in
# qemu's user mode where LLVM reads SR, which only supervisor mode
# may do from the 68010 on; a Mac runs programs in supervisor mode.)
# Every output must equal the host's.
set -e
# A crash is a result here; qemu would drop a core file in the cwd.
ulimit -c 0
here=$(cd "$(dirname "$0")" && pwd)
tc=$1 out=$2
shift 2 || { echo "usage: $0 TOOLCHAIN_DIR OUT_DIR [OPT_LEVEL...]" >&2; exit 2; }
[ $# -gt 0 ] || set -- 0 1 2 3 s z
mkdir -p "$out"
out=$(cd "$out" && pwd)
pin=$(cat "$here/../../rust-toolchain")
(cd "$here/host" && CARGO_TARGET_DIR="$out/host" cargo +"$pin" run -q --release) > "$out/host.txt"
bad=0
for lvl; do
for code in 68000 68020; do
	t=$out/o$lvl-$code
	(cd "$here/qemu" && CARGO_TARGET_DIR="$t" CARGO_PROFILE_RELEASE_OPT_LEVEL=$lvl \
		RUSTFLAGS="-Ctarget-cpu=M$code -Ctarget-feature=+reserve-a5 -Crelocation-model=static -Ccode-model=large -Clinker-plugin-lto --emit=llvm-bc,link" \
		cargo +"$pin" build -q --release --target m68k-unknown-none-elf -Zbuild-std=core,alloc 2>"$t.log") \
		|| { echo "o$lvl $code: build failed, see $t.log"; bad=$((bad + 1)); continue; }
	case $lvl in [0-3]) O=-O$lvl ;; *) O=-O2 ;; esac
	"$here/../../rust-llc.sh" "$tc/bin/m68k-apple-macos-llc" "$tc/bin/m68k-apple-macos-ar" \
		"$t/m68k-unknown-none-elf/release/libtorture_qemu.a" "$t" "$t/llc.a" \
		$O -mcpu=M$code -mattr=+reserve-a5 -relocation-model=static -code-model=large \
		-function-sections -data-sections 2>>"$t.log" \
		|| { echo "o$lvl $code: llc failed, see $t.log"; bad=$((bad + 1)); continue; }
	# The __sync_* atomics, without the interrupt mask (user mode).
	"$tc/bin/m68k-apple-macos-gcc" -O2 -m$code -DM68K_SYNC_NO_MASK -c \
		"$here/../../rt/m68k-sync.c" -o "$t/sync.o" 2>>"$t.log"
	"$tc/m68k-apple-macos/bin/ld.real" -m m68kelf -static -e _start -Ttext=0x80000 \
		--gc-sections -o "$t.elf" --whole-archive "$t/llc.a" --no-whole-archive "$t/sync.o" 2>>"$t.log" \
		|| { echo "o$lvl $code: link failed, see $t.log"; bad=$((bad + 1)); continue; }
	case $code in 68000) cpus=m68000 ;; *) cpus="m68020 m68030 m68040 m68060" ;; esac
	for cpu in $cpus; do
		timeout 60 qemu-m68k -cpu $cpu "$t.elf" > "$t.$cpu.txt" 2>&1 || true
		if cmp -s "$out/host.txt" "$t.$cpu.txt"; then
			r=ok
		else
			r="DIFFERS ($(diff "$out/host.txt" "$t.$cpu.txt" | grep -c '^>') lines)"
			bad=$((bad + 1))
		fi
		echo "o$lvl $code code on $cpu: $r"
	done
done
done
echo "$bad bad"
[ $bad -eq 0 ]
