// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.EpicProduct
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.messageOf
import java.io.File
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException

private const val POLL_MS = 500L

private const val POLLS_BETWEEN_WRITES = 20

private const val NEWEST = 0.25

@Serializable
sealed interface Order {
    val key: String
    val name: String

    @Serializable
    @SerialName("steam-client")
    data object SteamClient : Order {
        override val key get() = "steam-client"
        override val name get() = "Steam"
    }

    @Serializable
    @SerialName("steam-game")
    data class SteamFiles(
        val game: SteamGame,
        val isRepair: Boolean = false,
        val disk: String? = null,
        val account: String? = null,
    ) : Order {
        override val key get() = steamKey(game.id)
        override val name get() = game.name
    }

    @Serializable
    @SerialName("epic-game")
    data class EpicFiles(
        val game: EpicProduct,
        val root: String,
        val isRepair: Boolean = false,
    ) : Order {
        override val key get() = epicKey(game.app)
        override val name get() = game.name
    }
}

fun steamKey(app: Int) = "steam-$app"

fun epicKey(app: String) = "epic-${app.replace(Regex("[^A-Za-z0-9]"), "-")}"

sealed interface DownloadState {
    data object Waiting : DownloadState

    data object Preparing : DownloadState

    data class Running(
        val speed: Long = 0,
        val isChecking: Boolean = false,
    ) : DownloadState

    data object Offline : DownloadState

    data object Paused : DownloadState

    data class Failed(val message: String) : DownloadState
}

@Serializable
data class Advance(
    val received: Long = 0,
    val toReceive: Long = 0,
    val written: Long = 0,
    val toWrite: Long = 0,
)

data class Download(val order: Order, val state: DownloadState, val advance: Advance = Advance())

@Serializable
private data class Unfinished(val order: Order, val isPaused: Boolean, val advance: Advance = Advance())

class Downloads(
    private val file: File,
    private val scope: CoroutineScope,
    private val core: Core,
    private val networkWait: Long = 15_000,
    private val onStart: () -> Unit = {},
    private val perform: suspend (Order) -> Unit,
) {
    private val mutableList = MutableStateFlow(
        remembered().map { Download(it.order, if (it.isPaused) DownloadState.Paused else DownloadState.Waiting, it.advance) },
    )
    private val mutableDone = MutableSharedFlow<Order>(extraBufferCapacity = 8)
    private val writing = Mutex()
    private var runner: Job? = null

    private val current = MutableStateFlow<String?>(null)

    private val isHeld = MutableStateFlow(false)

    val list: StateFlow<List<Download>> = mutableList.asStateFlow()

    val done: SharedFlow<Order> = mutableDone.asSharedFlow()

    private fun remembered(): List<Unfinished> {
        val text = try {
            if (file.exists()) file.readText() else return emptyList()
        } catch (_: IOException) {
            return emptyList()
        }
        return decoded<List<Unfinished>>(text)
            ?: decoded<List<Order>>(text)?.map { Unfinished(it, isPaused = true) }
            ?: emptyList()
    }

    private inline fun <reified T> decoded(text: String): T? = try {
        json.decodeFromString<T>(text)
    } catch (_: SerializationException) {
        null
    }

    private fun remember() = scope.launch {
        writing.withLock {
            val kept = list.value.map { Unfinished(it.order, !it.state.isPending, it.advance) }
            withContext(Dispatchers.IO) { file.writeText(json.encodeToString(kept)) }
        }
    }

    fun resume() = run()

    fun start(order: Order) {
        mutableList.update { list ->
            val known = list.find { it.order.key == order.key }
            when {
                known == null -> list + Download(order, DownloadState.Waiting)
                known.state is DownloadState.Paused || known.state is DownloadState.Failed ->
                    list.map { if (it == known) Download(order, DownloadState.Waiting, it.advance) else it }
                else -> list
            }
        }
        remember()
        run()
    }

    fun pause(key: String) = stop(key) { list -> list.map { if (it.order.key == key) it.copy(state = DownloadState.Paused) else it } }

    suspend fun forget(key: String) {
        stop(key) { list -> list.filter { it.order.key != key } }
        current.first { it != key }
    }

    private fun stop(key: String, change: (List<Download>) -> List<Download>) {
        mutableList.update(change)
        remember()
        scope.launch { core.cancel(key) }
    }

    fun hold() {
        isHeld.value = true
        for (download in list.value.filter { it.state.isActive }) {
            show(download.order.key, DownloadState.Waiting)
            scope.launch { core.cancel(download.order.key) }
        }
    }

    fun release() {
        isHeld.value = false
        run()
    }

    private fun run() {
        if (runner?.isActive == true || next() == null) return
        onStart()
        runner = scope.launch {
            while (true) {
                isHeld.first { !it }
                val order = next() ?: break
                show(order.key, DownloadState.Preparing)
                attempt(order)
            }
        }
    }

    private fun next(): Order? = list.value.find { it.state is DownloadState.Waiting }?.order

    private suspend fun attempt(order: Order) {
        current.value = order.key
        try {
            coroutineScope {
                val watcher = launch { watch(order.key) }
                try {
                    perform(order)
                } finally {
                    watcher.cancel()
                }
            }
            mutableList.update { list -> list.filter { it.order.key != order.key } }
            remember()
            mutableDone.emit(order)
        } catch (error: CoreException) {
            when (error.failure.code) {
                "cancelled" -> if (stateOf(order.key).isActive) show(order.key, DownloadState.Paused)
                "offline" -> waitForNetwork(order.key)
                else -> fail(order.key, messageOf(error))
            }
        } catch (error: IOException) {
            fail(order.key, messageOf(error))
        } finally {
            current.value = null
        }
    }

    private suspend fun waitForNetwork(key: String) {
        show(key, DownloadState.Offline)
        delay(networkWait)
        if (stateOf(key) is DownloadState.Offline) show(key, DownloadState.Waiting)
    }

    private fun fail(key: String, message: String) {
        if (!stateOf(key).isActive) return
        show(key, DownloadState.Failed(message))
        remember()
    }

    private suspend fun watch(key: String) {
        var before: Pair<Boolean, Long>? = null
        var speed = 0.0
        var polls = 0
        while (true) {
            delay(POLL_MS)
            val progress = core.progress(key) ?: continue
            if (!stateOf(key).isActive) core.cancel(key)
            if (progress.total <= 0) continue
            val isChecking = progress.stage == "verifying"
            val moved = if (isChecking) progress.written else progress.received
            before?.takeIf { it.first == isChecking && moved >= it.second }?.let {
                val now = (moved - it.second) * 1000.0 / POLL_MS
                speed = if (speed == 0.0) now else speed + (now - speed) * NEWEST
            }
            before = isChecking to moved
            val advance = Advance(progress.bytes, progress.total, progress.written, progress.size)
            mutableList.update { list ->
                list.map {
                    val isIt = it.order.key == key && it.state.isActive
                    if (isIt) it.copy(state = DownloadState.Running(speed.toLong(), isChecking), advance = advance) else it
                }
            }
            if (++polls % POLLS_BETWEEN_WRITES == 0) remember()
        }
    }

    private fun stateOf(key: String): DownloadState? = list.value.find { it.order.key == key }?.state

    private fun show(key: String, state: DownloadState) =
        mutableList.update { list -> list.map { if (it.order.key == key) it.copy(state = state) else it } }
}

val DownloadState?.isActive: Boolean get() = this is DownloadState.Preparing || this is DownloadState.Running

val DownloadState?.isPending: Boolean get() = isActive || this is DownloadState.Waiting || this is DownloadState.Offline
