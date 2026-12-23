// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import android.content.Context
import io.github.spetnaz971.directec.data.SteamSpeed
import io.github.spetnaz971.directec.data.TaskPriority
import io.github.spetnaz971.directec.data.steamLanguages
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.serializer

/** A request the core could not fulfil. `failure.code` is translated by `messageOf`. */
class CoreException(val failure: Failure) : Exception("${failure.code}: ${failure.detail}")

val json = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
}

@Serializable
private data class Answer(val ok: JsonElement = JsonNull, val error: Failure? = null)

/** Reads `{"ok": …}` or throws the error of `{"error": …}`. */
fun readAnswer(text: String): JsonElement {
    val answer = json.decodeFromString<Answer>(text)
    answer.error?.let { throw CoreException(it) }
    return answer.ok
}

/** The two entries of the core outside of a session. Tests have their own. */
interface Backend {
    fun init(files: String, nativeLibs: String): String

    fun call(method: String, request: String): String
}

object NativeBackend : Backend {
    override fun init(files: String, nativeLibs: String): String = NativeCore.init(files, nativeLibs)

    override fun call(method: String, request: String): String = NativeCore.call(method, request)
}

/** A game as shown to Direct'Doctor. */
data class Visit(
    val session: SessionRequest,
    val folder: String,
    val executable: String,
    val is32Bit: Boolean,
    /** Identifiers of the catalogue that suit the phone, by kind. */
    val offered: Map<String, List<String>>,
    /** What the player sees, if they said it. */
    val symptom: String?,
)

/** Suspending access to the core. */
class Core(context: Context, private val backend: Backend = NativeBackend) {
    private val files = context.filesDir.path
    private val nativeLibs = context.applicationInfo.nativeLibraryDir

    /** Also needed by the process of the session, before [NativeCore.startSession]. */
    fun open() {
        readAnswer(backend.init(files, nativeLibs))
    }

    suspend fun request(method: String, body: JsonObject): JsonElement = withContext(Dispatchers.IO) {
        open()
        readAnswer(backend.call(method, body.toString()))
    }

    suspend fun <T> ask(serializer: KSerializer<T>, method: String, body: JsonObjectBuilder.() -> Unit = {}): T =
        json.decodeFromJsonElement(serializer, request(method, buildJsonObject(body)))

    private suspend inline fun <reified T> ask(method: String, noinline body: JsonObjectBuilder.() -> Unit = {}): T =
        ask(serializer<T>(), method, body)

    suspend fun components(): List<Component> = ask("components/list")

    suspend fun modules(): List<WindowsModule> = ask("modules/list")

    suspend fun install(job: String, archive: String, sha256: String?, label: String?): Component =
        ask("components/install") {
            put("job", job)
            put("archive", archive)
            put("sha256", sha256)
            put("label", label)
        }

    suspend fun progress(job: String): Progress? = ask("jobs/progress") { put("job", job) }

    suspend fun cancel(job: String) {
        request("jobs/cancel", buildJsonObject { put("job", job) })
    }

    suspend fun remove(component: Component) {
        request(
            "components/remove",
            buildJsonObject {
                put("kind", component.kind)
                put("id", component.id)
            },
        )
    }

    suspend fun executables(folder: String): List<Executable> = ask("games/find") { put("path", folder) }

    suspend fun inspect(executable: String): Inspection = ask("games/inspect") { put("path", executable) }

    suspend fun resolve(game: JsonObject, hardware: Hardware, player: JsonObject): Resolved = ask("games/resolve") {
        put("game", game)
        put("hardware", json.encodeToJsonElement(Hardware.serializer(), hardware))
        put("player", player)
    }

    /** The icon of the program is written to [icon], if it has one. */
    suspend fun artwork(folder: String, executable: String, icon: String): Artwork = ask("games/artwork") {
        put("folder", folder)
        put("executable", executable)
        put("icon", icon)
    }

    suspend fun steam(): SteamStatus = ask("steam/status")

    suspend fun epic(): EpicStatus = ask("epic/status")

    /** Before the client is started: it would write its own settings again. */
    suspend fun setSteamSpeed(speed: SteamSpeed) {
        request("steam/speed", buildJsonObject { put("speed", json.encodeToJsonElement(SteamSpeed.serializer(), speed)) })
    }

    /** Null when Steam wrote nothing since [after]. */
    suspend fun achievements(app: Int, language: Language, after: Long? = null): Achievements? = ask("steam/achievements") {
        put("app", app)
        put("languages", JsonArray(steamLanguages(language).map(::JsonPrimitive)))
        put("after", after)
    }

    // Programs of the session. Their numbers are those of Android.

    suspend fun tasks(): List<Task> = ask("tasks/list")

    suspend fun threads(id: Int): List<TaskThread> = ask("tasks/threads") { put("id", id) }

    suspend fun stack(id: Int, thread: Int): TaskStack = ask("tasks/stack") {
        put("id", id)
        put("thread", thread)
    }

    suspend fun endTask(id: Int) {
        request("tasks/end", buildJsonObject { put("id", id) })
    }

    suspend fun setPriority(id: Int, priority: TaskPriority) {
        request(
            "tasks/priority",
            buildJsonObject {
                put("id", id)
                put("priority", json.encodeToJsonElement(TaskPriority.serializer(), priority))
            },
        )
    }

