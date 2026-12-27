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

class CoreException(val failure: Failure) : Exception("${failure.code}: ${failure.detail}")

val json = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
}

@Serializable
private data class Answer(val ok: JsonElement = JsonNull, val error: Failure? = null)

fun readAnswer(text: String): JsonElement {
    val answer = json.decodeFromString<Answer>(text)
    answer.error?.let { throw CoreException(it) }
    return answer.ok
}

interface Backend {
    fun init(files: String, nativeLibs: String): String

    fun call(method: String, request: String): String
}

object NativeBackend : Backend {
    override fun init(files: String, nativeLibs: String): String = NativeCore.init(files, nativeLibs)

    override fun call(method: String, request: String): String = NativeCore.call(method, request)
}

data class Visit(
    val session: SessionRequest,
    val folder: String,
    val executable: String,
    val is32Bit: Boolean,
    val inspection: JsonObject,
    val offered: Map<String, List<String>>,
    val symptom: String?,
)

@Serializable
private data class EpicAnswer(val session: EpicSession? = null)

@Serializable
private data class EpicWeight(val bytes: Long)

class Core(context: Context, private val backend: Backend = NativeBackend) {
    private val files = context.filesDir.path
    private val nativeLibs = context.applicationInfo.nativeLibraryDir

    @Volatile
    private var isOpen = false

