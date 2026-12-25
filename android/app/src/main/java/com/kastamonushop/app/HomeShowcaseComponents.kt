package com.kastamonushop.app

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.data.ProjectDraftItem
import com.kastamonushop.app.data.SavedPhotoItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private fun decodeRgb565Bitmap(path: String): ImageBitmap? {
    return runCatching {
        val opts = BitmapFactory.Options().apply {
            inPreferredConfig = Bitmap.Config.RGB_565
        }
        BitmapFactory.decodeFile(path, opts)?.asImageBitmap()
    }.getOrNull()
}

internal fun formatSavedDisplayName(raw: String): String {
    val trimmed = raw.trim()
    return when {
        trimmed.equals("autosave_latest", ignoreCase = true) -> "Otomatik Yedek"
        trimmed.startsWith("IMG_", ignoreCase = true) || trimmed.startsWith("IMG-", ignoreCase = true) -> "Fotoğraf"
        else -> trimmed
    }
}

internal fun Modifier.studioPressScale(onClick: () -> Unit): Modifier = composed {
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val haptic = LocalHapticFeedback.current
    val scale by animateFloatAsState(
        targetValue = if (pressed) 0.965f else 1f,
        animationSpec = spring(
            dampingRatio = Spring.DampingRatioMediumBouncy,
            stiffness = Spring.StiffnessMediumLow
        ),
        label = "studioPressScale"
    )
    this
        .graphicsLayer {
            scaleX = scale
            scaleY = scale
        }
        .clickable(
            interactionSource = interactionSource,
            indication = null,
            onClick = {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                onClick()
            }
        )
}

@Composable
internal fun HomeHeroStudioCard(
    latestPhoto: SavedPhotoItem?,
    fonts: StudioFontFamilies,
    onPickPhoto: () -> Unit
) {
    val heroThumb by produceState<ImageBitmap?>(initialValue = null, key1 = latestPhoto?.thumbPath) {
        value = withContext(Dispatchers.IO) {
            latestPhoto?.thumbPath?.let(::decodeRgb565Bitmap)
        }
    }

    val shape = RoundedCornerShape(24.dp)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(184.dp)
            .studioPressScale(onClick = onPickPhoto)
            .clip(shape)
            .background(
                Brush.linearGradient(
                    colors = listOf(Color(0xFF1F1A14), Color(0xFF14151A), Color(0xFF0B0B0E)),
                    start = Offset(0f, 0f),
                    end = Offset(900f, 600f)
                )
            )
            .border(1.dp, StudioDesignTokens.HairlineBorder, shape)
    ) {
        val bmp = heroThumb
        if (bmp != null) {
            Image(
                bitmap = bmp,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize()
            )
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(
                        Brush.verticalGradient(
                            colors = listOf(Color(0x380B0B0E), Color(0xEA0B0B0E))
                        )
                    )
            )
        } else {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(
                        Brush.radialGradient(
                            colors = listOf(Color(0x3AE8A85A), Color.Transparent),
                            center = Offset(760f, 60f),
                            radius = 520f
                        )
                    )
            )
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 18.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            Surface(
                shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                color = Color(0x8814151A),
                border = BorderStroke(1.dp, StudioDesignTokens.AccentBorder)
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Icon(
                        imageVector = StudioIcons.PhotoFramePlus,
                        contentDescription = null,
                        tint = StudioDesignTokens.Accent,
                        modifier = Modifier.size(13.dp)
                    )
                    Text(
                        text = "Stüdyo Tuvali",
                        color = StudioDesignTokens.Accent,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    Text(
                        text = "Fotoğrafını Stüdyoya Al",
                        fontFamily = fonts.displaySerif,
                        color = StudioDesignTokens.TextPrimary,
                        fontSize = 26.sp,
                        lineHeight = 30.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = "155+ araç, katmanlar ve çevrimdışı YZ hazır.",
                        color = StudioDesignTokens.TextSecondary,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }

                Surface(
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                    color = StudioDesignTokens.TextPrimary
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(
                            text = "Fotoğraf Seç",
                            color = Color(0xFF0B0B0E),
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.Bold
                        )
                        Icon(
                            imageVector = StudioIcons.ArrowRightThin,
                            contentDescription = null,
                            tint = Color(0xFF0B0B0E),
                            modifier = Modifier.size(14.dp)
                        )
                    }
                }
            }
        }
    }
}

