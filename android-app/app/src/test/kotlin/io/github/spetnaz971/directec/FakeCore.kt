// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import io.github.spetnaz971.directec.core.Backend
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.data.identifierOf
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

fun epicSession(refresh: String) =
    """{"account":"Otter","id":"a1","access":"a-very-secret-access","refresh":"$refresh","ends":1,"refresh_ends":2}"""

class FakeCore(val parts: MutableList<JsonObject> = mutableListOf()) : Backend {
    val calls: MutableList<String> = CopyOnWriteArrayList()

    val cancelled = mutableListOf<String>()

    var picture: File? = null
    var installed = """{"folder":"/prefixes/otter/drive_c","executables":[]}"""
    var steam = """{"is_installed":false,"apps":[]}"""
    var epicGames = "[]"
    var epicInstalled = "[]"
    val epicSizes = mutableMapOf<String, Long>()

    var sizing: () -> Unit = {}

    var listing: () -> Unit = {}

    var renewal: String? = null
    var achievements = "null"

    var steamSpeed: String? = null

    val signInSteps = ArrayDeque<String>()
    var steamGames = "[]"

    var download: (JsonObject) -> String? = { null }
    var progress = "null"

    val refusals = mutableMapOf<String, String>()
    var hasNewSaves = false

    @Volatile
    var owning: () -> Unit = {}
    val installers = java.util.concurrent.CopyOnWriteArrayList<String>()
    val forgotten = java.util.concurrent.CopyOnWriteArrayList<JsonObject>()
    var caches = 1_350_000_000L
    val saves = mutableListOf<JsonElement>()

    var shaders = Triple(0, 0, 0)

    val packs = mutableMapOf<String, Int>()
    val received = mutableMapOf<String, String>()

    fun save(minutes: Long, reason: String): JsonElement {
        val time = 1_890_000_000_000 + minutes * 60_000
        val copy = parse("""{"id":$time,"reason":"$reason","files":3,"bytes":2400000,"modified":$time}""")
        saves.add(0, copy)
        return copy
    }

    override fun init(files: String, nativeLibs: String): String = """{"ok":null}"""

    var keys: String? = null

    var isHealthy = false
    val treated = mutableListOf<JsonElement>()
    val verdicts = mutableListOf<String>()

    var others: String? = null
    var fit = "same"

    override fun call(method: String, request: String): String {
        val body = json.parseToJsonElement(request).jsonObject
        if (method == "steam/games") owning()
        if (method == "steam/forget") forgotten += body
        if (method == "steam/install") installers += body.getValue("session").jsonObject.getValue("account").jsonPrimitive.content
        if (method == "steam/install" || method == "steam/client" || method == "epic/install") {
            val refusal = synchronized(this) {
                calls += method
                refusals[method]
            }
            return when (val code = refusal ?: download(body)) {
                null -> if (method != "epic/install") """{"ok":null}""" else """{"ok":${epicInstall(body.getValue("game"), body.getValue("root").jsonPrimitive.content)}}"""
                else -> """{"error":{"code":"$code","detail":""}}"""
            }
        }
        if (method == "epic/size") sizing()
        if (method == "epic/games") listing()
        if (method == "epic/size" && method !in refusals && body.getValue("game").jsonObject["app"]?.jsonPrimitive?.content !in epicSizes) {
            synchronized(this) { calls += method }
            return """{"error":{"code":"epic-refused","detail":""}}"""
        }
        return call(method, body)
    }

    private fun epicInstall(game: JsonElement, root: String): String {
        val folder = "$root/${game.jsonObject["folder"]?.jsonPrimitive?.content}"
        return """{"game":$game,"version":"2","executable":"Game.exe","arguments":"-window","folder":${JsonPrimitive(folder)},"bytes":7500000000}"""
    }

    @Synchronized
    private fun call(method: String, body: JsonObject): String {
        calls += method
        if (method == "jobs/cancel") cancelled += body.getValue("job").jsonPrimitive.content
        refusals[method]?.let { return """{"error":{"code":"$it","detail":""}}""" }
        val answer = answer(method, body)
            ?: return """{"error":{"code":"unknown-method","detail":"$method"}}"""
        return buildJsonObject { put("ok", answer) }.toString()
    }

