// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import android.system.OsConstants
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject

@Serializable
data class Failure(val code: String, val detail: String = "")

@Serializable
data class Component(
    val id: String,
    val kind: String,
    val version: String,
    val description: String = "",
    val sha256: String = "",
    val imported: Boolean = false,
    @SerialName("unpacked_bytes") val unpackedBytes: Long = 0,
) {
    val key: String get() = "$kind/$id"
}

@Serializable
data class Executable(
    val path: String,
    val bytes: Long,
    @SerialName("is_tool") val isTool: Boolean,
)

@Serializable
data class Installed(val folder: String, val executables: List<Executable>)

@Serializable
data class Inspection(
    val game: JsonObject,
    @SerialName("is_32bit") val is32Bit: Boolean,
    @SerialName("main_api") val mainApi: String? = null,
    @SerialName("impossible_anti_cheats") val impossibleAntiCheats: List<String> = emptyList(),
)

@Serializable
data class Decision(
    val key: String,
    val value: JsonElement,
    val reason: String,
    @SerialName("by_player") val byPlayer: Boolean,
)

@Serializable
data class Resolved(val settings: JsonObject, val decisions: List<Decision>)

@Serializable
data class Probe(
    @SerialName("page_size") val pageSize: Int,
    @SerialName("cpu_features") val cpuFeatures: List<String>,
    val gpu: String,
    val vulkan: String,
    @SerialName("bc_textures") val bcTextures: Boolean,
    val driver: String = "",
    val direct3d: List<DirectX> = emptyList(),
)

@Serializable
data class DirectX(
    val version: String,
    val works: Boolean,
    val level: String,
    val missing: List<String> = emptyList(),
)

@Serializable
data class Hardware(
    val soc: String,
    val gpu: String,
    @SerialName("ram_mb") val ramMb: Int,
    @SerialName("android_api") val androidApi: Int,
    @SerialName("page_size") val pageSize: Int,
    @SerialName("refresh_hz") val refreshHz: Double,
    @SerialName("display_width") val displayWidth: Int,
    @SerialName("display_height") val displayHeight: Int,
    val hdr: Boolean,
    @SerialName("bc_textures") val bcTextures: Boolean,
    @SerialName("cpu_features") val cpuFeatures: List<String>,
)

@Serializable
data class Progress(
    val stage: String,
    val bytes: Long,
    val total: Long = 0,
    val received: Long = 0,
    val written: Long = 0,
    val size: Long = 0,
)

@Serializable
data class Usage(val prefix: Long, val cache: Long)

@Serializable
data class StorageUsage(
    val components: Long,
    val environments: Long,
    val saves: Long,
    val caches: Long,
)

@Serializable
data class Artwork(
    val name: String? = null,
    @SerialName("steam_app") val steamApp: Int? = null,
    val picture: String? = null,
    @SerialName("has_icon") val hasIcon: Boolean = false,
)

@Serializable
data class StoreSession(val account: String, val token: String) {
    override fun toString() = "StoreSession"
}

@Serializable
data class SignInGuard(
    val kind: String,
    val detail: String = "",
)

@Serializable
data class SignInStep(
    val address: String? = null,
    val code: List<String>? = null,
    val guards: List<SignInGuard> = emptyList(),
    val interval: Long = 0,
    @SerialName("is_seen") val isSeen: Boolean = false,
    val session: StoreSession? = null,
)

@Serializable
data class SteamGame(
    val id: Int,
    val name: String,
    @SerialName("is_shared") val isShared: Boolean = false,
    val folder: String = "",
    val build: Long = 0,
    val bought: Long = 0,
    val cover: String? = null,
    val banner: String? = null,
    val depots: JsonArray = JsonArray(emptyList()),
    val bytes: Long = 0,
    @SerialName("safe_mode") val safeMode: String? = null,
)

@Serializable
data class SteamStatus(
    @SerialName("is_installed") val isInstalled: Boolean,
    @SerialName("is_complete") val isComplete: Boolean = true,
    val program: String? = null,
    val apps: List<SteamEntry> = emptyList(),
)

@Serializable
data class SteamEntry(val app: SteamApp, val picture: String? = null)

