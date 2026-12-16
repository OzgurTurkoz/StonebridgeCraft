package com.kastamonushop.app

import android.graphics.Color as AndroidColor
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt

internal class MultiFxSlot(
    val kind: String,
    val label: String,
    initialEnabled: Boolean = false,
    initialColor: String = "#8A2BE2",
    initialColor2: String = "#000000",
    initialSize: Float = 18f,
    initialOpacity: Float = 90f,
    initialDistance: Float = 10f,
    initialAngle: Float = 90f,
    initialPosition: String = "outside",
    initialBlend: String = "Normal",
    initialDepth: Float = 120f
) {
    var enabled by mutableStateOf(initialEnabled)
    var colorHex by mutableStateOf(initialColor)
    var color2Hex by mutableStateOf(initialColor2)
    var size by mutableFloatStateOf(initialSize)
    var opacity by mutableFloatStateOf(initialOpacity)
    var distance by mutableFloatStateOf(initialDistance)
    var angle by mutableFloatStateOf(initialAngle)
    var position by mutableStateOf(initialPosition)
    var blend by mutableStateOf(initialBlend)
    var depth by mutableFloatStateOf(initialDepth)
    var contourName by mutableStateOf("Linear")
}

internal fun createDefaultMultiFxSlots(): List<MultiFxSlot> = listOf(
    MultiFxSlot("stroke", "Kontur", initialEnabled = true, initialColor = "#8A2BE2", initialSize = 18f, initialOpacity = 100f, initialPosition = "outside", initialBlend = "Normal"),
    MultiFxSlot("outerGlow", "Dış Işıma", initialColor = "#A855F7", initialSize = 26f, initialOpacity = 85f, initialBlend = "Screen"),
    MultiFxSlot("gradientOverlay", "Degrade", initialColor = "#FF2A5F", initialColor2 = "#7B2CFF", initialOpacity = 100f, initialAngle = 90f, initialBlend = "Normal"),
    MultiFxSlot("dropShadow", "Alt Gölge", initialColor = "#000000", initialSize = 20f, initialDistance = 12f, initialOpacity = 80f, initialAngle = 120f, initialBlend = "Multiply"),
    MultiFxSlot("innerShadow", "İç Gölge", initialColor = "#000000", initialSize = 16f, initialDistance = 8f, initialOpacity = 75f, initialAngle = 120f, initialBlend = "Multiply"),
    MultiFxSlot("innerGlow", "İç Işıma", initialColor = "#FFFFFF", initialSize = 18f, initialOpacity = 75f, initialBlend = "Screen"),
    MultiFxSlot("colorOverlay", "Renk", initialColor = "#4F9CFF", initialOpacity = 85f, initialBlend = "Normal"),
    MultiFxSlot("bevelEmboss", "Kabartma", initialColor = "#FFFFFF", initialColor2 = "#000000", initialSize = 10f, initialDepth = 150f, initialOpacity = 80f, initialAngle = 120f),
    MultiFxSlot("satin", "Saten", initialColor = "#1E1B4B", initialSize = 24f, initialDistance = 14f, initialOpacity = 55f, initialAngle = 45f, initialBlend = "Multiply"),
    MultiFxSlot("patternOverlay", "Desen", initialSize = 100f, initialOpacity = 70f, initialAngle = 0f, initialBlend = "Normal")
)

