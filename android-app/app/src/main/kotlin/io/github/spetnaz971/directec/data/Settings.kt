// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

sealed interface Setting {
    val keys: List<String>
    val label: String
    val help: String

    class Choice(
        override val keys: List<String>,
        override val label: String,
        override val help: String,
        val options: List<Pair<List<JsonPrimitive>, String>>,
        val isAutomatic: Boolean = false,
        private val usual: String? = null,
    ) : Setting {
        fun optionsFor(settings: JsonObject): List<Pair<List<JsonPrimitive>, String>> {
            if (!isAutomatic) return options
            val (automatic, name) = options.first()
            val given = keys.map { settings[it] }
            val value = options.drop(1).find { it.first == given }?.second ?: usual ?: return options
            return listOf(automatic to "$name · $value") + options.drop(1)
        }
    }

    class Toggle(
        key: String,
        override val label: String,
        override val help: String,
        val on: JsonPrimitive = JsonPrimitive(true),
        val off: JsonPrimitive = JsonPrimitive(false),
    ) : Setting {
        override val keys = listOf(key)
    }

    class Component(key: String, val kind: String, override val label: String, override val help: String) : Setting {
        override val keys = listOf(key)
    }

    class Volume(key: String, override val label: String, override val help: String) : Setting {
        override val keys = listOf(key)
    }

    class Text(key: String, override val label: String, override val help: String) : Setting {
        override val keys = listOf(key)
    }

    class Custom(override val label: String) : Setting {
        override val keys = CustomTranslation.KEYS
        override val help = ""
    }

    class Variables(key: String, override val label: String, override val help: String, val format: LineFormat) : Setting {
        override val keys = listOf(key)
    }
}

class LineFormat(val example: String, val rule: String, val isRight: (String, String) -> Boolean)

class SettingGroup(val title: String, val settings: List<Setting>)

private fun choice(key: String, label: String, help: String, vararg options: Pair<Any, String>) = Setting.Choice(
    listOf(key),
    label,
    help,
    options.map { (value, name) -> listOf(primitive(value)) to name },
)

private fun automatic(key: String, label: String, help: String, automatic: Any, vararg options: Pair<Any, String>, usual: String? = null) = Setting.Choice(
    listOf(key),
    label,
    help,
    listOf(listOf(primitive(automatic)) to tr("Automatique")) + options.map { (value, name) -> listOf(primitive(value)) to name },
    isAutomatic = true,
    usual = usual,
)

private fun primitive(value: Any): JsonPrimitive = when (value) {
    is Boolean -> JsonPrimitive(value)
    is Number -> JsonPrimitive(value)
    else -> JsonPrimitive(value.toString())
}

private fun resolution(width: Int, height: Int) =
    listOf(JsonPrimitive(width), JsonPrimitive(height)) to if (width == 0) tr("Écran") else tr("{0} × {1}", width, height)

val powerModes get() = listOf("battery" to tr("Batterie"), "balanced" to tr("Équilibré"), "performance" to tr("Performances"))

val powerEffects get() = mapOf(
    "battery" to tr("Réduit la fréquence de l'écran et l'usage des cœurs les plus puissants."),
    "balanced" to tr("Android répartit le travail."),
    "performance" to tr("Le jeu passe avant les autres applications."),
)

val generatedImages get() = listOf(1 to tr("Désactivé"), 2 to tr("× 2"), 3 to tr("× 3"))

enum class Upscaler(val setting: String, val label: String) {
    Sgsr2("sgsr2", "SGSR 2"),
    Fsr31("fsr31", "FSR 3.1"),
    Fsr4("fsr4", "FSR 4.1.2 Lite"),
    ;

    companion object {
        fun named(setting: String?): Upscaler? = entries.firstOrNull { it.setting == setting }
    }
}

const val MOST_WITHOUT_NPU = 2

enum class FramePreset(val setting: String, val flow: Int) {
    Eco("eco", 20),
    Balanced("balanced", 60),
    Sharp("sharp", 80),
    ;

