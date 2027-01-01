# RustRetro68.cmake -- build a Rust static library for the Retro68
# target CMake is configured for, and link it into an application:
#
#   include(RustRetro68)
#   rust_staticlib(NAME CRATE_DIR)   ->  library target NAME_rust
#   rust_link(APP NAME)
#
# Experimental, 68k, PowerPC and Carbon: see Rust/README.md.
# cargo runs every build (it is quick when nothing changed). core and
# alloc are built from source for the Mac target (-Zbuild-std), so a
# nightly toolchain with rust-src is needed: the one named in
# rust-toolchain, whose LLVM matches our m68k llc (build-toolchain.bash
# installs it).

# In the source tree this file is Rust/cmake/; installed, it is
# <toolchain>/<triple>/cmake/ and the rest is in ../rust/.
if(EXISTS ${CMAKE_CURRENT_LIST_DIR}/../macos-rt)
    set(RUST_RETRO68_DIR ${CMAKE_CURRENT_LIST_DIR}/..)
else()
    set(RUST_RETRO68_DIR ${CMAKE_CURRENT_LIST_DIR}/../rust)
endif()

# The pinned nightly: rustc hands LLVM bitcode to our llc, which reads
# only its own LLVM version's.
file(STRINGS ${RUST_RETRO68_DIR}/rust-toolchain rust_pin LIMIT_COUNT 1)
set(RUST_TOOLCHAIN ${rust_pin} CACHE STRING "rustup toolchain for the Mac builds (pinned in rust-toolchain)")

if(CMAKE_SYSTEM_NAME MATCHES "RetroPPC|RetroCarbon")
    # 32-bit XCOFF with the AIX (PowerOpen) calling convention, which is
    # what Mac OS uses; Retro68's ld links it and MakePEF makes the PEF.
    # rustc's LLVM does this well; no llc of our own is needed.
    # Carbon is the same code linked with CarbonLib; macos_carbon picks
    # the calls Carbon has (macos-sys) and leaves out the rest.
    set(RUST_TARGET ${RUST_RETRO68_DIR}/targets/powerpc-apple-macos.json)
    set(RUST_TARGET_NAME powerpc-apple-macos)
    set(RUST_FLAGS "")
    if(CMAKE_SYSTEM_NAME MATCHES "RetroCarbon")
        set(RUST_FLAGS "--cfg macos_carbon")
    endif()
elseif(CMAKE_SYSTEM_NAME MATCHES Retro68)
    set(RUST_TARGET m68k-unknown-none-elf)
    set(RUST_TARGET_NAME m68k-unknown-none-elf)
    # Retro68 builds for the plain 68000 by default; so does this.
    # Absolute addresses (large code model), as Retro68's GCC makes: its
    # startup code relocates them. LLVM's small model reaches data
    # PC-relative with 16-bit offsets, too short for an application.
    # A5 belongs to the Toolbox (QuickDraw globals) during every trap;
    # GCC never touches it, LLVM uses it as a spare register unless told.
    # RUST_M68K_CPU picks another CPU for the Rust code (M68020 and up:
    # experimental, see README).
    set(RUST_M68K_CPU M68000 CACHE STRING "CPU for Rust code: M68000, M68010, M68020, M68030, M68040")
    set(RUST_FLAGS "-Ctarget-cpu=${RUST_M68K_CPU} -Ctarget-feature=+reserve-a5 -Crelocation-model=static -Ccode-model=large")
else()
    message(FATAL_ERROR "RustRetro68: not a Retro68 toolchain (${CMAKE_SYSTEM_NAME})")
endif()
# Programs may test macos_carbon too; tell rustc it is a known name.
string(APPEND RUST_FLAGS " --check-cfg=cfg(macos_carbon)")

# The C libraries whose symbols win over Rust's compiler_builtins.
get_filename_component(RUST_TC_BIN ${CMAKE_C_COMPILER} DIRECTORY)
string(REGEX REPLACE "gcc$" "" RUST_TC_PREFIX ${CMAKE_C_COMPILER})
execute_process(COMMAND ${CMAKE_C_COMPILER} -print-libgcc-file-name
    OUTPUT_VARIABLE RUST_LIBGCC OUTPUT_STRIP_TRAILING_WHITESPACE)
