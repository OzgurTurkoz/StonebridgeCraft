package com.kastamonushop.app

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.bendPathSegmentPro
import com.kastamonushop.app.viewmodel.clearClippingPathPro
import com.kastamonushop.app.viewmodel.deletePathPro
import com.kastamonushop.app.viewmodel.deletePathSegmentPro
import com.kastamonushop.app.viewmodel.editShapePro
import com.kastamonushop.app.viewmodel.exportPathsToIllustratorToUri
import com.kastamonushop.app.viewmodel.exportSmartObjectSvgToUri
import com.kastamonushop.app.viewmodel.fillPathPro
import com.kastamonushop.app.viewmodel.getShapeInfoPro
import com.kastamonushop.app.viewmodel.mergePathShapeComponentsPro
import com.kastamonushop.app.viewmodel.newGuidesFromShapePro
import com.kastamonushop.app.viewmodel.pathStyleClipboardPro
import com.kastamonushop.app.viewmodel.pathToShapePro
import com.kastamonushop.app.viewmodel.rasterizeShapeLayerPro
import com.kastamonushop.app.viewmodel.renamePathPro
import com.kastamonushop.app.viewmodel.setClippingPathPro
import com.kastamonushop.app.viewmodel.setPathOperationPro
import com.kastamonushop.app.viewmodel.strokePathPro
import com.kastamonushop.app.viewmodel.transformPathPro
import com.kastamonushop.app.viewmodel.updateSmartObjectSvgFromUri
import org.json.JSONObject
import kotlin.math.roundToInt

private val VECTOR_PRO_TABS = listOf("Canlı Şekil", "Yol & Segment", "Stil & Kırpma", "SVG / AI")
private val VECTOR_COLOR_SWATCHES = listOf("#38BDF8", "#F43F5E", "#10B981", "#F59E0B", "#FFFFFF", "#111827")
private val PATH_BOOL_OPS = listOf(
    "combine" to "Birleştir",
    "subtract" to "Çıkar",
    "intersect" to "Kesişim",
    "exclude" to "Hariç Tut"
)

@Composable
internal fun VectorShapePathProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    onClose: () -> Unit
) {
    var selectedTab by remember { mutableIntStateOf(0) }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Vektör & Yol Pro",
            subtitle = "Canlı şekil · Segment · Kırpma · SVG/AI",
            applyLabel = "Kapat",
            onClose = onClose,
            onApply = onClose
        )
        TabRow(selectedTabIndex = selectedTab, containerColor = Color(0xFF1A1E28)) {
            VECTOR_PRO_TABS.forEachIndexed { idx, label ->
                Tab(
                    selected = selectedTab == idx,
                    onClick = { selectedTab = idx },
                    modifier = Modifier.heightIn(min = 44.dp),
                    text = { Text(label, fontSize = 10.sp, maxLines = 1) }
                )
            }
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 260.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            when (selectedTab) {
                0 -> VectorLiveShapeTab(vm = vm, activeLayerId = state.docInfo?.activeLayerId)
                1 -> VectorPathSegmentTab(vm = vm)
                2 -> VectorStyleClippingTab(vm = vm, activeLayerId = state.docInfo?.activeLayerId)
                else -> VectorSvgAiTab(vm = vm, activeLayerId = state.docInfo?.activeLayerId)
            }
        }
    }
}

