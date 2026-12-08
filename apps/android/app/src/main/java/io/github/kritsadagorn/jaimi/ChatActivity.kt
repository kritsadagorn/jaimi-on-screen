package io.github.kritsadagorn.jaimi

import android.Manifest
import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.text.InputType
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.ImageButton
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import org.json.JSONObject

/** The chat: type or speak to Jaimi; answers come as text or, for worked-out sums, as cards. */
class ChatActivity : Activity() {
    private lateinit var list: LinearLayout
    private lateinit var scroll: ScrollView
    private lateinit var input: EditText
    private lateinit var face: SpriteView
    private var recognizer: SpeechRecognizer? = null

    private val wrap = LinearLayout.LayoutParams.WRAP_CONTENT
    private val match = LinearLayout.LayoutParams.MATCH_PARENT
    private fun dp(v: Float) = Ui.dp(this, v)

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(layout())
        say(JSONObject().put("body", getString(R.string.hello)))
        if (!Prefs.setupSeen(this)) startActivity(Intent(this, SetupActivity::class.java))
        Alarms.restore(this)
        handleShared(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleShared(intent)
    }

    override fun onResume() {
        super.onResume()
        BubbleService.hide(true)
        if (Prefs.bubble(this) && Perms.overlay(this) && !BubbleService.isOn()) BubbleService.start(this)
    }

    override fun onPause() {
        BubbleService.hide(false)
        super.onPause()
    }

    override fun onDestroy() {
        recognizer?.destroy()
        super.onDestroy()
    }

    /** Text selected in another app and sent with "Ask Jaimi". */
    private fun handleShared(i: Intent?) {
        val t = i?.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.toString()?.trim()
        if (!t.isNullOrEmpty()) send(t)
    }

