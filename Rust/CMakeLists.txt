# Rust support (experimental; 68k, PowerPC and Carbon): see README.md.
# Installed next to Retro68's other CMake files, so a project can say
# include(RustRetro68). Nothing here is built unless asked for.

install(FILES cmake/RustRetro68.cmake DESTINATION cmake)
install(DIRECTORY macos-rt macos-sys DESTINATION rust PATTERN target EXCLUDE)
install(PROGRAMS hide-builtins.sh rust-llc.sh DESTINATION rust)
install(FILES rust-toolchain DESTINATION rust)
install(DIRECTORY rt targets DESTINATION rust)
# the free definitions, for gen_apple.py at build time (MIT, see COPYING)
install(DIRECTORY ../multiversal/defs DESTINATION rust/multiversal)
install(FILES ../multiversal/COPYING DESTINATION rust/multiversal)

option(RETRO68_BUILD_RUST_SAMPLES
    "Build Samples/HelloRust and the Rust* samples (needs a nightly Rust with rust-src)" OFF)
if(RETRO68_BUILD_RUST_SAMPLES AND CMAKE_SYSTEM_NAME MATCHES "^Retro68$|^RetroPPC$|^RetroCarbon$")
    list(APPEND CMAKE_MODULE_PATH ${CMAKE_CURRENT_SOURCE_DIR}/cmake)
    add_subdirectory(../Samples/HelloRust ${CMAKE_CURRENT_BINARY_DIR}/HelloRust)
    set(samples RustWindow RustDialog RustLauncher RustRaytracer)
    if(CMAKE_SYSTEM_NAME MATCHES "^RetroCarbon$")
        set(samples RustWindow)     # the ones ported to Carbon so far
    endif()
    # MPW tools, INITs and WDEFs are 68k code even on a PowerPC Mac.
    if(CMAKE_SYSTEM_NAME MATCHES "^Retro68$")
        list(APPEND samples RustMPWTool RustSystemExtension RustWDEF)
    elseif(CMAKE_SYSTEM_NAME MATCHES "^RetroPPC$")
        # CFM fragments: a shared library, a native driver.
        list(APPEND samples RustSharedLibrary RustNDRV)
    endif()
    foreach(s ${samples})
        add_subdirectory(../Samples/${s} ${CMAKE_CURRENT_BINARY_DIR}/${s})
    endforeach()
endif()

option(RETRO68_BUILD_RUST_TESTS
    "Build the Rust tests in AutomatedTests (needs a nightly Rust with rust-src)" OFF)
if(RETRO68_BUILD_RUST_TESTS)
    list(APPEND CMAKE_MODULE_PATH ${CMAKE_CURRENT_SOURCE_DIR}/cmake)
    add_subdirectory(AutomatedTests)
endif()
