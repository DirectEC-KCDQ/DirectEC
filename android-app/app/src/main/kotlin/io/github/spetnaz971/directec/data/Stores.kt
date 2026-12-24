// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.NativeBackend
import io.github.spetnaz971.directec.core.Texts
import java.io.File
import javax.crypto.SecretKey
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

private fun vaultFolder(context: Context) = File(context.filesDir, "stores/vault")

fun vaultOf(context: Context) = Vault(vaultFolder(context))

class Stores(context: Context, core: Core, key: (() -> SecretKey)? = null, keepAlive: () -> Unit = {}) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val folder = File(context.filesDir, "stores").apply { mkdirs() }
    private val vault = if (key == null) vaultOf(context) else Vault(vaultFolder(context), key)

    val steam = SteamAccount(core, vault, File(folder, "steam.json"))
    val epic = EpicAccount(core, vault, File(folder, "epic.json"))

    val downloads = Downloads(File(folder, "downloads.json"), scope, core, onStart = keepAlive) { order ->
        val speed = Preferences(context).options.value.steamSpeed
        when (order) {
            Order.SteamClient -> core.installSteamClient(order.key)
            is Order.SteamFiles -> steam.install(order.key, order.game, Texts.language, speed, order.isRepair)
            is Order.EpicFiles -> epic.install(order.key, order.game, order.root, speed, order.isRepair)
        }
    }

    companion object {
        @Volatile
        private var instance: Stores? = null

        fun of(context: Context): Stores = instance ?: synchronized(this) {
            val application = context.applicationContext
            instance ?: Stores(application, Core(application, NativeBackend)) { DownloadService.start(application) }.also { instance = it }
        }
    }
}