    private fun answer(method: String, body: JsonObject): JsonElement? = when (method) {
        "components/list" -> JsonArray(parts.toList())
        "modules/list" -> parse(File("../../third_party/manifests/windows-modules.json").readText()).jsonObject["modules"]
        "translation/presets" -> parse(
            """[{"preset":"extreme","tuning":{"fex":{"FEX_TSOENABLED":"0"},"box64":{"BOX64_DYNAREC_BIGBLOCK":"3"}}},
                {"preset":"performance","tuning":{"fex":{"FEX_TSOENABLED":"1"},"box64":{}}},
                {"preset":"stable","tuning":{"fex":{"FEX_TSOENABLED":"1","FEX_DISKCACHE":"1"},"box64":{"BOX64_DYNAREC_BIGBLOCK":"1"}}},
                {"preset":"compatible","tuning":{"fex":{"FEX_MULTIBLOCK":"0"},"box64":{}}}]""",
        )
        "components/install" -> {
            val label = body["label"]?.takeIf { it is JsonPrimitive && it.isString }?.jsonPrimitive?.content
            component(label ?: "runtimelibs-1.0-direct-ec", if (label == null) "runtime-libs" else "dxvk").also { parts += it }
        }
        "session/components" -> {
            val settings = body.getValue("settings").jsonObject
            val chosen = parts.groupBy { it.getValue("kind").jsonPrimitive.content }.mapNotNull { (kind, all) ->
                val id = (settings[kind.replace('-', '_')] as? JsonPrimitive)?.content.orEmpty()
                if (id.isEmpty()) all.first() else all.find { it.getValue("id").jsonPrimitive.content == id }
            }
            JsonArray(chosen)
        }
        "components/rename" -> {
            val label = body.getValue("label").jsonPrimitive.content
            parts.removeAll { it["id"] == body["id"] }
            JsonObject(component(identifierOf(label), body.getValue("kind").jsonPrimitive.content) + ("version" to JsonPrimitive(label)))
                .also { parts += it }
        }
        "components/remove" -> parts.removeAll { it.jsonObject["id"] == body["id"] }.let { JsonNull }
        "jobs/cancel", "games/forget", "games/clear-cache" -> JsonPrimitive(null as String?)
        "jobs/progress" -> parse(progress)
        "hardware/probe" -> parse(
            """{"page_size":4096,"cpu_features":["asimd"],"gpu":"Adreno (TM) 840","vulkan":"1.4.295","bc_textures":true,"driver":"Qualcomm Technologies Inc. Adreno Vulkan Driver 0.842.44",
                "direct3d":[{"version":"10","works":true,"level":"10_1","missing":[]},{"version":"11","works":true,"level":"11_1","missing":[]},
                {"version":"12","works":true,"level":"11_1","missing":["sparseResidencyAliased","shaderResourceResidency","shaderResourceMinLod"]},
                {"version":"12.2","works":false,"level":"","missing":["sparseResidencyAliased","fragmentShaderPixelInterlock"]}]}""",
        )
        "storage/usage" -> parse(
            """{"components":2140000000,"environments":31200000000,"saves":48000000,"caches":$caches}""",
        )
        "doctor/consult" -> consultation(body["symptom"] as? JsonPrimitive)
        "doctor/treat" -> {
            val key = body.getValue("treatment").jsonPrimitive.content
            treated += parse(
                """{"id":${treated.size + 1},"title":"Plantage du jeu","treatment":${JsonPrimitive(key)},
                    "label":"${if (key == "set-aside") "" else "Traduction « Compatible »"}","is_tried":true,
                    "files":${if (key == "set-aside") """["dxgi.dll"]""" else "[]"}}""",
            )
            parse(if (key == "set-aside") "{}" else """{"translation_preset":"compatible"}""")
        }
        "doctor/restore" -> {
            treated.removeAll { it.jsonObject["id"] == body["id"] }
            parse("""{"translation_preset":null}""")
        }
        "doctor/conclude" -> {
            verdicts += body.getValue("has_worked").jsonPrimitive.content
            treated.replaceAll { JsonObject(it.jsonObject + ("has_worked" to body.getValue("has_worked"))) }
            JsonNull
        }
        "storage/clear-caches" -> {
            caches = 0
            JsonNull
        }
        "games/find" -> parse(
            """[{"path":"DevilMayCry4SpecialEdition.exe","bytes":28311552,"is_tool":false},
                {"path":"_CommonRedist/vcredist_x86.exe","bytes":6500000,"is_tool":true}]""",
        )
        "games/installed" -> parse(installed)
        "games/inspect" -> parse(
            """{"is_32bit":true,"main_api":"d3d11","impossible_anti_cheats":[],
                "game":{"fingerprint":"0123456789abcdef"}}""",
        )
        "games/artwork" -> parse(
            """{"name":null,"steam_app":null,"picture":${picture?.let { JsonPrimitive(it.path) }},"has_icon":false}""",
        )
        "steam/status" -> parse(steam)
        "epic/sign-in" -> parse("""{"session":${epicSession("refresh-one")}}""")
        "epic/renew" -> parse("""{"session":$renewal}""").also { renewal = null }
        "epic/games" -> parse(epicGames)
        "epic/size" -> parse("""{"bytes":${epicSizes.getValue(body.getValue("game").jsonObject.getValue("app").jsonPrimitive.content)}}""")
        "epic/installed" -> parse(epicInstalled)
        "epic/sign-out", "epic/remove" -> JsonNull
        "steam/sign-in" -> {
            val isPassword = body.getValue("way").jsonPrimitive.content == "password"
            parse(if (isPassword) """{"address":null,"code":null,"guards":$GUARDS,"interval":1}""" else """{"address":"$ADDRESS","code":$CODE,"guards":[],"interval":1}""")
        }
        "steam/sign-in-state" -> parse(signInSteps.removeFirstOrNull() ?: """{"address":"$ADDRESS","code":$CODE,"is_seen":false}""")
        "steam/sign-in-code", "steam/sign-in-end", "steam/remove", "steam/hand-over", "steam/forget" -> JsonNull
        "steam/games" -> parse(steamGames)
        "steam/speed" -> JsonNull.also { steamSpeed = body["speed"]?.jsonPrimitive?.content }
        "steam/achievements" -> parse(achievements)
        "saves/list" -> JsonArray(saves.toList())
        "saves/keep" -> if (hasNewSaves) save(4_000, "session").also { hasNewSaves = false } else JsonNull
        "saves/restore" -> save(5_000, "before-restore").let { JsonNull }
        "saves/forget" -> saves.clear().let { JsonNull }
        "shaders/status" -> shaders()
        "shaders/keys" -> {
            keys = body.getValue("text").jsonPrimitive.content
            parse("{\"revision\":1}")
        }
        "shaders/offer" -> if (others != null) parse("{\"pipelines\":0,\"missing\":[],\"others\":[$others]}") else buildJsonObject {
            put("pipelines", packs.values.sum())
            put("fit", fit)
            put(
                "missing",
                JsonArray(
                    (packs.keys - received.keys).map { parse("{\"path\":\"packs/$it.foz\",\"sha256\":\"$it\",\"bytes\":4}") },
                ),
            )
        }
        "shaders/receive" -> {
            for (name in packs.keys - received.keys) {
                received[name] = File(body.getValue("folder").jsonPrimitive.content, "$name.foz").readText()
                shaders = shaders.copy(second = shaders.second + packs.getValue(name))
            }
            shaders()
        }
        "shaders/export" -> {
            File(body.getValue("archive").jsonPrimitive.content).writeText("shaders")
            parse("{\"pipelines\":${shaders.first},\"confirmed\":0,\"bytes\":7}")
        }
        "shaders/delete" -> {
            shaders = Triple(0, 0, 0)
            JsonNull
        }
        "games/usage" -> parse("""{"prefix":734003200,"cache":52428800}""")
        "games/resolve" -> resolve(body.getValue("game").jsonObject, body.getValue("player").jsonObject)
        else -> null
    }

