// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.view.Surface
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.NativeCore
import io.github.spetnaz971.directec.core.SessionEvent
import io.github.spetnaz971.directec.core.SessionLog
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.readAnswer
import kotlin.concurrent.thread
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow

private const val EVENT_WAIT_MS = 1_000

/** How the mouse is to behave. */
data class Pointer(val isLocked: Boolean, val cursor: String)

sealed interface SessionState {
    data object Idle : SessionState

    /** `phase` is preparing, booting, running or closing. */
    data class Active(val phase: String, val isClosing: Boolean = false) : SessionState

    data class Over(val failure: Failure?, val findings: List<Finding>) : SessionState
}

/** The session of this process. It outlives the screen that shows it. */
object SessionHost {
    private val FREE_POINTER = Pointer(isLocked = false, cursor = "default")

    private val mutableState = MutableStateFlow<SessionState>(SessionState.Idle)
    private val mutablePointer = MutableStateFlow(FREE_POINTER)
    private val mutableRumbles = MutableSharedFlow<SessionEvent>(extraBufferCapacity = 16)

    val state: StateFlow<SessionState> = mutableState.asStateFlow()
    val pointer: StateFlow<Pointer> = mutablePointer.asStateFlow()
    val rumbles: SharedFlow<SessionEvent> = mutableRumbles.asSharedFlow()

    val isActive: Boolean get() = mutableState.value is SessionState.Active

    /** [refresh] is in millihertz. */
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
        thread(name = "session-events") { follow() }
    }

    /** Asks the game to stop; [state] tells when it did. */
    fun close() {
        val current = mutableState.value
        if (current !is SessionState.Active) return
        mutableState.value = current.copy(isClosing = true)
        NativeCore.cancelSession()
    }

    /** The next session starts afresh. */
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
                    mutableState.value = SessionState.Active(event.phase.orEmpty(), isClosing)
                }
                "pointer" -> mutablePointer.value = Pointer(event.isLocked, event.cursor ?: "default")
                "rumble" -> mutableRumbles.tryEmit(event)
                "ended", "failed" -> {
                    val log = json.decodeFromString<SessionLog>(NativeCore.log(0, 1))
                    NativeCore.closeSession()
                    mutableState.value = SessionState.Over(event.error, log.findings)
                    return
                }
            }
        }
    }
}
