// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject

@Serializable
data class BigPicturePages(
    @SerialName("is_there") val isThere: Boolean,
    val bytes: Long,
)

@Serializable
data class Machine(
    val language: String,
    val version: String,
    val name: String,
    val system: String,
    val processor: String,
    val cores: Int,
    val megahertz: Int,
    val memory: Long,
    val graphics: String,
    @SerialName("graphics_driver") val graphicsDriver: String,
    @SerialName("graphics_memory") val graphicsMemory: Long,
    val vulkan: String,
    val width: Int,
    val height: Int,
    @SerialName("refresh_rate") val refreshRate: Int,
    @SerialName("time_zone") val timeZone: String,
)

@Serializable
data class BigPictureOpening(
    val origin: String,
    val address: String,
    val version: Long,
    val script: String,
    val sites: List<String>,
    val shop: String,
)

@Serializable
data class PageFile(val kind: String, val file: String? = null, val entry: String? = null, val text: String? = null)

@Serializable
data class PageCookie(val address: String, val cookie: String)

@Serializable
data class PageNews(val page: String? = null, val wishes: List<Wish> = emptyList())

@Serializable
data class Wish(
    @SerialName("do") val what: String,
    val app: Int = 0,
    val address: String = "",
    val slot: Int = 0,
    val low: Int = 0,
    val high: Int = 0,
    val milliseconds: Long = 0,
    val id: Int = 0,
    @SerialName("what") val call: String = "",
    val values: JsonArray = JsonArray(emptyList()),
)

@Serializable
data class BatteryNews(
    val level: Int? = null,
    @SerialName("is_plugged") val isPlugged: Boolean = false,
    @SerialName("is_charging") val isCharging: Boolean = false,
    @SerialName("is_full") val isFull: Boolean = false,
    val seconds: Long? = null,
)

@Serializable
data class NetworkNews(
    val link: String = "none",
    @SerialName("is_online") val isOnline: Boolean = false,
    val strength: Int = 0,
    val name: String = "",
    @SerialName("has_wifi") val hasWifi: Boolean = false,
)

@Serializable
data class RoomNews(val all: Long, val free: Long)

@Serializable
data class PadNews(
    val slot: Int,
    val vendor: Int,
    val product: Int,
    val name: String,
    val battery: Int? = null,
    @SerialName("is_charging") val isCharging: Boolean = false,
    val trembles: Boolean = false,
)

@Serializable
data class PageGame(
    val id: Int,
    val name: String,
    @SerialName("is_shared") val isShared: Boolean = false,
    val bought: Long = 0,
    val cover: String? = null,
    val banner: String? = null,
    val bytes: Long = 0,
    val look: JsonObject? = null,
    val state: String = "absent",
    val progress: Int = 0,
)

@Serializable
data class GameStep(val id: Int, val state: String, val progress: Int = 0)

@Serializable
data class PhoneNews(
    val battery: BatteryNews? = null,
    val network: NetworkNews? = null,
    val storage: RoomNews? = null,
    val pads: List<PadNews>? = null,
    val games: List<PageGame>? = null,
    val steps: List<GameStep> = emptyList(),
    val speed: Long = 0,
)
