// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.tr

interface DriverTarget {
    val label: String

    fun labelFor(gpu: String): String = label

    fun fits(gpu: String): Boolean

    fun placeFor(gpu: String): Int?
}

class ChipTarget(private val brand: String, chips: String, trials: String = "") : DriverTarget {
    private val chips = chips.split(' ').filter(String::isNotEmpty)
    private val trials = trials.split(' ').filter(String::isNotEmpty)

    override val label: String get() = when {
        chips.isEmpty() -> tr("{0}, essai", brand)
        chips.size <= FEW -> "$brand ${chips.joinToString()}"
        else -> chips.sortedWith(compareBy({ it.length }, { it })).let { "$brand " + tr("{0} à {1}", it.first(), it.last()) }
    }

    override fun labelFor(gpu: String): String = if (modelOf(gpu) in trials) tr("{0}, essai", brand) else label

    override fun fits(gpu: String): Boolean = modelOf(gpu) in chips

    override fun placeFor(gpu: String): Int? = when (modelOf(gpu)) {
        null -> null
        in chips -> 0
        in trials -> 1
        else -> 2
    }

    private fun modelOf(gpu: String): String? = Regex(patterns.getValue(brand), RegexOption.IGNORE_CASE).find(gpu)?.groupValues?.get(1)

    companion object {
        private const val FEW = 4

        private val patterns = mapOf("Mali" to """(?:Mali|Immortalis)-(G\d+)""", "Xclipse" to """Xclipse (\d+)""")

        fun isKnown(gpu: String): Boolean = patterns.values.any { Regex(it, RegexOption.IGNORE_CASE).containsMatchIn(gpu) }
    }
}
