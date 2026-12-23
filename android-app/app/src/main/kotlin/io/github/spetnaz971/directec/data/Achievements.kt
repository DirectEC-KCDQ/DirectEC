// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.Achievement
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** How fast Steam downloads. The names are those of the core. */
@Serializable
enum class SteamSpeed(private val french: String, private val effect: String) {
    @SerialName("slow")
    Slow("Lent", "Limité à 1 Mo/s pour préserver la connexion."),

    @SerialName("automatic")
    Automatic("Automatique", "S'adapte à la connexion et respecte la limite définie dans Steam."),

    @SerialName("extreme")
    Extreme(
        "Extrême",
        "Vitesse maximale, avec une chauffe accrue. Si le débit baisse, reviens à « Automatique ».",
    ),
    ;

    val label: String get() = tr(french)
    val help: String get() = tr(effect)
}

/** As Steam names the languages, the best first. It adds English by itself. */
fun steamLanguages(language: Language): List<String> = when (language) {
    Language.Spanish -> listOf("spanish", "latam")
    Language.Portuguese -> listOf("brazilian", "portuguese")
    Language.Russian -> listOf("russian")
    Language.System, Language.French -> listOf("french")
}

/** What a session has to announce: once each, and never what was obtained before it. */
class AchievementNews(
    /** Seconds since 1970. */
    private val since: Long,
) {
    private val announced = mutableSetOf<String>()

    /** The first obtained comes first. */
    fun of(achievements: List<Achievement>): List<Achievement> = achievements
        .filter { it.isUnlocked && it.unlockedAt >= since && announced.add(it.id) }
        .sortedBy { it.unlockedAt }
}
