package com.kastamonushop.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.Image
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.RotateLeft
import androidx.compose.material.icons.automirrored.filled.RotateRight
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.viewmodel.compose.viewModel
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import com.kastamonushop.app.data.SavedPhotoItem
import com.kastamonushop.app.ui.canvas.RulerLinePreview
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.kastamonushop_ffi.PuppetPinPoint
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt

private fun translateShapeGroupTr(name: String): String = when (name) {
    "Symbols" -> "Semboller"
    "Arrows" -> "Oklar"
    "Speech Bubbles" -> "Konuşma Balonları"
    "Nature" -> "Doğa"
    "Animals" -> "Hayvanlar"
    else -> name
}

private fun translateShapePresetTr(name: String): String = when (name) {
    "Heart" -> "Kalp"
    "Star" -> "Yıldız"
    "Six-Point Star" -> "6 Köşeli Yıldız"
    "Burst" -> "Patlama"
    "Check Mark" -> "Onay İşareti"
    "Cross" -> "Çarpı"
    "Plus" -> "Artı"
    "Ring" -> "Halka"
    "Lightning" -> "Şimşek"
    "Diamond" -> "Elmas"
    "Arrow Right" -> "Sağ Ok"
    "Arrow Left" -> "Sol Ok"
    "Arrow Up" -> "Yukarı Ok"
    "Arrow Down" -> "Aşağı Ok"
    "Double Arrow" -> "Çift Ok"
    "Chevron" -> "Şevron"
    "Curved Arrow" -> "Kıvrımlı Ok"
    "Speech Bubble" -> "Konuşma Balonu"
    "Round Bubble" -> "Yuvarlak Balon"
    "Thought Bubble" -> "Düşünce Balonu"
    "Shout Bubble" -> "Bağırma Balonu"
    "Leaf" -> "Yaprak"
    "Sun" -> "Güneş"
    "Crescent Moon" -> "Hilal"
    "Cloud" -> "Bulut"
    "Raindrop" -> "Yağmur Damlası"
    "Flower" -> "Çiçek"
    "Tree" -> "Ağaç"
    "Fish" -> "Balık"
    "Cat" -> "Kedi"
    "Bird" -> "Kuş"
    "Butterfly" -> "Kelebek"
    "Paw Print" -> "Pati İzi"
    "Rabbit" -> "Tavşan"
    else -> name
}

