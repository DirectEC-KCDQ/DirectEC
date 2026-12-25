// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import androidx.core.content.edit
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.tr
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.Serializable

enum class Theme(private val french: String) {
    System("Automatique"),
    Night("Mode nuit"),
    Day("Mode jour"),
    ;

    val label: String get() = tr(french)
}

enum class KeyboardLayout(val code: String, private val french: String) {
    French("fr", "AZERTY (France)"),
    Belgian("be", "AZERTY (Belgique)"),
    Swiss("ch(fr)", "QWERTZ (Suisse)"),
    Canadian("ca", "QWERTY (Canada)"),
    American("us", "QWERTY (États-Unis)"),
    ;

    val label: String get() = tr(french)
}

enum class Timbre(private val french: String) {
    Prism("Prisme"),
    Velvet("Velours"),
    ;

    val label: String get() = tr(french)
}

enum class Rotation(private val french: String) {
    System("Automatique"),
    Vertical("Vertical"),
    Console("Console"),
    ;

    val label: String get() = tr(french)
}

enum class Wallpaper(private val french: String) {
    Plain("Uni"),
    Panes("Vitres"),
    Pixels("Pixels"),
    Veil("Voile"),
    Controller("Manette"),
    ;

    val label: String get() = tr(french)
}

@Serializable
data class Options(
    val language: Language = Language.French,
    val theme: Theme = Theme.System,
    val keyboard: KeyboardLayout = KeyboardLayout.French,
    val showsTouchPad: Boolean = true,
    val actsAsXbox: Boolean = true,
    val looksForCovers: Boolean? = null,
    val receivesShaders: Boolean? = null,
    val playsOpening: Boolean = true,
    val rotation: Rotation = Rotation.System,
    val playsSounds: Boolean = true,
    val playsPadSounds: Boolean = true,
    val playsDownloadSound: Boolean = true,
    val timbre: Timbre = Timbre.Prism,
    val steamSpeed: SteamSpeed = SteamSpeed.Automatic,
    val bigPictureLines: Int = 0,
    val usesSteamClient: Boolean = false,
    val lastPlace: String? = null,
    val announcesAchievements: Boolean = true,
    val staysCurrent: Boolean = true,
    val warnsOfProblems: Boolean = true,
    val wallpaper: Wallpaper = Wallpaper.Panes,
    val movesWallpaper: Boolean = true,
)

class Preferences(context: Context) {
    private val store = context.getSharedPreferences("options", Context.MODE_PRIVATE)
    private val mutableOptions = MutableStateFlow(read())
    private val mutableSeenTips = MutableStateFlow(store.getStringSet("tips", null).orEmpty().toSet())
    val options: StateFlow<Options> = mutableOptions.asStateFlow()

    val seenTips: StateFlow<Set<String>> = mutableSeenTips.asStateFlow()

    fun changeSeenTips(names: Set<String>) {
        mutableSeenTips.value = names
        store.edit { putStringSet("tips", names) }
    }

    fun change(transform: (Options) -> Options) {
        val options = transform(mutableOptions.value)
        mutableOptions.value = options
        store.edit {
            putString("language", options.language.name)
            putString("theme", options.theme.name)
            putString("keyboard", options.keyboard.name)
            putBoolean("touch-pad", options.showsTouchPad)
            putBoolean("xbox", options.actsAsXbox)
            putBoolean("opening", options.playsOpening)
            putString("rotation", options.rotation.name)
            putBoolean("sounds", options.playsSounds)
            putBoolean("pad-sounds", options.playsPadSounds)
            putBoolean("download-sound", options.playsDownloadSound)
            putString("timbre", options.timbre.name)
            putString("steam-speed", options.steamSpeed.name)
            putInt("big-picture-lines", options.bigPictureLines)
            putBoolean("big-picture-client", options.usesSteamClient)
            putString("last-place", options.lastPlace)
            putBoolean("achievements", options.announcesAchievements)
            putBoolean("automatic-updates", options.staysCurrent)
            putBoolean("problem-alerts", options.warnsOfProblems)
            putString("wallpaper", options.wallpaper.name)
            putBoolean("moving-wallpaper", options.movesWallpaper)
            options.looksForCovers?.let { putBoolean("online-covers", it) }
            options.receivesShaders?.let { putBoolean("online-shaders", it) }
        }
    }

    private fun read(): Options {
        val default = Options()
        return Options(
            language = Language.entries.find { it.name == store.getString("language", null) } ?: default.language,
            theme = Theme.entries.find { it.name == store.getString("theme", null) } ?: default.theme,
            keyboard = KeyboardLayout.entries.find { it.name == store.getString("keyboard", null) }
                ?: default.keyboard,
            showsTouchPad = store.getBoolean("touch-pad", default.showsTouchPad),
            actsAsXbox = store.getBoolean("xbox", default.actsAsXbox),
            looksForCovers = if (store.contains("online-covers")) store.getBoolean("online-covers", false) else null,
            receivesShaders = if (store.contains("online-shaders")) store.getBoolean("online-shaders", false) else null,
            playsOpening = store.getBoolean("opening", default.playsOpening),
            rotation = Rotation.entries.find { it.name == store.getString("rotation", null) } ?: default.rotation,
            playsSounds = store.getBoolean("sounds", default.playsSounds),
            playsPadSounds = store.getBoolean("pad-sounds", default.playsPadSounds),
            playsDownloadSound = store.getBoolean("download-sound", default.playsDownloadSound),
            timbre = Timbre.entries.find { it.name == store.getString("timbre", null) } ?: default.timbre,
            bigPictureLines = store.getInt("big-picture-lines", default.bigPictureLines),
            lastPlace = store.getString("last-place", null),
            usesSteamClient = store.getBoolean("big-picture-client", default.usesSteamClient),
            steamSpeed = SteamSpeed.entries.find { it.name == store.getString("steam-speed", null) } ?: default.steamSpeed,
            announcesAchievements = store.getBoolean("achievements", default.announcesAchievements),
            staysCurrent = store.getBoolean("automatic-updates", default.staysCurrent),
            warnsOfProblems = store.getBoolean("problem-alerts", default.warnsOfProblems),
            wallpaper = Wallpaper.entries.find { it.name == store.getString("wallpaper", null) } ?: default.wallpaper,
            movesWallpaper = store.getBoolean("moving-wallpaper", default.movesWallpaper),
        )
    }
}
