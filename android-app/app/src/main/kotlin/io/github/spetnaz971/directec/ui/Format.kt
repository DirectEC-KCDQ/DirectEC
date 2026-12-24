// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import java.time.temporal.ChronoUnit
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.jsonPrimitive

fun readableSize(bytes: Long): String {
    val units = listOf(tr("o"), tr("Ko"), tr("Mo"), tr("Go"), tr("To"))
    var size = bytes.toDouble()
    var unit = 0
    while (size >= 1000 && unit < units.lastIndex) {
        size /= 1000
        unit++
    }
    val pattern = if (unit == 0 || size >= 100) "%.0f %s" else "%.1f %s"
    return String.format(Texts.locale, pattern, size, units[unit])
}

fun shareOf(part: Long, whole: Long): Float = if (whole <= 0) 0f else (part.toFloat() / whole).coerceIn(0f, 1f)

fun readableShare(part: Long, whole: Long): String {
    val tenths = if (whole <= 0) 0 else (part.coerceIn(0, whole) * 1000.0 / whole).toInt()
    return if (tenths == 1000) "100 %" else String.format(Texts.locale, "%.1f %%", tenths / 10.0)
}

fun readableDuration(seconds: Long): String {
    val minutes = seconds / 60
    return when {
        minutes < 1 -> tr("moins d'une minute")
        minutes < 60 -> tr("{0} min", minutes)
        else -> tr("{0} h {1}", minutes / 60, "%02d".format(minutes % 60))
    }
}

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

fun grouped(count: Int): String = String.format(Texts.locale, "%,d", count)

private val days get() = DateTimeFormatter.ofPattern(tr("d MMMM yyyy"), Texts.locale)
private val moments get() = DateTimeFormatter.ofPattern(tr("d MMMM 'à' HH:mm"), Texts.locale)

fun readableDate(moment: Instant, zone: ZoneId = ZoneId.systemDefault()): String = moments.format(moment.atZone(zone))

private val clock get() = DateTimeFormatter.ofPattern("HH:mm", Texts.locale)

fun recentDate(seconds: Long, now: Instant = Instant.now(), zone: ZoneId = ZoneId.systemDefault()): String {
    if (seconds == 0L) return tr("Date inconnue")
    val moment = Instant.ofEpochSecond(seconds)
    val time = clock.format(moment.atZone(zone))
    return when (ChronoUnit.DAYS.between(LocalDate.ofInstant(moment, zone), LocalDate.ofInstant(now, zone))) {
        0L -> tr("Aujourd'hui, {0}", time)
        1L -> tr("Hier, {0}", time)
        else -> readableDate(moment, zone)
    }
}

fun readableDate(day: String): String = try {
    days.format(LocalDate.parse(day))
} catch (_: DateTimeParseException) {
    day
}

private val permitted = setOf("easy-anti-cheat", "battl-eye")

private fun Game.antiCheats(key: String): Set<String> =
    (inspection[key] as? JsonArray).orEmpty().map { it.jsonPrimitive.content }.toSet() intersect permitted

fun antiCheatNotice(game: Game): String? {
    val impossible = game.impossibleAntiCheats.joinToString(", ") { antiCheatName(it) }
    val present = game.antiCheats("anti_cheats")
    val enabled = game.antiCheats("enabled_for_linux")
    val names = present.joinToString(", ") { antiCheatName(it) }
    return when {
        impossible.isNotEmpty() ->
            tr("{0} nécessite un pilote Windows, incompatible avec Android. Seul le mode hors ligne peut fonctionner.", impossible)
        present.isEmpty() -> null
        enabled.containsAll(present) ->
            tr("{0} est autorisé par le studio sous Linux, mais son module n'est pas encore pris en charge. Seul le mode hors ligne peut fonctionner.", names)
        else ->
            tr("{0} exige un système autorisé par le studio, et son module officiel n'est pas encore pris en charge. Seul le mode hors ligne peut fonctionner.", names)
    }
}
