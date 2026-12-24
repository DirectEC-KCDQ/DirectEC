// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import com.sun.net.httpserver.HttpServer
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Task
import io.github.spetnaz971.directec.core.TranslationTuning
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.messageOf
import io.github.spetnaz971.directec.core.readAnswer
import io.github.spetnaz971.directec.data.BuildTrait
import io.github.spetnaz971.directec.data.Catalog
import io.github.spetnaz971.directec.data.CatalogEntry
import io.github.spetnaz971.directec.data.CustomTranslation
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Library
import io.github.spetnaz971.directec.data.LoadMeter
import io.github.spetnaz971.directec.data.Setting
import io.github.spetnaz971.directec.data.TaskOrder
import io.github.spetnaz971.directec.data.TaskPriority
import io.github.spetnaz971.directec.data.Translator
import io.github.spetnaz971.directec.data.arrived
import io.github.spetnaz971.directec.data.buildTraits
import io.github.spetnaz971.directec.data.componentKinds
import io.github.spetnaz971.directec.data.describeTraits
import io.github.spetnaz971.directec.data.download
import io.github.spetnaz971.directec.data.engineSettings
import io.github.spetnaz971.directec.data.gameId
import io.github.spetnaz971.directec.data.isPlainName
import io.github.spetnaz971.directec.data.jsonOf
import io.github.spetnaz971.directec.data.linesOf
import io.github.spetnaz971.directec.data.needs
import io.github.spetnaz971.directec.data.pathOfDocument
import io.github.spetnaz971.directec.data.presetChange
import io.github.spetnaz971.directec.data.readableName
import io.github.spetnaz971.directec.data.readableVersion
import io.github.spetnaz971.directec.data.renamed
import io.github.spetnaz971.directec.data.renewals
import io.github.spetnaz971.directec.data.titleOf
import io.github.spetnaz971.directec.data.translatorOf
import io.github.spetnaz971.directec.data.valueOf
import io.github.spetnaz971.directec.data.variablesOf
import io.github.spetnaz971.directec.ui.usersOf
import java.io.File
import java.io.IOException
import java.net.InetSocketAddress
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

private val repository = File("../..")

class CoreTest {
    @Test
    fun `answers of the core are values or errors`() {
        assertEquals(JsonNull, readAnswer("""{"ok":null}"""))
        assertEquals(JsonPrimitive(3), readAnswer("""{"ok":3}"""))
        val error = assertThrows(CoreException::class.java) {
            readAnswer("""{"error":{"code":"storage-full","detail":"No space left"}}""")
        }
        assertEquals(Failure("storage-full", "No space left"), error.failure)
    }

