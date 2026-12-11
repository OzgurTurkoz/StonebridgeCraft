package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.window.Dialog
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.ExportPresetItem
import com.kastamonushop.app.viewmodel.clearHistoryStatesPro
import com.kastamonushop.app.viewmodel.createHistorySnapshot
import com.kastamonushop.app.viewmodel.deleteExportPresetPro
import com.kastamonushop.app.viewmodel.deleteHistorySnapshot
import com.kastamonushop.app.viewmodel.deleteHistoryStatePro
import com.kastamonushop.app.viewmodel.estimateExportSizeBytes
import com.kastamonushop.app.viewmodel.newDocumentFromHistoryPro
import com.kastamonushop.app.viewmodel.renameExportPresetPro
import com.kastamonushop.app.viewmodel.renameHistorySnapshotPro
import com.kastamonushop.app.viewmodel.saveExportPresetPro
import com.kastamonushop.app.viewmodel.selectHistorySnapshot
import com.kastamonushop.app.viewmodel.selectHistoryState
import com.kastamonushop.app.viewmodel.listExportPresetsAsync
import java.util.Locale
import kotlin.math.roundToInt

// =========================================================================
// 6. VISUAL HISTORY & SNAPSHOTS DRAWER
// =========================================================================
@Composable
internal fun VisualHistoryDrawer(
    vm: EditorViewModel,
    state: EditorUiState,
    onOpenFade: () -> Unit,
    onDismiss: () -> Unit
) {
    var tab by remember { mutableIntStateOf(0) } // 0: Adımlar, 1: Anlık Görüntüler
    val hData = state.historyData

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0x88000000))
            .clickable { onDismiss() },
        contentAlignment = Alignment.CenterEnd
    ) {
        Surface(
            modifier = Modifier
                .fillMaxHeight()
                .widthIn(min = 270.dp, max = 330.dp)
                .clickable(enabled = false) {},
            color = Color(0xF5141720),
            shape = RoundedCornerShape(topStart = 20.dp, bottomStart = 20.dp),
            border = BorderStroke(1.dp, Color(0x28FFFFFF))
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .imePadding()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Icon(Icons.Default.History, contentDescription = null, tint = Color(0xFF4F9CFF), modifier = Modifier.size(20.dp))
                        Text("Geçmiş & Anlık", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    }
                    IconButton(onClick = onDismiss, modifier = Modifier.size(44.dp)) {
                        Icon(Icons.Default.Close, contentDescription = "Kapat", tint = Color(0xFFB4BCD0), modifier = Modifier.size(18.dp))
                    }
                }

                // 2-Tab switcher
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ProPill(
                        selected = tab == 0,
                        onClick = { tab = 0 },
                        label = { Text("Adımlar (${hData?.states?.size ?: 0})", fontSize = 11.sp) }
                    )
                    ProPill(
                        selected = tab == 1,
                        onClick = { tab = 1 },
                        label = { Text("Anlık (${hData?.snapshots?.size ?: 0})", fontSize = 11.sp) }
                    )
                }

                var editingSnapId by remember { mutableStateOf<ULong?>(null) }
                var showClearHistoryConfirm by remember { mutableStateOf(false) }
                var editingSnapName by remember { mutableStateOf("") }

                // Quick actions row
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Button(
                        onClick = { vm.createHistorySnapshot("") },
                        modifier = Modifier.heightIn(min = 44.dp),
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF2563EB))
                    ) {
                        Icon(Icons.Default.CameraAlt, contentDescription = null, modifier = Modifier.size(14.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("+ Anlık", fontSize = 11.sp, maxLines = 1)
                    }
                    OutlinedButton(
                        onClick = {
                            vm.newDocumentFromHistoryPro(null, "") { onDismiss() }
                        },
                        modifier = Modifier.heightIn(min = 44.dp),
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                        border = BorderStroke(1.dp, Color(0xFF34D399))
                    ) {
                        Text("Yeni Sekme", fontSize = 11.sp, color = Color(0xFF6EE7B7), maxLines = 1)
                    }
                    if ((hData?.states?.size ?: 0) > 1) {
                        OutlinedButton(
                            onClick = { showClearHistoryConfirm = true },
                            modifier = Modifier.heightIn(min = 44.dp),
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                            border = BorderStroke(1.dp, Color(0x66FF8A8A))
                        ) {
                            Text("Temizle", fontSize = 11.sp, color = Color(0xFFFF8A8A), maxLines = 1)
                        }
                    }
                    if (hData?.canFade == true) {
                        OutlinedButton(
                            onClick = {
                                onDismiss()
                                onOpenFade()
                            },
                            modifier = Modifier.heightIn(min = 44.dp),
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                            border = BorderStroke(1.dp, Color(0xFF4F9CFF))
                        ) {
                            Text("Fade", fontSize = 11.sp, color = Color(0xFF93C5FD))
                        }
                    }
                }
                if (showClearHistoryConfirm) {
                    AlertDialog(
                        onDismissRequest = { showClearHistoryConfirm = false },
                        containerColor = Color(0xFF1A1E29),
                        title = { Text("Onay", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
                        text = { Text("Tüm geri alma geçmişi temizlenecek. Devam edilsin mi?", color = Color(0xFFB4BCD0), fontSize = 13.sp) },
                        dismissButton = { TextButton(onClick = { showClearHistoryConfirm = false }) { Text("İptal") } },
                        confirmButton = {
                            Button(onClick = {
                                showClearHistoryConfirm = false
                                vm.clearHistoryStatesPro()
                            }) { Text("Onayla") }
                        }
                    )
                }
                if (editingSnapId != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = editingSnapName,
                            onValueChange = { editingSnapName = it.take(32) },
                            label = { Text("Yeni anlık görüntü adı", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.imePadding().weight(1f)
                        )
                        Button(
                            onClick = {
                                val id = editingSnapId
                                val nm = editingSnapName.trim()
                                if (id != null && nm.isNotEmpty()) {
                                    vm.renameHistorySnapshotPro(id, nm)
                                }
                                editingSnapId = null
                                editingSnapName = ""
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("Kaydet", fontSize = 11.sp)
                        }
                    }
                }

                HorizontalDivider(color = Color(0x22FFFFFF))

                if (tab == 0) {
                    val states = hData?.states ?: emptyList()
                    if (states.isEmpty()) {
                        Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                            Text("Henüz işlem adımı yok", color = Color(0xFF8B95B0), fontSize = 12.sp)
                        }
                    } else {
                        LazyColumn(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            items(states.reversed(), key = { it.index.toInt() }) { item ->
                                val bg = when {
                                    item.isCurrent -> Color(0xFF233860)
                                    item.isRedo -> Color(0xFF1A1D26)
                                    else -> Color(0xFF1E2330)
                                }
                                Surface(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .clickable { vm.selectHistoryState(item.index) },
                                    color = bg,
                                    border = if (item.isCurrent) BorderStroke(1.dp, Color(0xFF4F9CFF)) else null
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 9.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(22.dp)
                                                .clip(CircleShape)
                                                .background(if (item.isCurrent) Color(0xFF4F9CFF) else Color(0xFF2B3142)),
                                            contentAlignment = Alignment.Center
                                        ) {
                                            Text("${item.index}", color = Color.White, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                                        }
                                        Text(
                                            text = localizeEngineLabelTr(item.label),
                                            color = if (item.isRedo) Color(0xFF7D869C) else Color.White,
                                            fontSize = 12.sp,
                                            fontWeight = if (item.isCurrent) FontWeight.Bold else FontWeight.Normal,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f)
                                        )
                                        if (item.isCurrent) {
                                            Text("Aktif", color = Color(0xFF93C5FD), fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                                        }
                                        if (item.index > 0u) {
                                            IconButton(
                                                onClick = { vm.deleteHistoryStatePro(item.index.toInt()) },
                                                modifier = Modifier.size(44.dp)
                                            ) {
                                                Icon(Icons.Default.DeleteOutline, contentDescription = "Adımı Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(16.dp))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    val snaps = hData?.snapshots ?: emptyList()
                    if (snaps.isEmpty()) {
                        Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                            Text("Henüz anlık görüntü kaydedilmedi", color = Color(0xFF8B95B0), fontSize = 12.sp)
                        }
                    } else {
                        LazyColumn(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            items(snaps, key = { it.id.toLong() }) { snap ->
                                Surface(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .clickable { vm.selectHistorySnapshot(snap.id) },
                                    color = Color(0xFF1E2330),
                                    border = BorderStroke(1.dp, Color(0x22FFFFFF))
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Icon(Icons.Default.PhotoCamera, contentDescription = null, tint = Color(0xFFF59E0B), modifier = Modifier.size(16.dp))
                                        Text(
                                            text = snap.name,
                                            color = Color.White,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Medium,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f)
                                        )
                                        IconButton(
                                            onClick = {
                                                editingSnapId = snap.id
                                                editingSnapName = snap.name
                                            },
                                            modifier = Modifier.size(44.dp)
                                        ) {
                                            Icon(Icons.Default.Edit, contentDescription = "Yeniden Adlandır", tint = Color(0xFF93C5FD), modifier = Modifier.size(16.dp))
                                        }
                                        IconButton(
                                            onClick = { vm.deleteHistorySnapshot(snap.id) },
                                            modifier = Modifier.size(44.dp)
                                        ) {
                                            Icon(Icons.Default.Delete, contentDescription = "Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(15.dp))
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
}

// =========================================================================
// 7. EXPORT PRO DIALOG (FORMAT, QUALITY, SCALE, LIVE SIZE ESTIMATE)
// =========================================================================
@Composable
internal fun ExportProDialog(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onDismiss: () -> Unit,
    onLaunchSavePicker: (formatExt: String) -> Unit
) {
    val docW = state.docInfo?.width?.toInt() ?: 2048
    val docH = state.docInfo?.height?.toInt() ?: 2048
    val outW = ((docW * s.exportProScalePct) / 100).coerceAtLeast(1)
    val outH = ((docH * s.exportProScalePct) / 100).coerceAtLeast(1)
    val formats = listOf(
        "jpg" to "JPEG",
        "png" to "PNG",
        "webp" to "WebP",
        "psd" to "PSD",
        "tiff" to "TIFF",
        "pdf" to "PDF",
        "pcraft" to "PCRAFT"
    )
    val scales = listOf(100, 75, 50, 25)
    val supportsQuality = s.exportProFormat == "jpg" || s.exportProFormat == "webp"

    LaunchedEffect(s.exportProFormat, s.exportProQuality, s.exportProScalePct) {
        s.exportProEstimatedBytes = -1L
        vm.estimateExportSizeBytes(s.exportProFormat, s.exportProQuality, s.exportProScalePct) { est ->
            s.exportProEstimatedBytes = est
        }
    }

    val estText = remember(s.exportProEstimatedBytes) {
        val b = s.exportProEstimatedBytes
        when {
            b < 0L -> "Hesaplanıyor..."
            b >= 1024L * 1024L -> String.format(Locale.US, "~%.2f MB", b / (1024.0 * 1024.0))
            else -> "~${(b / 1024L).coerceAtLeast(1L)} KB"
        }
    }

    Dialog(onDismissRequest = onDismiss) {
        Surface(
            modifier = Modifier.imePadding(),
            shape = RoundedCornerShape(20.dp),
            color = Color(0xFF161A24),
            border = BorderStroke(1.dp, Color(0x33FFFFFF))
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                var exportPresets by remember { mutableStateOf<List<com.kastamonushop.app.viewmodel.ExportPresetItem>>(emptyList()) }
                var showSavePresetRow by remember { mutableStateOf(false) }
                var newPresetName by remember { mutableStateOf("") }
                var renamingExportPreset by remember { mutableStateOf<String?>(null) }
                var renameExportName by remember { mutableStateOf("") }

                fun reloadExportPresets() {
                    vm.listExportPresetsAsync { exportPresets = it }
                }
                LaunchedEffect(Unit) { reloadExportPresets() }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Dışa Aktar Pro", color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                    IconButton(onClick = onDismiss, modifier = Modifier.size(44.dp)) {
                        Icon(Icons.Default.Close, contentDescription = "Kapat", tint = Color(0xFFB4BCD0), modifier = Modifier.size(18.dp))
                    }
                }

                // Export Presets Strip (file.export.presets.*)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    ProPill(
                        selected = showSavePresetRow,
                        onClick = { showSavePresetRow = !showSavePresetRow },
                        label = { Text("+ Şablon Kaydet", fontSize = 10.sp) }
                    )
                    exportPresets.forEach { ep ->
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = Color(0xFF1F2536),
                            border = BorderStroke(1.dp, Color(0x334F9CFF))
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.padding(start = 10.dp, end = 2.dp)
                            ) {
                                Text(
                                    text = "${ep.name} (${ep.format.uppercase()})",
                                    color = Color.White,
                                    fontSize = 10.5.sp,
                                    modifier = Modifier
                                        .clickable {
                                            s.exportProFormat = ep.format
                                            s.exportProQuality = ep.quality
                                            s.exportProScalePct = when {
                                                ep.scalePct >= 90 -> 100
                                                ep.scalePct >= 65 -> 75
                                                ep.scalePct >= 40 -> 50
                                                else -> 25
                                            }
                                            vm.showStatus("Şablon uygulandı: ${ep.name}", 1800L)
                                        }
                                        .padding(vertical = 8.dp)
                                )
                                IconButton(
                                    onClick = {
                                        renamingExportPreset = ep.name
                                        renameExportName = ep.name
                                    },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Edit, contentDescription = "Şablonu Yeniden Adlandır", tint = Color(0xFF93C5FD), modifier = Modifier.size(15.dp))
                                }
                                IconButton(
                                    onClick = { vm.deleteExportPresetPro(ep.name) { reloadExportPresets() } },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Close, contentDescription = "Şablonu Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(14.dp))
                                }
                            }
                        }
                    }
                }
                if (renamingExportPreset != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = renameExportName,
                            onValueChange = { renameExportName = it.take(28) },
                            label = { Text("Yeni şablon adı", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.imePadding().weight(1f)
                        )
                        Button(
                            onClick = {
                                val old = renamingExportPreset
                                val nw = renameExportName.trim()
                                if (old != null && nw.isNotEmpty()) {
                                    vm.renameExportPresetPro(old, nw) { reloadExportPresets() }
                                }
                                renamingExportPreset = null
                                renameExportName = ""
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("Kaydet", fontSize = 11.sp)
                        }
                    }
                }
                if (showSavePresetRow) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = newPresetName,
                            onValueChange = { newPresetName = it.take(28) },
                            label = { Text("Şablon adı (ör. Web JPEG)", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.weight(1f)
                        )
                        Button(
                            onClick = {
                                val nm = newPresetName.trim().ifBlank { "${s.exportProFormat.uppercase()} %${s.exportProScalePct}" }
                                vm.saveExportPresetPro(nm, s.exportProFormat, s.exportProQuality, s.exportProScalePct) {
                                    newPresetName = ""
                                    showSavePresetRow = false
                                    reloadExportPresets()
                                }
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("Kaydet", fontSize = 11.sp)
                        }
                    }
                }

                Text("Format", color = Color(0xFFB4BCD0), fontSize = 12.sp, fontWeight = FontWeight.Medium)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    formats.forEach { (ext, lbl) ->
                        ProPill(
                            selected = s.exportProFormat == ext,
                            onClick = { s.exportProFormat = ext },
                            label = { Text(lbl, fontSize = 11.sp) }
                        )
                    }
                }

                if (supportsQuality) {
                    CompactSliderRow(
                        label = "Kalite",
                        valueText = "%${s.exportProQuality}",
                        value = s.exportProQuality.toFloat(),
                        range = 10f..100f,
                        defaultValue = 92f,
                        onChange = { s.exportProQuality = it.roundToInt() }
                    )
                }

                Text("Çözünürlük Ölçeği (${outW}×${outH} px)", color = Color(0xFFB4BCD0), fontSize = 12.sp, fontWeight = FontWeight.Medium)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    scales.forEach { sc ->
                        ProPill(
                            selected = s.exportProScalePct == sc,
                            onClick = { s.exportProScalePct = sc },
                            label = { Text("%$sc", fontSize = 11.sp) }
                        )
                    }
                }

                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = Color(0xFF1F2536),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column {
                            Text("Tahmini Dosya Boyutu", color = Color(0xFF9AA4BD), fontSize = 11.sp)
                            Text("${outW}×${outH} px • ${s.exportProFormat.uppercase()}", color = Color(0xFFB4BCD0), fontSize = 11.sp)
                        }
                        Text(estText, color = Color(0xFF4F9CFF), fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    OutlinedButton(
                        onClick = onDismiss,
                        modifier = Modifier.weight(1f)
                    ) {
                        Text("İptal", color = Color(0xFFB4BCD0))
                    }
                    Button(
                        onClick = {
                            onDismiss()
                            onLaunchSavePicker(s.exportProFormat)
                        },
                        modifier = Modifier.weight(1.4f),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF2563EB))
                    ) {
                        Icon(Icons.Default.Save, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Dosya Kaydet", fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }
    }
}
