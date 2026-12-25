// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.SignInGuard
import io.github.spetnaz971.directec.core.SignInStep
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.core.StoreSession
import io.github.spetnaz971.directec.core.json
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException

private const val SECRET = "steam"
private const val SHORTEST_WAIT_MS = 1_000L

private const val LONGEST_CUT = 24

suspend fun Vault.steamPlayer(): StoreSession? = read(SECRET)?.let { decode<StoreSession>(it) }

private inline fun <reified T> decode(text: String): T? = try {
    json.decodeFromString<T>(text)
} catch (_: SerializationException) {
    null
}

sealed interface SignIn {
    data object Unknown : SignIn

    data object Out : SignIn

    data object Asking : SignIn

    data class Waiting(
        val address: String?,
        val code: List<String>,
        val guards: List<SignInGuard>,
        val isSeen: Boolean,
    ) : SignIn

    data class In(val account: String) : SignIn
}

class SteamAccount(private val core: Core, private val vault: Vault, private val memory: File) {
    private val mutableState = MutableStateFlow<SignIn>(SignIn.Unknown)
    private val mutableGames = MutableStateFlow<List<SteamGame>>(emptyList())
    private var session: StoreSession? = null

    val state: StateFlow<SignIn> = mutableState.asStateFlow()

    val games: StateFlow<List<SteamGame>> = mutableGames.asStateFlow()

    suspend fun open() {
        if (mutableState.value != SignIn.Unknown) return
        session = vault.steamPlayer()
        mutableGames.value = if (session == null) emptyList() else withContext(Dispatchers.IO) { remembered() }
        mutableState.value = session?.let { SignIn.In(it.account) } ?: SignIn.Out
    }

    private fun remembered(): List<SteamGame> = try {
        decode<List<SteamGame>>(memory.readText()).orEmpty()
    } catch (_: IOException) {
        emptyList()
    }

    suspend fun signIn() = follow { core.signInToSteam() }

    suspend fun signIn(account: String, password: String) = follow { core.signInToSteam(account, password) }

    suspend fun confirm(guard: SignInGuard, code: String) = core.confirmSteam(guard.kind, code)

    private suspend fun follow(start: suspend () -> SignInStep) {
        mutableState.value = SignIn.Asking
        try {
            val first = start()
            var waiting = SignIn.Waiting(first.address, first.code.orEmpty(), first.guards, false)
            mutableState.value = waiting
            var cuts = 0
            while (true) {
                delay(first.interval.coerceAtLeast(SHORTEST_WAIT_MS))
                val step = try {
                    core.steamSignIn().also { cuts = 0 }
                } catch (error: CoreException) {
                    if (error.failure.code != "offline" || ++cuts > LONGEST_CUT) throw error
                    continue
                }
                step.session?.let { return keep(it) }
                waiting = waiting.copy(address = step.address, code = step.code.orEmpty(), isSeen = step.isSeen)
                mutableState.value = waiting
            }
        } finally {
            if (mutableState.value !is SignIn.In) {
                mutableState.value = SignIn.Out
                withContext(NonCancellable) { core.endSteamSignIn() }
            }
        }
    }

    private suspend fun keep(new: StoreSession) {
        vault.write(SECRET, json.encodeToString(StoreSession.serializer(), new))
        session = new
        mutableState.value = SignIn.In(new.account)
    }

    suspend fun refresh(language: Language) {
        val games = signedIn { core.steamGames(it, language) }.sortedBy { it.name.lowercase() }
        mutableGames.value = games
        withContext(Dispatchers.IO) { memory.writeText(json.encodeToString(games)) }
    }

    suspend fun install(order: Order.SteamFiles, language: Language, speed: SteamSpeed) =
        signedIn { core.installSteamGame(order.key, it, order.game, language, speed, order.isRepair, order.disk) }

    suspend fun handOver(language: Language) {
        open()
        val current = session ?: return
        try {
            core.handOverSteam(current, language)
        } catch (_: CoreException) {
        }
    }

    private suspend fun <T> signedIn(work: suspend (StoreSession) -> T): T {
        open()
        val current = session ?: throw CoreException(Failure("sign-in-expired"))
        try {
            return work(current)
        } catch (error: CoreException) {
            if (error.failure.code == "sign-in-expired") leave()
            throw error
        }
    }

    suspend fun leave() {
        val account = session?.account
        session = null
        vault.erase(SECRET)
        withContext(Dispatchers.IO) { memory.delete() }
        mutableGames.value = emptyList()
        mutableState.value = SignIn.Out
        try {
            account?.let { core.forgetSteam(it) }
        } catch (_: CoreException) {
        }
    }
}
