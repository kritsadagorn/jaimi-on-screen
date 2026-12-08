package io.github.kritsadagorn.jaimi

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.view.View
import org.json.JSONObject

/**
 * Jaimi, drawn from the same sprite sheet as the desktop (assets/mascot/out): 32 px cells, scaled up without
 * smoothing, played at the sheet's frame rate.
 */
class SpriteView(ctx: Context) : View(ctx) {
    private class Sheet(val image: Bitmap, val cell: Int, val columns: Int, val states: Map<String, IntArray>, val fps: Int)

    companion object {
        private var sheet: Sheet? = null

        private fun load(ctx: Context): Sheet {
            sheet?.let { return it }
            val meta = JSONObject(ctx.assets.open("jaimi.json").bufferedReader().use { it.readText() })
            val image = ctx.assets.open(meta.getString("image")).use { BitmapFactory.decodeStream(it) }
            val states = mutableMapOf<String, IntArray>()
            var fps = 12
            val s = meta.getJSONObject("states")
            for (name in s.keys()) {
                val st = s.getJSONObject(name)
                val f = st.getJSONArray("frames")
                states[name] = IntArray(f.length()) { f.getInt(it) }
                fps = st.optInt("fps", fps)
            }
            val cell = meta.getJSONArray("cell").getInt(0)
            return Sheet(image, cell, meta.getInt("columns"), states, fps).also { sheet = it }
        }
    }

    private val s = load(ctx)
    private val paint = Paint().apply { isFilterBitmap = false; isAntiAlias = false }
    private val src = Rect()
    private val dst = Rect()
    private var state = "idle"
    private var once: String? = null
    private var step = 0
    private val tick = object : Runnable {
        override fun run() {
            step++
            val frames = s.states[once ?: state] ?: return
            if (once != null && step >= frames.size) {
                once = null
                step = 0
            }
            invalidate()
            postDelayed(this, 1000L / s.fps)
        }
    }

    /** Play a state once ("happy" after something was set), then back to idle. */
    fun play(name: String) {
        if (s.states.containsKey(name)) {
            once = name
            step = 0
            invalidate()
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        removeCallbacks(tick)
        postDelayed(tick, 1000L / s.fps)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(tick)
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        val frames = s.states[once ?: state] ?: return
        val f = frames[step % frames.size]
        val x = f % s.columns * s.cell
        val y = f / s.columns * s.cell
        src.set(x, y, x + s.cell, y + s.cell)
        // whole pixels: the largest whole scale that fits
        val scale = maxOf(1, minOf(width, height) / s.cell)
        val size = s.cell * scale
        val left = (width - size) / 2
        val top = (height - size) / 2
        dst.set(left, top, left + size, top + size)
        canvas.drawBitmap(s.image, src, dst, paint)
    }
}
