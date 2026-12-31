# RustLauncher: Samples/Launcher in Rust. A console program that
# launches the single application on a newly inserted disk (handy with
# Mini vMac: drag a Retro68 disk image onto the window).
cmake_minimum_required(VERSION 3.13)
project(RustLauncher C CXX)

include(RustRetro68)

rust_staticlib(rustlauncher ${CMAKE_CURRENT_SOURCE_DIR})
add_application(RustLauncher CONSOLE main.c)
rust_link(RustLauncher rustlauncher)
