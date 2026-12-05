//! CircleCode Rust Core — WebAssembly, C/C++ FFI, Flutter Dart FFI, Swift, & Android JNI Engine
//! High-performance circular barcode encoder & decoder with subpixel sampling and checksum error recovery.

pub mod core;

#[cfg(target_arch = "wasm32")]
pub mod wasm;

#[cfg(not(target_arch = "wasm32"))]
pub mod ffi;

pub use core::*;

#[cfg(target_arch = "wasm32")]
pub use wasm::*;

#[cfg(not(target_arch = "wasm32"))]
pub use ffi::*;
