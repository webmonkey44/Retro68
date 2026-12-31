# RustDialog: Samples/Dialog in Rust. A modal dialog from resources
# (the C sample's dialog.r), a user item drawn by a Rust callback,
# a check box and radio buttons.
cmake_minimum_required(VERSION 3.13)
project(RustDialog C CXX)

include(RustRetro68)

rust_staticlib(rustdialog ${CMAKE_CURRENT_SOURCE_DIR})
add_application(RustDialog main.c ${CMAKE_CURRENT_SOURCE_DIR}/../Dialog/dialog.r)
rust_link(RustDialog rustdialog)