    private fun layout(): View {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Ui.BG)
        }
        Ui.fitBars(root)

        val head = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(12f), dp(8f), dp(12f), dp(8f))
        }
        face = SpriteView(this)
        head.addView(face, LinearLayout.LayoutParams(dp(48f), dp(48f)))
        head.addView(Ui.text(this, getString(R.string.app_name), 18f, Ui.INK, true).apply {
            setPadding(dp(8f), 0, 0, 0)
        }, LinearLayout.LayoutParams(0, wrap, 1f))
        head.addView(Ui.button(this, getString(R.string.settings), Ui.CARD, Ui.INK).apply {
            setOnClickListener { startActivity(Intent(this@ChatActivity, SetupActivity::class.java)) }
        })
        root.addView(head, LinearLayout.LayoutParams(match, wrap))

        list = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(14f), dp(4f), dp(14f), dp(12f))
        }
        scroll = ScrollView(this).apply {
            isFillViewport = true
            addView(list, LinearLayout.LayoutParams(match, wrap))
        }
        root.addView(scroll, LinearLayout.LayoutParams(match, 0, 1f))

        val bar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(14f), dp(4f), dp(6f), dp(4f))
            background = Ui.round(Ui.CARD, dp(24f).toFloat())
        }
        input = EditText(this).apply {
            hint = getString(R.string.chat_hint)
            setHintTextColor(Ui.DIM)
            setTextColor(Ui.INK)
            typeface = Ui.font(this@ChatActivity)
            textSize = 16f
            background = null
            // one line to the keyboard, so its Enter key sends; long messages still wrap, and a pasted recipe keeps
            // its lines
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            imeOptions = EditorInfo.IME_ACTION_SEND
            setHorizontallyScrolling(false)
            maxLines = 4
            setOnEditorActionListener { _, action, e ->
                val enter = e?.keyCode == KeyEvent.KEYCODE_ENTER && e.action == KeyEvent.ACTION_DOWN
                if (action == EditorInfo.IME_ACTION_SEND || enter) {
                    sendInput(); true
                } else {
                    false
                }
            }
        }
        bar.addView(input, LinearLayout.LayoutParams(0, wrap, 1f))
        bar.addView(ImageButton(this).apply {
            setImageResource(R.drawable.ic_mic)
            background = null
            contentDescription = getString(R.string.mic)
            setOnClickListener { listen() }
        }, LinearLayout.LayoutParams(dp(44f), dp(44f)))
        bar.addView(Ui.button(this, getString(R.string.send)).apply {
            setOnClickListener { sendInput() }
        })
        val barWrap = LinearLayout(this).apply {
            setPadding(dp(10f), dp(6f), dp(10f), dp(10f))
            addView(bar, LinearLayout.LayoutParams(match, wrap))
        }
        root.addView(barWrap, LinearLayout.LayoutParams(match, wrap))
        return root
    }

    private fun sendInput() {
        val t = input.text.toString().trim()
        if (t.isEmpty()) return
        input.setText("")
        send(t)
        // the next message goes straight in
        input.requestFocus()
    }

    private fun send(text: String) {
        mine(text)
        handle(Core.run(this, "ask", text))
    }

    /** What the core answered: shown, spoken, a media key pressed, the alarm set. */
    private fun handle(r: JSONObject) {
        if (r.optString("title").isNotEmpty() || r.optString("body").isNotEmpty()) say(r)
        val action = r.optString("action")
        when {
            action == "speak" -> Speaker.say(this, r.optString("say"))
            action.startsWith("media:") -> Media.press(this, action.removePrefix("media:"))
        }
        if (r.optBoolean("happy")) {
            face.play("happy")
            BubbleService.cheer(this)
        }
        Alarms.set(this, r.optLong("next"))
    }

    private fun mine(text: String) {
        val t = Ui.text(this, text, 15f, Ui.ON_PINK).apply {
            background = Ui.round(Ui.PINK, dp(16f).toFloat())
            setPadding(dp(12f), dp(8f), dp(12f), dp(8f))
            maxWidth = (resources.displayMetrics.widthPixels * 0.78).toInt()
            setTextIsSelectable(true)
        }
        add(t, Gravity.END)
    }

    /** One of Jaimi's answers. */
    private fun say(r: JSONObject) {
        val col = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = Ui.round(Ui.CARD, dp(16f).toFloat())
            setPadding(dp(14f), dp(10f), dp(14f), dp(12f))
        }
        val title = r.optString("title")
        if (title.isNotEmpty()) {
            val swatch = r.optLong("swatch", -1)
            val row = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }
            if (swatch >= 0) {
                row.addView(View(this).apply {
                    background = Ui.round((0xff000000 or swatch).toInt(), dp(6f).toFloat())
                }, LinearLayout.LayoutParams(dp(22f), dp(22f)).apply { marginEnd = dp(8f) })
            }
            row.addView(Ui.text(this, title, 20f, Ui.INK, true).apply { setTextIsSelectable(true) })
            col.addView(row)
        }
        val cards = r.optJSONArray("cards")
        if (cards != null && cards.length() > 0) {
            for (i in 0 until cards.length()) col.addView(card(cards.getJSONObject(i)), spaced(8f))
        } else if (r.optString("body").isNotEmpty()) {
            col.addView(Ui.text(this, r.optString("body"), 15f).apply { setTextIsSelectable(true) },
                if (title.isNotEmpty()) spaced(4f) else LinearLayout.LayoutParams(wrap, wrap))
        }
        val note = r.optString("note")
        if (note.isNotEmpty()) col.addView(Ui.text(this, note, 12f, Ui.DIM), spaced(6f))

        val actions = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val link = r.optString("link")
        if (link.isNotEmpty()) {
            actions.addView(Ui.button(this, r.optString("linkLabel")).apply {
                setOnClickListener { handle(Core.run(this@ChatActivity, "link", link)) }
            }, LinearLayout.LayoutParams(wrap, wrap).apply { marginEnd = dp(8f) })
        }
        val copy = r.optString("copy")
        if (copy.isNotEmpty()) {
            actions.addView(Ui.button(this, getString(R.string.copy), Ui.LINE, Ui.INK).apply {
                setOnClickListener { copy(copy) }
            })
        }
        if (actions.childCount > 0) col.addView(actions, spaced(10f))
        add(col, Gravity.START)
    }

    /** One case of a worked-out answer: label on the left, number on the right, the result in bold. */
    private fun card(c: JSONObject): View {
        val rows = c.optJSONArray("rows")
        if (rows == null || rows.length() == 0) return Ui.text(this, c.optString("text"), 13f, Ui.DIM)
        val main = c.optBoolean("main")
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = if (main) {
                Ui.round(Ui.PINK_CARD, dp(12f).toFloat(), dp(1f), Ui.PINK_DEEP)
            } else {
                Ui.round(Ui.BG, dp(12f).toFloat(), dp(1f), Ui.LINE)
            }
            setPadding(dp(12f), dp(8f), dp(12f), dp(10f))
        }
        val heading = c.optString("heading")
        if (heading.isNotEmpty()) box.addView(Ui.text(this, heading, 13f, if (main) Ui.PINK else Ui.DIM, true))
        for (i in 0 until rows.length()) {
            val r = rows.getJSONArray(i)
            val strong = r.optBoolean(2)
            val line = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(0, dp(if (strong) 6f else 3f), 0, 0)
            }
            line.addView(Ui.text(this, r.optString(0), if (strong) 15f else 14f, Ui.INK, strong),
                LinearLayout.LayoutParams(0, wrap, 1f))
            line.addView(Ui.text(this, r.optString(1), if (strong) 15f else 14f, Ui.INK, strong).apply {
                gravity = Gravity.END
            })
            box.addView(line, LinearLayout.LayoutParams(match, wrap))
        }
        return box
    }

    private fun spaced(top: Float) = LinearLayout.LayoutParams(match, wrap).apply { topMargin = dp(top) }

    private fun add(v: View, side: Int) {
        list.addView(v, LinearLayout.LayoutParams(if (side == Gravity.START) match else wrap, wrap).apply {
            gravity = side
            topMargin = dp(10f)
        })
        // to the bottom (fullScroll would also move focus out of the text box)
        scroll.post { scroll.smoothScrollTo(0, list.height) }
    }

    private fun copy(text: String) {
        getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("Jaimi", text))
        // Android 13 and later show their own note
        if (Build.VERSION.SDK_INT < 33) Toast.makeText(this, R.string.copied, Toast.LENGTH_SHORT).show()
    }

    // --- speaking instead of typing: the phone's own speech-to-text

    private fun listen() {
        if (!Perms.mic(this)) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), MIC)
            return
        }
        if (!SpeechRecognizer.isRecognitionAvailable(this)) {
            Toast.makeText(this, R.string.no_speech, Toast.LENGTH_LONG).show()
            return
        }
        val sr = recognizer ?: SpeechRecognizer.createSpeechRecognizer(this).also { recognizer = it }
        sr.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(p: Bundle?) { input.hint = getString(R.string.listening) }
            override fun onPartialResults(b: Bundle?) {
                b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.let { input.setText(it) }
            }
            override fun onResults(b: Bundle?) {
                input.hint = getString(R.string.chat_hint)
                val t = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()
                if (!t.isNullOrBlank()) {
                    input.setText("")
                    send(t)
                }
            }
            override fun onError(error: Int) {
                input.hint = getString(R.string.chat_hint)
                Toast.makeText(this@ChatActivity, R.string.speech_error, Toast.LENGTH_SHORT).show()
            }
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(rms: Float) {}
            override fun onBufferReceived(b: ByteArray?) {}
            override fun onEndOfSpeech() {}
            override fun onEvent(type: Int, b: Bundle?) {}
        })
        val i = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
        if (Core.thai()) i.putExtra(RecognizerIntent.EXTRA_LANGUAGE, "th-TH")
        sr.startListening(i)
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        if (code == MIC && Perms.mic(this)) listen()
    }

    private companion object {
        const val MIC = 7
    }
}

/** What "next song", "louder" press: the phone's media keys and volume. */
object Media {
    fun press(ctx: android.content.Context, what: String) {
        val am = ctx.getSystemService(android.media.AudioManager::class.java) ?: return
        fun key(code: Int) {
            am.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
            am.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
        }
        val music = android.media.AudioManager.STREAM_MUSIC
        val show = android.media.AudioManager.FLAG_SHOW_UI
        when (what) {
            "playpause" -> key(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE)
            "next" -> key(KeyEvent.KEYCODE_MEDIA_NEXT)
            "previous" -> key(KeyEvent.KEYCODE_MEDIA_PREVIOUS)
            "volume-up" -> am.adjustStreamVolume(music, android.media.AudioManager.ADJUST_RAISE, show)
            "volume-down" -> am.adjustStreamVolume(music, android.media.AudioManager.ADJUST_LOWER, show)
            "mute" -> am.adjustStreamVolume(music, android.media.AudioManager.ADJUST_TOGGLE_MUTE, show)
        }
    }
}
