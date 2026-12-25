// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.tr

fun Catalog.titleOf(component: Component): String {
    val known = components.find { it.kind == component.kind && it.id == component.id }
    return known?.let { tr(it.name) } ?: readableVersion(component.kind, tr(component.version))
}

private val families = mapOf(
    "wine" to "Proton", "fex" to "FEX", "dxvk" to "DXVK", "vkd3d" to "VKD3D-Proton", "d7vk" to "D7VK",
    "wowbox64" to "WowBox64", "box64ec" to "Box64EC", "gpu-driver" to "",
)

private val words = listOf(
    "FEX", "DXVK", "VKD3D", "D7VK", "GPLAsync", "WowBox64", "Box64EC", "WN", "GE",
).associateBy { it.lowercase() } + mapOf("arm64ec" to "(ARM64EC)", "oneui" to "(One UI)")

private val formerOwn = Regex("[a-z0-9]+-(.+)-directec(\\d+)")
private val number = Regex("\\d[\\d.]*")

fun readableVersion(kind: String, version: String): String {
    val family = families[kind] ?: return version
    formerOwn.matchEntire(version)?.let { found ->
        val (base, revision) = found.destructured
        return when (kind) {
            "wine" -> "$family-${base}_Direct'EC-v$revision"
            "fex" -> "$family $base-Direct'EC-v$revision"
            else -> "$family $base Direct'EC-v$revision"
        }
    }
    if (' ' in version) return version
    val name = StringBuilder()
    var last = ""
    for (part in version.split('-', '_').filter(String::isNotEmpty)) {
        if (last.isNotEmpty()) name.append(if (number.matches(last) && number.matches(part)) '-' else ' ')
        name.append(words[part.lowercase()] ?: part.replaceFirstChar(Char::uppercase))
        last = part
    }
    val text = name.toString().replace("VKD3D Proton", "VKD3D-Proton").replace("WN Turnip", "WN-Turnip")
    return if (family.isNotEmpty() && text.firstOrNull()?.isDigit() != false) "$family $text".trim() else text
}

enum class BuildTrait(val id: String) {
    GplAsync("gplasync"),
    Async("async"),
    Gpl("gpl"),
    BinarySemaphore("binary-semaphore"),
    BinarySemaphoreOption("binary-semaphore-option"),
    TimelineSemaphore("timeline-semaphore"),
    LowLatency("low-latency"),
    ;

    val label: String get() = when (this) {
        GplAsync -> "GPLAsync"
        Async -> "Async"
        Gpl -> "GPL"
        BinarySemaphore -> "Binary Semaphore"
        BinarySemaphoreOption -> tr("Binary Semaphore en option")
        TimelineSemaphore -> "Timeline Semaphore"
        LowLatency -> "Low Latency"
    }

    private val meaning: String get() = when (this) {
        GplAsync -> tr("les effets se compilent en arrière-plan. Moins de saccades, parfois un élément absent un court instant.")
        Async -> tr("comme GPLAsync, pour les versions d'avant DXVK 2.")
        Gpl -> tr("les effets se préparent pendant le chargement. Les images sont toujours complètes.")
        BinarySemaphore -> tr("ancienne synchronisation avec la puce graphique, jusqu'à DXVK 2.4.1. Parfois plus rapide avec Turnip.")
        BinarySemaphoreOption -> tr("Timeline Semaphore, sauf avec la variable {0}.", "DXVK_DISABLE_TIMELINE_SEMAPHORES=1")
        TimelineSemaphore -> tr("synchronisation actuelle avec la puce graphique, depuis DXVK 2.5 et dans VKD3D-Proton.")
        LowLatency -> tr("les images sont cadencées pour répondre plus vite aux commandes.")
    }

    val explanation: String get() = "$label : $meaning"
}

fun buildTraits(ids: Collection<String>): List<BuildTrait> = BuildTrait.entries.filter { it.id in ids }

fun describeTraits(ids: Collection<String>): String? =
    buildTraits(ids).takeIf { it.isNotEmpty() }?.joinToString(" · ") { it.label }
