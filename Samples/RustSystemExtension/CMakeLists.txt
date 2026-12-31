# RustSystemExtension: Samples/SystemExtension in Rust. An INIT that
# shows its icon at startup (ShowInitIcon, rewritten in Rust). Put the
# result in the Extensions folder and restart. Uses the C sample's
# SystemExtension.r and Icons.rsrc.bin.
cmake_minimum_required(VERSION 3.13)
project(RustSystemExtension C CXX)

include(RustRetro68)

set(C_SAMPLE ${CMAKE_CURRENT_SOURCE_DIR}/../SystemExtension)

rust_staticlib(rustinit ${CMAKE_CURRENT_SOURCE_DIR})
add_executable(RustSystemExtension start.c)
# A flat piece of code in a data file, named as SystemExtension.r expects.
set_target_properties(RustSystemExtension PROPERTIES
    OUTPUT_NAME SystemExtension.flt
    LINK_FLAGS -Wl,--mac-flat)
rust_link(RustSystemExtension rustinit FLAT)

if(REZ_INCLUDE_PATH)
    set(REZ_INCLUDE_FLAG -I${REZ_INCLUDE_PATH})
endif()
add_custom_command(
    OUTPUT RustSystemExtension.bin RustSystemExtension.dsk
    COMMAND ${REZ} ${REZ_INCLUDE_FLAG}
                    ${C_SAMPLE}/SystemExtension.r
                    --copy ${C_SAMPLE}/Icons.rsrc.bin
                    -o RustSystemExtension.bin
                    --cc RustSystemExtension.dsk
                    -t INIT
    DEPENDS RustSystemExtension ${C_SAMPLE}/SystemExtension.r ${C_SAMPLE}/Icons.rsrc.bin)
add_custom_target(RustSystemExtension_INIT ALL DEPENDS RustSystemExtension.dsk)
