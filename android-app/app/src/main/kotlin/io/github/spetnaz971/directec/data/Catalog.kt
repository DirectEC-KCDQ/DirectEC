// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.Serializable

/** A component DirectEC can use. */
@Serializable
data class CatalogEntry(
    val id: String,
    val kind: String,
    val name: String,
    val url: String,
    val sha256: String,
    val bytes: Long,
    val license: String,
    val homepage: String,
    /** Without it, games do not start. */
    val required: Boolean,
    /** Only useful with these graphics processors: parts of their names, separated by `|`. */
    val gpu: String? = null,
    /** What the player should know before installing it, in French. */
    val note: String? = null,
    /** Where its publisher keeps the same file, if [url] is not already there. */
    val origin: String? = null,
) {
    val urls: List<String> get() = listOfNotNull(url, origin)

    fun suits(gpuName: String): Boolean = gpu == null || gpu.split('|').any { gpuName.contains(it, ignoreCase = true) }

    /** Nothing is downloaded that could be changed on its way. */
    val isPinned: Boolean get() = urls.all { it.startsWith("https://") } && Regex("[0-9a-f]{64}").matches(sha256)
}

@Serializable
data class Catalog(val schema: Int, val revision: Int, val components: List<CatalogEntry>) {
    /** The most recent of both, without what this version of DirectEC cannot use. */
    fun updatedBy(other: Catalog?): Catalog {
        if (other == null || other.schema != schema || other.revision <= revision) return this
        return other.copy(components = other.components.filter { it.isPinned && it.kind in componentKinds })
    }

    companion object {
        const val SCHEMA = 1

        fun load(context: Context): Catalog =
            context.assets.open("runtime/catalog.json").bufferedReader().use { json.decodeFromString(it.readText()) }
    }
}

/** Without these, no game starts, or only some of them. */
private val neededKinds = listOf("wine", "fex", "dxvk", "vkd3d")

/** A component to install. Without an [entry], the player has to import one. */
data class Need(val kind: String, val entry: CatalogEntry?) {
    val name: String get() = entry?.let { tr(it.name) } ?: componentKinds.getValue(kind)

    /** Only .NET programs miss Mono: the other games start without it. */
    val isVital: Boolean get() = kind != "mono"
}

/** What is still missing on a phone. The catalogue may add to it, for example a driver. */
fun Catalog.needs(installedKinds: Set<String>, gpu: String): List<Need> {
    val offered = components.filter { it.required && it.suits(gpu) }.associateBy { it.kind }
    return (neededKinds + offered.keys).distinct().filter { it !in installedKinds }.map { Need(it, offered[it]) }
}

/** Names shown to the player, in the order of the screen. */
val componentKinds get() = linkedMapOf(
    "wine" to tr("Windows (Proton)"),
    "fex" to tr("Traduction CPU (FEX)"),
    "wowbox64" to tr("Traduction CPU 32 bits (Box64)"),
    "box64ec" to tr("Traduction CPU 64 bits (Box64)"),
    "dxvk" to tr("Direct3D 8 à 11 (DXVK)"),
    "vkd3d" to tr("Direct3D 12 (VKD3D-Proton)"),
    "d7vk" to tr("Direct3D 1 à 7 (D7VK)"),
    "gpu-driver" to tr("Pilote graphique"),
    "windows-modules" to tr("Modules Windows (Microsoft)"),
    "mono" to tr("Programmes .NET (Mono)"),
    "upscaler" to tr("Remplaçant du DLSS (OptiScaler)"),
    "runtime-libs" to tr("Bibliothèques système"),
)
