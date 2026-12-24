// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.json
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.net.URLEncoder
import java.text.Normalizer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

private const val SEARCH = "https://store.steampowered.com/api/storesearch/"
private const val ITEMS = "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/"
private const val PICTURES = "https://shared.akamai.steamstatic.com/store_item_assets/"
private const val TIMEOUT_MS = 15_000
private const val LARGEST_ANSWER = 8 shl 20

@Serializable
data class StoreGame(val id: Int, val name: String, val type: String = "app")

@Serializable
private data class Found(val items: List<StoreGame> = emptyList())

@Serializable
private data class Items(val response: Response = Response()) {
    @Serializable
    data class Response(@SerialName("store_items") val items: List<Item> = emptyList())

    @Serializable
    data class Item(val assets: Assets? = null)

    @Serializable
    data class Assets(
        @SerialName("asset_url_format") val format: String = "",
        @SerialName("library_capsule_2x") val largeCapsule: String? = null,
        @SerialName("library_capsule") val capsule: String? = null,
        val header: String? = null,
    )
}

class SteamStore(private val fetch: (String) -> ByteArray = ::fetchPublic) {
    suspend fun search(name: String): List<StoreGame> {
        val found = ask<Found>("$SEARCH?term=${encode(name)}&l=french&cc=FR")
        return found.items.filter { it.type == "app" }
    }

    suspend fun find(name: String): StoreGame? {
        val wanted = comparable(name)
        return if (wanted.isEmpty()) null else search(name).find { comparable(it.name) == wanted }
    }

    suspend fun cover(app: Int): ByteArray? {
        val question = buildJsonObject {
            putJsonArray("ids") { addJsonObject { put("appid", app) } }
            putJsonObject("context") {
                put("language", "french")
                put("country_code", "FR")
            }
            putJsonObject("data_request") { put("include_assets", true) }
        }
        val items = ask<Items>("$ITEMS?input_json=${encode(question.toString())}")
        val assets = items.response.items.firstOrNull()?.assets ?: return null
        val name = assets.largeCapsule ?: assets.capsule ?: assets.header ?: return null
        val path = assets.format.replace("\${FILENAME}", name)
        return picture(path)
    }

    suspend fun picture(path: String): ByteArray? {
        if (!path.startsWith("steam/apps/") || ".." in path) return null
        return withContext(Dispatchers.IO) { fetch(PICTURES + path) }
    }

    private suspend inline fun <reified T> ask(url: String): T {
        val answer = withContext(Dispatchers.IO) { fetch(url) }
        return try {
            json.decodeFromString<T>(answer.decodeToString())
        } catch (error: SerializationException) {
            throw IOException("unexpected answer of Steam", error)
        }
    }

    private fun encode(text: String) = URLEncoder.encode(text, "UTF-8")
}

fun comparable(name: String): String = Normalizer.normalize(name, Normalizer.Form.NFD)
    .lowercase()
    .replace("&", "and")
    .filter { it.isLetterOrDigit() }

suspend fun epicPicture(address: String, fetch: (String) -> ByteArray = ::fetchPublic): ByteArray {
    if (!address.startsWith("https://")) throw IOException("not a safe address")
    val size = if ('?' in address) "" else "?h=720&w=540&resize=1"
    return withContext(Dispatchers.IO) { fetch(address + size) }
}

private fun fetchPublic(url: String): ByteArray {
    val connection = URI(url).toURL().openConnection() as HttpURLConnection
    try {
        connection.connectTimeout = TIMEOUT_MS
        connection.readTimeout = TIMEOUT_MS
        connection.setRequestProperty("User-Agent", "DirectEC")
        if (connection.responseCode != HttpURLConnection.HTTP_OK) {
            throw IOException("the store answered ${connection.responseCode}")
        }
        if (connection.contentLengthLong > LARGEST_ANSWER) throw IOException("the answer is too large")
        return connection.inputStream.use { it.readBytes() }
    } finally {
        connection.disconnect()
    }
}
