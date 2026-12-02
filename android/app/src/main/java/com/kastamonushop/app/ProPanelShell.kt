package com.kastamonushop.app

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Standardized header across Pro panels:
 * Left: Cancel (✕), Center: Title (+ optional Reset), Right: Amber Apply (✓).
 * Guarantees >= 44dp touch targets and consistent visual grammar.
 */
@Composable
internal fun ProPanelHeader(
    title: String,
    subtitle: String? = null,
    onCancel: () -> Unit,
    onReset: (() -> Unit)? = null,
    applyLabel: String = "Uygula",
    applyEnabled: Boolean = true,
    onApply: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 4.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Box(
            modifier = Modifier
                .size(44.dp)
                .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                .clickable(onClick = onCancel),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = Icons.Default.Close,
                contentDescription = "İptal",
                tint = StudioDesignTokens.TextSecondary,
                modifier = Modifier.size(20.dp)
            )
        }

        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = StudioDesignTokens.TextPrimary,
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            if (!subtitle.isNullOrBlank()) {
                Text(
                    text = subtitle,
                    color = StudioDesignTokens.TextMuted,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }

        if (onReset != null) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                    .clickable(onClick = onReset),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.Refresh,
                    contentDescription = "Sıfırla",
                    tint = StudioDesignTokens.TextSecondary,
                    modifier = Modifier.size(19.dp)
                )
            }
        }

        Surface(
            modifier = Modifier
                .heightIn(min = 40.dp)
                .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                .clickable(enabled = applyEnabled, onClick = onApply),
            shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
            color = if (applyEnabled) StudioDesignTokens.Accent else StudioDesignTokens.Surface3
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Icon(
                    imageVector = Icons.Default.Check,
                    contentDescription = null,
                    tint = if (applyEnabled) Color(0xFF111215) else StudioDesignTokens.TextMuted,
                    modifier = Modifier.size(16.dp)
                )
                Text(
                    text = applyLabel,
                    color = if (applyEnabled) Color(0xFF111215) else StudioDesignTokens.TextMuted,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1
                )
            }
        }
    }
}

/**
 * Animated bottom panel shell with built-in Android 15+ edge-to-edge navigationBarsPadding
 * and crisp 200ms glide + fade transition.
 */
@Composable
internal fun ProPanelAnimatedShell(
    visible: Boolean,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit
) {
    AnimatedVisibility(
        visible = visible,
        enter = slideInVertically(animationSpec = tween(200)) { it / 3 } + fadeIn(tween(180)),
        exit = slideOutVertically(animationSpec = tween(160)) { it / 3 } + fadeOut(tween(150)),
        modifier = modifier
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding(),
            shape = RoundedCornerShape(StudioDesignTokens.RadiusLg),
            color = StudioDesignTokens.Surface1.copy(alpha = 0.96f),
            border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder),
            tonalElevation = 8.dp
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 280.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                content = content
            )
        }
    }
}