@Composable
internal fun ShapeEditPanel(
    vm: EditorViewModel,
    kind: String, onKind: (String) -> Unit,
    fillHex: String, onFillHex: (String) -> Unit,
    strokeWidth: Float, onStrokeWidth: (Float) -> Unit,
    cornerRadius: Float, onCornerRadius: (Float) -> Unit,
    sides: Int, onSides: (Int) -> Unit,
    customPreset: String, onCustomPreset: (String, String) -> Unit,
    customKeepAspect: Boolean, onCustomKeepAspect: (Boolean) -> Unit,
    showFine: Boolean, onToggleFine: () -> Unit,
    isSquare1to1: Boolean = false,
    onMakeSquare1to1: () -> Unit = {},
    onPreview: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    var showShapeWheel by remember { mutableStateOf(false) }
    var customGroups by remember { mutableStateOf<List<Pair<String, List<String>>>>(emptyList()) }
    var selectedGroupIdx by remember { mutableIntStateOf(0) }
    var showSaveCustomRow by remember { mutableStateOf(false) }
    var customSaveName by remember { mutableStateOf("") }

    fun reloadCustomShapes(autoPick: Boolean = false) {
        vm.listShapePresetsAsync { list ->
            customGroups = list
            if (selectedGroupIdx !in list.indices) selectedGroupIdx = 0
            if (autoPick && customPreset.isBlank()) {
                val g = list.firstOrNull()
                val first = g?.second?.firstOrNull()
                if (g != null && first != null) {
                    onCustomPreset(first, g.first)
                    onPreview()
                }
            }
        }
    }

    LaunchedEffect(kind) {
        if (kind == "custom" && customGroups.isEmpty()) {
            reloadCustomShapes(autoPick = true)
        }
    }

    if (showShapeWheel) {
        ProColorWheelDialog(
            initialHex = fillHex.ifBlank { "#4F9CFF" },
            showOpacity = false,
            onDismiss = { showShapeWheel = false },
            onConfirm = { picked, _ ->
                onFillHex(picked)
                showShapeWheel = false
                onPreview()
            }
        )
    }
    val fillCol = remember(fillHex) {
        if (fillHex.isBlank()) Color(0xFF2A2C36)
        else runCatching { runCatching { Color(AndroidColor.parseColor(fillHex)) }.getOrDefault(Color.White) }.getOrDefault(Color(0xFF4F9CFF))
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 310.dp)
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        BottomEditorHeader("Vektör Şekil", if (kind == "custom") "Tuvalde sürükle & boyutlandır" else "", "Uygula", onClose, onApply)
        Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf(
                "roundedRect" to "Kare",
                "ellipse" to "Daire",
                "triangle" to "Üçgen",
                "polygon" to "Çokgen",
                "star" to "Yıldız",
                "line" to "Çizgi",
                "custom" to "Özel Şekil"
            ).forEach { (k, lbl) ->
                ProPill(
                    selected = kind == k,
                    onClick = {
                        onKind(k)
                        if (k == "custom") {
                            if (customGroups.isEmpty()) {
                                reloadCustomShapes(autoPick = true)
                            } else if (customPreset.isBlank()) {
                                val g = customGroups.firstOrNull()
                                val first = g?.second?.firstOrNull()
                                if (g != null && first != null) onCustomPreset(first, g.first)
                                onPreview()
                            } else {
                                onPreview()
                            }
                        } else {
                            onPreview()
                        }
                    },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
        }
        if (kind == "custom") {
            if (customGroups.isNotEmpty()) {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    customGroups.forEachIndexed { idx, (gName, items) ->
                        ProPill(
                            selected = idx == selectedGroupIdx,
                            onClick = { selectedGroupIdx = idx },
                            label = { Text("${translateShapeGroupTr(gName)} (${items.size})", fontSize = 10.sp) }
                        )
                    }
                }
                val curGroup = customGroups.getOrNull(selectedGroupIdx)
                if (curGroup != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        curGroup.second.forEach { shapeName ->
                            val isSel = customPreset == shapeName
                            Surface(
                                modifier = Modifier
                                    .heightIn(min = 40.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .clickable {
                                        onCustomPreset(shapeName, curGroup.first)
                                        onPreview()
                                    },
                                shape = RoundedCornerShape(10.dp),
                                color = if (isSel) Color(0x334F9CFF) else Color(0xFF1F222D),
                                border = BorderStroke(1.dp, if (isSel) Color(0xFF4F9CFF) else Color(0x28FFFFFF))
                            ) {
                                Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 11.dp)) {
                                    Text(
                                        translateShapePresetTr(shapeName),
                                        color = if (isSel) Color(0xFF93C5FD) else Color.White,
                                        fontSize = 11.sp
                                    )
                                }
                            }
                        }
                    }
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                ProPill(
                    selected = customKeepAspect,
                    onClick = { onCustomKeepAspect(!customKeepAspect); onPreview() },
                    label = { Text(if (customKeepAspect) "Oran Kilitli ✓" else "Serbest Oran", fontSize = 10.sp) }
                )
                ProPill(
                    selected = showSaveCustomRow,
                    onClick = { showSaveCustomRow = !showSaveCustomRow },
                    label = { Text("+ Yolu Kaydet", fontSize = 10.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.resetShapePresetsPro { reloadCustomShapes(autoPick = true) } },
                    label = { Text("Sıfırla", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
                )
            }
            if (showSaveCustomRow) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = customSaveName,
                        onValueChange = { customSaveName = it.take(28) },
                        label = { Text("Yeni şekil adı", fontSize = 10.sp) },
                        singleLine = true,
                        modifier = Modifier.imePadding().weight(1f)
                    )
                    Button(
                        onClick = {
                            vm.saveShapePresetPro(customSaveName.trim().ifBlank { "Özel Şekil" }) {
                                customSaveName = ""
                                showSaveCustomRow = false
                                reloadCustomShapes(autoPick = false)
                            }
                        },
                        modifier = Modifier.heightIn(min = 44.dp)
                    ) {
                        Text("Kaydet", fontSize = 11.sp)
                    }
                }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier
                    .clip(RoundedCornerShape(12.dp))
                    .background(Color(0xFF232632))
                    .clickable { showShapeWheel = true }
                    .padding(horizontal = 10.dp, vertical = 6.dp)
            ) {
                Box(modifier = Modifier.size(20.dp).clip(CircleShape).background(fillCol).border(1.5.dp, Color.White, CircleShape))
                Text(if (fillHex.isBlank()) "Renk Seç" else "Dolgu Rengi", color = Color.White, fontSize = 11.sp)
            }
            ProPill(
                selected = fillHex.isBlank(),
                onClick = { onFillHex(if (fillHex.isBlank()) "#4F9CFF" else ""); onPreview() },
                label = { Text("Dolgusuz", fontSize = 10.sp) }
            )
            if (kind != "line") {
                ProPill(
                    selected = isSquare1to1,
                    onClick = { onMakeSquare1to1(); onPreview() },
                    label = { Text("1:1", fontSize = 10.sp, fontWeight = FontWeight.Bold) }
                )
            }
            Spacer(modifier = Modifier.weight(1f))
            ProPill(
                selected = showFine,
                onClick = onToggleFine,
                label = { Text(if (showFine) "İnce ▲" else "İnce ▼", fontSize = 10.sp, maxLines = 1, softWrap = false) }
            )
        }
        if (showFine) {
            CompactSliderRow("Kenarlık", "${strokeWidth.roundToInt()}px", strokeWidth, 0f..40f, 6f) { onStrokeWidth(it); onPreview() }
            if (kind == "roundedRect") CompactSliderRow("Köşe", "${cornerRadius.roundToInt()}px", cornerRadius, 0f..120f, 0f) { onCornerRadius(it); onPreview() }
            if (kind == "polygon" || kind == "star") CompactSliderRow("Kenar", "$sides", sides.toFloat(), 3f..12f, 6f) { onSides(it.roundToInt().coerceIn(3, 12)); onPreview() }
        }
    }
}

@Composable
internal fun AutoEnhancePanel(onClose: () -> Unit, onPick: (String, String) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        IconButton(onClick = onClose, modifier = Modifier.size(44.dp)) {
            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Geri", tint = Color.White, modifier = Modifier.size(20.dp))
        }
        Row(
            modifier = Modifier.weight(1f).horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            SlimToolChip(Icons.Default.AutoFixHigh, "Oto Ton", false) { onPick("autoTone", "Oto Ton") }
            SlimToolChip(Icons.Default.Palette, "Oto Renk", false) { onPick("autoColor", "Oto Renk") }
            SlimToolChip(Icons.Default.Contrast, "Oto Kontrast", false) { onPick("autoContrast", "Oto Kontrast") }
        }
    }
}

