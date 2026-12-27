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
import java.security.MessageDigest
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException

private const val SECRET = "steam"

private const val OTHERS = "steam-others"
private const val NAME_BYTES = 8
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
    private val mutableOthers = MutableStateFlow<List<String>>(emptyList())
    private val changing = Mutex()
    private var session: StoreSession? = null
    private var waiting: List<StoreSession> = emptyList()

    val state: StateFlow<SignIn> = mutableState.asStateFlow()

    val games: StateFlow<List<SteamGame>> = mutableGames.asStateFlow()

    val others: StateFlow<List<String>> = mutableOthers.asStateFlow()

    val player: String? get() = session?.account

    suspend fun open() {
        if (mutableState.value != SignIn.Unknown) return
        session = vault.steamPlayer()
        val known = vault.read(OTHERS)?.let { decode<List<StoreSession>>(it) }.orEmpty()
        waiting = known.filter { it.account != session?.account }
        if (waiting.size != known.size) {
            try {
                writeWaiting(waiting)
            } catch (_: IOException) {
            }
        }
        mutableOthers.value = waiting.map { it.account }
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
            var asked = SignIn.Waiting(first.address, first.code.orEmpty(), first.guards, false)
            mutableState.value = asked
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
                asked = asked.copy(address = step.address, code = step.code.orEmpty(), isSeen = step.isSeen)
                mutableState.value = asked
            }
        } finally {
            if (mutableState.value !is SignIn.In) {
                mutableState.value = player?.let(SignIn::In) ?: SignIn.Out
                withContext(NonCancellable) { core.endSteamSignIn() }
            }
        }
    }

    private suspend fun keep(new: StoreSession) = changing.withLock { play(new) }

    suspend fun switchTo(account: String) {
        open()
        changing.withLock { play(waiting.find { it.account == account } ?: return) }
    }

    private suspend fun play(next: StoreSession) = withContext(NonCancellable) {
        val former = session?.takeIf { it.account != next.account }
        if (former != null) {
            withContext(Dispatchers.IO) {
                if (!memory.renameTo(memoryOf(former.account))) memory.delete()
            }
            writeWaiting((listOf(former) + waiting).distinctBy { it.account })
        }
        vault.write(SECRET, json.encodeToString(StoreSession.serializer(), next))
        session = next
        writeWaiting(waiting.filter { it.account != next.account })
        mutableGames.value = withContext(Dispatchers.IO) {
            if (memoryOf(next.account).renameTo(memory)) {
                remembered()
            } else {
                memory.delete()
                emptyList()
            }
        }
        mutableState.value = SignIn.In(next.account)
    }

    private suspend fun writeWaiting(accounts: List<StoreSession>) {
        waiting = accounts.sortedBy { it.account.lowercase() }
        if (waiting.isEmpty()) vault.erase(OTHERS) else vault.write(OTHERS, json.encodeToString(waiting))
        mutableOthers.value = waiting.map { it.account }
    }

    private fun memoryOf(account: String): File {
        val digest = MessageDigest.getInstance("SHA-256").digest(account.encodeToByteArray())
        val name = digest.take(NAME_BYTES).joinToString("") { "%02x".format(it) }
        return memory.resolveSibling("${memory.nameWithoutExtension}-$name.${memory.extension}")
    }

    suspend fun refresh(language: Language) {
        val (asker, games) = signedIn { it.account to core.steamGames(it, language) }
        changing.withLock {
            if (player != asker) return
            val sorted = games.sortedBy { it.name.lowercase() }
            mutableGames.value = sorted
            withContext(Dispatchers.IO) { memory.writeText(json.encodeToString(sorted)) }
        }
    }

    suspend fun install(order: Order.SteamFiles, language: Language, speed: SteamSpeed) =
        signedIn(order.account) { core.installSteamGame(order.key, it, order.game, language, speed, order.isRepair, order.disk) }

    suspend fun handOver(language: Language) {
        open()
        val current = session ?: return
        try {
            core.handOverSteam(current, language)
        } catch (_: CoreException) {
        }
    }

    private suspend fun <T> signedIn(account: String? = null, work: suspend (StoreSession) -> T): T {
        open()
        val current = when (account) {
            null -> session
            else -> waiting.find { it.account == account } ?: session?.takeIf { it.account == account }
        } ?: throw CoreException(Failure("sign-in-expired"))
        try {
            return work(current)
        } catch (error: CoreException) {
            if (error.failure.code == "sign-in-expired") forgetStale(current.account, current.token)
            throw error
        }
    }

    suspend fun leave() {
        open()
        player?.let { forget(it) }
    }

    suspend fun forget(account: String) {
        open()
        val left = changing.withLock { take(account) } ?: return
        say(left)
    }

    private suspend fun forgetStale(account: String, token: String) {
        val left = changing.withLock {
            val holds = session?.let { it.account == account && it.token == token } == true ||
                waiting.any { it.account == account && it.token == token }
            if (holds) take(account) else null
        }
        left?.let { say(it) }
    }

    private suspend fun take(account: String): Pair<StoreSession, Boolean>? {
        val current = session?.takeIf { it.account == account }
        if (current != null) {
            session = null
            vault.erase(SECRET)
            mutableGames.value = emptyList()
            mutableState.value = SignIn.Out
            withContext(Dispatchers.IO) { memory.delete() }
            return current to true
        }
        val other = waiting.find { it.account == account } ?: return null
        writeWaiting(waiting - other)
        withContext(Dispatchers.IO) { memoryOf(account).delete() }
        return other to false
    }

    private suspend fun say(left: Pair<StoreSession, Boolean>) {
        val (who, wasPlaying) = left
        try {
            core.forgetSteam(who.account, who.token, wasPlaying)
        } catch (_: CoreException) {
        }
    }
}
