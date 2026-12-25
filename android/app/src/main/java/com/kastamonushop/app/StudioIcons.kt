package com.kastamonushop.app

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

internal object StudioIcons {

    val TuneSliders: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioTuneSliders",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(stroke = stroke, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Round) {
                moveTo(4f, 7f); lineTo(7.5f, 7f)
                moveTo(12.5f, 7f); lineTo(20f, 7f)
                moveTo(4f, 17f); lineTo(12.5f, 17f)
                moveTo(17.5f, 17f); lineTo(20f, 17f)
            }
            path(stroke = stroke, strokeLineWidth = 1.6f) {
                moveTo(10f, 4.6f)
                arcToRelative(2.4f, 2.4f, 0f, true, true, 0f, 4.8f)
                arcToRelative(2.4f, 2.4f, 0f, true, true, 0f, -4.8f)
                close()
                moveTo(15f, 14.6f)
                arcToRelative(2.4f, 2.4f, 0f, true, true, 0f, 4.8f)
                arcToRelative(2.4f, 2.4f, 0f, true, true, 0f, -4.8f)
                close()
            }
        }.build()
    }

    val PhotoFramePlus: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioPhotoFramePlus",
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
                moveTo(4f, 7f)
                quadTo(4f, 4f, 7f, 4f)
                lineTo(13.5f, 4f)
                moveTo(20f, 10.5f)
                lineTo(20f, 17f)
                quadTo(20f, 20f, 17f, 20f)
                lineTo(7f, 20f)
                quadTo(4f, 20f, 4f, 17f)
                lineTo(4f, 7f)
                moveTo(5.5f, 16.5f)
                lineTo(10f, 12f)
                lineTo(13.5f, 15.5f)
                lineTo(16f, 13f)
                lineTo(19f, 16f)
                moveTo(18.5f, 3.5f); lineTo(18.5f, 8.5f)
                moveTo(16f, 6f); lineTo(21f, 6f)
            }
        }.build()
    }

    val CanvasGridPlus: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioCanvasGridPlus",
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
                moveTo(4f, 5.5f); quadTo(4f, 4f, 5.5f, 4f); lineTo(9.5f, 4f); quadTo(11f, 4f, 11f, 5.5f); lineTo(11f, 9.5f); quadTo(11f, 11f, 9.5f, 11f); lineTo(5.5f, 11f); quadTo(4f, 11f, 4f, 9.5f); close()
                moveTo(13f, 5.5f); quadTo(13f, 4f, 14.5f, 4f); lineTo(18.5f, 4f); quadTo(20f, 4f, 20f, 5.5f); lineTo(20f, 9.5f); quadTo(20f, 11f, 18.5f, 11f); lineTo(14.5f, 11f); quadTo(13f, 11f, 13f, 9.5f); close()
                moveTo(4f, 14.5f); quadTo(4f, 13f, 5.5f, 13f); lineTo(9.5f, 13f); quadTo(11f, 13f, 11f, 14.5f); lineTo(11f, 18.5f); quadTo(11f, 20f, 9.5f, 20f); lineTo(5.5f, 20f); quadTo(4f, 20f, 4f, 18.5f); close()
                moveTo(16.5f, 13.5f); lineTo(16.5f, 19.5f)
                moveTo(13.5f, 16.5f); lineTo(19.5f, 16.5f)
            }
        }.build()
    }

    val RestoreHistory: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioRestoreHistory",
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
                moveTo(4f, 12f)
                arcToRelative(8f, 8f, 0f, true, true, 2.3f, 5.6f)
                moveTo(4f, 7.5f); lineTo(4f, 12f); lineTo(8.5f, 12f)
                moveTo(12f, 8f); lineTo(12f, 12.2f); lineTo(15f, 14f)
            }
        }.build()
    }

    val ArrowRightThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioArrowRightThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.8f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            ) {
                moveTo(5f, 12f); lineTo(19f, 12f)
                moveTo(13.5f, 6.5f); lineTo(19f, 12f); lineTo(13.5f, 17.5f)
            }
        }.build()
    }

    val CloseThin: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioCloseThin",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply {
            val stroke = SolidColor(Color.White)
            path(
                stroke = stroke,
                strokeLineWidth = 1.8f,
                strokeLineCap = StrokeCap.Round
            ) {
                moveTo(6.5f, 6.5f); lineTo(17.5f, 17.5f)
                moveTo(17.5f, 6.5f); lineTo(6.5f, 17.5f)
            }
        }.build()
    }

    val LayersStack: ImageVector by lazy {
        ImageVector.Builder(
            name = "StudioLayersStack",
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
                moveTo(12f, 4f); lineTo(20f, 8.5f); lineTo(12f, 13f); lineTo(4f, 8.5f); close()
                moveTo(4f, 12.5f); lineTo(12f, 17f); lineTo(20f, 12.5f)
                moveTo(4f, 16.5f); lineTo(12f, 21f); lineTo(20f, 16.5f)
            }
        }.build()
    }
}
