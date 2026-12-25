package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.data.QualityProfile
import com.kastamonushop.app.data.QualitySettingsStore
import com.kastamonushop.app.viewmodel.RecentCanvasSize

internal data class CanvasPresetSpec(
    val title: String,
    val subtitle: String,
    val width: Int,
    val height: Int
)

internal val HOME_CANVAS_PRESETS = listOf(
    CanvasPresetSpec("Instagram Post (4:5)", "1080 × 1350 · Dikey", 1080, 1350),
    CanvasPresetSpec("Reels / Story (9:16)", "1080 × 1920 · Tam Ekran", 1080, 1920),
    CanvasPresetSpec("YouTube Kapak (16:9)", "1280 × 720 · HD", 1280, 720),
    CanvasPresetSpec("Logo / Kare HD (1:1)", "2048 × 2048 · Yüksek", 2048, 2048),
    CanvasPresetSpec("A4 Baskı (300 DPI)", "2480 × 3508 · Baskı", 2480, 3508),
    CanvasPresetSpec("Kartvizit (300 DPI)", "1050 × 600 · Baskı", 1050, 600)
)

@Composable
internal fun QualitySettingsDialog(
    versionLabel: String,
    currentProfile: QualityProfile,
    currentHistoryLimit: Int,
    onSelect: (QualityProfile) -> Unit,
    onSelectHistoryLimit: (Int) -> Unit,
    onDismiss: () -> Unit
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = StudioDesignTokens.Surface1,
        title = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(
                            imageVector = StudioIcons.TuneSliders,
                            contentDescription = null,
                            tint = StudioDesignTokens.Accent,
                            modifier = Modifier.size(20.dp)
                        )
                        Text(
                            text = "Stüdyo Ayarları",
                            color = StudioDesignTokens.TextPrimary,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold
                        )
                    }
                    Surface(
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                        color = StudioDesignTokens.Surface2,
                        border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                    ) {
                        Text(
                            text = versionLabel,
                            color = StudioDesignTokens.Accent,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
                        )
                    }
                }
                Text(
                    text = "Aktif: ${currentProfile.labelTr.substringBefore(" (")} · $currentHistoryLimit Geri Alma",
                    color = StudioDesignTokens.TextMuted,
                    fontSize = 11.sp
                )
            }
        },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(
                    text = "Canlı önizleme keskinliğini ve bellek tavanını cihazına göre seçebilirsin. Dışa aktarma her zaman tam çözünürlükte yapılır.",
                    color = StudioDesignTokens.TextSecondary,
                    fontSize = 12.sp
                )
                QualityProfile.entries.forEach { profile ->
                    val selected = profile == currentProfile
                    Surface(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                            .clickable { onSelect(profile) },
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                        color = if (selected) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2,
                        border = BorderStroke(
                            width = if (selected) 1.5.dp else 1.dp,
                            color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder
                        )
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            RadioButton(
                                selected = selected,
                                onClick = { onSelect(profile) },
                                colors = RadioButtonDefaults.colors(
                                    selectedColor = StudioDesignTokens.Accent,
                                    unselectedColor = StudioDesignTokens.TextMuted
                                )
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = profile.labelTr,
                                    color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold
                                )
                                Text(
                                    text = profile.subtitleTr,
                                    color = StudioDesignTokens.TextMuted,
                                    fontSize = 11.sp
                                )
                            }
                        }
                    }
                }
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = "Geri Alma Limiti (Bağımsız)",
                    color = StudioDesignTokens.TextPrimary,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    text = "Önizleme kalitesinden bağımsız olarak kaç geri alma adımı saklanacağını seç.",
                    color = StudioDesignTokens.TextMuted,
                    fontSize = 11.sp
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    QualitySettingsStore.HISTORY_LIMIT_OPTIONS.forEach { steps ->
                        val active = steps == currentHistoryLimit
                        Surface(
                            modifier = Modifier
                                .weight(1f)
                                .height(38.dp)
                                .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                                .clickable { onSelectHistoryLimit(steps) },
                            shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                            color = if (active) StudioDesignTokens.Accent else StudioDesignTokens.Surface2,
                            border = BorderStroke(1.dp, if (active) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(
                                    text = "$steps",
                                    color = if (active) Color(0xFF0B0B0E) else StudioDesignTokens.TextPrimary,
                                    fontSize = 12.sp,
                                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium
                                )
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Tamam", color = StudioDesignTokens.Accent, fontWeight = FontWeight.Bold)
            }
        }
    )
}

