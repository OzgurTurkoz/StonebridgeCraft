package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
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
import com.kastamonushop.app.viewmodel.renderBrushPresetPreviewAsync
import com.kastamonushop.app.viewmodel.resetBrushSettingsPro
import com.kastamonushop.app.viewmodel.saveBrushPresetPro
import com.kastamonushop.app.viewmodel.selectBrushPresetPro
import com.kastamonushop.app.viewmodel.updateBrushPresetPro

private val BRUSH_LIBRARY_TABS = listOf("Tümü", "Genel", "Kuru", "Islak", "Özel Efekt", "Özelim")

internal fun classifyBrushCategory(name: String, rawCategory: String, isCustom: Boolean): String {
    if (isCustom) return "Özelim"
    val n = "$name $rawCategory".lowercase()
    return when {
        n.contains("wet") || n.contains("water") || n.contains("oil") || n.contains("ink") ||
            n.contains("wash") || n.contains("gouache") || n.contains("acrylic") || n.contains("islak") -> "Islak"
        n.contains("dry") || n.contains("pencil") || n.contains("charcoal") || n.contains("chalk") ||
            n.contains("pastel") || n.contains("bristle") || n.contains("graphite") || n.contains("kuru") -> "Kuru"
        n.contains("spatter") || n.contains("foliage") || n.contains("leaf") || n.contains("cloud") ||
            n.contains("halftone") || n.contains("star") || n.contains("scatter") || n.contains("fx") ||
            n.contains("special") || n.contains("texture") || n.contains("effect") -> "Özel Efekt"
        else -> "Genel"
    }
}

@Composable
internal fun PaintBrushLibrarySheet(
    vm: EditorViewModel,
    state: EditorUiState,
    onOpenBrushPro: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    val view = LocalView.current
    var presets by remember { mutableStateOf<List<Triple<String, Boolean, String>>>(emptyList()) }
    var selectedTab by remember { mutableIntStateOf(0) }
    var dialogMode by remember { mutableStateOf<String?>(null) }
    var inputText by remember { mutableStateOf("") }
    val previewCache = remember { mutableStateMapOf<String, ImageBitmap?>() }

    fun reload() {
        previewCache.clear()
        vm.listBrushPresetsAsync { list -> presets = list }
    }

    LaunchedEffect(Unit) { reload() }

    val filtered = remember(presets, selectedTab) {
        if (selectedTab == 0) {
            presets
        } else {
            val want = BRUSH_LIBRARY_TABS[selectedTab]
            presets.filter { (name, isCustom, cat) -> classifyBrushCategory(name, cat, isCustom) == want }
        }
    }

    Surface(
        modifier = modifier.fillMaxWidth().heightIn(max = 420.dp),
        shape = RoundedCornerShape(18.dp),
        color = StudioV2Colors.GlassSheet,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 12.dp
    ) {
        Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text("Fırça Kütüphanesi (${presets.size})", color = StudioDesignTokens.TextPrimary, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                Spacer(modifier = Modifier.weight(1f))
                PaintCtxChip("Fırça Pro / ABR", true) { onDismiss(); onOpenBrushPro() }
                IconButton(onClick = onDismiss, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Default.Close, contentDescription = "Kapat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(16.dp))
                }
            }
            PaintBrushLibraryManageRow(
                activeName = state.activeBrushPresetName.orEmpty(),
                onSave = { inputText = ""; dialogMode = "save" },
                onUpdate = { vm.updateBrushPresetPro(state.activeBrushPresetName.orEmpty()) { reload() } },
                onRename = { inputText = state.activeBrushPresetName.orEmpty(); dialogMode = "rename" },
                onDelete = { dialogMode = "delete" },
                onDefineFromSel = { inputText = "Özel Fırça"; dialogMode = "define" },
                onReset = { vm.resetBrushSettingsPro { reload() } }
            )
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                BRUSH_LIBRARY_TABS.forEachIndexed { idx, label ->
                    PaintCtxChip(label, selectedTab == idx) { selectedTab = idx }
                }
            }
            LazyColumn(
                modifier = Modifier.fillMaxWidth().weight(1f, fill = false),
                verticalArrangement = Arrangement.spacedBy(7.dp)
            ) {
                items(filtered, key = { it.first }) { (name, isCustom, cat) ->
                    val categoryTag = classifyBrushCategory(name, cat, isCustom)
                    LaunchedEffect(name) {
                        if (!previewCache.containsKey(name)) {
                            previewCache[name] = null
                            vm.renderBrushPresetPreviewAsync(name, 280, 56) { bmp ->
                                previewCache[name] = bmp
                            }
                        }
                    }
                    PaintBrushVisualCard(
                        name = name,
                        categoryTag = categoryTag,
                        preview = previewCache[name],
                        selected = name == state.activeBrushPresetName.orEmpty(),
                        onPick = {
                            PaintMotionTokens.performSnapHaptic(view)
                            vm.setTool(ActiveTool.BRUSH)
                            vm.selectBrushPresetPro(name) { reload() }
                            onDismiss()
                        }
                    )
                }
            }
        }
    }

    PaintBrushLibraryDialog(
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
private fun PaintBrushVisualCard(
    name: String,
    categoryTag: String,
    preview: ImageBitmap?,
    selected: Boolean,
    onPick: () -> Unit
) {
    val borderCol = if (selected) Color(0xFFE5A93C) else StudioDesignTokens.HairlineBorder
    val bgCol = if (selected) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .paintPressScale()
            .clip(RoundedCornerShape(12.dp))
            .background(bgCol)
            .border(if (selected) 1.5.dp else 1.dp, borderCol, RoundedCornerShape(12.dp))
            .clickable(onClick = onPick)
            .padding(horizontal = 10.dp, vertical = 7.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = name,
                fontSize = 11.5.sp,
                fontWeight = FontWeight.SemiBold,
                color = if (selected) Color(0xFFE5A93C) else StudioDesignTokens.TextPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
            Text(
                text = categoryTag,
                fontSize = 9.5.sp,
                color = StudioDesignTokens.TextMuted,
                maxLines = 1
            )
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(44.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(Color(0xFF14161C)),
            contentAlignment = Alignment.Center
        ) {
            if (preview != null) {
                Image(
                    bitmap = preview,
                    contentDescription = name,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize().padding(horizontal = 4.dp, vertical = 2.dp)
                )
            } else {
                Text("Önizleme hazırlanıyor...", fontSize = 9.5.sp, color = StudioDesignTokens.TextMuted)
            }
        }
    }
}

@Composable
private fun PaintBrushLibraryManageRow(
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
private fun PaintBrushLibraryDialog(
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
        confirmButton = { TextButton(onClick = { onConfirm(activeMode) }) { Text("Tamam") } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("İptal") } }
    )
}
