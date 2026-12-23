// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.pm.ActivityInfo
import android.hardware.display.DisplayManager
import android.hardware.input.InputManager
import android.os.Bundle
import android.os.SystemClock
import android.os.VibratorManager
import android.provider.Settings
import android.view.Display
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.View
import android.view.WindowManager.LayoutParams
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ComposeView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import io.github.spetnaz971.directec.core.Achievement
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.NativeCore
import io.github.spetnaz971.directec.core.SessionLog
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.phoneLocales
import io.github.spetnaz971.directec.data.AchievementNews
import io.github.spetnaz971.directec.data.Command
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.ControlsStore
import io.github.spetnaz971.directec.data.Finishing
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.HudStore
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.TaskSource
import io.github.spetnaz971.directec.data.coolingModeFor
import io.github.spetnaz971.directec.data.frameLimits
import io.github.spetnaz971.directec.data.modeFor
import io.github.spetnaz971.directec.data.heldRate
import io.github.spetnaz971.directec.data.refreshRatesOf
import io.github.spetnaz971.directec.data.wholeRates
import io.github.spetnaz971.directec.ui.DirectEcTheme
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive

private const val METER_PERIOD_MS = 500L
private const val SENSORS_PERIOD_MS = 1000L
private const val PRESS_MS = 60L
private const val PICTURE_PERIOD_MS = 100L
private const val RUMBLE_PERIOD_MS = 1000L

/** Radians per second that push the stick to its edge. */
private const val FULL_STICK = 2.5f

/** What a mouse on a table would travel. */
private const val PIXELS_PER_RADIAN = 1200f

private const val ACHIEVEMENTS_PERIOD_MS = 5_000L
private const val ANNOUNCEMENT_MS = 6_000L

/** A game that shows nothing for so long may be waiting for the player. */
private const val LAUNCH_MS = 45_000L

/** The screen of a running game, in a process of its own. */
class SessionActivity : ComponentActivity(), SurfaceHolder.Callback {
    private lateinit var launch: SessionLaunch
    private lateinit var game: GameView
    private lateinit var figures: ComposeView
    private lateinit var overlay: ComposeView
    private lateinit var controllers: Controllers
    private var touchPad: TouchPadView? = null
    private var refresh = 60_000
    private var startedAt = 0L
    private var isAttached = false

    private var isMenuOpen by mutableStateOf(false)
    private lateinit var tasks: TaskSource
    private lateinit var layout: SidebarLayout
    private var hasController by mutableStateOf(false)
    private var hud by mutableStateOf(Hud())
    private var readings by mutableStateOf(Readings())
    private var controls by mutableStateOf(Controls())
    private var peripherals by mutableStateOf(emptyList<Peripheral>())
    private lateinit var vibrations: Vibrations
    private lateinit var gyroscope: Gyroscope
    private var phoneMotor: Motor? = null

    /** The button of the game waiting for one of the controller. */
    private var awaited by mutableStateOf<Int?>(null)

    /** The key that answered, until it is released. */
    private var answer = KeyEvent.KEYCODE_UNKNOWN
    private var isArranging by mutableStateOf(false)
    private var chosen by mutableStateOf<String?>(null)
    private var isSplit by mutableStateOf<Boolean?>(null)
    private var firstToPlace: String? = null
    private var smoothness by mutableStateOf(Smoothness())
    private var isPreparing = false
    private var wasRunning = false
    private var isLaunching by mutableStateOf(false)
    private var achievement by mutableStateOf<Achievement?>(null)
    private var limits = emptyList<Pair<Int, String>>()
    private var limit by mutableIntStateOf(0)
    private var appliedLimit = 0
    private var guard: HeatGuard? = null
    private var steady: SteadySpeed? = null
    private var step by mutableStateOf<Step?>(null)
    private var mode: Display.Mode? = null
    private var coolMode: Display.Mode? = null

