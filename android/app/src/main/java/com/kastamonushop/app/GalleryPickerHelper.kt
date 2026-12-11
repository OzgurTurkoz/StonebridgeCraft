package com.kastamonushop.app

import android.content.Context
import android.content.Intent
import android.provider.MediaStore
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.loadFilterProThumbnail
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.random.Random

/**
 * Opens the device's native Photo Gallery directly (avoiding Android DocumentsUI "İndirilenler" browser).
 * Gracefully falls back to ACTION_GET_CONTENT only if no gallery handler is installed.
 */
internal fun buildDirectGalleryPickIntent(context: Context): Intent {
    val galleryIntent = Intent(Intent.ACTION_PICK, MediaStore.Images.Media.EXTERNAL_CONTENT_URI).apply {
        type = "image/*"
    }
    if (galleryIntent.resolveActivity(context.packageManager) != null) {
        return Intent.createChooser(galleryIntent, "Galeri Seç")
    }
    val fallback = Intent(Intent.ACTION_GET_CONTENT).apply {
        type = "image/*"
        addCategory(Intent.CATEGORY_OPENABLE)
    }
    return Intent.createChooser(fallback, "Fotoğraf Seç")
}

/**
 * Generates a unique, collision-free export filename so Android never overwrites or fails to open
 * newly saved photos (e.g., "Stonebridge_20261130_193812_482.jpg").
 */
internal fun buildUniqueExportFilename(ext: String, prefix: String = "Stonebridge"): String {
    val cleanExt = ext.trim().trimStart('.').lowercase(Locale.US).ifBlank { "png" }
    val stamp = SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(Date())
    val rand = Random.nextInt(100, 1000)
    return "${prefix}_${stamp}_${rand}.$cleanExt"
}

/**
 * Reusable live visual thumbnail card (72dp square preview of the user's actual photo
 * with the filter applied) used in Art Gallery (47 Filters), Filter Studio Pro, and Render Pro.
 */
@Composable
internal fun FilterPreviewThumbCard(
    vm: EditorViewModel,
    cmdId: String,
    paramsJson: String = "{}",
    label: String,
    selected: Boolean,
    compact: Boolean = false,
    onClick: () -> Unit
) {
    var thumb by remember(cmdId, paramsJson) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(cmdId, paramsJson) {
        thumb = vm.loadFilterProThumbnail(cmdId, paramsJson)
    }

    Column(
        modifier = Modifier
            .width(if (compact) 62.dp else 74.dp)
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
            .clickable(onClick = onClick)
            .padding(vertical = if (compact) 1.dp else 2.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(if (compact) 2.dp else 4.dp)
    ) {
        Surface(
            modifier = Modifier.size(if (compact) 52.dp else 66.dp),
            shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
            color = StudioDesignTokens.Surface2,
            border = BorderStroke(
                width = if (selected) 2.dp else 1.dp,
                color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder
            )
        ) {
            Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center
            ) {
                val bmp = thumb
                if (bmp != null) {
                    Image(
                        bitmap = bmp,
                        contentDescription = label,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize()
                    )
                } else {
                    CircularProgressIndicator(
                        modifier = Modifier.size(16.dp),
                        strokeWidth = 1.8.dp,
                        color = StudioDesignTokens.TextMuted
                    )
                }
            }
        }
        Text(
            text = label,
            color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.TextSecondary,
            fontSize = 10.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth()
        )
    }
}
