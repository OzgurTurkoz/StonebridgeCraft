package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.defineBrushFromSelectionPro
import com.kastamonushop.app.viewmodel.deleteBrushPresetPro
import com.kastamonushop.app.viewmodel.listBrushPresetsAsync
import com.kastamonushop.app.viewmodel.renameBrushPresetPro
import com.kastamonushop.app.viewmodel.resetBrushSettingsPro
import com.kastamonushop.app.viewmodel.saveBrushPresetPro
import com.kastamonushop.app.viewmodel.selectBrushPresetPro
import com.kastamonushop.app.viewmodel.updateBrushPresetPro

@Composable
internal fun PaintBrushQuickSheet(
    vm: EditorViewModel,
    state: EditorUiState,
    onOpenBrushPro: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    var presets by remember { mutableStateOf<List<Triple<String, Boolean, String>>>(emptyList()) }
    var dialogMode by remember { mutableStateOf<String?>(null) }
    var inputText by remember { mutableStateOf("") }

    fun reload() {
        vm.listBrushPresetsAsync { list -> presets = list }
    }

    LaunchedEffect(Unit) { reload() }

    Surface(
        modifier = modifier.fillMaxWidth().heightIn(max = 360.dp),
        shape = RoundedCornerShape(18.dp),
        color = StudioV2Colors.GlassSheet,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 12.dp
    ) {
        Column(
            modifier = Modifier.padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "Fırçalar (${presets.size})",
                    color = StudioDesignTokens.TextPrimary,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold
                )
                Spacer(modifier = Modifier.weight(1f))
                PaintCtxChip("Fırça Pro / ABR", true) {
                    onDismiss()
                    onOpenBrushPro()
                }
                IconButton(onClick = onDismiss, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Default.Close, contentDescription = "Kapat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(16.dp))
                }
            }
            PaintBrushManagementRow(
                activeName = state.activeBrushPresetName.orEmpty(),
                onSave = { inputText = ""; dialogMode = "save" },
                onUpdate = { vm.updateBrushPresetPro(state.activeBrushPresetName.orEmpty()) { reload() } },
                onRename = { inputText = state.activeBrushPresetName.orEmpty(); dialogMode = "rename" },
                onDelete = { dialogMode = "delete" },
                onDefineFromSel = { inputText = "Özel Fırça"; dialogMode = "define" },
                onReset = { vm.resetBrushSettingsPro { reload() } }
            )
            PaintBrushPresetGrid(
                presets = presets,
                activeName = state.activeBrushPresetName.orEmpty(),
                onPick = { name ->
                    vm.setTool(ActiveTool.BRUSH)
                    vm.selectBrushPresetPro(name) { reload() }
                    onDismiss()
                }
            )
        }
    }

    PaintBrushManageDialog(
        mode = dialogMode,
        activeName = state.activeBrushPresetName.orEmpty(),
        inputText = inputText,
        onInputChange = { inputText = it },
        onDismiss = { dialogMode = null },
        onConfirm = { mode ->
            val trimmed = inputText.trim()
            when (mode) {
                "save" -> if (trimmed.isNotEmpty()) vm.saveBrushPresetPro(trimmed) { reload() }
                "rename" -> if (trimmed.isNotEmpty()) vm.renameBrushPresetPro(state.activeBrushPresetName.orEmpty(), trimmed) { reload() }
                "delete" -> vm.deleteBrushPresetPro(state.activeBrushPresetName.orEmpty()) { reload() }
                "define" -> vm.defineBrushFromSelectionPro(trimmed.ifEmpty { "Özel Fırça" }) { reload() }
            }
            dialogMode = null
        }
    )
}

@Composable
private fun PaintBrushManagementRow(
    activeName: String,
    onSave: () -> Unit,
    onUpdate: () -> Unit,
    onRename: () -> Unit,
    onDelete: () -> Unit,
    onDefineFromSel: () -> Unit,
    onReset: () -> Unit
) {
    val hasActive = activeName.isNotBlank()
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        PaintCtxChip("Kaydet", false, onSave)
        if (hasActive) {
            PaintCtxChip("Güncelle", false, onUpdate)
            PaintCtxChip("Ad Değiştir", false, onRename)
            PaintCtxChip("Sil", false, onDelete)
        }
        PaintCtxChip("Seçimden Tanımla", false, onDefineFromSel)
        PaintCtxChip("Sıfırla", false, onReset)
    }
}

@Composable
private fun PaintBrushPresetGrid(
    presets: List<Triple<String, Boolean, String>>,
    activeName: String,
    onPick: (String) -> Unit
) {
    val rows = remember(presets) { presets.chunked(3) }
    Column(
        modifier = Modifier.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        rows.forEach { row ->
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                row.forEach { (name, _, category) ->
                    val selected = name == activeName
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(10.dp))
                            .background(if (selected) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2)
                            .border(
                                1.dp,
                                if (selected) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder,
                                RoundedCornerShape(10.dp)
                            )
                            .clickable { onPick(name) }
                            .padding(horizontal = 8.dp, vertical = 7.dp)
                    ) {
                        Text(
                            text = name,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        if (category.isNotBlank()) {
                            Text(
                                text = category,
                                fontSize = 9.5.sp,
                                color = StudioDesignTokens.TextMuted,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
                repeat(3 - row.size) { Spacer(modifier = Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun PaintBrushManageDialog(
    mode: String?,
    activeName: String,
    inputText: String,
    onInputChange: (String) -> Unit,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit
) {
    val activeMode = mode ?: return
    val title = when (activeMode) {
        "save" -> "Fırçayı Kaydet"
        "rename" -> "Fırçayı Yeniden Adlandır"
        "delete" -> "Fırçayı Sil"
        else -> "Seçimden Fırça Tanımla"
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
        text = {
            if (activeMode == "delete") {
                Text("'$activeName' fırçası silinsin mi?")
            } else {
                OutlinedTextField(
                    value = inputText,
                    onValueChange = onInputChange,
                    singleLine = true,
                    label = { Text("Fırça Adı") }
                )
            }
        },
        confirmButton = {
            TextButton(onClick = { onConfirm(activeMode) }) { Text("Tamam") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("İptal") }
        }
    )
}
