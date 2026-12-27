// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.core.Backend
import io.github.spetnaz971.directec.core.BatteryNews
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.EpicProduct
import io.github.spetnaz971.directec.core.EpicSession
import io.github.spetnaz971.directec.core.EpicStart
import io.github.spetnaz971.directec.core.GameStep
import io.github.spetnaz971.directec.core.Hardware
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.Machine
import io.github.spetnaz971.directec.core.NetworkNews
import io.github.spetnaz971.directec.core.PadNews
import io.github.spetnaz971.directec.core.PageGame
import io.github.spetnaz971.directec.core.PhoneNews
import io.github.spetnaz971.directec.core.RoomNews
import io.github.spetnaz971.directec.core.SessionRequest
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.core.StoreSession
import io.github.spetnaz971.directec.core.Visit
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.data.SteamSpeed
import io.github.spetnaz971.directec.data.TaskPriority
import io.github.spetnaz971.directec.session.Phone
import java.io.File
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class ContractTest {
    private class Recorder : Backend {
        val requests = sortedMapOf<String, JsonElement>()

        override fun init(files: String, nativeLibs: String) = """{"ok":null}"""

        override fun call(method: String, request: String): String {
            requests[method] = json.parseToJsonElement(request)
            return """{"error":{"code":"recorded","detail":""}}"""
        }
    }

    private val session = SessionRequest(
        target = json.parseToJsonElement("""{"type":"program","folder":"/games/dmc4","executable":"a.exe"}""").jsonObject,
        settings = json.parseToJsonElement("""{"translation_preset":"stable"}""").jsonObject,
        prefix = "dmc4",
        fingerprint = "0123abcd",
        gpu = "Adreno (TM) 840",
        build = "nubia/NX809J",
    )
    private val hardware = Hardware(
        soc = "SM8850", gpu = "Adreno (TM) 840", ramMb = 24_000, androidApi = 36, pageSize = 4096, refreshHz = 144.0,
        displayWidth = 2688, displayHeight = 1216, hdr = true, bcTextures = true, cpuFeatures = listOf("asimd"),
    )
    private val visit = Visit(session, "/games/dmc4", "a.exe", true, JsonObject(mapOf("engine" to JsonPrimitive("mt-framework"))), mapOf("dxvk" to listOf("dxvk-2.7.1-arm64ec")), "crash")
    private val none = JsonObject(emptyMap())
    private val game = json.parseToJsonElement(
        """{"executable":"a.exe","fingerprint":"0123abcd","pe":{"arch":"x86","console":false,"dll":false,"dotnet":false,
            "large_address_aware":true,"timestamp":0,"size_of_image":4096,"imports":["d3d9.dll"],"steam_drm":false},
            "apis":["d3d9"],"engine":"unknown","anti_cheats":[],"uses_steam":false,"uses_wmv":false,"redistributables":[]}""",
    ).jsonObject

    private val account = StoreSession("otter", "token")
    private val owned = json.decodeFromString<SteamGame>(
        """{"id":45700,"name":"Devil May Cry 4","is_shared":false,"folder":"Devil May Cry 4","build":18446744073709,"bought":1700000000,
            "cover":"library_600x900.jpg","banner":null,"depots":[{"id":45701,"app":45700,"manifest":18446744073709551615,"size":10,"download":5}],"bytes":10}""",
    )

    private val epicAccount = EpicSession("Otter", "a1", "access", "refresh", 99_999_999_999, 99_999_999_999)
    private val epicGame = json.decodeFromString<EpicProduct>(
        """{"app":"Kestrel","namespace":"n1","item":"i1","name":"Alan Wake 2","version":"1.2","folder":"AlanWake2","cover":"https://cdn1.epicgames.com/a.jpg",
            "banner":null,"is_offline":true,"wants_proof":false,"other_launcher":null,
            "extensions":[{"app":"Night","item":"i2","version":"1","namespace":"n1","name":"Night Springs"}]}""",
    )

    private val machine = Machine(
        "french", "2.7.2", "Otter", "Android 16", "Qualcomm SM8850", 8, 4_600, 24_000, "Adreno (TM) 840", "Turnip", 8_192, "1.4.335", 2_688, 1_216,
        144, "Europe/Paris",
    )
    private val news = PhoneNews(
        BatteryNews(64, isPlugged = true, isCharging = true, isFull = true, seconds = 60),
        NetworkNews("wifi", isOnline = true, strength = 3, name = "Wi-Fi", hasWifi = true),
        RoomNews(10, 4),
        listOf(PadNews(1, 0x045E, 0x028E, "Otter", 80, isCharging = true, trembles = true)),
        listOf(
            PageGame(
                45_700, "Devil May Cry 4", true, 1_700_000_000, "library_600x900.jpg", "header.jpg", 10,
                json.parseToJsonElement("""{"released":1,"tags":[19],"logo_place":{"corner":"BottomLeft","width":50.0,"height":50.0}}""").jsonObject,
                "downloading", 12,
            ),
        ),
        listOf(GameStep(45_700, "checking", 13)),
        speed = 5,
    )

    private val questions: List<suspend Core.() -> Unit> = listOf(
        { components() },
        { modules() },
        { translationPresets() },
        { install("1", "/tmp/a.wcp", "00", "dxvk-3.2.1") },
        { progress("1") },
        { cancel("1") },
        {
            val old = json.decodeFromString<Component>("""{"id":"dxvk-3.2.1-directec2","kind":"dxvk","version":"3.2.1"}""")
            rename(old, "DXVK 3.2.1 Direct'EC-v2", "00")
        },
        { remove(json.decodeFromString<Component>("""{"id":"dxvk-3.2.1","kind":"dxvk","version":"3.2.1"}""")) },
        { executables("/games/dmc4") },
        { installed("dmc4") },
        { inspect("/games/dmc4/a.exe") },
        { resolve(game, hardware, none) },
        { artwork("/games/dmc4", "a.exe", "/tmp/icon.png") },
        { steam() },
        { signInToEpic("0123abcd") },
        { renewEpic(epicAccount) },
        { signOutOfEpic(epicAccount) },
        { epicGames(epicAccount, Language.entries.first()) },
        { epicSize(epicAccount, epicGame) },
        { installedEpicGames(listOf("/none/epic")) },
        { installEpicGame("1", epicAccount, epicGame, "/none/epic", SteamSpeed.entries.first(), isRepair = true) },
        { removeEpicGame("/none/epic", "Kestrel", "AlanWake2") },
        { setSteamSpeed(SteamSpeed.entries.first()) },
        { signInToSteam("otter", "secret") },
        { confirmSteam("email", "ABCDE") },
        { steamSignIn() },
        { endSteamSignIn() },
        { steamGames(account, Language.entries.first()) },
        { handOverSteam(account, Language.entries.first()) },
        { forgetSteam("otter") },
        { installSteamGame("1", account, owned, Language.entries.first(), SteamSpeed.entries.first(), isRepair = true, disk = "/storage/1234-ABCD/Steam") },
        { removeSteamGame(45_700, "Devil May Cry 4") },
        { installSteamClient("1") },
        { achievements(45_700, Language.entries.first(), 1) },
        { bigPicture() },
        { downloadBigPicture("1") },
        { openBigPicture(machine, account, "FR", "Retour Direct'EC") },
        { fileOfBigPicture("https://steamloopback.host/index.html") },
        { hearBigPicture(listOf("""{"p":"User.StartShutdown"}""")) },
        { nextOfBigPicture() },
        { tellBigPicture(news) },
        { holdInBigPicture(0, 1, listOf(0, 0, 0, 0, 0, 0)) },
        { tellOfShop(1, "set-title", JsonArray(listOf(JsonPrimitive("Otter")))) },
        { followInBigPicture("steam://run/45700") },
        { cookiesOfBigPicture() },
        { restBigPicture(true) },
        { hurryBigPicture() },
        { closeBigPicture() },
        { tasks() },
        { threads(1) },
        { stack(1, 2) },
        { endTask(1) },
        { setPriority(1, TaskPriority.entries.first()) },
        { saves("dmc4") },
        { keepSaves("dmc4", "/games/dmc4") },
        { restoreSaves("dmc4", "/games/dmc4", 1) },
        { exportSaves("dmc4", 1, "/tmp/a.zip") },
        { importSaves("dmc4", "/tmp/a.zip") },
        { forgetSaves("dmc4") },
        { usage("dmc4", "0123abcd") },
        { clearCache("dmc4", "0123abcd") },
        { forget("dmc4", "0123abcd") },
        { storage() },
        { clearCaches() },
        { probe() },
        { componentsOf(session) },
        { shaders(session) },
        { shaderOffer(session, "dxvk-3.2.1", "") },
        { trustShaderKeys("") },
        { receiveShaders(session, "dxvk-3.2.1", "", "/tmp") },
        { exportShaders(session, "Devil May Cry 4", "Android 16", "/tmp/work", "/tmp/a.zip") },
        { deleteShaders(session) },
        { consult(visit) },
        { treat(visit, "crash", "set-aside", none, 1) },
        { undoTreatment(1, none) },
        { concludeTreatment(1, true, session) },
    )

    @Test
    fun `the core and the application speak of the same requests`() {
        val recorder = Recorder()
        val application = ApplicationProvider.getApplicationContext<Application>()
        application.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val core = Core(application, recorder)
        for (question in questions) {
            try {
                runBlocking { core.question() }
            } catch (error: CoreException) {
                assertEquals("recorded", error.failure.code)
            }
        }
        val written = Regex("\"([a-z-]+/[a-z-]+)\"").findAll(File("src/main/kotlin/io/github/spetnaz971/directec/core/Core.kt").readText())
        assertEquals(written.map { it.groupValues[1] }.toSortedSet(), recorder.requests.keys.toSortedSet())
        recorder.requests["session/start"] = buildJsonObject {
            val who = mapOf("session" to json.encodeToJsonElement(epicAccount), "is_offline" to JsonPrimitive(true))
            val start = json.encodeToJsonElement(EpicStart(epicGame, "-window", "fr")).jsonObject
            put("request", JsonObject(json.encodeToJsonElement(session).jsonObject + ("epic" to JsonObject(start + who))))
            put("phone", json.encodeToJsonElement(Phone("fr", "fr-FR", listOf("192.0.2.1"), isDeveloper = true)))
        }
        val known = json.parseToJsonElement(File("src/test/resources/requests.json").readText()).jsonObject
        assertEquals("requests.json must say", known, JsonObject(recorder.requests))
    }
}