    /** What the screen does, in images per second: the phone has the last word. */
    private var realRate by mutableFloatStateOf(0f)
    private val screenListener = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(id: Int) = Unit
        override fun onDisplayRemoved(id: Int) = Unit
        override fun onDisplayChanged(id: Int) {
            if (id == display?.displayId) followScreen()
        }
    }
    private var finishing by mutableStateOf(Finishing())
    private var coolingLimit by mutableStateOf<Int?>(null)
    private var phone by mutableStateOf("")
    private var isPhoneHot by mutableStateOf(false)
    private var findings by mutableStateOf(emptyList<Finding>())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val launch = PlayGame.read(intent)
        if (launch == null) {
            finish()
            return
        }
        this.launch = launch
        Texts.speak(assets, launch.options.language, phoneLocales())
        hud = HudStore(this).read()
        controls = ControlsStore(this, launch.gameId).read()
        startedAt = savedInstanceState?.getLong(STARTED_AT) ?: SystemClock.elapsedRealtime()
        prepareWindow(savedInstanceState?.getInt(LIMIT) ?: chosenLimit())

        game = GameView(this)
        game.holder.addCallback(this)
        figures = ComposeView(this).apply {
            setContent { DirectEcTheme(launch.options.theme) { Figures() } }
        }
        overlay = ComposeView(this).apply {
            setContent { DirectEcTheme(launch.options.theme) { Overlay() } }
        }
        val root = FrameLayout(this)
        root.addView(game)
        // Under the buttons of the screen, which the figures must not keep from being pressed.
        root.addView(figures)
        root.addView(overlay)
        setContentView(root)
        game.requestFocus()

        controllers = Controllers(
            input = getSystemService(InputManager::class.java),
            actsAsXbox = launch.options.actsAsXbox,
            onCountChange = {
                hasController = it > 0
                updateTouchPad()
            },
            onMenu = { setMenu(true) },
            onLeave = SessionHost::forgetRumble,
        )
        phoneMotor = AndroidMotor.of(getSystemService(VibratorManager::class.java))
        vibrations = Vibrations(phoneMotor, controllers::seatOf)
        gyroscope = Gyroscope(this, { display?.rotation ?: Surface.ROTATION_90 }, ::aim)
        applyControls()
        onBackPressedDispatcher.addCallback(this) { setMenu(!isMenuOpen) }
        val core = Core(this)
        tasks = SessionTasks(core)
        layout = SidebarLayout()
        try {
            core.open()
        } catch (error: CoreException) {
            finishWith(SessionState.Over(error.failure, emptyList()))
            return
        }
        getSystemService(DisplayManager::class.java).registerDisplayListener(screenListener, null)
        if (!SessionHost.isActive) SessionHost.reset()
        SessionService.start(this, launch.name)
        observe()
        val steamApp = launch.request.target["app_id"]?.jsonPrimitive?.intOrNull
        if (steamApp != null && launch.options.announcesAchievements) followAchievements(core, steamApp)
    }

    /** The limit this game was started with. */
    private fun chosenLimit(): Int = launch.request.settings["fps_cap"]?.jsonPrimitive?.intOrNull ?: 0

    private fun prepareWindow(limit: Int) {
        requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        finishing = Finishing.of(launch.request.settings)
        limits = frameLimits(refreshRatesOf(display ?: return), limit)
        val mode = choose(limit) ?: return
        refresh = (mode.refreshRate * 1000).roundToInt()
        appliedLimit = limit
        window.addFlags(LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.attributes = window.attributes.apply {
            preferredDisplayModeId = mode.modeId
            layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        }
        WindowCompat.setDecorFitsSystemWindows(window, false)
        hideBars()
    }

    /** Finds the mode of the screen that suits [limit], and what a hot phone falls back to from there. */
    private fun choose(limit: Int): Display.Mode? {
        val display = display ?: return null
        val savesPower = launch.request.settings["power_mode"]?.jsonPrimitive?.contentOrNull == "battery"
        val mode = modeFor(display, limit, savesPower)
        val (coolLimit, coolMode) = coolingModeFor(display, mode, step?.images ?: finishing.images)
        val rates = wholeRates(mode.refreshRate.roundToInt())
        this.limit = limit
        this.mode = mode
        this.coolMode = coolMode
        guard = guard?.also {
            it.floor = coolLimit
            it.rates = rates
        } ?: HeatGuard(coolLimit, rates)
        steady = steady?.also { it.rates = rates } ?: SteadySpeed(rates)
        return mode
    }

    private fun hideBars() = WindowInsetsControllerCompat(window, window.decorView).run {
        systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        hide(WindowInsetsCompat.Type.systemBars())
    }

    private fun observe() {
        lifecycleScope.launch {
            SessionHost.state.collect { state ->
                val isRunning = state is SessionState.Active && state.phase == "running"
                if (isRunning && !wasRunning) {
                    awaitPicture()
                    followScreen()
                }
                wasRunning = isRunning
                updateOverlay()
                setPreparing(state is SessionState.Active && state.phase == "shaders")
                if (state is SessionState.Over) finishWith(state)
            }
        }
        lifecycleScope.launch { SessionHost.pointer.collect(game::setPointer) }
        val clipboard = getSystemService(ClipboardManager::class.java)
        lifecycleScope.launch {
            SessionHost.copies.collect { clipboard.setPrimaryClip(ClipData.newPlainText(launch.name, it)) }
        }
        lifecycleScope.launch {
            SessionHost.rumbles.collectLatest {
                vibrations.orders = it
                while (true) {
                    vibrations.update(SystemClock.elapsedRealtime())
                    if (it.values.all { rumble -> rumble.low == 0 && rumble.high == 0 }) break
                    delay(RUMBLE_PERIOD_MS)
                }
            }
        }
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (true) {
                    if ((hud.isShown || isMenuOpen) && SessionHost.isActive) {
                        smoothness = readSmoothness()
                    }
                    if (isMenuOpen) look()
                    delay(METER_PERIOD_MS)
                }
            }
        }
        lifecycleScope.launch {
            val sensors = PhoneSensors(this@SessionActivity)
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (true) {
                    val isRead = hud.isShown || isMenuOpen
                    if (isRead) readings = withContext(Dispatchers.IO) { sensors.read() }
                    guardAgainstHeat {
                        if (isRead) heatOf(readings) else withContext(Dispatchers.IO) { sensors.heat() }
                    }
                    delay(SENSORS_PERIOD_MS)
                }
            }
        }
    }

    /** Steam writes what the player obtains at once. */
    private fun followAchievements(core: Core, app: Int) {
        val news = AchievementNews((System.currentTimeMillis() - (SystemClock.elapsedRealtime() - startedAt)) / 1000)
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                var after: Long? = null
                while (true) {
                    val answer = try {
                        core.achievements(app, Texts.language, after)
                    } catch (_: CoreException) {
                        null
                    }
                    if (answer != null) {
                        after = answer.changed
                        for (one in news.of(answer.achievements)) announce(one)
                    }
                    delay(ACHIEVEMENTS_PERIOD_MS)
                }
            }
        }
    }

    private suspend fun announce(one: Achievement) {
        achievement = one
        updateOverlay()
        try {
            delay(ANNOUNCEMENT_MS)
        } finally {
            achievement = null
            updateOverlay()
        }
    }

    private fun updateOverlay() {
        val hasFigures = hud.isShown && messageOf(SessionHost.state.value) == null
        figures.visibility = if (hasFigures) View.VISIBLE else View.GONE
        overlay.visibility = if (needsOverlay(SessionHost.state.value)) View.VISIBLE else View.GONE
        updateTouchPad()
    }

    /** Between the start of the game and what it first draws, the screen would be black. */
    private fun awaitPicture() {
        isLaunching = true
        lifecycleScope.launch {
            withTimeoutOrNull(LAUNCH_MS) {
                while (SessionHost.isActive && readSmoothness().fps == 0.0) delay(PICTURE_PERIOD_MS)
            }
            isLaunching = false
            updateOverlay()
        }
    }

    private fun readSmoothness(): Smoothness = json.decodeFromString(NativeCore.smoothness())

    /** What the side bar says besides the game. */
    private fun look() {
        phone = phoneState(this)
        isPhoneHot = isHot(this)
        peripherals = controllers.peripherals()
        if (SessionHost.isActive) findings = json.decodeFromString<SessionLog>(NativeCore.log(0, 1)).findings
    }

    private fun limitFrameRate(rate: Int) {
        choose(rate)
        applyLimit(guard?.limit?.takeIf { rate == 0 || it < rate } ?: rate)
    }

    private fun finishImages(finishing: Finishing) {
        // What was given up counted on the images of before.
        steady?.release()
        step = null
        this.finishing = finishing
        applyImages()
    }

    private fun applyImages() {
        val images = step?.images ?: finishing.images
        NativeCore.finishImages(images, if (finishing.isEnlarged) finishing.sharpness else -1)
        // The heat guard leaves the game itself the same share.
        val (coolLimit, coolMode) = coolingModeFor(display ?: return, mode ?: return, images)
        this.coolMode = coolMode
        guard?.floor = coolLimit
    }

    private fun applyLimit(rate: Int) {
        if (rate == appliedLimit) return
        appliedLimit = rate
        // At 144 Hz, 30 images per second would be 28.8: the hot phone gets a slower screen.
        val shown = (if (rate != limit && rate == guard?.floor) coolMode else mode) ?: return
        window.attributes = window.attributes.apply { preferredDisplayModeId = shown.modeId }
        followScreen()
    }

    /** Images are paced after what the screen really does, not after what was asked for. */
    private fun followScreen() {
        realRate = display?.refreshRate ?: return
        NativeCore.limitFrameRate(appliedLimit, (realRate * 1000).roundToInt())
    }

    private suspend fun guardAgainstHeat(read: suspend () -> Heat) {
        val guard = guard ?: return
        val steady = steady ?: return
        val now = SystemClock.elapsedRealtime()
        val isWatched = SessionHost.isActive && (hud.avoidsHeat || hud.steadiesSpeed)
        val heat = if (isWatched) read() else Heat()
        val fps = if (isWatched) readSmoothness().fps else 0.0
        if (!isWatched || !hud.steadiesSpeed) steady.release()
        change(if (isWatched && hud.steadiesSpeed) steady.update(now, heat, fps, limit, finishing.images) else null)
        val wanted = step?.limit ?: limit
        if (!isWatched || !hud.avoidsHeat) guard.release()
        applyLimit(if (isWatched && hud.avoidsHeat) guard.update(now, heat, fps, wanted) else wanted)
        coolingLimit = guard.limit?.takeIf { it == appliedLimit && it != wanted }
    }

    private fun change(step: Step?) {
        val images = this.step?.images ?: finishing.images
        this.step = step
        if ((step?.images ?: finishing.images) != images) applyImages()
    }

    private fun openBatterySettings() = try {
        startActivity(Intent(Intent.ACTION_POWER_USAGE_SUMMARY))
    } catch (_: ActivityNotFoundException) {
        startActivity(Intent(Settings.ACTION_SETTINGS))
    }

    /** Long enough for games that only look at the keys once per frame. */
    private fun press(keys: List<Int>) {
        setMenu(false)
        val codes = keys.mapNotNull(::codeOf)
        lifecycleScope.launch {
            for (code in codes) NativeCore.key(code, true, SystemClock.uptimeMillis())
            delay(PRESS_MS)
            for (code in codes.reversed()) NativeCore.key(code, false, SystemClock.uptimeMillis())
        }
    }

    /** Without anything over it, the game goes straight to the screen. */
    private fun needsOverlay(state: SessionState): Boolean =
        isMenuOpen || isArranging || isLaunching || achievement != null || state !is SessionState.Active || state.phase != "running" || state.isClosing

    /** A controller can press the button that starts the game at once. */
    private fun setPreparing(isPreparing: Boolean) {
        if (isPreparing == this.isPreparing) return
        this.isPreparing = isPreparing
        updateFocus()
    }

    /** What is over the game gets the keys, the controllers and the mouse as long as it is there. */
    private fun updateFocus() {
        game.isPlayed = !isMenuOpen && !isArranging && !isPreparing
        if (!game.isPlayed) overlay.requestFocus()
    }

    private fun setMenu(isOpen: Boolean) {
        if (isOpen == isMenuOpen) return
        isMenuOpen = isOpen
        awaited = null
        if (isOpen) {
            isArranging = false
            look()
        }
        val time = SystemClock.uptimeMillis()
        NativeCore.releaseKeys(time)
        NativeCore.showMenu(isOpen)
        controllers.release()
        updateOverlay()
        updateTouchPad()
        updateSenses()
        updateFocus()
    }

    private val showsPad: Boolean get() = controls.showsPad ?: launch.options.showsTouchPad

    private fun change(controls: Controls) {
        this.controls = controls
        ControlsStore(this, launch.gameId).write(controls)
        applyControls()
    }

    private fun applyControls() {
        controllers.settings = controls
        game.setTouchSpeed(controls.mouseSpeed)
        vibrations.target = controls.rumble
        vibrations.strength = controls.rumbleStrength
        updateSenses()
    }

    /** The phone neither shakes nor aims while the player does something else. */
    private fun updateSenses() {
        val isPlaying = isAttached && !isMenuOpen && !isArranging && hasWindowFocus()
        gyroscope.isOn = isPlaying && controls.aimsByGyro
        vibrations.isPaused = !isPlaying
        vibrations.update(SystemClock.elapsedRealtime())
    }

    /** As the stick for who plays with a controller, as the mouse otherwise. */
    private fun aim(turn: Turn, seconds: Float) {
        val yaw = turn.yaw * controls.gyroSpeedX / 100
        val pitch = turn.pitch * controls.gyroSpeedY / 100
        if (controllers.isUsed) {
            controllers.aim(yaw / FULL_STICK, pitch / FULL_STICK)
        } else if (seconds > 0 && SessionHost.pointer.value.isLocked) {
            val scale = PIXELS_PER_RADIAN * seconds
            NativeCore.pointerDelta(yaw * scale, pitch * scale, SystemClock.uptimeMillis())
        }
    }

    private fun arrange(first: String?) {
        chosen = first
        firstToPlace = first
        isArranging = true
        setMenu(false)
    }

    private fun endArranging() {
        val places = touchPad?.arrangement?.places
        isArranging = false
        firstToPlace = null
        isSplit = null
        if (places != null) change(controls.copy(places = places))
        // The view in place is made for arranging: the next one is for playing.
        removeTouchPad()
        updateTouchPad()
        updateSenses()
        updateOverlay()
        updateFocus()
    }

    private fun updateTouchPad() {
        // Over the first messages, there would be nothing to press for.
        val hasPicture = (SessionHost.state.value as? SessionState.Active)?.phase == "running" && !isLaunching
        val isShown = isAttached && !isMenuOpen && (isArranging || showsPad && !hasController && hasPicture)
        val root = game.parent as FrameLayout
        val current = touchPad
        if (isShown && current == null) {
            val view = TouchPadView(this, controls, launch.options.keyboard, controllers::touch, ::send, firstToPlace)
            if (isArranging) view.onArrange = ::follow
            touchPad = view
            root.addView(view, root.indexOfChild(overlay))
        } else if (!isShown && current != null) {
            removeTouchPad()
            if (!isMenuOpen) controllers.removeTouch()
        }
    }

    private fun follow(chosen: String?) {
        this.chosen = chosen
        isSplit = touchPad?.arrangement?.run { isSplit.takeIf { hasParts } }
    }

    private fun send(command: Command, isPressed: Boolean) {
        val time = SystemClock.uptimeMillis()
        when (command.kind) {
            Command.Kind.Key -> NativeCore.key(command.code, isPressed, time)
            Command.Kind.Mouse -> NativeCore.pointerButton(command.code, isPressed, time)
            Command.Kind.Pad -> Unit
        }
    }

    private fun removeTouchPad() {
        val view = touchPad ?: return
        view.release()
        (game.parent as FrameLayout).removeView(view)
        touchPad = null
    }

    private fun change(hud: Hud) {
        this.hud = hud
        HudStore(this).write(hud)
        updateOverlay()
    }

    @Composable
    private fun Figures() = HudView(HudState(hud, smoothness, readings)) { change(hud.copy(place = it)) }

    @Composable
    private fun Overlay() {
        val state by SessionHost.state.collectAsStateWithLifecycle()
        SessionOverlay(
            name = launch.name,
            state = state,
            isLaunching = isLaunching,
            sidebar = if (isMenuOpen) sidebar() else null,
            actions = SessionActions(
                resume = { setMenu(false) },
                openKeyboard = {
                    setMenu(false)
                    getSystemService(InputMethodManager::class.java).showSoftInput(game, 0)
                },
                changeHud = ::change,
                close = {
                    setMenu(false)
                    SessionHost.close()
                },
                skipShaders = SessionHost::skipShaders,
                limitFrameRate = ::limitFrameRate,
                finishImages = ::finishImages,
                paste = {
                    setMenu(false)
                    getSystemService(ClipboardManager::class.java).primaryClip?.getItemAt(0)?.text?.let { game.paste(it.toString()) }
                },
                openBatterySettings = ::openBatterySettings,
                tasks = tasks,
                layout = layout,
                press = ::press,
                controls = ControlActions(
                    change = ::change,
                    arrange = ::arrange,
                    await = { awaited = it },
                    testRumble = { id -> (if (id == null) phoneMotor else controllers.motorOf(id))?.let(vibrations::test) },
                ),
            ),
            arranging = if (isArranging) arranging() else null,
            achievement = achievement,
        )
    }

    private fun arranging() = Arranging(
        hasChosen = chosen != null,
        resize = { factor ->
            touchPad?.arrangement?.resize(factor)
            touchPad?.redraw()
        },
        reset = {
            touchPad?.arrangement?.reset()
            touchPad?.redraw()
        },
        end = ::endArranging,
        isSplit = isSplit,
        split = {
            touchPad?.arrangement?.split()
            touchPad?.redraw()
        },
    )

    private fun sidebar() = SidebarState(
        name = launch.name,
        smoothness = smoothness,
        phone = phone,
        isHot = isPhoneHot,
        hud = hud,
        readings = readings,
        showsTouchPad = showsPad,
        limits = limits,
        limit = limit,
        coolingLimit = coolingLimit,
        heldRate = mode?.let { heldRate(it.refreshRate, realRate, limit) }.takeIf { coolingLimit == null && realRate > 0 },
        deliversShaders = launch.request.settings["shader_delivery"]?.jsonPrimitive?.booleanOrNull != false,
        findings = findings,
        controls = controls,
        peripherals = peripherals,
        hasGyroscope = gyroscope.exists,
        keyboard = launch.options.keyboard,
        awaited = awaited,
        finishing = finishing,
        step = step,
    )

    override fun surfaceCreated(holder: SurfaceHolder) = Unit

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        // The phone may still be turning: the game is given a landscape screen.
        if (width < height) return
        when {
            isAttached -> NativeCore.resizeWindow(width, height)
            SessionHost.isActive -> attach(holder, width, height)
            SessionHost.state.value == SessionState.Idle -> {
                val request = json.encodeToString(launch.request)
                val phone = phoneForWindows(this, launch.options.keyboard)
                SessionHost.start(request, holder.surface, width, height, refresh, phone)
                isAttached = SessionHost.isActive
            }
        }
        if (isAttached && !isListening) {
            controllers.start()
            isListening = true
        }
        updateTouchPad()
        updateSenses()
    }

    private var isListening = false

    private fun attach(holder: SurfaceHolder, width: Int, height: Int) {
        val answer = NativeCore.attachWindow(holder.surface, width, height)
        isAttached = runCatching { io.github.spetnaz971.directec.core.readAnswer(answer) }.isSuccess
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        // The surface dies with this call: the core lets go of it before returning.
        if (isAttached) NativeCore.detachWindow()
        isAttached = false
        updateSenses()
    }

    // The game is asked first; the menu and Android get the rest.
    @SuppressLint("RestrictedApi")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (answers(event)) return true
        val isForGame = isAttached && !isMenuOpen && !isArranging && !isPreparing
        return isForGame && (controllers.key(event) || game.key(event)) || super.dispatchKeyEvent(event)
    }

    /** Whether the key says which button of the controller to use. */
    private fun answers(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_UP && event.keyCode == answer) {
            answer = KeyEvent.KEYCODE_UNKNOWN
            return true
        }
        if (awaited == null) return false
        val pressed = PadState.bitOf(event.keyCode)?.takeIf { bit -> Pad.names.any { it.first == bit } } ?: return false
        if (event.action != KeyEvent.ACTION_DOWN || event.repeatCount > 0) return false
        answer = event.keyCode
        answerWith(pressed)
        return true
    }

    private fun answerWith(pressed: Int) {
        val button = awaited ?: return
        awaited = null
        change(controls.copy(buttons = Pad.exchange(controls.buttons, button, pressed)))
    }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        // Most triggers only move an axis.
        if (awaited != null && event.isFromSource(InputDevice.SOURCE_JOYSTICK)) {
            PadState.triggerOf(event::getAxisValue)?.let(::answerWith)
            return true
        }
        return isAttached && !isMenuOpen && !isArranging && !isPreparing && controllers.motion(event) || super.dispatchGenericMotionEvent(event)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!::controllers.isInitialized) return
        if (hasFocus) {
            hideBars()
        } else if (isAttached) {
            NativeCore.releaseKeys(SystemClock.uptimeMillis())
            controllers.release()
        }
        updateSenses()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putLong(STARTED_AT, startedAt)
        outState.putInt(LIMIT, limit)
    }

    override fun onDestroy() {
        super.onDestroy()
        getSystemService(DisplayManager::class.java).unregisterDisplayListener(screenListener)
        if (!::vibrations.isInitialized) return
        gyroscope.isOn = false
        vibrations.isPaused = true
        vibrations.update(SystemClock.elapsedRealtime())
        if (isListening) controllers.stop()
    }

    private fun finishWith(end: SessionState.Over) {
        if (isFinishing) return
        val seconds = (SystemClock.elapsedRealtime() - startedAt) / 1000
        val changed = limit.takeIf { it != chosenLimit() }
        val images = finishing.changesFrom(Finishing.of(launch.request.settings))
        val outcome = SessionOutcome(launch.gameId, seconds, end.failure, end.findings, end.exit, changed, images)
        setResult(RESULT_OK, PlayGame.write(outcome))
        finish()
    }

    private companion object {
        const val STARTED_AT = "started-at"
        const val LIMIT = "limit"
    }
}
