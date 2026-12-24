// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import io.github.spetnaz971.directec.core.SessionRequest
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.data.Vault
import io.github.spetnaz971.directec.data.epicPlayer
import io.github.spetnaz971.directec.data.steamPlayer
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject

internal suspend fun complete(request: SessionRequest, vault: Vault, hasNetwork: Boolean): String {
    val asked = json.encodeToJsonElement(request).jsonObject
    val app = request.target["app_id"] ?: JsonNull
    val isGameOfSteam = request.target["type"] == JsonPrimitive("steam") && app != JsonNull
    val player = if (isGameOfSteam) vault.steamPlayer() else null
    val isOffline = isGameOfSteam && !hasNetwork
    val settings = if (isOffline) JsonObject(request.settings + ("steam_offline" to JsonPrimitive(true))) else request.settings
    val epic = request.epic?.let {
        val who = mapOf("session" to json.encodeToJsonElement(vault.epicPlayer()), "is_offline" to JsonPrimitive(!hasNetwork))
        JsonObject(json.encodeToJsonElement(it).jsonObject + who)
    }
    val added = mapOf("player" to json.encodeToJsonElement(player), "settings" to settings, "epic" to (epic ?: JsonNull))
    return json.encodeToString(JsonObject(asked + added))
}