    @Test
    fun `every error of the core is explained`() {
        val codes = File(repository, "directec-core/android-bridge/src").walk()
            .filter { it.extension == "rs" }
            .flatMap { file -> Regex("""(?:Failure|Self)::new\(\s*"([a-z-]+)"""").findAll(file.readText()) }
            .map { it.groupValues[1] }
            .plus(Regex("""=> "([a-z-]+)"""").findAll(File(repository, "directec-core/steam-network/src/lib.rs").readText()).map { it.groupValues[1] })
            .filter { it !in setOf("bad-request", "unknown-method", "internal", "bad-profile") }
            .toSet()
        assertTrue("$codes", codes.size >= 5 && "wrong-code" in codes)
        for (code in codes + setOf("nothing-to-share", "bad-signature", "bad-shaders")) assertFalse(code, messageOf(Failure(code)).startsWith("Erreur interne"))
    }
}

class CatalogTest {
    private val catalog: Catalog =
        json.decodeFromString(File(repository, "third_party/manifests/catalog.json").readText())

    @Test
    fun `downloads are pinned`() {
        for (entry in catalog.components) {
            assertTrue(entry.id, entry.url.startsWith("https://"))
            assertTrue(entry.id, Regex("[0-9a-f]{64}").matches(entry.sha256))
            assertTrue(entry.id, entry.bytes > 0 && entry.license.isNotEmpty())
            assertTrue(entry.id, entry.kind in componentKinds)
        }
        assertEquals(catalog.components.size, catalog.components.distinctBy { it.id }.size)
    }

    @Test
    fun `components come from approved publishers`() {
        for (entry in catalog.components) {
            for (url in entry.urls) assertTrue(url, publishers.any { url.startsWith(it) })
        }
    }

    private val publishers = Regex("\"(https://[^\"]+/)\"")
        .findAll(File(repository, "tools/build_api.py").readText().substringAfter("PUBLISHERS = (").substringBefore("\n)"))
        .map { it.groupValues[1] }.toList()

    @Test
    fun `a newer choice of DirectEC replaces what came from the catalogue only`() {
        val entry = CatalogEntry("dxvk-2", "dxvk", "DXVK", "https://example.com/d.wcp", "0".repeat(64), 1, "Zlib", "", true)
        val catalog = Catalog(1, 1, listOf(entry, entry.copy(id = "dxvk-3", required = false), entry.copy(id = "driver", kind = "gpu-driver", gpu = "Mali")))
        val old = Component("dxvk-1", "dxvk", "1")
        val renewals = { installed: List<Component> -> catalog.renewals(installed, "Adreno (TM) 840").map { it.id } }
        assertEquals(listOf("dxvk-2"), renewals(listOf(old)))
        assertEquals(emptyList<String>(), renewals(listOf(old, old.copy(id = "dxvk-2"))))
        assertEquals(emptyList<String>(), renewals(listOf(old.copy(imported = true))))
        assertEquals(emptyList<String>(), renewals(emptyList()))
    }

    @Test
    fun `an older component of DirectEC leaves once the new one is there`() = runBlocking {
        val entry = CatalogEntry(
            "dxvk-2-direct-ec-v2", "dxvk", "DXVK 2 Direct'EC-v2", "https://example.com/d.wcp", "0".repeat(64), 1, "Zlib", "", true,
            replaces = listOf("dxvk-directec1", "dxvk-directec2"), renames = mapOf("dxvk-directec2" to "f".repeat(64)),
        )
        assertEquals("DXVK 2 Direct'EC-v2", entry.label)
        assertEquals("dxvk-3", entry.copy(id = "dxvk-3", name = "DXVK 3 beta").label)
        val catalog = Catalog(1, 1, listOf(entry))
        val failed = Component("dxvk-directec1", "dxvk", "1", imported = true)
        val same = Component("dxvk-directec2", "dxvk", "2", sha256 = "f".repeat(64))
        val new = Component(entry.id, "dxvk", entry.name)
        val other = Component("dxvk-directec1", "fex", "1")
        assertEquals(listOf(entry), catalog.renewals(listOf(failed), "Adreno (TM) 840"))
        assertEquals(emptyList<Any>(), catalog.arrived(listOf(failed, other)))
        assertEquals(listOf(entry), catalog.arrived(listOf(failed, new)))
        assertEquals(listOf(same to entry), catalog.renamed(listOf(failed, same)))
        assertEquals(emptyList<Any>(), catalog.renamed(listOf(failed, same.copy(sha256 = "a"), same.copy(kind = "fex"))))
        assertEquals(emptyList<Any>(), catalog.renamed(listOf(same, new)))

        val library = Library(File.createTempFile("games", ".json").apply { delete(); deleteOnExit() })
        val game = Game("a", "A", "/a", "a.exe", "1", JsonObject(emptyMap()), is32Bit = false)
        val set = { id: String -> JsonObject(mapOf("dxvk" to JsonPrimitive(id), "fex" to JsonPrimitive("dxvk-directec1"))) }
        library.save(game.copy(player = set(failed.id)))
        library.save(game.copy(id = "b", player = set("dxvk-3")))
        library.save(game.copy(id = "c"))
        library.save(game.copy(id = "d", player = set(same.id)))
        library.replace(entry)
        val players = library.games.value.associate { it.id to it.player }
        assertEquals(mapOf("a" to set(new.id), "b" to set("dxvk-3"), "c" to JsonObject(emptyMap()), "d" to set(new.id)), players)
    }

    @Test
    fun `components are never shown by the name of their folder`() {
        assertEquals("Proton-11.0-3_Direct'EC-v4", readableVersion("wine", "proton-11.0-3-directec4"))
        assertEquals("FEX 2612-Direct'EC-v2", readableVersion("fex", "fex-2612-directec2"))
        assertEquals("DXVK 3.2.1 Direct'EC-v2", readableVersion("dxvk", "dxvk-3.2.1-directec2"))
        assertEquals("DXVK 2.7.1 GPLAsync", readableVersion("dxvk", "2.7.1-gplasync"))
        assertEquals("DXVK 3.2.1-1 GPLAsync (ARM64EC)", readableVersion("dxvk", "3.2.1-1-gplasync-arm64ec"))
        assertEquals("VKD3D-Proton 3.0b", readableVersion("vkd3d", "3.0b"))
        assertEquals("VKD3D-Proton 3.2 (ARM64EC)", readableVersion("vkd3d", "vkd3d-proton-3.2-arm64ec"))
        assertEquals("FEX 20260103", readableVersion("fex", "fex-20260103"))
        assertEquals("Turnip Gen8 V41 Patched", readableVersion("gpu-driver", "Turnip_Gen8_V41_Patched"))
        assertEquals("WN-Turnip 1.19 P Axxx", readableVersion("gpu-driver", "WN-Turnip-1.19-p_Axxx"))
        assertEquals("Turnip driver for A8xx", readableVersion("gpu-driver", "Turnip driver for A8xx"))
        assertEquals("my-libraries", readableVersion("windows-modules", "my-libraries"))
        for (nothing in listOf("", "-", "_-_")) assertEquals("DXVK", readableVersion("dxvk", nothing))
        val known = catalog.components.first { it.kind == "gpu-driver" }
        assertEquals(known.name, catalog.titleOf(Component(known.id, known.kind, known.id)))
        for (entry in catalog.components.filter { it.replaces.isNotEmpty() }) assertEquals(entry.name, entry.label)
    }

    @Test
    fun `each build of DXVK and VKD3D-Proton tells what it is`() {
        val builds = catalog.components.filter { it.kind == "dxvk" || it.kind == "vkd3d" }
        for (entry in builds) assertEquals(entry.id, entry.traits.size, buildTraits(entry.traits).size)
        assertTrue(builds.all { it.traits.isNotEmpty() })
        val async = builds.first { "gplasync" in it.id }
        assertEquals("GPLAsync · Timeline Semaphore", describeTraits(async.traits))
        assertTrue(BuildTrait.entries.all { it.explanation.startsWith("${it.label} : ") })
        assertEquals(null, describeTraits(listOf("something newer")))
    }

    @Test
    fun `everything a game needs is offered, or asked to the player`() {
        val driver = CatalogEntry(
            "turnip", "gpu-driver", "Turnip", "https://example.com/t.zip", "0".repeat(64), 1, "MIT", "", true, "adreno",
        )
        val some = Catalog(1, 1, listOf(driver, driver.copy(id = "dxvk-9", kind = "dxvk", name = "DXVK 9", gpu = null)))
        val adreno = some.needs(emptySet(), "Adreno (TM) 840")
        assertEquals(listOf("wine", "fex", "dxvk", "vkd3d", "gpu-driver"), adreno.map { it.kind })
        assertEquals(listOf("dxvk-9", "turnip"), adreno.mapNotNull { it.entry?.id })
        assertEquals("Windows (Proton)", adreno.first().name)
        assertEquals(listOf("gpu-driver"), adreno.filterNot { it.isVital }.map { it.kind })
        val mono = Catalog(1, 1, listOf(driver.copy(id = "mono-9", kind = "mono", gpu = null)))
        assertFalse(mono.needs(setOf("wine", "fex", "dxvk", "vkd3d"), "Mali-G925").single().isVital)
        assertTrue(driver.copy(gpu = "Mali|Adreno (TM) 8").suits("Adreno (TM) 840"))
        assertFalse(driver.copy(gpu = "Adreno (TM) 6|Adreno (TM) 7").suits("Adreno (TM) 840"))
        assertEquals(4, some.needs(emptySet(), "Mali-G925").size)
        assertEquals(listOf("fex"), some.needs(setOf("wine", "dxvk", "vkd3d", "gpu-driver"), "Adreno (TM) 840").map { it.kind })
    }
}

class SettingsTest {
    @Test
    fun `settings exist in the core`() {
        val source = File(repository, "directec-core/auto-profiler/src/settings.rs").readText()
        val keys = engineSettings.flatMap { it.settings }.flatMap { it.keys } + "power_mode"
        for (key in keys) assertTrue(key, "pub $key:" in source)
        assertEquals(emptySet<String>(), keys intersect setOf("frame_gen", "bcn_mode", "force_ssbs"))
    }

    @Test
    fun `variables survive a round trip`() {
        val formats = engineSettings.flatMap { it.settings }.filterIsInstance<Setting.Variables>().associate { it.keys.single() to it.format }
        val any = formats.getValue("env")
        val lines = linesOf("FEX_TSO=1\n\n  A = b=c \nEMPTY=", any)
        assertEquals(mapOf("FEX_TSO" to "1", "A" to "b=c", "EMPTY" to ""), lines)
        assertEquals(lines, variablesOf(jsonOf(lines!!)))
        for (wrong in listOf("", " \n", "nothing", "=x", "A B=1", "A=1\nnothing")) assertNull(wrong, linesOf(wrong, any))
        val libraries = formats.getValue("dll_overrides")
        assertEquals(mapOf("d3d9" to "n,b", "dinput8.dll" to "native"), linesOf("d3d9=n,b\ndinput8.dll=native", libraries))
        assertNull(linesOf("d3d9=yes", libraries))
        for (format in formats.values) assertEquals(format.example, 1, linesOf(format.example, format)?.size)
    }

    @Test
    fun `a custom translation keeps only what differs from its preset`() {
        val presets = mapOf(
            "stable" to TranslationTuning(mapOf("FEX_TSOENABLED" to "1"), mapOf("BOX64_DYNAREC_BIGBLOCK" to "1")),
            "extreme" to TranslationTuning(mapOf("FEX_TSOENABLED" to "0"), emptyMap()),
        )
        val options = Translator.entries.flatMap { it.options }.associateBy { it.variable }
        val order = options.getValue("FEX_TSOENABLED")
        val size = options.getValue("FEX_MAXINST")
        fun after(settings: JsonObject, changes: Map<String, JsonElement?>) =
            JsonObject((settings + changes).mapNotNull { (key, value) -> value?.let { key to it } }.toMap())
        var settings = after(JsonObject(mapOf("translation_preset" to JsonPrimitive("extreme"))), emptyMap())
        settings = after(settings, presetChange(settings, "custom"))
        fun custom() = CustomTranslation(settings, presets)
        assertEquals("extreme", custom().base)
        assertEquals("0", custom().value(order))
        assertEquals("5000", custom().value(size))
        settings = after(settings, custom().with(order, "1"))
        settings = after(settings, custom().with(size, "750"))
        assertEquals(mapOf("FEX_TSOENABLED" to "1", "FEX_MAXINST" to "750"), custom().variables)
        settings = after(settings, custom().with(order, "0"))
        assertFalse(custom().isChanged(order))
        settings = after(settings, custom().withOthers(Translator.Fex, mapOf("FEX_O0" to "1", "BOX64_LOG" to "1")))
        settings = after(settings, custom().withOthers(Translator.Box64, mapOf("BOX64_LOG" to "1")))
        assertEquals(mapOf("FEX_O0" to "1"), custom().others(Translator.Fex))
        assertEquals(2, custom().changesOf(Translator.Fex))
        settings = after(settings, custom().without(Translator.Fex))
        assertEquals(mapOf("BOX64_LOG" to "1"), custom().variables)
        settings = after(settings, custom().without(Translator.Box64))
        assertFalse("translation_env" in settings)
    }

    @Test
    fun `every option of a translator has a possible default`() {
        val options = Translator.entries.flatMap { translator -> translator.options.onEach { assertTrue(it.variable, it.variable.startsWith(translator.prefix)) } }
        assertEquals(options.size, options.map { it.variable }.toSet().size)
        for (option in options) {
            val isPossible = when {
                option.range != null -> option.default.toInt() in option.range
                option.isSwitch -> option.default in setOf("0", "1")
                else -> option.values.any { it.first == option.default }
            }
            assertTrue(option.variable, isPossible)
        }
    }

    @Test
    fun `the translator of a game is the one the core uses`() {
        val game = Game("a", "A", "/a", "a.exe", "00", JsonObject(emptyMap()), is32Bit = true)
        val box64 = JsonObject(mapOf("translator32" to JsonPrimitive("box64"), "translator64" to JsonPrimitive("auto")))
        assertEquals(Translator.Box64, translatorOf(game, box64, setOf("fex", "wowbox64")))
        assertEquals(Translator.Fex, translatorOf(game, box64, setOf("fex")))
        assertEquals(Translator.Fex, translatorOf(game.copy(is32Bit = false), box64, setOf("fex", "wowbox64", "box64ec")))
        assertEquals(Translator.Box64, translatorOf(game.copy(is32Bit = false), box64, setOf("box64ec")))
    }

    @Test
    fun `remedies have the type of the setting`() {
        assertEquals(JsonPrimitive(true), valueOf("true"))
        assertEquals(JsonPrimitive(2048), valueOf("2048"))
        assertEquals(JsonPrimitive("compatible"), valueOf("compatible"))
    }
}

class NamesTest {
    @Test
    fun `executables get a readable name`() {
        assertEquals("Devil May Cry 4 Special Edition", readableName("DevilMayCry4SpecialEdition.exe"))
        assertEquals("Hollow Knight", readableName("bin/hollow_knight.exe").replace("knight", "Knight"))
        assertEquals("Game", readableName("Game-Win64-Shipping.exe"))
        assertEquals("RE 2", readableName("RE2.exe").replace("RE2", "RE 2"))
        assertEquals("Jeu", readableName(".exe"))
    }

    @Test
    fun `identifiers are accepted by the core`() {
        val id = gameId("Pokémon : Édition Spéciale — très très très très longue", "0123456789abcdef")
        assertTrue(id, Regex("[a-z0-9-]{1,64}").matches(id))
        assertTrue(id, id.endsWith("-01234567"))
        assertEquals("89abcdef", gameId("原神", "89abcdef01"))
    }

    @Test
    fun `folders of the storage have a path`() {
        assertEquals("/storage/emulated/0/Jeux/DMC4", pathOfDocument("primary:Jeux/DMC4"))
        assertEquals("/storage/emulated/0", pathOfDocument("primary:"))
        assertEquals("/storage/1A2B-3C4D/Jeux", pathOfDocument("1A2B-3C4D:Jeux"))
        assertNull(pathOfDocument("msd:42"))
        assertNull(pathOfDocument("nothing"))
    }

    @Test
    fun `names cannot leave their folder`() {
        assertTrue(isPlainName("data.pak"))
        for (name in listOf("", ".", "..", "a/b", "a\u0000")) assertFalse(name, isPlainName(name))
    }
}

class LibraryTest {
    @get:Rule
    val folder = TemporaryFolder()

    @Test
    fun `a new component is known to be used`() {
        val game = game("game")
        val with = { key: String, value: String -> game.copy(player = JsonObject(mapOf(key to JsonPrimitive(value)))) }
        val games = listOf(game, with("dlss", "off"), with("dlss", "fsr4"), with("dxvk", "dxvk-3.2.1"))
        assertEquals(listOf(games[2]), usersOf(Component("optiscaler-0.9.5", "upscaler", "0.9.5"), games, emptyList()))
        assertEquals(listOf(games[3]), usersOf(Component("dxvk-3.2.1", "dxvk", "3.2.1"), games, emptyList()))
    }

    private fun game(id: String, lastPlayed: Long = 0) = Game(
        id = id, name = id, folder = "/games/$id", executable = "$id.exe", fingerprint = "f-$id",
        inspection = JsonObject(emptyMap()), is32Bit = true, lastPlayed = lastPlayed,
    )

    @Test
    fun `games are found again, last played first`() = runBlocking {
        val file = File(folder.root, "library.json")
        val library = Library(file)
        library.save(game("b"))
        library.save(game("a"))
        library.save(game("c", lastPlayed = 5))
        library.update("a") { it.copy(playedSeconds = 60) }
        assertEquals(listOf("c", "a", "b"), Library(file).games.value.map(Game::id))
        assertEquals(60, Library(file).games.value[1].playedSeconds)
        library.remove("c")
        assertEquals(listOf("a", "b"), Library(file).games.value.map(Game::id))
    }
}

class DownloadTest {
    @get:Rule
    val folder = TemporaryFolder()
    private val content = ByteArray(700_000) { (it * 31).toByte() }

    private fun <T> withServer(cuts: Int = 0, ranges: MutableList<String?> = mutableListOf(), action: (String) -> T): T {
        var left = cuts
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/file") { exchange ->
            val range = exchange.requestHeaders.getFirst("Range")
            ranges += range
            val start = range?.removePrefix("bytes=")?.removeSuffix("-")?.toInt() ?: 0
            exchange.sendResponseHeaders(if (range == null) 200 else 206, (content.size - start).toLong())
            val end = if (left-- > 0) start + 300_000 else content.size
            try {
                exchange.responseBody.write(content, start, end - start)
                exchange.close()
            } catch (_: IOException) {
            }
        }
        server.start()
        return try {
            action("http://127.0.0.1:${server.address.port}/file")
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun `a file is downloaded with its progress`() = withServer { url ->
        val target = File(folder.root, "x/file")
        val steps = mutableListOf<Long>()
        runBlocking { download(url, target, steps::add) }
        assertArrayEquals(content, target.readBytes())
        assertEquals(content.size.toLong(), steps.last())
        assertEquals(steps.sorted(), steps)
    }

    @Test
    fun `an interrupted download goes on`() {
        val ranges = mutableListOf<String?>()
        withServer(cuts = 1, ranges) { url ->
            val target = File(folder.root, "file")
            assertThrows(IOException::class.java) { runBlocking { download(url, target) {} } }
            assertFalse(target.exists())
            runBlocking { download(url, target) {} }
            assertArrayEquals(content, target.readBytes())
        }
        assertNull(ranges[0])
        assertTrue("$ranges", ranges[1]!!.startsWith("bytes="))
    }

    @Test
    fun `the publisher answers when our copy does not`() = withServer { url ->
        val missing = url.replace("file", "none")
        val target = File(folder.root, "file")
        runBlocking { download(listOf(missing, url), target) {} }
        assertArrayEquals(content, target.readBytes())
        val other = File(folder.root, "other")
        assertThrows(IOException::class.java) { runBlocking { download(listOf(missing, missing), other) {} } }
        assertFalse(other.exists())
    }

    @Test
    fun `a missing file is an error`() {
        withServer { url ->
            val target = File(folder.root, "file")
            assertThrows(IOException::class.java) { runBlocking { download(url.replace("file", "none"), target) {} } }
            assertFalse(target.exists())
        }
    }

    @Test
    fun `the load of a program is its share of the whole processor`() {
        val meter = LoadMeter(processors = 8)
        assertTrue(meter.update(1_000, mapOf(1 to 500L, 2 to 0L)).isEmpty())
        assertEquals(mapOf(1 to 25.0, 2 to 0.0), meter.update(2_000, mapOf(1 to 2_500L, 2 to 0L, 3 to 90L)))
        assertEquals(mapOf(3 to 0.0), meter.update(3_000, mapOf(3 to 90L)))
    }

    @Test
    fun `programs are sorted by what they take`() {
        val tasks = listOf(
            Task(1, "b.exe", threads = 1, memory = 10, swapped = 90, cpuMs = 0, nice = 10),
            Task(2, "A.exe", threads = 1, memory = 50, cpuMs = 0, nice = -8),
            Task(3, "c.exe", threads = 1, memory = 20, cpuMs = 0),
        )
        fun order(order: TaskOrder) = order.sort(tasks, mapOf(3 to 60.0, 1 to 5.0)).map { it.id }
        assertEquals(listOf(3, 1, 2), order(TaskOrder.Processor))
        assertEquals(listOf(1, 2, 3), order(TaskOrder.Memory))
        assertEquals(listOf(2, 3, 1), order(TaskOrder.Priority))
        assertEquals(listOf(2, 1, 3), order(TaskOrder.Name))
        assertEquals(listOf(TaskPriority.High, TaskPriority.Normal, TaskPriority.Low), listOf(-8, 0, 10).map(TaskPriority::of))
    }
}
