package com.kastamonushop.app.ai

import ai.onnxruntime.OnnxTensor
import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import uniffi.kastamonushop_ffi.AiLayerRasterInput
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.coroutines.coroutineContext
import kotlin.math.roundToInt

internal data class AiRawMask(
    val width: Int,
    val height: Int,
    val l8: ByteArray
)

internal object AiBackgroundRemover {
    private const val MODEL_DIM = 320
    private const val MEAN_R = 0.485f
    private const val MEAN_G = 0.456f
    private const val MEAN_B = 0.406f
    private const val STD_R = 0.229f
    private const val STD_G = 0.224f
    private const val STD_B = 0.225f

    suspend fun inferMask(context: Context, input: AiLayerRasterInput): AiRawMask =
        withContext(Dispatchers.Default) {
            coroutineContext.ensureActive()
            val sw = input.width.toInt()
            val sh = input.height.toInt()
            val rgba = input.rgba
            require(sw > 0 && sh > 0 && rgba.size >= sw * sh * 4) {
                "AI arka plan silme için geçersiz katman görseli."
            }

            // 1. Blend transparent pixels over neutral gray (128,128,128) & bilinear resize to 320x320 NCHW
            val nchw = preprocessToNchw(rgba, sw, sh)
            coroutineContext.ensureActive()

            // 2. Run ONNX session with direct native ByteBuffer and single primary saliency output
            val directBuf = ByteBuffer
                .allocateDirect(nchw.size * 4)
                .order(ByteOrder.nativeOrder())
                .asFloatBuffer()
            directBuf.put(nchw)
            directBuf.rewind()

            coroutineContext.ensureActive()
            val rawOut = AiRuntime.withU2NetPSession(context) { env, session ->
                val inputName = session.inputNames.firstOrNull()
                    ?: error("AI model giriş tensörü bulunamadı.")
                val outputName = session.outputNames.firstOrNull()
                    ?: error("AI model çıkış tensörü bulunamadı.")

                OnnxTensor.createTensor(
                    env,
                    directBuf,
                    longArrayOf(1L, 3L, MODEL_DIM.toLong(), MODEL_DIM.toLong())
                ).use { inputTensor ->
                    session.run(mapOf(inputName to inputTensor), setOf(outputName)).use { result ->
                        val optVal = result.get(outputName)
                        val outTensor = (if (optVal.isPresent) optVal.get() else result.get(0)) as? OnnxTensor
                            ?: error("AI model çıkış tensörü okunamadı.")
                        val fb = outTensor.floatBuffer
                            ?: error("AI model çıkış float arabelleği boş.")
                        val arr = FloatArray(fb.remaining())
                        fb.get(arr)
                        arr
                    }
                }
            }

            coroutineContext.ensureActive()
            val pixelCount = MODEL_DIM * MODEL_DIM
            require(rawOut.size >= pixelCount) {
                "AI model çıkış boyutu beklenenden küçük (${rawOut.size})."
            }

            // 3. Post-process: finite-only min/max normalization to L8 [0..255]
            var minV = Float.POSITIVE_INFINITY
            var maxV = Float.NEGATIVE_INFINITY
            for (i in 0 until pixelCount) {
                val v = rawOut[i]
                if (v.isFinite()) {
                    if (v < minV) minV = v
                    if (v > maxV) maxV = v
                }
            }
            val span = maxV - minV
            if (!minV.isFinite() || !maxV.isFinite() || span < 1e-6f) {
                error("Bu katmanda belirgin bir özne algılanamadı.")
            }

            val l8 = ByteArray(pixelCount)
            for (i in 0 until pixelCount) {
                val v = rawOut[i]
                val norm = if (v.isFinite()) ((v - minV) / span).coerceIn(0f, 1f) else 0f
                l8[i] = (norm * 255f).roundToInt().coerceIn(0, 255).toByte()
            }
            AiRawMask(width = MODEL_DIM, height = MODEL_DIM, l8 = l8)
        }

    private fun preprocessToNchw(rgba: ByteArray, sw: Int, sh: Int): FloatArray {
        val plane = MODEL_DIM * MODEL_DIM
        val nchw = FloatArray(3 * plane)
        val sxScale = sw.toFloat() / MODEL_DIM.toFloat()
        val syScale = sh.toFloat() / MODEL_DIM.toFloat()
        val maxX = (sw - 1).toFloat()
        val maxY = (sh - 1).toFloat()

        for (y in 0 until MODEL_DIM) {
            val sy = ((y + 0.5f) * syScale - 0.5f).coerceIn(0f, maxY)
            val y0 = sy.toInt()
            val y1 = (y0 + 1).coerceAtMost(sh - 1)
            val fy = sy - y0
            val oneMinusFy = 1f - fy
            val row0 = y0 * sw
            val row1 = y1 * sw
            val dstRow = y * MODEL_DIM

            for (x in 0 until MODEL_DIM) {
                val sx = ((x + 0.5f) * sxScale - 0.5f).coerceIn(0f, maxX)
                val x0 = sx.toInt()
                val x1 = (x0 + 1).coerceAtMost(sw - 1)
                val fx = sx - x0
                val oneMinusFx = 1f - fx

                val w00 = oneMinusFx * oneMinusFy
                val w10 = fx * oneMinusFy
                val w01 = oneMinusFx * fy
                val w11 = fx * fy

                val i00 = (row0 + x0) * 4
                val i10 = (row0 + x1) * 4
                val i01 = (row1 + x0) * 4
                val i11 = (row1 + x1) * 4

                val r = sampleCompGray(rgba, i00, 0) * w00 +
                    sampleCompGray(rgba, i10, 0) * w10 +
                    sampleCompGray(rgba, i01, 0) * w01 +
                    sampleCompGray(rgba, i11, 0) * w11
                val g = sampleCompGray(rgba, i00, 1) * w00 +
                    sampleCompGray(rgba, i10, 1) * w10 +
                    sampleCompGray(rgba, i01, 1) * w01 +
                    sampleCompGray(rgba, i11, 1) * w11
                val b = sampleCompGray(rgba, i00, 2) * w00 +
                    sampleCompGray(rgba, i10, 2) * w10 +
                    sampleCompGray(rgba, i01, 2) * w01 +
                    sampleCompGray(rgba, i11, 2) * w11

                val idx = dstRow + x
                nchw[idx] = ((r / 255f) - MEAN_R) / STD_R
                nchw[plane + idx] = ((g / 255f) - MEAN_G) / STD_G
                nchw[2 * plane + idx] = ((b / 255f) - MEAN_B) / STD_B
            }
        }
        return nchw
    }

    private fun sampleCompGray(rgba: ByteArray, baseIdx: Int, channel: Int): Float {
        val c = (rgba[baseIdx + channel].toInt() and 0xFF).toFloat()
        val a = (rgba[baseIdx + 3].toInt() and 0xFF) / 255f
        return c * a + 128f * (1f - a)
    }
}