@Composable
internal fun CinemaLookPanel(
    thumbs: List<ImageBitmap>,
    preset: String, onPreset: (String) -> Unit,
    intensity: Float, onIntensity: (Float) -> Unit,
    vignette: Float, onVignette: (Float) -> Unit,
    grain: Float, onGrain: (Float) -> Unit,
    onPreview: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    val items = listOf("none" to "Doğal", "golden" to "Altın Saat", "tealOrange" to "Sinema", "noir" to "Film S&B", "vivid" to "Canlı Pop", "vintage" to "Retro", "cyber" to "Gece Neon")
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader("Sinematik Stiller", "Kendi fotoğrafınla canlı önizleme + Vinyet & Gren", "Uygula", onClose, onApply)
        Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items.forEachIndexed { idx, (id, lbl) ->
                val isSel = preset == id
                Column(
                    modifier = Modifier.width(62.dp).clickable { onPreset(id); onPreview() },
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Box(
                        modifier = Modifier.size(56.dp).clip(RoundedCornerShape(10.dp))
                            .background(Color(0xFF2A2C36))
                            .border(if (isSel) 2.dp else 1.dp, if (isSel) MaterialTheme.colorScheme.primary else Color(0xFF3E4150), RoundedCornerShape(10.dp)),
                        contentAlignment = Alignment.Center
                    ) {
                        val bmp = thumbs.getOrNull(idx)
                        if (bmp != null) {
                            androidx.compose.foundation.Image(
                                bitmap = bmp,
                                contentDescription = lbl,
                                contentScale = androidx.compose.ui.layout.ContentScale.Crop,
                                modifier = Modifier.fillMaxSize().imePadding()
                            )
                        } else {
                            Icon(Icons.Default.MovieFilter, contentDescription = lbl, tint = Color(0xFF8A8FA3), modifier = Modifier.size(20.dp))
                        }
                    }
                    Spacer(modifier = Modifier.height(3.dp))
                    Text(lbl, fontSize = 10.sp, maxLines = 1, color = if (isSel) MaterialTheme.colorScheme.primary else Color(0xFFDCE0EC), fontWeight = if (isSel) FontWeight.SemiBold else FontWeight.Normal)
                }
            }
        }
        if (preset != "none") CompactSliderRow("Şiddet", "%${intensity.roundToInt()}", intensity, 0f..100f, 80f) { onIntensity(it); onPreview() }
        CompactSliderRow("Vinyet", "${vignette.roundToInt()}", vignette, -100f..100f, 0f) { onVignette(it); onPreview() }
        CompactSliderRow("Film Greni", "%${grain.roundToInt()}", grain, 0f..100f, 0f) { onGrain(it); onPreview() }
    }
}

@Composable
internal fun MotionBlurPanel(
    angle: Float, onAngle: (Float) -> Unit,
    distance: Float, onDistance: (Float) -> Unit,
    onPreview: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader("Hareket Bulanıklığı", "Hız ve aksiyon yönlü 60 FPS canlı önizleme", "Uygula", onClose, onApply)
        CompactSliderRow("Mesafe", "${distance.roundToInt()}px", distance, 0f..160f, 24f) { onDistance(it); onPreview() }
        CompactSliderRow("Açı", "${angle.roundToInt()}°", angle, -180f..180f, 0f) { onAngle(it); onPreview() }
    }
}

@Composable
internal fun RadialBlurPanel(
    amount: Float, onAmount: (Float) -> Unit,
    method: String, onMethod: (String) -> Unit,
    onPreview: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader("Radyal Bulanıklık", "Merkeze odaklanan Zoom veya Dönüş efekti", "Uygula", onClose, onApply)
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ProPill(selected = method == "zoom", onClick = { onMethod("zoom"); onPreview() }, label = { Text("Yakınlaş (Zoom)", fontSize = 11.sp) })
            ProPill(selected = method == "spin", onClick = { onMethod("spin"); onPreview() }, label = { Text("Döndür (Spin)", fontSize = 11.sp) })
        }
        CompactSliderRow("Şiddet", "${amount.roundToInt()}", amount, 0f..80f, 14f) { onAmount(it); onPreview() }
    }
}