    private fun consultation(symptom: JsonPrimitive?): JsonElement {
        val crash = """{"id":"crash","origin":"dxvk","severity":"fatal","certainty":"sure","title":"Plantage du jeu",
            "advice":"Cause exacte non identifiée. Applique les solutions une par une, dans l'ordre proposé.",
            "evidence":["wine: Unhandled page fault on read access to 0000 at address 7B01 (thread 0024), starting debugger..."],"opens":null,
            "treatments":[{"key":"translation_preset=\"compatible\"","label":"Traduction « Compatible »","changes":{},"component":null,"module":null,"files":[],"has_worked":true},
                {"key":"dxvk=dxvk-2.7.1-arm64ec","label":"","changes":{},"component":{"kind":"dxvk","id":"dxvk-2.7.1-arm64ec"},"module":null,"files":[],"has_worked":false},
                {"key":"set-aside","label":"","changes":{},"component":null,"module":null,"files":["dxgi.dll"],"has_worked":false}]}"""
        val isIll = symptom?.isString == true || !isHealthy
        return parse("""{"has_log":true,"is_healthy":$isHealthy,"causes":[${if (isIll) crash else ""}],"treatments":${JsonArray(treated.reversed())}}""")
    }

    private fun shaders(): JsonElement {
        val (recorded, shared, compiled) = shaders
        return parse(
            """{"app":"exe-0123","stacks":[{"name":"dxvk-3.2.1","manifest":"exe-0123/0123/dxvk-3.2.1.json","summary":
                {"recorded":$recorded,"shared":$shared,"compiled":$compiled,"refused":0,"bytes":${recorded * 2_900},
                "last":{"used":1000,"ready":937}},
                "profile":{"family":"adreno-8xx","driver":"turnip-26.3.3"}}]}""",
        )
    }

