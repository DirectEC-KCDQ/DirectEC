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
import io.github.spetnaz971.directec.data.UpscalerState
import io.github.spetnaz971.directec.data.coolingModeFor
import io.github.spetnaz971.directec.data.frameLimits
import io.github.spetnaz971.directec.data.modeFor
import io.github.spetnaz971.directec.data.refreshRatesOf
import io.github.spetnaz971.directec.data.vaultOf
import io.github.spetnaz971.directec.data.wholeRates
import io.github.spetnaz971.directec.ui.DirectEcTheme
import io.github.spetnaz971.directec.ui.Heard
import io.github.spetnaz971.directec.ui.Sound
import io.github.spetnaz971.directec.ui.Sounds
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive

private const val METER_PERIOD_MS = 500L
private const val LONGEST_CURVE = 60
private const val SENSORS_PERIOD_MS = 1000L
private const val PICTURE_PERIOD_MS = 100L
private const val RUMBLE_PERIOD_MS = 1000L

private const val FULL_STICK = 2.5f

private const val PIXELS_PER_RADIAN = 1200f

private const val ACHIEVEMENTS_PERIOD_MS = 5_000L
private const val ANNOUNCEMENT_MS = 6_000L

private const val LAUNCH_MS = 45_000L

class SessionActivity : ComponentActivity(), SurfaceHolder.Callback {
    private lateinit var launch: SessionLaunch
    private lateinit var game: GameView
    private lateinit var figures: ComposeView
    private lateinit var overlay: ComposeView
    private lateinit var controllers: Controllers
    private lateinit var usbPads: UsbPads
    private var canAllowRumble by mutableStateOf(false)
    private var touchPad: TouchPadView? = null
    private var refresh = 60_000
    private var startedAt = 0L
    private var isAttached = false

    private var isMenuOpen by mutableStateOf(false)
    private lateinit var tasks: TaskSource
    private lateinit var layout: SidebarLayout
    private val sounds by lazy { Sounds(this, BESIDE) { launch.options } }
    private var hasController by mutableStateOf(false)
    private var hud by mutableStateOf(Hud())
    private var rates by mutableStateOf(emptyList<Float>())
    private var readings by mutableStateOf(Readings())
    private var controls by mutableStateOf(Controls())
    private var peripherals by mutableStateOf(emptyList<Peripheral>())
    private lateinit var vibrations: Vibrations
    private lateinit var gyroscope: Gyroscope
    private var phoneMotor: Motor? = null

    private val isTold by lazy { isDeveloper(this) }

    private var awaited by mutableStateOf<Int?>(null)

    private var answer = KeyEvent.KEYCODE_UNKNOWN
    private var isArranging by mutableStateOf(false)
    private var chosen by mutableStateOf<String?>(null)
    private var isSplit by mutableStateOf<Boolean?>(null)
    private var firstToPlace: String? = null
    private var smoothness by mutableStateOf(Smoothness())
    private var isPreparing = false
    private var isWriting = false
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