@Composable
internal fun HomeCompactAutosaveStrip(
    onResume: () -> Unit,
    onDismiss: () -> Unit
) {
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = StudioDesignTokens.Surface1,
        border = BorderStroke(1.dp, StudioDesignTokens.AccentBorder),
        modifier = Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 58.dp)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Icon(
                imageVector = StudioIcons.RestoreHistory,
                contentDescription = null,
                tint = StudioDesignTokens.Accent,
                modifier = Modifier.size(18.dp)
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Kaldığın yerden devam et",
                    color = StudioDesignTokens.TextPrimary,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = "Otomatik yedek (.pcraft)",
                    color = StudioDesignTokens.TextMuted,
                    fontSize = 10.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            Button(
                onClick = onResume,
                colors = ButtonDefaults.buttonColors(
                    containerColor = StudioDesignTokens.Accent,
                    contentColor = Color(0xFF0B0B0E)
                ),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp),
                shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                modifier = Modifier.defaultMinSize(minHeight = 36.dp)
            ) {
                Text("Aç", fontSize = 12.sp, fontWeight = FontWeight.Bold)
            }
            Box(
                modifier = Modifier
                    .size(32.dp)
                    .clip(CircleShape)
                    .clickable(onClick = onDismiss),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = StudioIcons.CloseThin,
                    contentDescription = "Otomatik yedeği sil",
                    tint = StudioDesignTokens.TextMuted,
                    modifier = Modifier.size(15.dp)
                )
            }
        }
    }
}

@Composable
internal fun HomeQuickActionBar(
    onOpenNewCanvasDialog: () -> Unit,
    onQuickCreateCanvas: (Int, Int, String) -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        HomeQuickChip(
            label = "Yeni Proje & Şablon",
            accent = true,
            leadingIcon = StudioIcons.CanvasGridPlus,
            onClick = onOpenNewCanvasDialog
        )
        HomeQuickChip(
            label = "4:5 Post",
            accent = false,
            onClick = { onQuickCreateCanvas(1080, 1350, "Instagram Post (4:5)") }
        )
        HomeQuickChip(
            label = "9:16 Reels",
            accent = false,
            onClick = { onQuickCreateCanvas(1080, 1920, "Reels / Story (9:16)") }
        )
        HomeQuickChip(
            label = "1:1 Kare",
            accent = false,
            onClick = { onQuickCreateCanvas(2048, 2048, "Logo / Kare HD (1:1)") }
        )
    }
}

@Composable
private fun HomeQuickChip(
    label: String,
    accent: Boolean,
    leadingIcon: androidx.compose.ui.graphics.vector.ImageVector? = null,
    onClick: () -> Unit
) {
    val shape = RoundedCornerShape(14.dp)
    Surface(
        modifier = Modifier
            .defaultMinSize(minHeight = 44.dp)
            .studioPressScale(onClick = onClick),
        shape = shape,
        color = if (accent) StudioDesignTokens.Surface2 else StudioDesignTokens.Surface1,
        border = BorderStroke(
            width = 1.dp,
            color = if (accent) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder
        )
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 13.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (leadingIcon != null) {
                Icon(
                    imageVector = leadingIcon,
                    contentDescription = null,
                    tint = StudioDesignTokens.Accent,
                    modifier = Modifier.size(16.dp)
                )
                Spacer(modifier = Modifier.width(6.dp))
            }
            Text(
                text = label,
                color = if (accent) StudioDesignTokens.TextPrimary else StudioDesignTokens.TextSecondary,
                fontSize = 12.sp,
                fontWeight = if (accent) FontWeight.SemiBold else FontWeight.Medium
            )
        }
    }
}

