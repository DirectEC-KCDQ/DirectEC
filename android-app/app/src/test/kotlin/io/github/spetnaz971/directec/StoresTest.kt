// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.SignInGuard
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.core.StoreSession
import io.github.spetnaz971.directec.data.Download
import io.github.spetnaz971.directec.data.DownloadState
import io.github.spetnaz971.directec.data.Downloads
import io.github.spetnaz971.directec.data.Order
import io.github.spetnaz971.directec.data.SignIn
import io.github.spetnaz971.directec.data.SteamAccount
import io.github.spetnaz971.directec.data.Vault
import java.io.File
import javax.crypto.KeyGenerator
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private const val APPROVED = """{"session":{"account":"otter","token":"a-very-secret-token"}}"""

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class StoresTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val backend = FakeCore()
    private val core = Core(
        ApplicationProvider.getApplicationContext<Application>().apply { applicationInfo.nativeLibraryDir = "/directec-libraries" },
        backend,
    )
    private val key = newKey()

    private fun newKey() = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()
    private fun vault() = Vault(File(folder.root, "vault")) { key }
    private fun account() = SteamAccount(core, vault(), File(folder.root, "steam.json"))

    private fun within(work: suspend CoroutineScope.() -> Unit) = runBlocking { withTimeout(20_000) { work() } }

    private suspend fun refusal(work: suspend () -> Unit): String = try {
        work()
        throw AssertionError("nothing was refused")
    } catch (error: CoreException) {
        error.failure.code
    }

    @Test
    fun `a secret is only readable with the key of the phone and under its name`() = within {
        val vault = vault()
        assertNull(vault.read("steam"))
        vault.write("steam", "a-very-secret-token")
        val file = File(folder.root, "vault/steam")
        assertFalse("secret" in file.readBytes().decodeToString())
        assertEquals("a-very-secret-token", vault.read("steam"))
        file.copyTo(File(folder.root, "vault/epic"))
        assertNull(vault.read("epic"))
        val otherKey = newKey()
        assertNull(Vault(File(folder.root, "vault")) { otherKey }.read("steam"))
        file.writeBytes(file.readBytes().copyOf(5))
        assertNull(vault.read("steam"))
        vault.erase("steam")
        assertFalse(file.exists())
    }

    @Test
    fun `the player signs in with the application of Steam, once`() = within {
        val first = account()
        first.open()
        assertEquals(SignIn.Out, first.state.value)
        val signIn = async { first.signIn() }
        val waiting = first.state.filterIsInstance<SignIn.Waiting>().first()
        assertEquals("https://s.team/q/1/1234567890", waiting.address)
        assertEquals(33, waiting.code.size)
        backend.signInSteps += """{"address":"https://s.team/q/1/2","code":["1"],"is_seen":true}"""
        val seen = first.state.first { it is SignIn.Waiting && it.isSeen } as SignIn.Waiting
        assertEquals("https://s.team/q/1/2" to listOf("1"), seen.address to seen.code)
        backend.signInSteps += APPROVED
        signIn.await()
        assertEquals(SignIn.In("otter"), first.state.value)
        assertFalse("steam/sign-in-end" in backend.calls)

        backend.steamGames = """[{"id":2,"name":"Zelig"},{"id":1,"name":"abzu","bytes":5}]"""
        first.refresh(Language.French)
        assertEquals(listOf("abzu", "Zelig"), first.games.value.map { it.name })

        val second = account()
        second.open()
        assertEquals(SignIn.In("otter"), second.state.value)
        assertEquals(listOf(1, 2), second.games.value.map { it.id })
        folder.root.walk().filter { it.isFile }.forEach { assertFalse(it.name, "secret" in it.readText()) }

        second.leave()
        assertEquals(SignIn.Out, second.state.value)
        assertEquals(emptyList<File>(), folder.root.walk().filter { it.isFile }.toList())
    }

    @Test
    fun `a session shows nothing in a log`() {
        assertFalse("secret" in "${StoreSession("otter", "a-very-secret-token")}")
    }

    @Test
    fun `a cut does not end the sign-in, a refusal does`() = within {
        val account = account()
        backend.refusals["steam/sign-in-state"] = "offline"
        val signIn = async { refusal { account.signIn("otter", "wrong") } }
        val waiting = account.state.filterIsInstance<SignIn.Waiting>().first()
        assertEquals(listOf(SignInGuard("email", "example.com"), SignInGuard("approval")), waiting.guards)
        waitForCalls("steam/sign-in-state", 2)
        assertTrue(account.state.value is SignIn.Waiting)
        backend.refusals["steam/sign-in-state"] = "sign-in-expired"
        assertEquals("sign-in-expired", signIn.await())
        assertEquals(SignIn.Out, account.state.value)
        assertTrue("steam/sign-in-end" in backend.calls)

        backend.refusals["steam/sign-in"] = "wrong-password"
        assertEquals("wrong-password", refusal { account.signIn("otter", "wrong") })
        assertEquals(SignIn.Out, account.state.value)
    }

    @Test
    fun `an authorisation cancelled on Steam signs out here too`() = within {
        vault().write("steam", """{"account":"otter","token":"t"}""")
        val account = account()
        account.open()
        backend.refusals["steam/games"] = "offline"
        assertEquals("offline", refusal { account.refresh(Language.French) })
        assertEquals(SignIn.In("otter"), account.state.value)
        backend.refusals["steam/games"] = "sign-in-expired"
        assertEquals("sign-in-expired", refusal { account.refresh(Language.French) })
        assertEquals(SignIn.Out, account.state.value)
        assertNull(vault().read("steam"))
    }

    private suspend fun waitForCalls(method: String, count: Int) {
        while (synchronized(backend) { backend.calls.count { it == method } } < count) delay(20)
    }

    private fun game(id: Int) = Order.SteamFiles(SteamGame(id, "Game $id"))
    private fun Downloads.stateOf(order: Order) = list.value.find { it.order.key == order.key }?.state
    private suspend fun Downloads.waitFor(order: Order, isExpected: (DownloadState?) -> Boolean) =
        list.first { list -> isExpected(list.find { it.order.key == order.key }?.state) }

    private fun downloading(turns: Turns = Turns(), work: suspend (Downloads, Turns) -> Unit) = within {
        coroutineScope {
            val downloads = Downloads(File(folder.root, "downloads.json"), this, core, networkWait = 100) { order ->
                turns.take(order.key)?.let { throw CoreException(Failure(it)) }
            }
            work(downloads, turns)
            coroutineContext.job.cancelChildren()
        }
    }

    private inner class Turns {
        val started = mutableListOf<String>()
        private val ends = mutableMapOf<String, ArrayDeque<String?>>()

        fun end(order: Order, code: String? = null) = synchronized(this) {
            ends.getOrPut(order.key) { ArrayDeque() }.addLast(code)
        }

        suspend fun take(key: String): String? {
            val cancels = synchronized(backend) { backend.calls.count { it == "jobs/cancel" } }
            synchronized(this) { started += key }
            while (true) {
                synchronized(this) { ends[key]?.takeIf { it.isNotEmpty() }?.let { return it.removeFirst() } }
                if (synchronized(backend) { backend.calls.count { it == "jobs/cancel" } } > cancels) return "cancelled"
                delay(10)
            }
        }
    }

    @Test
    fun `downloads come one after the other and show how far they are`() = downloading { downloads, turns ->
        backend.progress = """{"stage":"downloading","bytes":1000,"total":4000}"""
        downloads.start(game(1))
        downloads.start(game(2))
        downloads.waitFor(game(1)) { it is DownloadState.Running }
        assertEquals(DownloadState.Waiting, downloads.stateOf(game(2)))
        backend.progress = """{"stage":"downloading","bytes":3000,"total":4000}"""
        downloads.waitFor(game(1)) { it is DownloadState.Running && it.bytes == 3000L && it.speed > 0 }
        backend.progress = """{"stage":"verifying","bytes":100,"total":4000}"""
        downloads.waitFor(game(1)) { it is DownloadState.Running && it.isChecking && it.bytes == 100L }
        turns.end(game(1))
        downloads.waitFor(game(1)) { it == null }
        turns.end(game(2))
        downloads.waitFor(game(2)) { it == null }
        assertEquals(listOf("steam-1", "steam-2"), turns.started)
    }

    @Test
    fun `a paused download leaves its place and goes on later`() = downloading { downloads, turns ->
        downloads.start(game(1))
        downloads.start(game(2))
        downloads.waitFor(game(1)) { it is DownloadState.Preparing }
        downloads.pause(game(1).key)
        downloads.waitFor(game(2)) { it is DownloadState.Preparing }
        assertEquals(DownloadState.Paused, downloads.stateOf(game(1)))
        downloads.start(game(1))
        turns.end(game(2))
        turns.end(game(1))
        downloads.waitFor(game(1)) { it == null }
        assertEquals(listOf("steam-1", "steam-2", "steam-1"), turns.started)
    }

    @Test
    fun `a download waits for the network and explains the other errors`() = downloading { downloads, turns ->
        turns.end(game(1), "offline")
        turns.end(game(1), "damaged-download")
        downloads.start(game(1))
        downloads.waitFor(game(1)) { it is DownloadState.Offline }
        downloads.waitFor(game(1)) { it is DownloadState.Failed && it.message.isNotBlank() }
        assertEquals(2, turns.started.size)
        turns.end(game(1))
        downloads.start(game(1))
        downloads.waitFor(game(1)) { it == null }
    }

    @Test
    fun `a running game has the network for itself`() = downloading { downloads, turns ->
        downloads.start(game(1))
        downloads.waitFor(game(1)) { it is DownloadState.Preparing }
        downloads.hold()
        downloads.start(game(2))
        assertEquals(listOf(DownloadState.Waiting, DownloadState.Waiting), downloads.list.value.map(Download::state))
        delay(200)
        assertEquals(1, turns.started.size)
        turns.end(game(1))
        turns.end(game(2))
        downloads.release()
        downloads.waitFor(game(2)) { it == null }
        assertEquals(listOf("steam-1", "steam-1", "steam-2"), turns.started)
    }

    @Test
    fun `unfinished downloads are found again, paused`() {
        downloading { downloads, _ ->
            downloads.start(Order.SteamClient)
            downloads.start(game(1))
            downloads.start(game(2))
            downloads.forget(game(2).key)
            while ("Game 2" in File(folder.root, "downloads.json").takeIf { it.exists() }?.readText().orEmpty().ifEmpty { "Game 2" }) {
                delay(20)
            }
        }
        downloading { downloads, turns ->
            assertEquals(
                listOf(Order.SteamClient.key to DownloadState.Paused, "steam-1" to DownloadState.Paused),
                downloads.list.value.map { it.order.key to it.state },
            )
            assertEquals(emptyList<String>(), turns.started)
        }
        File(folder.root, "downloads.json").writeText("damaged")
        downloading { downloads, _ -> assertEquals(emptyList<Download>(), downloads.list.value) }
    }

    @Test
    fun `a forgotten download has stopped writing`() = downloading { downloads, turns ->
        downloads.start(game(1))
        downloads.waitFor(game(1)) { it is DownloadState.Preparing }
        while (turns.started.isEmpty()) delay(10)
        downloads.forget(game(1).key)
        assertTrue("jobs/cancel" in backend.calls)
        assertEquals(emptyList<Download>(), downloads.list.value)
    }
}