    fun open() {
        if (isOpen) return
        readAnswer(backend.init(files, nativeLibs))
        isOpen = true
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

    suspend fun translationPresets(): Map<String, TranslationTuning> =
        ask<List<TranslationPreset>>("translation/presets").associate { it.preset to it.tuning }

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

    suspend fun rename(component: Component, label: String, sha256: String): Component =
        ask("components/rename") {
            put("kind", component.kind)
            put("id", component.id)
            put("label", label)
            put("sha256", sha256)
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

    suspend fun installed(prefix: String): Installed = ask("games/installed") { put("prefix", prefix) }

    suspend fun inspect(executable: String): Inspection = ask("games/inspect") { put("path", executable) }

    suspend fun resolve(game: JsonObject, hardware: Hardware, player: JsonObject): Resolved = ask("games/resolve") {
        put("game", game)
        put("hardware", json.encodeToJsonElement(Hardware.serializer(), hardware))
        put("player", player)
    }

    suspend fun artwork(folder: String, executable: String, icon: String): Artwork = ask("games/artwork") {
        put("folder", folder)
        put("executable", executable)
        put("icon", icon)
    }

    suspend fun steam(): SteamStatus = ask("steam/status")

    suspend fun setSteamSpeed(speed: SteamSpeed) {
        request("steam/speed", buildJsonObject { put("speed", json.encodeToJsonElement(SteamSpeed.serializer(), speed)) })
    }

    suspend fun signInToSteam(): SignInStep = ask("steam/sign-in") { put("way", "application") }

    suspend fun signInToSteam(account: String, password: String): SignInStep = ask("steam/sign-in") {
        put("way", "password")
        put("account", account)
        put("password", password)
    }

    suspend fun confirmSteam(kind: String, code: String) {
        request(
            "steam/sign-in-code",
            buildJsonObject {
                put("kind", kind)
                put("code", code)
            },
        )
    }

    suspend fun steamSignIn(): SignInStep = ask("steam/sign-in-state")

    suspend fun endSteamSignIn() {
        request("steam/sign-in-end", buildJsonObject {})
    }

    suspend fun steamGames(session: StoreSession, language: Language): List<SteamGame> = ask("steam/games") {
        account(session, language)
    }

    suspend fun handOverSteam(session: StoreSession, language: Language) {
        request("steam/hand-over", buildJsonObject { account(session, language) })
    }

    suspend fun forgetSteam(account: String, token: String? = null, isPlaying: Boolean = true) {
        val request = buildJsonObject {
            put("account", account)
            if (token != null || !isPlaying) {
                put("token", token)
                put("is_playing", isPlaying)
            }
        }
        request("steam/forget", request)
    }

    suspend fun installSteamGame(
        job: String, session: StoreSession, game: SteamGame, language: Language, speed: SteamSpeed, isRepair: Boolean, disk: String?,
    ) {
        request(
            "steam/install",
            buildJsonObject {
                put("job", job)
                account(session, language)
                put("game", json.encodeToJsonElement(SteamGame.serializer(), game))
                put("speed", json.encodeToJsonElement(SteamSpeed.serializer(), speed))
                put("is_repair", isRepair)
                disk?.let { put("disk", it) }
            },
        )
    }

    suspend fun removeSteamGame(id: Int, folder: String) {
        request(
            "steam/remove",
            buildJsonObject {
                put("id", id)
                put("folder", folder)
            },
        )
    }

    suspend fun installSteamClient(job: String) {
        request("steam/client", buildJsonObject { put("job", job) })
    }

    suspend fun bigPicture(): BigPicturePages = ask("big-picture/status")

    suspend fun downloadBigPicture(job: String) {
        request("big-picture/download", buildJsonObject { put("job", job) })
    }

    suspend fun openBigPicture(machine: Machine, session: StoreSession?, country: String, back: String): BigPictureOpening =
        ask("big-picture/open") {
            put("machine", json.encodeToJsonElement(Machine.serializer(), machine))
            session?.let { put("session", json.encodeToJsonElement(StoreSession.serializer(), it)) }
            put("country", country)
            put("back", back)
        }

    fun fileOfBigPicture(address: String): PageFile? {
        val answer = readAnswer(backend.call("big-picture/place", buildJsonObject { put("address", address) }.toString()))
        return if (answer is JsonNull) null else json.decodeFromJsonElement(PageFile.serializer(), answer)
    }

    suspend fun hearBigPicture(messages: List<String>) {
        withContext(Dispatchers.IO) { readAnswer(backend.call("big-picture/receive", messages.joinToString(",", "[", "]"))) }
    }

    suspend fun nextOfBigPicture(): PageNews = ask("big-picture/next")

    suspend fun tellBigPicture(news: PhoneNews) {
        request("big-picture/tell", json.encodeToJsonElement(PhoneNews.serializer(), news).jsonObject)
    }

    suspend fun holdInBigPicture(slot: Int, buttons: Int, axes: List<Int>) {
        request(
            "big-picture/hold",
            buildJsonObject {
                put("slot", slot)
                put("buttons", buttons)
                put("axes", json.encodeToJsonElement(axes))
            },
        )
    }

    suspend fun tellOfShop(id: Int, name: String, values: JsonArray) {
        request(
            "big-picture/view",
            buildJsonObject {
                put("id", id)
                put("name", name)
                put("values", values)
            },
        )
    }

    suspend fun followInBigPicture(address: String) {
        request("big-picture/follow", buildJsonObject { put("address", address) })
    }

    suspend fun cookiesOfBigPicture(): List<PageCookie> = ask("big-picture/cookies")

    suspend fun restBigPicture(isResting: Boolean) {
        request("big-picture/rest", buildJsonObject { put("is_resting", isResting) })
    }

    suspend fun hurryBigPicture() {
        request("big-picture/hurry", buildJsonObject {})
    }

    suspend fun closeBigPicture() {
        request("big-picture/close", buildJsonObject {})
    }

    suspend fun signInToEpic(code: String): EpicSession =
        ask<EpicAnswer>("epic/sign-in") { put("code", code) }.session ?: throw CoreException(Failure("store-changed"))

    suspend fun renewEpic(session: EpicSession): EpicSession? = ask<EpicAnswer>("epic/renew") { epic(session) }.session

    suspend fun signOutOfEpic(session: EpicSession) {
        request("epic/sign-out", buildJsonObject { epic(session) })
    }

    suspend fun epicGames(session: EpicSession, language: Language): List<EpicProduct> = ask("epic/games") {
        epic(session)
        put("language", language.code)
    }

    suspend fun epicSize(session: EpicSession, game: EpicProduct): Long = ask<EpicWeight>("epic/size") {
        epic(session)
        put("game", json.encodeToJsonElement(EpicProduct.serializer(), game))
    }.bytes

    suspend fun installedEpicGames(roots: List<String>): List<EpicInstall> = ask("epic/installed") {
        put("roots", JsonArray(roots.map(::JsonPrimitive)))
    }

    suspend fun installEpicGame(
        job: String, session: EpicSession, game: EpicProduct, root: String, speed: SteamSpeed, isRepair: Boolean,
    ): EpicInstall = ask("epic/install") {
        put("job", job)
        epic(session)
        put("game", json.encodeToJsonElement(EpicProduct.serializer(), game))
        put("root", root)
        put("speed", json.encodeToJsonElement(SteamSpeed.serializer(), speed))
        put("is_repair", isRepair)
    }

    suspend fun removeEpicGame(root: String, app: String, folder: String) {
        request(
            "epic/remove",
            buildJsonObject {
                put("root", root)
                put("app", app)
                put("folder", folder)
            },
        )
    }

    private fun JsonObjectBuilder.epic(session: EpicSession) {
        put("session", json.encodeToJsonElement(EpicSession.serializer(), session))
    }

    private fun JsonObjectBuilder.account(session: StoreSession, language: Language) {
        put("session", json.encodeToJsonElement(StoreSession.serializer(), session))
        put("language", steamLanguages(language).first())
    }

    suspend fun achievements(app: Int, language: Language, after: Long? = null): Achievements? = ask("steam/achievements") {
        put("app", app)
        put("languages", JsonArray(steamLanguages(language).map(::JsonPrimitive)))
        put("after", after)
    }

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

    suspend fun clearCaches() {
        request("storage/clear-caches", buildJsonObject {})
    }

    suspend fun probe(): Probe = ask("hardware/probe")

    suspend fun componentsOf(session: SessionRequest): List<Component> = json.decodeFromJsonElement(
        serializer(), request("session/components", json.encodeToJsonElement(SessionRequest.serializer(), session).jsonObject),
    )

    suspend fun shaders(session: SessionRequest): ShaderStatus = ask("shaders/status") { session(session) }

    suspend fun shaderOffer(session: SessionRequest, stack: String, manifest: String): ShaderOffer = ask("shaders/offer") {
        session(session)
        put("stack", stack)
        put("manifest", manifest)
    }

    suspend fun trustShaderKeys(list: String) {
        request("shaders/keys", buildJsonObject { put("text", list) })
    }

    suspend fun receiveShaders(session: SessionRequest, stack: String, manifest: String, folder: String): ShaderStatus =
        ask("shaders/receive") {
            session(session)
            put("stack", stack)
            put("manifest", manifest)
            put("folder", folder)
        }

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

    suspend fun consult(visit: Visit): Consultation = ask("doctor/consult") { visit(visit) }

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
        put("inspection", visit.inspection)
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
