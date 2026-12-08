package io.github.kritsadagorn.jaimi

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.speech.tts.TextToSpeech
import android.widget.Toast
import java.util.Locale

/**
 * "Fix keyboard language" in any app's text-selection menu: text typed with the wrong layout (l;ylfu) comes back
 * as meant (สวัสดี), in place where the app allows it, else copied.
 */
class FixActivity : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val text = intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.toString().orEmpty()
        val readOnly = intent.getBooleanExtra(Intent.EXTRA_PROCESS_TEXT_READONLY, false)
        val fixed = if (text.isBlank()) "" else Core.run(this, "fix", text).optString("text")
        if (fixed.isNotEmpty() && !readOnly) {
            setResult(RESULT_OK, Intent().putExtra(Intent.EXTRA_PROCESS_TEXT, fixed))
        } else if (fixed.isNotEmpty()) {
            getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("Jaimi", fixed))
            Toast.makeText(this, R.string.fixed_copied, Toast.LENGTH_SHORT).show()
        }
        finish()
    }
}

/** "Read aloud" in any app's text-selection menu. */
class SpeakActivity : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val text = intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.toString().orEmpty()
        if (text.isNotBlank()) Speaker.say(this, text)
        finish()
    }
}

/** The phone's own text-to-speech, kept for the app's life so speech goes on after a menu closes. */
object Speaker {
    private var tts: TextToSpeech? = null
    private var ready = false
    private var waiting: String? = null

    fun say(ctx: Context, text: String) {
        val app = ctx.applicationContext
        val t = tts
        if (t != null && ready) {
            speak(t, text)
            return
        }
        waiting = text
        if (t != null) return
        tts = TextToSpeech(app) { status ->
            val tt = tts ?: return@TextToSpeech
            if (status != TextToSpeech.SUCCESS) {
                Toast.makeText(app, R.string.no_tts, Toast.LENGTH_LONG).show()
                tts = null
                return@TextToSpeech
            }
            ready = true
            waiting?.let { speak(tt, it) }
            waiting = null
        }
    }

    private fun speak(t: TextToSpeech, text: String) {
        // Thai letters: a Thai voice; anything else: the phone's language
        val thai = text.any { it in '\u0E00'..'\u0E7F' }
        t.language = if (thai) Locale.forLanguageTag("th-TH") else Locale.getDefault()
        t.speak(text.take(TextToSpeech.getMaxSpeechInputLength()), TextToSpeech.QUEUE_FLUSH, null, "jaimi")
    }
}
