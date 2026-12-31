package app.preguntasdemesa.table

import android.app.Activity
import android.view.WindowManager
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.WindowCompat

@InvokeArg
class SpeakArgs {
    var id: Int = 0
    var text: String = ""
    var rate: Float = 1.0f
}

@InvokeArg
class KeepScreenOnArgs {
    var on: Boolean = true
}

@InvokeArg
class DarkBarsArgs {
    var dark: Boolean = false
}

@TauriPlugin
class TablePlugin(private val activity: Activity) : Plugin(activity) {
    private val voice = Voice(activity.applicationContext) { event, id, position ->
        activity.runOnUiThread {
            trigger(event, JSObject().put("id", id).put("position", position))
        }
    }

    /** Answers once the engine has started, so the first question is not read by nobody. */
    @Command
    fun voiceStatus(invoke: Invoke) = voice.whenReady { status ->
        invoke.resolve(JSObject().put("status", status))
    }

    @Command
    fun speak(invoke: Invoke) {
        val args = invoke.parseArgs(SpeakArgs::class.java)
        voice.whenReady { status ->
            val spoken = status == Voice.READY && voice.speak(args.id, args.text, args.rate)
            invoke.resolve(JSObject().put("spoken", spoken))
        }
    }

    @Command
    fun hush(invoke: Invoke) {
        voice.hush()
        invoke.resolve()
    }

    @Command
    fun keepScreenOn(invoke: Invoke) {
        val args = invoke.parseArgs(KeepScreenOnArgs::class.java)
        activity.runOnUiThread {
            val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
            if (args.on) activity.window.addFlags(flag) else activity.window.clearFlags(flag)
            invoke.resolve()
        }
    }

    /** The theme can be chosen in the app, so the system bars cannot just follow the phone's. */
    @Command
    fun darkBars(invoke: Invoke) {
        val args = invoke.parseArgs(DarkBarsArgs::class.java)
        activity.runOnUiThread {
            WindowCompat.getInsetsController(activity.window, activity.window.decorView).apply {
                isAppearanceLightStatusBars = !args.dark
                isAppearanceLightNavigationBars = !args.dark
            }
            invoke.resolve()
        }
    }

    override fun onStop(activity: AppCompatActivity) = voice.hush()

    override fun onDestroy(activity: AppCompatActivity) {
        if (activity.isFinishing) voice.shutdown()
    }
}
