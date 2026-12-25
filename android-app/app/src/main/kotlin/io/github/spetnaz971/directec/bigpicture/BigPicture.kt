// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.bigpicture

import android.app.Activity
import android.app.ActivityManager
import android.app.Application
import android.content.Context
import android.content.MutableContextWrapper
import android.os.Build
import android.provider.Settings
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import io.github.spetnaz971.directec.BuildConfig
import io.github.spetnaz971.directec.core.BigPictureOpening
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.Machine
import io.github.spetnaz971.directec.core.PadNews
import io.github.spetnaz971.directec.core.PageGame
import io.github.spetnaz971.directec.core.PhoneNews
import io.github.spetnaz971.directec.core.RoomNews
import io.github.spetnaz971.directec.core.StoreSession
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.Wish
import io.github.spetnaz971.directec.core.messageOf
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.DownloadState
import io.github.spetnaz971.directec.data.roomOf
import io.github.spetnaz971.directec.data.steamKey
import io.github.spetnaz971.directec.data.steamLanguages
import io.github.spetnaz971.directec.data.steamPlayer
import io.github.spetnaz971.directec.data.vaultOf
import io.github.spetnaz971.directec.session.Pad
import io.github.spetnaz971.directec.session.Rumble
import io.github.spetnaz971.directec.ui.AppModel
import io.github.spetnaz971.directec.ui.Screen
import java.io.File
import java.io.IOException
import java.util.Locale
import java.util.TimeZone
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive

private const val JOB = "big-picture"
private const val PORT = "directec"

private const val AGENT = "Valve Steam Gamepad"

private const val LINES = 720f

private const val PATIENCE_MS = 45_000L
private const val REST_MS = 60_000L
private const val ROOM_MS = 30_000L
private const val GAMES_MS = 1_000L
private const val FETCH_MS = 200L

private const val ROOM_FOR_A_GAME = 4L shl 30

interface Stagehand {
    fun play(app: Int)

    fun leave()

    fun browse(address: String)

    fun openSettings(action: String)

    fun rumble(slot: Int, rumble: Rumble, milliseconds: Long)
}

class BigPicture(private val application: Application, private val model: AppModel, private val core: Core = Core(application)) {
    sealed interface Stage {
        data class Fetching(val received: Long, val total: Long) : Stage

        data object Opening : Stage

        data object Shown : Stage

        data class Failed(val message: String) : Stage
    }

    private data class Reader(val session: StoreSession?, val language: Language)

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val context = MutableContextWrapper(application)
    private val mutableStage = MutableStateFlow<Stage>(Stage.Opening)
    private val isAwake = MutableStateFlow(false)
    private val running = MutableStateFlow<Int?>(null)
    private val room = FrameLayout(context)
    private val files = PageFiles(core)
    private val avatars = Avatars(avatarsOf(application))
    private var heard = Channel<String>(Channel.UNLIMITED)
    private var orders = Channel<suspend () -> Unit>(Channel.UNLIMITED)
    private var page: WebView? = null
    private var shops: Shops? = null
    private var reply: JavaScriptReplyProxy? = null
    private var reader: Reader? = null
    private var work: Job? = null
    private var nap: Job? = null
    private var closing: Job? = null
    private var hands: Stagehand? = null

    private var last: Int? = null

    val stage: StateFlow<Stage> = mutableStage.asStateFlow()

    init {
        room.addOnLayoutChangeListener { _, _, top, _, bottom, _, _, _, _ -> shops?.scale = (bottom - top) / LINES }
    }

