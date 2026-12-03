package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
import kotlin.math.roundToInt

// =========================================================================
// 1. PHOTOCRAFT ACTIONS & .ATN MACRO RECORDER PRO PANEL (v2.9.26)
// =========================================================================
@Composable
internal fun ActionsRecorderProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onImportAtn: () -> Unit,
    onExportAtn: (String) -> Unit,
    onClose: () -> Unit
) {
    var actions by remember { mutableStateOf<List<ActionItemUi>>(emptyList()) }
    var sets by remember { mutableStateOf<List<String>>(emptyList()) }
    var selectedSet by remember { mutableStateOf("") }
    var allowToolRec by remember { mutableStateOf(false) }
    var singleHistoryState by remember { mutableStateOf(true) }
    var newActionName by remember { mutableStateOf("") }
    var newSetName by remember { mutableStateOf("") }
    var showNewSetRow by remember { mutableStateOf(false) }
    var expandedAction by remember { mutableStateOf<String?>(null) }
    var expandedSteps by remember { mutableStateOf<List<ActionStepUi>>(emptyList()) }
    var renameTarget by remember { mutableStateOf<String?>(null) }
    var renameInput by remember { mutableStateOf("") }

    fun reload() {
        vm.actionsListAsync { acts, setList, rec, toolRec ->
            actions = acts.map { ActionItemUi(it.first, it.second, it.third) }
            sets = setList
            s.actionsRecordingName = rec
            allowToolRec = toolRec
            if (selectedSet.isNotEmpty() && selectedSet !in setList) selectedSet = ""
            expandedAction?.let { ex ->
                if (acts.any { it.first == ex }) {
                    vm.actionsGetStepsAsync(ex) { st ->
                        expandedSteps = st.map { ActionStepUi(it.first, it.second, it.third) }
                    }
                } else {
                    expandedAction = null
                    expandedSteps = emptyList()
                }
            }
        }
    }

    LaunchedEffect(s.actionsRefreshTick) { reload() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 280.dp)
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Makro & Eylem Kaydedici (.atn)",
            subtitle = if (s.actionsRecordingName != null) "KAYITTA: ${s.actionsRecordingName}" else "İşlemlerini kaydet, tek dokunuşla oynat, .atn paylaş",
            applyLabel = null,
            onClose = onClose,
            onApply = null
        )

        // Record / Stop & ATN Import/Export Row
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (s.actionsRecordingName == null) {
                ProPill(
                    selected = true,
                    onClick = {
                        vm.actionsRecordStartPro(newActionName.trim(), selectedSet, allowToolRec) { recName ->
                            s.actionsRecordingName = recName
                            newActionName = ""
                            s.actionsRefreshTick++
                        }
                    },
                    label = { Text("● Kayıt Başlat", fontSize = 10.5.sp, fontWeight = FontWeight.Bold) }
                )
            } else {
                ProPill(
                    selected = true,
                    onClick = {
                        vm.actionsRecordStopPro {
                            s.actionsRecordingName = null
                            s.actionsRefreshTick++
                        }
                    },
                    label = { Text("■ Kaydı Durdur", fontSize = 10.5.sp, fontWeight = FontWeight.Bold, color = Color(0xFFFF8A8A)) }
                )
            }
            ProPill(
                selected = false,
                onClick = onImportAtn,
                label = { Text(".atn Yükle", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { onExportAtn(selectedSet) },
                label = { Text(".atn Dışa Aktar", fontSize = 10.sp) }
            )
            ProPill(
                selected = showNewSetRow,
                onClick = { showNewSetRow = !showNewSetRow },
                label = { Text("+ Klasör", fontSize = 10.sp) }
            )
        }

        // Recording options + Name input
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            OutlinedTextField(
                value = newActionName,
                onValueChange = { newActionName = it.take(32) },
                label = { Text("Yeni eylem adı", fontSize = 10.sp) },
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
            ProPill(
                selected = allowToolRec,
                onClick = { allowToolRec = !allowToolRec },
                label = { Text("Fırça Kaydı", fontSize = 9.5.sp) }
            )
            ProPill(
                selected = singleHistoryState,
                onClick = { singleHistoryState = !singleHistoryState },
                label = { Text("Tek Undo", fontSize = 9.5.sp) }
            )
        }

        if (showNewSetRow) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = newSetName,
                    onValueChange = { newSetName = it.take(28) },
                    label = { Text("Yeni klasör (set) adı", fontSize = 10.sp) },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                Button(
                    onClick = {
                        vm.actionsNewSetPro(newSetName) {
                            newSetName = ""
                            showNewSetRow = false
                            s.actionsRefreshTick++
                        }
                    },
                    modifier = Modifier.heightIn(min = 44.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = StudioDesignTokens.Accent, contentColor = Color(0xFF111215))
                ) {
                    Text("Ekle", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                }
            }
        }

        // Set filter chips
        if (sets.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                ProPill(selected = selectedSet.isEmpty(), onClick = { selectedSet = "" }, label = { Text("Tümü (${actions.size})", fontSize = 10.sp) })
                sets.forEach { st ->
                    ProPill(selected = selectedSet == st, onClick = { selectedSet = st }, label = { Text(st, fontSize = 10.sp) })
                }
            }
        }

        // Rename inline row
        val ren = renameTarget
        if (ren != null) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = renameInput,
                    onValueChange = { renameInput = it.take(32) },
                    label = { Text("'$ren' yeni adı", fontSize = 10.sp) },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                Button(
                    onClick = {
                        vm.actionsRenamePro(ren, renameInput) {
                            renameTarget = null
                            s.actionsRefreshTick++
                        }
                    },
                    modifier = Modifier.heightIn(min = 44.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = StudioDesignTokens.Accent, contentColor = Color(0xFF111215))
                ) {
                    Text("Kaydet", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                }
                IconButton(onClick = { renameTarget = null }, modifier = Modifier.size(44.dp)) {
                    Icon(Icons.Default.Close, contentDescription = "İptal", tint = StudioDesignTokens.TextMuted)
                }
            }
        }

        // Action list
        val visibleActions = remember(actions, selectedSet) {
            if (selectedSet.isEmpty()) actions else actions.filter { it.set == selectedSet }
        }
        if (visibleActions.isEmpty()) {
            Text(
                "Henüz eylem yok. '● Kayıt Başlat' ile kendi makronu oluşturabilir veya '.atn Yükle' ile Photoshop eylemi ekleyebilirsin.",
                color = StudioDesignTokens.TextMuted,
                fontSize = 11.sp
            )
        } else {
            visibleActions.forEach { act ->
                val isExp = expandedAction == act.name
                Surface(
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                    color = StudioDesignTokens.Surface2,
                    border = BorderStroke(1.dp, if (isExp) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            IconButton(
                                onClick = { vm.actionsPlayPro(act.name, 0, singleHistoryState) },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(Icons.Default.PlayArrow, contentDescription = "Oynat", tint = StudioDesignTokens.Accent)
                            }
                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .clickable {
                                        if (isExp) {
                                            expandedAction = null
                                            expandedSteps = emptyList()
                                        } else {
                                            expandedAction = act.name
                                            vm.actionsGetStepsAsync(act.name) { st ->
                                                expandedSteps = st.map { ActionStepUi(it.first, it.second, it.third) }
                                            }
                                        }
                                    }
                            ) {
                                Text(act.name, color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text("${act.steps} adım${act.set?.let { " · $it" } ?: ""}", color = StudioDesignTokens.TextMuted, fontSize = 10.sp)
                            }
                            IconButton(
                                onClick = { vm.actionsDuplicatePro(act.name) { s.actionsRefreshTick++ } },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(Icons.Default.ContentCopy, contentDescription = "Kopyala", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(18.dp))
                            }
                            IconButton(
                                onClick = { renameTarget = act.name; renameInput = act.name },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(Icons.Default.Edit, contentDescription = "Yeniden Adlandır", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(18.dp))
                            }
                            IconButton(
                                onClick = { vm.actionsDeletePro(act.name, -1) { s.actionsRefreshTick++ } },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(Icons.Default.Delete, contentDescription = "Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(18.dp))
                            }
                        }

                        if (isExp && expandedSteps.isNotEmpty()) {
                            HorizontalDivider(color = StudioDesignTokens.HairlineBorder)
                            expandedSteps.forEach { st ->
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(start = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    IconButton(
                                        onClick = {
                                            vm.actionsToggleStepPro(act.name, st.index) {
                                                vm.actionsGetStepsAsync(act.name) { list ->
                                                    expandedSteps = list.map { ActionStepUi(it.first, it.second, it.third) }
                                                }
                                            }
                                        },
                                        modifier = Modifier.size(44.dp)
                                    ) {
                                        Icon(
                                            if (st.enabled) Icons.Default.CheckCircle else Icons.Default.RadioButtonUnchecked,
                                            contentDescription = "Adım Aç/Kapat",
                                            tint = if (st.enabled) StudioDesignTokens.Accent else StudioDesignTokens.TextMuted,
                                            modifier = Modifier.size(18.dp)
                                        )
                                    }
                                    Text(
                                        "${st.index + 1}. ${st.id}",
                                        color = if (st.enabled) StudioDesignTokens.TextPrimary else StudioDesignTokens.TextMuted,
                                        fontSize = 11.sp,
                                        modifier = Modifier.weight(1f),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                    IconButton(
                                        onClick = { vm.actionsPlayPro(act.name, st.index, singleHistoryState) },
                                        modifier = Modifier.size(44.dp)
                                    ) {
                                        Icon(Icons.Default.SkipNext, contentDescription = "Buradan Oynat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(18.dp))
                                    }
                                    IconButton(
                                        onClick = {
                                            vm.actionsDeletePro(act.name, st.index) {
                                                s.actionsRefreshTick++
                                            }
                                        },
                                        modifier = Modifier.size(44.dp)
                                    ) {
                                        Icon(Icons.Default.Close, contentDescription = "Adımı Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(16.dp))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// =========================================================================
// 2. OFFLINE AI FACE DETECTION & PORTRAIT SUITE (image.detectFaces)
// =========================================================================
@Composable
internal fun FacePortraitProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    LaunchedEffect(Unit) {
        if (s.detectedFaces.isEmpty()) {
            vm.detectFacesAsync(s.faceMinScore, s.faceSampleAllLayers) { faces ->
                s.detectedFaces = faces
                s.selectedFaceIdx = 0
            }
        }
    }

    val safeFaceIdx = s.selectedFaceIdx.coerceIn(0, (s.detectedFaces.size - 1).coerceAtLeast(0))
    val activeFace = s.detectedFaces.getOrNull(safeFaceIdx)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 280.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Yüz Portre AI (${s.detectedFaces.size} Yüz)",
            subtitle = "Çevrimdışı YuNet 5-nokta algılama · Göz/ağız korumalı rötuş",
            applyLabel = if (activeFace != null) "Uygula" else null,
            onClose = onClose,
            onApply = if (activeFace != null) {
                {
                    vm.applyFacePortraitPro(
                        face = activeFace,
                        skinSmooth = s.faceSkinSmooth,
                        eyeBright = s.faceEyeBright,
                        teethWhiten = s.faceTeethWhiten,
                        faceLight = s.faceLight
                    )
                }
            } else null
        )

        // Detection controls: Scan + Confidence threshold + Sample All Layers
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = true,
                onClick = {
                    vm.detectFacesAsync(s.faceMinScore, s.faceSampleAllLayers) { faces ->
                        s.detectedFaces = faces
                        s.selectedFaceIdx = 0
                    }
                },
                label = { Text("Yüzleri Tara", fontSize = 10.5.sp, fontWeight = FontWeight.Bold) }
            )
            listOf(0.30f to "Eşik %30", 0.50f to "Eşik %50", 0.70f to "Eşik %70").forEach { (thr, lbl) ->
                ProPill(
                    selected = kotlin.math.abs(s.faceMinScore - thr) < 0.05f,
                    onClick = { s.faceMinScore = thr },
                    label = { Text(lbl, fontSize = 10.sp) }
                )
            }
            ProPill(
                selected = s.faceSampleAllLayers,
                onClick = { s.faceSampleAllLayers = !s.faceSampleAllLayers },
                label = { Text(if (s.faceSampleAllLayers) "Tüm Katmanlar" else "Aktif Katman", fontSize = 10.sp) }
            )
        }

        // Detected faces selector chips
        if (s.detectedFaces.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                s.detectedFaces.forEachIndexed { idx, f ->
                    ProPill(
                        selected = idx == safeFaceIdx,
                        onClick = { s.selectedFaceIdx = idx },
                        label = { Text("Yüz #${idx + 1} (%${(f.score * 100f).roundToInt()})", fontSize = 10.sp) }
                    )
                }
            }
        } else {
            Text(
                "Fotoğrafta yüz bulunamadı. Portre içeren bir fotoğraf açıp 'Yüzleri Tara' düğmesine dokun.",
                color = StudioDesignTokens.TextMuted,
                fontSize = 11.sp
            )
        }

        // 4 Landmark-Guided Portrait Sliders
        CompactSliderRow(
            label = "Cilt Yumuşatma (Göz/Ağız Korumalı)",
            valueText = "%${s.faceSkinSmooth.roundToInt()}",
            value = s.faceSkinSmooth,
            range = 0f..100f,
            defaultValue = 45f,
            onChange = { s.faceSkinSmooth = it }
        )
        CompactSliderRow(
            label = "Göz Parlatma & Netlik",
            valueText = "%${s.faceEyeBright.roundToInt()}",
            value = s.faceEyeBright,
            range = 0f..100f,
            defaultValue = 30f,
            onChange = { s.faceEyeBright = it }
        )
        CompactSliderRow(
            label = "Diş Beyazlatma",
            valueText = "%${s.faceTeethWhiten.roundToInt()}",
            value = s.faceTeethWhiten,
            range = 0f..100f,
            defaultValue = 25f,
            onChange = { s.faceTeethWhiten = it }
        )
        CompactSliderRow(
            label = "Yüz Aydınlatma",
            valueText = "%${s.faceLight.roundToInt()}",
            value = s.faceLight,
            range = 0f..100f,
            defaultValue = 20f,
            onChange = { s.faceLight = it }
        )
    }
}

// =========================================================================
// 3. PERSISTENT COLOR SAMPLER PINS PANEL (view.colorSamplers.*)
// =========================================================================
@Composable
internal fun ColorSamplersProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    LaunchedEffect(s.colorSamplerSize) {
        vm.colorSamplersListAsync(s.colorSamplerSize) { s.colorSamplers = it }
    }

    val sampleSizes = listOf(1, 3, 5, 11, 31, 51, 101)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 280.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Renk Örnekleyici Pinler (${s.colorSamplers.size}/10)",
            subtitle = if (s.movingColorSamplerIdx >= 0) "Pin #${s.movingColorSamplerIdx + 1} taşınıyor — tuvalde yeni yere dokun"
            else "Tuvale dokunarak kalıcı pin ekle · RGB / HEX / CMYK canlı okuma",
            applyLabel = null,
            onClose = {
                s.movingColorSamplerIdx = -1
                onClose()
            },
            onApply = null
        )

        // Sample size chips + Clear all
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            sampleSizes.forEach { sz ->
                ProPill(
                    selected = s.colorSamplerSize == sz,
                    onClick = { s.colorSamplerSize = sz },
                    label = { Text("${sz}×${sz}", fontSize = 10.sp) }
                )
            }
            if (s.colorSamplers.isNotEmpty()) {
                ProPill(
                    selected = false,
                    onClick = {
                        s.movingColorSamplerIdx = -1
                        vm.colorSamplersClearPro { s.colorSamplers = it }
                    },
                    label = { Text("Tümünü Temizle", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
                )
            }
        }

        if (s.colorSamplers.isEmpty()) {
            Text(
                "Henüz pin yok. Tuval üzerinde renk değerini izlemek istediğin noktalara dokun (en fazla 10 pin).",
                color = StudioDesignTokens.TextMuted,
                fontSize = 11.sp
            )
        } else {
            s.colorSamplers.forEach { pin ->
                val isMoving = s.movingColorSamplerIdx == pin.index
                Surface(
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                    color = StudioDesignTokens.Surface2,
                    border = BorderStroke(1.dp, if (isMoving) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        // 44.dp touch target around 28.dp color swatch
                        Box(
                            modifier = Modifier
                                .size(44.dp)
                                .clip(CircleShape)
                                .clickable {
                                    vm.updateBrush(colorHex = pin.hex)
                                    vm.showActionHud("Pin #${pin.number} rengi fırçaya alındı: ${pin.hex}")
                                },
                            contentAlignment = Alignment.Center
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(28.dp)
                                    .clip(CircleShape)
                                    .background(Color(pin.r, pin.g, pin.b))
                                    .border(1.5.dp, Color.White, CircleShape),
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    "${pin.number}",
                                    color = if ((pin.r * 299 + pin.g * 587 + pin.b * 114) / 1000 > 140) Color.Black else Color.White,
                                    fontSize = 10.sp,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                        }
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                "${pin.hex}  ·  RGB(${pin.r}, ${pin.g}, ${pin.b})",
                                color = StudioDesignTokens.TextPrimary,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                "CMYK(${pin.c}%, ${pin.m}%, ${pin.yk}%, ${pin.k}%) · (${pin.x.roundToInt()}, ${pin.y.roundToInt()})",
                                color = StudioDesignTokens.TextMuted,
                                fontSize = 10.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        IconButton(
                            onClick = {
                                s.movingColorSamplerIdx = if (isMoving) -1 else pin.index
                            },
                            modifier = Modifier.size(44.dp)
                        ) {
                            Icon(
                                Icons.Default.OpenWith,
                                contentDescription = "Pini Taşı",
                                tint = if (isMoving) StudioDesignTokens.Accent else StudioDesignTokens.TextSecondary,
                                modifier = Modifier.size(18.dp)
                            )
                        }
                        IconButton(
                            onClick = {
                                if (isMoving) s.movingColorSamplerIdx = -1
                                vm.colorSamplersDeletePro(pin.index, s.colorSamplerSize) { s.colorSamplers = it }
                            },
                            modifier = Modifier.size(44.dp)
                        ) {
                            Icon(
                                Icons.Default.Delete,
                                contentDescription = "Pini Sil",
                                tint = Color(0xFFFF8A8A),
                                modifier = Modifier.size(18.dp)
                            )
                        }
                    }
                }
            }
        }
    }
}


// =========================================================================
// 4. CUSTOM SHAPE LIBRARY PRO PANEL (v2.9.31 — shape.presets.*)
// =========================================================================
@Composable
internal fun CustomShapeLibraryProPanel(
    vm: EditorViewModel,
    fillHexDefault: String,
    onClose: () -> Unit
) {
    var groups by remember { mutableStateOf<List<Pair<String, List<String>>>>(emptyList()) }
    var selectedGroupIdx by remember { mutableIntStateOf(0) }
    var strokeWidth by remember { mutableFloatStateOf(0f) }
    var keepAspect by remember { mutableStateOf(true) }
    var saveName by remember { mutableStateOf("") }
    var showSaveRow by remember { mutableStateOf(false) }

    fun reload() {
        vm.listShapePresetsAsync { list ->
            groups = list
            if (selectedGroupIdx !in list.indices) selectedGroupIdx = 0
        }
    }
    LaunchedEffect(Unit) { reload() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 280.dp)
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Özel Şekil Kütüphanesi (Vektör)",
            subtitle = "Tek dokunuşla vektör şekil yerleştir veya aktif yolu kaydet",
            applyLabel = null,
            onClose = onClose,
            onApply = null
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = showSaveRow,
                onClick = { showSaveRow = !showSaveRow },
                label = { Text("+ Aktif Yolu Kaydet", fontSize = 10.sp) }
            )
            ProPill(
                selected = keepAspect,
                onClick = { keepAspect = !keepAspect },
                label = { Text(if (keepAspect) "Oran Kilitli ✓" else "Serbest Oran", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.resetShapePresetsPro { reload() } },
                label = { Text("Sıfırla", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
            )
        }

        if (showSaveRow) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = saveName,
                    onValueChange = { saveName = it.take(28) },
                    label = { Text("Yeni şekil adı", fontSize = 10.sp) },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                Button(
                    onClick = {
                        vm.saveShapePresetPro(saveName.trim().ifBlank { "Özel Şekil" }) {
                            saveName = ""
                            showSaveRow = false
                            reload()
                        }
                    },
                    modifier = Modifier.heightIn(min = 44.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = StudioDesignTokens.Accent, contentColor = Color(0xFF111215))
                ) {
                    Text("Kaydet", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                }
            }
        }

        // Group tabs
        if (groups.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                groups.forEachIndexed { idx, (gName, items) ->
                    ProPill(
                        selected = idx == selectedGroupIdx,
                        onClick = { selectedGroupIdx = idx },
                        label = { Text("$gName (${items.size})", fontSize = 10.sp) }
                    )
                }
            }
            val curGroup = groups.getOrNull(selectedGroupIdx)
            if (curGroup != null) {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    curGroup.second.forEach { shapeName ->
                        Surface(
                            modifier = Modifier
                                .heightIn(min = 44.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .clickable {
                                    vm.placeShapePresetPro(
                                        presetName = shapeName,
                                        groupName = curGroup.first,
                                        fillHex = fillHexDefault,
                                        strokeHex = "#FFFFFF",
                                        strokeWidth = strokeWidth,
                                        keepAspect = keepAspect
                                    )
                                },
                            shape = RoundedCornerShape(10.dp),
                            color = StudioDesignTokens.Surface2,
                            border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                        ) {
                            Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 12.dp)) {
                                Text(shapeName, color = StudioDesignTokens.TextPrimary, fontSize = 11.sp, fontWeight = FontWeight.Medium)
                            }
                        }
                    }
                }
            }
        }

        CompactSliderRow(
            label = "Kontur Kalınlığı",
            valueText = "${strokeWidth.roundToInt()} px",
            value = strokeWidth,
            range = 0f..32f,
            defaultValue = 0f,
            onChange = { strokeWidth = it }
        )
    }
}

