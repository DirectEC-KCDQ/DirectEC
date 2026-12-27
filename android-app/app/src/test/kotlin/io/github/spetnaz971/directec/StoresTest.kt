// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebView
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.EpicProduct
import io.github.spetnaz971.directec.core.EpicStart
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.SessionRequest
import io.github.spetnaz971.directec.core.SignInGuard
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.core.StoreSession
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.data.Advance
import io.github.spetnaz971.directec.data.Download
import io.github.spetnaz971.directec.data.DownloadState
import io.github.spetnaz971.directec.data.Downloads
import io.github.spetnaz971.directec.data.EPIC_SIGN_IN
import io.github.spetnaz971.directec.data.EpicAccount
import io.github.spetnaz971.directec.data.Order
import io.github.spetnaz971.directec.data.SignIn
import io.github.spetnaz971.directec.data.SteamAccount
import io.github.spetnaz971.directec.data.SteamSpeed
import io.github.spetnaz971.directec.data.Vault
import io.github.spetnaz971.directec.data.epicCodeOf
import io.github.spetnaz971.directec.data.epicPlayer
import io.github.spetnaz971.directec.data.isEndOfEpicSignIn
import io.github.spetnaz971.directec.data.pastedEpicCode
import io.github.spetnaz971.directec.data.steamPlayer
import io.github.spetnaz971.directec.data.weightKey
import io.github.spetnaz971.directec.session.complete
import io.github.spetnaz971.directec.ui.pageOf
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Semaphore
import javax.crypto.KeyGenerator
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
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
    fun `only a game of Steam is started with who plays`() = within {
        val vault = vault()
        fun request(target: String) =
            SessionRequest(json.decodeFromString(target), JsonObject(emptyMap()), "steam", "id", "Adreno (TM) 840")
        suspend fun player(target: String) = json.parseToJsonElement(complete(request(target), vault, true)).jsonObject["player"]

        val game = """{"type":"steam","big_picture":false,"app_id":480}"""
        assertEquals(JsonNull, player(game))
        vault.write("steam", """{"account":"otter","token":"a-very-secret-token"}""")
        assertEquals(json.parseToJsonElement("""{"account":"otter","token":"a-very-secret-token"}"""), player(game))
        assertEquals(JsonNull, player("""{"type":"steam","big_picture":true,"app_id":null}"""))
        assertEquals(JsonNull, player("""{"type":"program","folder":"/otter","executable":"otter.exe"}"""))
        assertFalse("secret" in json.encodeToString(request(game)))
    }

    @Test
    fun `a phone without network starts the games of Steam without it`() = within {
        val vault = vault()
        suspend fun isOffline(target: String, hasNetwork: Boolean): JsonElement? {
            val request = SessionRequest(json.decodeFromString(target), JsonObject(emptyMap()), "steam", "id", "Adreno (TM) 840")
            return json.parseToJsonElement(complete(request, vault, hasNetwork)).jsonObject["settings"]!!.jsonObject["steam_offline"]
        }
        val game = """{"type":"steam","big_picture":false,"app_id":480}"""
        assertEquals(JsonPrimitive(true), isOffline(game, false))
        assertNull(isOffline(game, true))
        assertNull(isOffline("""{"type":"program","folder":"/otter","executable":"otter.exe"}""", false))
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
    fun `the client of Valve opens with the account, until the player leaves`() = within {
        val nobody = account()
        nobody.handOver(Language.French)
        nobody.leave()
        assertFalse(backend.calls.any { it == "steam/hand-over" || it == "steam/forget" })

        vault().write("steam", """{"account":"otter","token":"t"}""")
        val account = account()
        account.handOver(Language.French)
        assertEquals(1, backend.calls.count { it == "steam/hand-over" })
        backend.refusals["steam/hand-over"] = "io"
        account.handOver(Language.French)
        assertEquals(SignIn.In("otter"), account.state.value)
        backend.refusals["steam/forget"] = "io"
        account.leave()
        assertTrue("steam/forget" in backend.calls)
        assertEquals(SignIn.Out, account.state.value)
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

    private suspend fun SteamAccount.join(name: String) = coroutineScope {
        val signIn = async { signIn() }
        state.filterIsInstance<SignIn.Waiting>().first()
        backend.signInSteps += """{"session":{"account":"$name","token":"the-secret-of-$name"}}"""
        signIn.await()
    }

    private fun known(playing: String, vararg waiting: String) = within {
        vault().write("steam", """{"account":"$playing","token":"t"}""")
        vault().write("steam-others", waiting.joinToString(",", "[", "]") { """{"account":"$it","token":"t"}""" })
    }

    private fun files() = folder.root.walk().filter { it.isFile }.toList()

    @Test
    fun `several players share the phone, one at a time`() = within {
        val account = account()
        account.join("otter")
        backend.steamGames = """[{"id":1,"name":"Abzu"}]"""
        account.refresh(Language.French)
        account.join("badger")
        assertEquals(SignIn.In("badger") to listOf("otter"), account.state.value to account.others.value)
        assertEquals(emptyList<SteamGame>(), account.games.value)
        backend.steamGames = """[{"id":2,"name":"Zelig"}]"""
        account.refresh(Language.French)

        account.switchTo("otter")
        assertEquals(SignIn.In("otter") to listOf("badger"), account.state.value to account.others.value)
        assertEquals(listOf(1), account.games.value.map { it.id })
        assertEquals("otter", vault().steamPlayer()?.account)
        account.switchTo("nobody")
        assertEquals("otter", account.player)
        val later = account()
        later.open()
        assertEquals(SignIn.In("otter") to listOf("badger"), later.state.value to later.others.value)
        assertEquals(listOf(1), later.games.value.map { it.id })
        for (file in files()) {
            assertFalse(file.name, "secret" in file.readText())
            assertFalse(file.name, "badger" in file.name || "otter" in file.name)
        }

        later.leave()
        assertEquals(SignIn.Out to listOf("badger"), later.state.value to later.others.value)
        later.switchTo("badger")
        assertEquals(listOf(2), later.games.value.map { it.id })
        later.leave()
        assertEquals(emptyList<File>(), files())
    }

    @Test
    fun `an account that is not added leaves the one who plays`() = within {
        known("otter")
        val account = account()
        account.open()
        val signIn = async { account.signIn() }
        account.state.filterIsInstance<SignIn.Waiting>().first()
        signIn.cancel()
        signIn.join()
        assertEquals(SignIn.In("otter"), account.state.value)
        assertTrue("steam/sign-in-end" in backend.calls)
        backend.refusals["steam/sign-in"] = "wrong-password"
        assertEquals("wrong-password", refusal { account.signIn("badger", "wrong") })
        assertEquals(SignIn.In("otter") to emptyList<String>(), account.state.value to account.others.value)
        assertEquals("otter", vault().steamPlayer()?.account)
    }

    @Test
    fun `an account that waits is forgotten alone`() = within {
        known("otter", "badger", "otter", "stoat")
        val account = account()
        account.open()
        assertEquals(listOf("badger", "stoat"), account.others.value)
        account.forget("badger")
        account.forget("nobody")
        assertEquals(SignIn.In("otter") to listOf("stoat"), account.state.value to account.others.value)
        assertEquals(
            listOf(JsonPrimitive("badger") to JsonPrimitive(false)),
            backend.forgotten.map { it["account"] to it["is_playing"] },
        )
    }

    @Test
    fun `what Steam answers after a change of player is for nobody else`() = within {
        known("otter", "badger")
        val account = account()
        account.open()
        val asked = CountDownLatch(1)
        val answer = Semaphore(0)
        backend.owning = {
            asked.countDown()
            answer.acquire()
        }
        backend.steamGames = """[{"id":1,"name":"Abzu"}]"""
        val refresh = async(Dispatchers.Default) { account.refresh(Language.French) }
        withContext(Dispatchers.IO) { asked.await() }
        account.switchTo("badger")
        answer.release()
        refresh.await()
        assertEquals(emptyList<SteamGame>(), account.games.value)

        backend.owning = {}
        account.switchTo("otter")
        backend.refusals["steam/install"] = "sign-in-expired"
        val order = Order.SteamFiles(SteamGame(7, "Celeste"), account = "badger")
        assertEquals("sign-in-expired", refusal { account.install(order, Language.French, SteamSpeed.entries.first()) })
        assertEquals(SignIn.In("otter") to emptyList<String>(), account.state.value to account.others.value)
    }

    @Test
    fun `a download goes on with the account that asked for it`() = within {
        known("otter", "badger")
        val account = account()
        for (asker in listOf("badger", "otter", null)) {
            account.install(Order.SteamFiles(SteamGame(7, "Celeste"), account = asker), Language.French, SteamSpeed.entries.first())
        }
        assertEquals(listOf("badger", "otter", "otter"), backend.installers.toList())
        val gone = Order.SteamFiles(SteamGame(8, "Braid"), account = "someone who left")
        assertEquals("sign-in-expired", refusal { account.install(gone, Language.French, SteamSpeed.entries.first()) })
        assertEquals(3, backend.installers.size)
    }

    private fun memoryName(account: String): String {
        val digest = java.security.MessageDigest.getInstance("SHA-256").digest(account.encodeToByteArray())
        return "steam-" + digest.take(8).joinToString("") { "%02x".format(it) } + ".json"
    }

    @Test
    fun `the games of someone who waits never pass to another account`() = within {
        known("otter", "badger")
        val account = account()
        account.open()
        backend.steamGames = """[{"id":1,"name":"Abzu"}]"""
        account.refresh(Language.French)
        File(folder.root, memoryName("otter")).apply {
            mkdirs()
            File(this, "x").writeText("x")
        }
        account.switchTo("badger")
        assertEquals(emptyList<SteamGame>(), account.games.value)
    }

    @Test
    fun `a sign in after a stop never shows the games of the account that left`() = within {
        known("otter")
        val account = account()
        account.open()
        backend.steamGames = """[{"id":1,"name":"Abzu"}]"""
        account.refresh(Language.French)
        vault().erase("steam")
        val later = account()
        later.open()
        later.join("badger")
        assertEquals(emptyList<SteamGame>(), later.games.value)
    }

    @Test
    fun `a download never goes on with the account of someone else`() = within {
        known("otter", "badger")
        val account = account()
        account.open()
        account.forget("badger")
        val order = Order.SteamFiles(SteamGame(7, "Celeste"), account = "badger")
        assertEquals("sign-in-expired", refusal { account.install(order, Language.French, SteamSpeed.entries.first()) })
        assertTrue(backend.installers.isEmpty())
    }

    @Test
    fun `a refusal that comes late does not sign out the account signed in again`() = within {
        known("otter")
        val account = account()
        account.open()
        backend.steamGames = """[{"id":1,"name":"Abzu"}]"""
        val asked = CountDownLatch(1)
        val answer = Semaphore(0)
        backend.owning = {
            asked.countDown()
            answer.acquire()
        }
        val refresh = async(Dispatchers.Default) { runCatching { account.refresh(Language.French) } }
        withContext(Dispatchers.IO) { asked.await() }
        val again = async { account.signIn() }
        account.state.filterIsInstance<SignIn.Waiting>().first()
        backend.signInSteps += """{"session":{"account":"otter","token":"new-token"}}"""
        again.await()
        backend.refusals["steam/games"] = "sign-in-expired"
        backend.owning = {}
        answer.release()
        refresh.await()
        assertEquals(SignIn.In("otter"), account.state.value)
        assertEquals("new-token", vault().steamPlayer()?.token)
    }

    private fun epicAccount() = EpicAccount(core, vault(), File(folder.root, "epic.json"))

    @Test
    fun `the page of Epic ends on a code`() {
        assertTrue(isEndOfEpicSignIn("https://www.epicgames.com/id/api/redirect?clientId=1&responseType=code"))
        for (other in listOf(
            EPIC_SIGN_IN, "http://www.epicgames.com/id/api/redirect", "https://www.epicgames.com.example.org/id/api/redirect",
            "https://example.org/id/api/redirect", "https://www.epicgames.com/id/login", "not an address",
        )) assertFalse(other, isEndOfEpicSignIn(other))
        fun given(text: String) = JsonPrimitive(text).toString()
        assertEquals("0123abcd", epicCodeOf(given("""{"redirectUrl":"https://localhost/","authorizationCode":"0123abcd","sid":null}""")))
        for (text in listOf("""{"authorizationCode":null}""", """{"authorizationCode":""}""", "{}", "[]", "Sorry")) assertNull(text, epicCodeOf(given(text)))
        assertNull(epicCodeOf("null"))
    }

    @Test
    fun `the code may come from a browser`() {
        val code = "0123456789abcdef0123456789abcdef"
        for (text in listOf(
            """{"warning":"Do not share it","redirectUrl":"https://localhost/","authorizationCode":"$code","sid":null}""",
            "{\n  \"authorizationCode\" : \"$code\"\n}", " $code\n", "\"$code\"",
        )) assertEquals(text, code, pastedEpicCode(text))
        for (text in listOf("", "hello", """{"authorizationCode":null}""", EPIC_SIGN_IN, "$code $code")) assertNull(text, pastedEpicCode(text))
    }

    @Test
    fun `the page of Epic knows the height of its window`() {
        val page = pageOf(ApplicationProvider.getApplicationContext(), {}, {}, {})
        assertEquals(MATCH_PARENT, page.layoutParams.width)
        assertEquals(MATCH_PARENT, page.layoutParams.height)
        page.destroy()
    }

    @Test
    fun `the player signs in elsewhere when Android ends the page of Epic`() {
        var isGone = false
        val page = pageOf(ApplicationProvider.getApplicationContext(), {}, {}, {}, { isGone = true })
        @Suppress("DEPRECATION")
        val detail = object : RenderProcessGoneDetail() {
            override fun didCrash() = false

            override fun rendererPriorityAtExit() = WebView.RENDERER_PRIORITY_IMPORTANT
        }
        assertTrue(shadowOf(page).webViewClient.onRenderProcessGone(page, detail))
        assertTrue(isGone)
        page.destroy()
    }

    @Test
    fun `the player signs in to Epic once, and each authorisation is used once`() = within {
        val first = epicAccount()
        first.open()
        assertEquals(SignIn.Out, first.state.value)
        assertEquals("sign-in-expired", refusal { first.ready() })
        first.signIn("0123abcd")
        assertEquals(SignIn.In("Otter"), first.state.value)
        backend.epicGames = """[{"app":"Kestrel","namespace":"n","item":"i","name":"Alan Wake 2","version":"1","folder":"AlanWake2"}]"""
        first.refresh(Language.French)
        assertEquals(listOf("Alan Wake 2"), first.games.value.map { it.name })

        val second = epicAccount()
        second.open()
        assertEquals(SignIn.In("Otter") to 1, second.state.value to second.games.value.size)
        backend.renewal = epicSession("refresh-two")
        assertEquals("refresh-two", second.ready().refresh)
        assertEquals("refresh-two", second.ready().refresh)
        assertEquals("refresh-two", first.ready().refresh)
        folder.root.walk().filter { it.isFile }.forEach { assertFalse(it.name, "refresh-" in it.readText()) }
        assertFalse("refresh-" in "${second.ready()}")

        second.leave()
        assertTrue("epic/sign-out" in backend.calls)
        assertEquals(SignIn.Out, second.state.value)
        assertEquals(emptyList<File>(), folder.root.walk().filter { it.isFile }.toList())
    }

    @Test
    fun `the size of a game of Epic is asked once for each version`() = within {
        val fish = EpicProduct("Fish", "n", "i", "Fish", "1", "Fish")
        val other = EpicProduct("Fangtooth", "n", "i", "Survivor", "1", "Survivor", otherLauncher = "The EA App")
        val account = epicAccount()
        account.open()
        account.weigh(fish)
        assertFalse("epic/size" in backend.calls)
        account.signIn("0123abcd")
        backend.epicGames = """[{"app":"Fish","namespace":"n","item":"i","name":"Fish","version":"1","folder":"Fish"}]"""
        account.refresh(Language.French)

        backend.refusals["epic/size"] = "offline"
        account.weigh(fish)
        assertEquals(emptyMap<String, Long>(), account.sizes.value)
        backend.refusals.remove("epic/size")
        backend.epicSizes["Fish"] = 27_000_000_000
        repeat(3) { account.weigh(fish) }
        account.weigh(other)
        assertEquals(mapOf("Fish 1" to 27_000_000_000), account.sizes.value)
        assertEquals(2, backend.calls.count { it == "epic/size" })

        val second = epicAccount()
        second.open()
        assertEquals(27_000_000_000, second.sizes.value["Fish 1"])
        backend.epicSizes["Fish"] = 30_000_000_000
        backend.epicGames = """[{"app":"Fish","namespace":"n","item":"i","name":"Fish","version":"2","folder":"Fish"}]"""
        second.refresh(Language.French)
        second.weigh(fish.copy(version = "2"))
        assertEquals(mapOf("Fish 2" to 30_000_000_000), second.sizes.value)
        second.leave()
        assertEquals(emptyMap<String, Long>(), second.sizes.value)
        assertEquals(emptyList<File>(), folder.root.walk().filter { it.isFile }.toList())
    }

    @Test
    fun `the size asked by one player is not given to the next one`() = within {
        val fish = EpicProduct("Fish", "n", "i", "Fish", "1", "Fish")
        val account = epicAccount()
        account.signIn("0123abcd")
        backend.epicSizes["Fish"] = 27_000_000_000
        backend.sizing = {
            backend.sizing = {}
            runBlocking {
                account.leave()
                account.signIn("4567cdef")
            }
        }
        account.weigh(fish)
        assertEquals(emptyMap<String, Long>(), account.sizes.value)
        assertFalse(File(folder.root, "epic.json.sizes").exists())
        account.weigh(fish)
        assertEquals(27_000_000_000, account.sizes.value["Fish 1"])
    }

    @Test
    fun `a late refusal for one player does not sign the next one out`() = within {
        val account = epicAccount()
        account.signIn("0123abcd")
        backend.refusals["epic/size"] = "sign-in-expired"
        backend.sizing = {
            backend.sizing = {}
            runBlocking {
                account.leave()
                account.signIn("4567cdef")
            }
        }
        account.weigh(EpicProduct("Fish", "n", "i", "Fish", "1", "Fish"))
        assertEquals(SignIn.In("Otter"), account.state.value)
        assertTrue(vault().epicPlayer() != null)
    }

    @Test
    fun `what one player was waiting for is not asked for the next one`() = within {
        val account = epicAccount()
        account.signIn("0123abcd")
        backend.epicSizes["Fish"] = 27_000_000_000
        backend.epicSizes["Bird"] = 9_000_000_000
        var waiting: Job? = null
        backend.sizing = {
            backend.sizing = {}
            waiting = launch(Dispatchers.Unconfined) { account.weigh(EpicProduct("Bird", "n", "i", "Bird", "1", "Bird")) }
            runBlocking {
                account.leave()
                account.signIn("4567cdef")
            }
        }
        account.weigh(EpicProduct("Fish", "n", "i", "Fish", "1", "Fish"))
        waiting!!.join()
        assertEquals(1, backend.calls.count { it == "epic/size" })
        assertEquals(emptyMap<String, Long>(), account.sizes.value)
    }

    @Test
    fun `the games of one player are not shown to the next one`() = within {
        val account = epicAccount()
        account.signIn("0123abcd")
        backend.epicGames = """[{"app":"Fish","namespace":"n","item":"i","name":"Fish","version":"1","folder":"Fish"}]"""
        backend.listing = {
            backend.listing = {}
            runBlocking {
                account.leave()
                account.signIn("4567cdef")
            }
        }
        account.refresh(Language.French)
        assertEquals(emptyList<EpicProduct>(), account.games.value)
        assertFalse(File(folder.root, "epic.json").exists())
    }

    @Test
    fun `the network is looked at again once the player is signed in`() = within {
        val account = epicAccount()
        account.signIn("0123abcd")
        backend.epicSizes["Fish"] = 27_000_000_000
        var looks = 0
        account.weigh(EpicProduct("Fish", "n", "i", "Fish", "1", "Fish")) { ++looks == 1 }
        assertFalse("epic/size" in backend.calls)
        account.weigh(EpicProduct("Fish", "n", "i", "Fish", "1", "Fish"))
        assertEquals(27_000_000_000, account.sizes.value["Fish 1"])
    }

    @Test
    fun `an authorization that cannot be kept does not stop the list`() = within {
        val account = epicAccount()
        account.signIn("0123abcd")
        backend.epicSizes["Fish"] = 27_000_000_000
        backend.renewal = epicSession("refresh-two")
        assertTrue(folder.root.walk().first { it.name == "epic" }.resolveSibling("epic.part").mkdir())
        account.weigh(EpicProduct("Fish", "n", "i", "Fish", "1", "Fish"))
        assertEquals(emptyMap<String, Long>(), account.sizes.value)
    }

    @Test
    fun `a phone without room still shows the sizes`() = within {
        val account = epicAccount()
        account.signIn("0123abcd")
        backend.epicSizes["Fish"] = 27_000_000_000
        assertTrue(File(folder.root, "epic.json.sizes").mkdir())
        account.weigh(EpicProduct("Fish", "n", "i", "Fish", "1", "Fish"))
        assertEquals(27_000_000_000, account.sizes.value["Fish 1"])
    }

    @Test
    fun `an extension bought later counts in the size`() {
        val fish = EpicProduct("Fish", "n", "i", "Fish", "1", "Fish")
        val more = fish.copy(extensions = JsonArray(listOf(JsonPrimitive("Night"))))
        assertEquals("Fish 1", weightKey(fish))
        assertTrue(weightKey(fish) != weightKey(more))
    }

    @Test
    fun `an account Epic no longer knows signs in again, a phone without network does not`() = within {
        val account = epicAccount()
        account.signIn("0123abcd")
        val alone = EpicProduct("Fish", "n", "i", "Fish", "1", "Fish", isOffline = true)
        backend.refusals["epic/renew"] = "offline"
        account.prepare(alone)
        assertEquals("offline", refusal { account.prepare(alone.copy(isOffline = false)) })
        assertEquals(SignIn.In("Otter"), account.state.value)
        backend.refusals["epic/renew"] = "sign-in-expired"
        assertEquals("sign-in-expired", refusal { account.prepare(alone) })
        assertEquals(SignIn.Out, account.state.value)
        account.prepare(alone)
        assertEquals("sign-in-expired", refusal { account.prepare(alone.copy(isOffline = false)) })
    }

    @Test
    fun `a game of Epic is started with who plays`() = within {
        val vault = vault()
        val epic = EpicStart(EpicProduct("Fish", "n", "i", "Fish", "1", "Fish"), "-window", "fr")
        val request = SessionRequest(JsonObject(emptyMap()), JsonObject(emptyMap()), "epic-Fish", "id", "Adreno (TM) 840", epic = epic)
        suspend fun sent(hasNetwork: Boolean) = json.parseToJsonElement(complete(request, vault, hasNetwork)).jsonObject.getValue("epic").jsonObject
        assertEquals(JsonNull to JsonPrimitive(true), sent(false).let { it["session"] to it["is_offline"] })
        vault.write("epic", epicSession("refresh-one"))
        assertEquals("refresh-one", sent(true).getValue("session").jsonObject["refresh"]?.jsonPrimitive?.content)
        assertEquals(JsonPrimitive(false), sent(true)["is_offline"])
        assertFalse("secret" in json.encodeToString(request))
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
            fun cancels() = synchronized(backend) { backend.cancelled.count { it == key } }
            val before = cancels()
            synchronized(this) { started += key }
            while (true) {
                synchronized(this) { ends[key]?.takeIf { it.isNotEmpty() }?.let { return it.removeFirst() } }
                if (cancels() > before) return "cancelled"
                delay(10)
            }
        }
    }

    @Test
    fun `downloads come one after the other and show how far they are`() = downloading { downloads, turns ->
        fun advance() = downloads.list.value.first { it.order == game(1) }.advance
        backend.progress = """{"stage":"downloading","bytes":1000,"total":4000,"received":0,"written":1500,"size":9000}"""
        downloads.start(game(1))
        downloads.start(game(2))
        downloads.waitFor(game(1)) { it is DownloadState.Running }
        assertEquals(DownloadState.Waiting, downloads.stateOf(game(2)))
        assertEquals(Advance(1000, 4000, 1500, 9000), advance())
        backend.progress = """{"stage":"downloading","bytes":3000,"total":4000,"received":2000,"written":5000,"size":9000}"""
        downloads.waitFor(game(1)) { it is DownloadState.Running && it.speed > 0 }
        assertEquals(Advance(3000, 4000, 5000, 9000), advance())
        backend.progress = """{"stage":"verifying","bytes":0,"total":4000,"received":0,"written":100,"size":9000}"""
        downloads.waitFor(game(1)) { it is DownloadState.Running && it.isChecking }
        assertEquals(100L, advance().written)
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
    fun `unfinished downloads go on once DirectEC is open again`() {
        val file = File(folder.root, "downloads.json")
        suspend fun waitForFile(isExpected: (String) -> Boolean) {
            while (!isExpected(file.takeIf { it.exists() }?.readText().orEmpty())) delay(20)
        }
        backend.progress = """{"stage":"downloading","bytes":1000,"total":4000,"received":1000,"written":1500,"size":9000}"""
        downloading { downloads, _ ->
            downloads.start(Order.SteamClient)
            downloads.start(game(1))
            downloads.start(game(2))
            downloads.start(game(3))
            downloads.waitFor(Order.SteamClient) { it is DownloadState.Running }
            downloads.pause(game(1).key)
            downloads.forget(game(2).key)
            waitForFile { "Game 3" in it && "Game 2" !in it && "\"isPaused\":true" in it }
        }
        downloading { downloads, turns ->
            val expected = listOf(
                Order.SteamClient.key to DownloadState.Waiting, "steam-1" to DownloadState.Paused, "steam-3" to DownloadState.Waiting,
            )
            assertEquals(expected, downloads.list.value.map { it.order.key to it.state })
            assertEquals(4000L, downloads.list.value.first().advance.toReceive)
            assertEquals(emptyList<String>(), turns.started)
            turns.end(Order.SteamClient)
            turns.end(game(3))
            downloads.resume()
            downloads.waitFor(game(3)) { it == null }
            assertEquals(listOf(Order.SteamClient.key, "steam-3"), turns.started)
            assertEquals(DownloadState.Paused, downloads.stateOf(game(1)))
        }
        file.writeText("""[{"type":"steam-client"},{"type":"steam-game","game":{"id":1,"name":"Game 1"}}]""")
        downloading { downloads, _ ->
            assertEquals(listOf(DownloadState.Paused, DownloadState.Paused), downloads.list.value.map(Download::state))
        }
        file.writeText("damaged")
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