    fun show(activity: Activity, hands: Stagehand, place: ViewGroup) {
        this.hands = hands
        context.baseContext = activity
        (room.parent as? ViewGroup)?.removeView(room)
        place.addView(room, 0, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        open()
    }

    fun leave(hands: Stagehand) {
        if (this.hands !== hands) return
        this.hands = null
        (room.parent as? ViewGroup)?.removeView(room)
        context.baseContext = application
        sleep()
    }

    fun open() {
        wake()
        scope.launch {
            val reader = Reader(vaultOf(application).steamPlayer(), Texts.language)
            if (work?.isActive == true && reader == this@BigPicture.reader) return@launch
            close()
            this@BigPicture.reader = reader
            work = scope.launch { live(reader) }
        }
    }

    private suspend fun live(reader: Reader) {
        try {
            closing?.join()
            fetch()
            val back = tr("Retour Direct'EC")
            val opening = core.openBigPicture(machine(reader.language), reader.session, Locale.getDefault().country.ifEmpty { "FR" }, back)
            load(opening)
            wake()
            coroutineScope {
                launch { hear() }
                launch { obey() }
                launch { speak() }
                launch { watchPhone() }
                launch { refreshGames(reader.language) }
                launch {
                    isAwake.first { it }
                    withTimeoutOrNull(PATIENCE_MS) { mutableStage.first { it is Stage.Shown } } ?: fail(tr("Big Picture ne répond pas. Réessaie, ou ouvre le client Windows."))
                }
            }
        } catch (error: CoreException) {
            fail(messageOf(error))
        } catch (error: IOException) {
            fail(messageOf(error))
        }
    }

    private suspend fun refreshGames(language: Language) = try {
        model.steamAccount.refresh(language)
    } catch (_: CoreException) {
    } catch (_: IOException) {
    }

    private fun fail(message: String) {
        scope.launch {
            close()
            mutableStage.value = Stage.Failed(message)
        }
    }

    private suspend fun fetch() {
        val pages = core.bigPicture()
        if (pages.isThere) return
        mutableStage.value = Stage.Fetching(0, pages.bytes)
        coroutineScope {
            val watch = launch {
                while (true) {
                    delay(FETCH_MS)
                    val progress = core.progress(JOB) ?: continue
                    mutableStage.value = Stage.Fetching(maxOf(progress.bytes, progress.received), pages.bytes)
                }
            }
            try {
                core.downloadBigPicture(JOB)
            } finally {
                watch.cancel()
            }
        }
        mutableStage.value = Stage.Opening
    }

    private suspend fun machine(language: Language): Machine {
        val phone = model.hardware.first { it != null }!!
        val probe = core.probe()
        val memory = ActivityManager.MemoryInfo()
        application.getSystemService(ActivityManager::class.java).getMemoryInfo(memory)
        return Machine(
            language = steamLanguages(language).first(),
            version = BuildConfig.VERSION_NAME,
            name = Settings.Global.getString(application.contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL,
            system = "Android ${Build.VERSION.RELEASE}",
            processor = "${Build.SOC_MANUFACTURER} ${Build.SOC_MODEL}",
            cores = Runtime.getRuntime().availableProcessors(),
            megahertz = withContext(Dispatchers.IO) { fastest() },
            memory = memory.totalMem shr 20,
            graphics = phone.gpu,
            graphicsDriver = probe.driver,
            graphicsMemory = graphicsMemory(),
            vulkan = probe.vulkan,
            width = phone.displayWidth,
            height = phone.displayHeight,
            refreshRate = phone.refreshHz.toInt(),
            timeZone = TimeZone.getDefault().id,
        )
    }

    private fun fastest(): Int = (0 until Runtime.getRuntime().availableProcessors()).maxOfOrNull { core ->
        try {
            File("/sys/devices/system/cpu/cpu$core/cpufreq/cpuinfo_max_freq").readText().trim().toInt() / 1000
        } catch (_: IOException) {
            0
        } catch (_: NumberFormatException) {
            0
        }
    } ?: 0

    private suspend fun graphicsMemory(): Long {
        val game = model.library.games.value.firstOrNull { it.isFromSteam } ?: return 0
        return model.resolve(game).settings["vram_limit_mb"]?.jsonPrimitive?.intOrNull?.toLong() ?: 0
    }

    private fun load(opening: BigPictureOpening) {
        val page = SteamPage(context, AGENT, opening.version)
        val origin = setOf(opening.origin)
        page.webViewClient = PageClient(opening.origin, files, avatars) { fail(tr("Big Picture ne répond pas. Réessaie, ou ouvre le client Windows.")) }
        WebViewCompat.addWebMessageListener(page, PORT, origin) { _, message, _, isMain, answer ->
            if (!isMain) return@addWebMessageListener
            reply = answer
            message.data?.let(heard::trySend)
        }
        WebViewCompat.addDocumentStartJavaScript(page, opening.script, origin)
        val ears = object : ShopEars {
            override fun hear(id: Int, name: String, values: JsonArray) = order { core.tellOfShop(id, name, values) }

            override fun follow(address: String) = this@BigPicture.follow(address)
        }
        this.page = page
        shops = Shops(room, opening, ears)
        room.addView(page, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        shops?.scale = room.height / LINES
        page.loadUrl(opening.address)
        page.requestFocus()
    }

    private suspend fun hear() {
        for (first in heard) {
            val messages = mutableListOf(first)
            while (true) messages += heard.tryReceive().getOrNull() ?: break
            core.hearBigPicture(messages)
        }
    }

    private suspend fun obey() {
        for (order in orders) order()
    }

    private fun order(work: suspend () -> Unit) {
        orders.trySend(work)
    }

    private suspend fun speak() {
        while (true) {
            isAwake.first { it }
            val news = core.nextOfBigPicture()
            news.page?.let { reply?.postMessage(it) }
            news.wishes.forEach(::fulfil)
        }
    }

    private fun fulfil(wish: Wish) {
        when (wish.what) {
            "shown" -> {
                mutableStage.value = Stage.Shown
                last?.let { follow("steam://nav/games/details/$it") }
                last = null
            }
            "view" -> shops?.call(wish.id, wish.call, wish.values)
            "cookies" -> scope.launch { giveCookies() }
            "play" -> hands?.play(wish.app)
            "install" -> model.steamAccount.games.value.find { it.id == wish.app }?.let { model.downloadAsLast(it) }
            "pause" -> model.downloads.pause(steamKey(wish.app))
            "remove" -> remove(wish.app)
            "browse" -> hands?.browse(wish.address)
            "rumble" -> hands?.rumble(wish.slot, Rumble(wish.low, wish.high), wish.milliseconds)
            "network-settings" -> hands?.openSettings(Settings.ACTION_WIFI_SETTINGS)
            "sound-settings" -> hands?.openSettings(Settings.ACTION_SOUND_SETTINGS)
            "battery-settings" -> hands?.openSettings(Settings.ACTION_BATTERY_SAVER_SETTINGS)
            "leave" -> hands?.leave()
            "close" -> {
                hands?.leave()
                close()
            }
            "reload" -> {
                mutableStage.value = Stage.Opening
                page?.reload()
            }
            "sign-in" -> signIn(isForgotten = false)
            "sign-out" -> signIn(isForgotten = true)
        }
    }

    private fun remove(app: Int) {
        val coming = model.downloads.list.value.find { it.order.key == steamKey(app) }
        val installed = model.steam.value?.apps.orEmpty().find { it.app.id == app }?.app
        if (installed != null) model.uninstall(installed) else coming?.let { model.abandon(it.order) }
    }

    private fun signIn(isForgotten: Boolean) {
        val hands = hands ?: return
        close()
        if (isForgotten) model.leaveSteam()
        model.signInForBigPicture()
        hands.leave()
    }

    private suspend fun giveCookies() {
        val given = try {
            core.cookiesOfBigPicture()
        } catch (_: CoreException) {
            return
        }
        for (each in given) steamCookies().setCookie(each.address, each.cookie)
    }

    private suspend fun watchPhone(): Nothing = isAwake.collectLatest { isLooking ->
        if (!isLooking) return@collectLatest
        coroutineScope {
            launch { batteryNews(application).collect { core.tellBigPicture(PhoneNews(battery = it)) } }
            launch {
                var wasOnline = true
                networkNews(application).collect {
                    core.tellBigPicture(PhoneNews(network = it))
                    if (it.isOnline && !wasOnline) core.hurryBigPicture()
                    wasOnline = it.isOnline
                }
            }
            launch {
                while (true) {
                    val (all, free) = roomOf(application)
                    core.tellBigPicture(PhoneNews(storage = RoomNews(all, free)))
                    delay(ROOM_MS)
                }
            }
            launch { watchGames() }
        }
    }

    private suspend fun watchGames() {
        var before: List<PageGame>? = null
        var speedBefore = 0L
        combine(model.steamAccount.games, model.steam, model.downloads.list, running) { owned, steam, downloads, running ->
            val speed = downloads.firstNotNullOfOrNull { (it.state as? DownloadState.Running)?.speed } ?: 0
            steam?.let { pageGames(owned, it.apps, downloads, running) to speed }
        }.conflate().collect { now ->
            val (games, speed) = now ?: return@collect
            val news = newsOf(before, games, speed, speedBefore) ?: return@collect
            before = games
            speedBefore = speed
            core.tellBigPicture(news)
            delay(GAMES_MS)
        }
    }

    fun setPads(pads: List<PadNews>) = order { core.tellBigPicture(PhoneNews(pads = pads)) }

    fun hold(slot: Int, buttons: Int, axes: ShortArray) {
        val course = axes.map(Short::toInt)
        order { core.holdInBigPicture(slot, buttons, course) }
    }

    fun openMenu() {
        for (buttons in listOf(Pad.GUIDE, 0)) hold(0, buttons, ShortArray(Pad.AXES))
    }

    fun goBack() {
        for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) page?.dispatchKeyEvent(KeyEvent(action, KeyEvent.KEYCODE_ESCAPE))
    }

    fun follow(address: String) = order { core.followInBigPicture(address) }

    fun find(x: Float, y: Float, then: (View?) -> Unit) {
        val page = page ?: return then(null)
        val shop = shops?.under(x, y) ?: return then(null)
        val scale = shops?.scale ?: 1f
        page.evaluateJavascript("directecIsUnder(${x / scale}, ${y / scale})") { then(if (it == "true") shop else null) }
    }

    private fun wake() {
        val page = page ?: return
        if (hands == null) return
        nap?.cancel()
        running.value = null
        page.resumeTimers()
        page.onResume()
        shops?.resume()
        isAwake.value = true
        order {
            core.restBigPicture(false)
            giveCookies()
        }
    }

    fun sleep() {
        if (page == null) return
        isAwake.value = false
        page?.onPause()
        shops?.pause()
        nap?.cancel()
        nap = scope.launch {
            delay(REST_MS)
            order { core.restBigPicture(true) }
        }
    }

    fun makeRoomFor(app: Int) {
        running.value = app
        val memory = ActivityManager.MemoryInfo()
        application.getSystemService(ActivityManager::class.java).getMemoryInfo(memory)
        if (memory.availMem < ROOM_FOR_A_GAME) {
            close()
            last = app
            return
        }
        sleep()
        page?.pauseTimers()
        order { core.restBigPicture(true) }
    }

    fun close() {
        work?.cancel()
        work = null
        nap?.cancel()
        isAwake.value = false
        heard = Channel(Channel.UNLIMITED)
        orders = Channel(Channel.UNLIMITED)
        reply = null
        reader = null
        shops?.close()
        shops = null
        page?.let {
            it.resumeTimers()
            room.removeView(it)
            it.destroy()
        }
        page = null
        files.close()
        mutableStage.value = Stage.Opening
        closing = scope.launch { core.closeBigPicture() }
    }

    companion object {
        private var instance: BigPicture? = null

        fun of(application: Application): BigPicture =
            instance ?: BigPicture(application, AppModel.of(application)).also { instance = it }

        private fun avatarsOf(application: Context) = File(application.cacheDir, "avatars")

        fun forget(application: Application) {
            instance?.close()
            avatarsOf(application).deleteRecursively()
            if (File(application.filesDir, "big-picture").exists()) steamCookies().removeAllCookies(null)
        }
    }
}