@Composable
internal fun LiquifyEditPanel(
    tool: String, onTool: (String) -> Unit,
    size: Float, onSize: (Float) -> Unit,
    pressure: Float, onPressure: (Float) -> Unit,
    density: Float, onDensity: (Float) -> Unit,
    rate: Float, onRate: (Float) -> Unit,
    pinEdges: Boolean, onPinEdges: (Boolean) -> Unit,
    reconstructPct: Float, onReconstructAll: (Float) -> Unit,
    onMaskAction: (String) -> Unit,
    onReset: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    var focusParam by remember { mutableIntStateOf(0) } // 0=Boyut, 1=Güç, 2=Yoğunluk, 3=Hız, 4=Geri Oluştur
    val tools = listOf(
        "forwardWarp" to "İt",
        "pushLeft" to "Sola İt",
        "bloat" to "Şişir",
        "pucker" to "Büz",
        "twirlCw" to "Burgu",
        "smooth" to "Yumuşat",
        "reconstruct" to "Geri Al",
        "freeze" to "Dondur",
        "thaw" to "Çöz",
        "lassoFreeze" to "Kement Dondur"
    )
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
        BottomEditorHeader(
            title = "Sıvılaştır Pro (Liquify)",
            subtitle = when (tool) {
                "freeze" -> "Korunacak alanları kırmızıyla boya"
                "thaw" -> "Dondurma maskesini sil"
                "lassoFreeze" -> "Dondurulacak bölgenin etrafını çiz"
                else -> "Fotoğraf üzerinde parmağınla şekillendir"
            },
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = onApply
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            tools.forEach { (id, lbl) ->
                ProPill(selected = tool == id, onClick = { onTool(id) }, label = { Text(lbl, fontSize = 11.sp) })
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            listOf("Boyut", "Güç", "Yoğunluk", "Hız", "Geri Oluştur").forEachIndexed { i, lbl ->
                ProPill(selected = focusParam == i, onClick = { focusParam = i }, label = { Text(lbl, fontSize = 10.5.sp) })
            }
            ProPill(
                selected = pinEdges,
                onClick = { onPinEdges(!pinEdges) },
                label = { Text(if (pinEdges) "Kenar Sabit ✓" else "Kenar Sabit", fontSize = 10.5.sp) }
            )
            ProPill(selected = false, onClick = { onMaskAction("freezeAll") }, label = { Text("Tümü Dondur", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { onMaskAction("thawAll") }, label = { Text("Maske Sil", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { onMaskAction("invertFreeze") }, label = { Text("Ters Çevir", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = onReset, label = { Text("Sıfırla", fontSize = 10.5.sp, color = Color(0xFFFF8A8A)) })
        }
        when (focusParam) {
            0 -> BrushSizeSliderRow("Boyut", size, minPx = 20f, maxPx = 400f, defaultPx = 120f, onChange = onSize)
            1 -> CompactSliderRow("Güç", "%${pressure.roundToInt()}", pressure, 10f..100f, 75f, onChange = onPressure)
            2 -> CompactSliderRow("Yoğunluk", "%${density.roundToInt()}", density, 10f..100f, 65f, onChange = onDensity)
            3 -> CompactSliderRow("Hız", "%${rate.roundToInt()}", rate, 5f..100f, 75f, onChange = onRate)
            else -> CompactSliderRow("Geri Oluştur", "%${reconstructPct.roundToInt()}", reconstructPct, 0f..100f, 0f, onChange = onReconstructAll)
        }
    }
}


@Composable
internal fun HslMixerPanel(
    bandIdx: Int, onBand: (Int) -> Unit,
    hues: List<Float>, sats: List<Float>, lums: List<Float>,
    tatActive: Boolean, onTatToggle: () -> Unit,
    tatParamIdx: Int, onTatParam: (Int) -> Unit,
    onResetBand: () -> Unit,
    onResetAll: () -> Unit,
    onUpdate: (List<Float>, List<Float>, List<Float>) -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    val bands = listOf(
        "Kırmızı" to Color(0xFFFF4D4F),
        "Turuncu" to Color(0xFFFF8C00),
        "Sarı" to Color(0xFFFAAD14),
        "Yeşil" to Color(0xFF52C41A),
        "Turkuaz" to Color(0xFF13C2C2),
        "Mavi" to Color(0xFF4F9CFF),
        "Mor" to Color(0xFF9254DE),
        "Macenta" to Color(0xFFEB2F96)
    )
    val idx = bandIdx.coerceIn(0, 7)
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
        BottomEditorHeader(
            title = "HSL Mikseri (${bands[idx].first})",
            subtitle = if (tatActive) "Fotoğrafta bir renge dokunup sağa/sola sürükle" else "Renk kanalını seç veya Hedefli (TAT) ile dokun",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = onApply
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = tatActive,
                onClick = onTatToggle,
                label = { Text(if (tatActive) "Hedefli ✓" else "Hedefli", fontSize = 11.sp, color = if (tatActive) Color.White else Color(0xFFF59E0B)) }
            )
            bands.forEachIndexed { i, (_, col) ->
                val sel = i == idx
                Box(
                    modifier = Modifier.size(26.dp).clip(CircleShape).background(col)
                        .border(if (sel) 2.5.dp else 1.dp, if (sel) Color.White else Color(0xFF3E4150), CircleShape)
                        .clickable { onBand(i) }
                )
            }
            ProPill(selected = false, onClick = onResetBand, label = { Text("Kanal", fontSize = 10.5.sp, color = Color(0xFFFFB74D)) })
            ProPill(selected = false, onClick = onResetAll, label = { Text("Sıfırla", fontSize = 10.5.sp, color = Color(0xFFFF8A8A)) })
        }
        if (tatActive) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("Ton", "Doygunluk", "Parlaklık").forEachIndexed { pIdx, lbl ->
                    ProPill(
                        selected = tatParamIdx == pIdx,
                        onClick = { onTatParam(pIdx) },
                        label = { Text("TAT: $lbl", fontSize = 10.5.sp) }
                    )
                }
            }
        }
        CompactSliderRow("Ton", "${hues[idx].roundToInt()}", hues[idx], -100f..100f, 0f) { v ->
            val nh = hues.toMutableList().apply { this[idx] = v }
            onUpdate(nh, sats, lums)
        }
        CompactSliderRow("Doygunluk", "${sats[idx].roundToInt()}", sats[idx], -100f..100f, 0f) { v ->
            val ns = sats.toMutableList().apply { this[idx] = v }
            onUpdate(hues, ns, lums)
        }
        CompactSliderRow("Parlaklık", "${lums[idx].roundToInt()}", lums[idx], -100f..100f, 0f) { v ->
            val nl = lums.toMutableList().apply { this[idx] = v }
            onUpdate(hues, sats, nl)
        }
    }
}

@Composable
internal fun PosterThreshPanel(
    isPoster: Boolean,
    isTouched: Boolean,
    onMode: (Boolean) -> Unit,
    posterLevels: Float, onPosterLevels: (Float) -> Unit,
    threshLevel: Float, onThreshLevel: (Float) -> Unit,
    onReset: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader(if (isPoster) "Posterize" else "Eşik (S&B)", "Çubuğu kaydırınca uygulanır — Sıfırla orijinale döner", "Uygula", onClose, onApply)
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ProPill(selected = isPoster, onClick = { onMode(true) }, label = { Text("Posterize", fontSize = 11.sp) })
            ProPill(selected = !isPoster, onClick = { onMode(false) }, label = { Text("Eşik (S&B)", fontSize = 11.sp) })
        }
        if (isPoster) {
            CompactSliderRow(
                label = "Seviye",
                valueText = if (isTouched) "${posterLevels.roundToInt()}" else "Kapalı",
                value = posterLevels,
                range = 2f..24f,
                defaultValue = 8f,
                forceResetEnabled = isTouched,
                onReset = onReset,
                onChange = onPosterLevels
            )
        } else {
            CompactSliderRow(
                label = "Eşik",
                valueText = if (isTouched) "${threshLevel.roundToInt()}" else "Kapalı",
                value = threshLevel,
                range = 1f..254f,
                defaultValue = 128f,
                forceResetEnabled = isTouched,
                onReset = onReset,
                onChange = onThreshLevel
            )
        }
    }
}