execute_process(COMMAND ${CMAKE_C_COMPILER} -print-file-name=libc.a
    OUTPUT_VARIABLE RUST_LIBC OUTPUT_STRIP_TRAILING_WHITESPACE)
execute_process(COMMAND ${CMAKE_C_COMPILER} -print-file-name=libretrocrt.a
    OUTPUT_VARIABLE RUST_LIBRETRO OUTPUT_STRIP_TRAILING_WHITESPACE)

# Retro68's own llc: LLVM 23.1.7 with our m68k fixes (LLVM-PATCHES.md),
# built by build-toolchain.bash (unless --no-rust). With it, cargo emits bitcode and
# rust-llc.sh makes the machine code. Without it rustc's own LLVM is
# used, which miscompiles (wrong stack addresses, flags, 68020 code on a
# 68000); that path is only kept for trying things out.
if(CMAKE_SYSTEM_NAME MATCHES "^Retro68$")
    find_program(RUST_LLC m68k-apple-macos-llc HINTS ${RUST_TC_BIN} NO_DEFAULT_PATH)
    if(RUST_LLC)
        set(RUST_LLC_FLAGS -mcpu=${RUST_M68K_CPU} -mattr=+reserve-a5
            -relocation-model=static -code-model=large
            -function-sections -data-sections)
        string(APPEND RUST_FLAGS " -Clinker-plugin-lto --emit=llvm-bc,link")
    else()
        message(WARNING "RustRetro68: no m68k-apple-macos-llc in ${RUST_TC_BIN};"
            " using rustc's own LLVM, which has known m68k miscompiles"
            " (calls into C can lose values: programs may crash)."
            " Build the toolchain without --no-rust to get it.")
    endif()
endif()

# Apple's Universal Interfaces have many calls the free definitions do
# not (Appearance, Navigation, QuickTime...). When the toolchain has
# those headers, gen_apple.py makes macos-sys bindings for them in the
# build tree; they are never written to the source tree.
option(RUST_MACOS_SYS_APPLE "macos-sys: add the calls only Apple's interfaces have" ON)
set(RUST_EXTRA_ENV)
set(RUST_APPLE_INC ${RUST_TC_BIN}/../universal/CIncludes)
if(CMAKE_SYSTEM_NAME MATCHES Retro68 AND RUST_MACOS_SYS_APPLE
        AND EXISTS ${RUST_APPLE_INC}/ConditionalMacros.h)
    find_package(Python3 COMPONENTS Interpreter QUIET)
    set(gen ${RUST_RETRO68_DIR}/macos-sys/gen_apple.py)
    if(EXISTS ${RUST_RETRO68_DIR}/../multiversal/defs)
        set(mv ${RUST_RETRO68_DIR}/../multiversal)     # source tree
    else()
        set(mv ${RUST_RETRO68_DIR}/multiversal)        # installed
    endif()
    set(out ${CMAKE_BINARY_DIR}/macos-sys-apple)
    if(Python3_FOUND)
        execute_process(COMMAND ${Python3_EXECUTABLE} -c "import yaml"
            RESULT_VARIABLE noyaml OUTPUT_QUIET ERROR_QUIET)
    endif()
    if(NOT Python3_FOUND OR noyaml)
        message(WARNING "RustRetro68: Python 3 with PyYAML is needed for the"
            " Apple-only macos-sys calls; building without them.")
    else()
        if(NOT EXISTS ${out}/apple.rs OR ${gen} IS_NEWER_THAN ${out}/apple.rs
                OR ${RUST_RETRO68_DIR}/macos-sys/src/generated.rs IS_NEWER_THAN ${out}/apple.rs)
            message(STATUS "RustRetro68: macos-sys calls from Apple's interfaces...")
            execute_process(COMMAND ${Python3_EXECUTABLE} ${gen} ${mv}
                    ${RUST_TC_BIN}/../multiversal/CIncludes/Multiverse.h
                    ${RUST_APPLE_INC} ${CMAKE_C_COMPILER} ${out}
                RESULT_VARIABLE rc)
            if(rc)
                file(REMOVE ${out}/apple.rs)
                message(WARNING "RustRetro68: gen_apple.py failed; building without"
                    " the Apple-only macos-sys calls.")
            endif()
        endif()
        if(EXISTS ${out}/apple.rs)
            string(APPEND RUST_FLAGS " --cfg macos_sys_apple")
            set(RUST_EXTRA_ENV MACOS_SYS_APPLE_RS=${out}/apple.rs)
            set(RUST_APPLE_GLUE ${out}/apple_glue.c)
        endif()
    endif()
