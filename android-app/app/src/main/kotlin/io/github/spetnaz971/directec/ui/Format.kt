// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import io.github.spetnaz971.directec.data.Game
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import java.util.Locale
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.jsonPrimitive

/** 1 536 000 becomes "1,5 Mo". */
fun readableSize(bytes: Long): String {
    val units = listOf("o", "Ko", "Mo", "Go", "To")
    var size = bytes.toDouble()
    var unit = 0
    while (size >= 1000 && unit < units.lastIndex) {
        size /= 1000
        unit++
    }
    val pattern = if (unit == 0 || size >= 100) "%.0f %s" else "%.1f %s"
    return String.format(Locale.FRENCH, pattern, size, units[unit])
}

/** 5 400 becomes "1 h 30". */
fun readableDuration(seconds: Long): String {
    val minutes = seconds / 60
    return when {
        minutes < 1 -> "moins d'une minute"
        minutes < 60 -> "$minutes min"
        else -> String.format(Locale.FRENCH, "%d h %02d", minutes / 60, minutes % 60)
    }
}

/** The name players know a processor by, null for the others. */
fun chipName(model: String): String? = when (model.uppercase()) {
    "SM8850" -> "Snapdragon 8 Elite Gen 5"
    "SM8750" -> "Snapdragon 8 Elite"
    "SM8650" -> "Snapdragon 8 Gen 3"
    "SM8550" -> "Snapdragon 8 Gen 2"
    "SM8475" -> "Snapdragon 8+ Gen 1"
    "SM8450" -> "Snapdragon 8 Gen 1"
    "SM8350" -> "Snapdragon 888"
    "MT6991" -> "Dimensity 9400"
    "MT6989" -> "Dimensity 9300"
    "MT6985" -> "Dimensity 9200"
    "S5E9955" -> "Exynos 2500"
    "S5E9945" -> "Exynos 2400"
    else -> null
}

/** Initials shown when a game has no picture. */
fun initials(name: String): String =
    name.split(' ').filter { it.isNotEmpty() }.take(3).joinToString("") { it.take(1).uppercase() }

fun apiName(api: String?): String? = when (api) {
    "ddraw" -> "DirectDraw"
    "d3d8" -> "DirectX 8"
    "d3d9" -> "DirectX 9"
    "d3d10" -> "DirectX 10"
    "d3d11" -> "DirectX 11"
    "d3d12" -> "DirectX 12"
    "opengl" -> "OpenGL"
    "vulkan" -> "Vulkan"
    else -> null
}

fun antiCheatName(id: String): String = when (id) {
    "easy-anti-cheat" -> "Easy Anti-Cheat"
    "battl-eye" -> "BattlEye"
    "tencent-ace" -> "Tencent ACE"
    "vanguard" -> "Vanguard"
    "ricochet" -> "Ricochet"
    "n-protect" -> "nProtect"
    "xign-code" -> "XIGNCODE"
    "denuvo" -> "Denuvo Anti-Cheat"
    else -> id
}

/** 1240 becomes "1 240", with a space that never breaks. */
fun grouped(count: Int): String = String.format(Locale.FRENCH, "%,d", count)

/** "1 composant", "5 composants": nouns that take an "s". */
fun counted(count: Int, noun: String): String = "${grouped(count)} $noun${if (count > 1) "s" else ""}"

private val days = DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.FRENCH)
private val moments = DateTimeFormatter.ofPattern("d MMMM 'à' HH:mm", Locale.FRENCH)

fun readableDate(moment: Instant, zone: ZoneId = ZoneId.systemDefault()): String = moments.format(moment.atZone(zone))

/** "2026-12-24" becomes "24 décembre 2026". */
fun readableDate(day: String): String = try {
    days.format(LocalDate.parse(day))
} catch (_: DateTimeParseException) {
    day
}

/** Anti-cheats that a studio may allow under Linux, among those of a game. */
private val permitted = setOf("easy-anti-cheat", "battl-eye")

private fun Game.antiCheats(key: String): Set<String> =
    (inspection[key] as? JsonArray).orEmpty().map { it.jsonPrimitive.content }.toSet() intersect permitted

/** What the player has to know before playing online. DirectEC never gets around an anti-cheat. */
fun antiCheatNotice(game: Game): String? {
    val impossible = game.impossibleAntiCheats.joinToString(", ") { antiCheatName(it) }
    val present = game.antiCheats("anti_cheats")
    val enabled = game.antiCheats("enabled_for_linux")
    val names = present.joinToString(", ") { antiCheatName(it) }
    return when {
        impossible.isNotEmpty() ->
            "$impossible installe un pilote dans Windows, ce qu'Android ne permet pas. Seul le mode hors ligne peut fonctionner."
        present.isEmpty() -> null
        enabled.containsAll(present) ->
            "Le studio autorise $names sous Linux, mais son module est fait pour les processeurs de PC : DirectEC ne sait pas encore le lancer. Seul le mode hors ligne peut fonctionner."
        else ->
            "$names n'accepte que les systèmes choisis par le studio du jeu, et DirectEC ne sait pas encore lancer son module officiel. Seul le mode hors ligne peut fonctionner."
    }
}
