# RustRaytracer: Samples/Raytracer (raytracer.c) in Rust. A reflecting
# sphere over a checkerboard, dithered to black and white; shows the
# pixels per second at the end. Click to stop or quit.
cmake_minimum_required(VERSION 3.13)
project(RustRaytracer C CXX)

include(RustRetro68)

rust_staticlib(rustraytracer ${CMAKE_CURRENT_SOURCE_DIR})
add_application(RustRaytracer main.c)
rust_link(RustRaytracer rustraytracer)
