package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.BUILTIN_PAINT_LOOKS
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.PaintLookPreset
import com.kastamonushop.app.viewmodel.PaintRecipeItem
import com.kastamonushop.app.viewmodel.addColorToSwatchGroupAsync
import com.kastamonushop.app.viewmodel.applyPaintLookPreset
import com.kastamonushop.app.viewmodel.createSwatchGroupAsync
import com.kastamonushop.app.viewmodel.listPaintRecipes
import com.kastamonushop.app.viewmodel.listSwatchGroupsAsync
import com.kastamonushop.app.viewmodel.savePaintRecipeJson
import com.kastamonushop.app.viewmodel.updateBrush
import uniffi.kastamonushop_ffi.SwatchGroupSummary

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun PaintLooksAndRecipesSheet(
    vm: EditorViewModel,
    state: EditorUiState,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    var recipes by remember { mutableStateOf<List<PaintRecipeItem>>(emptyList()) }
    var swatchGroups by remember { mutableStateOf<List<SwatchGroupSummary>>(emptyList()) }
    var selectedLook by remember { mutableStateOf(BUILTIN_PAINT_LOOKS.first()) }

    LaunchedEffect(Unit) {
        recipes = listPaintRecipes(context)
        vm.listSwatchGroupsAsync { swatchGroups = it }
    }

    Surface(
        modifier = modifier.widthIn(max = 360.dp).fillMaxWidth().heightIn(max = 440.dp),
        shape = RoundedCornerShape(16.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder),
        tonalElevation = 10.dp
    ) {
        Column(
            modifier = Modifier.padding(12.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Text("Görünümler, Reçeteler & Paletler", color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Icon(Icons.Default.Close, "Kapat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(18.dp).clickable(onClick = onDismiss))
            }
            Text("Hazır Görünümler (8 Look)", color = StudioDesignTokens.TextSecondary, fontSize = 10.sp)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                BUILTIN_PAINT_LOOKS.forEach { look ->
                    LookChip(look.name, selectedLook.id == look.id) {
                        selectedLook = look
                        vm.applyPaintLookPreset(look)
                    }
                }
            }
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Text("Kayıtlı Reçeteler (${recipes.size})", color = StudioDesignTokens.TextSecondary, fontSize = 10.sp)
                LookChip("+ Reçete Kaydet", false) {
                    val item = PaintRecipeItem(
                        fileName = "",
                        name = "${selectedLook.name} #${recipes.size + 1}",
                        exposure = selectedLook.exposure,
                        contrast = selectedLook.contrast,
                        saturation = selectedLook.saturation,
                        temperature = selectedLook.temperature,
                        vignette = selectedLook.vignette
                    )
                    if (savePaintRecipeJson(context, item)) {
                        recipes = listPaintRecipes(context)
                    }
                }
            }
            if (recipes.isNotEmpty()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    recipes.take(8).forEach { rec ->
                        LookChip(rec.name, false) {
                            vm.applyPaintLookPreset(
                                PaintLookPreset(rec.fileName, rec.name, rec.exposure, rec.contrast, rec.saturation, rec.temperature, rec.vignette)
                            )
                        }
                    }
                }
            }
            SwatchGroupSection(
                groups = swatchGroups,
                activeColorHex = state.colorHex,
                onCreateGroup = { vm.createSwatchGroupAsync("Palet ${swatchGroups.size + 1}") { swatchGroups = it } },
                onAddActiveColor = { grp -> vm.addColorToSwatchGroupAsync(grp, state.colorHex) { swatchGroups = it } },
                onPickColor = { hex -> vm.updateBrush(colorHex = hex) }
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SwatchGroupSection(
    groups: List<SwatchGroupSummary>,
    activeColorHex: String,
    onCreateGroup: () -> Unit,
    onAddActiveColor: (String) -> Unit,
    onPickColor: (String) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Text("Özel Palet Grupları (${groups.size})", color = StudioDesignTokens.TextSecondary, fontSize = 10.sp)
            LookChip("+ Yeni Grup", false, onCreateGroup)
        }
        groups.take(4).forEach { grp ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(grp.name, color = StudioDesignTokens.TextPrimary, fontSize = 10.5.sp, fontWeight = FontWeight.Medium)
                Icon(
                    Icons.Default.Add,
                    contentDescription = "Aktif rengi ($activeColorHex) ekle",
                    tint = StudioDesignTokens.Accent,
                    modifier = Modifier.size(16.dp).clickable { onAddActiveColor(grp.name) }
                )
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                grp.colorsHex.take(12).forEach { hex ->
                    Box(
                        modifier = Modifier
                            .size(18.dp)
                            .clip(CircleShape)
                            .background(parseHexColorSafe(hex))
                            .border(1.dp, StudioDesignTokens.HairlineBorder, CircleShape)
                            .clickable { onPickColor(hex) }
                    )
                }
            }
        }
    }
}

@Composable
private fun LookChip(label: String, active: Boolean, onClick: () -> Unit) {
    Text(
        text = label,
        color = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
        fontSize = 10.5.sp,
        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .background(if (active) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2)
            .border(1.dp, if (active) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder, RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 5.dp)
    )
}
