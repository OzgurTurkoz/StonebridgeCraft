package com.kastamonushop.app

import android.content.Context
import androidx.compose.material3.Typography
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

@Immutable
internal data class StudioFontFamilies(
    val displaySerif: FontFamily,
    val uiSans: FontFamily,
    val monoNumeric: FontFamily
)

internal fun loadStudioFontFamilies(context: Context): StudioFontFamilies {
    val assets = context.assets
    val serif = runCatching {
        FontFamily(
            Font(path = "fonts/PlayfairDisplay.ttf", assetManager = assets, weight = FontWeight.Normal),
            Font(path = "fonts/PlayfairDisplay.ttf", assetManager = assets, weight = FontWeight.Medium),
            Font(path = "fonts/PlayfairDisplay.ttf", assetManager = assets, weight = FontWeight.SemiBold),
            Font(path = "fonts/PlayfairDisplay.ttf", assetManager = assets, weight = FontWeight.Bold)
        )
    }.getOrDefault(FontFamily.Serif)

    val sans = runCatching {
        FontFamily(
            Font(path = "fonts/Poppins-Regular.ttf", assetManager = assets, weight = FontWeight.Normal),
            Font(path = "fonts/Poppins-Regular.ttf", assetManager = assets, weight = FontWeight.Medium),
            Font(path = "fonts/Poppins-Bold.ttf", assetManager = assets, weight = FontWeight.SemiBold),
            Font(path = "fonts/Poppins-Bold.ttf", assetManager = assets, weight = FontWeight.Bold)
        )
    }.getOrDefault(FontFamily.SansSerif)

    val mono = runCatching {
        FontFamily(
            Font(path = "fonts/SpaceMono-Regular.ttf", assetManager = assets, weight = FontWeight.Normal),
            Font(path = "fonts/SpaceMono-Bold.ttf", assetManager = assets, weight = FontWeight.Bold)
        )
    }.getOrDefault(FontFamily.Monospace)

    return StudioFontFamilies(
        displaySerif = serif,
        uiSans = sans,
        monoNumeric = mono
    )
}

@Composable
internal fun rememberStudioFontFamilies(): StudioFontFamilies {
    val context = LocalContext.current
    return remember(context) { loadStudioFontFamilies(context) }
}

internal fun buildStudioTypography(fonts: StudioFontFamilies): Typography {
    return Typography(
        displaySmall = TextStyle(
            fontFamily = fonts.displaySerif,
            fontWeight = FontWeight.Normal,
            fontSize = 30.sp,
            lineHeight = 34.sp,
            letterSpacing = (-0.3).sp
        ),
        headlineMedium = TextStyle(
            fontFamily = fonts.displaySerif,
            fontWeight = FontWeight.Normal,
            fontSize = 24.sp,
            lineHeight = 28.sp,
            letterSpacing = (-0.2).sp
        ),
        titleMedium = TextStyle(
            fontFamily = fonts.uiSans,
            fontWeight = FontWeight.SemiBold,
            fontSize = 15.sp,
            lineHeight = 20.sp
        ),
        titleSmall = TextStyle(
            fontFamily = fonts.uiSans,
            fontWeight = FontWeight.SemiBold,
            fontSize = 13.sp,
            lineHeight = 18.sp
        ),
        bodyMedium = TextStyle(
            fontFamily = fonts.uiSans,
            fontWeight = FontWeight.Normal,
            fontSize = 13.sp,
            lineHeight = 19.sp
        ),
        bodySmall = TextStyle(
            fontFamily = fonts.uiSans,
            fontWeight = FontWeight.Normal,
            fontSize = 11.5.sp,
            lineHeight = 16.sp
        ),
        labelMedium = TextStyle(
            fontFamily = fonts.uiSans,
            fontWeight = FontWeight.SemiBold,
            fontSize = 12.sp,
            lineHeight = 16.sp
        ),
        labelSmall = TextStyle(
            fontFamily = fonts.monoNumeric,
            fontWeight = FontWeight.Normal,
            fontSize = 10.5.sp,
            lineHeight = 14.sp
        )
    )
}
