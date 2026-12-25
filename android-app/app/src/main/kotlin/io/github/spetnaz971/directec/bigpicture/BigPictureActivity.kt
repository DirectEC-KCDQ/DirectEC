// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.bigpicture

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.hardware.input.InputManager
import android.os.BatteryManager
import android.os.Bundle
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager.LayoutParams
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.ComposeView
import androidx.core.net.toUri
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import io.github.spetnaz971.directec.core.PadNews
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.phoneLocales
import io.github.spetnaz971.directec.data.Theme
import io.github.spetnaz971.directec.session.Controllers
import io.github.spetnaz971.directec.session.PadListener
import io.github.spetnaz971.directec.session.PadSink
import io.github.spetnaz971.directec.session.Peripheral
import io.github.spetnaz971.directec.session.PlayGame
import io.github.spetnaz971.directec.session.Rumble
import io.github.spetnaz971.directec.session.SessionService
import io.github.spetnaz971.directec.session.UsbPads
import io.github.spetnaz971.directec.ui.AppModel
import io.github.spetnaz971.directec.ui.DirectEcTheme
import io.github.spetnaz971.directec.ui.NoticeDialog
import io.github.spetnaz971.directec.ui.Steering
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val PADS_MS = 30_000L

private const val COARSE = 12

class BigPictureActivity : ComponentActivity(), Stagehand {
    private val model by lazy { AppModel.of(application) }
    private val pictures by lazy { model.bigPicture }
    private lateinit var controllers: Controllers
    private lateinit var usbPads: UsbPads
    private val steering by lazy { Steering(window.decorView, {}, {}) { onBackPressedDispatcher.onBackPressed() } }

    private var isLeaving = false
    private val session = registerForActivityResult(PlayGame()) { outcome ->
        model.ended(outcome)
        if (isLeaving) finish()
    }

    private val isPlain: Boolean get() = pictures.stage.value is BigPicture.Stage.Shown && model.notice.value == null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Texts.speak(assets, model.preferences.options.value.language, phoneLocales())
        window.addFlags(LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.attributes = window.attributes.apply { layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS }
        WindowCompat.setDecorFitsSystemWindows(window, false)
        controllers = Controllers(
            getSystemService(InputManager::class.java), actsAsXbox = false, onCountChange = { tellPads() }, onMenu = pictures::openMenu,
            onLeave = {}, sink = Sink(),
        )
        usbPads = UsbPads(this, controllers, listener, asks = false)
        val stack = Stack(this)
        setContentView(stack)
        val cover = ComposeView(this)
        cover.setContent {
            val stage by pictures.stage.collectAsStateWithLifecycle()
            val notice by model.notice.collectAsStateWithLifecycle()
            DirectEcTheme(Theme.Night) {
                OpeningCover(stage, retry = pictures::open, useClient = ::openClient, leave = ::leave)
                notice?.let { NoticeDialog(it, model) }
            }
        }
        stack.addView(cover)
        pictures.show(this, this, stack)
        onBackPressedDispatcher.addCallback(this) { if (isPlain) pictures.goBack() else leave() }
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (true) {
                    tellPads()
                    delay(PADS_MS)
                }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        controllers.start()
        usbPads.start()
        pictures.open()
    }

    override fun onStop() {
        usbPads.isWanted = false
        usbPads.stop(isKept = SessionService.isRunning(this))
        controllers.stop()
        pictures.sleep()
        super.onStop()
    }

