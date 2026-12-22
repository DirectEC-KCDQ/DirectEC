// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import androidx.core.content.edit
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.Serializable

enum class Theme(val label: String) {
    System("Automatique"),
    Night("Mode nuit"),
    Day("Mode jour"),
}

enum class KeyboardLayout(val code: String, val label: String) {
    French("fr", "AZERTY (France)"),
    Belgian("be", "AZERTY (Belgique)"),
    Swiss("ch(fr)", "QWERTZ (Suisse)"),
    Canadian("ca", "QWERTY (Canada)"),
    American("us", "QWERTY (États-Unis)"),
}

@Serializable
data class Options(
    val theme: Theme = Theme.System,
    val keyboard: KeyboardLayout = KeyboardLayout.French,
    /** Frame rate and smoothness over the game. */
    val showsMeter: Boolean = false,
    /** Buttons drawn on the screen when no controller is connected. */
    val showsTouchPad: Boolean = true,
    /** Games show the buttons of an Xbox controller, which all of them know. */
    val actsAsXbox: Boolean = true,
    /** Whether Steam may be asked for covers, null as long as the player did not say. */
    val looksForCovers: Boolean? = null,
    /** Whether the shared library may be asked for shaders, null as long as the player did not say. */
    val receivesShaders: Boolean? = null,
    /** The animation of the logo, when the application starts. */
    val playsOpening: Boolean = true,
)

/** Preferences of the player. Sessions receive a copy, their process being another one. */
class Preferences(context: Context) {
    private val store = context.getSharedPreferences("options", Context.MODE_PRIVATE)
    private val mutableOptions = MutableStateFlow(read())
    private val mutableSeenTips = MutableStateFlow(store.getStringSet("tips", null).orEmpty().toSet())
    val options: StateFlow<Options> = mutableOptions.asStateFlow()

    /** Names of the tips the player has read. */
    val seenTips: StateFlow<Set<String>> = mutableSeenTips.asStateFlow()

    fun changeSeenTips(names: Set<String>) {
        mutableSeenTips.value = names
        store.edit { putStringSet("tips", names) }
    }

    fun change(transform: (Options) -> Options) {
        val options = transform(mutableOptions.value)
        mutableOptions.value = options
        store.edit {
            putString("theme", options.theme.name)
            putString("keyboard", options.keyboard.name)
            putBoolean("meter", options.showsMeter)
            putBoolean("touch-pad", options.showsTouchPad)
            putBoolean("xbox", options.actsAsXbox)
            putBoolean("opening", options.playsOpening)
            options.looksForCovers?.let { putBoolean("online-covers", it) }
            options.receivesShaders?.let { putBoolean("online-shaders", it) }
        }
    }

    private fun read(): Options {
        val default = Options()
        return Options(
            theme = Theme.entries.find { it.name == store.getString("theme", null) } ?: default.theme,
            keyboard = KeyboardLayout.entries.find { it.name == store.getString("keyboard", null) }
                ?: default.keyboard,
            showsMeter = store.getBoolean("meter", default.showsMeter),
            showsTouchPad = store.getBoolean("touch-pad", default.showsTouchPad),
            actsAsXbox = store.getBoolean("xbox", default.actsAsXbox),
            looksForCovers = if (store.contains("online-covers")) store.getBoolean("online-covers", false) else null,
            receivesShaders = if (store.contains("online-shaders")) store.getBoolean("online-shaders", false) else null,
            playsOpening = store.getBoolean("opening", default.playsOpening),
        )
    }
}
