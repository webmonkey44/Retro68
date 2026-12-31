# RustWindow: a Mac application written in Rust with the macos-sys
# Toolbox bindings: a window, QuickDraw drawing and an event loop.
cmake_minimum_required(VERSION 3.13)
project(RustWindow C CXX)

include(RustRetro68)

rust_staticlib(rustwindow ${CMAKE_CURRENT_SOURCE_DIR})
add_application(RustWindow main.c)
rust_link(RustWindow rustwindow)