@Composable
private fun VectorLiveShapeTab(
    vm: EditorViewModel,
    activeLayerId: ULong?
) {
    var fillHex by remember { mutableStateOf("#38BDF8") }
    var strokeHex by remember { mutableStateOf("#FFFFFF") }
    var strokeWidth by remember { mutableFloatStateOf(3f) }
    var cornerRadius by remember { mutableFloatStateOf(0f) }
    var shapeSummary by remember { mutableStateOf("Aktif şekil katmanı bekleniyor") }

    LaunchedEffect(activeLayerId) {
        vm.getShapeInfoPro(activeLayerId) { raw ->
            runCatching {
                val obj = JSONObject(raw)
                val kind = obj.optString("kind", "şekil")
                val name = obj.optString("name", "Şekil")
                shapeSummary = "$name (${localizeShapeKindTr(kind)})"
                val f = obj.optString("fill", "")
                if (f.startsWith("#")) fillHex = f
                obj.optJSONObject("stroke")?.let { st ->
                    val sc = st.optString("color", "")
                    if (sc.startsWith("#")) strokeHex = sc
                    strokeWidth = st.optDouble("width", strokeWidth.toDouble()).toFloat().coerceIn(0f, 100f)
                }
            }.onFailure { shapeSummary = "Şekil bilgisi okunamadı" }
        }
    }

    Text(shapeSummary, color = Color(0xFF9AA4BD), fontSize = 11.sp)
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text("Dolgu Rengi ($fillHex)", color = Color(0xFFD0D6E6), fontSize = 11.sp)
        Box(
            modifier = Modifier
                .size(18.dp)
                .clip(CircleShape)
                .background(parseSafeColorHex(fillHex, Color.White))
                .border(1.dp, Color(0x88FFFFFF), CircleShape)
        )
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        RainbowColorWheelTrigger(
            currentHex = fillHex,
            sizeDp = 28.dp,
            onPickHex = { fillHex = it }
        )
        VECTOR_COLOR_SWATCHES.forEach { hex ->
            val isSel = fillHex.equals(hex, true)
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .clickable { fillHex = hex },
                contentAlignment = Alignment.Center
            ) {
                Box(
                    modifier = Modifier
                        .size(22.dp)
                        .clip(CircleShape)
                        .background(parseSafeColorHex(hex, Color.White))
                        .border(
                            width = if (isSel) 2.5.dp else 1.dp,
                            color = if (isSel) StudioDesignTokens.Accent else Color(0x66FFFFFF),
                            shape = CircleShape
                        )
                )
            }
        }
    }
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text("Kontur Rengi ($strokeHex)", color = Color(0xFFD0D6E6), fontSize = 11.sp)
        Box(
            modifier = Modifier
                .size(18.dp)
                .clip(CircleShape)
                .background(parseSafeColorHex(strokeHex, Color.Black))
                .border(1.dp, Color(0x88FFFFFF), CircleShape)
        )
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        RainbowColorWheelTrigger(
            currentHex = strokeHex,
            sizeDp = 28.dp,
            onPickHex = { strokeHex = it }
        )
        VECTOR_COLOR_SWATCHES.forEach { hex ->
            val isSel = strokeHex.equals(hex, true)
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .clickable { strokeHex = hex },
                contentAlignment = Alignment.Center
            ) {
                Box(
                    modifier = Modifier
                        .size(22.dp)
                        .clip(CircleShape)
                        .background(parseSafeColorHex(hex, Color.Black))
                        .border(
                            width = if (isSel) 2.5.dp else 1.dp,
                            color = if (isSel) StudioDesignTokens.Accent else Color(0x66FFFFFF),
                            shape = CircleShape
                        )
                )
            }
        }
    }
    CompactSliderRow("Kontur Kalınlığı", "${strokeWidth.roundToInt()}px", strokeWidth, 0f..64f, 3f) { strokeWidth = it }
    CompactSliderRow("Köşe Yuvarlaklığı", "${cornerRadius.roundToInt()}px", cornerRadius, 0f..120f, 0f) { cornerRadius = it }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Button(
            onClick = {
                val payload = JSONObject().apply {
                    put("fill", fillHex)
                    if (cornerRadius > 0f) put("cornerRadius", cornerRadius.toDouble())
                    if (strokeWidth > 0f) {
                        put("stroke", JSONObject().put("color", strokeHex).put("width", strokeWidth.toDouble()))
                    } else {
                        put("stroke", JSONObject().put("width", 0.0))
                    }
                }
                vm.editShapePro(activeLayerId, payload.toString())
            },
            modifier = Modifier
                .weight(1f)
                .heightIn(min = 44.dp)
        ) { Text("Şekli Güncelle", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) }
        OutlinedButton(
            onClick = { vm.newGuidesFromShapePro(activeLayerId) },
            modifier = Modifier.heightIn(min = 44.dp)
        ) { Text("Kılavuz", fontSize = 11.sp) }
        OutlinedButton(
            onClick = { vm.rasterizeShapeLayerPro(activeLayerId) },
            modifier = Modifier.heightIn(min = 44.dp)
        ) { Text("Rastelleştir", fontSize = 11.sp) }
    }
}