@Serializable
data class SteamApp(
    val id: Int,
    val name: String,
    val folder: String,
    @SerialName("is_installed") val isInstalled: Boolean,
    val bytes: Long = 0,
    @SerialName("bytes_to_download") val bytesToDownload: Long = 0,
    @SerialName("bytes_downloaded") val bytesDownloaded: Long = 0,
    val cloud: String = "unknown",
    val build: Long = 0,
    val achievements: AchievementProgress? = null,
)

@Serializable
data class EpicStatus(
    @SerialName("is_installed") val isInstalled: Boolean,
    val program: String? = null,
    val apps: List<EpicApp> = emptyList(),
)

@Serializable
data class EpicApp(
    val id: String,
    val name: String,
    val folder: String,
    @SerialName("windows_folder") val windowsFolder: String,
    val executable: String,
    @SerialName("is_installed") val isInstalled: Boolean,
    val bytes: Long = 0,
)

@Serializable
data class EpicSession(
    val account: String,
    val id: String,
    val access: String,
    val refresh: String,
    val ends: Long,
    @SerialName("refresh_ends") val refreshEnds: Long,
) {
    override fun toString() = "EpicSession"
}

@Serializable
data class EpicProduct(
    val app: String,
    val namespace: String,
    val item: String,
    val name: String,
    val version: String,
    val folder: String,
    val cover: String? = null,
    val banner: String? = null,
    @SerialName("is_offline") val isOffline: Boolean = false,
    @SerialName("wants_proof") val wantsProof: Boolean = false,
    @SerialName("other_launcher") val otherLauncher: String? = null,
    val extensions: JsonArray = JsonArray(emptyList()),
)

@Serializable
data class EpicInstall(
    val game: EpicProduct,
    val version: String,
    val executable: String,
    val arguments: String = "",
    val folder: String,
    val bytes: Long = 0,
)

@Serializable
data class EpicStart(val game: EpicProduct, val arguments: String, val language: String)

@Serializable
data class AchievementProgress(val unlocked: Int, val total: Int)

@Serializable
data class Achievement(
    val id: String,
    val name: String,
    val description: String = "",
    @SerialName("is_hidden") val isHidden: Boolean = false,
    @SerialName("is_unlocked") val isUnlocked: Boolean = false,
    @SerialName("unlocked_at") val unlockedAt: Long = 0,
)

@Serializable
data class Achievements(
    val changed: Long = 0,
    val achievements: List<Achievement> = emptyList(),
)

@Serializable
data class SaveCopy(
    val id: Long,
    val reason: String,
    val files: Int,
    val bytes: Long,
    val modified: Long,
)

@Serializable
data class ShaderStatus(val stacks: List<ShaderStack> = emptyList()) {
    val total: ShaderSummary
        get() = stacks.map { it.summary }.fold(ShaderSummary()) { a, b ->
            ShaderSummary(
                a.recorded + b.recorded, a.shared + b.shared, a.compiled + b.compiled, a.refused + b.refused, a.bytes + b.bytes,
                ShaderScore(a.last.used + b.last.used, a.last.ready + b.last.ready),
            )
        }
}

@Serializable
data class ShaderStack(
    val name: String,
    val manifest: String,
    val summary: ShaderSummary,
    val profile: ShaderProfile? = null,
)

@Serializable
data class ShaderProfile(val family: String, val driver: String)

@Serializable
data class ShaderSummary(
    val recorded: Int = 0,
    val shared: Int = 0,
    val compiled: Int = 0,
    val refused: Int = 0,
    val bytes: Long = 0,
    val last: ShaderScore = ShaderScore(),
)

@Serializable
data class ShaderScore(val used: Int = 0, val ready: Int = 0) {
    val percent: Int?
        get() = if (used > 0) (ready * 100L / used).toInt() else null
}

@Serializable
data class ShaderOffer(
    val pipelines: Int,
    val missing: List<ShaderPack>,
    val fit: String? = null,
    val others: List<ShaderProfile> = emptyList(),
)

@Serializable
data class ShaderPack(val path: String, val sha256: String, val bytes: Long)

@Serializable
data class ShaderExport(val pipelines: Int, val confirmed: Int, val bytes: Long)

@Serializable
data class SessionRequest(
    val target: JsonObject,
    val settings: JsonObject,
    val prefix: String,
    val fingerprint: String,
    val gpu: String,
    val build: String = "",
    val epic: EpicStart? = null,
)

