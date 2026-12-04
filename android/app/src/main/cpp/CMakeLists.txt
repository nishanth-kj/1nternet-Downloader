cmake_minimum_required(VERSION 3.22.1)

project("ride")

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# libcurl comes from vcpkg's Android community triplet (see app/build.gradle, which
# chainloads the NDK toolchain through vcpkg's so this find_package resolves).
find_package(CURL REQUIRED)

add_library(
        ride
        SHARED
        native-lib.cpp)

find_library(
        log-lib
        log)

target_link_libraries(
        ride
        CURL::libcurl
        ${log-lib})

# Single translation unit; keep Release compact without changing the public ABI.
target_compile_options(ride PRIVATE
        $<$<CONFIG:Release>:-O2 -fvisibility=hidden>)
