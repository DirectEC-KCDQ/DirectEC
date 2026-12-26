// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import androidx.core.content.edit
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.SerializationException
import kotlinx.serialization.Serializable

enum class RumbleTarget(private val french: String) {
    Auto("Automatique"),
    Controller("Manette"),
    Phone("Téléphone"),
    Both("Les deux"),
    Off("Aucune"),
    ;

    val label: String get() = tr(french)

    val usesController: Boolean get() = this == Auto || this == Controller || this == Both

    val takesController: Boolean get() = this == Controller || this == Both

    fun usesPhone(controllerVibrates: Boolean): Boolean = this == Phone || this == Both || this == Auto && !controllerVibrates
}

@Serializable
data class Place(val dx: Float = 0f, val dy: Float = 0f, val scale: Float = 1f)

@Serializable
data class Command(val kind: Kind, val code: Int) {
    enum class Kind(private val french: String) {
        Pad("Manette"),

        Key("Clavier"),

        Mouse("Souris"),
        ;

        val label: String get() = tr(french)
    }
}

enum class StickUse { Stick, Letters, Arrows }

@Serializable
data class Controls(
    val showsPad: Boolean? = null,
    val padOpacity: Int = 100,
    val places: Map<String, Place> = emptyMap(),
    val touch: Map<String, Command> = emptyMap(),
    val sticks: Map<String, StickUse> = emptyMap(),
    val mouseSpeed: Int = 100,
    val aimsByGyro: Boolean = false,
    val gyroSpeedX: Int = 100,
    val gyroSpeedY: Int = 100,
    val stickSpeed: Int = 100,
    val deadZone: Int = 0,
    val buttons: Map<Int, Int> = emptyMap(),
    val rumble: RumbleTarget = RumbleTarget.Auto,
    val rumbleStrength: Int = 100,
)

class ControlsStore(context: Context, private val gameId: String) {
    private val store = context.getSharedPreferences("controls", Context.MODE_PRIVATE)

    fun read(): Controls = try {
        val own = store.getString(GAME + gameId, null)
        val controls = (own ?: store.getString(LAST, null))?.let { json.decodeFromString<Controls>(it) } ?: Controls()
        if (own == null) controls.copy(showsPad = null) else controls
    } catch (_: SerializationException) {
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