    fun upscalerFor(gpu: String): Upscaler = when (this) {
        Eco -> if ("xclipse" in gpu.lowercase()) Upscaler.Fsr31 else Upscaler.Sgsr2
        Balanced -> Upscaler.Fsr31
        Sharp -> Upscaler.Fsr4
    }
}

@Serializable
data class UpscalerState(val choice: String, val model: String, val direct3d: Int)

val framePresets get() = listOf(
    FramePreset.Eco to tr("Éco"),
    FramePreset.Balanced to tr("Équilibré"),
    FramePreset.Sharp to tr("Netteté"),
)

data class Finishing(
    val images: Int = 1,
    val preset: FramePreset = FramePreset.Balanced,
    val upscaler: Upscaler? = null,
) {
    fun possible(hasNpu: Boolean): Finishing = if (hasNpu) this else copy(images = images.coerceAtMost(MOST_WITHOUT_NPU))

    fun with(preset: FramePreset, gpu: String): Finishing = copy(preset = preset, upscaler = upscaler?.let { preset.upscalerFor(gpu) })

    fun changesFrom(before: Finishing): JsonObject = JsonObject(
        buildMap {
            if (images != before.images) put("frame_gen", JsonPrimitive(if (images == 1) "off" else "x$images"))
            if (preset != before.preset) put("frame_preset", JsonPrimitive(preset.setting))
            if (upscaler != before.upscaler) put("dlss", JsonPrimitive(upscaler?.setting ?: "off"))
        },
    )

    companion object {
        fun of(settings: JsonObject): Finishing {
            val images = when (settings["frame_gen"]?.jsonPrimitive?.contentOrNull) {
                "x2", "adaptive" -> 2
                "x3", "x4" -> 3
                else -> 1
            }
            val preset = settings["frame_preset"]?.jsonPrimitive?.contentOrNull
            return Finishing(
                images,
                FramePreset.entries.firstOrNull { it.setting == preset } ?: FramePreset.Balanced,
                Upscaler.named(settings["dlss"]?.jsonPrimitive?.contentOrNull),
            )
        }
    }
}

