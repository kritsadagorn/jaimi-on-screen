package io.github.kritsadagorn.jaimi

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView

/**
 * Everything Jaimi asks for, each with what it is for and whether it is allowed. Opened on the first run and from
 * the chat's Settings; statuses are checked again each time the page comes back (after the system's own pages).
 */
class SetupActivity : Activity() {
    private class Row(val granted: () -> Boolean, val status: TextView, val button: TextView)

    private val rows = mutableListOf<Row>()
    private lateinit var bubble: TextView
    private val wrap = LinearLayout.LayoutParams.WRAP_CONTENT
    private val match = LinearLayout.LayoutParams.MATCH_PARENT
    private fun dp(v: Float) = Ui.dp(this, v)

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val col = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(18f), dp(12f), dp(18f), dp(24f))
        }
        col.addView(Ui.text(this, getString(R.string.setup_title), 22f, Ui.INK, true))
        col.addView(Ui.text(this, getString(R.string.setup_intro), 14f, Ui.DIM), spaced(6f))

        row(col, R.string.perm_overlay, R.string.perm_overlay_why, { Perms.overlay(this) }) {
            startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, pkg()))
        }
        // before Android 13 notifications need no asking
        if (Build.VERSION.SDK_INT >= 33) {
            row(col, R.string.perm_notify, R.string.perm_notify_why, { Perms.notifications(this) }) {
                ask(Manifest.permission.POST_NOTIFICATIONS, "notify") {
                    startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, packageName))
                }
            }
        }
        if (Build.VERSION.SDK_INT >= 31) {
            row(col, R.string.perm_exact, R.string.perm_exact_why, { Perms.exactAlarms(this) }) {
                startActivity(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, pkg()))
            }
        }
        row(col, R.string.perm_battery, R.string.perm_battery_why, { Perms.battery(this) }) {
            @Suppress("BatteryLife")
            startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkg()))
        }
        row(col, R.string.perm_mic, R.string.perm_mic_why, { Perms.mic(this) }) {
            ask(Manifest.permission.RECORD_AUDIO, "mic") { appSettings() }
        }

        col.addView(Switch(this).apply {
            text = getString(R.string.start_on_boot)
            setTextColor(Ui.INK)
            typeface = Ui.font(this@SetupActivity)
            textSize = 15f
            isChecked = Prefs.startOnBoot(this@SetupActivity)
            setOnCheckedChangeListener { _, on -> Prefs.setStartOnBoot(this@SetupActivity, on) }
        }, spaced(20f))

        bubble = Ui.button(this, "").apply {
            setOnClickListener {
                if (BubbleService.isOn()) {
                    BubbleService.stop(this@SetupActivity)
                } else if (Perms.overlay(this@SetupActivity)) {
                    BubbleService.start(this@SetupActivity)
                } else {
                    android.widget.Toast.makeText(this@SetupActivity, R.string.need_overlay, android.widget.Toast.LENGTH_LONG).show()
                }
                it.postDelayed({ refresh() }, 300)
            }
        }
        col.addView(bubble, LinearLayout.LayoutParams(wrap, wrap).apply { topMargin = dp(14f) })

        col.addView(Ui.text(this, getString(R.string.autostart_title), 15f, Ui.INK, true), spaced(26f))
        col.addView(Ui.text(this, getString(R.string.autostart_text), 13f, Ui.DIM), spaced(4f))
        col.addView(Ui.button(this, getString(R.string.open_app_settings), Ui.CARD, Ui.INK).apply {
            setOnClickListener { appSettings() }
        }, LinearLayout.LayoutParams(wrap, wrap).apply { topMargin = dp(8f) })

        col.addView(Ui.button(this, getString(R.string.done)).apply {
            gravity = Gravity.CENTER
            setOnClickListener {
                Prefs.setSetupSeen(this@SetupActivity)
                finish()
            }
        }, LinearLayout.LayoutParams(match, wrap).apply { topMargin = dp(28f) })

        val scroll = ScrollView(this).apply {
            setBackgroundColor(Ui.BG)
            addView(col, LinearLayout.LayoutParams(match, wrap))
        }
        Ui.fitBars(scroll)
        setContentView(scroll)
    }

    override fun onResume() {
        super.onResume()
        // not over Jaimi's own pages
        BubbleService.hide(true)
        refresh()
    }

    override fun onPause() {
        Prefs.setSetupSeen(this)
        BubbleService.hide(false)
        super.onPause()
    }

    private fun refresh() {
        for (r in rows) {
            val ok = r.granted()
            r.status.text = getString(if (ok) R.string.allowed else R.string.not_yet)
            r.status.setTextColor(if (ok) Ui.PINK else Ui.DIM)
            r.button.visibility = if (ok) View.GONE else View.VISIBLE
        }
        bubble.text = getString(if (BubbleService.isOn()) R.string.bubble_off else R.string.bubble_on)
        // allowed "on time" since the alarm was set: set it again, exactly
        Alarms.restore(this)
    }

    private fun row(col: LinearLayout, title: Int, why: Int, granted: () -> Boolean, allow: () -> Unit) {
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = Ui.round(Ui.CARD, dp(14f).toFloat())
            setPadding(dp(14f), dp(12f), dp(14f), dp(12f))
        }
        val top = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }
        top.addView(Ui.text(this, getString(title), 16f, Ui.INK, true), LinearLayout.LayoutParams(0, wrap, 1f))
        val status = Ui.text(this, "", 13f, Ui.DIM, true)
        top.addView(status)
        box.addView(top)
        box.addView(Ui.text(this, getString(why), 13f, Ui.DIM), spaced(2f))
        val button = Ui.button(this, getString(R.string.allow)).apply { setOnClickListener { allow() } }
        box.addView(button, LinearLayout.LayoutParams(wrap, wrap).apply { topMargin = dp(10f) })
        col.addView(box, spaced(12f))
        rows += Row(granted, status, button)
    }

    /** A runtime permission: the system's question the first time, the app's settings page once it was refused. */
    private fun ask(permission: String, key: String, otherwise: () -> Unit) {
        val prefs = getSharedPreferences("jaimi", MODE_PRIVATE)
        val asked = prefs.getBoolean("asked_$key", false)
        if (asked && !shouldShowRequestPermissionRationale(permission)) {
            otherwise()
        } else {
            prefs.edit().putBoolean("asked_$key", true).apply()
            requestPermissions(arrayOf(permission), 1)
        }
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        refresh()
    }

    private fun pkg() = Uri.parse("package:$packageName")

    private fun appSettings() = startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, pkg()))

    private fun spaced(top: Float) = LinearLayout.LayoutParams(match, wrap).apply { topMargin = dp(top) }
}
