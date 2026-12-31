# RustSharedLibrary: the SharedLibrary sample in Rust, PowerPC only.
# RustLibrary is a CFM import library (lib/), RustLibApp an
# application that imports from it (app/). Copy both to the Mac, into
# one folder.
cmake_minimum_required(VERSION 3.13)
project(RustSharedLibrary C CXX)

include(RustRetro68)

# The library: a shared library target, then MakePEF and Rez, as in
# ../SharedLibrary. library.exp lists the exports.
rust_staticlib(rustlibrary ${CMAKE_CURRENT_SOURCE_DIR}/lib)
add_library(RustLibrary SHARED lib/stub.c)
rust_link(RustLibrary rustlibrary)
if(TARGET retrocrt)
    add_dependencies(RustLibrary retrocrt)    # in the Retro68 tree
endif()
set_target_properties(RustLibrary PROPERTIES LINK_FLAGS
    -Wl,-bE:${CMAKE_CURRENT_SOURCE_DIR}/../SharedLibrary/library.exp)

add_custom_command(
    OUTPUT RustLibrary.pef
    COMMAND ${MAKE_PEF} "libRustLibrary.so" -o "RustLibrary.pef"
    DEPENDS RustLibrary)
if(REZ_INCLUDE_PATH)
    set(REZ_INCLUDE_FLAG -I${REZ_INCLUDE_PATH})
endif()
add_custom_command(
    OUTPUT RustLibrary.bin RustLibrary.dsk
    COMMAND ${REZ} ${REZ_FLAGS}
            ${CMAKE_CURRENT_SOURCE_DIR}/rustlibrary.r ${REZ_INCLUDE_FLAG}
            -o "RustLibrary.bin" --cc "RustLibrary.dsk"
            -t "shlb" -c "????"
            --data RustLibrary.pef
    DEPENDS RustLibrary.pef rustlibrary.r)
add_custom_target(RustLibrary_SHLB ALL DEPENDS RustLibrary.bin)

# The application.
rust_staticlib(rustlibapp ${CMAKE_CURRENT_SOURCE_DIR}/app)
add_application(RustLibApp app/main.c CONSOLE)
rust_link(RustLibApp rustlibapp)
target_link_libraries(RustLibApp RustLibrary)
