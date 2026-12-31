# RustMPWTool: Samples/MPWTool in Rust. A tool for the MPW Shell that
# writes "Hello, world." and its arguments to MPW's standard output.
# start.c holds the startup (MPW tools get no Retro68 main loop and
# must return to MPW); the tool itself is in src/lib.rs.
cmake_minimum_required(VERSION 3.13)
project(RustMPWTool C CXX)

include(RustRetro68)

rust_staticlib(rustmpwtool ${CMAKE_CURRENT_SOURCE_DIR})
add_application(RustMPWTool TYPE "MPST" CREATOR "MPS " start.c)
rust_link(RustMPWTool rustmpwtool)