@Composable
internal fun StudioProjectDraftCard(
    item: ProjectDraftItem,
    onClick: () -> Unit,
    onDelete: () -> Unit
) {
    val thumbBitmap by produceState<ImageBitmap?>(initialValue = null, key1 = item.thumbFile?.absolutePath) {
        value = withContext(Dispatchers.IO) {
            item.thumbFile?.absolutePath?.let(::decodeRgb565Bitmap)
        }
    }
    val shape = RoundedCornerShape(StudioDesignTokens.RadiusMd)
    Box(
        modifier = Modifier
            .aspectRatio(1.15f)
            .studioPressScale(onClick = onClick)
            .clip(shape)
            .background(StudioDesignTokens.Surface2)
            .border(1.dp, StudioDesignTokens.HairlineBorder, shape)
    ) {
        val bmp = thumbBitmap
        if (bmp != null) {
            Image(
                bitmap = bmp,
                contentDescription = item.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize()
            )
        } else {
            Icon(
                imageVector = StudioIcons.LayersStack,
                contentDescription = null,
                tint = StudioDesignTokens.TextMuted,
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(30.dp)
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .size(36.dp)
                .clickable(onClick = onDelete),
            contentAlignment = Alignment.Center
        ) {
            Box(
                modifier = Modifier
                    .size(24.dp)
                    .clip(CircleShape)
                    .background(Color(0x990B0B0E)),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = StudioIcons.CloseThin,
                    contentDescription = "Sil",
                    tint = Color.White,
                    modifier = Modifier.size(12.dp)
                )
            }
        }
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .background(
                    Brush.verticalGradient(
                        colors = listOf(Color.Transparent, Color(0xD90B0B0E))
                    )
                )
                .padding(start = 10.dp, end = 10.dp, top = 16.dp, bottom = 7.dp)
        ) {
            Text(
                text = item.title,
                color = StudioDesignTokens.TextPrimary,
                fontSize = 11.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                text = ".pcraft · ${item.sizeKb} KB",
                color = StudioDesignTokens.Accent,
                fontSize = 10.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
internal fun StudioSavedPhotoCard(
    item: SavedPhotoItem,
    onClick: () -> Unit,
    onDelete: () -> Unit
) {
    val thumbBitmap by produceState<ImageBitmap?>(initialValue = null, key1 = item.thumbPath) {
        value = withContext(Dispatchers.IO) {
            decodeRgb565Bitmap(item.thumbPath)
        }
    }
    val cleanName = remember(item.displayName) { formatSavedDisplayName(item.displayName) }
    val shape = RoundedCornerShape(StudioDesignTokens.RadiusMd)
    Box(
        modifier = Modifier
            .aspectRatio(1f)
            .studioPressScale(onClick = onClick)
            .clip(shape)
            .background(StudioDesignTokens.Surface2)
            .border(1.dp, StudioDesignTokens.HairlineBorder, shape)
    ) {
        val bmp = thumbBitmap
        if (bmp != null) {
            Image(
                bitmap = bmp,
                contentDescription = cleanName,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize()
            )
        } else {
            Icon(
                imageVector = StudioIcons.PhotoFramePlus,
                contentDescription = null,
                tint = StudioDesignTokens.TextMuted,
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(26.dp)
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .size(34.dp)
                .clickable(onClick = onDelete),
            contentAlignment = Alignment.Center
        ) {
            Box(
                modifier = Modifier
                    .size(24.dp)
                    .clip(CircleShape)
                    .background(Color(0x990B0B0E)),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = StudioIcons.CloseThin,
                    contentDescription = "Sil",
                    tint = Color.White,
                    modifier = Modifier.size(12.dp)
                )
            }
        }
        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .background(
                    Brush.verticalGradient(
                        colors = listOf(Color.Transparent, Color(0xD90B0B0E))
                    )
                )
                .padding(start = 8.dp, end = 8.dp, top = 14.dp, bottom = 5.dp)
        ) {
            Text(
                text = cleanName,
                color = StudioDesignTokens.TextPrimary,
                fontSize = 10.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}
