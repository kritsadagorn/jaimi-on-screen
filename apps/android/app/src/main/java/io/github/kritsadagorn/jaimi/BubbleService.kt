package io.github.kritsadagorn.jaimi

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.PixelFormat
import android.os.Build
import android.os.IBinder
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import kotlin.math.abs

/**
 * Jaimi floating over other apps: drag to move (it settles at the nearer edge), tap to talk. A foreground service
 * keeps it there while the phone does other things; its notification can put Jaimi away.
 */
class BubbleService : Service() {
    companion object {
        private const val CHANNEL = "bubble"
        private const val STOP = "stop"
        private var running: BubbleService? = null

        fun start(ctx: Context) {
            Prefs.setBubble(ctx, true)
            ctx.startForegroundService(Intent(ctx, BubbleService::class.java))
        }

        fun stop(ctx: Context) {
            Prefs.setBubble(ctx, false)
            ctx.stopService(Intent(ctx, BubbleService::class.java))
        }

        fun isOn() = running != null

        /** Out of the way while one of Jaimi's own pages is open (it would cover the keyboard), back after. */
        fun hide(hidden: Boolean) {
            running?.sprite?.visibility = if (hidden) View.GONE else View.VISIBLE
        }

        /** Something rang or was set: Jaimi looks pleased. */
        fun cheer(@Suppress("UNUSED_PARAMETER") ctx: Context) {
            running?.sprite?.post { running?.sprite?.play("happy") }
        }
    }

    private var sprite: SpriteView? = null
    private lateinit var wm: WindowManager
    private lateinit var lp: WindowManager.LayoutParams

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == STOP) {
            stop(this)
            return START_NOT_STICKY
        }
        foreground()
        if (sprite == null && Perms.overlay(this)) show()
        return START_STICKY
    }

    private fun foreground() {
        val nm = getSystemService(NotificationManager::class.java)
        if (nm.getNotificationChannel(CHANNEL) == null) {
            val c = NotificationChannel(CHANNEL, getString(R.string.bubble_channel), NotificationManager.IMPORTANCE_MIN)
            c.setShowBadge(false)
            nm.createNotificationChannel(c)
        }
        val open = PendingIntent.getActivity(
            this, 1, Intent(this, ChatActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE,
        )
        val away = PendingIntent.getService(
            this, 2, Intent(this, BubbleService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE,
        )
        val n = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_jaimi)
            .setContentText(getString(R.string.bubble_note))
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, getString(R.string.bubble_off), away).build())
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(1, n)
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun show() {
        wm = getSystemService(WindowManager::class.java)
        val size = Ui.dp(this, 84f)
        val screen = resources.displayMetrics
        lp = WindowManager.LayoutParams(
            size, size,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = Prefs.bubbleX(this@BubbleService).takeIf { it >= 0 } ?: (screen.widthPixels - size)
            y = Prefs.bubbleY(this@BubbleService).takeIf { it >= 0 } ?: (screen.heightPixels * 2 / 3)
        }
        val v = SpriteView(this)
        v.contentDescription = getString(R.string.app_name)
        val slop = ViewConfiguration.get(this).scaledTouchSlop
        var downX = 0f
        var downY = 0f
        var startX = 0
        var startY = 0
        var moved = false
        v.setOnTouchListener { _, e ->
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = e.rawX; downY = e.rawY; startX = lp.x; startY = lp.y; moved = false
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = e.rawX - downX
                    val dy = e.rawY - downY
                    if (moved || abs(dx) > slop || abs(dy) > slop) {
                        moved = true
                        lp.x = (startX + dx).toInt()
                        lp.y = (startY + dy).toInt().coerceIn(0, resources.displayMetrics.heightPixels - size)
                        wm.updateViewLayout(v, lp)
                    }
                }
                MotionEvent.ACTION_UP -> {
                    if (moved) {
                        // settle at the nearer edge, like the desktop's tuck
                        val w = resources.displayMetrics.widthPixels
                        lp.x = if (lp.x + size / 2 < w / 2) 0 else w - size
                        wm.updateViewLayout(v, lp)
                        Prefs.setBubbleAt(this, lp.x, lp.y)
                    } else {
                        startActivity(
                            Intent(this, ChatActivity::class.java)
                                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT),
                        )
                    }
                }
            }
            true
        }
        wm.addView(v, lp)
        sprite = v
        running = this
    }

    override fun onDestroy() {
        sprite?.let { runCatching { wm.removeView(it) } }
        sprite = null
        running = null
        super.onDestroy()
    }
}
