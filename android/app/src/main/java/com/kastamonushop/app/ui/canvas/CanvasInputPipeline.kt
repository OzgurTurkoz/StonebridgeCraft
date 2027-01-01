package com.kastamonushop.app.ui.canvas

import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.Process
import android.view.Choreographer
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import uniffi.kastamonushop_ffi.StrokeSample
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.hypot

data class StylusHoverState(
    val screenX: Float,
    val screenY: Float,
    val distance: Float,
    val tiltRad: Float,
    val orientationRad: Float,
    val wheelDelta: Float,
    val deviceId: Int,
    val isEraser: Boolean,
    val active: Boolean
)

data class PredictedCursorPoint(
    val screenX: Float,
    val screenY: Float,
    val active: Boolean
)

/**
 * Decoupled high-priority paint input pipeline (v4.6.6):
 * - Dedicated HandlerThread ("StonebridgePaintInput", THREAD_PRIORITY_DISPLAY)
 * - Lock-free ConcurrentLinkedQueue<StrokeSample> drained in batches
 * - Choreographer.FrameCallback VSync pacing (max 1 nativeRenderFrame per VSync)
 * - 2nd-order kinematic 1-frame cursor prediction (clamped <= 24 px, preview-only)
 */
class CanvasInputPipeline(
    private val onDispatchBatch: (List<StrokeSample>) -> Unit
) {
    private val queue = ConcurrentLinkedQueue<StrokeSample>()
    private val drainScheduled = AtomicBoolean(false)
    private val frameDirty = AtomicBoolean(false)
    private val vsyncScheduled = AtomicBoolean(false)
    private val lastEnqueueNanos = AtomicLong(0L)
    @Volatile
    var lastInputLatencyMs: Float = 0f
        private set

    private val mainHandler = Handler(Looper.getMainLooper())
    private var inputThread: HandlerThread? = null
    private var inputHandler: Handler? = null

    private var prevX = 0f
    private var prevY = 0f
    private var prevTimeMs = 0L
    private var prevVx = 0f
    private var prevVy = 0f
    private var hasPrevSample = false

    private val vsyncCallback = Choreographer.FrameCallback { frameTimeNanos ->
        vsyncScheduled.set(false)
        if (frameDirty.compareAndSet(true, false)) {
            val enq = lastEnqueueNanos.get()
            if (enq > 0L && frameTimeNanos >= enq) {
                lastInputLatencyMs = ((frameTimeNanos - enq) / 1_000_000f).coerceIn(0f, 120f)
            }
            NativeSurfaceBridge.nativeRenderFrame()
        }
        if (frameDirty.get()) {
            scheduleVsyncRender()
        }
    }

    private fun ensureInputHandler(): Handler {
        val existing = inputHandler
        if (existing != null) return existing
        val thread = HandlerThread("StonebridgePaintInput", Process.THREAD_PRIORITY_DISPLAY)
        thread.start()
        val handler = Handler(thread.looper)
        inputThread = thread
        inputHandler = handler
        return handler
    }

    fun enqueue(samples: List<StrokeSample>) {
        if (samples.isEmpty()) return
        lastEnqueueNanos.set(System.nanoTime())
        for (s in samples) {
            queue.add(s)
        }
        if (drainScheduled.compareAndSet(false, true)) {
            ensureInputHandler().post { drainQueueOnInputThread() }
        }
    }

    private fun drainQueueOnInputThread() {
        drainScheduled.set(false)
        val batch = ArrayList<StrokeSample>(16)
        while (true) {
            val next = queue.poll() ?: break
            batch.add(next)
        }
        if (batch.isNotEmpty()) {
            onDispatchBatch(batch)
            frameDirty.set(true)
            scheduleVsyncRender()
        }
        if (!queue.isEmpty() && drainScheduled.compareAndSet(false, true)) {
            ensureInputHandler().post { drainQueueOnInputThread() }
        }
    }

    private fun scheduleVsyncRender() {
        if (!vsyncScheduled.compareAndSet(false, true)) return
        mainHandler.post {
            Choreographer.getInstance().postFrameCallback(vsyncCallback)
        }
    }

    fun flushNow() {
        val batch = ArrayList<StrokeSample>(16)
        while (true) {
            val next = queue.poll() ?: break
            batch.add(next)
        }
        if (batch.isNotEmpty()) {
            onDispatchBatch(batch)
            frameDirty.set(true)
            scheduleVsyncRender()
        }
    }

    fun resetPrediction() {
        hasPrevSample = false
        prevVx = 0f
        prevVy = 0f
    }

    /**
     * 2nd-order kinematic 1-frame extrapolation (preview cursor ONLY — never persisted).
     * Clamped strictly to <= 24 px to avoid overshoot on sudden direction changes.
     */
    fun predictNextScreenPoint(screenX: Float, screenY: Float, eventTimeMs: Long): PredictedCursorPoint {
        if (!hasPrevSample) {
            prevX = screenX
            prevY = screenY
            prevTimeMs = eventTimeMs
            prevVx = 0f
            prevVy = 0f
            hasPrevSample = true
            return PredictedCursorPoint(screenX, screenY, true)
        }
        val dtMs = (eventTimeMs - prevTimeMs).coerceIn(1L, 40L).toFloat()
        val vx = (screenX - prevX) / dtMs
        val vy = (screenY - prevY) / dtMs
        val ax = (vx - prevVx) / dtMs
        val ay = (vy - prevVy) / dtMs
        val dtPred = 8.33f
        var dx = vx * dtPred + 0.25f * ax * dtPred * dtPred
        var dy = vy * dtPred + 0.25f * ay * dtPred * dtPred
        val mag = hypot(dx.toDouble(), dy.toDouble()).toFloat()
        if (mag > 24f && mag > 1e-4f) {
            val scale = 24f / mag
            dx *= scale
            dy *= scale
        }
        prevX = screenX
        prevY = screenY
        prevTimeMs = eventTimeMs
        prevVx = vx
        prevVy = vy
        return PredictedCursorPoint(screenX + dx, screenY + dy, true)
    }

    fun clearPending() {
        queue.clear()
        frameDirty.set(false)
        resetPrediction()
    }

    fun release() {
        clearPending()
        mainHandler.post {
            Choreographer.getInstance().removeFrameCallback(vsyncCallback)
            vsyncScheduled.set(false)
        }
        inputThread?.quitSafely()
        inputThread = null
        inputHandler = null
    }
}