@Composable
internal fun NewCanvasPresetDialog(
    maxCanvasEdge: Int,
    customPresets: List<Triple<String, Int, Int>> = emptyList(),
    recentSizes: List<RecentCanvasSize> = emptyList(),
    onSavePreset: (String, Int, Int) -> Unit = { _, _, _ -> },
    onRenamePreset: (String, String) -> Unit = { _, _ -> },
    onDeletePreset: (String) -> Unit = {},
    onSelect: (Int, Int, String) -> Unit,
    onDismiss: () -> Unit
) {
    val cap = maxCanvasEdge.coerceIn(1024, 8192)
    var customW by remember { mutableStateOf("1920") }
    var customH by remember { mutableStateOf("1080") }
    var presetName by remember { mutableStateOf("") }
    var renamingPreset by remember { mutableStateOf<String?>(null) }
    var renameText by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = StudioDesignTokens.Surface1,
        title = {
            Text(
                text = "Yeni Proje · Tuval Boyutu",
                color = StudioDesignTokens.TextPrimary,
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold
            )
        },
        text = {
            Column(
                modifier = Modifier
                    .heightIn(max = 420.dp)
                    .imePadding()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                if (recentSizes.isNotEmpty()) {
                    Text(
                        text = "Son Kullanılan Boyutlar",
                        color = StudioDesignTokens.Accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        recentSizes.take(8).forEach { rc ->
                            Surface(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                                    .clickable { onSelect(rc.width, rc.height, "${rc.width}×${rc.height}") },
                                shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                                color = StudioDesignTokens.Surface2,
                                border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                            ) {
                                Text(
                                    text = "${rc.width}×${rc.height}",
                                    color = StudioDesignTokens.TextPrimary,
                                    fontSize = 11.5.sp,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)
                                )
                            }
                        }
                    }
                    HorizontalDivider(color = StudioDesignTokens.HairlineBorder)
                }
                if (renamingPreset != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = renameText,
                            onValueChange = { renameText = it.take(32) },
                            label = { Text("Yeni şablon adı", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier
                                .imePadding()
                                .weight(1f)
                        )
                        Button(
                            onClick = {
                                val old = renamingPreset
                                val nw = renameText.trim()
                                if (old != null && nw.isNotEmpty()) onRenamePreset(old, nw)
                                renamingPreset = null
                                renameText = ""
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("Kaydet", fontSize = 11.sp)
                        }
                    }
                }
                if (customPresets.isNotEmpty()) {
                    Text(
                        text = "Özel Şablonlarım",
                        color = StudioDesignTokens.Accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                    customPresets.forEach { (pName, pw, ph) ->
                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                                .clickable { onSelect(pw, ph, pName) },
                            shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                            color = StudioDesignTokens.Surface2,
                            border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                        ) {
                            Row(
                                modifier = Modifier.padding(start = 12.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = pName,
                                        color = StudioDesignTokens.TextPrimary,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.Medium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                    Text("$pw × $ph px", color = StudioDesignTokens.TextMuted, fontSize = 11.sp)
                                }
                                IconButton(
                                    onClick = {
                                        renamingPreset = pName
                                        renameText = pName
                                    },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Edit, contentDescription = "Yeniden Adlandır", tint = Color(0xFF93C5FD), modifier = Modifier.size(18.dp))
                                }
                                IconButton(
                                    onClick = { onDeletePreset(pName) },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Delete, contentDescription = "Şablonu Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(18.dp))
                                }
                            }
                        }
                    }
                    HorizontalDivider(color = StudioDesignTokens.HairlineBorder)
                }
                HOME_CANVAS_PRESETS.forEach { preset ->
                    Surface(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                            .clickable { onSelect(preset.width, preset.height, preset.title) },
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                        color = StudioDesignTokens.Surface2
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = preset.title,
                                color = StudioDesignTokens.TextPrimary,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium
                            )
                            Text(
                                text = preset.subtitle,
                                color = StudioDesignTokens.TextMuted,
                                fontSize = 11.sp
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Özel Boyut (px · maks ${cap}px)",
                    color = StudioDesignTokens.TextSecondary,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = customW,
                        onValueChange = { customW = it.filter(Char::isDigit).take(4) },
                        label = { Text("Genişlik", fontSize = 11.sp) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier
                            .imePadding()
                            .weight(1f)
                    )
                    OutlinedTextField(
                        value = customH,
                        onValueChange = { customH = it.filter(Char::isDigit).take(4) },
                        label = { Text("Yükseklik", fontSize = 11.sp) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f)
                    )
                    Button(
                        onClick = {
                            val w = (customW.toIntOrNull() ?: 1920).coerceIn(128, cap)
                            val h = (customH.toIntOrNull() ?: 1080).coerceIn(128, cap)
                            onSelect(w, h, presetName.trim().ifBlank { "Özel ${w}x${h}" })
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = StudioDesignTokens.Accent,
                            contentColor = Color(0xFF0B0B0E)
                        ),
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusSm)
                    ) {
                        Text("Oluştur", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = presetName,
                        onValueChange = { presetName = it.take(32) },
                        label = { Text("Şablon Adı (isteğe bağlı)", fontSize = 11.sp) },
                        singleLine = true,
                        modifier = Modifier
                            .imePadding()
                            .weight(1f)
                    )
                    OutlinedButton(
                        onClick = {
                            val w = (customW.toIntOrNull() ?: 1920).coerceIn(128, cap)
                            val h = (customH.toIntOrNull() ?: 1080).coerceIn(128, cap)
                            val nm = presetName.trim().ifBlank { "Şablon ${w}x${h}" }
                            onSavePreset(nm, w, h)
                            presetName = ""
                        },
                        modifier = Modifier.heightIn(min = 44.dp),
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusSm)
                    ) {
                        Text("Kaydet", fontSize = 11.5.sp, color = StudioDesignTokens.Accent)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Kapat", color = StudioDesignTokens.TextMuted)
            }
        }
    )
}
