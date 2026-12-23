// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import androidx.core.content.edit
import io.github.spetnaz971.directec.core.json
import kotlinx.serialization.SerializationException
import kotlinx.serialization.Serializable

enum class RumbleTarget(val label: String) {
    /** The controller when it can, the phone otherwise. */
    Auto("Automatique"),
    Controller("Manette"),
    Phone("Téléphone"),
    Both("Les deux"),
    Off("Aucune"),
}

/** Where the player put a control of the screen, from its usual place, in parts of the screen. */
@Serializable
data class Place(val dx: Float = 0f, val dy: Float = 0f, val scale: Float = 1f)

/** How a game is played. Speeds and strengths are in hundredths. */
@Serializable
data class Controls(
    /** Null as long as the option of the application decides. */
    val showsPad: Boolean? = null,
    val padOpacity: Int = 100,
    val places: Map<String, Place> = emptyMap(),
    val mouseSpeed: Int = 100,
    val aimsByGyro: Boolean = false,
    val gyroSpeedX: Int = 100,
    val gyroSpeedY: Int = 100,
    val stickSpeed: Int = 100,
    val deadZone: Int = 0,
    /** Bits of the buttons of the controller, and what the game receives instead. */
    val buttons: Map<Int, Int> = emptyMap(),
    val rumble: RumbleTarget = RumbleTarget.Auto,
    val rumbleStrength: Int = 100,
)

/**
 * One set per game. A new game starts with the last one the player chose. Belongs to the
 * process of the games, as [HudStore].
 */
class ControlsStore(context: Context, private val gameId: String) {
    private val store = context.getSharedPreferences("controls", Context.MODE_PRIVATE)

    fun read(): Controls = try {
        val own = store.getString(GAME + gameId, null)
        val controls = (own ?: store.getString(LAST, null))?.let { json.decodeFromString<Controls>(it) } ?: Controls()
        // For a new game, the option of the application decides again.
        if (own == null) controls.copy(showsPad = null) else controls
    } catch (_: SerializationException) {
        // Written by another version.
        Controls()
    }

    fun write(controls: Controls) = store.edit {
        val text = json.encodeToString(controls)
        putString(GAME + gameId, text)
        putString(LAST, text)
    }

    private companion object {
        const val GAME = "game:"
        const val LAST = "last"
    }
}