endif()

# Optimization. By default the crate's own [profile.release] decides.
# RUST_OPT_LEVEL (0 1 2 3 s z) and RUST_LTO (ON/OFF) override it for
# every crate, through cargo's CARGO_PROFILE_RELEASE_* variables.
set(RUST_OPT_LEVEL "" CACHE STRING "Override the crates' opt-level (0 1 2 3 s z)")
set(RUST_LTO "" CACHE STRING "Override the crates' lto (ON or OFF)")

# The opt-level a crate is built with.
function(rust_opt_level dir out)
    set(level 3)                        # cargo's release default
    if(EXISTS ${dir}/Cargo.toml)
        file(READ ${dir}/Cargo.toml toml)
        if(toml MATCHES "\\[profile\\.release\\][^[]*opt-level *= *\"?([0-3sz])")
            set(level ${CMAKE_MATCH_1})
        endif()
    endif()
    if(NOT RUST_OPT_LEVEL STREQUAL "")
        set(level ${RUST_OPT_LEVEL})
    endif()
    set(${out} ${level} PARENT_SCOPE)
endfunction()

function(rust_staticlib name dir)
    set(tdir ${CMAKE_CURRENT_BINARY_DIR}/cargo)
    rust_opt_level(${dir} level)
    set(env)
    if(NOT RUST_OPT_LEVEL STREQUAL "")
        list(APPEND env CARGO_PROFILE_RELEASE_OPT_LEVEL=${RUST_OPT_LEVEL})
    endif()
    if(NOT RUST_LTO STREQUAL "")
        if(RUST_LTO)
            list(APPEND env CARGO_PROFILE_RELEASE_LTO=true)
        else()
            list(APPEND env CARGO_PROFILE_RELEASE_LTO=false)
        endif()
    endif()
    # 68k: llc makes the machine code, at the crate's level (s and z
    # are -O2 with the size attributes rustc puts on each function).
    set(llc_opt -O2)
    if(level MATCHES "^[0-3]$")
        set(llc_opt -O${level})
    endif()
    set(raw ${tdir}/${RUST_TARGET_NAME}/release/lib${name}.a)
    set(lib ${CMAKE_CURRENT_BINARY_DIR}/lib${name}-mac.a)
    set(mid ${raw})
    set(llc_step)
    if(RUST_LLC)
        set(mid ${CMAKE_CURRENT_BINARY_DIR}/lib${name}-llc.a)
        set(llc_step COMMAND ${RUST_RETRO68_DIR}/rust-llc.sh
            ${RUST_LLC} ${RUST_TC_PREFIX}ar ${raw} ${tdir} ${mid}
            ${llc_opt} ${RUST_LLC_FLAGS})
    endif()
    # 68k: compiler_builtins' copies of C library symbols are made
    # local, so newlib's win. PowerPC: not needed (no clashes), and
    # objcopy breaks XCOFF archives; the archive is used as it is.
    if(CMAKE_SYSTEM_NAME MATCHES "RetroPPC|RetroCarbon")
        set(hide_step ${CMAKE_COMMAND} -E copy ${mid} ${lib})
    else()
        set(hide_step ${RUST_RETRO68_DIR}/hide-builtins.sh
            ${RUST_TC_PREFIX} ${mid} ${lib}
            ${RUST_LIBC} ${RUST_LIBGCC} ${RUST_LIBRETRO})
    endif()
    add_custom_target(${name}_cargo ALL
        COMMAND ${CMAKE_COMMAND} -E env
            CARGO_TARGET_DIR=${tdir}
            "RUSTFLAGS=${RUST_FLAGS}"
            ${RUST_EXTRA_ENV} ${env}
            cargo +${RUST_TOOLCHAIN} build --release
                --target ${RUST_TARGET}
                -Zbuild-std=core,alloc
                -Zjson-target-spec
        ${llc_step}
        COMMAND ${hide_step}
        WORKING_DIRECTORY ${dir}
        BYPRODUCTS ${lib}
        USES_TERMINAL
        VERBATIM)
    add_library(${name}_rust STATIC IMPORTED GLOBAL)
    set_target_properties(${name}_rust PROPERTIES IMPORTED_LOCATION ${lib})
    add_dependencies(${name}_rust ${name}_cargo)
