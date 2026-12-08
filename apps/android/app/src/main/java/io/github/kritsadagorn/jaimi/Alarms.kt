package io.github.kritsadagorn.jaimi

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build

/** The phone's alarm clock, set for the next timer or reminder the core keeps. */
object Alarms {
    const val CHANNEL = "reminders"

    private fun ringing(ctx: Context): PendingIntent = PendingIntent.getBroadcast(
        ctx, 0, Intent(ctx, AlarmReceiver::class.java),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    /** Set the alarm for `at` (unix seconds); 0 clears it. */
    fun set(ctx: Context, at: Long) {
        val am = ctx.getSystemService(AlarmManager::class.java) ?: return
        val pi = ringing(ctx)
        am.cancel(pi)
        if (at <= 0) return
        val ms = at * 1000
        if (Perms.exactAlarms(ctx)) {
            am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ms, pi)
        } else {
            // without "Remind on time" the system may ring it a few minutes late
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ms, pi)
        }
    }

    /** Set again from the core's files (after a restart, an update, a new time zone). */
    fun restore(ctx: Context) = set(ctx, Core.run(ctx, "next").optLong("next"))

    fun channel(ctx: Context) {
        val nm = ctx.getSystemService(NotificationManager::class.java) ?: return
        if (nm.getNotificationChannel(CHANNEL) != null) return
        val c = NotificationChannel(CHANNEL, ctx.getString(R.string.reminder_channel), NotificationManager.IMPORTANCE_HIGH)
        c.enableVibration(true)
        nm.createNotificationChannel(c)
    }
}

/** The alarm rang: show what is due, set the next one. */
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        val due = Core.run(ctx, "due")
        val rang = due.optJSONArray("rang")
        if (rang != null && rang.length() > 0) {
            Alarms.channel(ctx)
            val nm = ctx.getSystemService(NotificationManager::class.java)
            val open = PendingIntent.getActivity(
                ctx, 0, Intent(ctx, ChatActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE,
            )
            for (i in 0 until rang.length()) {
                val r = rang.getJSONObject(i)
                val n = Notification.Builder(ctx, Alarms.CHANNEL)
                    .setSmallIcon(R.drawable.ic_stat_jaimi)
                    .setContentTitle(r.optString("title"))
                    .setContentText(r.optString("text"))
                    .setCategory(if (r.optBoolean("timer")) Notification.CATEGORY_ALARM else Notification.CATEGORY_REMINDER)
                    .setContentIntent(open)
                    .setAutoCancel(true)
                    .build()
                nm?.notify(1000 + r.optInt("id"), n)
            }
            BubbleService.cheer(ctx)
        }
        Alarms.set(ctx, due.optLong("next"))
    }
}

/** The phone started, the app was updated, or the clock changed: set the alarm again, float Jaimi if asked to. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        Alarms.restore(ctx)
        val boot = intent.action == Intent.ACTION_BOOT_COMPLETED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED
        if (boot && Prefs.startOnBoot(ctx) && Prefs.bubble(ctx) && Perms.overlay(ctx)) {
            BubbleService.start(ctx)
        }
    }
}

/** What the user chose, kept between runs. */
object Prefs {
    private fun p(ctx: Context) = ctx.getSharedPreferences("jaimi", Context.MODE_PRIVATE)
    fun setupSeen(ctx: Context) = p(ctx).getBoolean("setup_seen", false)
    fun setSetupSeen(ctx: Context) = p(ctx).edit().putBoolean("setup_seen", true).apply()
    fun startOnBoot(ctx: Context) = p(ctx).getBoolean("start_on_boot", true)
    fun setStartOnBoot(ctx: Context, on: Boolean) = p(ctx).edit().putBoolean("start_on_boot", on).apply()
    /** Jaimi was floating when last left. */
    fun bubble(ctx: Context) = p(ctx).getBoolean("bubble", false)
    fun setBubble(ctx: Context, on: Boolean) = p(ctx).edit().putBoolean("bubble", on).apply()
    fun bubbleX(ctx: Context) = p(ctx).getInt("bubble_x", -1)
    fun bubbleY(ctx: Context) = p(ctx).getInt("bubble_y", -1)
    fun setBubbleAt(ctx: Context, x: Int, y: Int) = p(ctx).edit().putInt("bubble_x", x).putInt("bubble_y", y).apply()
}

/** Whether each permission is granted. */
object Perms {
    fun overlay(ctx: Context) = android.provider.Settings.canDrawOverlays(ctx)

    fun notifications(ctx: Context) = Build.VERSION.SDK_INT < 33 ||
        ctx.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) == android.content.pm.PackageManager.PERMISSION_GRANTED

    fun exactAlarms(ctx: Context) = Build.VERSION.SDK_INT < 31 ||
        ctx.getSystemService(AlarmManager::class.java)?.canScheduleExactAlarms() == true

    fun battery(ctx: Context) =
        ctx.getSystemService(android.os.PowerManager::class.java)?.isIgnoringBatteryOptimizations(ctx.packageName) == true

    fun mic(ctx: Context) =
        ctx.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) == android.content.pm.PackageManager.PERMISSION_GRANTED
}