val engineSettings get() = listOf(
    SettingGroup(
        tr("Shaders"),
        listOf(
            Setting.Toggle(
                "shader_delivery",
                "Direct Shaders Delivery",
                tr("Prépare les shaders avant la partie pour réduire les saccades."),
            ),
            choice(
                "shader_cache_mb",
                tr("Taille du cache de shaders"),
                tr("Espace réservé aux shaders déjà compilés de ce jeu. Pilotes Turnip uniquement."),
                512 to "512M", 1024 to "1G", 2048 to "2G",
            ),
        ),
    ),
    SettingGroup(
        tr("Composants"),
        listOf(
            Setting.Component("gpu_driver", "gpu-driver", tr("Pilote graphique"), tr("Le pilote du téléphone, ou un pilote de l'écran « Composants ».")),
            Setting.Component("wine", "wine", tr("Windows"), tr("Version de Proton.")),
            Setting.Component("dxvk", "dxvk", "DXVK", tr("Direct3D 8 à 11.")),
            Setting.Component("vkd3d", "vkd3d", "VKD3D-Proton", tr("Direct3D 12.")),
            Setting.Component("d7vk", "d7vk", "D7VK", tr("Direct3D 1 à 7.")),
            Setting.Component("fex", "fex", "FEX", tr("Traduction du processeur.")),
            Setting.Component("wowbox64", "wowbox64", "WowBox64", tr("Traduction 32 bits.")),
            Setting.Component("box64ec", "box64ec", "Box64EC", tr("Traduction 64 bits.")),
        ),
    ),
    SettingGroup(
        tr("Image"),
        listOf(
            Setting.Choice(
                listOf("width", "height"),
                tr("Résolution vue par le jeu"),
                tr("« Écran » offre l'image la plus nette. Une valeur plus basse allège le GPU."),
                listOf(resolution(0, 0), resolution(960, 540), resolution(1280, 720), resolution(1600, 900), resolution(1920, 1080), resolution(2560, 1440)),
            ),
            choice(
                "exclusive_screen",
                tr("Affichage"),
                tr("« Borderless Gaming » convient aux jeux DirectX 9 et plus anciens. DirectEC Cores choisit le bon mode au départ."),
                true to tr("Plein écran exclusif"), false to "Borderless Gaming",
            ),
            choice(
                "dlss",
                tr("Remplacer le DLSS"),
                tr("• Opti'FrameGen remplace le DLSS du jeu (GeForce RTX 2060 simulée).\n• SGSR 2 : le plus léger.\n• FSR 3.1 : sur toutes les puces.\n• FSR 4.1.2 Lite : puces acceptées par AMD, sinon FSR 3.1.\n• Indisponible avec un anti-triche."),
                "off" to tr("Désactivé"), "sgsr2" to "SGSR 2", "fsr31" to "FSR 3.1", "fsr4" to "FSR 4.1.2 Lite",
            ),
            automatic(
                "vram_limit_mb",
                tr("Mémoire vidéo annoncée"),
                tr("Quantité de mémoire vidéo visible par le jeu. Une valeur trop basse peut empêcher son démarrage."),
                0, 2048 to tr("2 Go"), 4096 to tr("4 Go"), 6144 to tr("6 Go"), 8192 to tr("8 Go"), 12288 to tr("12 Go"),
            ),
            Setting.Toggle(
                "ubwc",
                tr("Compression UBWC (Adreno)"),
                tr("Réduit l'usage de la mémoire et de la batterie. À désactiver si l'image est corrompue. Pilotes Turnip uniquement."),
                on = JsonPrimitive("auto"), off = JsonPrimitive("off"),
            ),
            Setting.Toggle(
                "hdr",
                "HDR10",
                tr("Couleurs et luminosité étendues, pour les jeux et écrans compatibles. Appliqué au prochain lancement. À désactiver si l'image paraît délavée ou trop sombre."),
            ),
            Setting.Toggle(
                "gpu_turbo",
                tr("GPU Turbo (Adreno)"),
                tr("Maintient la fréquence maximale du GPU. Augmente la chauffe et la consommation."),
            ),
            Setting.Toggle(
                "async_cache",
                tr("Compilation asynchrone"),
                tr("Réduit les saccades avec DXVK GPLAsync. Certains objets peuvent apparaître avec un léger retard."),
            ),
            Setting.Toggle(
                "use_wined3d",
                tr("Direct3D de Wine (OpenGL)"),
                tr("Utile si un ancien jeu affiche un écran noir avec DXVK."),
            ),
        ),
    ),
    SettingGroup(
        tr("Traduction du processeur"),
        listOf(
            choice(
                PRESET,
                tr("Préréglage"),
                tr("« Extrême » est le plus rapide, « Compatible » le plus stable."),
                *translationPresets.toTypedArray(), CUSTOM to tr("Personnalisé"),
            ),
            Setting.Custom(tr("Réglages personnalisés")),
            automatic(
                "translator32",
                tr("Moteur 32 bits"),
                tr("Traduit les jeux 32 bits (x86)."),
                "auto", "fex" to "FEX", "box64" to "WowBox64",
            ),
            automatic(
                "translator64",
                tr("Moteur 64 bits"),
                tr("Traduit les jeux 64 bits (x86-64)."),
                "auto", "fex" to "FEX", "box64" to "Box64EC",
            ),
        ),
    ),
    SettingGroup(
        tr("Son"),
        listOf(
            automatic(
                "audio",
                tr("Sortie audio"),
                tr("AAudio : latence la plus faible. OpenSL ES : à essayer si le son grésille. DirectAudio : pilote fourni avec Proton."),
                "auto", "alsa-bridge" to "AAudio", "open-sl" to "OpenSL ES", "direct-audio" to "DirectAudio", "disabled" to tr("Aucune"),
                usual = "AAudio",
            ),
            automatic(
                "audio_buffer_ms",
                tr("Tampon audio"),
                tr("À augmenter si le son craque."),
                0, 10 to "10 ms", 20 to "20 ms", 40 to "40 ms", 80 to "80 ms",
            ),
        ),
    ),
    SettingGroup(
        tr("Mémoire"),
        listOf(
            choice(
                "pagefile_mb",
                tr("Fichier d'échange (pagefile.sys)"),
                tr("• Déplace une partie de la mémoire du jeu vers le stockage quand la RAM est presque pleine.\n• Évite des fermetures, mais peut causer des saccades.\n• Nécessite le Proton de DirectEC le plus récent."),
                0 to tr("Désactivé"), 2048 to tr("2 Go"), 4096 to tr("4 Go"), 8192 to tr("8 Go"), 16384 to tr("16 Go"),
            ),
            Setting.Volume(
                "pagefile_folder",
                tr("Disque du fichier d'échange"),
                tr("Un disque externe rapide préserve le stockage du téléphone. Ne le débranche jamais en jeu : le jeu se fermerait. FAT32 : 4 Go maximum par programme."),
            ),
        ),
    ),
    SettingGroup(
        tr("Lancement"),
        listOf(
            choice(
                "language",
                tr("Langue de Windows"),
                tr("Langue annoncée aux jeux. Le japonais améliore la compatibilité des anciens jeux japonais."),
                "" to tr("Celle du téléphone"), "fr-FR" to tr("Français"), "en-US" to tr("Anglais"), "de-DE" to tr("Allemand"),
                "es-ES" to tr("Espagnol"), "it-IT" to tr("Italien"), "pt-BR" to tr("Portugais"), "ja-JP" to tr("Japonais"),
                "ko-KR" to tr("Coréen"), "zh-CN" to tr("Chinois"), "ru-RU" to tr("Russe"),
            ),
            Setting.Toggle("media_codecs", tr("Vidéos des jeux"), tr("Lit les vidéos et les cinématiques. À désactiver si un jeu se bloque pendant leur lecture.")),
            Setting.Text("arguments", tr("Arguments du jeu"), tr("Par exemple : -windowed -nointro")),
            Setting.Variables(
                "env", tr("Variables d'environnement"), tr("Par exemple : {0}", "DXVK_HUD=fps"),
                LineFormat(tr("NOM=valeur"), tr("Écris NOM=valeur, sans espace dans le nom."), ::isVariable),
            ),
            Setting.Variables(
                "dll_overrides", tr("Bibliothèques remplacées"), tr("n : celle du jeu, b : celle de Wine, n,b : dans cet ordre, d : aucune."),
                LineFormat("d3d9=n,b", tr("Écris le nom, puis n, b, n,b, b,n ou d : {0}", "d3d9=n,b")) { name, order ->
                    isVariable(name, order) && order in LIBRARY_ORDERS
                },
            ),
            Setting.Toggle(
                "direct_debug",
                tr("Direct Debug détaillé"),
                tr("Enregistre les messages détaillés de Windows et des pilotes. Ralentit le jeu."),
            ),
        ),
    ),
)

