package com.kastamonushop.app

import org.json.JSONArray
import org.json.JSONObject
import uniffi.kastamonushop_ffi.GalleryFilterMeta
import java.util.Locale
import kotlin.math.roundToInt

/**
 * Single source of truth for Filter Gallery (47 artistic filters):
 * Turkish category/filter/parameter/choice labels, color swatches,
 * multi-effect stack entry model, and JSONObject-based serialization.
 */
data class FilterGalleryStackEntry(
    val key: String,
    val visible: Boolean = true,
    val params: Map<String, Any> = emptyMap()
)

internal val FILTER_GALLERY_CATEGORIES_TR = listOf(
    "Artistic" to "Sanatsal",
    "Brush Strokes" to "Fırça Darbeleri",
    "Distort" to "Bozulma",
    "Sketch" to "Eskiz",
    "Stylize" to "Stilize",
    "Texture" to "Doku"
)

internal val FILTER_GALLERY_NAMES_TR = mapOf(
    // Artistic (15)
    "coloredPencil" to "Renkli Kalem",
    "cutout" to "Kesit",
    "dryBrush" to "Kuru Fırça",
    "filmGrain" to "Film Greni",
    "fresco" to "Fresk",
    "neonGlow" to "Neon Işıma",
    "paintDaubs" to "Boya Darbesi",
    "paletteKnife" to "Palet Bıçağı",
    "plasticWrap" to "Plastik Kaplama",
    "posterEdges" to "Poster Kenarı",
    "roughPastels" to "Pastel",
    "smudgeStick" to "Leke Çubuğu",
    "sponge" to "Sünger",
    "underpainting" to "Alt Boyama",
    "watercolor" to "Suluboya",
    // Brush Strokes (8)
    "accentedEdges" to "Vurgulu Kenar",
    "angledStrokes" to "Açılı Darbe",
    "crosshatch" to "Çapraz Tarama",
    "darkStrokes" to "Koyu Darbe",
    "inkOutlines" to "Mürekkep Kontur",
    "spatter" to "Sıçrama",
    "sprayedStrokes" to "Sprey Darbesi",
    "sumiE" to "Sumi-e",
    // Distort (3)
    "diffuseGlow" to "Yumuşak Işıma",
    "glass" to "Cam",
    "oceanRipple" to "Okyanus Dalgası",
    // Sketch (14)
    "basRelief" to "Alçak Kabartma",
    "chalkCharcoal" to "Tebeşir & Kömür",
    "charcoal" to "Karakalem",
    "chrome" to "Krom",
    "conteCrayon" to "Konté Pastel",
    "graphicPen" to "Grafik Kalem",
    "halftonePattern" to "Tram Deseni",
    "notePaper" to "Not Kağıdı",
    "photocopy" to "Fotokopi",
    "plaster" to "Alçı",
    "reticulation" to "Ağ Dokusu",
    "stamp" to "Damga",
    "tornEdges" to "Yırtık Kenar",
    "waterPaper" to "Islak Kağıt",
    // Stylize (1)
    "glowingEdges" to "Parlayan Kenar",
    // Texture (6)
    "craquelure" to "Çatlak Boya",
    "grain" to "Doku Greni",
    "mosaicTiles" to "Mozaik Fayans",
    "patchwork" to "Kırkyama",
    "stainedGlass" to "Vitray",
    "texturizer" to "Dokulandırma"
)

internal fun filterGalleryNameTr(key: String, fallback: String = key): String =
    FILTER_GALLERY_NAMES_TR[key] ?: fallback

internal val ART_GALLERY_GLOW_SWATCHES = listOf(
    "#009EFF", "#FF2D95", "#39FF14", "#FFD000", "#A855F7", "#FF5A36", "#FFFFFF"
)

internal val ART_GALLERY_FG_SWATCHES = listOf(
    "#000000", "#2D3142", "#4A2C2A", "#1B365D", "#1E4D2B", "#8B1E3F", "#FFFFFF"
)

internal val ART_GALLERY_BG_SWATCHES = listOf(
    "#FFFFFF", "#F5EFE0", "#E8DCC4", "#D9DEE8", "#222630", "#000000"
)

