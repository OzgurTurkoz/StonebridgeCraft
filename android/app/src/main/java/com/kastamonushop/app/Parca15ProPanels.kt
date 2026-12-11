package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import com.kastamonushop.app.viewmodel.ChannelItem
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.NoteItem
import com.kastamonushop.app.viewmodel.VariableDefItem
import com.kastamonushop.app.viewmodel.addNotePro
import com.kastamonushop.app.viewmodel.applyTrapPro
import com.kastamonushop.app.viewmodel.applyVariableDatasetPro
import com.kastamonushop.app.viewmodel.convertMultichannelPro
import com.kastamonushop.app.viewmodel.defineVariablePro
import com.kastamonushop.app.viewmodel.deleteChannelPro
import com.kastamonushop.app.viewmodel.deleteNotePro
import com.kastamonushop.app.viewmodel.loadChannelAsSelectionPro
import com.kastamonushop.app.viewmodel.newAlphaChannelPro
import com.kastamonushop.app.viewmodel.newSpotChannelPro
import com.kastamonushop.app.viewmodel.saveSelectionAsChannelPro
import com.kastamonushop.app.viewmodel.saveVariableDatasetPro
import com.kastamonushop.app.viewmodel.splitChannelsPro
import com.kastamonushop.app.viewmodel.toggleChannelVisiblePro
import com.kastamonushop.app.viewmodel.updateNotePro
import com.kastamonushop.app.viewmodel.listChannelsAsync
import com.kastamonushop.app.viewmodel.listNotesAsync
import com.kastamonushop.app.viewmodel.listVariablesAsync
import kotlin.math.roundToInt

/**
 * v2.9.38 — Parça 8: Belge Notları (notes.*), Veri Odaklı Değişkenler (image.variables.*)
 * & Gelişmiş Kanallar / Çoklu Kanal / Baskı Trap (channel.*, image.mode.multichannel, image.trap)
 */
