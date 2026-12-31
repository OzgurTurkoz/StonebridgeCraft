# StonebridgeCraft

**StonebridgeCraft** is a professional Android photo, vector, and compositing editor built on the open-source [PhotoCraft](https://github.com/storytold/photocraft) image processing core, featuring **Rust + Vulkan (`wgpu` 30)** hardware acceleration and **100% on-device (offline) AI**.

- **Version:** `v4.6.3` (`arm64-v8a` · Android 10 / API 29+) — Faz 4: Visual 36+ Brush Library (real-engine S-curve PNG previews), 4 new drawing tools (Shapes, Catmull-Rom Spline, Gradient, Lasso Fill), Reference/Gap-Closing/Anti-Gap Bucket Fill, QuickShape (350ms hold), Stroke Taper, Velocity/Tilt Dynamics, %0-%100 Stabilizer & Pull-String
- **v4.6.3 (Faz 4 — Görsel 36 Fırça Kütüphanesi & 4 Somut Çizim Aracı):** Gerçek `photocraft-paint` S-eğrisi PNG önizlemeli 5 kategorili `PaintBrushLibrarySheet`, Şekiller (7 tip + aktif fırça konturu), Eğri/Spline (merkezcil Catmull-Rom), Gradyan (4 stil), Kement Dolgu, Referans/Boşluk Kapatmalı/Anti-Gap (+1..4px) ve Desenli Boya Kovası, 350ms tutma ile `QuickShape` kilitleme, `Stroke Taper` + Hız/Eğim Dinamiği + %0-%100 Stabilizer + İpli Çekme (`Pull-String`) ve `PaintMotionTokens` dokunsal his.
- **Previous:** `v4.6.2` (`arm64-v8a` · Android 10 / API 29+) — Live brush mathematical stabilization, 1 px Nyquist floor protection, finger vs. stylus pressure separation, and single-owner `doc_texture`
- **v4.6.2 (Canlı Fırça Matematiksel Stabilizasyon & Tek-Sahipli `doc_texture`):** `doc_texture` üstüne yıkıcı GPU çift çiziminin kaldırılması, parmak/kalem basınç ayrımı (`effectivePressure`), tek katmanlı `0.15 * size` (`0.25..4.0 px`) ham koordinat adım eşiği, 30°–75° smoothstep köşe harmanlı `OnlineInkSmoother`, 48-nokta normalize GPU LUT + IEC 61966-2-1 sRGB-to-Linear + `0.65 px` Nyquist koruması ve `Max` alfa harmanlı uç damgası.
- **Previous:** `v4.6.1` (`arm64-v8a` · Android 10 / API 29+) — Hotfix: 100% `LiveCommit` stroke cache parity (`rotation`/`time` JSON sync), stroke-relative monotonic `timeMs`, 3x thinning cleanup, live `OnlineInkSmoother` wiring, safe-inset `FloatingLoupeOverlay` (`<= 12px` brush threshold), unified obsidian/silver-grey `LeftBrushSidebar`, and dark-theme `SystemBarStyle` status bar
- **v4.6.1 (Pro Paint Stüdyo Düzeltme & Parite):** Taşmasız 8 çekirdekli `PaintTopBar` + sağ üst `PaintQuickAssistsBar`, sabit sıralı renk paleti + spektrum Renk Çarkı butonu, açılır-kapanır ince `PaintContextPill`, silinen 3 araç alt ayarının (Ayar Fırçası 5 tür, Renk Değiştirme 4 mod, Kırmızı Göz Karartma) geri yüklenmesi ve Graphite `wgpu` 30 analitik GPU fırça overlay hattının `brush_paint.rs` + `VulkanRenderer` bağlantısı.
- **v4.6.0 (Hibrit Faz 3):** Tam ekran %92+ açık tuval Pro Paint Stüdyosu (`paintstudio/`), Fine-Scrub dikey boyut/opaklık rayı, tek tık Alfa Kilidi, 320ms Hızlı Damlalık ve Graphite `wgpu` 30 analitik süper-Gaussian GPU fırça motoru (`paint_pro/gpu_kernel.rs`, `gpu_brush.rs`).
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