@Serializable
data class SessionEvent(
    val type: String,
    val phase: String? = null,
    val error: Failure? = null,
    val exit: Exit? = null,
    val slot: Int = 0,
    val low: Int = 0,
    val high: Int = 0,
    @SerialName("is_locked") val isLocked: Boolean = false,
    val cursor: String? = null,
    val text: String? = null,
    val done: Int = 0,
    val total: Int = 0,
    val here: Long = 0,
    val cloud: Long = 0,
)

@Serializable
data class Exit(val code: Int? = null, val signal: Int? = null) {
    val isCrash: Boolean get() = signal != null && signal != OsConstants.SIGTERM && signal != OsConstants.SIGKILL
}

@Serializable
data class Smoothness(
    val fps: Double = 0.0,
    @SerialName("one_percent_low") val onePercentLow: Double = 0.0,
    @SerialName("worst_ms") val worstMs: Double = 0.0,
)

@Serializable
data class Finding(
    val id: String,
    val severity: String,
    val title: String,
    val advice: String,
    val action: Remedy? = null,
    val occurrences: Int = 1,
)

@Serializable
data class Consultation(
    @SerialName("has_log") val hasLog: Boolean,
    @SerialName("is_healthy") val isHealthy: Boolean,
    val causes: List<Cause>,
    val treatments: List<AppliedTreatment>,
)

@Serializable
data class Cause(
    val id: String,
    val origin: String,
    val severity: String,
    val certainty: String,
    val title: String,
    val advice: String,
    val evidence: List<String> = emptyList(),
    val opens: String? = null,
    val treatments: List<Treatment> = emptyList(),
)

@Serializable
data class Treatment(
    val key: String,
    val label: String = "",
    val component: TreatmentPart? = null,
    val module: String? = null,
    val files: List<String> = emptyList(),
    @SerialName("has_worked") val hasWorked: Boolean = false,
)

@Serializable
data class TreatmentPart(val kind: String, val id: String)

@Serializable
data class AppliedTreatment(
    val id: Long,
    val title: String,
    val treatment: String,
    val label: String,
    @SerialName("has_worked") val hasWorked: Boolean? = null,
    @SerialName("is_tried") val isTried: Boolean = false,
    val files: List<String> = emptyList(),
)

@Serializable
data class TranslationTuning(val fex: Map<String, String>, val box64: Map<String, String>)

@Serializable
data class TranslationPreset(val preset: String, val tuning: TranslationTuning)

@Serializable
data class WindowsModule(
    val id: String,
    val category: String,
    val name: String,
    val note: String,
    val packages: List<String>,
    val detect: List<String>,
    val files: List<String> = emptyList(),
) {
    val isIncluded: Boolean get() = packages.isEmpty()

    fun packagesFor(is32Bit: Boolean): List<String> = packages.filterNot { it.endsWith(if (is32Bit) "-x64" else "-x86") }
}

@Serializable
data class Remedy(
    val type: String,
    val name: String? = null,
    val key: String? = null,
    val value: String? = null,
)

@Serializable
data class LogEvent(
    val seq: Long,
    @SerialName("at_ms") val atMs: Long,
    val level: String,
    val source: String,
    val thread: Long? = null,
    val channel: String = "",
    val text: String,
    val repeats: Int = 1,
)

@Serializable
data class SessionLog(val events: List<LogEvent>, val findings: List<Finding>)

@Serializable
data class Task(
    val id: Int,
    val name: String,
    @SerialName("is_system") val isSystem: Boolean = false,
    @SerialName("can_end") val canEnd: Boolean = true,
    val threads: Int,
    val memory: Long,
    val swapped: Long = 0,
    @SerialName("cpu_ms") val cpuMs: Long,
    val nice: Int = 0,
)

@Serializable
enum class TaskActivity {
    @SerialName("running")
    Running,

    @SerialName("waiting")
    Waiting,

    @SerialName("blocked")
    Blocked,

    @SerialName("stopped")
    Stopped,

    @SerialName("ended")
    Ended,
}

@Serializable
data class TaskThread(
    val id: Int,
    val name: String,
    val activity: TaskActivity,
    @SerialName("cpu_ms") val cpuMs: Long,
    val nice: Int = 0,
)

@Serializable
data class TaskFrame(val module: String? = null, val offset: String)

@Serializable
data class TaskStack(val frames: List<TaskFrame>, val used: Long)
