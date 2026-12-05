package com.kastamonushop.app

import org.json.JSONObject
import java.util.Locale
import kotlin.math.roundToInt

/**
 * Upstream PhotoCraft Filter Gallery (47 artistic filters) dynamic parameter schema,
 * Turkish localization dictionary, and JSON serializer.
 */
sealed class ArtGalleryParamSpec {
    abstract val key: String
    abstract val labelTr: String

    data class Range(
        override val key: String,
        override val labelTr: String,
        val min: Float,
        val max: Float,
        val default: Float
    ) : ArtGalleryParamSpec()

    data class Choice(
        override val key: String,
        override val labelTr: String,
        val options: List<Pair<String, String>>
    ) : ArtGalleryParamSpec()

    data class Toggle(
        override val key: String,
        override val labelTr: String,
        val default: Boolean = false
    ) : ArtGalleryParamSpec()

    data class ColorParam(
        override val key: String,
        override val labelTr: String,
        val defaultHex: String
    ) : ArtGalleryParamSpec()
}

data class ArtGalleryFilterMeta(
    val key: String,
    val cmdId: String,
    val category: String,
    val params: List<ArtGalleryParamSpec>,
    val usesColours: Boolean
)

data class ArtGalleryStackItem(
    val cmdId: String,
    val visible: Boolean = true,
    val params: Map<String, Any> = emptyMap()
)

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
    "edgeSimplicity" -> "Kenar Sadeligi"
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

/**
 * Parses upstream `params_doc()` notation (e.g. `{"pencilWidth":1..24=4,"texture":"canvas|brick","invert":bool,"glowColor":json}`).
 */
internal fun parseArtGalleryParamsDoc(doc: String): List<ArtGalleryParamSpec> {
    val inner = doc.trim().removePrefix("{").removeSuffix("}").trim()
    if (inner.isEmpty()) return emptyList()
    val out = mutableListOf<ArtGalleryParamSpec>()
    for (part in inner.split(',')) {
        val idx = part.indexOf(':')
        if (idx <= 0) continue
        val key = part.substring(0, idx).trim().trim('"')
        val raw = part.substring(idx + 1).trim()
        when {
            raw.startsWith("\"") && raw.endsWith("\"") -> {
                val opts = raw.trim('"').split('|').filter { it.isNotEmpty() }
                if (opts.isNotEmpty()) {
                    out.add(
                        ArtGalleryParamSpec.Choice(
                            key = key,
                            labelTr = artGalleryParamLabelTr(key),
                            options = opts.map { it to artGalleryChoiceLabelTr(it) }
                        )
                    )
                }
            }
            raw == "bool" -> {
                out.add(
                    ArtGalleryParamSpec.Toggle(
                        key = key,
                        labelTr = artGalleryParamLabelTr(key),
                        default = false
                    )
                )
            }
            raw == "json" -> {
                val defHex = when (key) {
                    "glowColor" -> "#009EFF"
                    "foreground" -> "#000000"
                    "background" -> "#FFFFFF"
                    else -> "#FFFFFF"
                }
                out.add(
                    ArtGalleryParamSpec.ColorParam(
                        key = key,
                        labelTr = artGalleryParamLabelTr(key),
                        defaultHex = defHex
                    )
                )
            }
            raw.contains("..") && raw.contains("=") -> {
                val eqIdx = raw.indexOf('=')
                val rangeStr = raw.substring(0, eqIdx)
                val defStr = raw.substring(eqIdx + 1)
                val dotsIdx = rangeStr.indexOf("..")
                if (dotsIdx > 0) {
                    val lo = rangeStr.substring(0, dotsIdx).trim().toFloatOrNull() ?: 0f
                    val hi = rangeStr.substring(dotsIdx + 2).trim().toFloatOrNull() ?: 100f
                    val def = defStr.trim().toFloatOrNull() ?: lo
                    out.add(
                        ArtGalleryParamSpec.Range(
                            key = key,
                            labelTr = artGalleryParamLabelTr(key),
                            min = lo,
                            max = hi,
                            default = def
                        )
                    )
                }
            }
        }
    }
    return out
}