    private fun resolve(game: JsonObject, player: JsonObject): JsonElement {
        val needed = (game["needed_modules"] as? JsonArray).orEmpty()
        val modules = JsonObject(needed.associate { it.jsonPrimitive.content to JsonPrimitive(true) } + player["modules"]?.jsonObject.orEmpty())
        val chosen = parse(
            """{"power_mode":"balanced","fps_cap":0,"width":1280,"height":720,"exclusive_screen":true,"vram_limit_mb":8192,
                "ubwc":"auto","bcn_mode":"auto","shader_delivery":true,"shader_cache_mb":512,"async_cache":false,"use_wined3d":false,"translation_preset":"stable",
                "translator32":"fex","translator64":"auto","force_ssbs":"auto","translation_base":"stable","translation_env":{},"gpu_driver":"",
                "wine":"","dxvk":"","vkd3d":"","d7vk":"","fex":"","wowbox64":"","box64ec":"","audio":"auto",
                "audio_buffer_ms":0,"language":"","arguments":"","env":{},"dll_overrides":{},"direct_debug":false,
                "steam_safe_mode":false,"steam_cloud":true,"steam_offline":false}""",
        ).jsonObject
        val reasons = listOf(
            "vram_limit_mb" to "Mémoire abondante : 8 Go annoncés au jeu",
            "translation_preset" to "MT Framework synchronise ses threads finement : ordre mémoire x86 conservé",
        )
        val decisions = reasons.filter { it.first !in player }.map { (key, reason) ->
            buildJsonObject {
                put("key", key)
                put("value", chosen.getValue(key))
                put("reason", reason)
                put("by_player", false)
            }
        }
        return buildJsonObject {
            put("settings", JsonObject(chosen + player + ("modules" to modules)))
            put("decisions", JsonArray(decisions))
        }
    }

    companion object {
        private const val ADDRESS = "https://s.team/q/1/1234567890"
        private const val GUARDS = """[{"kind":"email","detail":"example.com"},{"kind":"approval","detail":""}]"""

        private val CODE = JsonArray(
            List(33) { y -> JsonPrimitive(String(CharArray(33) { x -> if (isDark(x, y)) '1' else '0' })) },
        )

        private fun isDark(x: Int, y: Int): Boolean {
            for ((left, top) in listOf(0 to 0, 26 to 0, 0 to 26)) {
                val (a, b) = x - left to y - top
                if (a in -1..7 && b in -1..7) {
                    return a in 0..6 && b in 0..6 && (a == 0 || a == 6 || b == 0 || b == 6 || (a in 2..4 && b in 2..4))
                }
            }
            return (x * 7 + y * 13 + x * y) % 5 < 2
        }

        fun parse(text: String): JsonElement = json.parseToJsonElement(text)

        fun component(id: String, kind: String, vararg traits: String): JsonObject = buildJsonObject {
            put("id", id)
            put("kind", kind)
            put("version", id)
            put("unpacked_bytes", 12_900_000)
            put("traits", JsonArray(traits.map(::JsonPrimitive)))
        }

        fun ready() = FakeCore(
            mutableListOf(
                component("runtimelibs-1.0-direct-ec", "runtime-libs"),
                component("proton-11.0-3-arm64ec", "wine"),
                component("fex-2612", "fex"),
                component("dxvk-3.2.1", "dxvk", "gpl", "timeline-semaphore"),
                component("vkd3d-proton-3.2", "vkd3d", "timeline-semaphore"),
                component("turnip-27.0.0-20261220", "gpu-driver"),
                component("wine-mono-10.4.1", "mono"),
            ),
        )
    }
}