@Composable
internal fun FilterGalleryPanel(
    thumbs: List<ImageBitmap>,
    kind: String, onKind: (String) -> Unit,
    amount: Float, onAmount: (Float) -> Unit,
    detail: Float, onDetail: (Float) -> Unit,
    onClose: () -> Unit,
    onApply: (String) -> Unit
) {
    val items = listOf(
        "none" to "Orijinal",
        "oilPaint" to "Yağlı Boya",
        "watercolor" to "Suluboya",
        "charcoal" to "Karakalem",
        "glowingEdges" to "Neon Kenar",
        "emboss" to "Kabartma",
        "mosaic" to "Mozaik",
        "crystallize" to "Kristal",
        "pointillize" to "Noktalama",
        "colorHalftone" to "Renkli Tram"
    )
    val selectedLabel = items.firstOrNull { it.first == kind }?.second ?: "Filtre"
    val isPixelate = kind == "mosaic" || kind == "crystallize" || kind == "pointillize" || kind == "colorHalftone"
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader(
            title = if (kind == "none") "Filtre Galerisi" else "Filtre: $selectedLabel",
            subtitle = "Sanatsal & Pikselleştir — kendi fotoğrafınla 60 FPS önizleme",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = { onApply(selectedLabel) }
        )
        Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items.forEachIndexed { idx, (id, lbl) ->
                val isSel = kind == id
                Column(
                    modifier = Modifier.width(62.dp).clickable { onKind(id) },
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Box(
                        modifier = Modifier.size(56.dp).clip(RoundedCornerShape(10.dp))
                            .background(Color(0xFF2A2C36))
                            .border(if (isSel) 2.dp else 1.dp, if (isSel) MaterialTheme.colorScheme.primary else Color(0xFF3E4150), RoundedCornerShape(10.dp)),
                        contentAlignment = Alignment.Center
                    ) {
                        val bmp = thumbs.getOrNull(idx)
                        if (bmp != null) {
                            androidx.compose.foundation.Image(
                                bitmap = bmp,
                                contentDescription = lbl,
                                contentScale = androidx.compose.ui.layout.ContentScale.Crop,
                                modifier = Modifier.fillMaxSize()
                            )
                        } else {
                            Icon(Icons.Default.AutoAwesome, contentDescription = lbl, tint = Color(0xFF8A8FA3), modifier = Modifier.size(20.dp))
                        }
                    }
                    Spacer(modifier = Modifier.height(3.dp))
                    Text(lbl, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (isSel) MaterialTheme.colorScheme.primary else Color(0xFFDCE0EC), fontWeight = if (isSel) FontWeight.SemiBold else FontWeight.Normal)
                }
            }
        }
        if (kind != "none") {
            CompactSliderRow(if (isPixelate) "Hücre" else "Şiddet", "%${amount.roundToInt()}", amount, 5f..100f, 45f, onChange = onAmount)
            if (!isPixelate) {
                CompactSliderRow("Detay", "%${detail.roundToInt()}", detail, 5f..100f, 50f, onChange = onDetail)
            }
        }
    }
}


@Composable
internal fun LightLivePanel(
    brightness: Float,
    contrast: Float,
    onBrightness: (Float) -> Unit,
    onContrast: (Float) -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader("Işık & Kontrast", "Kaydırdıkça anlık gör, beğenirsen Uygula de", "Uygula", onClose, onApply)
        CompactSliderRow("Parlaklık", "${brightness.roundToInt()}", brightness, -100f..100f, defaultValue = 0f, onChange = onBrightness)
        CompactSliderRow("Kontrast", "${contrast.roundToInt()}", contrast, -50f..100f, defaultValue = 0f, onChange = onContrast)
    }
}

@Composable
internal fun ColorLivePanel(
    saturation: Float,
    hue: Float,
    onSaturation: (Float) -> Unit,
    onHue: (Float) -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader("Renk & Canlılık", "Kaydırdıkça anlık gör, beğenirsen Uygula de", "Uygula", onClose, onApply)
        CompactSliderRow("Canlılık", "${saturation.roundToInt()}", saturation, -100f..100f, defaultValue = 0f, onChange = onSaturation)
        CompactSliderRow("Renk Tonu", "${hue.roundToInt()}°", hue, -180f..180f, defaultValue = 0f, onChange = onHue)
    }
}


