# Tests for the Rust support, in the style of Retro68's AutomatedTests:
# named <target>.Rust.<test> and run with ctest.
#
#   Rust.ApiStatic  every record size, field offset and constant of
#                   macos-sys against C (static.py). Runs on the host.
#   Rust.ApiCalls   the same Toolbox calls from C and from Rust
#                   (gen_calls.py, cases/*.txt); both run on the Mac
#                   through LaunchAPPL and must print the same.
#   Rust.Torture    torture/, aimed at the weak spots of the code
#                   generator, on the Mac against the same code built
#                   for the build host (torture/mac, torture/host).
#
# Needs a nightly Rust with rust-src, and Python 3 with PyYAML.

find_package(Python3 COMPONENTS Interpreter REQUIRED)
find_program(LAUNCH_APPL LaunchAPPL PATH "${CMAKE_INSTALL_PREFIX}/../bin/")
include(RustRetro68)

if(CMAKE_SYSTEM_NAME MATCHES "RetroCarbon")
    set(prefix "Carbon.")
    set(target carbon)
elseif(CMAKE_SYSTEM_NAME MATCHES "RetroPPC")
    set(prefix "PPC.")
    set(target ppc)
else()
    set(prefix "M68K.")
    set(target 68k)
endif()

# The launch settings are cache entries of ../../AutomatedTests.
set(launch_flags ${RETRO68_TEST_CONFIG})
if(RETRO68_LAUNCH_METHOD AND NOT RETRO68_LAUNCH_METHOD MATCHES "NONE")
    list(PREPEND launch_flags -e${RETRO68_LAUNCH_METHOD})
endif()

get_filename_component(tc ${CMAKE_C_COMPILER} DIRECTORY)
get_filename_component(tc ${tc} DIRECTORY)
add_test(NAME ${prefix}Rust.ApiStatic
    COMMAND ${CMAKE_COMMAND} -E env APITEST_OUT=${CMAKE_CURRENT_BINARY_DIR}/static
        ${Python3_EXECUTABLE} ${CMAKE_CURRENT_SOURCE_DIR}/static.py ${tc} ${target})

# The two programs, made from the case list at configure time.
set(gen ${CMAKE_CURRENT_BINARY_DIR}/calls)
file(GLOB cases ${CMAKE_CURRENT_SOURCE_DIR}/cases/*.txt)
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
    ${cases} ${CMAKE_CURRENT_SOURCE_DIR}/gen_calls.py)
list(SORT cases)
execute_process(COMMAND ${Python3_EXECUTABLE} ${CMAKE_CURRENT_SOURCE_DIR}/gen_calls.py
        ${gen} ${cases}
    RESULT_VARIABLE rc)
if(rc)
    message(FATAL_ERROR "gen_calls.py failed")
endif()

# Built with the free Multiverse.h, as macos-sys's glue is.
add_application(ApiCallsC ${gen}/apitest.c)
target_include_directories(ApiCallsC PRIVATE ${tc}/multiversal/CIncludes)
target_compile_options(ApiCallsC PRIVATE -Wno-multichar -Wno-strict-prototypes)

rust_staticlib(apicalls ${gen}/rust)
add_application(ApiCallsRust ${CMAKE_CURRENT_SOURCE_DIR}/main.c)
rust_link(ApiCallsRust apicalls)

add_test(NAME ${prefix}Rust.ApiCalls
    COMMAND ${CMAKE_COMMAND} -DLAUNCH_APPL=${LAUNCH_APPL}
        "-DLAUNCH_FLAGS=${launch_flags}"
        -DC_APP=ApiCallsC.bin -DRUST_APP=ApiCallsRust.bin
        -P ${CMAKE_CURRENT_SOURCE_DIR}/compare.cmake)

# The torture tests on the Mac, against the build host.
rust_staticlib(torture_mac ${CMAKE_CURRENT_SOURCE_DIR}/torture/mac)
add_application(TortureRust torture/mac/main.c torture/mac/torture.r)
rust_link(TortureRust torture_mac)

# RETRO68_TEST_SHUTDOWN=ON: the test programs power the Mac off when
# done, for runs in an emulator that quits on shutdown (Basilisk II).
# Not for Carbon.
if(RETRO68_TEST_SHUTDOWN AND NOT CMAKE_SYSTEM_NAME MATCHES "RetroCarbon")
    target_compile_definitions(ApiCallsC PRIVATE TEST_SHUTDOWN)
    target_compile_definitions(ApiCallsRust PRIVATE TEST_SHUTDOWN)
    target_compile_definitions(TortureRust PRIVATE TEST_SHUTDOWN)
endif()

add_test(NAME ${prefix}Rust.Torture
    COMMAND ${CMAKE_COMMAND} -DLAUNCH_APPL=${LAUNCH_APPL}
        "-DLAUNCH_FLAGS=${launch_flags}" -DAPP=TortureRust.bin
        -DHOST=${CMAKE_CURRENT_SOURCE_DIR}/torture/host
        -DWORK=${CMAKE_CURRENT_BINARY_DIR}/torture-host
        -DRUST_TOOLCHAIN=${RUST_TOOLCHAIN}
        -P ${CMAKE_CURRENT_SOURCE_DIR}/torture.cmake)
