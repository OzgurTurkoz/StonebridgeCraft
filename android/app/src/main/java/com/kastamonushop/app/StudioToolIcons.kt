package com.kastamonushop.app

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

internal object StudioToolIcons {

    val LightSun: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolLightSun",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(stroke = stroke, strokeLineWidth = 1.6f) {
                moveTo(12f, 8f)
                arcToRelative(4f, 4f, 0f, true, true, 0f, 8f)
                arcToRelative(4f, 4f, 0f, true, true, 0f, -8f)
                close()
            }
            path(stroke = stroke, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Round) {
                moveTo(12f, 2.8f); lineTo(12f, 5f)
                moveTo(12f, 19f); lineTo(12f, 21.2f)
                moveTo(2.8f, 12f); lineTo(5f, 12f)
                moveTo(19f, 12f); lineTo(21.2f, 12f)
                moveTo(5.5f, 5.5f); lineTo(7.1f, 7.1f)
                moveTo(16.9f, 16.9f); lineTo(18.5f, 18.5f)
                moveTo(18.5f, 5.5f); lineTo(16.9f, 7.1f)
                moveTo(7.1f, 16.9f); lineTo(5.5f, 18.5f)
            }
        }.build()
    }

    val DrawBrush: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolDrawBrush",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(19.2f, 4.8f)
                quadTo(20.4f, 6f, 19.2f, 7.2f)
                lineTo(11.6f, 14.8f)
                lineTo(9.2f, 12.4f)
                lineTo(16.8f, 4.8f)
                quadTo(18f, 3.6f, 19.2f, 4.8f)
                close()
                moveTo(9.2f, 12.4f)
                quadTo(6.2f, 13.1f, 5.6f, 16.2f)
                quadTo(5.2f, 18.1f, 3.8f, 19.4f)
                quadTo(6.4f, 20.4f, 9.2f, 19.1f)
                quadTo(11.5f, 18f, 11.6f, 14.8f)
            }
        }.build()
    }

    val SelectMarquee: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolSelectMarquee",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(4.5f, 8f); lineTo(4.5f, 5.5f); quadTo(4.5f, 4.5f, 5.5f, 4.5f); lineTo(8f, 4.5f)
                moveTo(16f, 4.5f); lineTo(18.5f, 4.5f); quadTo(19.5f, 4.5f, 19.5f, 5.5f); lineTo(19.5f, 8f)
                moveTo(19.5f, 16f); lineTo(19.5f, 18.5f); quadTo(19.5f, 19.5f, 18.5f, 19.5f); lineTo(16f, 19.5f)
                moveTo(8f, 19.5f); lineTo(5.5f, 19.5f); quadTo(4.5f, 19.5f, 4.5f, 18.5f); lineTo(4.5f, 16f)
                moveTo(11f, 4.5f); lineTo(13f, 4.5f)
                moveTo(11f, 19.5f); lineTo(13f, 19.5f)
                moveTo(4.5f, 11f); lineTo(4.5f, 13f)
                moveTo(19.5f, 11f); lineTo(19.5f, 13f)
            }
        }.build()
    }

    val StudioSpark: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolStudioSpark",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(10.5f, 3.8f)
                quadTo(11.3f, 10.7f, 17.8f, 12f)
                quadTo(11.3f, 13.3f, 10.5f, 20.2f)
                quadTo(9.7f, 13.3f, 3.2f, 12f)
                quadTo(9.7f, 10.7f, 10.5f, 3.8f)
                close()
                moveTo(18.5f, 4f); lineTo(18.5f, 7.6f)
                moveTo(16.7f, 5.8f); lineTo(20.3f, 5.8f)
            }
        }.build()
    }

    val SearchThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolSearchThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(stroke = stroke, strokeLineWidth = 1.6f) {
                moveTo(10.5f, 4f)
                arcToRelative(6.5f, 6.5f, 0f, true, true, 0f, 13f)
                arcToRelative(6.5f, 6.5f, 0f, true, true, 0f, -13f)
                close()
            }
            path(stroke = stroke, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Round) {
                moveTo(15.2f, 15.2f); lineTo(20f, 20f)
            }
        }.build()
    }

    val UndoThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolUndoThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(9f, 7f); lineTo(4.5f, 11.2f); lineTo(9f, 15.4f)
                moveTo(5f, 11.2f)
                lineTo(13.8f, 11.2f)
                arcToRelative(5.2f, 5.2f, 0f, false, true, 0f, 10.4f)
                lineTo(10.5f, 21.6f)
            }
        }.build()
    }

    val RedoThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolRedoThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(15f, 7f); lineTo(19.5f, 11.2f); lineTo(15f, 15.4f)
                moveTo(19f, 11.2f)
                lineTo(10.2f, 11.2f)
                arcToRelative(5.2f, 5.2f, 0f, false, false, 0f, 10.4f)
                lineTo(13.5f, 21.6f)
            }
        }.build()
    }

    val ExportShare: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolExportShare",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(12f, 15f); lineTo(12f, 4.5f)
                moveTo(8f, 8.5f); lineTo(12f, 4.5f); lineTo(16f, 8.5f)
                moveTo(4.5f, 14f); lineTo(4.5f, 17.5f)
                quadTo(4.5f, 19.5f, 6.5f, 19.5f)
                lineTo(17.5f, 19.5f)
                quadTo(19.5f, 19.5f, 19.5f, 17.5f)
                lineTo(19.5f, 14f)
            }
        }.build()
    }

    val MoreDots: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolMoreDots",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val fill = SolidColor(Color.White)
            path(fill = fill) {
                moveTo(12f, 4.7f)
                arcToRelative(1.3f, 1.3f, 0f, true, true, 0f, 2.6f)
                arcToRelative(1.3f, 1.3f, 0f, true, true, 0f, -2.6f)
                close()
                moveTo(12f, 10.7f)
                arcToRelative(1.3f, 1.3f, 0f, true, true, 0f, 2.6f)
                arcToRelative(1.3f, 1.3f, 0f, true, true, 0f, -2.6f)
                close()
                moveTo(12f, 16.7f)
                arcToRelative(1.3f, 1.3f, 0f, true, true, 0f, 2.6f)
                arcToRelative(1.3f, 1.3f, 0f, true, true, 0f, -2.6f)
                close()
            }
        }.build()
    }

    val ArrowBackThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolArrowBackThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(19f, 12f); lineTo(5f, 12f)
                moveTo(10.5f, 6.5f); lineTo(5f, 12f); lineTo(10.5f, 17.5f)
            }
        }.build()
    }

    val ResetThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolResetThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(4.5f, 12f)
                arcToRelative(7.5f, 7.5f, 0f, true, true, 2.2f, 5.3f)
                moveTo(4.5f, 7.8f); lineTo(4.5f, 12f); lineTo(8.7f, 12f)
            }
        }.build()
    }

    val AddThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolAddThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(stroke = stroke, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Round) {
                moveTo(12f, 5f); lineTo(12f, 19f)
                moveTo(5f, 12f); lineTo(19f, 12f)
            }
        }.build()
    }

    val TrashThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolTrashThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(4.5f, 7f); lineTo(19.5f, 7f)
                moveTo(9.2f, 7f); lineTo(9.8f, 4.8f); quadTo(10f, 4.2f, 10.6f, 4.2f)
                lineTo(13.4f, 4.2f); quadTo(14f, 4.2f, 14.2f, 4.8f); lineTo(14.8f, 7f)
                moveTo(6.5f, 7f); lineTo(7.4f, 18.2f); quadTo(7.5f, 19.6f, 8.9f, 19.6f)
                lineTo(15.1f, 19.6f); quadTo(16.5f, 19.6f, 16.6f, 18.2f); lineTo(17.5f, 7f)
                moveTo(10.2f, 10.6f); lineTo(10.5f, 16.2f)
                moveTo(13.8f, 10.6f); lineTo(13.5f, 16.2f)
            }
        }.build()
    }

    val StarThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioToolStarThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(12f, 3.6f)
                lineTo(14.5f, 8.8f)
                lineTo(20.2f, 9.6f)
                lineTo(16.1f, 13.6f)
                lineTo(17.1f, 19.2f)
                lineTo(12f, 16.5f)
                lineTo(6.9f, 19.2f)
                lineTo(7.9f, 13.6f)
                lineTo(3.8f, 9.6f)
                lineTo(9.5f, 8.8f)
                close()
            }
        }.build()
    }

    val ShapeGeoThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "ShapeGeoThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(stroke = stroke, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4f, 4f); lineTo(14f, 4f); lineTo(14f, 14f); lineTo(4f, 14f); close()
                moveTo(15f, 10f); lineTo(20f, 19f); lineTo(10f, 19f); close()
            }
        }.build()
    }

    val SplineCurveThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "SplineCurveThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(stroke = stroke, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4f, 18f)
                curveTo(6f, 6f, 18f, 18f, 20f, 6f)
            }
            path(stroke = stroke, strokeLineWidth = 1.6f) {
                moveTo(3f, 18f); lineTo(5f, 18f)
                moveTo(19f, 6f); lineTo(21f, 6f)
            }
        }.build()
    }

    val GradientBarThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "GradientBarThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(stroke = stroke, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4f, 5f); lineTo(20f, 5f); lineTo(20f, 19f); lineTo(4f, 19f); close()
                moveTo(9f, 5f); lineTo(9f, 19f)
                moveTo(14f, 5f); lineTo(14f, 19f)
                moveTo(17.5f, 5f); lineTo(17.5f, 19f)
            }
        }.build()
    }

    val LassoFillThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "LassoFillThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(stroke = stroke, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6f, 9f)
                curveTo(5f, 5f, 13f, 4f, 17f, 6f)
                curveTo(21f, 8f, 20f, 15f, 14f, 16f)
                curveTo(9f, 17f, 7f, 13f, 6f, 9f)
                moveTo(11f, 16f); lineTo(9f, 20f)
            }
        }.build()
    }
}
