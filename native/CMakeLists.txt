cmake_minimum_required(VERSION 3.14)
project(circlecode_native LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Header-only interface for C / C++ consumers linking against prebuilt libcirclecode_core
add_library(circlecode_headers INTERFACE)
target_include_directories(circlecode_headers INTERFACE "${CMAKE_CURRENT_SOURCE_DIR}/include")

# Prebuilt Rust core shared library target
set(CIRCLECODE_CORE_LIB "" CACHE FILEPATH "Path to prebuilt libcirclecode_core shared library")
if(NOT CIRCLECODE_CORE_LIB)
    if(ANDROID AND DEFINED ANDROID_ABI AND EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/jniLibs/${ANDROID_ABI}/libcirclecode_core.so")
        set(CIRCLECODE_CORE_LIB "${CMAKE_CURRENT_SOURCE_DIR}/jniLibs/${ANDROID_ABI}/libcirclecode_core.so")
    elseif(EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/rust/target/release/libcirclecode_core.so")
        set(CIRCLECODE_CORE_LIB "${CMAKE_CURRENT_SOURCE_DIR}/rust/target/release/libcirclecode_core.so")
    endif()
endif()

add_library(circlecode_core SHARED IMPORTED)
if(CIRCLECODE_CORE_LIB)
    set_target_properties(circlecode_core PROPERTIES
        IMPORTED_LOCATION "${CIRCLECODE_CORE_LIB}"
        INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}/include"
    )
endif()

# Optional Android JNI bridge shared library target
if(ANDROID)
    add_library(circlecode_jni SHARED
        "${CMAKE_CURRENT_SOURCE_DIR}/bindings/java/circlecode_jni.c"
    )
    target_include_directories(circlecode_jni PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/include")
    target_link_libraries(circlecode_jni PRIVATE circlecode_core)
endif()

