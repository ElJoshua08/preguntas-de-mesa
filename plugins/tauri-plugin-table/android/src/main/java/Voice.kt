package app.preguntasdemesa.table

import android.content.Context
import android.media.AudioAttributes
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import java.util.Locale

/**
 * The system voice in Spanish. [report] receives `word`, with the position of the word being said,
 * and then `done` or `failed`. It is called from threads of the speech engine.
 */
class Voice(context: Context, private val report: (event: String, id: Int, position: Int) -> Unit) {
    private val main = Handler(Looper.getMainLooper())
    private val waiting = mutableListOf<(String) -> Unit>()
    private var status: String? = null
    private val engine = TextToSpeech(context) { result -> main.post { settle(result) } }

    init {
        // Some engines never answer; the game must not wait for them.
        main.postDelayed({ if (status == null) finish(UNAVAILABLE) }, START_TIMEOUT_MS)
    }

    private fun settle(result: Int) {
        if (result != TextToSpeech.SUCCESS) return finish(UNAVAILABLE)
        val hasSpanish = LOCALES.any { engine.setLanguage(it) >= TextToSpeech.LANG_AVAILABLE }
        if (!hasSpanish) return finish(NO_SPANISH)
        engine.setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_GAME)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .build()
        )
        engine.setOnUtteranceProgressListener(Progress())
        finish(READY)
    }

    private fun finish(result: String) {
        status = result
        waiting.forEach { it(result) }
        waiting.clear()
    }

    fun whenReady(action: (String) -> Unit) {
        main.post { status?.let(action) ?: waiting.add(action) }
    }

    fun speak(id: Int, text: String, rate: Float): Boolean {
        engine.setSpeechRate(rate)
        return engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, id.toString()) == TextToSpeech.SUCCESS
    }

    fun hush() {
        engine.stop()
    }

    fun shutdown() = engine.shutdown()

    private inner class Progress : UtteranceProgressListener() {
        override fun onStart(id: String) = Unit

        // Only engines that know their timing call this, and only since Android 8.
        override fun onRangeStart(id: String, start: Int, end: Int, frame: Int) =
            report("word", id.toInt(), start)

        override fun onDone(id: String) = report("done", id.toInt(), 0)

        override fun onStop(id: String, interrupted: Boolean) = report("done", id.toInt(), 0)

        @Deprecated("Replaced by onError(String, Int)")
        override fun onError(id: String) = report("failed", id.toInt(), 0)

        override fun onError(id: String, errorCode: Int) = report("failed", id.toInt(), 0)
    }

    companion object {
        const val READY = "ready"
        const val NO_SPANISH = "no_spanish"
        const val UNAVAILABLE = "unavailable"
        private const val START_TIMEOUT_MS = 6000L
        private val LOCALES = listOf(Locale("es", "ES"), Locale("es"))
    }
}
