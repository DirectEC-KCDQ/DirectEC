// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import android.system.OsConstants
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

/** What the Rust core sends and receives. Names are those of its JSON. */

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
    /** Two kinds may use the same name. */
    val key: String get() = "$kind/$id"
}

@Serializable
data class Executable(
    val path: String,
    val bytes: Long,
    @SerialName("is_tool") val isTool: Boolean,
)

@Serializable
data class Inspection(
    /** Kept as is, to be sent back when settings are resolved. */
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
    /** Name and version of the graphics driver of the system. */
    val driver: String = "",
    val direct3d: List<DirectX> = emptyList(),
)

/** What a version of DirectX does with the graphics driver of the system. */
@Serializable
data class DirectX(
    val version: String,
    /** Whether its games can start. */
    val works: Boolean,
    /** Highest feature level given to a game. */
    val level: String,
    /** What the driver lacks for that version to start, or to be complete. */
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
data class Progress(val stage: String, val bytes: Long)

@Serializable
data class Usage(val prefix: Long, val cache: Long)

/** Sizes of the folders of DirectEC. */
@Serializable
data class StorageUsage(
    val components: Long,
    /** Windows and what is installed in it, as the games of Steam. */
    val environments: Long,
    val saves: Long,
    val caches: Long,
)

/** What the files of a game say about it. */
@Serializable
data class Artwork(
    val name: String? = null,
    @SerialName("steam_app") val steamApp: Int? = null,
    /** Path of a picture that suits a cover. */
    val picture: String? = null,
    @SerialName("has_icon") val hasIcon: Boolean = false,
)

@Serializable
data class SteamStatus(
    @SerialName("is_installed") val isInstalled: Boolean,
    /** Path of the client. */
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
    /** State of the saves, as Steam knew it last. */
    val cloud: String = "unknown",
    /** Null when there is none, or when Steam did not receive them yet. */
    val achievements: AchievementProgress? = null,
)

/** The Epic Games launcher and its games. */
@Serializable
data class EpicStatus(
    @SerialName("is_installed") val isInstalled: Boolean,
    /** Path of the launcher. */
    val program: String? = null,
    val apps: List<EpicApp> = emptyList(),
)

@Serializable
data class EpicApp(
    /** What the launcher calls it. */
    val id: String,
    val name: String,
    val folder: String,
    /** The same folder, for Windows. */
    @SerialName("windows_folder") val windowsFolder: String,
    /** From the folder. */
    val executable: String,
    @SerialName("is_installed") val isInstalled: Boolean,
    val bytes: Long = 0,
)

@Serializable
data class AchievementProgress(val unlocked: Int, val total: Int)

@Serializable
data class Achievement(
    val id: String,
    val name: String,
    val description: String = "",
    /** Its subject is a secret until it is obtained. */
    @SerialName("is_hidden") val isHidden: Boolean = false,
    @SerialName("is_unlocked") val isUnlocked: Boolean = false,
    /** Seconds since 1970, 0 if unknown. */
    @SerialName("unlocked_at") val unlockedAt: Long = 0,
)

@Serializable
data class Achievements(
    /** When Steam wrote them, in milliseconds since 1970. */
    val changed: Long = 0,
    val achievements: List<Achievement> = emptyList(),
)

/** A copy of the saves of a game. Dates are in milliseconds since 1970. */
@Serializable
data class SaveCopy(
    /** Also when it was made. */
    val id: Long,
    val reason: String,
    val files: Int,
    val bytes: Long,
    val modified: Long,
)

/** The shaders of a game, for each program that translates Direct3D. */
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
    /** Where the shared library describes what it has, from its root. */
    val manifest: String,
    val summary: ShaderSummary,
    val profile: ShaderProfile? = null,
)

/** The generation of a graphics processor, as "adreno-8xx", and its driver, as "turnip-26.3.3". */
@Serializable
data class ShaderProfile(val family: String, val driver: String)

@Serializable
data class ShaderSummary(
    /** Met by this player. */
    val recorded: Int = 0,
    /** Only met by others. */
    val shared: Int = 0,
    /** Ready for the graphics driver of this phone. */
    val compiled: Int = 0,
    val refused: Int = 0,
    val bytes: Long = 0,
    val last: ShaderScore = ShaderScore(),
)

/** How many shaders of the last session were ready before it started. */
@Serializable
data class ShaderScore(val used: Int = 0, val ready: Int = 0) {
    /** Rounded down: 100 means all of them. Null before the first session. */
    val percent: Int?
        get() = if (used > 0) (ready * 100L / used).toInt() else null
}