internal fun buildMultiFxStackJson(slots: List<MultiFxSlot>): String {
    val arr = JSONArray()
    for (fx in slots) {
        if (!fx.enabled) continue
        val p = JSONObject()
        when (fx.kind) {
            "stroke" -> {
                p.put("color", fx.colorHex)
                p.put("size", fx.size.toDouble())
                p.put("opacity", fx.opacity.toDouble())
                p.put("position", fx.position)
                p.put("blend", fx.blend)
            }
            "outerGlow" -> {
                p.put("color", fx.colorHex)
                p.put("size", fx.size.toDouble())
                p.put("opacity", fx.opacity.toDouble())
                p.put("blend", fx.blend)
            }
            "innerGlow" -> {
                p.put("color", fx.colorHex)
                p.put("size", fx.size.toDouble())
                p.put("opacity", fx.opacity.toDouble())
                p.put("source", "edge")
                p.put("blend", fx.blend)
            }
            "gradientOverlay" -> {
                p.put("from", fx.colorHex)
                p.put("to", fx.color2Hex)
                p.put("opacity", fx.opacity.toDouble())
                p.put("angle", fx.angle.toDouble())
                p.put("style", "linear")
                p.put("blend", fx.blend)
            }
            "colorOverlay" -> {
                p.put("color", fx.colorHex)
                p.put("opacity", fx.opacity.toDouble())
                p.put("blend", fx.blend)
            }
            "dropShadow" -> {
                p.put("color", fx.colorHex)
                p.put("size", fx.size.toDouble())
                p.put("distance", fx.distance.toDouble())
                p.put("angle", fx.angle.toDouble())
                p.put("opacity", fx.opacity.toDouble())
                p.put("blend", fx.blend)
            }
            "innerShadow" -> {
                p.put("color", fx.colorHex)
                p.put("size", fx.size.toDouble())
                p.put("distance", fx.distance.toDouble())
                p.put("angle", fx.angle.toDouble())
                p.put("opacity", fx.opacity.toDouble())
                p.put("blend", fx.blend)
            }
            "bevelEmboss" -> {
                p.put("style", "inner")
                p.put("technique", "smooth")
                p.put("direction", "up")
                p.put("depth", fx.depth.toDouble())
                p.put("size", fx.size.toDouble())
                p.put("soften", 0.0)
                p.put("angle", fx.angle.toDouble())
                p.put("useGlobalLight", true)
                p.put("altitude", 30.0)
                p.put("highlightBlend", "Screen")
                p.put("highlightColor", fx.colorHex)
                p.put("highlightOpacity", fx.opacity.toDouble())
                p.put("shadowBlend", "Multiply")
                p.put("shadowColor", fx.color2Hex)
                p.put("shadowOpacity", fx.opacity.toDouble())
            }
            "satin" -> {
                p.put("blend", fx.blend)
                p.put("color", fx.colorHex)
                p.put("opacity", fx.opacity.toDouble())
                p.put("angle", fx.angle.toDouble())
                p.put("distance", fx.distance.toDouble())
                p.put("size", fx.size.toDouble())
                p.put("contour", fx.contourName.ifBlank { "Linear" })
                p.put("antiAlias", true)
                p.put("invert", true)
            }
            "patternOverlay" -> {
                p.put("blend", fx.blend)
                p.put("opacity", fx.opacity.toDouble())
                p.put("pattern", "")
                p.put("angle", fx.angle.toDouble())
                p.put("scale", fx.size.coerceIn(10f, 300f).toDouble())
                p.put("link", true)
            }
        }
        val item = JSONObject()
        item.put("kind", fx.kind)
        item.put("params", p)
        arr.put(item)
    }
    return arr.toString()
}

