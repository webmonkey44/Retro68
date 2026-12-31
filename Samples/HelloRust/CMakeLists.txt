# HelloRust: a Rust static library linked into a Retro68 application.
# Needs a nightly Rust with rust-src (see Rust/README.md).
cmake_minimum_required(VERSION 3.13)
project(HelloRust C CXX)

include(RustRetro68)

rust_staticlib(hello ${CMAKE_CURRENT_SOURCE_DIR})
add_application(HelloRust shim.c CONSOLE)
rust_link(HelloRust hello)