    private var realRate by mutableFloatStateOf(0f)
    private val screenListener = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(id: Int) = Unit
        override fun onDisplayRemoved(id: Int) = Unit
        override fun onDisplayChanged(id: Int) {
            if (id == display?.displayId) followScreen()
        }
    }
    private var finishing by mutableStateOf(Finishing())
    private val hasNpu by lazy(NativeCore::hasNpu)
    private var upscaler by mutableStateOf<UpscalerState?>(null)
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
            setContent { DirectEcTheme(launch.options.theme) { Heard(sounds) { Overlay() } } }
            isSoundEffectsEnabled = false
        }
        val root = FrameLayout(this)
        root.addView(game)
        root.addView(figures)
        root.addView(overlay)
        setContentView(root)
        followKeyboard(game, ::follow)
        game.requestFocus()

        controllers = Controllers(
            input = getSystemService(InputManager::class.java),
            actsAsXbox = launch.options.actsAsXbox,
            onCountChange = {
                hasController = it > 0
                updateTouchPad()
                usbPads.look()
            },
            onMenu = {
                sounds.isByPad = true
                setMenu(true)
            },
            onLeave = SessionHost::forgetRumble,
        )
        usbPads = UsbPads(this, controllers, padListener)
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

    private fun chosenLimit(): Int = launch.request.settings["fps_cap"]?.jsonPrimitive?.intOrNull ?: 0

    private fun prepareWindow(limit: Int) {
        requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        finishing = Finishing.of(launch.request.settings).possible(hasNpu)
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
                setPreparing(state is SessionState.Active && state.phase in setOf("shaders", "saves"))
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
                        rates = (rates + smoothness.fps.toFloat()).takeLast(LONGEST_CURVE)
                    }
                    if (isMenuOpen) {
                        look()
                        upscaler = withContext(Dispatchers.IO) { json.decodeFromString<UpscalerState?>(NativeCore.upscaler()) }
                    }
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

    private fun look() {
        phone = phoneState(this)
        isPhoneHot = isHot(this)
        peripherals = controllers.peripherals()
        canAllowRumble = usbPads.canAsk
        if (SessionHost.isActive) findings = json.decodeFromString<SessionLog>(NativeCore.log(0, 1)).findings
    }

    private fun limitFrameRate(rate: Int) {
        choose(rate)
        applyLimit(guard?.limit?.takeIf { rate == 0 || it < rate } ?: rate)
    }

    private fun finishImages(finishing: Finishing) {
        if (finishing.images != this.finishing.images) {
            steady?.release()
            step = null
        }
        val upscaler = finishing.upscaler.takeIf { it != this.finishing.upscaler }
        this.finishing = finishing
        applyImages()
        upscaler?.let { NativeCore.chooseUpscaler(it.setting) }
    }

    private fun applyImages() {
        val images = step?.images ?: finishing.images
        NativeCore.finishImages(images, finishing.preset.flow)
        val (coolLimit, coolMode) = coolingModeFor(display ?: return, mode ?: return, images)
        this.coolMode = coolMode
        guard?.floor = coolLimit
    }

    private fun applyLimit(rate: Int) {
        if (rate == appliedLimit) return
        appliedLimit = rate
        val shown = (if (rate != limit && rate == guard?.floor) coolMode else mode) ?: return
        window.attributes = window.attributes.apply { preferredDisplayModeId = shown.modeId }
        followScreen()
    }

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

    private fun needsOverlay(state: SessionState): Boolean =
        isMenuOpen || isArranging || isLaunching || achievement != null || state !is SessionState.Active || state.phase != "running" || state.isClosing

    private fun setPreparing(isPreparing: Boolean) {
        if (isPreparing == this.isPreparing) return
        this.isPreparing = isPreparing
        updateFocus()
    }

    private fun updateFocus() {
        game.isPlayed = !isMenuOpen && !isArranging && !isPreparing
        if (!game.isPlayed) overlay.requestFocus()
    }

    private fun setMenu(isOpen: Boolean) {
        if (isOpen == isMenuOpen) return
        isMenuOpen = isOpen
        sounds.answer(if (isOpen) Sound.Open else Sound.Close)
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

    private fun follow(keyboard: Int) {
        game.makeRoom(keyboard)
        if (isWriting == keyboard > 0) return
        isWriting = keyboard > 0
        updateTouchPad()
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
        usbPads.isWanted = controls.rumble.takesController
        vibrations.target = controls.rumble
        vibrations.strength = controls.rumbleStrength
        updateSenses()
    }

    private fun updateSenses() {
        val isPlaying = isAttached && !isMenuOpen && !isArranging && hasWindowFocus()
        gyroscope.isOn = isPlaying && controls.aimsByGyro
        vibrations.isPaused = !isPlaying
        vibrations.update(SystemClock.elapsedRealtime())
    }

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
        removeTouchPad()
        updateTouchPad()
        updateSenses()
        updateOverlay()
        updateFocus()
    }

    private fun updateTouchPad() {
        val hasPicture = (SessionHost.state.value as? SessionState.Active)?.phase == "running" && !isLaunching
        val isShown = isAttached && !isMenuOpen && (isArranging || showsPad && !hasController && !isWriting && hasPicture)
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
            Command.Kind.Mouse -> {
                NativeCore.pointerButton(command.code, isPressed, time)
                game.clicked(command.code, isPressed)
            }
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
    private fun Figures() = HudView(HudState(hud, smoothness, readings, rates), ::change)

    @Composable
    private fun Overlay() {
        val state by SessionHost.state.collectAsStateWithLifecycle()
        SessionOverlay(
            name = launch.name,
            state = state,
            isLaunching = isLaunching,
            platform = when {
                launch.request.target["type"]?.jsonPrimitive?.contentOrNull == "steam" -> Platform.Steam
                launch.request.epic != null -> Platform.Epic
                else -> null
            },
            sidebar = if (isMenuOpen) sidebar() else null,
            actions = SessionActions(
                resume = { setMenu(false) },
                openKeyboard = {
                    setMenu(false)
                    game.showKeyboard(true)
                },
                changeHud = ::change,
                close = {
                    setMenu(false)
                    SessionHost.close()
                },
                skipShaders = SessionHost::skipShaders,
                keepSaves = SessionHost::keepSaves,
                limitFrameRate = ::limitFrameRate,
                finishImages = ::finishImages,
                paste = {
                    setMenu(false)
                    getSystemService(ClipboardManager::class.java).primaryClip?.getItemAt(0)?.text?.let { game.paste(it.toString()) }
                },
                openBatterySettings = ::openBatterySettings,
                tasks = tasks,
                layout = layout,
                controls = ControlActions(
                    change = ::change,
                    arrange = ::arrange,
                    await = { awaited = it },
                    testRumble = { vibrations.test(controllers.seats) },
                    allowRumble = { usbPads.askAgain() },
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
        deliversShaders = launch.request.settings["shader_delivery"]?.jsonPrimitive?.booleanOrNull != false,
        findings = findings,
        controls = controls,
        peripherals = peripherals,
        canAllowRumble = canAllowRumble,
        hasGyroscope = gyroscope.exists,
        keyboard = launch.options.keyboard,
        awaited = awaited,
        finishing = finishing,
        hasNpu = hasNpu,
        gpu = launch.request.gpu,
        upscaler = upscaler,
        step = step,
    )

    override fun surfaceCreated(holder: SurfaceHolder) = Unit

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        if (width < height) return
        when {
            isAttached -> NativeCore.resizeWindow(width, height)
            SessionHost.isActive -> attach(holder, width, height)
            SessionHost.state.value == SessionState.Idle -> {
                val request = runBlocking { complete(launch.request, vaultOf(this@SessionActivity), hasNetwork(this@SessionActivity)) }
                val phone = phoneForWindows(this, launch.options.keyboard)
                SessionHost.start(request, holder.surface, width, height, refresh, phone)
                isAttached = SessionHost.isActive
            }
        }
        if (isAttached && !isListening) {
            controllers.start()
            usbPads.start()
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
        if (isAttached) NativeCore.detachWindow()
        isAttached = false
        updateSenses()
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (isTold) tell(event)
        sounds.touched()
        return super.dispatchTouchEvent(event)
    }

    private fun tell(event: MotionEvent) {
        val action = when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> 0
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> 1
            MotionEvent.ACTION_MOVE -> 2
            else -> 3
        }
        val fingers = if (action == 2) 0 until event.pointerCount else event.actionIndex..event.actionIndex
        for (finger in fingers) {
            NativeCore.tellTouch(action, event.getPointerId(finger), event.getX(finger).toInt(), event.getY(finger).toInt(), event.eventTime)
        }
    }

    @SuppressLint("RestrictedApi")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (isTold && event.repeatCount == 0) {
            NativeCore.tellKey(if (event.isPrintingKey) 0 else event.keyCode, event.action == KeyEvent.ACTION_DOWN, event.eventTime)
        }
        if (answers(event)) return true
        val isForGame = isAttached && !isMenuOpen && !isArranging && !isPreparing
        if (isMenuOpen && sounds.soundOf(event) != Sound.Back) sounds.hear(event)
        return isForGame && (controllers.key(event) || game.key(event)) || super.dispatchKeyEvent(event)
    }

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
        if (awaited != null && event.isFromSource(InputDevice.SOURCE_JOYSTICK)) {
            PadState.triggerOf(event::getAxisValue)?.let(::answerWith)
            return true
        }
        return isAttached && !isMenuOpen && !isArranging && !isPreparing && controllers.motion(event) || super.dispatchGenericMotionEvent(event)
    }

    private val padListener = object : PadListener {
        override val use: PadListener.Use? get() = when {
            !hasWindowFocus() -> null
            awaited != null -> PadListener.Use.Question
            isAttached && !isMenuOpen && !isArranging && !isPreparing -> PadListener.Use.Game
            else -> PadListener.Use.Menu
        }

        override fun answer(button: Int) = answerWith(button)

        override fun key(keyCode: Int, isDown: Boolean, repeat: Int) {
            if (keyCode == KeyEvent.KEYCODE_BACK) {
                if (!isDown) onBackPressedDispatcher.onBackPressed()
                return
            }
            if (isDown && overlay.isInTouchMode) {
                overlay.requestFocusFromTouch()
                return
            }
            val now = SystemClock.uptimeMillis()
            val action = if (isDown) KeyEvent.ACTION_DOWN else KeyEvent.ACTION_UP
            window.decorView.dispatchKeyEvent(KeyEvent(now, now, action, keyCode, repeat, 0, 0, 0, 0, InputDevice.SOURCE_GAMEPAD))
        }
    }

    override fun onStart() {
        super.onStart()
        if (isListening) usbPads.start()
    }

    override fun onStop() {
        super.onStop()
        if (isListening) usbPads.stop()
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
        sounds.release()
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
        val chosen = Finishing.of(launch.request.settings)
        val isLeft = finishing.images == chosen.possible(hasNpu).images
        val images = (if (isLeft) finishing.copy(images = chosen.images) else finishing).changesFrom(chosen)
        val outcome = SessionOutcome(launch.gameId, seconds, end.failure, end.findings, end.exit, changed, images)
        setResult(RESULT_OK, PlayGame.write(outcome))
        PreparationService.start(this, launch, phoneForWindows(this, launch.options.keyboard))
        finish()
    }

    private companion object {
        const val BESIDE = 0.15f
        const val STARTED_AT = "started-at"
        const val LIMIT = "limit"
    }
}