endfunction()

# rust_link(APP NAME [FLAT]) -- link the Rust library NAME into APP.
# 68k: one code segment (--mac-single). Rust's read-only data holds
# code addresses with offsets (vtables, panic locations); Elf2Mac's
# segmented model only allows plain jump-table entries. --gc-sections
# drops the parts of core and alloc that are not used.
# FLAT: APP is a code resource (an INIT, WDEF...) linked with
# -Wl,--mac-flat by its own CMakeLists; no segment option is added.
# NO_GLUE: leave out macos-sys's Toolbox glue; for code that uses only
# its types and constants. A PowerPC driver needs this: the glue would
# make the fragment import InterfaceLib, which drivers cannot.
function(rust_link app name)
    cmake_parse_arguments(RL "FLAT;NO_GLUE" "" "" ${ARGN})
    target_link_libraries(${app} ${name}_rust)
    if(CMAKE_SYSTEM_NAME MATCHES "^Retro68$")
        # rustc's own LLVM emits the 68020 MULU.L/MULS.L for checked
        # multiplies even for a 68000; this runs them there. Retro68's
        # llc does not emit them.
        if(NOT RUST_LLC)
            target_sources(${app} PRIVATE ${RUST_RETRO68_DIR}/rt/m68000-mul.c)
        endif()
        # Atomics: the 68000 has no CAS; LLVM calls __sync_* functions.
        target_sources(${app} PRIVATE ${RUST_RETRO68_DIR}/rt/m68k-sync.c)
        if(RL_FLAT)
            target_link_options(${app} PRIVATE -Wl,--gc-sections)
        else()
            target_link_options(${app} PRIVATE -Wl,--mac-single -Wl,--gc-sections)
        endif()
    endif()
    if(CMAKE_SYSTEM_NAME MATCHES "RetroPPC|RetroCarbon")
        target_sources(${app} PRIVATE ${RUST_RETRO68_DIR}/rt/ppc-aix-names.c)
    endif()
    # Toolbox glue for the macos-sys crate: one C function per call.
    # It includes only the free Multiverse.h, which every toolchain
    # has, so it builds the same with either set of interfaces. On
    # PowerPC the same file calls InterfaceLib.
    # One section per function, so --gc-sections can drop the calls
    # the program does not use (68k apps are not built this way).
    # Multiverse.h's CFM part has old-style declarations ("f()"), which
    # Retro68's own build turns into errors.
    if(RL_NO_GLUE)
        return()
    endif()
    set(glue ${RUST_RETRO68_DIR}/macos-sys/glue/toolbox.c)
    target_sources(${app} PRIVATE ${glue})
    set_source_files_properties(${glue} PROPERTIES
        INCLUDE_DIRECTORIES ${RUST_TC_BIN}/../multiversal/CIncludes
        COMPILE_OPTIONS "-ffunction-sections;-fdata-sections;-Wno-strict-prototypes")
    if(RUST_APPLE_GLUE)
        target_sources(${app} PRIVATE ${RUST_APPLE_GLUE})
        set_source_files_properties(${RUST_APPLE_GLUE} PROPERTIES
            INCLUDE_DIRECTORIES ${RUST_APPLE_INC}
            COMPILE_OPTIONS "-w;-ffunction-sections;-fdata-sections")
    endif()
endfunction()