internal fun artGalleryParamLabelTr(key: String): String = when (key) {
    "backgroundLevel" -> "Arka Plan Seviyesi"
    "balance" -> "Denge"
    "blackIntensity" -> "Siyah Yoğunluğu"
    "borderThickness" -> "Kenarlık Kalınlığı"
    "brightness" -> "Parlaklık"
    "brushDetail" -> "Fırça Detayı"
    "brushSize" -> "Fırça Boyutu"
    "brushType" -> "Fırça Türü"
    "cellSize" -> "Hücre Boyutu"
    "chalkArea" -> "Tebeşir Alanı"
    "charcoalArea" -> "Kömür Alanı"
    "charcoalThickness" -> "Kömür Kalınlığı"
    "clearAmount" -> "Netlik Miktarı"
    "contrast" -> "Kontrast"
    "crackBrightness" -> "Çatlak Parlaklığı"
    "crackDepth" -> "Çatlak Derinliği"
    "crackSpacing" -> "Çatlak Aralığı"
    "darkIntensity" -> "Koyu Yoğunluk"
    "darkness" -> "Koyuluk"
    "definition" -> "Belirginlik"
    "density" -> "Yoğunluk"
    "detail" -> "Detay"
    "directionBalance" -> "Yön Dengesi"
    "distortion" -> "Bozulma"
    "edgeBrightness" -> "Kenar Parlaklığı"
    "edgeFidelity" -> "Kenar Sadakati"
    "edgeIntensity" -> "Kenar Yoğunluğu"
    "edgeSimplicity" -> "Kenar Sadeliği"
    "edgeThickness" -> "Kenar Kalınlığı"
    "edgeWidth" -> "Kenar Genişliği"
    "fiberLength" -> "Lif Uzunluğu"
    "foregroundLevel" -> "Ön Plan Seviyesi"
    "glowAmount" -> "Işıma Miktarı"
    "glowBrightness" -> "Parlama Parlaklığı"
    "glowSize" -> "Parlama Boyutu"
    "grain" -> "Gren"
    "grainType" -> "Gren Türü"
    "graininess" -> "Grenlilik"
    "groutWidth" -> "Derz Genişliği"
    "highlightArea" -> "Parlak Alan"
    "highlightStrength" -> "Parlaklık Gücü"
    "imageBalance" -> "Görüntü Dengesi"
    "intensity" -> "Yoğunluk"
    "invert" -> "Ters Çevir"
    "light" -> "Işık Yönü"
    "lightDarkBalance" -> "Açık/Koyu Dengesi"
    "lightIntensity" -> "Işık Yoğunluğu"
    "lightenGrout" -> "Derz Aydınlatma"
    "numberOfLevels" -> "Seviye Sayısı"
    "paperBrightness" -> "Kağıt Parlaklığı"
    "patternType" -> "Desen Türü"
    "pencilWidth" -> "Kalem Genişliği"
    "posterization" -> "Posterleştirme"
    "relief" -> "Kabartma"
    "rippleMagnitude" -> "Dalga Şiddeti"
    "rippleSize" -> "Dalga Boyutu"
    "scaling" -> "Ölçek (%)"
    "shadowIntensity" -> "Gölge Yoğunluğu"
    "sharpness" -> "Keskinlik"
    "size" -> "Boyut"
    "smoothness" -> "Yumuşaklık"
    "softness" -> "Yumuşatma"
    "sprayRadius" -> "Sprey Yarıçapı"
    "squareSize" -> "Kare Boyutu"
    "strength" -> "Güç"
    "strokeDetail" -> "Darbe Detayı"
    "strokeDirection" -> "Darbe Yönü"
    "strokeLength" -> "Darbe Uzunluğu"
    "strokePressure" -> "Darbe Basıncı"
    "strokeSize" -> "Darbe Boyutu"
    "strokeWidth" -> "Darbe Genişliği"
    "texture" -> "Doku"
    "textureCoverage" -> "Doku Kaplaması"
    "tileSize" -> "Fayans Boyutu"
    "whiteIntensity" -> "Beyaz Yoğunluğu"
    "glowColor" -> "Parlama Rengi"
    "foreground" -> "Ön Plan (Mürekkep)"
    "background" -> "Arka Plan (Kağıt)"
    else -> key
}