@Composable
internal fun MultiFxLayerStyleStudioPanel(
    slots: List<MultiFxSlot>,
    hasCopiedStyle: Boolean = false,
    onCopyStyle: () -> Unit = {},
    onPasteStyle: () -> Unit = {},
    onResetStylePresets: (() -> Unit)? = null,
    engineStyleStrip: (@Composable () -> Unit)? = null,
    onPreviewStack: (String) -> Unit,
    onClearAll: () -> Unit,
    onClose: () -> Unit,
    onApply: (String) -> Unit
) {
    var selectedIdx by remember { mutableIntStateOf(0) }
    val cur = slots[selectedIdx.coerceIn(0, slots.lastIndex)]
    var colorWheelTarget by remember { mutableIntStateOf(0) } // 0 = closed, 1 = primary color, 2 = gradient end color

    fun pushPreview() {
        onPreviewStack(buildMultiFxStackJson(slots))
    }

    LaunchedEffect(Unit) {
        pushPreview()
    }

    if (colorWheelTarget != 0) {
        val initHex = if (colorWheelTarget == 2) cur.color2Hex else cur.colorHex
        ProColorWheelDialog(
            initialHex = initHex,
            showOpacity = false,
            onDismiss = { colorWheelTarget = 0 },
            onConfirm = { picked, _ ->
                if (colorWheelTarget == 2) cur.color2Hex = picked else cur.colorHex = picked
                cur.enabled = true
                colorWheelTarget = 0
                pushPreview()
            }
        )
    }

    val activeCount = slots.count { it.enabled }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        // Compact header: Back + Title + active badge + Clear + Apply
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            IconButton(onClick = onClose, modifier = Modifier.size(44.dp)) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Geri", tint = Color.White, modifier = Modifier.size(18.dp))
            }
            Column(modifier = Modifier.weight(1f)) {
                Text("Katman Stilleri (fx)", color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                Text(
                    text = if (activeCount == 0) "Efekt seçip üst üste ekle" else "$activeCount efekt üst üste aktif",
                    color = Color(0xFF9EA5BA),
                    fontSize = 10.sp
                )
            }
            TextButton(
                onClick = {
                    slots.forEach { it.enabled = false }
                    onClearAll()
                },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
            ) {
                Text("Temizle", fontSize = 11.sp, color = Color(0xFFFF8A8A))
            }
            Button(
                onClick = { onApply(buildMultiFxStackJson(slots)) },
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                modifier = Modifier.height(32.dp)
            ) {
                Text("Uygula", fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            }
        }

        // v2.9.23 Quick Copy/Paste Style + 10 Ready Style Presets (0..100 opacity + full default reset + 44dp touch targets)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Surface(
                modifier = Modifier
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable { onCopyStyle() },
                shape = RoundedCornerShape(8.dp),
                color = Color(0xFF1F273B),
                border = BorderStroke(1.dp, Color(0x4438BDF8))
            ) {
                Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 10.dp)) {
                    Text("Kopyala", color = Color(0xFF93C5FD), fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                }
            }
            Surface(
                modifier = Modifier
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(enabled = hasCopiedStyle) { onPasteStyle() },
                shape = RoundedCornerShape(8.dp),
                color = if (hasCopiedStyle) Color(0xFF1F362B) else Color(0xFF181C26),
                border = BorderStroke(1.dp, if (hasCopiedStyle) Color(0x664ADE80) else Color(0x22FFFFFF))
            ) {
                Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 10.dp)) {
                    Text(
                        "Yapıştır",
                        color = if (hasCopiedStyle) Color(0xFF86EFAC) else Color(0xFF6B7280),
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
            if (onResetStylePresets != null) {
                Surface(
                    modifier = Modifier
                        .heightIn(min = 44.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .clickable { onResetStylePresets() },
                    shape = RoundedCornerShape(8.dp),
                    color = Color(0x22FF5252),
                    border = BorderStroke(1.dp, Color(0x66FF5252))
                ) {
                    Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 10.dp)) {
                        Text(
                            "Varsayılanları Sıfırla",
                            color = Color(0xFFFF8A8A),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            softWrap = false
                        )
                    }
                }
            }
            val stylePresets = remember {
                listOf(
                    "Neon Mavi", "Neon Pembe", "Altın Metal", "Cam (Glass)",
                    "Yumuşak Gölge", "Sert Çizgi", "Kabartma", "Retro Pop",
                    "Koyu Kontur", "Gölge+Işıma"
                )
            }
            fun applyStylePreset(name: String) {
                val defaults = createDefaultMultiFxSlots().associateBy { it.kind }
                slots.forEach { s ->
                    val d = defaults[s.kind]
                    s.enabled = false
                    if (d != null) {
                        s.colorHex = d.colorHex
                        s.color2Hex = d.color2Hex
                        s.size = d.size
                        s.opacity = d.opacity
                        s.distance = d.distance
                        s.angle = d.angle
                        s.position = d.position
                        s.blend = d.blend
                        s.depth = d.depth
                    }
                }
                fun slot(kind: String) = slots.firstOrNull { it.kind == kind }
                when (name) {
                    "Neon Mavi" -> {
                        slot("outerGlow")?.apply { enabled = true; colorHex = "#00E5FF"; opacity = 95f; size = 28f }
                        slot("stroke")?.apply { enabled = true; colorHex = "#E0F7FA"; opacity = 100f; size = 3f }
                    }
                    "Neon Pembe" -> {
                        slot("outerGlow")?.apply { enabled = true; colorHex = "#FF2E93"; opacity = 95f; size = 30f }
                        slot("innerGlow")?.apply { enabled = true; colorHex = "#FFD1EA"; opacity = 75f; size = 10f }
                    }
                    "Altın Metal" -> {
                        slot("gradientOverlay")?.apply { enabled = true; colorHex = "#FFF3B0"; color2Hex = "#B8860B"; opacity = 95f; angle = 115f }
                        slot("bevelEmboss")?.apply { enabled = true; opacity = 85f; size = 10f; depth = 160f }
                        slot("dropShadow")?.apply { enabled = true; colorHex = "#1A1200"; opacity = 65f; distance = 8f; size = 14f }
                    }
                    "Cam (Glass)" -> {
                        slot("stroke")?.apply { enabled = true; colorHex = "#FFFFFF"; opacity = 55f; size = 2f }
                        slot("innerGlow")?.apply { enabled = true; colorHex = "#FFFFFF"; opacity = 35f; size = 14f }
                        slot("dropShadow")?.apply { enabled = true; colorHex = "#000000"; opacity = 35f; distance = 12f; size = 24f }
                    }
                    "Yumuşak Gölge" -> {
                        slot("dropShadow")?.apply { enabled = true; colorHex = "#000000"; opacity = 55f; distance = 14f; size = 28f; angle = 120f }
                    }
                    "Sert Çizgi" -> {
                        slot("stroke")?.apply { enabled = true; colorHex = "#FFFFFF"; opacity = 100f; size = 8f }
                        slot("dropShadow")?.apply { enabled = true; colorHex = "#000000"; opacity = 90f; distance = 8f; size = 2f; angle = 135f }
                    }
                    "Kabartma" -> {
                        slot("bevelEmboss")?.apply { enabled = true; opacity = 90f; size = 12f; depth = 200f; angle = 120f }
                        slot("dropShadow")?.apply { enabled = true; colorHex = "#000000"; opacity = 45f; distance = 6f; size = 10f }
                    }
                    "Retro Pop" -> {
                        slot("gradientOverlay")?.apply { enabled = true; colorHex = "#FF6B6B"; color2Hex = "#FFD93D"; opacity = 90f; angle = 90f }
                        slot("stroke")?.apply { enabled = true; colorHex = "#1B1B2F"; opacity = 100f; size = 6f }
                        slot("dropShadow")?.apply { enabled = true; colorHex = "#1B1B2F"; opacity = 95f; distance = 10f; size = 1f; angle = 135f }
                    }
                    "Koyu Kontur" -> {
                        slot("stroke")?.apply { enabled = true; colorHex = "#11131A"; opacity = 100f; size = 6f }
                    }
                    "Gölge+Işıma" -> {
                        slot("outerGlow")?.apply { enabled = true; colorHex = "#F59E0B"; opacity = 80f; size = 22f }
                        slot("dropShadow")?.apply { enabled = true; colorHex = "#000000"; opacity = 70f; distance = 10f; size = 16f }
                    }
                }
                pushPreview()
            }
            stylePresets.forEach { presetName ->
                Surface(
                    modifier = Modifier
                        .heightIn(min = 44.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .clickable { applyStylePreset(presetName) },
                    shape = RoundedCornerShape(8.dp),
                    color = Color(0xFF23283A),
                    border = BorderStroke(1.dp, Color(0x28FFFFFF))
                ) {
                    Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 10.dp)) {
                        Text(presetName, color = Color(0xFFE2E8F0), fontSize = 10.5.sp)
                    }
                }
            }
        }
        engineStyleStrip?.invoke()

        // Multi-FX checkbox chip strip (stack multiple effects at once!)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            slots.forEachIndexed { idx, fx ->
                val isSel = idx == selectedIdx
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = when {
                        isSel -> Color(0xFF34568B)
                        fx.enabled -> Color(0xFF25324B)
                        else -> Color(0xFF222530)
                    },
                    modifier = Modifier
                        .height(34.dp)
                        .border(
                            width = if (isSel) 1.5.dp else 1.dp,
                            color = if (isSel) Color(0xFF6BB5FF) else if (fx.enabled) Color(0xFF4C72B0) else Color(0xFF333747),
                            shape = RoundedCornerShape(12.dp)
                        )
                        .clickable {
                            selectedIdx = idx
                            if (!fx.enabled) {
                                fx.enabled = true
                                pushPreview()
                            }
                        }
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(16.dp)
                                .clip(RoundedCornerShape(4.dp))
                                .background(if (fx.enabled) Color(0xFF4F9CFF) else Color(0xFF15171F))
                                .border(1.dp, if (fx.enabled) Color(0xFF8CC5FF) else Color(0xFF555B70), RoundedCornerShape(4.dp))
                                .clickable {
                                    fx.enabled = !fx.enabled
                                    selectedIdx = idx
                                    pushPreview()
                                },
                            contentAlignment = Alignment.Center
                        ) {
                            if (fx.enabled) {
                                Icon(Icons.Default.Check, contentDescription = null, tint = Color.White, modifier = Modifier.size(11.dp))
                            }
                        }
                        Text(
                            text = fx.label,
                            color = if (isSel || fx.enabled) Color.White else Color(0xFFB5BCCF),
                            fontSize = 11.sp,
                            fontWeight = if (isSel) FontWeight.SemiBold else FontWeight.Normal
                        )
                    }
                }
            }
        }

        // Color & Blend Mode row for selected effect
        if (cur.kind != "bevelEmboss") {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                val c1 = remember(cur.colorHex) { runCatching { Color(AndroidColor.parseColor(cur.colorHex)) }.getOrDefault(Color.Magenta) }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    modifier = Modifier
                        .clip(RoundedCornerShape(12.dp))
                        .background(Color(0xFF232632))
                        .clickable { colorWheelTarget = 1 }
                        .padding(horizontal = 8.dp, vertical = 5.dp)
                ) {
                    Box(modifier = Modifier.size(20.dp).clip(CircleShape).background(c1).border(1.5.dp, Color.White, CircleShape))
                    Text(if (cur.kind == "gradientOverlay") "Renk 1" else "Renk", color = Color.White, fontSize = 10.sp)
                }

                if (cur.kind == "gradientOverlay") {
                    val c2 = remember(cur.color2Hex) { runCatching { Color(AndroidColor.parseColor(cur.color2Hex)) }.getOrDefault(Color.Black) }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                        modifier = Modifier
                            .clip(RoundedCornerShape(12.dp))
                            .background(Color(0xFF232632))
                            .clickable { colorWheelTarget = 2 }
                            .padding(horizontal = 8.dp, vertical = 5.dp)
                    ) {
                        Box(modifier = Modifier.size(20.dp).clip(CircleShape).background(c2).border(1.5.dp, Color.White, CircleShape))
                        Text("Renk 2", color = Color.White, fontSize = 10.sp)
                    }
                }

                if (cur.kind == "stroke") {
                    listOf("outside" to "Dış", "center" to "Orta", "inside" to "İç").forEach { (posKey, posLbl) ->
                        ProPill(
                            selected = cur.position == posKey,
                            onClick = { cur.position = posKey; cur.enabled = true; pushPreview() },
                            label = { Text(posLbl, fontSize = 10.sp) }
                        )
                    }
                }

                listOf("Normal" to "Normal", "Screen" to "Ekran", "Multiply" to "Çarpma").forEach { (bKey, bLbl) ->
                    ProPill(
                        selected = cur.blend == bKey,
                        onClick = { cur.blend = bKey; cur.enabled = true; pushPreview() },
                        label = { Text(bLbl, fontSize = 10.sp) }
                    )
                }
            }
        }

        // Sliders tailored to the currently selected effect
        when (cur.kind) {
            "stroke" -> {
                CompactSliderRow("Boyut", "${cur.size.roundToInt()}px", cur.size, 1f..80f, defaultValue = 18f) {
                    cur.size = it; cur.enabled = true; pushPreview()
                }
                CompactSliderRow("Opaklık", "%${cur.opacity.roundToInt()}", cur.opacity, 5f..100f, defaultValue = 100f) {
                    cur.opacity = it; cur.enabled = true; pushPreview()
                }
            }
            "outerGlow", "innerGlow" -> {
                CompactSliderRow("Boyut", "${cur.size.roundToInt()}px", cur.size, 1f..120f, defaultValue = 26f) {
                    cur.size = it; cur.enabled = true; pushPreview()
                }
                CompactSliderRow("Opaklık", "%${cur.opacity.roundToInt()}", cur.opacity, 5f..100f, defaultValue = 85f) {
                    cur.opacity = it; cur.enabled = true; pushPreview()
                }
            }
            "gradientOverlay" -> {
                CompactSliderRow("Açı", "${cur.angle.roundToInt()}°", cur.angle, 0f..360f, defaultValue = 90f) {
                    cur.angle = it; cur.enabled = true; pushPreview()
                }
                CompactSliderRow("Opaklık", "%${cur.opacity.roundToInt()}", cur.opacity, 5f..100f, defaultValue = 100f) {
                    cur.opacity = it; cur.enabled = true; pushPreview()
                }
            }
            "colorOverlay" -> {
                CompactSliderRow("Opaklık", "%${cur.opacity.roundToInt()}", cur.opacity, 5f..100f, defaultValue = 85f) {
                    cur.opacity = it; cur.enabled = true; pushPreview()
                }
            }
            "dropShadow", "innerShadow" -> {
                CompactSliderRow("Boyut", "${cur.size.roundToInt()}px", cur.size, 1f..100f, defaultValue = 20f) {
                    cur.size = it; cur.enabled = true; pushPreview()
                }
                CompactSliderRow("Uzaklık", "${cur.distance.roundToInt()}px", cur.distance, 0f..100f, defaultValue = 12f) {
                    cur.distance = it; cur.enabled = true; pushPreview()
                }
                CompactSliderRow("Opaklık", "%${cur.opacity.roundToInt()}", cur.opacity, 5f..100f, defaultValue = 80f) {
                    cur.opacity = it; cur.enabled = true; pushPreview()
                }
            }
            "bevelEmboss" -> {
                CompactSliderRow("Derinlik", "%${cur.depth.roundToInt()}", cur.depth, 10f..400f, defaultValue = 150f) {
                    cur.depth = it; cur.enabled = true; pushPreview()
                }
                CompactSliderRow("Boyut", "${cur.size.roundToInt()}px", cur.size, 1f..60f, defaultValue = 10f) {
                    cur.size = it; cur.enabled = true; pushPreview()
                }
                CompactSliderRow("Opaklık", "%${cur.opacity.roundToInt()}", cur.opacity, 5f..100f, defaultValue = 80f) {
                    cur.opacity = it; cur.enabled = true; pushPreview()
                }
            }
        }
    }
}
