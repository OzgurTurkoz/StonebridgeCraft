package com.kastamonushop.app

import android.content.Context
import android.graphics.Color as AndroidColor
import android.widget.Toast
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject

private const val TEXT_PALETTES_PREFS = "stonebridge_text_palettes_v1"
private const val TEXT_PALETTES_KEY = "custom_palettes_json_v1"
private const val PALETTE_ID_SAVED = "__saved__"
private const val PALETTE_ID_CLASSIC = "__classic__"
private const val PALETTE_ID_CINEMA = "__cinema__"

internal data class CustomTextPalette(
    val id: String,
    val name: String,
    val colors: List<String>
)

internal val CLASSIC_CONTRAST_PALETTE_COLORS: List<String> = listOf(
    "#FFFFFF", "#F5F5F4", "#D6D3D1", "#52525B", "#18181B", "#000000",
    "#F59E0B", "#DC2626", "#2563EB", "#059669", "#7C3AED", "#E11D48"
)

internal val CINEMATIC_WARM_PALETTE_COLORS: List<String> = listOf(
    "#FFFBEB", "#FDE68A", "#D97706", "#9A3412", "#7F1D1D", "#1C1917",
    "#0F172A", "#1E3A8A", "#0E7490", "#065F46", "#F4EDE4", "#C8A97E"
)

private val HEX_6_REGEX = Regex("^#[0-9A-F]{6}$")

private fun normalizeHex6(raw: String): String? {
    val clean = raw.trim().uppercase()
    val withHash = if (clean.startsWith("#")) clean else "#$clean"
    return withHash.takeIf { HEX_6_REGEX.matches(it) }
}

internal object TextPaletteStore {
    val savedColors = mutableStateListOf<String>()
    val customPalettes = mutableStateListOf<CustomTextPalette>()
    private var loaded = false

    fun ensureLoaded(context: Context) {
        if (loaded) return
        loaded = true
        reload(context)
    }

    fun reload(context: Context) {
        savedColors.clear()
        savedColors.addAll(loadFavoriteColors(context))
        customPalettes.clear()
        customPalettes.addAll(readCustomPalettes(context))
    }

    fun addOrPromoteSavedColor(context: Context, hex: String): Boolean {
        ensureLoaded(context)
        val norm = normalizeHex6(hex) ?: return false
        val existed = savedColors.any { it.equals(norm, ignoreCase = true) }
        savedColors.removeAll { it.equals(norm, ignoreCase = true) }
        savedColors.add(0, norm)
        if (savedColors.size > 36) {
            while (savedColors.size > 36) savedColors.removeAt(savedColors.lastIndex)
        }
        saveFavoriteColors(context, savedColors.toList())
        return !existed
    }

    fun toggleSavedColor(context: Context, hex: String): Boolean {
        ensureLoaded(context)
        val norm = normalizeHex6(hex) ?: return false
        val idx = savedColors.indexOfFirst { it.equals(norm, ignoreCase = true) }
        return if (idx >= 0) {
            savedColors.removeAt(idx)
            saveFavoriteColors(context, savedColors.toList())
            false
        } else {
            savedColors.add(0, norm)
            saveFavoriteColors(context, savedColors.toList())
            true
        }
    }

    fun removeSavedColor(context: Context, hex: String) {
        ensureLoaded(context)
        val norm = normalizeHex6(hex) ?: return
        if (savedColors.removeAll { it.equals(norm, ignoreCase = true) }) {
            saveFavoriteColors(context, savedColors.toList())
        }
    }

    fun createPalette(context: Context, name: String, initialColor: String?): CustomTextPalette? {
        ensureLoaded(context)
        val trimmed = name.trim().take(24)
        if (trimmed.isEmpty()) return null
        val seed = initialColor?.let(::normalizeHex6)?.let { listOf(it) } ?: emptyList()
        val palette = CustomTextPalette(
            id = "pal_${System.currentTimeMillis()}",
            name = trimmed,
            colors = seed
        )
        customPalettes.add(palette)
        persistCustomPalettes(context)
        return palette
    }

    fun toggleColorInPalette(context: Context, paletteId: String, hex: String): Boolean {
        ensureLoaded(context)
        val norm = normalizeHex6(hex) ?: return false
        val idx = customPalettes.indexOfFirst { it.id == paletteId }
        if (idx < 0) return false
        val pal = customPalettes[idx]
        val has = pal.colors.any { it.equals(norm, ignoreCase = true) }
        val nextColors = if (has) {
            pal.colors.filterNot { it.equals(norm, ignoreCase = true) }
        } else {
            listOf(norm) + pal.colors
        }
        customPalettes[idx] = pal.copy(colors = nextColors)
        persistCustomPalettes(context)
        return !has
    }