@Composable
internal fun LightDistortPanel(
    thumbs: List<ImageBitmap>,
    kind: String, onKind: (String) -> Unit,
    amount: Float, onAmount: (Float) -> Unit,
    detail: Float, onDetail: (Float) -> Unit,
    posX: Float, onPosX: (Float) -> Unit,
    posY: Float, onPosY: (Float) -> Unit,
    variant: String, onVariant: (String) -> Unit,
    onClose: () -> Unit,
    onApply: (String) -> Unit
) {
    val items = listOf(
        "none" to "Orijinal",
        "lensFlare" to "Mercek",
        "lensBlur" to "Bokeh",
        "wave" to "Dalga",
        "spherize" to "Küre",
        "twirl" to "Girdap"
    )
    val selectedLabel = items.firstOrNull { it.first == kind }?.second ?: "Efekt"
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader(
            title = if (kind == "none") "Işık & Bükme" else "Efekt: $selectedLabel",
            subtitle = "Mercek, Bokeh, Dalga, Küre ve Girdap — canlı önizleme",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = { onApply(selectedLabel) }
        )
        Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items.forEachIndexed { idx, (id, lbl) ->
                val isSel = kind == id
                Column(
                    modifier = Modifier.width(62.dp).clickable { onKind(id) },
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Box(
                        modifier = Modifier.size(56.dp).clip(RoundedCornerShape(10.dp))
                            .background(Color(0xFF2A2C36))
                            .border(if (isSel) 2.dp else 1.dp, if (isSel) MaterialTheme.colorScheme.primary else Color(0xFF3E4150), RoundedCornerShape(10.dp)),
                        contentAlignment = Alignment.Center
                    ) {
                        val bmp = thumbs.getOrNull(idx)
                        if (bmp != null) {
                            Image(
                                bitmap = bmp,
                                contentDescription = lbl,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize()
                            )
                        } else {
                            Text(lbl.take(2), color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                    Spacer(modifier = Modifier.height(3.dp))
                    Text(
                        text = lbl,
                        color = if (isSel) MaterialTheme.colorScheme.primary else Color(0xFFD0D4E0),
                        fontSize = 10.sp,
                        fontWeight = if (isSel) FontWeight.Bold else FontWeight.Medium,
                        maxLines = 1
                    )
                }
            }
        }
        when (kind) {
            "lensFlare" -> {
                Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("moviePrime" to "Sinema", "zoom" to "Zoom", "prime35" to "35mm", "prime105" to "105mm").forEach { (id, lbl) ->
                        ProPill(selected = variant == id, onClick = { onVariant(id) }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
                CompactSliderRow("Parlaklık", "${amount.roundToInt()}%", amount, 0f..100f, 55f, onChange = onAmount)
                CompactSliderRow("Konum X", "${posX.roundToInt()}%", posX, 0f..100f, 35f, onChange = onPosX)
                CompactSliderRow("Konum Y", "${posY.roundToInt()}%", posY, 0f..100f, 30f, onChange = onPosY)
            }
            "lensBlur" -> {
                Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("hexagon" to "Altıgen", "octagon" to "Sekizgen", "pentagon" to "Beşgen", "square" to "Kare").forEach { (id, lbl) ->
                        ProPill(selected = variant == id, onClick = { onVariant(id) }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
                CompactSliderRow("Bulanıklık", "${amount.roundToInt()}%", amount, 5f..100f, 40f, onChange = onAmount)
                CompactSliderRow("Parıltı", "${detail.roundToInt()}%", detail, 0f..100f, 40f, onChange = onDetail)
            }
            "wave" -> {
                Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("sine" to "Sinüs", "triangle" to "Üçgen", "square" to "Kare").forEach { (id, lbl) ->
                        ProPill(selected = variant == id, onClick = { onVariant(id) }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
                CompactSliderRow("Genlik", "${amount.roundToInt()}%", amount, 5f..100f, 40f, onChange = onAmount)
                CompactSliderRow("Sıklık", "${detail.roundToInt()}%", detail, 0f..100f, 55f, onChange = onDetail)
            }
            "spherize" -> {
                Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("normal" to "Normal", "horizontalOnly" to "Yatay", "verticalOnly" to "Dikey").forEach { (id, lbl) ->
                        ProPill(selected = variant == id, onClick = { onVariant(id) }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
                CompactSliderRow("Şiddet", "${amount.roundToInt()}%", amount, -100f..100f, 0f, onChange = onAmount)
            }
            "twirl" -> {
                CompactSliderRow("Girdap Açısı", "${amount.roundToInt()}°", amount, -360f..360f, 0f, onChange = onAmount)
            }
        }
    }
}



@Composable
internal fun BlurEditPanel(
    radius: Float,
    onRadius: (Float) -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader("Bulanıklaştır", "Kaydırdıkça anlık gör, beğenirsen Uygula de", "Uygula", onClose, onApply)
        CompactSliderRow("Yarıçap", "${radius.roundToInt()}px", radius, 0f..60f, defaultValue = 0f, onChange = onRadius)
    }
}

@Composable
internal fun SharpenEditPanel(
    amount: Float,
    onAmount: (Float) -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BottomEditorHeader("Keskinleştir", "Kaydırdıkça anlık gör, beğenirsen Uygula de", "Uygula", onClose, onApply)
        CompactSliderRow("Miktar", "${amount.roundToInt()}%", amount, 0f..300f, defaultValue = 0f, onChange = onAmount)
    }
}

    onOpenContentAwareFill: () -> Unit = {},
    onOpenContentAwareMove: () -> Unit = {},
    onOpenSelectSky: () -> Unit = {},
    onOpenColorRange: () -> Unit = {},
    onOpenFocusArea: () -> Unit = {},
    onOpenSelectModify: () -> Unit = {},
    onOpenRefineEdge: () -> Unit = {},
    onOpenTransformSelection: () -> Unit = {},
    onBrushDefined: () -> Unit = {},
    onClose: () -> Unit
) {
    var showActionsSheet by remember { mutableStateOf(false) }
    var lastAddTool by remember { mutableStateOf(ActiveTool.SELECT_QUICK) }
    LaunchedEffect(state.activeTool) {
        if (state.activeTool == ActiveTool.SELECT_QUICK || state.activeTool == ActiveTool.SELECT_BRUSH_ADD) {
            lastAddTool = state.activeTool
        }
    }

    val (toolIcon, toolLabel) = when {
        state.quickMaskMode -> Icons.Default.Masks to "Hızlı Maske"
        state.activeTool == ActiveTool.SELECT_BRUSH_ADD -> Icons.Default.AddCircleOutline to "Seçim Fırçası"
        state.activeTool == ActiveTool.SELECT_BRUSH_SUB -> Icons.Default.RemoveCircleOutline to "Seçimden Sil"
        state.activeTool == ActiveTool.SELECT_WAND -> Icons.Default.AutoAwesome to "Sihirli Değnek"
        state.activeTool == ActiveTool.SELECT_RECT -> Icons.Default.CropSquare to (if (state.selectEllipse) "Elips Seçim" else "Kutu Seçim")
        state.activeTool == ActiveTool.SELECT_LASSO -> Icons.Default.Gesture to "Kement"
        state.activeTool == ActiveTool.SELECT_MAGNETIC_LASSO -> Icons.Default.Timeline to "Manyetik"
        state.activeTool == ActiveTool.SELECT_OBJECT -> Icons.Default.CenterFocusWeak to "Nesne Seçimi"
        else -> Icons.Default.AutoFixHigh to "Hızlı Seçim"
    }

    val isSubMode = when {
        state.quickMaskMode -> state.colorHex.equals("#000000", ignoreCase = true)
        state.activeTool == ActiveTool.SELECT_BRUSH_SUB -> true
        else -> false
    }
    val hasSelection = state.selectionBounds != null

    // Fixed 4-Slot Zero-Scroll Select Bar (matches Draw & Retouch ergonomics)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        IconButton(onClick = onClose, modifier = Modifier.size(44.dp)) {
            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Geri", tint = Color.White, modifier = Modifier.size(20.dp))
        }

        // Context Quick Toggle: Kutu <-> Elips OR Ekle+ <-> Sil-
        val toggleActive = if (state.activeTool == ActiveTool.SELECT_RECT) state.selectEllipse else isSubMode
        val toggleIcon = when {
            state.activeTool == ActiveTool.SELECT_RECT -> if (state.selectEllipse) Icons.Default.RadioButtonUnchecked else Icons.Default.CropSquare
            isSubMode -> Icons.Default.RemoveCircleOutline
            else -> Icons.Default.AddCircleOutline
        }
        val toggleLabel = when {
            state.activeTool == ActiveTool.SELECT_RECT -> if (state.selectEllipse) "Elips" else "Kutu"
            isSubMode -> "Sil -"
            else -> "Ekle +"
        }
        Surface(
            shape = RoundedCornerShape(14.dp),
            color = if (toggleActive) StudioV2Colors.AmberSoft else Color(0xFF1F222C),
            border = androidx.compose.foundation.BorderStroke(1.dp, if (toggleActive) StudioV2Colors.Amber else Color(0xFF333848)),
            modifier = Modifier
                .height(36.dp)
                .clickable {
                    when {
                        state.quickMaskMode -> {
                            val nextHex = if (isSubMode) "#FFFFFF" else "#000000"
                            vm.updateBrush(colorHex = nextHex)
                            vm.setTool(ActiveTool.BRUSH)
                        }
                        state.activeTool == ActiveTool.SELECT_RECT -> vm.toggleSelectEllipse()
                        isSubMode -> vm.setTool(lastAddTool)
                        else -> vm.setTool(ActiveTool.SELECT_BRUSH_SUB)
                    }
                }
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Icon(toggleIcon, contentDescription = null, tint = if (toggleActive) StudioV2Colors.Amber else Color(0xFFD5D9E4), modifier = Modifier.size(15.dp))
                Text(toggleLabel, color = Color.White, fontSize = 11.5.sp, fontWeight = FontWeight.Medium, maxLines = 1)
            }
        }

        // Center Active Selection Tool Capsule — opens Seç & Maske 2-column grid
        Surface(
            shape = RoundedCornerShape(14.dp),
            color = Color(0xFF232734),
            border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.Amber.copy(alpha = 0.65f)),
            modifier = Modifier
                .weight(1f)
                .height(36.dp)
                .clickable { onOpenToolPicker() }
        ) {
            Row(
                modifier = Modifier.fillMaxSize().padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center
            ) {
                Icon(toolIcon, contentDescription = null, tint = StudioV2Colors.Amber, modifier = Modifier.size(15.dp))
                Spacer(Modifier.width(6.dp))
                Text(toolLabel, color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Spacer(Modifier.width(3.dp))
                Icon(Icons.Default.KeyboardArrowUp, contentDescription = null, tint = Color(0xFF9CA3AF), modifier = Modifier.size(16.dp))
            }
        }

        // Right Slot: Selection Actions Popover (when selection exists) OR Quick Mask toggle
        if (hasSelection) {
            Surface(
                shape = RoundedCornerShape(14.dp),
                color = StudioV2Colors.AmberSoft,
                border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.Amber),
                modifier = Modifier
                    .height(36.dp)
                    .clickable { showActionsSheet = true }
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Icon(Icons.Default.Bolt, contentDescription = "Seçim İşlemleri", tint = StudioV2Colors.Amber, modifier = Modifier.size(15.dp))
                    Text("İşlemler", color = Color.White, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                }
            }
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = Color(0xFF1F222C),
                    border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xFF333848)),
                    modifier = Modifier
                        .heightIn(min = 44.dp)
                        .clickable { vm.reselectPro() }
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(3.dp)
                    ) {
                        Icon(Icons.Default.Replay, contentDescription = "Son Seçimi Geri Getir", tint = StudioV2Colors.Amber, modifier = Modifier.size(14.dp))
                        Text("Son Seçim", color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1)
                    }
                }
                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = if (state.quickMaskMode) StudioV2Colors.AmberSoft else Color(0xFF1F222C),
                    border = androidx.compose.foundation.BorderStroke(1.dp, if (state.quickMaskMode) StudioV2Colors.Amber else Color(0xFF333848)),
                    modifier = Modifier
                        .heightIn(min = 44.dp)
                        .clickable { vm.toggleQuickMaskMode() }
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(Icons.Default.Masks, contentDescription = "Hızlı Maske", tint = if (state.quickMaskMode) StudioV2Colors.Amber else Color(0xFFD5D9E4), modifier = Modifier.size(15.dp))
                        Text("Maske", color = Color.White, fontSize = 11.5.sp, fontWeight = FontWeight.Medium, maxLines = 1)
                    }
                }
            }
        }
    }

    if (showActionsSheet && hasSelection) {
        AlertDialog(
            onDismissRequest = { showActionsSheet = false },
            containerColor = Color(0xFF181B24),
            shape = RoundedCornerShape(20.dp),
            title = {
                Text("Seçim İşlemleri", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
            },
            text = {
                Column(
                    modifier = Modifier.verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        SelectActionTile(Icons.Default.Masks, "Maskele", Modifier.weight(1f)) {
                            showActionsSheet = false; vm.revealSelectionMask()
                        }
                        SelectActionTile(Icons.Default.ContentCopy, "Katmana Kopyala", Modifier.weight(1f)) {
                            showActionsSheet = false; vm.layerViaCopy()
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        SelectActionTile(Icons.Default.ContentCut, "Katmana Kes", Modifier.weight(1f)) {
                            showActionsSheet = false; vm.layerViaCutPro()
                        }
                        SelectActionTile(Icons.Default.Layers, "Birleştirip Kopyala", Modifier.weight(1f)) {
                            showActionsSheet = false; vm.copyMergedToNewLayerPro()
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        SelectActionTile(Icons.Default.WbSunny, "Işıklılığı Seç", Modifier.weight(1f)) {
                            showActionsSheet = false; vm.loadLuminositySelectionPro()
                        }
                        SelectActionTile(Icons.Default.Brush, "Fırça / İmza Yap", Modifier.weight(1f)) {
                            showActionsSheet = false
                            vm.defineBrushFromSelectionPro(vm.nextUniqueStampBrushName()) {
                                onBrushDefined()
                                vm.setTool(ActiveTool.BRUSH)
                            }
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        SelectActionTile(Icons.Default.AutoAwesome, "Seç ve Maskele", Modifier.weight(1f)) {
                            showActionsSheet = false; onOpenRefineEdge()
                        }
                        SelectActionTile(Icons.Default.Transform, "Seçimi Dönüştür", Modifier.weight(1f)) {
                            showActionsSheet = false; onOpenTransformSelection()
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        SelectActionTile(Icons.Default.Tune, "Kenar Değiştir", Modifier.weight(1f)) {
                            showActionsSheet = false; onOpenSelectModify()
                        }
                        SelectActionTile(Icons.Default.FlipToBack, "Ters Çevir", Modifier.weight(1f)) {
                            showActionsSheet = false; vm.selectInverse()
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        SelectActionTile(Icons.Default.AutoFixHigh, "İçerik Dolgu", Modifier.weight(1f)) {
                            showActionsSheet = false; onOpenContentAwareFill()
                        }
                        SelectActionTile(Icons.Default.OpenWith, "Akıllı Taşı", Modifier.weight(1f)) {
                            showActionsSheet = false; onOpenContentAwareMove()
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        SelectActionTile(Icons.Default.CleaningServices, "Hızlı Sil", Modifier.weight(1f)) {
                            showActionsSheet = false; vm.contentAwareRemove()
                        }
                        SelectActionTile(Icons.Default.DeleteSweep, "Pikselleri Sil", Modifier.weight(1f), accent = Color(0xFFFF6B6B)) {
                            showActionsSheet = false; vm.clearSelection()
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showActionsSheet = false }) {
                    Text("Kapat", color = Color(0xFFB4BCCE))
                }
            },
            dismissButton = {
                TextButton(onClick = { showActionsSheet = false; vm.deselect() }) {
                    Text("Seçimi Bırak", color = StudioV2Colors.Amber, fontWeight = FontWeight.SemiBold)
                }
            }
        )
    }
}

@Composable
internal fun SelectActionTile(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    modifier: Modifier = Modifier,
    accent: Color = StudioV2Colors.Amber,
    onClick: () -> Unit
) {
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = Color(0xFF232734),
        border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xFF333848)),
        modifier = modifier
            .height(44.dp)
            .clickable(onClick = onClick)
    ) {
        Row(
            modifier = Modifier.fillMaxSize().padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Icon(icon, contentDescription = null, tint = accent, modifier = Modifier.size(16.dp))
            Text(label, color = Color.White, fontSize = 11.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
internal fun BlendIfPanel(
    layerName: String,
    thisBlack: Float, onThisBlack: (Float) -> Unit,
    thisWhite: Float, onThisWhite: (Float) -> Unit,
    underBlack: Float, onUnderBlack: (Float) -> Unit,
    underWhite: Float, onUnderWhite: (Float) -> Unit,
    feather: Float, onFeather: (Float) -> Unit,
    onReset: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(
        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        BottomEditorHeader(
            title = "Ton Karışımı (Blend If): $layerName",
            subtitle = "Karanlık veya aydınlık tonları yumuşakça harmanla",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = onApply
        )
        CompactSliderRow("Bu Katman Koyu", "${thisBlack.roundToInt()}", thisBlack, 0f..250f, defaultValue = 0f, onChange = onThisBlack)
        CompactSliderRow("Bu Katman Açık", "${thisWhite.roundToInt()}", thisWhite, 5f..255f, defaultValue = 255f, onChange = onThisWhite)
        CompactSliderRow("Alt Katman Koyu", "${underBlack.roundToInt()}", underBlack, 0f..250f, defaultValue = 0f, onChange = onUnderBlack)
        CompactSliderRow("Alt Katman Açık", "${underWhite.roundToInt()}", underWhite, 5f..255f, defaultValue = 255f, onChange = onUnderWhite)
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Box(modifier = Modifier.weight(1f)) {
                CompactSliderRow("Yumuşatma", "${feather.roundToInt()}", feather, 0f..80f, defaultValue = 20f, onChange = onFeather)
            }
            TextButton(onClick = onReset) {
                Text("Sıfırla", fontSize = 11.sp, color = Color(0xFFFF8A80))
            }
        }
    }
}
