# StonebridgeCraft

**StonebridgeCraft**, açık kaynaklı [PhotoCraft](https://github.com/storytold/photocraft) görüntü işleme çekirdeği üzerine inşa edilmiş; **Rust + Vulkan (`wgpu` 30)** donanım hızlandırmalı ve **%100 cihaz içi (offline) yapay zekâ** destekli profesyonel Android fotoğraf, vektör ve kompozisyon editörüdür.

- **Sürüm:** `v4.0.1` (`arm64-v8a` · Android 10 / API 29+)
- **Araç Ekosistemi:** **155+** profesyonel araç, filtre, stüdyo ve tahribatsız iş akışı
- **Gizlilik:** Sıfır bulut bağımlılığı — tüm görüntü işleme ve AI çıkarımları tamamen cihaz içinde çalışır

## Öne Çıkan Özellikler

### Offline Yapay Zekâ (Cihaz İçi AI)
- **AI Arka Plan Sil & AI Özne Seç:** Apache-2.0 lisanslı gömülü `u2netp.onnx` (`4.57 MB`) modeli ve **ONNX Runtime Android (XNNPACK)** ile internetsiz özne ayrıştırma.
- **Rust Fast Guided Filter:** Düşük çözünürlüklü AI maskesini yüksek çözünürlüklü orijinal katman kenarlarına kilitleyen `O(N)` kenar iyileştirme, maske keskinliği, kenar daraltma/genişletme ve yumuşatma.
- **3 Tahribatsız Çıktı Modu:** Katman Maskesi, Özne Seçimi veya Yeni Katmana Çıkar — tamamı canlı önizlemeli, tek Undo adımlı ve sıfır artıkla iptal edilebilir.

### Katmanlar, Maskeler ve Tahribatsız İş Akışı
- Çok katmanlı yapı, **Katman Maskesi**, **Kırpma Maskesi (Clipping Mask)**, **Vektör Maskesi**, **Akıllı Nesneler (Smart Objects)** ve **Akıllı Filtreler**.
- Katman gruplama, hizalama, dağıtma, otomatik hizalama/harmanlama ve kilitli katman koruması.
- Çok adımlı geçmiş (History) ve her kompleks araç için tek adımlı Geri Al (Undo).

### Vektör, Özel Şekiller ve Tipografi Stüdyosu
- **Vektör & Şekil Stüdyosu:** Canlı WYSIWYG ölçekleme (oran kilidi veya tek-eksen serbest genişletme), Boolean yol işlemleri, eğri bükme, şekilden kılavuz çizgisi, SVG güncelleme/dışa aktarma ve Illustrator yol dışa aktarımı.
- **Metin Stüdyosu:** Doğrudan tuvalden metin katmanı seçimi, canlı Paragraf Kutusu, metin bükme, yol üstü metin, gölge/kontur/degrade/arka plan efektleri, OpenType stilistik setleri, Karakter/Paragraf stilleri ve Bul & Değiştir.

### Fırça, Rötuş, Bükme ve Tuval Deneyimi
- **60 FPS Vulkan Tuval:** İki parmak yakınlaştırma, kaydırma ve tuval döndürme (tüm tutamaçlı araçlarda kesintisiz), S-Pen / kalem basınç ve eğim desteği.
- **Rötuş & Dönüşüm:** ABR fırça desteği, İçeriğe Duyarlı Dolgu ve Taşıma (Content-Aware), Klonlama, Leke Düzeltme, **Sıvılaştırma (Liquify)**, **Kukla Bükme (Puppet Warp)**, **3D Perspektif (Vanishing Point)** ve Perspektif Kırpma.

### Renk, Işık, Filtre Galerisi ve Dosya Formatları
- **Renk & Işık:** Camera RAW tonlama, Eğriler (Curves), Düzeyler (Levels), HSL Mikser, Renk Dengesi, Gölge/Parlak Alan, Renk Eşleştirme ve **LUT** içe aktarma.
- **Filtreler:** Filtre Galerisi, Hareket/Radyal/Akıllı Bulanıklık, Lens Düzeltme, Özel Çekirdek (Custom Kernel), Morfoloji ve Deplasman.
- **Format Desteği:** `PSD` / `PSB`, `PCRAFT`, `RAW`, `TIFF`, `EXR`, `HEIF`, `PNG`, `JPEG`, `WebP`, düzenlenebilir `PDF` ve `SVG`.

## Teknik Mimari

| Katman | Teknoloji | Görev |
| :--- | :--- | :--- |
| **Görüntü & Belge Motoru** | Rust 1.95+ (`photocraft-engine`, `photocraft-doc`, `photocraft-io`, `photocraft-raster`, `photocraft-color`) | Katman, maske, vektör, metin, filtre, renk yönetimi ve çoklu format I/O (masaüstü `ui-egui` bağımlılığı yok). |
| **GPU Kompozitör** | `photocraft-gpu` (`wgpu` 30 · Vulkan + GLES fallback) | Android `SurfaceView` (`ANativeWindow`) üzerine sıfır kopyalı donanım hızlandırmalı çizim. |
| **Offline AI Hattı** | `onnxruntime-android` (XNNPACK) + Rust `engine/ai_pro.rs` | `Dispatchers.Default` üzerinde iptal edilebilir ONNX çıkarımı + Rust `f64` Fast Guided Filter son işleme. |
| **FFI Köprüsü** | UniFFI 0.29 + JNI (`NativeSurfaceBridge`) | Tip güvenli Rust ↔ Kotlin komut köprüsü ve yüksek hızlı yerel yüzey yönetimi. |
| **Android Arayüz** | Kotlin + Jetpack Compose + Material 3 | Modüler stüdyo panelleri, 60 FPS canlı proxy önizleme ve Türkçe arayüz. |

### Mimari Disiplin ve Otomatik Doğrulama
- **Saf DAG Rust Motoru:** `scripts/check_architecture.sh` ile `engine/*.rs` alan modülleri arasında sıfır çapraz bağımlılık ve sıfır panic koruması.
- **Otomatik CI (`Build KastamonuShop APK`):** Her push'ta Architecture Guard, Rust motor testleri, Android NDK r27 `arm64-v8a` derlemesi ve SHA-256 doğrulamalı Release APK üretimi.

## Kurulum ve Yerel Derleme
Gereksinimler: Rust 1.95+ (`aarch64-linux-android`), `cargo-ndk`, Android NDK r27 (`ANDROID_NDK_HOME`), JDK 17.
Komutlar:
- git clone --recurse-submodules https://github.com/OzgurTurkoz/StonebridgeCraft.git
- bash scripts/check_architecture.sh
- cargo test --manifest-path rust/kastamonushop-ffi/Cargo.toml
- bash scripts/build-rust-android.sh
- cd android && ./gradlew :app:assembleRelease

## Lisans ve Atıflar
StonebridgeCraft, **MIT OR Apache-2.0** çift lisansı altındadır (`LICENSE-MIT`, `LICENSE-APACHE`). Üst kaynaklar ve gömülü `u2netp.onnx` (Apache-2.0) atıfları için `NOTICE` dosyasına bakın.