    fun removeColorFromPalette(context: Context, paletteId: String, hex: String) {
        ensureLoaded(context)
        val norm = normalizeHex6(hex) ?: return
        val idx = customPalettes.indexOfFirst { it.id == paletteId }
        if (idx < 0) return
        val pal = customPalettes[idx]
        val next = pal.colors.filterNot { it.equals(norm, ignoreCase = true) }
        if (next.size != pal.colors.size) {
            customPalettes[idx] = pal.copy(colors = next)
            persistCustomPalettes(context)
        }
    }

    fun deletePalette(context: Context, paletteId: String) {
        ensureLoaded(context)
        if (customPalettes.removeAll { it.id == paletteId }) {
            persistCustomPalettes(context)
        }
    }

    private fun readCustomPalettes(context: Context): List<CustomTextPalette> {
        val prefs = context.getSharedPreferences(TEXT_PALETTES_PREFS, Context.MODE_PRIVATE)
        val raw = prefs.getString(TEXT_PALETTES_KEY, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            val out = ArrayList<CustomTextPalette>(arr.length())
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val id = obj.optString("id").trim()
                val name = obj.optString("name").trim()
                if (id.isEmpty() || name.isEmpty()) continue
                val colArr = obj.optJSONArray("colors")
                val cols = ArrayList<String>()
                if (colArr != null) {
                    for (j in 0 until colArr.length()) {
                        normalizeHex6(colArr.optString(j))?.let { c ->
                            if (cols.none { it.equals(c, ignoreCase = true) }) cols.add(c)
                        }
                    }
                }
                out.add(CustomTextPalette(id = id, name = name, colors = cols))
            }
            out
        }.getOrDefault(emptyList())
    }

    private fun persistCustomPalettes(context: Context) {
        val arr = JSONArray()
        customPalettes.forEach { pal ->
            val obj = JSONObject()
            obj.put("id", pal.id)
            obj.put("name", pal.name)
            val colArr = JSONArray()
            pal.colors.forEach { colArr.put(it) }
            obj.put("colors", colArr)
            arr.put(obj)
        }
        val prefs = context.getSharedPreferences(TEXT_PALETTES_PREFS, Context.MODE_PRIVATE)
        prefs.edit().putString(TEXT_PALETTES_KEY, arr.toString()).apply()
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun ProTextColorPaletteRow(
    selectedHex: String,
    onSelect: (String) -> Unit
) {
    val context = LocalContext.current
    LaunchedEffect(Unit) {
        TextPaletteStore.ensureLoaded(context)
    }

    var activePaletteId by remember { mutableStateOf(PALETTE_ID_CLASSIC) }
    var showCreateDialog by remember { mutableStateOf(false) }
    var newPaletteName by remember { mutableStateOf("") }
    var deletePaletteTarget by remember { mutableStateOf<CustomTextPalette?>(null) }

    val customList = TextPaletteStore.customPalettes
    val savedList = TextPaletteStore.savedColors

    if (activePaletteId != PALETTE_ID_SAVED &&
        activePaletteId != PALETTE_ID_CLASSIC &&
        activePaletteId != PALETTE_ID_CINEMA &&
        customList.none { it.id == activePaletteId }
    ) {
        activePaletteId = PALETTE_ID_CLASSIC
    }

    val activeCustom = customList.firstOrNull { it.id == activePaletteId }
    val isEditablePalette = activePaletteId == PALETTE_ID_SAVED || activeCustom != null
    val displayColors: List<String> = when (activePaletteId) {
        PALETTE_ID_SAVED -> savedList.toList()
        PALETTE_ID_CLASSIC -> CLASSIC_CONTRAST_PALETTE_COLORS
        PALETTE_ID_CINEMA -> CINEMATIC_WARM_PALETTE_COLORS
        else -> activeCustom?.colors ?: CLASSIC_CONTRAST_PALETTE_COLORS
    }

    val normSelected = normalizeHex6(selectedHex)
    val isSelectedInTarget = if (activeCustom != null) {
        normSelected != null && activeCustom.colors.any { it.equals(normSelected, ignoreCase = true) }
    } else {
        normSelected != null && savedList.any { it.equals(normSelected, ignoreCase = true) }
    }

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        FadedHorizontalRow(spacedBy = 6.dp) {
            PaletteChip(
                label = "Kayıtlılarım",
                selected = activePaletteId == PALETTE_ID_SAVED,
                onClick = { activePaletteId = PALETTE_ID_SAVED }
            )
            PaletteChip(
                label = "Klasik",
                selected = activePaletteId == PALETTE_ID_CLASSIC,
                onClick = { activePaletteId = PALETTE_ID_CLASSIC }
            )
            PaletteChip(
                label = "Sinematik",
                selected = activePaletteId == PALETTE_ID_CINEMA,
                onClick = { activePaletteId = PALETTE_ID_CINEMA }
            )
            customList.forEach { pal ->
                PaletteChip(
                    label = pal.name,
                    selected = activePaletteId == pal.id,
                    onClick = { activePaletteId = pal.id },
                    onLongClick = { deletePaletteTarget = pal }
                )
            }
            PaletteChip(
                label = "+ Yeni Palet",
                selected = false,
                accent = true,
                onClick = {
                    newPaletteName = ""
                    showCreateDialog = true
                }
            )
        }

        FadedHorizontalRow(spacedBy = 4.dp) {
            RainbowColorWheelTrigger(
                currentHex = selectedHex,
                sizeDp = 28.dp,
                onPickHex = { picked ->
                    TextPaletteStore.addOrPromoteSavedColor(context, picked)
                    onSelect(picked)
                }
            )

            // '+' button: saves/toggles active color into selected custom palette or Kayıtlılarım
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .combinedClickable(
                        onClick = {
                            val targetHex = normSelected ?: return@combinedClickable
                            if (activeCustom != null) {
                                val added = TextPaletteStore.toggleColorInPalette(context, activeCustom.id, targetHex)
                                val msg = if (added) "${activeCustom.name} paletine eklendi" else "${activeCustom.name} paletinden çıkarıldı"
                                Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
                            } else {
                                val added = TextPaletteStore.toggleSavedColor(context, targetHex)
                                val msg = if (added) "Kayıtlılarım'a eklendi" else "Kayıtlılarım'dan çıkarıldı"
                                Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
                            }
                        }
                    ),
                contentAlignment = Alignment.Center
            ) {
                Box(
                    modifier = Modifier
                        .size(26.dp)
                        .clip(CircleShape)
                        .background(if (isSelectedInTarget) StudioV2Colors.Amber.copy(alpha = 0.22f) else Color(0xFF2A2E38))
                        .border(
                            width = 1.2.dp,
                            color = if (isSelectedInTarget) StudioV2Colors.Amber else Color(0x77FFFFFF),
                            shape = CircleShape
                        ),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = if (isSelectedInTarget) Icons.Default.Check else Icons.Default.Add,
                        contentDescription = if (isSelectedInTarget) "Kayıtlı Renk" else "Rengi Kaydet",
                        tint = if (isSelectedInTarget) StudioV2Colors.Amber else Color.White,
                        modifier = Modifier.size(15.dp)
                    )
                }
            }

            if (normSelected != null && displayColors.none { it.equals(normSelected, ignoreCase = true) }) {
                val activeCol = remember(normSelected) {
                    runCatching { Color(AndroidColor.parseColor(normSelected)) }.getOrDefault(Color.White)
                }
                val activeLuma = 0.299f * activeCol.red + 0.587f * activeCol.green + 0.114f * activeCol.blue
                val activeIsDark = activeLuma < 0.18f
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(CircleShape)
                        .combinedClickable(onClick = { onSelect(normSelected) }),
                    contentAlignment = Alignment.Center
                ) {
                    Box(
                        modifier = Modifier
                            .size(26.dp)
                            .clip(CircleShape)
                            .background(activeCol)
                            .border(2.dp, StudioDesignTokens.Accent, CircleShape),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = Icons.Default.Check,
                            contentDescription = "Seçili Renk",
                            tint = if (activeIsDark) Color.White else Color(0xFF111215),
                            modifier = Modifier.size(13.dp)
                        )
                    }
                }
            }

            displayColors.forEach { hex ->
                val col = remember(hex) {
                    runCatching { Color(AndroidColor.parseColor(hex)) }.getOrDefault(Color.White)
                }
                val sel = selectedHex.equals(hex, ignoreCase = true)
                val luma = 0.299f * col.red + 0.587f * col.green + 0.114f * col.blue
                val isDarkSwatch = luma < 0.18f
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(CircleShape)
                        .combinedClickable(
                            onClick = { onSelect(hex) },
                            onLongClick = if (isEditablePalette) {
                                {
                                    if (activeCustom != null) {
                                        TextPaletteStore.removeColorFromPalette(context, activeCustom.id, hex)
                                    } else {
                                        TextPaletteStore.removeSavedColor(context, hex)
                                    }
                                    Toast.makeText(context, "Renk kaldırıldı", Toast.LENGTH_SHORT).show()
                                }
                            } else {
                                null
                            }
                        ),
                    contentAlignment = Alignment.Center
                ) {
                    Box(
                        modifier = Modifier
                            .size(26.dp)
                            .clip(CircleShape)
                            .background(col)
                            .border(
                                width = if (sel) 2.dp else if (isDarkSwatch) 1.2.dp else 1.dp,
                                color = when {
                                    sel -> StudioDesignTokens.Accent
                                    isDarkSwatch -> Color(0x66FFFFFF)
                                    else -> Color(0x55FFFFFF)
                                },
                                shape = CircleShape
                            ),
                        contentAlignment = Alignment.Center
                    ) {
                        if (sel) {
                            Icon(
                                imageVector = Icons.Default.Check,
                                contentDescription = "Seçili Renk",
                                tint = if (isDarkSwatch) Color.White else Color(0xFF111215),
                                modifier = Modifier.size(13.dp)
                            )
                        }
                    }
                }
            }
        }
    }

    if (showCreateDialog) {
        AlertDialog(
            onDismissRequest = { showCreateDialog = false },
            containerColor = Color(0xFF1F222A),
            title = { Text("Yeni Renk Paleti", color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 16.sp) },
            text = {
                OutlinedTextField(
                    value = newPaletteName,
                    onValueChange = { if (it.length <= 24) newPaletteName = it },
                    singleLine = true,
                    placeholder = { Text("Örn: Kapak Renklerim", color = StudioV2Colors.TextMuted) }
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val created = TextPaletteStore.createPalette(context, newPaletteName, selectedHex)
                        if (created != null) {
                            activePaletteId = created.id
                            showCreateDialog = false
                        }
                    }
                ) {
                    Text("Oluştur", color = StudioV2Colors.Amber, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showCreateDialog = false }) {
                    Text("İptal", color = StudioV2Colors.TextMuted)
                }
            }
        )
    }

    val toDelete = deletePaletteTarget
    if (toDelete != null) {
        AlertDialog(
            onDismissRequest = { deletePaletteTarget = null },
            containerColor = Color(0xFF1F222A),
            title = { Text("Paleti Sil", color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 16.sp) },
            text = { Text("\"${toDelete.name}\" paleti silinsin mi?", color = StudioV2Colors.TextPrimary, fontSize = 13.sp) },
            confirmButton = {
                TextButton(
                    onClick = {
                        TextPaletteStore.deletePalette(context, toDelete.id)
                        if (activePaletteId == toDelete.id) activePaletteId = PALETTE_ID_CLASSIC
                        deletePaletteTarget = null
                    }
                ) {
                    Text("Sil", color = Color(0xFFEF4444), fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { deletePaletteTarget = null }) {
                    Text("İptal", color = StudioV2Colors.TextMuted)
                }
            }
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun PaletteChip(
    label: String,
    selected: Boolean,
    accent: Boolean = false,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)? = null
) {
    Box(
        modifier = Modifier
            .defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
        contentAlignment = Alignment.Center
    ) {
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(10.dp))
                .background(
                    when {
                        selected -> StudioV2Colors.Amber.copy(alpha = 0.22f)
                        else -> Color(0xFF232732)
                    }
                )
                .border(
                    width = 1.dp,
                    color = when {
                        selected -> StudioV2Colors.Amber
                        accent -> StudioV2Colors.Amber.copy(alpha = 0.55f)
                        else -> Color(0x33FFFFFF)
                    },
                    shape = RoundedCornerShape(10.dp)
                )
                .padding(horizontal = 10.dp, vertical = 5.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(
                text = label,
                fontSize = 10.5.sp,
                fontWeight = if (selected || accent) FontWeight.SemiBold else FontWeight.Medium,
                color = when {
                    selected || accent -> StudioV2Colors.Amber
                    else -> StudioV2Colors.TextPrimary
                }
            )
        }
    }
}