    suspend fun saves(prefix: String): List<SaveCopy> = ask("saves/list") { put("prefix", prefix) }

    /** Null if nothing changed since the last copy. */
    suspend fun keepSaves(prefix: String, folder: String?): SaveCopy? = ask("saves/keep") {
        put("prefix", prefix)
        put("folder", folder)
    }

    suspend fun restoreSaves(prefix: String, folder: String?, id: Long) {
        request(
            "saves/restore",
            buildJsonObject {
                put("prefix", prefix)
                put("folder", folder)
                put("id", id)
            },
        )
    }

    suspend fun exportSaves(prefix: String, id: Long, archive: String) {
        request(
            "saves/export",
            buildJsonObject {
                put("prefix", prefix)
                put("id", id)
                put("archive", archive)
            },
        )
    }

    suspend fun importSaves(prefix: String, archive: String): SaveCopy = ask("saves/import") {
        put("prefix", prefix)
        put("archive", archive)
    }

    suspend fun forgetSaves(prefix: String) {
        request("saves/forget", buildJsonObject { put("prefix", prefix) })
    }

    suspend fun usage(prefix: String, fingerprint: String): Usage = ask("games/usage") { data(prefix, fingerprint) }

    suspend fun clearCache(prefix: String, fingerprint: String) {
        request("games/clear-cache", buildJsonObject { data(prefix, fingerprint) })
    }

    suspend fun forget(prefix: String, fingerprint: String) {
        request("games/forget", buildJsonObject { data(prefix, fingerprint) })
    }

    suspend fun storage(): StorageUsage = ask("storage/usage")

    /** The caches of all the games. */
    suspend fun clearCaches() {
        request("storage/clear-caches", buildJsonObject {})
    }

    suspend fun probe(): Probe = ask("hardware/probe")

    /** What a launch would use, among what is installed. */
    suspend fun componentsOf(session: SessionRequest): List<Component> = json.decodeFromJsonElement(
        serializer(), request("session/components", json.encodeToJsonElement(SessionRequest.serializer(), session).jsonObject),
    )

    suspend fun shaders(session: SessionRequest): ShaderStatus = ask("shaders/status") { session(session) }

    /** What the shared library has for this phone. The signature of [manifest] is checked. */
    suspend fun shaderOffer(session: SessionRequest, stack: String, manifest: String): ShaderOffer = ask("shaders/offer") {
        session(session)
        put("stack", stack)
        put("manifest", manifest)
    }

    /** Gives the list of the keys to trust, which has a signature of its own. */
    suspend fun trustShaderKeys(list: String) {
        request("shaders/keys", buildJsonObject { put("text", list) })
    }

    /** Takes the packs downloaded to [folder] under the name of their SHA-256. */
    suspend fun receiveShaders(session: SessionRequest, stack: String, manifest: String, folder: String): ShaderStatus =
        ask("shaders/receive") {
            session(session)
            put("stack", stack)
            put("manifest", manifest)
            put("folder", folder)
        }

    /** Writes to [archive] what can be shared; [folder] is only used meanwhile. */
    suspend fun exportShaders(session: SessionRequest, name: String, system: String, folder: String, archive: String): ShaderExport =
        ask("shaders/export") {
            session(session)
            put("name", name)
            put("system", system)
            put("folder", folder)
            put("archive", archive)
        }

    suspend fun deleteShaders(session: SessionRequest) {
        request("shaders/delete", buildJsonObject { session(session) })
    }

    // Direct'Doctor

    suspend fun consult(visit: Visit): Consultation = ask("doctor/consult") { visit(visit) }

    /** The settings of the player to change; null gives the choice back to DirectEC. */
    suspend fun treat(visit: Visit, cause: String, treatment: String, player: JsonObject, now: Long): Map<String, JsonElement?> =
        changes(
            request(
                "doctor/treat",
                buildJsonObject {
                    visit(visit)
                    put("cause", cause)
                    put("treatment", treatment)
                    put("player", player)
                    put("now", now)
                },
            ),
        )

    suspend fun undoTreatment(id: Long, player: JsonObject): Map<String, JsonElement?> = changes(
        request(
            "doctor/restore",
            buildJsonObject {
                put("id", id)
                put("player", player)
            },
        ),
    )

    suspend fun concludeTreatment(id: Long, hasWorked: Boolean, session: SessionRequest) {
        request(
            "doctor/conclude",
            buildJsonObject {
                put("id", id)
                put("has_worked", hasWorked)
                put("gpu", session.gpu)
                put("system", session.build)
            },
        )
    }

    private fun changes(answer: JsonElement): Map<String, JsonElement?> =
        answer.jsonObject.mapValues { (_, value) -> value.takeIf { it !is JsonNull } }

    private fun JsonObjectBuilder.visit(visit: Visit) {
        session(visit.session)
        put("folder", visit.folder)
        put("executable", visit.executable)
        put("is_32bit", visit.is32Bit)
        put("offered", json.encodeToJsonElement(visit.offered))
        put("symptom", visit.symptom)
    }

    private fun JsonObjectBuilder.session(session: SessionRequest) {
        put("session", json.encodeToJsonElement(SessionRequest.serializer(), session))
    }

    private fun JsonObjectBuilder.data(prefix: String, fingerprint: String) {
        put("prefix", prefix)
        put("fingerprint", fingerprint)
    }
}
