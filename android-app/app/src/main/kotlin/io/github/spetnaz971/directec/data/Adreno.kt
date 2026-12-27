// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.tr

class AdrenoTarget(names: String, private val isTrial: Boolean = false) : DriverTarget {
    private val names = names.split(' ')

    override val label: String
        get() {
            val all = names.map { "A${it.replace("-gen", " gen")}" }
            val name = when (all.size) {
                1 -> all.single()
                2 -> tr("{0} et {1}", all[0], all[1])
                else -> tr("{0} à {1}", all.first(), all.last())
            }
            return if (isTrial) tr("{0}, essai", name) else name
        }

    override fun fits(gpu: String): Boolean = placeFor(gpu) in 0..LAST_FIT

    override fun placeFor(gpu: String): Int? {
        val model = modelOf(gpu) ?: return null
        val family = "${model.first()}xx"
        return when {
            names.none { it.startsWith(model.first()) } -> null
            isTrial -> LAST_FIT + 2
            model in names || names == listOf("$family-gen1") && model in firstOfSeven -> 0
            family !in names -> LAST_FIT + 1
            names.size == 1 -> 1
            else -> LAST_FIT
        }
    }

    companion object {
        private const val LAST_FIT = 2

        private val firstOfSeven = setOf("710", "720", "722", "725", "730")

        fun modelOf(gpu: String): String? = Regex("""Adreno.*?\b([678]\d\d)\b""").find(gpu)?.groupValues?.get(1)

        fun named(name: String): AdrenoTarget? {
            val text = name.lowercase()
            if ("axxx" in text) return AdrenoTarget("6xx 7xx 8xx")
            if ("gen8" in text) return AdrenoTarget("8xx")
            val families = Regex("""a([678])xx""").findAll(text).map { "${it.groupValues[1]}xx" }.distinct().sorted().toList()
            if (families == listOf("7xx") && Regex("""gen[ _-]?1\b""").containsMatchIn(text)) return AdrenoTarget("7xx-gen1")
            return families.takeIf { it.isNotEmpty() }?.let { AdrenoTarget(it.joinToString(" ")) }
        }
    }
}

val CatalogEntry.target: DriverTarget? get() = adreno?.let { AdrenoTarget(it, isTrial) }
    ?: mali?.let { ChipTarget("Mali", it, trials.orEmpty()) }
    ?: xclipse?.let { ChipTarget("Xclipse", it, trials.orEmpty()) }
