# RustWDEF: Samples/WDEF in Rust. A small application with menus and
# desk accessories, and a custom window definition (wdef.rs) used two
# ways: built into the application (reached through the 10-byte stub
# resource 'WDEF' 128) and built as a code resource of its own ('WDEF'
# 129). Uses the C sample's wdefshell.r and wdef.r.
cmake_minimum_required(VERSION 3.13)
project(RustWDEF C CXX)

include(RustRetro68)

set(C_SAMPLE ${CMAKE_CURRENT_SOURCE_DIR}/../WDEF)

# The window definition as a code resource: flat code, the Pascal entry
# in entry.c first.
rust_staticlib(rustwdefres ${CMAKE_CURRENT_SOURCE_DIR}/resource)
add_executable(RustWDEFResource entry.c)
set_target_properties(RustWDEFResource PROPERTIES
    OUTPUT_NAME WDEF        # wdef.r reads the file "WDEF"
    COMPILE_DEFINITIONS COMPILING_AS_CODE_RESOURCE
    LINK_FLAGS "-Wl,--mac-flat -Wl,-eMYWINDOWDEFPROC")
rust_link(RustWDEFResource rustwdefres FLAT)

if(REZ_INCLUDE_PATH)
    set(REZ_INCLUDE_FLAG -I${REZ_INCLUDE_PATH})
endif()
add_custom_command(
    OUTPUT WDEF.rsrc.bin
    COMMAND ${REZ} ${REZ_INCLUDE_FLAG} ${C_SAMPLE}/wdef.r -o WDEF.rsrc.bin
    DEPENDS RustWDEFResource ${C_SAMPLE}/wdef.r)

# The application, with the same window definition built in.
rust_staticlib(rustwdefshell ${CMAKE_CURRENT_SOURCE_DIR}/shell)
add_application(RustWDEF
    main.c
    entry.c
    ${C_SAMPLE}/wdefshell.r
    ${CMAKE_CURRENT_BINARY_DIR}/WDEF.rsrc.bin)
rust_link(RustWDEF rustwdefshell)