internal fun artGalleryChoiceLabelTr(value: String): String = when (value) {
    // brushType
    "simple" -> "Basit"
    "lightRough" -> "Hafif Pürüzlü"
    "darkRough" -> "Koyu Pürüzlü"
    "wideSharp" -> "Geniş Keskin"
    "wideBlurry" -> "Geniş Yumuşak"
    "sparkle" -> "Işıltılı"
    // texture
    "canvas" -> "Tuval"
    "brick" -> "Tuğla"
    "burlap" -> "Çuval Bezi"
    "sandstone" -> "Kumtaşı"
    "frosted" -> "Buzlu Cam"
    "blocks" -> "Bloklar"
    "tinyLens" -> "Mini Mercek"
    // light
    "top" -> "Üst"
    "topRight" -> "Sağ Üst"
    "right" -> "Sağ"
    "bottomRight" -> "Sağ Alt"
    "bottom" -> "Alt"
    "bottomLeft" -> "Sol Alt"
    "left" -> "Sol"
    "topLeft" -> "Sol Üst"
    // strokeDirection
    "rightDiagonal" -> "Sağ Çapraz"
    "horizontal" -> "Yatay"
    "leftDiagonal" -> "Sol Çapraz"
    "vertical" -> "Dikey"
    // patternType
    "dot" -> "Nokta"
    "circle" -> "Daire"
    "line" -> "Çizgi"
    // grainType
    "regular" -> "Normal"
    "soft" -> "Yumuşak"
    "sprinkles" -> "Serpme"
    "clumped" -> "Kümeli"
    "contrasty" -> "Kontrastlı"
    "enlarged" -> "Büyütülmüş"
    "stippled" -> "Noktalı"
    "speckle" -> "Benekli"
    else -> value
}

internal fun defaultFilterGalleryParams(meta: GalleryFilterMeta?): Map<String, Any> {
    if (meta == null) return emptyMap()
    val map = LinkedHashMap<String, Any>()
    for (p in meta.params) {
        when (p.kind) {
            "range" -> map[p.key] = p.defaultVal
            "choice" -> map[p.key] = p.choices.firstOrNull().orEmpty()
            "bool" -> map[p.key] = p.defaultBool
        }
    }
    if (meta.usesForeground) map["foreground"] = "#000000"
    if (meta.usesBackground) map["background"] = "#FFFFFF"
    if (meta.usesGlowColor) map["glowColor"] = "#009EFF"
    return map
}

internal fun serializeFilterGalleryParamsObject(
    meta: GalleryFilterMeta?,
    values: Map<String, Any>
): JSONObject {
    val obj = JSONObject()
    if (meta == null) return obj
    for (p in meta.params) {
        when (p.kind) {
            "range" -> {
                val raw = (values[p.key] as? Number)?.toFloat() ?: p.defaultVal
                val safe = if (raw.isFinite()) raw else p.defaultVal
                obj.put(p.key, safe.coerceIn(p.minVal, p.maxVal).roundToInt())
            }
            "choice" -> {
                val chosen = (values[p.key] as? String)?.takeIf { it in p.choices }
                    ?: p.choices.firstOrNull()
                    ?: continue
                obj.put(p.key, chosen)
            }
            "bool" -> {
                val flag = (values[p.key] as? Boolean) ?: p.defaultBool
                obj.put(p.key, flag)
            }
        }
    }
    if (meta.usesForeground) {
        val hex = (values["foreground"] as? String)?.takeIf { it.startsWith("#") && it.length == 7 } ?: "#000000"
        obj.put("foreground", hex.uppercase(Locale.US))
    }
    if (meta.usesBackground) {
        val hex = (values["background"] as? String)?.takeIf { it.startsWith("#") && it.length == 7 } ?: "#FFFFFF"
        obj.put("background", hex.uppercase(Locale.US))
    }
    if (meta.usesGlowColor) {
        val hex = (values["glowColor"] as? String)?.takeIf { it.startsWith("#") && it.length == 7 } ?: "#009EFF"
        obj.put("glowColor", hex.uppercase(Locale.US))
    }
    return obj
}

internal fun serializeFilterGalleryParamsJson(
    meta: GalleryFilterMeta?,
    values: Map<String, Any>
): String = serializeFilterGalleryParamsObject(meta, values).toString()

internal fun buildFilterGalleryStackJson(
    stack: List<FilterGalleryStackEntry>,
    catalogByKey: Map<String, GalleryFilterMeta>
): String {
    val effects = JSONArray()
    for (entry in stack) {
        val item = JSONObject()
        item.put("filter", entry.key)
        item.put("params", serializeFilterGalleryParamsObject(catalogByKey[entry.key], entry.params))
        item.put("visible", entry.visible)
        effects.put(item)
    }
    return JSONObject().put("effects", effects).toString()
}