/**
 * Parses the JSON returned by `engine.getArtFilterGalleryCatalogJson()` into a map keyed by command ID (`filter.gallery.<key>`).
 */
fun parseArtFilterGalleryCatalogJson(catalogJson: String): Map<String, ArtGalleryFilterMeta> {
    if (catalogJson.isBlank()) return emptyMap()
    val root = runCatching { JSONObject(catalogJson) }.getOrNull() ?: return emptyMap()
    val arr = root.optJSONArray("filters") ?: return emptyMap()
    val result = LinkedHashMap<String, ArtGalleryFilterMeta>(arr.length())
    for (i in 0 until arr.length()) {
        val obj = arr.optJSONObject(i) ?: continue
        val key = obj.optString("key", "")
        val cmdId = obj.optString("command", "")
        if (key.isEmpty() || cmdId.isEmpty()) continue
        val category = obj.optString("category", "")
        val paramsDoc = obj.optString("params", "{}")
        val usesColours = obj.optBoolean("usesColours", false)
        val specs = parseArtGalleryParamsDoc(paramsDoc)
        result[cmdId] = ArtGalleryFilterMeta(
            key = key,
            cmdId = cmdId,
            category = category,
            params = specs,
            usesColours = usesColours
        )
    }
    return result
}

fun defaultArtGalleryParamsFor(meta: ArtGalleryFilterMeta?): Map<String, Any> {
    if (meta == null) return emptyMap()
    val map = LinkedHashMap<String, Any>()
    for (p in meta.params) {
        when (p) {
            is ArtGalleryParamSpec.Range -> map[p.key] = p.default
            is ArtGalleryParamSpec.Choice -> map[p.key] = p.options.firstOrNull()?.first ?: ""
            is ArtGalleryParamSpec.Toggle -> map[p.key] = p.default
            is ArtGalleryParamSpec.ColorParam -> map[p.key] = p.defaultHex
        }
    }
    return map
}

fun serializeArtGalleryParamsJson(meta: ArtGalleryFilterMeta?, values: Map<String, Any>): String {
    if (meta == null || meta.params.isEmpty()) return "{}"
    val parts = mutableListOf<String>()
    for (p in meta.params) {
        when (p) {
            is ArtGalleryParamSpec.Range -> {
                val raw = (values[p.key] as? Number)?.toFloat() ?: p.default
                val clamped = raw.coerceIn(p.min, p.max).roundToInt()
                parts.add(""""${p.key}":$clamped""")
            }
            is ArtGalleryParamSpec.Choice -> {
                val chosen = (values[p.key] as? String)?.takeIf { s -> p.options.any { it.first == s } }
                    ?: p.options.firstOrNull()?.first
                    ?: continue
                parts.add(""""${p.key}":"$chosen"""")
            }
            is ArtGalleryParamSpec.Toggle -> {
                val flag = (values[p.key] as? Boolean) ?: p.default
                parts.add(""""${p.key}":$flag""")
            }
            is ArtGalleryParamSpec.ColorParam -> {
                val hex = (values[p.key] as? String)?.takeIf { it.startsWith("#") && it.length == 7 }
                    ?: p.defaultHex
                parts.add(""""${p.key}":"${hex.uppercase(Locale.US)}"""")
            }
        }
    }
    return "{${parts.joinToString(",")}}"
}

fun buildArtGalleryStackJson(
    stack: List<ArtGalleryStackItem>,
    catalog: Map<String, ArtGalleryFilterMeta>
): String {
    val entries = stack.joinToString(",") { item ->
        val key = item.cmdId.removePrefix("filter.gallery.")
        val meta = catalog[item.cmdId]
        val paramsJson = serializeArtGalleryParamsJson(meta, item.params)
        """{"filter":"$key","params":$paramsJson,"visible":${item.visible}}"""
    }
    return """{"effects":[$entries]}"""
}
