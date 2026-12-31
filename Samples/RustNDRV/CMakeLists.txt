# RustNDRV: the NDRV sample in Rust (PowerPC only). Makes
# RustSampleDriver.bin: copy it into the Extensions folder.
cmake_minimum_required(VERSION 3.13)
project(RustNDRV C CXX)

include(RustRetro68)

rust_staticlib(rustndrv ${CMAKE_CURRENT_SOURCE_DIR})
add_ndrv(RustSampleDriver KIND GENERIC stub.c)
# NO_GLUE: a driver may import only the driver libraries.
rust_link(RustSampleDriver rustndrv NO_GLUE)
target_link_libraries(RustSampleDriver DriverServicesLib)
