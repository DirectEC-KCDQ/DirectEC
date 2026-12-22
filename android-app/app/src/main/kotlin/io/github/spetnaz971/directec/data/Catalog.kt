// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import io.github.spetnaz971.directec.core.json
import kotlinx.serialization.Serializable

/** A component DirectEC was tested with, downloaded from its publisher. */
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
    /** Only useful with this family of graphics processors. */
    val gpu: String? = null,
) {
    fun suits(gpuName: String): Boolean = gpu == null || gpuName.contains(gpu, ignoreCase = true)

    /** Nothing is downloaded that could be changed on its way. */
    val isPinned: Boolean get() = url.startsWith("https://") && Regex("[0-9a-f]{64}").matches(sha256)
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

/** Names shown to the player, in the order of the screen. */
val componentKinds = linkedMapOf(
    "wine" to "Windows (Proton)",
    "fex" to "Traduction CPU (FEX)",
    "wowbox64" to "Traduction CPU 32 bits (Box64)",
    "box64ec" to "Traduction CPU 64 bits (Box64)",
    "dxvk" to "Direct3D 8 à 11 (DXVK)",
    "vkd3d" to "Direct3D 12 (VKD3D-Proton)",
    "d7vk" to "Direct3D 1 à 7 (D7VK)",
    "gpu-driver" to "Pilote graphique",
    "runtime-libs" to "Bibliothèques système",
)
