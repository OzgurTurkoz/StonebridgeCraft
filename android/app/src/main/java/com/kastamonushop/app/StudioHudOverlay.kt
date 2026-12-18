package com.kastamonushop.app

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs

/**
 * Compact interactive Zoom % / Angle ° + Camera Lock pill (44.dp touch targets, bottom-left HUD).
 */
@Composable
internal fun StudioZoomLockPill(
    zoomPercent: Int,
    rotationDeg: Int,
    cameraLocked: Boolean,
    onResetView: () -> Unit,
    onToggleCameraLock: () -> Unit,
    modifier: Modifier = Modifier,
    isTransformed: Boolean = (zoomPercent != 100 || abs(rotationDeg) >= 1)
) {
    Box(
        modifier = modifier.heightIn(min = 44.dp),
        contentAlignment = Alignment.CenterStart
    ) {
        Surface(
            shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
            color = StudioDesignTokens.Surface1.copy(alpha = 0.88f),
            border = BorderStroke(
                width = 1.dp,
                color = if (cameraLocked) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder
            )
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 2.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    modifier = Modifier
                        .heightIn(min = 44.dp)
                        .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
                        .clickable(onClick = onResetView)
                        .padding(horizontal = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Icon(
                        imageVector = Icons.Default.FitScreen,
                        contentDescription = "Ekrana Sığdır / Ortala",
                        tint = if (isTransformed) StudioDesignTokens.Accent else StudioDesignTokens.TextMuted.copy(alpha = 0.55f),
                        modifier = Modifier.size(13.dp)
                    )
                    Text(
                        text = if (abs(rotationDeg) >= 1) "${zoomPercent}% · ${rotationDeg}°" else "${zoomPercent}%",
                        color = StudioDesignTokens.TextPrimary,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
                Box(
                    modifier = Modifier
                        .width(1.dp)
                        .height(16.dp)
                        .background(StudioDesignTokens.HairlineBorder)
                )
                Box(
                    modifier = Modifier
                        .defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
                        .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
                        .clickable(onClick = onToggleCameraLock),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = if (cameraLocked) Icons.Default.Lock else Icons.Default.LockOpen,
                        contentDescription = if (cameraLocked) "Kamera Kilitli" else "Kamerayı Kilitle",
                        tint = if (cameraLocked) StudioDesignTokens.Accent else StudioDesignTokens.TextMuted,
                        modifier = Modifier.size(15.dp)
                    )
                }
            }
        }
    }
}

/**
 * Hold-to-Compare ("Önce") pill (44.dp touch target, bottom-right HUD).
 */
@Composable
internal fun StudioComparePill(
    compareActive: Boolean,
    onCompareHold: (Boolean) -> Unit,
    modifier: Modifier = Modifier
) {
    Box(
        modifier = modifier
            .heightIn(min = 44.dp)
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
            .pointerInput(Unit) {
                detectTapGestures(
                    onPress = {
                        onCompareHold(true)
                        try {
                            tryAwaitRelease()
                        } finally {
                            onCompareHold(false)
                        }
                    }
                )
            },
        contentAlignment = Alignment.Center
    ) {
        Surface(
            modifier = Modifier.heightIn(min = 36.dp),
            shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
            color = if (compareActive) StudioDesignTokens.Accent else StudioDesignTokens.Surface1.copy(alpha = 0.88f),
            border = BorderStroke(1.dp, if (compareActive) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder)
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp)
            ) {
                Icon(
                    imageVector = Icons.Default.Compare,
                    contentDescription = "Önce / Sonra (Basılı Tut)",
                    tint = if (compareActive) Color(0xFF111215) else StudioDesignTokens.TextPrimary,
                    modifier = Modifier.size(15.dp)
                )
                Text(
                    text = if (compareActive) "Orijinal" else "Önce",
                    color = if (compareActive) Color(0xFF111215) else StudioDesignTokens.TextPrimary,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold
                )
            }
        }
    }
}

@Composable
internal fun HiddenActiveLayerBanner(
    layerName: String,
    onMakeVisible: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
        color = StudioDesignTokens.Surface1.copy(alpha = 0.94f),
        border = BorderStroke(1.dp, StudioDesignTokens.AccentBorder)
    ) {
        Row(
            modifier = Modifier.padding(start = 12.dp, end = 6.dp, top = 5.dp, bottom = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Icon(
                imageVector = Icons.Default.VisibilityOff,
                contentDescription = null,
                tint = StudioDesignTokens.Accent,
                modifier = Modifier.size(16.dp)
            )
            Text(
                text = "Seçili katman gizli ($layerName)",
                color = StudioDesignTokens.TextPrimary,
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium
            )
            Surface(
                modifier = Modifier
                    .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
                    .clickable(onClick = onMakeVisible),
                shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                color = StudioDesignTokens.Accent
            ) {
                Text(
                    text = "Göster",
                    color = Color(0xFF111215),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                )
            }
        }
    }
}

