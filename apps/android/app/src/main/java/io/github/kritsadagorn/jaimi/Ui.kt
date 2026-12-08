package io.github.kritsadagorn.jaimi

import android.content.Context
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.util.TypedValue
import android.view.View
import android.view.WindowInsets
import android.widget.TextView

/** Shared look: the desktop panel's colors and its font (Anuphan, in the assets). */
object Ui {
    const val BG = 0xff1f1d22.toInt()
    const val CARD = 0xff2b2930.toInt()
    const val LINE = 0xff3a3740.toInt()
    const val INK = 0xffece6ee.toInt()
    const val DIM = 0xffa69fa9.toInt()
    const val PINK = 0xfff5bec8.toInt()
    const val PINK_DEEP = 0xffe899a4.toInt()
    const val ON_PINK = 0xff2b2128.toInt()
    /** The main card's tint: pink over the card color. */
    const val PINK_CARD = 0xff3a2f36.toInt()

    private var regular: Typeface? = null
    private var bold: Typeface? = null

    fun font(ctx: Context, strong: Boolean = false): Typeface {
        val f = if (strong) bold else regular
        if (f != null) return f
        val made = try {
            Typeface.Builder(ctx.assets, "Anuphan[wght].ttf")
                .setFontVariationSettings("'wght' ${if (strong) 600 else 400}")
                .build()
        } catch (e: Exception) {
            if (strong) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
        }
        if (strong) bold = made else regular = made
        return made
    }

    fun dp(ctx: Context, v: Float): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, ctx.resources.displayMetrics).toInt()

    fun text(ctx: Context, s: CharSequence, size: Float = 15f, color: Int = INK, strong: Boolean = false): TextView =
        TextView(ctx).apply {
            text = s
            textSize = size
            setTextColor(color)
            typeface = font(ctx, strong)
            setLineSpacing(0f, 1.15f)
            // selectable text takes focus; no grey box around it when it does
            defaultFocusHighlightEnabled = false
        }

    fun round(color: Int, radius: Float, stroke: Int = 0, strokeColor: Int = 0) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = radius
        if (stroke > 0) setStroke(stroke, strokeColor)
    }

    /** A text button: the label alone on a rounded fill, no symbols. */
    fun button(ctx: Context, label: String, fill: Int = PINK, ink: Int = ON_PINK): TextView =
        text(ctx, label, 14f, ink, true).apply {
            val (h, v) = dp(ctx, 16f) to dp(ctx, 9f)
            setPadding(h, v, h, v)
            background = round(fill, dp(ctx, 18f).toFloat())
            isClickable = true
            isFocusable = true
        }

    /** Pads `v` by the system bars and the keyboard (apps draw edge to edge on Android 15 and later). */
    fun fitBars(v: View, extra: Int = 0) {
        v.setOnApplyWindowInsetsListener { view, insets ->
            if (Build.VERSION.SDK_INT >= 30) {
                val i = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                view.setPadding(i.left + extra, i.top + extra, i.right + extra, i.bottom + extra)
            } else {
                @Suppress("DEPRECATION")
                view.setPadding(
                    insets.systemWindowInsetLeft + extra, insets.systemWindowInsetTop + extra,
                    insets.systemWindowInsetRight + extra, insets.systemWindowInsetBottom + extra,
                )
            }
            insets
        }
    }
}
