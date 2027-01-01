#!/bin/sh
# optlevels.sh -- the call tests at every optimization level.
#
#   optlevels.sh build TOOLCHAIN_FILE OUT_DIR [CMAKE ARGS...]
#   optlevels.sh run OUT_DIR [RUNNER]
#
# build: the C and Rust call tests (cases/*.txt) in 12 variants: Rust
# opt-level 0 1 2 3 s z, each with LTO on and off (RUST_OPT_LEVEL,
# RUST_LTO). The C program of each variant gets one of -O0 -O2 -Os
# -O3 in turn, so each C level is built three times. Prints the size
# of every program.
#
# run: runs every program with RUNNER (default: LaunchAPPL with
# $LAUNCH_FLAGS), which gets a .bin and must print what the program
# wrote to "out". All outputs must be the same: one optimization
# level that changes a result is a bug, in Rust, LLVM or GCC.
set -e
here=$(cd "$(dirname "$0")" && pwd)

case $1 in
build)
	tc=$2 out=$3
	[ -n "$tc" ] && [ -n "$out" ] || { echo "usage: $0 build TOOLCHAIN_FILE OUT_DIR [CMAKE ARGS]" >&2; exit 2; }
	shift 3
	mkdir -p "$out/src"
	cat > "$out/src/CMakeLists.txt" <<-EOF
	cmake_minimum_required(VERSION 3.13)
	project(RustOptLevels C CXX)
	list(PREPEND CMAKE_MODULE_PATH $here/../cmake)
	add_subdirectory($here tests)
	EOF
	i=0
	for lto in ON OFF; do
		for lvl in 0 1 2 3 s z; do
			case $((i % 4)) in 0) c=O0 ;; 1) c=O2 ;; 2) c=Os ;; 3) c=O3 ;; esac
			v=r$lvl-lto$(echo $lto | tr A-Z a-z)-c$c
			i=$((i + 1))
			cmake -S "$out/src" -B "$out/$v" -DCMAKE_TOOLCHAIN_FILE="$tc" \
				-DCMAKE_BUILD_TYPE= -DCMAKE_C_FLAGS=-$c \
				-DRUST_OPT_LEVEL=$lvl -DRUST_LTO=$lto "$@" >"$out/$v.log" 2>&1
			if make -C "$out/$v" >>"$out/$v.log" 2>&1; then
				printf "%-18s C %7d  Rust %7d\n" $v \
					$(wc -c < "$out/$v/tests/ApiCallsC.bin") \
					$(wc -c < "$out/$v/tests/ApiCallsRust.bin")
			else
				echo "$v: build failed, see $out/$v.log"
			fi
		done
	done
	;;
run)
	out=$2 runner=$3
	[ -n "$out" ] || { echo "usage: $0 run OUT_DIR [RUNNER]" >&2; exit 2; }
	[ -n "$runner" ] || runner="LaunchAPPL $LAUNCH_FLAGS"
	ref= bad=0 n=0
	for d in "$out"/r*/; do
		v=$(basename "$d")
		for app in ApiCallsC ApiCallsRust; do
			bin=$d/tests/$app.bin
			[ -f "$bin" ] || continue
			$runner "$bin" > "$out/$v.$app.out" 2>/dev/null || true
			n=$((n + 1))
			if ! grep -q "^== end" "$out/$v.$app.out"; then
				echo "$v $app: did not finish"
				bad=$((bad + 1))
			elif [ -z "$ref" ]; then
				ref=$out/$v.$app.out
			elif ! cmp -s "$ref" "$out/$v.$app.out"; then
				echo "$v $app: differs from $(basename "$ref")"
				diff "$ref" "$out/$v.$app.out" | head -10
				bad=$((bad + 1))
			fi
		done
	done
	echo "$n programs, $bad bad"
	[ $bad -eq 0 ]
	;;
*)
	sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
	exit 2
	;;
esac
