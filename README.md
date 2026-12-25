# StonebridgeCraft

**StonebridgeCraft** is a professional Android photo, vector, and compositing editor built on the open-source [PhotoCraft](https://github.com/storytold/photocraft) image processing core, featuring **Rust + Vulkan (`wgpu` 30)** hardware acceleration and **100% on-device (offline) AI**.

- **Version:** `v4.3.16` (`arm64-v8a` · Android 10 / API 29+) — High/Ultra 8192px image open ceiling, PointerId-anchored multi-touch & 2-finger selection guard, custom saved Text Studio color palettes, and full Text Re-Edit state preservation (`char_runs`, `arcLower`/`arcUpper`/`fisheye` warp, background-shape resolution & bold/italic sync); builds on `v4.3.15` Smart Erase cumulative cost & Quick Selection 1:1 fine-brush tuning
- **Tool Ecosystem:** **155+** professional tools, filters, studios, and non-destructive workflows
- **Privacy:** Zero cloud dependency — all image processing and AI inference run entirely on-device

## Key Features

### Offline AI (On-Device AI)
- **AI Remove Background & AI Select Subject:** Fully offline subject segmentation powered by the embedded Apache-2.0 licensed `u2netp.onnx` (`4.57 MB`) model and **ONNX Runtime Android (XNNPACK)**.
- **Rust Fast Guided Filter:** `O(N)` edge refinement that locks low-resolution AI masks onto high-resolution original layer edges, with mask contrast, edge shrink/expand, and feather controls.
- **3 Non-Destructive Output Modes:** Layer Mask, Subject Selection, or Extract to New Layer — all with live preview, single-step Undo, and zero-artifact cancellation.

### Layers, Masks, and Non-Destructive Workflow
- Multi-layer architecture with **Layer Masks**, **Clipping Masks**, **Vector Masks**, **Smart Objects**, and **Smart Filters**.
- Layer grouping, alignment, distribution, auto-align/auto-blend, and locked-layer protection.
- Multi-step History and single-step Undo for every complex tool.

### Vector, Custom Shapes, and Typography Studio
- **Vector & Shape Studio:** Live WYSIWYG scaling (aspect-ratio lock or single-axis free resize), Boolean path operations, curve bending, shape-to-guide conversion, SVG update/export, and Illustrator path export.
- **Text Studio:** Direct tap-to-select text layers on canvas, live Paragraph Box, text warp, text on path, shadow/stroke/gradient/background effects, OpenType stylistic sets, Character/Paragraph styles, and Find & Replace.

### Brushes, Retouching, Warping, and Canvas Experience
- **60 FPS Vulkan Canvas:** Two-finger pinch zoom, pan, and canvas rotation (seamless across all handle-based tools), plus S-Pen / stylus pressure and tilt support.
- **Retouch & Transform:** ABR brush support, Content-Aware Fill and Move, Clone Stamp, Spot Healing, **Liquify**, **Puppet Warp**, **3D Perspective (Vanishing Point)**, and Perspective Crop.

### Color, Light, Filter Gallery, and File Formats
- **Color & Light:** Camera RAW toning, Curves, Levels, HSL Mixer, Color Balance, Shadows/Highlights, Match Color, and **LUT** import.
- **Filters:** Filter Gallery, Motion/Radial/Smart Blur, Lens Correction, Custom Kernel, Morphology, and Displace.
- **Format Support:** `PSD` / `PSB`, `PCRAFT`, `RAW`, `TIFF`, `EXR`, `HEIF`, `PNG`, `JPEG`, `WebP`, editable `PDF`, and `SVG`.

## Technical Architecture

| Layer | Technology | Role |
| :--- | :--- | :--- |
| **Image & Document Engine** | Rust 1.95+ (`photocraft-engine`, `photocraft-doc`, `photocraft-io`, `photocraft-raster`, `photocraft-color`) | Layers, masks, vectors, text, filters, color management, and multi-format I/O (no desktop `ui-egui` dependency). |
| **GPU Compositor** | `photocraft-gpu` (`wgpu` 30 · Vulkan + GLES fallback) | Zero-copy hardware-accelerated rendering onto Android `SurfaceView` (`ANativeWindow`). |
| **Offline AI Pipeline** | `onnxruntime-android` (XNNPACK) + Rust `engine/ai_pro.rs` | Cancellable ONNX inference on `Dispatchers.Default` + Rust `f64` Fast Guided Filter post-processing. |
| **FFI Bridge** | UniFFI 0.29 + JNI (`NativeSurfaceBridge`) | Type-safe Rust ↔ Kotlin command bridge and high-speed native surface management. |
| **Android UI** | Kotlin + Jetpack Compose + Material 3 | Modular studio panels, 60 FPS live proxy previews, and localized studio interface. |

### Architectural Discipline and Automated Verification
- **Pure DAG Rust Engine:** `scripts/check_architecture.sh` enforces zero cross-domain imports across `engine/*.rs` modules and zero panic safety checks.
- **Automated CI (`Build KastamonuShop APK`):** Every push runs Architecture Guard, Rust engine tests, Android NDK r27 `arm64-v8a` builds, and SHA-256 verified Release APK packaging.

## Setup and Local Build
Requirements: Rust 1.95+ (`aarch64-linux-android`), `cargo-ndk`, Android NDK r27 (`ANDROID_NDK_HOME`), JDK 17.
Commands:
- `git clone --recurse-submodules https://github.com/OzgurTurkoz/StonebridgeCraft.git`
- `bash scripts/check_architecture.sh`
- `cargo test --manifest-path rust/kastamonushop-ffi/Cargo.toml`
- `bash scripts/build-rust-android.sh`
- `cd android && ./gradlew :app:assembleRelease`

## License and Attributions
StonebridgeCraft is dual-licensed under **MIT OR Apache-2.0** (`LICENSE-MIT`, `LICENSE-APACHE`). See `NOTICE` for upstream projects and embedded `u2netp.onnx` (Apache-2.0) attributions.
