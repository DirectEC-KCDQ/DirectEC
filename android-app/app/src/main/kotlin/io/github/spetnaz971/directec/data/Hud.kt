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

enum class HudDesign(private val french: String) {
    Table("Classique"),
    Dial("Cadran"),
    Curve("Courbe"),
    ;

    val label: String get() = tr(french)
}

@Serializable
data class HudPlace(val x: Float, val y: Float)

@Serializable
data class Hud(
    val isShown: Boolean = false,
    val measures: Set<Measure> = essentialMeasures,
    val transparency: Int = 40,
    val corner: Corner = Corner.TopStart,
    val place: HudPlace? = null,
    val design: HudDesign = HudDesign.Table,
    val size: Int = 100,
    val isHorizontal: Boolean? = null,
    val avoidsHeat: Boolean = true,
    val steadiesSpeed: Boolean = true,
)

val essentialMeasures = setOf(Measure.Frames, Measure.Cpu, Measure.Gpu, Measure.BatteryHeat)

val hudPresets: List<Pair<Set<Measure>, String>> get() = listOf(
    setOf(Measure.Frames) to tr("IPS seules"),
    essentialMeasures to tr("Essentiel"),
    Measure.entries.toSet() to tr("Complet"),
)

class HudStore(context: Context) {
    private val store = context.getSharedPreferences("hud", Context.MODE_PRIVATE)

    fun read(): Hud = try {
        store.getString("hud", null)?.let { json.decodeFromString<Hud>(it) } ?: Hud()
    } catch (_: SerializationException) {
        Hud()
    }

    fun write(hud: Hud) = store.edit { putString("hud", json.encodeToString(hud)) }
}

val hudSizes = 60..200

fun Hud.isTurned(count: Int): Boolean = isHorizontal ?: (count <= LONGEST_LINE)

private const val LONGEST_LINE = 3

data class Readings(
    val cpu: Int? = null,
    val gpu: Int? = null,
    val ram: Int? = null,
    val battery: Double? = null,
    val cpuHeat: Double? = null,
    val gpuHeat: Double? = null,
    val heat: Int? = null,
    val heatStatus: Int = 0,
    val watts: Double? = null,
    val isPlugged: Boolean = false,
)

fun hudLines(measures: Set<Measure>, smoothness: Smoothness, readings: Readings): List<Pair<String, String?>> =
    Measure.entries.filter { it in measures }.flatMap { linesOf(it, smoothness, readings) }

data class HudFigure(val measure: Measure, val name: String, val value: String?, val share: Float?)

fun hudFigures(measures: Set<Measure>, smoothness: Smoothness, readings: Readings, top: Int): List<HudFigure> =
    Measure.entries.filter { it in measures }.flatMap { measure ->
        val shares = sharesOf(measure, smoothness, readings, top)
        linesOf(measure, smoothness, readings).mapIndexed { index, (name, value) ->
            HudFigure(measure, name, value, shares.getOrNull(index)?.toFloat()?.coerceIn(0f, 1f))
        }
    }

private fun sharesOf(measure: Measure, smoothness: Smoothness, readings: Readings, top: Int): List<Double?> = when (measure) {
    Measure.Frames -> listOf(smoothness.fps / top)
    Measure.Lows -> listOf(smoothness.onePercentLow / top)
    Measure.Cpu -> listOf(readings.cpu?.div(100.0))
    Measure.Gpu -> listOf(readings.gpu?.div(100.0))
    Measure.Ram -> listOf(readings.ram?.div(100.0))
    Measure.BatteryHeat -> listOf(readings.battery?.div(HOTTEST_BATTERY))
    Measure.ChipHeat -> when {
        readings.cpuHeat != null || readings.gpuHeat != null ->
            listOf(readings.cpuHeat?.div(HOTTEST_CHIP), readings.gpuHeat?.div(HOTTEST_CHIP))
        else -> listOf(readings.heat?.div(100.0))
    }
    Measure.Power -> listOf(readings.watts?.takeIf { !readings.isPlugged }?.div(MOST_WATTS))
}

private const val HOTTEST_BATTERY = 50.0
private const val HOTTEST_CHIP = 105.0
private const val MOST_WATTS = 20.0

fun topOf(rates: List<Float>): Int {
    val highest = rates.maxOrNull() ?: 0f
    return usualRates.firstOrNull { highest <= it * 1.02f } ?: usualRates.last()
}

private val usualRates = listOf(60, 90, 120, 144, 165, 240, 480, 960)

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