// =========================================================================
// 5. ENGINE STYLE LIBRARY & CONTOUR STRIP (inside LayerStyleStudioPanel)
// =========================================================================
@Composable
internal fun EngineStyleAndContourStrip(
    vm: EditorViewModel,
    activeContour: String = "Linear",
    onSelectContour: (String) -> Unit = {},
    onApplied: () -> Unit
) {
    var styleGroups by remember { mutableStateOf<List<Pair<String, List<String>>>>(emptyList()) }
    var contours by remember { mutableStateOf<List<String>>(emptyList()) }
    var saveStyleName by remember { mutableStateOf("") }
    var showSaveStyle by remember { mutableStateOf(false) }

    fun reload() {
        vm.listStylePresetsAsync { styleGroups = it }
        vm.listStyleContoursAsync { contours = it }
    }
    LaunchedEffect(Unit) { reload() }

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = showSaveStyle,
                onClick = { showSaveStyle = !showSaveStyle },
                label = { Text("+ Stili Kaydet", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    vm.newStyleContourPro("Halka ${contours.size + 1}", "ring") { reload() }
                },
                label = { Text("+ Kontur (Halka)", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    vm.newStyleContourPro("Koni ${contours.size + 1}", "cone") { reload() }
                },
                label = { Text("+ Kontur (Koni)", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.resetEngineStylePresetsPro { reload() } },
                label = { Text("Sıfırla", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
            )
            styleGroups.asReversed().forEach { (gName, items) ->
                items.forEach { stName ->
                    ProPill(
                        selected = false,
                        onClick = { vm.applyEngineStylePresetPro(stName, gName, false) { onApplied() } },
                        label = { Text("★ $stName", fontSize = 10.sp) }
                    )
                }
            }
        }
        if (showSaveStyle) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = saveStyleName,
                    onValueChange = { saveStyleName = it.take(28) },
                    label = { Text("Kalıcı stil adı", fontSize = 10.sp) },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                Button(
                    onClick = {
                        vm.saveEngineStylePresetPro(saveStyleName.trim().ifBlank { "Özel Stil" }) {
                            saveStyleName = ""
                            showSaveStyle = false
                            reload()
                        }
                    },
                    modifier = Modifier.heightIn(min = 44.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = StudioDesignTokens.Accent, contentColor = Color(0xFF111215))
                ) {
                    Text("Kaydet", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
        if (contours.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Konturlar:", color = StudioDesignTokens.TextMuted, fontSize = 10.sp)
                contours.forEach { cn ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                        ProPill(
                            selected = activeContour == cn,
                            onClick = { onSelectContour(cn) },
                            label = { Text(cn, fontSize = 9.5.sp) }
                        )
                        IconButton(
                            onClick = { vm.deleteStyleContourPro(cn) { reload() } },
                            modifier = Modifier.size(44.dp)
                        ) {
                            Icon(Icons.Default.Close, contentDescription = "Konturu Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(14.dp))
                        }
                    }
                }
            }
        }
    }
}