@Composable
private fun VectorPathSegmentTab(vm: EditorViewModel) {
    var pathName by remember { mutableStateOf("") }
    var newPathName by remember { mutableStateOf("") }
    var bendT by remember { mutableFloatStateOf(0.5f) }
    var bendDx by remember { mutableFloatStateOf(16f) }
    var bendDy by remember { mutableFloatStateOf(-16f) }
    var scalePct by remember { mutableFloatStateOf(100f) }
    var angleDeg by remember { mutableFloatStateOf(0f) }
    var selectedOp by remember { mutableStateOf("combine") }
    var boolSubpathIdx by remember { mutableIntStateOf(1) }

    OutlinedTextField(
        value = pathName,
        onValueChange = { pathName = it },
        label = { Text("Yol Adı (boşsa çalışma yolu)", fontSize = 11.sp) },
        singleLine = true,
        modifier = Modifier.fillMaxWidth()
    )
    CompactSliderRow("Bükme Noktası (t)", "${(bendT * 100f).roundToInt()}%", bendT, 0.05f..0.95f, 0.5f) { bendT = it }
    CompactSliderRow("Yatay Bükme (dX)", "${bendDx.roundToInt()}px", bendDx, -200f..200f, 0f) { bendDx = it }
    CompactSliderRow("Dikey Bükme (dY)", "${bendDy.roundToInt()}px", bendDy, -200f..200f, 0f) { bendDy = it }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Button(
            onClick = { vm.bendPathSegmentPro(pathName, 0u, 0u, bendT.toDouble(), bendDx.toDouble(), bendDy.toDouble()) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Segmenti Bük", fontSize = 11.sp) }
        OutlinedButton(
            onClick = { vm.deletePathSegmentPro(pathName, 0u, 0u) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Segmenti Sil", fontSize = 11.sp) }
    }
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        PATH_BOOL_OPS.forEach { (opId, label) ->
            ProPill(selected = selectedOp == opId, onClick = { selectedOp = opId }, label = { Text(label, fontSize = 10.sp) }, modifier = Modifier.heightIn(min = 44.dp))
        }
    }
    CompactSliderRow("Alt Yol İndeksi", "#$boolSubpathIdx", boolSubpathIdx.toFloat(), 1f..8f, 1f) {
        boolSubpathIdx = it.roundToInt().coerceAtLeast(1)
    }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        OutlinedButton(
            onClick = { vm.setPathOperationPro(pathName, listOf(boolSubpathIdx.toUInt()), selectedOp) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Boolean Uygula", fontSize = 10.sp) }
        OutlinedButton(
            onClick = { vm.mergePathShapeComponentsPro(pathName, 0.5) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Bileşen Birleştir", fontSize = 10.sp) }
    }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        OutlinedButton(
            onClick = { vm.pathToShapePro(pathName, "#38BDF8", "#FFFFFF", 2.0, null) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Şekle Çevir", fontSize = 10.sp) }
        OutlinedButton(
            onClick = { vm.fillPathPro(pathName, "#38BDF8", 100.0, "Normal", 0.0, true) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Doldur", fontSize = 10.sp) }
        OutlinedButton(
            onClick = { vm.strokePathPro(pathName, "brush", 6.0, 0.9, 100.0, "#FFFFFF", false) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Kontur", fontSize = 10.sp) }
    }
    CompactSliderRow("Ölçek", "%${scalePct.roundToInt()}", scalePct, 10f..300f, 100f) { scalePct = it }
    CompactSliderRow("Açı", "${angleDeg.roundToInt()}°", angleDeg, -180f..180f, 0f) { angleDeg = it }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Button(
            onClick = {
                val sc = (scalePct / 100f).toDouble()
                vm.transformPathPro(pathName, 0.0, 0.0, sc, sc, angleDeg.toDouble())
            },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Yolu Dönüştür", fontSize = 11.sp) }
        OutlinedButton(
            onClick = { vm.deletePathPro(pathName) },
            modifier = Modifier.heightIn(min = 44.dp)
        ) { Text("Yolu Sil", fontSize = 11.sp) }
    }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        OutlinedTextField(
            value = newPathName,
            onValueChange = { newPathName = it },
            label = { Text("Yeni Yol Adı", fontSize = 10.sp) },
            singleLine = true,
            modifier = Modifier.weight(1f)
        )
        OutlinedButton(
            onClick = {
                if (newPathName.isNotBlank()) {
                    vm.renamePathPro(pathName, newPathName.trim()) { pathName = newPathName.trim() }
                }
            },
            modifier = Modifier.heightIn(min = 44.dp)
        ) { Text("Adlandır", fontSize = 11.sp) }
    }
}

@Composable
private fun VectorStyleClippingTab(
    vm: EditorViewModel,
    activeLayerId: ULong?
) {
    var clipPathName by remember { mutableStateOf("") }
    var flatness by remember { mutableFloatStateOf(0.2f) }

    Text("Şekil Stili Panosu", color = Color(0xFFD0D6E6), fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        OutlinedButton(
            onClick = { vm.pathStyleClipboardPro("copyFill", activeLayerId) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Dolguyu Kopyala", fontSize = 10.sp) }
        Button(
            onClick = { vm.pathStyleClipboardPro("pasteFill", activeLayerId) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Dolguyu Yapıştır", fontSize = 10.sp) }
    }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        OutlinedButton(
            onClick = { vm.pathStyleClipboardPro("copyStroke", activeLayerId) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Konturu Kopyala", fontSize = 10.sp) }
        Button(
            onClick = { vm.pathStyleClipboardPro("pasteStroke", activeLayerId) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Konturu Yapıştır", fontSize = 10.sp) }
    }
    Text("Kırpma Yolu", color = Color(0xFFD0D6E6), fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
    OutlinedTextField(
        value = clipPathName,
        onValueChange = { clipPathName = it },
        label = { Text("Kayıtlı Yol Adı", fontSize = 11.sp) },
        singleLine = true,
        modifier = Modifier.fillMaxWidth()
    )
    CompactSliderRow("Düzlük", "${(flatness * 10f).roundToInt() / 10f}", flatness, 0f..100f, 0.2f) { flatness = it }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Button(
            onClick = { vm.setClippingPathPro(clipPathName, flatness.toDouble()) },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Kırpma Yolu Ayarla", fontSize = 11.sp) }
        OutlinedButton(
            onClick = { vm.clearClippingPathPro() },
            modifier = Modifier.heightIn(min = 44.dp)
        ) { Text("Temizle", fontSize = 11.sp) }
    }
}

@Composable
private fun VectorSvgAiTab(
    vm: EditorViewModel,
    activeLayerId: ULong?
) {
    val context = LocalContext.current
    val exportSvgLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("image/svg+xml")
    ) { uri ->
        if (uri != null) vm.exportSmartObjectSvgToUri(context, uri, activeLayerId)
    }
    val importSvgLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) vm.updateSmartObjectSvgFromUri(context, uri, activeLayerId)
    }
    val exportAiLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/postscript")
    ) { uri ->
        if (uri != null) vm.exportPathsToIllustratorToUri(context, uri, "all")
    }

    Text(
        "Akıllı Nesne gömülü SVG dosyalarını dışa aktarabilir, düzenleyip geri yükleyebilir veya tüm belge yollarını Illustrator (.ai) formatında kaydedebilirsiniz.",
        color = Color(0xFF9AA4BD),
        fontSize = 11.sp
    )
    Button(
        onClick = { exportSvgLauncher.launch("StonebridgeCraft_akilli_nesne.svg") },
        modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp)
    ) { Text("Akıllı Nesne SVG Dışa Aktar", fontSize = 12.sp, fontWeight = FontWeight.SemiBold) }
    OutlinedButton(
        onClick = { importSvgLauncher.launch(arrayOf("image/svg+xml", "*/*")) },
        modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp)
    ) { Text("Gömülü SVG Güncelle (.svg Seç)", fontSize = 12.sp) }
    Button(
        onClick = { exportAiLauncher.launch("StonebridgeCraft_yollar.ai") },
        modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp)
    ) { Text("Yolları Illustrator (.ai) Dışa Aktar", fontSize = 12.sp, fontWeight = FontWeight.SemiBold) }
}
