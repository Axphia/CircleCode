# CircleCode Sample Applications (`v1.1.8`)

This folder contains sample applications demonstrating how to generate (**Circle** & **LonCle** modes) and scan **CircleCode** barcodes across platforms:

| Folder | Platform / Language | Description |
| :--- | :--- | :--- |
| **[`nodejs/`](nodejs/)** | **Node.js (ESM & CommonJS)** | Generates SVG barcodes and decodes RGBA image buffers using `@axphia/circlecode`. |
| **[`flutter/`](flutter/)** | **Flutter (`dart:ffi`)** | Flutter sample (`lib/main.dart`) with SVG barcode generator and camera stream scanner. |
| **[`swift-ios/`](swift-ios/)** | **SwiftUI (iOS / macOS)** | SwiftUI sample (`CircleCodeDemoApp.swift`) for generating and scanning CircleCodes natively. |
| **[`android-java/`](android-java/)** | **Android (Java / JNI)** | Android `MainActivity.java` integrating CameraX `ImageAnalysis` and SVG WebView rendering. |
| **[`cpp/`](cpp/)** | **C++17 & CMake** | Standalone C++17 CLI (`main.cpp` + `CMakeLists.txt`) using `native/include/circlecode.h`. |

---

## Prerequisites for Native Samples

The **Flutter**, **Swift/iOS**, **Android/Java**, and **C++** samples link against the native Rust FFI library (`circlecode_core`) in `native/rust/`. Build it first:

```bash
npm run build:native
# or:
cd native/rust && cargo build --release
```

---

## 1. Node.js (ESM & CommonJS)

Run directly from the repository root (no native build required):

```bash
node Samples/nodejs/encode-and-scan.mjs
node Samples/nodejs/cjs-example.cjs
```

- `encode-and-scan.mjs` generates `Samples/nodejs/sample-loncle.svg` and verifies a synthetic RGBA roundtrip scan.
- `cjs-example.cjs` demonstrates CommonJS `require('../../index.cjs')` usage.

---

## 2. Flutter (`dart:ffi`)

`Samples/flutter/lib/main.dart` is a reference Flutter app integrating `native/bindings/flutter/circlecode_ffi.dart`.

1. Create or open a Flutter project (`flutter create circlecode_demo`) and add `camera`, `ffi`, and `flutter_svg` to `pubspec.yaml`.
2. Copy `Samples/flutter/lib/main.dart` and `native/bindings/flutter/circlecode_ffi.dart` into your project's `lib/` directory.
3. Build `circlecode_core` for your target platform:
   - **Android**: `cargo ndk -t arm64-v8a -t armeabi-v7a -o android/app/src/main/jniLibs build --release` (from `native/rust`).
   - **iOS / macOS**: `cargo build --release --target aarch64-apple-ios` (or `aarch64-apple-darwin`) and link `libcirclecode_core.a` / `libcirclecode_core.dylib` in Xcode.
   - **Linux / Windows**: place `libcirclecode_core.so` / `circlecode_core.dll` on the library search path.
4. Run `flutter run`.

---

## 3. SwiftUI (iOS / macOS)

`Samples/swift-ios/CircleCodeDemoApp.swift` demonstrates SwiftUI barcode generation and AVFoundation scanning via `native/bindings/swift/CircleCode.swift`.

1. Create an iOS or macOS App target in Xcode.
2. Add `Samples/swift-ios/CircleCodeDemoApp.swift` and `native/bindings/swift/CircleCode.swift` to the target.
3. Add `native/include/circlecode.h` as the Objective-C bridging header (or modulemap) in **Build Settings → Swift Compiler - General**.
4. Build `native/rust` for Apple targets (e.g. `cargo build --release --target aarch64-apple-ios` or `cargo build --release` for macOS) and link `libcirclecode_core.a` in **Build Phases → Link Binary With Libraries**.
5. For iOS camera scanning, add `NSCameraUsageDescription` to `Info.plist`.
6. Build and run from Xcode.

---

## 4. Android (Java / JNI)

`Samples/android-java/MainActivity.java` demonstrates CameraX `ImageAnalysis` scanning via the JNI bindings in `native/bindings/java/` and `native/CMakeLists.txt`.

1. Create or open an Android Studio project (minSdk 24+) with CameraX dependencies in `app/build.gradle`.
2. Copy `Samples/android-java/MainActivity.java` and `native/bindings/java/CircleCode.java` into your app's Java source tree.
3. Build `libcirclecode_core.so` for Android ABIs from `native/rust` (e.g. using `cargo-ndk`):
   ```bash
   cargo ndk -t arm64-v8a -t armeabi-v7a -o <android-project>/app/src/main/jniLibs build --release
   ```
4. Point `externalNativeBuild.cmake.path` in `app/build.gradle` to `native/CMakeLists.txt` (passing `CIRCLECODE_CORE_LIB` or placing `libcirclecode_core.so` in `native/rust/target/release`) so `circlecode_jni` compiles and links against `circlecode_core`.
5. Ensure `CAMERA` permission is declared in `AndroidManifest.xml`, then build and run on a device or emulator.

---

## 5. C++17 & CMake

`Samples/cpp/` contains a standalone C++17 CLI (`main.cpp` + `CMakeLists.txt`) that links against `native/rust/target/release/libcirclecode_core`.

1. Build the native Rust library first:
   ```bash
   npm run build:native
   ```
2. Configure and build the C++ sample from the repository root:
   ```bash
   cmake -S Samples/cpp -B Samples/cpp/build
   cmake --build Samples/cpp/build --config Release
   ```
3. Run the compiled binary (ensure `native/rust/target/release` is on `LD_LIBRARY_PATH` / `DYLD_LIBRARY_PATH` / `PATH` if linking dynamically):
   ```bash
   LD_LIBRARY_PATH=native/rust/target/release ./Samples/cpp/build/circlecode_sample
   ```