    override fun onDestroy() {
        pictures.leave(this)
        super.onDestroy()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus) return controllers.release()
        WindowInsetsControllerCompat(window, window.decorView).run {
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            hide(WindowInsetsCompat.Type.systemBars())
        }
    }

    @SuppressLint("RestrictedApi")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean = isPlain && controllers.key(event) || super.dispatchKeyEvent(event)

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean = !isPlain && steering.press(event) || super.onKeyDown(keyCode, event)

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean =
        isPlain && controllers.motion(event) || super.dispatchGenericMotionEvent(event)

    private val models = mutableMapOf<Int, Pair<Int, Int>>()

    private inner class Sink : PadSink {
        private val before = mutableMapOf<Int, List<Int>>()

        override fun send(slot: Int, vendor: Int, product: Int, version: Int, buttons: Int, axes: ShortArray, name: String) {
            models[slot] = vendor to product
            val now = axes.map { it.toInt() shr COARSE } + buttons
            if (before.put(slot, now) != now) pictures.hold(slot, buttons, axes)
        }

        override fun gone(slot: Int) {
            models -= slot
            before -= slot
        }
    }

    private fun tellPads() {
        val ready = usbPads.ready
        val pads = controllers.peripherals().filter { it.kind == Peripheral.Kind.Controller }.mapNotNull { pad ->
            val slot = pad.player?.minus(1) ?: return@mapNotNull null
            val model = models[slot] ?: return@mapNotNull null
            val status = InputDevice.getDevice(pad.id)?.batteryState?.status
            PadNews(
                slot, model.first, model.second, pad.name, pad.battery, status == BatteryManager.BATTERY_STATUS_CHARGING,
                pad.vibrates || model in ready,
            )
        }
        pictures.setPads(pads)
    }

    private val listener = object : PadListener {
        override val use: PadListener.Use?
            get() = if (!hasWindowFocus()) null else if (isPlain) PadListener.Use.Game else PadListener.Use.Menu

        override fun answer(button: Int) = Unit

        override fun key(keyCode: Int, isDown: Boolean, repeat: Int) {
            val action = if (isDown) KeyEvent.ACTION_DOWN else KeyEvent.ACTION_UP
            window.decorView.dispatchKeyEvent(KeyEvent(0, 0, action, keyCode, repeat))
        }
    }

    override fun play(app: Int) {
        val game = model.library.games.value.find { it.isFromSteam && it.steamApp == app } ?: return
        model.play(game) {
            pictures.makeRoomFor(app)
            session.launch(it)
        }
    }

    private fun openClient() {
        isLeaving = true
        model.openSteam(true) { session.launch(it) }
    }

    override fun leave() = finish()

    override fun browse(address: String) = start(Intent(Intent.ACTION_VIEW, address.toUri()))

    override fun openSettings(action: String) = start(Intent(action))

    private fun start(intent: Intent) = try {
        startActivity(intent)
    } catch (_: ActivityNotFoundException) {
    }

    override fun rumble(slot: Int, rumble: Rumble, milliseconds: Long) {
        val motor = controllers.seatOf(slot)?.motor
        if (motor == null) usbPads.isWanted = true
        motor?.vibrate(Rumble(rumble.low shr 8, rumble.high shr 8), milliseconds)
    }

    @SuppressLint("ViewConstructor")
    private inner class Stack(context: Context) : FrameLayout(context) {
        private var under: View? = null
        private var waiting: MutableList<MotionEvent>? = null

        override fun dispatchTouchEvent(event: MotionEvent): Boolean {
            if (!isPlain) return super.dispatchTouchEvent(event)
            if (event.actionMasked == MotionEvent.ACTION_DOWN) {
                waiting?.forEach(MotionEvent::recycle)
                val events = mutableListOf(MotionEvent.obtain(event))
                waiting = events
                pictures.find(event.x, event.y) { page ->
                    if (waiting !== events) return@find
                    waiting = null
                    under = page
                    for (each in events) {
                        give(each)
                        each.recycle()
                    }
                }
                return true
            }
            waiting?.add(MotionEvent.obtain(event)) ?: give(event)
            return true
        }

        private fun give(event: MotionEvent) {
            val page = under ?: return super.dispatchTouchEvent(event).let {}
            event.offsetLocation(-page.x, -page.y)
            page.dispatchTouchEvent(event)
            event.offsetLocation(page.x, page.y)
        }
    }

    companion object {
        fun open(context: Context) = context.startActivity(Intent(context, BigPictureActivity::class.java))
    }
}
