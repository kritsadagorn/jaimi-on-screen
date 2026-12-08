package io.github.kritsadagorn.jaimi

import android.content.Context
import org.json.JSONObject
import java.util.Locale
import java.util.TimeZone

/**
 * The Rust core (crates/jaimi-phone): the command parser, tools, skills, lists, notes and reminders. One call, text
 * in and JSON out; its files live in the app's private folder.
 */
object Core {
    init {
        System.loadLibrary("jaimi_phone")
    }

    @JvmStatic
    private external fun call(req: ByteArray): ByteArray

    /** The interface is in Thai (the phone's language). */
    fun thai(): Boolean = Locale.getDefault().language == "th"

    @Synchronized
    fun run(ctx: Context, cmd: String, text: String = ""): JSONObject {
        val ms = System.currentTimeMillis()
        val offset = TimeZone.getDefault().getOffset(ms) / 1000
        val lang = if (thai()) "th" else "en"
        val req = "$cmd\n${ctx.filesDir.absolutePath}\n${ms / 1000}\n$offset\n$lang\n$text"
        return JSONObject(String(call(req.toByteArray(Charsets.UTF_8)), Charsets.UTF_8))
    }
}
