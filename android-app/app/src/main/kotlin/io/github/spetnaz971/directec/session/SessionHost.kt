// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.view.Surface
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Exit
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.NativeCore
import io.github.spetnaz971.directec.core.SessionEvent
import io.github.spetnaz971.directec.core.SessionLog
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.readAnswer
import kotlin.concurrent.thread
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

private const val EVENT_WAIT_MS = 1_000

data class Pointer(val isLocked: Boolean, val cursor: String)

data class ShaderProgress(val done: Int, val total: Int)

data class DifferingSaves(val here: Long, val cloud: Long)

sealed interface SessionState {
    data object Idle : SessionState

    data class Active(
        val phase: String,
        val isClosing: Boolean = false,
        val shaders: ShaderProgress? = null,
        val saves: DifferingSaves? = null,
    ) : SessionState

    data class Over(val failure: Failure?, val findings: List<Finding>, val exit: Exit? = null) : SessionState
}

object SessionHost {
    private val FREE_POINTER = Pointer(isLocked = false, cursor = "default")

    private val mutableState = MutableStateFlow<SessionState>(SessionState.Idle)
    private val mutablePointer = MutableStateFlow(FREE_POINTER)
    private val mutableCopies = MutableSharedFlow<String>(extraBufferCapacity = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)
    private val mutableRumbles = MutableStateFlow(emptyMap<Int, Rumble>())

    val state: StateFlow<SessionState> = mutableState.asStateFlow()
    val pointer: StateFlow<Pointer> = mutablePointer.asStateFlow()

    val rumbles: StateFlow<Map<Int, Rumble>> = mutableRumbles.asStateFlow()

    val copies: SharedFlow<String> = mutableCopies.asSharedFlow()

    val isActive: Boolean get() = mutableState.value is SessionState.Active

    fun start(request: String, surface: Surface, width: Int, height: Int, refresh: Int, phone: Phone) {
        try {
            val about = json.encodeToString(phone)
            readAnswer(NativeCore.startSession(request, surface, width, height, refresh, about))
        } catch (error: CoreException) {
            mutableState.value = SessionState.Over(error.failure, emptyList())
            return
        }
        mutableState.value = SessionState.Active("preparing")
        mutablePointer.value = FREE_POINTER
        mutableRumbles.value = emptyMap()
        thread(name = "session-events") { follow() }
    }

    fun close() {
        val current = mutableState.value
        if (current !is SessionState.Active) return
        mutableState.value = current.copy(isClosing = true)
        NativeCore.cancelSession()
    }

    fun forgetRumble(slot: Int) = mutableRumbles.update { it - slot }

    fun skipShaders() = NativeCore.skipShaders()

    fun keepSaves(ofCloud: Boolean) = NativeCore.keepSaves(ofCloud)

    fun reset() {
        if (!isActive) mutableState.value = SessionState.Idle
    }

    private fun follow() {
        while (true) {
            val text = NativeCore.nextEvent(EVENT_WAIT_MS)
            if (text.isEmpty()) continue
            val event = json.decodeFromString<SessionEvent>(text)
            when (event.type) {
                "phase" -> {
                    val isClosing = (mutableState.value as? SessionState.Active)?.isClosing == true
                    val saves = DifferingSaves(event.here, event.cloud).takeIf { event.phase == "saves" }
                    mutableState.value = SessionState.Active(event.phase.orEmpty(), isClosing, saves = saves)
                }
                "shaders" -> {
                    val current = mutableState.value as? SessionState.Active
                    if (current?.phase == "shaders") {
                        mutableState.value = current.copy(shaders = ShaderProgress(event.done, event.total))
                    }
                }
                "pointer" -> mutablePointer.value = Pointer(event.isLocked, event.cursor ?: "default")
                "copied" -> event.text?.let(mutableCopies::tryEmit)
                "rumble" -> mutableRumbles.update { it + (event.slot to Rumble(event.low, event.high)) }
                "ended", "failed" -> {
                    val log = json.decodeFromString<SessionLog>(NativeCore.log(0, 1))
                    NativeCore.closeSession()
                    mutableState.value = SessionState.Over(event.error, log.findings, event.exit)
                    return
                }
            }
        }
    }
}