@Composable
internal fun Parca8NotesVarsChannelsPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    initialTab: Int,
    onTabChange: (Int) -> Unit,
    onClose: () -> Unit
) {
    var tab by remember(initialTab) { mutableIntStateOf(initialTab.coerceIn(0, 2)) }

    // Tab 0: Notes state
    var notes by remember { mutableStateOf<List<NoteItem>>(emptyList()) }
    var noteText by remember { mutableStateOf("") }
    var noteAuthor by remember { mutableStateOf("") }
    var editingNoteIdx by remember { mutableStateOf<Int?>(null) }

    // Tab 1: Variables state
    var varDefs by remember { mutableStateOf<List<VariableDefItem>>(emptyList()) }
    var dataSets by remember { mutableStateOf<List<String>>(emptyList()) }
    var varNameDraft by remember { mutableStateOf("Baslik") }
    var varTypeDraft by remember { mutableStateOf("textReplacement") }
    var datasetNameDraft by remember { mutableStateOf("Set 1") }
    var datasetValueDraft by remember { mutableStateOf("") }
    var selectedVarIdx by remember { mutableIntStateOf(0) }
    var showDeleteAllNotesConfirm by remember { mutableStateOf(false) }

    // Tab 2: Channels & Print state
    var channels by remember { mutableStateOf<List<ChannelItem>>(emptyList()) }
    var newChannelName by remember { mutableStateOf("") }
    var trapWidth by remember { mutableFloatStateOf(2f) }

    fun reloadNotes() { vm.listNotesAsync { notes = it } }
    fun reloadVariables() { vm.listVariablesAsync { defs, sets -> varDefs = defs; dataSets = sets } }
    fun reloadChannels() { vm.listChannelsAsync { channels = it } }

    LaunchedEffect(tab, state.docInfo?.name, state.docInfo?.width, state.docInfo?.height) {
        when (tab) {
            0 -> reloadNotes()
            1 -> reloadVariables()
            else -> reloadChannels()
        }
    }

    if (showDeleteAllNotesConfirm) {
        AlertDialog(
            onDismissRequest = { showDeleteAllNotesConfirm = false },
            containerColor = StudioDesignTokens.Surface1,
            title = { Text("Onay", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = { Text("Belgedeki tüm notlar silinsin mi?", color = StudioDesignTokens.TextSecondary, fontSize = 13.sp) },
            dismissButton = {
                TextButton(onClick = { showDeleteAllNotesConfirm = false }) { Text("İptal") }
            },
            confirmButton = {
                Button(onClick = {
                    showDeleteAllNotesConfirm = false
                    vm.deleteNotePro(null) { reloadNotes() }
                }) { Text("Onayla") }
            }
        )
    }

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
            title = when (tab) {
                0 -> "Belge Notları"
                1 -> "Değişkenler & Veri Kümeleri"
                else -> "Kanallar & Baskı (Trap)"
            },
            subtitle = when (tab) {
                0 -> "PSD / PCRAFT katman dışı çalışma notları"
                1 -> "Veri odaklı metin ve görünürlük şablonları"
                else -> "Alfa, Spot kanal, ayırma, Çoklu Kanal ve CMYK Trap"
            },
            applyLabel = null,
            onClose = onClose,
            onApply = null
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            listOf(0 to "Notlar (${notes.size})", 1 to "Değişkenler (${varDefs.size})", 2 to "Kanallar (${channels.size})").forEach { (idx, lbl) ->
                ProPill(
                    selected = tab == idx,
                    onClick = { tab = idx; onTabChange(idx) },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
        }

        when (tab) {
            0 -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = noteText,
                        onValueChange = { noteText = it.take(160) },
                        label = { Text(if (editingNoteIdx != null) "Notu düzenle" else "Yeni not metni", fontSize = 10.sp) },
                        singleLine = true,
                        modifier = Modifier.imePadding().weight(1f)
                    )
                    Button(
                        onClick = {
                            val txt = noteText.trim()
                            if (txt.isNotEmpty()) {
                                val editIdx = editingNoteIdx
                                if (editIdx != null) {
                                    vm.updateNotePro(editIdx, txt, noteAuthor.trim(), "#FFF59D") {
                                        editingNoteIdx = null; noteText = ""; reloadNotes()
                                    }
                                } else {
                                    val cx = (state.docInfo?.width?.toFloat() ?: 512f) * 0.5f
                                    val cy = (state.docInfo?.height?.toFloat() ?: 512f) * 0.5f
                                    vm.addNotePro(cx, cy, txt, noteAuthor.trim().ifBlank { "Kullanıcı" }, "#FFF59D") {
                                        noteText = ""; reloadNotes()
                                    }
                                }
                            }
                        },
                        modifier = Modifier.heightIn(min = 44.dp)
                    ) {
                        Text(if (editingNoteIdx != null) "Güncelle" else "Ekle", fontSize = 11.sp)
                    }
                }
                if (notes.isEmpty()) {
                    Text("Henüz belge notu eklenmedi.", color = StudioDesignTokens.TextMuted, fontSize = 11.sp)
                } else {
                    notes.forEach { n ->
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(10.dp),
                            color = StudioDesignTokens.Surface2,
                            border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                        ) {
                            Row(
                                modifier = Modifier.padding(start = 10.dp, end = 2.dp, top = 4.dp, bottom = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Box(Modifier.size(10.dp).clip(CircleShape).background(Color(0xFFFDE047)))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(n.text.ifBlank { "(Boş not)" }, color = Color.White, fontSize = 11.5.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                                    if (n.author.isNotBlank()) {
                                        Text(n.author, color = StudioDesignTokens.TextMuted, fontSize = 10.sp)
                                    }
                                }
                                IconButton(
                                    onClick = { editingNoteIdx = n.index; noteText = n.text; noteAuthor = n.author },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Edit, contentDescription = "Düzenle", tint = Color(0xFF93C5FD), modifier = Modifier.size(16.dp))
                                }
                                IconButton(
                                    onClick = { vm.deleteNotePro(n.index) { reloadNotes() } },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Delete, contentDescription = "Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(16.dp))
                                }
                            }
                        }
                    }
                    OutlinedButton(
                        onClick = { showDeleteAllNotesConfirm = true },
                        modifier = Modifier.heightIn(min = 44.dp)
                    ) {
                        Text("Tüm Notları Temizle", fontSize = 11.sp, color = Color(0xFFFF8A8A))
                    }
                }
            }

            1 -> {
                val activeLayer = state.layers.firstOrNull { it.isActive }
                Text(
                    "Aktif Katman: ${activeLayer?.name ?: "Yok"}",
                    color = StudioDesignTokens.TextSecondary,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium
                )
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf("textReplacement" to "Metin Değişkeni", "visibility" to "Görünürlük").forEach { (id, lbl) ->
                        ProPill(selected = varTypeDraft == id, onClick = { varTypeDraft = id }, label = { Text(lbl, fontSize = 10.5.sp) })
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = varNameDraft,
                        onValueChange = { varNameDraft = it.take(28) },
                        label = { Text("Değişken adı", fontSize = 10.sp) },
                        singleLine = true,
                        modifier = Modifier.imePadding().weight(1f)
                    )
                    Button(
                        onClick = {
                            val lid = activeLayer?.id ?: return@Button
                            vm.defineVariablePro(varNameDraft.trim().ifBlank { "Degisken" }, lid, varTypeDraft) { reloadVariables() }
                        },
                        enabled = activeLayer != null,
                        modifier = Modifier.heightIn(min = 44.dp)
                    ) {
                        Text("Tanımla", fontSize = 11.sp)
                    }
                }
                if (varDefs.isNotEmpty()) {
                    if (selectedVarIdx !in varDefs.indices) selectedVarIdx = 0
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        varDefs.forEachIndexed { idx, def ->
                            ProPill(
                                selected = selectedVarIdx == idx,
                                onClick = { selectedVarIdx = idx },
                                label = { Text(def.name, fontSize = 10.5.sp) }
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = datasetNameDraft,
                            onValueChange = { datasetNameDraft = it.take(24) },
                            label = { Text("Set adı", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.imePadding().weight(0.8f)
                        )
                        OutlinedTextField(
                            value = datasetValueDraft,
                            onValueChange = { datasetValueDraft = it.take(80) },
                            label = { Text("Değer", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.weight(1.2f)
                        )
                        Button(
                            onClick = {
                                val chosenDef = varDefs.getOrNull(selectedVarIdx) ?: return@Button
                                val kind = if (chosenDef.type == "visibility") "visibility" else "text"
                                vm.saveVariableDatasetPro(
                                    datasetNameDraft.trim().ifBlank { "Set ${dataSets.size + 1}" },
                                    chosenDef.name,
                                    kind,
                                    datasetValueDraft
                                ) { reloadVariables() }
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("+ Set", fontSize = 11.sp)
                        }
                    }
                }
                if (dataSets.isNotEmpty()) {
                    Text("Veri Kümeleri (Tek Dokunuşla Uygula)", color = StudioDesignTokens.TextSecondary, fontSize = 11.sp)
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        dataSets.forEach { dsName ->
                            ProPill(
                                selected = false,
                                onClick = { vm.applyVariableDatasetPro(dsName) },
                                label = { Text("▶ $dsName", fontSize = 11.sp) }
                            )
                        }
                    }
                }
            }

            else -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = newChannelName,
                        onValueChange = { newChannelName = it.take(24) },
                        label = { Text("Kanal adı (Alfa / Spot)", fontSize = 10.sp) },
                        singleLine = true,
                        modifier = Modifier.imePadding().weight(1f)
                    )
                    Button(
                        onClick = {
                            vm.newAlphaChannelPro(newChannelName.trim(), fromSelection = state.selectionBounds != null) {
                                newChannelName = ""; reloadChannels()
                            }
                        },
                        modifier = Modifier.heightIn(min = 44.dp)
                    ) {
                        Text("+ Alfa", fontSize = 11.sp)
                    }
                    OutlinedButton(
                        onClick = {
                            vm.newSpotChannelPro(newChannelName.trim().ifBlank { "Spot 1" }, state.colorHex, 50f) {
                                newChannelName = ""; reloadChannels()
                            }
                        },
                        modifier = Modifier.heightIn(min = 44.dp)
                    ) {
                        Text("+ Spot", fontSize = 11.sp)
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    if (state.selectionBounds != null) {
                        ProPill(
                            selected = false,
                            onClick = { vm.saveSelectionAsChannelPro(newChannelName.trim()) { reloadChannels() } },
                            label = { Text("Seçimi Kanala Kaydet", fontSize = 10.5.sp) }
                        )
                    }
                    ProPill(
                        selected = false,
                        onClick = { vm.splitChannelsPro() { reloadChannels() } },
                        label = { Text("Kanalları Ayır (Sekme)", fontSize = 10.5.sp) }
                    )
                    ProPill(
                        selected = false,
                        onClick = { vm.convertMultichannelPro() { reloadChannels() } },
                        label = { Text("Çoklu Kanal Modu", fontSize = 10.5.sp) }
                    )
                }
                channels.forEach { ch ->
                    Surface(
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(10.dp),
                        color = StudioDesignTokens.Surface2,
                        border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            IconButton(
                                onClick = { vm.toggleChannelVisiblePro(ch.name) { reloadChannels() } },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(
                                    if (ch.visible) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                                    contentDescription = "Görünürlük",
                                    tint = if (ch.visible) Color(0xFF4F9CFF) else Color(0xFF6B7280),
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                            Column(modifier = Modifier.weight(1f)) {
                                Text(localizeEngineLabelTr(ch.name), color = Color.White, fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(ch.kind, color = StudioDesignTokens.TextMuted, fontSize = 9.5.sp)
                            }
                            IconButton(
                                onClick = { vm.loadChannelAsSelectionPro(ch.name, invert = false) },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(Icons.Default.SelectAll, contentDescription = "Seçim Olarak Yükle", tint = Color(0xFF6EE7B7), modifier = Modifier.size(16.dp))
                            }
                            if (ch.deletable) {
                                IconButton(
                                    onClick = { vm.deleteChannelPro(ch.name) { reloadChannels() } },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Delete, contentDescription = "Kanalı Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(16.dp))
                                }
                            }
                        }
                    }
                }
                HorizontalDivider(color = StudioDesignTokens.HairlineBorder)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Box(modifier = Modifier.weight(1f)) {
                        CompactSliderRow(
                            label = "CMYK Trap",
                            valueText = "${trapWidth.roundToInt()} px",
                            value = trapWidth,
                            range = 1f..10f,
                            defaultValue = 2f,
                            onChange = { trapWidth = it }
                        )
                    }
                    val isCmykDoc = channels.any { it.name.equals("Cyan", true) || it.name.equals("Magenta", true) }
                    Button(
                        onClick = {
                            if (!isCmykDoc) {
                                vm.showStatus("CMYK Trap yalnızca CMYK renk modundaki belgelerde çalışır", 3600L)
                            } else {
                                vm.applyTrapPro(trapWidth.roundToInt())
                            }
                        },
                        modifier = Modifier.heightIn(min = 44.dp)
                    ) {
                        Text("Trap", fontSize = 11.sp)
                    }
                }
            }
        }
    }
}
