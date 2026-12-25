// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.EpicInstall
import io.github.spetnaz971.directec.core.EpicProduct
import io.github.spetnaz971.directec.core.EpicSession
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.json
import java.io.File
import java.io.IOException
import java.net.URI
import java.net.URISyntaxException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private const val SECRET = "epic"
private const val HOST = "www.epicgames.com"
private const val LAST_PAGE = "/id/api/redirect"

const val EPIC_SIGN_IN = "https://$HOST/id/login?redirectUrl=" +
    "https%3A%2F%2F$HOST%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode"

fun isEndOfEpicSignIn(address: String): Boolean = try {
    val page = URI(address)
    page.scheme == "https" && page.host == HOST && page.path == LAST_PAGE
} catch (_: URISyntaxException) {
    false
}

fun epicCodeOf(text: String): String? = try {
    val page = json.parseToJsonElement(text).jsonPrimitive.content
    (json.parseToJsonElement(page).jsonObject["authorizationCode"] as? JsonPrimitive)?.contentOrNull?.ifBlank { null }
} catch (_: SerializationException) {
    null
} catch (_: IllegalArgumentException) {
    null
}

private val CODE_IN_PAGE = Regex("\"authorizationCode\"\\s*:\\s*\"(\\w+)\"")
private val CODE_ALONE = Regex("\\w{20,}")

fun pastedEpicCode(text: String): String? =
    CODE_IN_PAGE.find(text)?.groupValues?.get(1) ?: text.trim().trim('"').takeIf(CODE_ALONE::matches)

suspend fun Vault.epicPlayer(): EpicSession? = read(SECRET)?.let { decoded<EpicSession>(it) }

private inline fun <reified T> decoded(text: String): T? = try {
    json.decodeFromString<T>(text)
} catch (_: SerializationException) {
    null
}

suspend fun epicRoots(context: Context): List<String> =
    listOf(File(context.filesDir, "epic").path) + volumesOf(context).mapNotNull { it.folder }.map(::epicRootOn)

fun epicRootOn(volume: String) = "$volume/Epic Games"

class EpicAccount(private val core: Core, private val vault: Vault, private val memory: File) {
    private val mutableState = MutableStateFlow<SignIn>(SignIn.Unknown)
    private val mutableGames = MutableStateFlow<List<EpicProduct>>(emptyList())

    private val renewing = Mutex()

    val state: StateFlow<SignIn> = mutableState.asStateFlow()

    val games: StateFlow<List<EpicProduct>> = mutableGames.asStateFlow()

    suspend fun open() {
        if (mutableState.value != SignIn.Unknown) return
        val session = vault.epicPlayer()
        mutableGames.value = if (session == null) emptyList() else withContext(Dispatchers.IO) { remembered() }
        mutableState.value = session?.let { SignIn.In(it.account) } ?: SignIn.Out
    }

    private fun remembered(): List<EpicProduct> = try {
        decoded<List<EpicProduct>>(memory.readText()).orEmpty()
    } catch (_: IOException) {
        emptyList()
    }

    suspend fun signIn(code: String) {
        mutableState.value = SignIn.Asking
        try {
            val session = core.signInToEpic(code)
            keep(session)
            mutableState.value = SignIn.In(session.account)
        } finally {
            if (mutableState.value !is SignIn.In) mutableState.value = SignIn.Out
        }
    }

    private suspend fun keep(session: EpicSession) =
        vault.write(SECRET, json.encodeToString(EpicSession.serializer(), session))

    suspend fun ready(): EpicSession = renewing.withLock {
        val kept = vault.epicPlayer() ?: throw CoreException(Failure("sign-in-expired"))
        withContext(NonCancellable) { core.renewEpic(kept)?.also { keep(it) } } ?: kept
    }

    suspend fun refresh(language: Language) {
        val games = signedIn { core.epicGames(it, language) }
        if (mutableState.value !is SignIn.In) return
        mutableGames.value = games
        withContext(Dispatchers.IO) { memory.writeText(json.encodeToString(games)) }
    }

    suspend fun install(job: String, game: EpicProduct, root: String, speed: SteamSpeed, isRepair: Boolean): EpicInstall =
        signedIn { core.installEpicGame(job, it, game, root, speed, isRepair) }

    suspend fun prepare(game: EpicProduct) {
        open()
        if (mutableState.value !is SignIn.In && game.isOffline) return
        try {
            signedIn { }
        } catch (error: CoreException) {
            if (error.failure.code != "offline" || !game.isOffline) throw error
        }
    }

    private suspend fun <T> signedIn(work: suspend (EpicSession) -> T): T {
        open()
        try {
            return work(ready())
        } catch (error: CoreException) {
            if (error.failure.code == "sign-in-expired") forget()
            throw error
        }
    }

    suspend fun leave() {
        val session = renewing.withLock { vault.epicPlayer().also { forget() } }
        try {
            session?.let { core.signOutOfEpic(it) }
        } catch (_: CoreException) {
        }
    }

    private suspend fun forget() {
        vault.erase(SECRET)
        withContext(Dispatchers.IO) { memory.delete() }
        mutableGames.value = emptyList()
        mutableState.value = SignIn.Out
    }
}
