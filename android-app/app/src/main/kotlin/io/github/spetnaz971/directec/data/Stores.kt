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

class Stores(context: Context, core: Core, key: (() -> SecretKey)? = null, keepAlive: () -> Unit = {}) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val folder = File(context.filesDir, "stores").apply { mkdirs() }
    private val vault = File(folder, "vault").let { if (key == null) Vault(it) else Vault(it, key) }

    val steam = SteamAccount(core, vault, File(folder, "steam.json"))

    val downloads = Downloads(File(folder, "downloads.json"), scope, core, onStart = keepAlive) { order ->
        when (order) {
            Order.SteamClient -> core.installSteamClient(order.key)
            is Order.SteamFiles -> {
                val speed = Preferences(context).options.value.steamSpeed
                steam.install(order.key, order.game, Texts.language, speed, order.isRepair)
            }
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
