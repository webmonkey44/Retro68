# RustRetro68.cmake -- build a Rust static library for the Retro68
# target CMake is configured for, and link it into an application:
#
#   include(RustRetro68)
#   rust_staticlib(NAME CRATE_DIR)   ->  library target NAME_rust
#   rust_link(APP NAME)
#
# Experimental, 68k and PowerPC (not Carbon yet): see Rust/README.md.
# cargo runs every build (it is quick when nothing changed). core and
# alloc are built from source for the Mac target (-Zbuild-std), so a
# nightly toolchain with rust-src is needed.

# In the source tree this file is Rust/cmake/; installed, it is
# <toolchain>/<triple>/cmake/ and the rest is in ../rust/.
if(EXISTS ${CMAKE_CURRENT_LIST_DIR}/../macos-rt)
    set(RUST_RETRO68_DIR ${CMAKE_CURRENT_LIST_DIR}/..)
else()
    set(RUST_RETRO68_DIR ${CMAKE_CURRENT_LIST_DIR}/../rust)
endif()

if(CMAKE_SYSTEM_NAME MATCHES "RetroCarbon")
    message(FATAL_ERROR "RustRetro68: Carbon is not supported yet (68k and PowerPC only)")
elseif(CMAKE_SYSTEM_NAME MATCHES "RetroPPC")
    # 32-bit XCOFF with the AIX (PowerOpen) calling convention, which is
    # what Mac OS uses; Retro68's ld links it and MakePEF makes the PEF.
    # rustc's LLVM does this well; no llc of our own is needed.
    set(RUST_TARGET ${RUST_RETRO68_DIR}/targets/powerpc-apple-macos.json)
    set(RUST_TARGET_NAME powerpc-apple-macos)
    set(RUST_FLAGS "")
elseif(CMAKE_SYSTEM_NAME MATCHES Retro68)
    set(RUST_TARGET m68k-unknown-none-elf)
    set(RUST_TARGET_NAME m68k-unknown-none-elf)
    # Retro68 builds for the plain 68000 by default; so does this.
    # Absolute addresses (large code model), as Retro68's GCC makes: its
    # startup code relocates them. LLVM's small model reaches data
    # PC-relative with 16-bit offsets, too short for an application.
    # A5 belongs to the Toolbox (QuickDraw globals) during every trap;
    # GCC never touches it, LLVM uses it as a spare register unless told.
    set(RUST_FLAGS "-Ctarget-cpu=M68000 -Ctarget-feature=+reserve-a5 -Crelocation-model=static -Ccode-model=large")
else()
    message(FATAL_ERROR "RustRetro68: not a Retro68 toolchain (${CMAKE_SYSTEM_NAME})")
endif()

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
# built by build-toolchain.bash --rust. With it, cargo emits bitcode and
# rust-llc.sh makes the machine code. Without it rustc's own LLVM is
# used, which miscompiles (wrong stack addresses, flags, 68020 code on a
# 68000); that path is only kept for trying things out.
if(CMAKE_SYSTEM_NAME MATCHES "^Retro68$")
    find_program(RUST_LLC m68k-apple-macos-llc HINTS ${RUST_TC_BIN} NO_DEFAULT_PATH)
    if(RUST_LLC)
        set(RUST_LLC_FLAGS -O2 -mcpu=M68000 -mattr=+reserve-a5
            -relocation-model=static -code-model=large
            -function-sections -data-sections)
        string(APPEND RUST_FLAGS " -Clinker-plugin-lto --emit=llvm-bc,link")
    else()
        message(WARNING "RustRetro68: no m68k-apple-macos-llc in ${RUST_TC_BIN};"
            " using rustc's own LLVM, which has known m68k miscompiles"
            " (calls into C can lose values: programs may crash)."
            " Build the toolchain with --rust to get it.")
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

function(rust_staticlib name dir)
    set(tdir ${CMAKE_CURRENT_BINARY_DIR}/cargo)
    set(raw ${tdir}/${RUST_TARGET_NAME}/release/lib${name}.a)
    set(lib ${CMAKE_CURRENT_BINARY_DIR}/lib${name}-mac.a)
    set(mid ${raw})
    set(llc_step)
    if(RUST_LLC)
        set(mid ${CMAKE_CURRENT_BINARY_DIR}/lib${name}-llc.a)
        set(llc_step COMMAND ${RUST_RETRO68_DIR}/rust-llc.sh
            ${RUST_LLC} ${RUST_TC_PREFIX}ar ${raw} ${tdir} ${mid}
            ${RUST_LLC_FLAGS})
    endif()
    # 68k: compiler_builtins' copies of C library symbols are made
    # local, so newlib's win. PowerPC: not needed (no clashes), and
    # objcopy breaks XCOFF archives; the archive is used as it is.
    if(CMAKE_SYSTEM_NAME MATCHES "RetroPPC")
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
            ${RUST_EXTRA_ENV}
            cargo +nightly build --release
                --target ${RUST_TARGET}
                -Zbuild-std=core,alloc
                -Zjson-target-spec
        ${llc_step}
        COMMAND ${hide_step}
        WORKING_DIRECTORY ${dir}
        BYPRODUCTS ${lib}
        USES_TERMINAL)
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
        if(RL_FLAT)
            target_link_options(${app} PRIVATE -Wl,--gc-sections)
        else()
            target_link_options(${app} PRIVATE -Wl,--mac-single -Wl,--gc-sections)
        endif()
    endif()
    if(CMAKE_SYSTEM_NAME MATCHES "RetroPPC")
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
