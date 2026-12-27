// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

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
    val required: Boolean,
    val gpu: String? = null,
    val adreno: String? = null,
    val mali: String? = null,
    val xclipse: String? = null,
    val trials: String? = null,
    @SerialName("is_trial") val isTrial: Boolean = false,
    val note: String? = null,
    val origin: String? = null,
    val replaces: List<String> = emptyList(),
    val renames: Map<String, String> = emptyMap(),
    val traits: List<String> = emptyList(),
) {
    val urls: List<String> get() = listOfNotNull(url, origin)

    val label: String get() = name.takeIf { identifierOf(it) == id } ?: id

    fun replaces(component: Component): Boolean = component.kind == kind && component.id in replaces

    fun suits(gpuName: String): Boolean = gpu == null || gpu.split('|').any { gpuName.contains(it, ignoreCase = true) }

    val isPinned: Boolean get() = urls.all { it.startsWith("https://") } && Regex("[0-9a-f]{64}").matches(sha256)
}

@Serializable
data class Catalog(val schema: Int, val revision: Int, val components: List<CatalogEntry>) {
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

private val neededKinds = listOf("wine", "fex", "dxvk", "vkd3d")

data class Need(val kind: String, val entry: CatalogEntry?) {
    val name: String get() = entry?.let { tr(it.name) } ?: componentKinds.getValue(kind)

    val isVital: Boolean get() = kind !in setOf("mono", "opengl", "gpu-driver")
}

fun Catalog.needs(installedKinds: Set<String>, gpu: String): List<Need> {
    val offered = components.filter { it.required && it.suits(gpu) }.associateBy { it.kind }
    return (neededKinds + offered.keys).distinct().filter { it !in installedKinds }.map { Need(it, offered[it]) }
}

fun Catalog.renewals(installed: List<Component>, gpu: String): List<CatalogEntry> {
    val kinds = installed.filterNot { it.imported }.map { it.kind }
    return components.filter { entry ->
        val isWanted = entry.kind in kinds || installed.any(entry::replaces)
        entry.required && entry.suits(gpu) && isWanted && installed.none { it.id == entry.id }
    }
}

fun identifierOf(name: String): String =
    name.lowercase().replace(Regex("[^a-z0-9._+]+"), "-").trim('-', '.')

fun Catalog.arrived(installed: List<Component>): List<CatalogEntry> =
    components.filter { new -> new.replaces.isNotEmpty() && installed.any { it.kind == new.kind && it.id == new.id } }

fun Catalog.renamed(installed: List<Component>): List<Pair<Component, CatalogEntry>> = components.mapNotNull { new ->
    if (installed.any { it.kind == new.kind && it.id == new.id }) return@mapNotNull null
    installed.firstOrNull { it.kind == new.kind && new.renames[it.id] == it.sha256 }?.let { it to new }
}

val componentKinds get() = linkedMapOf(
    "wine" to tr("Windows (Proton)"),
    "fex" to tr("Traduction CPU (FEX)"),
    "wowbox64" to tr("Traduction CPU 32 bits (Box64)"),
    "box64ec" to tr("Traduction CPU 64 bits (Box64)"),
    "dxvk" to tr("Direct3D 8 à 11 (DXVK)"),
    "vkd3d" to tr("Direct3D 12 (VKD3D-Proton)"),
    "d7vk" to tr("Direct3D 1 à 7 (D7VK)"),
    "opengl" to "OpenGL (Zink)",
    "gpu-driver" to tr("Pilote graphique"),
    "windows-modules" to tr("Modules Windows"),
    "mono" to tr("Programmes .NET (Mono)"),
    "upscaler" to tr("Remplaçant du DLSS"),
    "runtime-libs" to tr("Bibliothèques système"),
)