@Serializable
data class ShaderOffer(
    val pipelines: Int,
    val missing: List<ShaderPack>,
    /** "same" as this phone, or "close": the same chips or the same driver. */
    val fit: String? = null,
    /** When nothing suits this phone: those the library has something for. */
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
    /** Version of the system: its graphics driver changes with it. */
    val build: String = "",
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
    /** The game wants movements instead of positions. */
    @SerialName("is_locked") val isLocked: Boolean = false,
    /** Name of a CSS cursor, or none. */
    val cursor: String? = null,
    /** What a program just copied. */
    val text: String? = null,
    /** Shaders prepared so far. */
    val done: Int = 0,
    val total: Int = 0,
)

@Serializable
data class Exit(val code: Int? = null, val signal: Int? = null) {
    /** Those two come from DirectEC, when the player leaves, or from Android. */
    val isCrash: Boolean get() = signal != null && signal != OsConstants.SIGTERM && signal != OsConstants.SIGKILL
}

@Serializable
data class Smoothness(
    val fps: Double = 0.0,
    @SerialName("one_percent_low") val onePercentLow: Double = 0.0,
    @SerialName("worst_ms") val worstMs: Double = 0.0,
)

/** What Direct Debug understood of the log. Texts are ready to be shown. */
@Serializable
data class Finding(
    val id: String,
    val severity: String,
    val title: String,
    val advice: String,
    val action: Remedy? = null,
    val occurrences: Int = 1,
)

/** What Direct'Doctor found. */
@Serializable
data class Consultation(
    /** The last session was one of this game. */
    @SerialName("has_log") val hasLog: Boolean,
    @SerialName("is_healthy") val isHealthy: Boolean,
    val causes: List<Cause>,
    /** Those given to this game, the last one first. */
    val treatments: List<AppliedTreatment>,
)

/** Texts are in French, for `trCore`. */
@Serializable
data class Cause(
    val id: String,
    /** Whose fault it is: directec, wine, dxvk, vkd3d, translator, driver, game, phone or unknown. */
    val origin: String,
    val severity: String,
    /** sure, likely or possible. */
    val certainty: String,
    val title: String,
    val advice: String,
    val evidence: List<String> = emptyList(),
    /** The screen where the player can do something: storage or components. */
    val opens: String? = null,
    /** The most likely to work first. */
    val treatments: List<Treatment> = emptyList(),
)

@Serializable
data class Treatment(
    val key: String,
    val label: String = "",
    val component: TreatmentPart? = null,
    /** Identifier of a [WindowsModule]. */
    val module: String? = null,
    /** Files of the game it sets aside. */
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
    /** Null until it is known. */
    @SerialName("has_worked") val hasWorked: Boolean? = null,
    /** The game was started since. */
    @SerialName("is_tried") val isTried: Boolean = false,
    val files: List<String> = emptyList(),
)

/** Libraries of Microsoft a game can use instead of those of Wine. */
@Serializable
data class WindowsModule(
    val id: String,
    val name: String,
    /** When it helps. */
    val note: String,
    /** Entries of the catalogue. */
    val packages: List<String>,
    /** Beginnings of the `redistributables` of a game report. */
    val detect: List<String>,
) {
    /** 32-bit games have no use for the other half, nor the other way round. */
    fun packagesFor(is32Bit: Boolean): List<String> = packages.filterNot { it.endsWith(if (is32Bit) "-x64" else "-x86") }
}

/** `type` is install-redistributable, change-setting, change-driver or free-storage. */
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

/** A program of the session. */
@Serializable
data class Task(
    /** Given by Android, not by Windows. */
    val id: Int,
    val name: String,
    /** Part of Windows rather than of the game. */
    @SerialName("is_system") val isSystem: Boolean = false,
    @SerialName("can_end") val canEnd: Boolean = true,
    val threads: Int,
    val memory: Long,
    /** Bytes that Android compressed or moved. */
    val swapped: Long = 0,
    /** Processor time since its start, in milliseconds. */
    @SerialName("cpu_ms") val cpuMs: Long,
    /** From -20, the first served, to 19. */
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

/** [module] is null for code made in memory. [offset] is in hexadecimal. */
@Serializable
data class TaskFrame(val module: String? = null, val offset: String)

/** The function that runs comes first. */
@Serializable
data class TaskStack(val frames: List<TaskFrame>, val used: Long)
