// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import androidx.core.content.edit
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.SerializationException
import kotlinx.serialization.Serializable

/** What can be read over a game. */
enum class Measure(private val french: String) {
    Frames("IPS, images par seconde"),
    Lows("1 % des images les plus lentes"),
    Cpu("CPU, part prise par le jeu"),
    Gpu("GPU"),
    Ram("RAM"),
    BatteryHeat("Température de la batterie"),
    ChipHeat("Température CPU et GPU"),
    Power("Consommation"),
    ;

    val label: String get() = tr(french)
}

enum class Corner(private val french: String) {
    TopStart("Haut gauche"),
    TopEnd("Haut droite"),
    BottomStart("Bas gauche"),
    BottomEnd("Bas droite"),
    ;

    val label: String get() = tr(french)
}

/** Where the player dragged the figures, in shares of the room left: 0 by 0 is the top left corner. */
@Serializable
data class HudPlace(val x: Float, val y: Float)

/** The figures over the game and what they decide, as the player wants them. */
@Serializable
data class Hud(
    val isShown: Boolean = false,
    val measures: Set<Measure> = essentialMeasures,
    /** In hundredths: 0 is a plain background, 100 none at all. */
    val transparency: Int = 40,
    val corner: Corner = Corner.TopStart,
    /** Null while they stay in their corner. */
    val place: HudPlace? = null,
    /** Lowers the frame limit before the phone slows itself down. */
    val avoidsHeat: Boolean = true,
    /** Gives up a little of the speed early, so that the heat never gets there. */
    val steadiesSpeed: Boolean = true,
)

val essentialMeasures = setOf(Measure.Frames, Measure.Cpu, Measure.Gpu, Measure.BatteryHeat)

/** Sets of measures with a name. Any other choice is the one of the player. */
val hudPresets: List<Pair<Set<Measure>, String>> get() = listOf(
    setOf(Measure.Frames) to tr("IPS seules"),
    essentialMeasures to tr("Essentiel"),
    Measure.entries.toSet() to tr("Complet"),
)

/** Belongs to the process of the games: two processes must not write the same preferences. */
class HudStore(context: Context) {
    private val store = context.getSharedPreferences("hud", Context.MODE_PRIVATE)

    fun read(): Hud = try {
        store.getString("hud", null)?.let { json.decodeFromString<Hud>(it) } ?: Hud()
    } catch (_: SerializationException) {
        // Written by another version.
        Hud()
    }

    fun write(hud: Hud) = store.edit { putString("hud", json.encodeToString(hud)) }
}

/** What the phone says of itself. Null is what it keeps from applications. */
data class Readings(
    val cpu: Int? = null,
    val gpu: Int? = null,
    val ram: Int? = null,
    val battery: Double? = null,
    val cpuHeat: Double? = null,
    val gpuHeat: Double? = null,
    /** In hundredths of the heat at which Android slows the phone down. */
    val heat: Int? = null,
    /** From 0, normal, to 6, when Android is about to switch the phone off. */
    val heatStatus: Int = 0,
    val watts: Double? = null,
    /** The battery then tells what it receives, not what the game takes. */
    val isPlugged: Boolean = false,
)

/** Names and values, in the order of [Measure]. A value that is not known is null. */
fun hudLines(measures: Set<Measure>, smoothness: Smoothness, readings: Readings): List<Pair<String, String?>> =
    Measure.entries.filter { it in measures }.flatMap { linesOf(it, smoothness, readings) }

private fun linesOf(measure: Measure, smoothness: Smoothness, readings: Readings): List<Pair<String, String?>> = when (measure) {
    Measure.Frames -> listOf(tr("IPS") to "%.0f".format(Texts.locale, smoothness.fps))
    Measure.Lows -> listOf(tr("1 % bas") to "%.0f".format(Texts.locale, smoothness.onePercentLow))
    Measure.Cpu -> listOf("CPU" to readings.cpu?.let { "$it %" })
    Measure.Gpu -> listOf("GPU" to readings.gpu?.let { "$it %" })
    Measure.Ram -> listOf("RAM" to readings.ram?.let { "$it %" })
    Measure.BatteryHeat -> listOf(tr("Batterie") to degrees(readings.battery))
    Measure.ChipHeat -> when {
        readings.cpuHeat != null || readings.gpuHeat != null ->
            listOf(tr("T° CPU") to degrees(readings.cpuHeat), tr("T° GPU") to degrees(readings.gpuHeat))
        else -> listOf(tr("Chauffe") to (readings.heat?.let { "$it %" } ?: heatName(readings.heatStatus)))
    }
    Measure.Power -> listOf(
        tr("Conso") to if (readings.isPlugged) tr("secteur") else readings.watts?.let { tr("{0} W", "%.1f".format(Texts.locale, it)) },
    )
}

private fun heatName(status: Int): String = when (status) {
    0 -> tr("normale")
    1 -> tr("légère")
    2 -> tr("modérée")
    3 -> tr("forte")
    else -> tr("critique")
}

private fun degrees(value: Double?): String? = value?.let { "%.1f °C".format(Texts.locale, it) }