fun variablesOf(value: JsonElement?): Map<String, String> =
    (value as? JsonObject)?.mapValues { it.value.jsonPrimitive.content }.orEmpty()

fun jsonOf(variables: Map<String, String>) = JsonObject(variables.mapValues { JsonPrimitive(it.value) })

fun linesOf(text: String, format: LineFormat): Map<String, String>? = text.lines().filter { it.isNotBlank() }.associate { line ->
    val (name, value) = (line.split('=', limit = 2).takeIf { it.size == 2 } ?: return null).map(String::trim)
    if (!format.isRight(name, value)) return null
    name to value
}.ifEmpty { null }

fun isVariable(name: String, @Suppress("UNUSED_PARAMETER") value: String): Boolean = name.isNotEmpty() && name.none { it.isWhitespace() }

private val LIBRARY_ORDERS = setOf("n", "b", "n,b", "b,n", "d", "", "native", "builtin", "native,builtin", "builtin,native", "disabled")

fun valueOf(text: String): JsonPrimitive =
    text.toBooleanStrictOrNull()?.let(::JsonPrimitive) ?: text.toLongOrNull()?.let(::JsonPrimitive) ?: JsonPrimitive(text)

fun JsonObject.text(key: String): String? = (this[key] as? JsonPrimitive)?.contentOrNull
