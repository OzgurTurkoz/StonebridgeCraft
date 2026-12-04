package com.kastamonushop.app

/**
 * v2.9.39 — UI-only Turkish localization helpers for raw upstream PhotoCraft labels.
 * Never mutates engine command IDs or internal names; strictly presentation-layer mapping.
 */
internal fun localizeEngineLabelTr(raw: String): String {
    val t = raw.trim()
    return when (t) {
        // History states
        "Open" -> "Açılış"
        "New Document" -> "Yeni Belge"
        "Add Layer", "New Layer" -> "Katman Ekle"
        "Align" -> "Hizala"
        "Distribute" -> "Dağıt"
        "Flatten Image" -> "Görüntüyü Düzleştir"
        // Layers
        "Background" -> "Arka Plan"
        // Channels
        "Red" -> "Kırmızı"
        "Green" -> "Yeşil"
        "Blue" -> "Mavi"
        "Cyan" -> "Camgöbeği"
        "Magenta" -> "Macenta"
        "Yellow" -> "Sarı"
        "Black" -> "Siyah"
        // Blend modes
        "Normal" -> "Normal"
        "Multiply" -> "Çarpma"
        "Screen" -> "Ekran"
        "Overlay" -> "Kaplama"
        "Soft Light", "SoftLight" -> "Yumuşak Işık"
        "Hard Light", "HardLight" -> "Sert Işık"
        "Darken" -> "Koyulaştır"
        "Lighten" -> "Aydınlat"
        "Color Dodge", "ColorDodge" -> "Renk Soldurma"
        "Color Burn", "ColorBurn" -> "Renk Yakma"
        "Difference" -> "Fark"
        "Exclusion" -> "Hariç Tutma"
        else -> raw
    }
}

internal fun panelDisplayNameTr(panel: BottomPanel): String = when (panel) {
    BottomPanel.LIQUIFY_EDIT -> "Sıvılaştır"
    BottomPanel.PUPPET_WARP_EDIT -> "Kukla Çarpıtma"
    BottomPanel.CURVES_LIVE -> "Eğriler"
    BottomPanel.LIGHT_LIVE -> "Işık & Kontrast"
    BottomPanel.COLOR_LIVE -> "Renk & Doygunluk"
    BottomPanel.LEVELS_LIVE -> "Seviyeler"
    BottomPanel.COLOR_BAL_LIVE -> "Renk Dengesi"
    BottomPanel.BW_PRO_EDIT -> "Siyah & Beyaz"
    BottomPanel.PHOTO_FILTER_EDIT -> "Fotoğraf Filtresi"
    BottomPanel.SELECTIVE_COLOR_EDIT -> "Seçici Renk"
    BottomPanel.CHANNEL_MIXER_EDIT -> "Kanal Karıştırıcı"
    BottomPanel.GRADIENT_MAP_EDIT -> "Degrade Haritası"
    BottomPanel.BLUR_EDIT -> "Bulanıklaştır"
    BottomPanel.SHARPEN_EDIT -> "Keskinleştir"
    BottomPanel.CROP_RATIO_EDIT, BottomPanel.CROP_MENU -> "Kırpma"
    BottomPanel.PERSPECTIVE_CROP_EDIT -> "Perspektif Kırpma"
    BottomPanel.TEXT_EDIT -> "Metin Stüdyosu"
    BottomPanel.SHAPE_EDIT -> "Vektör Şekil"
    BottomPanel.GRADIENT_EDIT -> "Degrade"
    BottomPanel.LAYER_FX_EDIT -> "Katman Stilleri"
    BottomPanel.BLEND_IF_EDIT -> "Karışım Koşulu"
    BottomPanel.CAMERA_LIGHT_LIVE -> "Kamera Işık (RAW)"
    BottomPanel.LENS_CORRECTION_EDIT -> "Lens Düzeltme"
    BottomPanel.LUT_IMPORT_EDIT -> "3D LUT"
    BottomPanel.CINEMA_LOOK_EDIT -> "Sinematik Stil"
    BottomPanel.HSL_MIXER_LIVE -> "HSL Renk Mikseri"
    BottomPanel.LAYER_TRANSFORM -> "Katman Dönüştür"
    BottomPanel.MESH_WARP_PRO_EDIT -> "Kafes Bükme"
    BottomPanel.WARP_PRO_EDIT -> "Bükme (Warp)"
    BottomPanel.PATTERN_FILL_PRO_EDIT -> "Desen Dolgu"
    else -> "Düzenleme"
}