@Composable
internal fun ActionHudToast(
    message: String?,
    modifier: Modifier = Modifier
) {
    AnimatedVisibility(
        visible = !message.isNullOrBlank(),
        enter = fadeIn(tween(140)),
        exit = fadeOut(tween(220)),
        modifier = modifier
    ) {
        Surface(
            shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
            color = StudioDesignTokens.Surface2.copy(alpha = 0.94f),
            border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder),
            shadowElevation = 6.dp
        ) {
            Text(
                text = message ?: "",
                color = StudioDesignTokens.TextPrimary,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 7.dp)
            )
        }
    }
}

@Composable
internal fun FocusModeExitPill(
    onExitFocus: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
            .clickable(onClick = onExitFocus),
        shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
        color = StudioDesignTokens.Surface1.copy(alpha = 0.88f),
        border = BorderStroke(1.dp, StudioDesignTokens.AccentBorder)
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Icon(
                imageVector = Icons.Default.FullscreenExit,
                contentDescription = "Odak Modundan Çık",
                tint = StudioDesignTokens.Accent,
                modifier = Modifier.size(16.dp)
            )
            Text(
                text = "Arayüzü Göster",
                color = StudioDesignTokens.TextPrimary,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold
            )
        }
    }
}

/**
 * Compact Selection Action Pill (~184.dp wide, 44.dp touch targets, auto-hidden during drawing/loupe).
 */
@Composable
internal fun StudioSelectionActionPill(
    onDeselect: () -> Unit,
    onClearSelection: () -> Unit,
    onInvertSelection: () -> Unit,
    onFloatMove: () -> Unit,
    onFloatCopy: () -> Unit,
    onDropFloating: () -> Unit,
    modifier: Modifier = Modifier
) {
    var moreMenuOpen by remember { mutableStateOf(false) }
    Box(modifier = modifier) {
        Surface(
            shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
            color = StudioDesignTokens.Surface1.copy(alpha = 0.86f),
            border = BorderStroke(1.dp, Color(0x55F59E0B)),
            shadowElevation = 4.dp
        ) {
            Row(
                modifier = Modifier
                    .height(44.dp)
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                SelectionPillIconButton(
                    icon = Icons.Default.Close,
                    description = "Seçimi Bırak",
                    tint = Color(0xFFFF9E9E),
                    onClick = onDeselect
                )
                SelectionPillIconButton(
                    icon = Icons.Default.DeleteOutline,
                    description = "Seçili Alanı Sil",
                    tint = Color(0xFFFF7A7A),
                    onClick = onClearSelection
                )
                SelectionPillIconButton(
                    icon = Icons.Default.Contrast,
                    description = "Seçimi Ters Çevir",
                    tint = StudioDesignTokens.Accent,
                    onClick = onInvertSelection
                )
                SelectionPillIconButton(
                    icon = Icons.Default.MoreHoriz,
                    description = "Diğer Seçim İşlemleri",
                    tint = StudioDesignTokens.TextPrimary,
                    onClick = { moreMenuOpen = true }
                )
            }
        }
        DropdownMenu(
            expanded = moreMenuOpen,
            onDismissRequest = { moreMenuOpen = false }
        ) {
            DropdownMenuItem(
                text = { Text("Yüzdür (Taşı)", fontSize = 12.sp) },
                leadingIcon = { Icon(Icons.Default.OpenWith, contentDescription = null, modifier = Modifier.size(16.dp)) },
                onClick = { moreMenuOpen = false; onFloatMove() }
            )
            DropdownMenuItem(
                text = { Text("Katmana Kopyala", fontSize = 12.sp) },
                leadingIcon = { Icon(Icons.Default.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp)) },
                onClick = { moreMenuOpen = false; onFloatCopy() }
            )
            DropdownMenuItem(
                text = { Text("Sabitle", fontSize = 12.sp) },
                leadingIcon = { Icon(Icons.Default.Layers, contentDescription = null, modifier = Modifier.size(16.dp)) },
                onClick = { moreMenuOpen = false; onDropFloating() }
            )
        }
    }
}

@Composable
private fun SelectionPillIconButton(
    icon: ImageVector,
    description: String,
    tint: Color,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .size(44.dp)
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = description,
            tint = tint,
            modifier = Modifier.size(17.dp)
        )
    }
}
