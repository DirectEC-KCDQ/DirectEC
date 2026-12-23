// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import io.github.spetnaz971.directec.core.Backend
import io.github.spetnaz971.directec.core.json
import java.io.File
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** Answers like the core of a Redmagic 11 Pro would. */
class FakeCore(val parts: MutableList<JsonObject> = mutableListOf()) : Backend {
    val calls = mutableListOf<String>()

    /** What the folder of any game holds. */
    var picture: File? = null
    var steam = """{"is_installed":false,"apps":[]}"""
    var epic = """{"is_installed":false,"apps":[]}"""
    var achievements = "null"

    /** The last one asked for. */
    var steamSpeed: String? = null
    var hasNewSaves = false
    var caches = 1_350_000_000L
    val saves = mutableListOf<JsonElement>()

    /** Recorded by the player, only met by others, compiled. */
    var shaders = Triple(0, 0, 0)

    /** Shaders of the packs of the shared library, by their SHA-256. */
    val packs = mutableMapOf<String, Int>()
    val received = mutableMapOf<String, String>()

    /** Minutes after a fixed day. */
    fun save(minutes: Long, reason: String): JsonElement {
        val time = 1_890_000_000_000 + minutes * 60_000
        val copy = parse("""{"id":$time,"reason":"$reason","files":3,"bytes":2400000,"modified":$time}""")
        saves.add(0, copy)
        return copy
    }

    override fun init(files: String, nativeLibs: String): String = """{"ok":null}"""

    /** The list of keys it was given. */
    var keys: String? = null

    /** What the doctor says of the last session, what it did, and what the player answered. */
    var isHealthy = false
    val treated = mutableListOf<JsonElement>()
    val verdicts = mutableListOf<String>()

    /** A profile the library has shaders for, when it has none for this phone. */
    var others: String? = null
    var fit = "same"

    @Synchronized
    override fun call(method: String, request: String): String {
        calls += method
        val body = json.parseToJsonElement(request).jsonObject
        val answer = answer(method, body)
            ?: return """{"error":{"code":"unknown-method","detail":"$method"}}"""
        return buildJsonObject { put("ok", answer) }.toString()
    }

    private fun answer(method: String, body: JsonObject): JsonElement? = when (method) {
        "components/list" -> JsonArray(parts.toList())
        "modules/list" -> parse(File("../../third_party/manifests/windows-modules.json").readText()).jsonObject["modules"]
        "components/install" -> {
            val label = body["label"]?.takeIf { it is JsonPrimitive && it.isString }?.jsonPrimitive?.content
            component(label ?: "runtime-libs-1", if (label == null) "runtime-libs" else "dxvk").also { parts += it }
        }
        // As the real one without a choice: a version of the catalogue comes before an imported one.
        "session/components" -> {
            val settings = body.getValue("session").jsonObject.getValue("settings").jsonObject
            val chosen = parts.groupBy { it.getValue("kind").jsonPrimitive.content }.mapNotNull { (kind, all) ->
                val id = (settings[kind.replace('-', '_')] as? JsonPrimitive)?.content.orEmpty()
                if (id.isEmpty()) all.first() else all.find { it.getValue("id").jsonPrimitive.content == id }
            }
            JsonArray(chosen)
        }
        "components/remove" -> parts.removeAll { it.jsonObject["id"] == body["id"] }.let { JsonNull }
        "jobs/progress", "jobs/cancel", "games/forget", "games/clear-cache" -> JsonPrimitive(null as String?)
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
                """{"id":${treated.size + 1},"title":"Le jeu a planté","treatment":${JsonPrimitive(key)},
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
        "games/inspect" -> parse(
            """{"is_32bit":true,"main_api":"d3d11","impossible_anti_cheats":[],
                "game":{"fingerprint":"0123456789abcdef"}}""",
        )
        "games/artwork" -> parse(
            """{"name":null,"steam_app":null,"picture":${picture?.let { JsonPrimitive(it.path) }},"has_icon":false}""",
        )
        "steam/status" -> parse(steam)
        "epic/status" -> parse(epic)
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

    /** Of a game that fell in a library added by a mod. */
    private fun consultation(symptom: JsonPrimitive?): JsonElement {
        val crash = """{"id":"crash","origin":"dxvk","severity":"fatal","certainty":"sure","title":"Le jeu a planté",
            "advice":"La cause exacte n'est pas écrite dans le journal. DirectEC essaie une correction à la fois, de la plus probable à la plus lourde.",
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
                {"recorded":$recorded,"shared":$shared,"compiled":$compiled,"refused":0,"bytes":${recorded * 2_900}},
                "profile":{"family":"adreno-8xx","driver":"turnip-26.3.3"}}]}""",
        )
    }

    private fun resolve(game: JsonObject, player: JsonObject): JsonElement {
        val needed = (game["needed_modules"] as? JsonArray).orEmpty()
        val modules = JsonObject(needed.associate { it.jsonPrimitive.content to JsonPrimitive(true) } + player["modules"]?.jsonObject.orEmpty())
        val chosen = parse(
            """{"power_mode":"balanced","fps_cap":0,"width":0,"height":0,"render_scale":100,"vram_limit_mb":8192,
                "ubwc":"auto","bcn_mode":"auto","shader_delivery":true,"async_cache":false,"use_wined3d":false,"translation_preset":"stable",
                "translator32":"fex","translator64":"auto","force_ssbs":"auto","translation_env":{},"gpu_driver":"",
                "wine":"","dxvk":"","vkd3d":"","d7vk":"","fex":"","wowbox64":"","box64ec":"","audio":"auto",
                "audio_buffer_ms":0,"language":"","arguments":"","env":{},"dll_overrides":{},"direct_debug":false}""",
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
        fun parse(text: String): JsonElement = json.parseToJsonElement(text)

        fun component(id: String, kind: String): JsonObject = buildJsonObject {
            put("id", id)
            put("kind", kind)
            put("version", id)
            put("unpacked_bytes", 12_900_000)
        }

        /** Everything needed to play. */
        fun ready() = FakeCore(
            mutableListOf(
                component("runtime-libs-1", "runtime-libs"),
                component("proton-11.0-3-arm64ec", "wine"),
                component("fex-2612", "fex"),
                component("dxvk-3.2.1", "dxvk"),
                component("vkd3d-proton-3.2", "vkd3d"),
                component("turnip-27.0.0-20261220", "gpu-driver"),
                component("wine-mono-10.4.1", "mono"),
            ),
        )
    }
}
