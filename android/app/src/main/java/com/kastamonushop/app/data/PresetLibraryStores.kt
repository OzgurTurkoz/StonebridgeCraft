package com.kastamonushop.app.data

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

data class CustomBrushPreset(
    val id: String,
    val name: String,
    val size: Float,
    val hardness: Float,
    val opacity: Float,
    val flow: Float,
    val spacing: Float,
    val scatter: Float,
    val sizeJitter: Float,
    val angleJitter: Float,
    val opacityJitter: Float
)

data class SavedColorPalette(
    val id: String,
    val name: String,
    val colors: List<String>
)

data class MacroStep(
    val cmdId: String,
    val paramsJson: String,
    val labelTr: String
)

data class MacroRecipe(
    val id: String,
    val name: String,
    val isBuiltIn: Boolean,
    val steps: List<MacroStep>
)

object PresetLibraryStores {
    private const val PREFS = "stonebridge_parca8_stores"
    private const val KEY_BRUSHES = "custom_brushes_json"
    private const val KEY_PALETTES = "saved_palettes_json"
    private const val KEY_MACROS = "saved_macros_json"

    val builtInMacros: List<MacroRecipe> = listOf(
        MacroRecipe(
            id = "builtin_portrait_pop",
            name = "Portre Canlandır",
            isBuiltIn = true,
            steps = listOf(
                MacroStep("adjust.vibrance", """{"vibrance":22,"saturation":6}""", "Canlılık"),
                MacroStep("filter.sharpen.unsharpMask", """{"amount":55,"radius":1.4,"threshold":2}""", "Keskinleştir")
            )
        ),
        MacroRecipe(
            id = "builtin_cinema_contrast",
            name = "Sinematik Kontrast",
            isBuiltIn = true,
            steps = listOf(
                MacroStep("adjust.brightnessContrast", """{"brightness":4,"contrast":22}""", "Kontrast"),
                MacroStep("adjust.colorBalance", """{"shadows":[-6,0,10],"midtones":[4,0,-4],"highlights":[8,4,-6]}""", "Renk Dengesi")
            )
        ),
        MacroRecipe(
            id = "builtin_product_crisp",
            name = "Ürün Keskinleştir",
            isBuiltIn = true,
            steps = listOf(
                MacroStep("adjust.brightnessContrast", """{"brightness":8,"contrast":14}""", "Parlaklık"),
                MacroStep("filter.sharpen.unsharpMask", """{"amount":85,"radius":1.2,"threshold":1}""", "Keskinleştir")
            )
        ),
        MacroRecipe(
            id = "builtin_warm_film",
            name = "Sıcak Film",
            isBuiltIn = true,
            steps = listOf(
                MacroStep("adjust.photoFilter", """{"color":"#EC8A00","density":22,"preserveLuminosity":true}""", "Sıcak Filtre"),
                MacroStep("filter.noise.addNoise", """{"amount":5,"distribution":"gaussian","monochromatic":true}""", "Film Greni")
            )
        )
    )

    // --- Custom Brushes ---
    fun loadBrushes(context: Context): List<CustomBrushPreset> {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY_BRUSHES, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                CustomBrushPreset(
                    id = o.optString("id", "b_$i"),
                    name = o.optString("name", "Fırçam"),
                    size = o.optDouble("size", 28.0).toFloat(),
                    hardness = o.optDouble("hardness", 0.8).toFloat(),
                    opacity = o.optDouble("opacity", 1.0).toFloat(),
                    flow = o.optDouble("flow", 1.0).toFloat(),
                    spacing = o.optDouble("spacing", 0.15).toFloat(),
                    scatter = o.optDouble("scatter", 0.0).toFloat(),
                    sizeJitter = o.optDouble("sizeJitter", 0.0).toFloat(),
                    angleJitter = o.optDouble("angleJitter", 0.0).toFloat(),
                    opacityJitter = o.optDouble("opacityJitter", 0.0).toFloat()
                )
            }
        }.getOrDefault(emptyList())
    }

    fun saveBrushes(context: Context, list: List<CustomBrushPreset>) {
        val arr = JSONArray()
        list.forEach { b ->
            arr.put(JSONObject().apply {
                put("id", b.id)
                put("name", b.name)
                put("size", b.size.toDouble())
                put("hardness", b.hardness.toDouble())
                put("opacity", b.opacity.toDouble())
                put("flow", b.flow.toDouble())
                put("spacing", b.spacing.toDouble())
                put("scatter", b.scatter.toDouble())
                put("sizeJitter", b.sizeJitter.toDouble())
                put("angleJitter", b.angleJitter.toDouble())
                put("opacityJitter", b.opacityJitter.toDouble())
            })
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putString(KEY_BRUSHES, arr.toString()).apply()
    }

    // --- Saved Palettes ---
    fun loadPalettes(context: Context): List<SavedColorPalette> {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY_PALETTES, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                val cols = o.optJSONArray("colors") ?: JSONArray()
                SavedColorPalette(
                    id = o.optString("id", "p_$i"),
                    name = o.optString("name", "Palet"),
                    colors = (0 until cols.length()).map { j -> cols.optString(j, "#FFFFFF") }
                )
            }
        }.getOrDefault(emptyList())
    }

    fun savePalettes(context: Context, list: List<SavedColorPalette>) {
        val arr = JSONArray()
        list.forEach { p ->
            arr.put(JSONObject().apply {
                put("id", p.id)
                put("name", p.name)
                put("colors", JSONArray(p.colors))
            })
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putString(KEY_PALETTES, arr.toString()).apply()
    }

    // --- User Macros ---
    fun loadUserMacros(context: Context): List<MacroRecipe> {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY_MACROS, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                val stArr = o.optJSONArray("steps") ?: JSONArray()
                val steps = (0 until stArr.length()).map { j ->
                    val so = stArr.getJSONObject(j)
                    MacroStep(
                        cmdId = so.optString("cmdId"),
                        paramsJson = so.optString("paramsJson", "{}"),
                        labelTr = so.optString("labelTr", "Adım")
                    )
                }
                MacroRecipe(
                    id = o.optString("id", "m_$i"),
                    name = o.optString("name", "Tarifim"),
                    isBuiltIn = false,
                    steps = steps
                )
            }
        }.getOrDefault(emptyList())
    }

    fun saveUserMacros(context: Context, list: List<MacroRecipe>) {
        val arr = JSONArray()
        list.filter { !it.isBuiltIn }.forEach { m ->
            val stArr = JSONArray()
            m.steps.forEach { st ->
                stArr.put(JSONObject().apply {
                    put("cmdId", st.cmdId)
                    put("paramsJson", st.paramsJson)
                    put("labelTr", st.labelTr)
                })
            }
            arr.put(JSONObject().apply {
                put("id", m.id)
                put("name", m.name)
                put("steps", stArr)
            })
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putString(KEY_MACROS, arr.toString()).apply()
    }
}
