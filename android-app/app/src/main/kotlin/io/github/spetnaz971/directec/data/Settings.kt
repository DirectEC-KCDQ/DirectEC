// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

/** A setting of the core, and how it is shown. Values are those of `settings.rs`. */
sealed interface Setting {
    /** Fields it changes, all at once. */
    val keys: List<String>
    val label: String
    val help: String

    class Choice(
        override val keys: List<String>,
        override val label: String,
        override val help: String,
        /** One value per key. */
        val options: List<Pair<List<JsonPrimitive>, String>>,
    ) : Setting

    class Toggle(key: String, override val label: String, override val help: String) : Setting {
        override val keys = listOf(key)
    }

    /** Which installed version to use. */
    class Component(key: String, val kind: String, override val label: String, override val help: String) : Setting {
        override val keys = listOf(key)
    }

    /** Which card or disk to use. */
    class Volume(key: String, override val label: String, override val help: String) : Setting {
        override val keys = listOf(key)
    }

    class Text(key: String, override val label: String, override val help: String) : Setting {
        override val keys = listOf(key)
    }

    /** `NAME=value`, one per line. */
    class Variables(key: String, override val label: String, override val help: String) : Setting {
        override val keys = listOf(key)
    }
}

class SettingGroup(val title: String, val settings: List<Setting>)

private fun choice(key: String, label: String, help: String, vararg options: Pair<Any, String>) = Setting.Choice(
    listOf(key),
    label,
    help,
    options.map { (value, name) -> listOf(primitive(value)) to name },
)

private fun primitive(value: Any): JsonPrimitive = when (value) {
    is Boolean -> JsonPrimitive(value)
    is Number -> JsonPrimitive(value)
    else -> JsonPrimitive(value.toString())
}

private fun resolution(width: Int, height: Int) =
    listOf(JsonPrimitive(width), JsonPrimitive(height)) to if (width == 0) tr("Écran") else tr("{0} × {1}", width, height)

val powerModes get() = listOf("battery" to tr("Batterie"), "balanced" to tr("Équilibré"), "performance" to tr("Performances"))

/** What each mode really does. */
val powerEffects get() = mapOf(
    "battery" to tr("Réduit la fréquence de l'écran et l'usage des cœurs les plus puissants."),
    "balanced" to tr("Android répartit le travail."),
    "performance" to tr("Le jeu passe avant les autres applications."),
)

val sharpnesses get() = listOf(0 to tr("Aucune"), 30 to tr("Légère"), 60 to tr("Forte"), 100 to tr("Maximale"))

val generatedImages get() = listOf(1 to tr("Désactivé"), 2 to tr("× 2"), 3 to tr("× 3"), 4 to tr("× 4"))

/** What is added to the images of a game. */
data class Finishing(
    /** Displayed for each one of the game. */
    val images: Int = 1,
    val isEnlarged: Boolean = false,
    /** In percent. */
    val sharpness: Int = 30,
) {
    companion object {
        fun of(settings: JsonObject): Finishing {
            fun text(id: String) = settings[id]?.jsonPrimitive?.contentOrNull
            return Finishing(
                images = text("frame_gen")?.removePrefix("x")?.toIntOrNull() ?: 1,
                isEnlarged = text("upscaler") == "spatial",
                sharpness = text("sharpness")?.toIntOrNull() ?: 30,
            )
        }
    }
}

val frameRateCaps get() = listOf(0 to tr("Sans limite"), 30 to "30", 40 to "40", 60 to "60", 90 to "90", 120 to "120", 144 to "144")

/** The menu "Moteur PC" of a game: its shaders, its components, then everything else. */
val engineSettings get() = listOf(
    SettingGroup(
        tr("Shaders"),
        listOf(
            Setting.Toggle(
                "shader_delivery",
                "Direct Shaders Delivery",
                tr("Prépare les shaders avant la partie pour réduire les saccades."),
            ),
        ),
    ),
    SettingGroup(
        tr("Composants"),
        listOf(
            Setting.Component("gpu_driver", "gpu-driver", tr("Pilote graphique"), tr("Le pilote du téléphone, ou un pilote Turnip.")),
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
                listOf(resolution(0, 0), resolution(1280, 720), resolution(1600, 900), resolution(1920, 1080), resolution(2560, 1440)),
            ),
            choice(
                "render_scale",
                tr("Échelle de rendu"),
                tr("Pourcentage de la résolution calculé par le jeu, agrandi ensuite à la taille de l'écran."),
                50 to "50 %", 67 to "67 %", 75 to "75 %", 85 to "85 %", 100 to "100 %",
            ),
            choice(
                "upscaler",
                tr("Agrandissement de l'image"),
                tr("« Net » affine les contours de l'image agrandie, pour un coût très faible. « Simple » étire l'image."),
                "off" to tr("Simple"), "spatial" to tr("Net"),
            ),
            choice(
                "sharpness",
                tr("Netteté"),
                tr("Pour l'agrandissement « Net ». Une valeur élevée accentue le grain."),
                *sharpnesses.toTypedArray(),
            ),
            choice(
                "dlss",
                tr("Remplacer le DLSS"),
                tr("Remplace le DLSS par le FSR d'AMD ; le jeu détecte une GeForce RTX 2060. Nécessite OptiScaler et les versions « officiel, x86 » de DXVK et VKD3D-Proton. FSR 4 est plus net, mais plus lourd. Indisponible avec un anti-triche."),
                "off" to tr("Désactivé"), "fsr31" to "FSR 3.1", "fsr4" to "FSR 4 Lite",
            ),
            choice(
                "vram_limit_mb",
                tr("Mémoire vidéo annoncée"),
                tr("Quantité de mémoire vidéo visible par le jeu. Une valeur trop basse peut empêcher son démarrage."),
                0 to tr("Automatique"), 2048 to tr("2 Go"), 4096 to tr("4 Go"), 8192 to tr("8 Go"), 12288 to tr("12 Go"),
            ),
            choice(
                "ubwc",
                tr("Compression UBWC (Adreno)"),
                tr("Réduit l'usage de la mémoire et de la batterie. À désactiver si l'image est corrompue. Pilotes Turnip uniquement."),
                "auto" to tr("Automatique"), "off" to tr("Désactivée"),
            ),
            Setting.Toggle(
                "hdr",
                "HDR10",
                tr("Couleurs et luminosité étendues, pour les jeux et écrans compatibles. Appliqué au prochain lancement. À désactiver si l'image paraît délavée ou trop sombre."),
            ),
            choice(
                "bcn_mode",
                tr("Textures compressées (BC1 à BC7)"),
                tr("Décode les textures que le GPU ne lit pas, notamment sur Mali. Elles occupent alors 4 à 8 fois plus de mémoire. « Toutes » : si un pilote les affiche mal."),
                "auto" to tr("Automatique"), "full" to tr("Toutes"), "partial" to tr("BC6 et BC7"), "none" to tr("Aucune conversion"),
            ),
            choice(
                "frame_gen",
                "Opti'FrameGen",
                tr("Ajoute des images intermédiaires pour des mouvements plus fluides, avec une légère latence. Recommandé à partir de 40 images par seconde. La limite d'images les inclut."),
                "off" to tr("Désactivé"), "x2" to tr("× 2"), "x3" to tr("× 3"), "x4" to tr("× 4"),
            ),
            Setting.Toggle(
                "gpu_turbo",
                tr("GPU Turbo (Adreno)"),
                tr("Demande la fréquence maximale du GPU. Augmente la chauffe et la consommation. Pilote Qualcomm uniquement."),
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
                "translation_preset",
                tr("Préréglage"),
                tr("« Extrême » est le plus rapide, « Compatible » le plus stable."),
                "extreme" to tr("Extrême"), "performance" to tr("Performance"), "stable" to tr("Stable"),
                "compatible" to tr("Compatible"), "custom" to tr("Personnalisé"),
            ),
            choice(
                "translator32",
                tr("Moteur 32 bits"),
                tr("Traduit les jeux 32 bits (x86)."),
                "auto" to tr("Automatique"), "fex" to "FEX", "box64" to "WowBox64",
            ),
            choice(
                "translator64",
                tr("Moteur 64 bits"),
                tr("Traduit les jeux 64 bits (x86-64)."),
                "auto" to tr("Automatique"), "fex" to "FEX", "box64" to "Box64EC",
            ),
            choice(
                "force_ssbs",
                "Force SSBS",
                tr("Accélère les accès mémoire sur les processeurs compatibles."),
                "auto" to tr("Automatique"), "on" to tr("Activé"), "off" to tr("Désactivé"),
            ),
            Setting.Variables(
                "translation_env",
                tr("Variables du moteur"),
                tr("Options de FEX ou de Box64, utilisées par le préréglage Personnalisé."),
            ),
        ),
    ),
    SettingGroup(
        tr("Son"),
        listOf(
            choice(
                "audio",
                tr("Sortie audio"),
                tr("AAudio : latence la plus faible. OpenSL ES : à essayer si le son grésille. DirectAudio : pilote fourni avec Proton."),
                "auto" to tr("Automatique"), "alsa-bridge" to "AAudio", "open-sl" to "OpenSL ES", "direct-audio" to "DirectAudio", "disabled" to tr("Aucune"),
            ),
            choice(
                "audio_buffer_ms",
                tr("Tampon audio"),
                tr("À augmenter si le son craque."),
                0 to tr("Automatique"), 10 to "10 ms", 20 to "20 ms", 40 to "40 ms", 80 to "80 ms",
            ),
        ),
    ),
    SettingGroup(
        tr("Mémoire"),
        listOf(
            choice(
                "pagefile_mb",
                tr("Fichier d'échange (pagefile.sys)"),
                tr("Déplace une partie de la mémoire du jeu vers le stockage quand la RAM est presque pleine. Évite des fermetures, mais peut causer des saccades. Nécessite le Proton de DirectEC le plus récent."),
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
            Setting.Variables("env", tr("Variables d'environnement"), tr("Une par ligne : NOM=valeur")),
            Setting.Variables("dll_overrides", tr("Bibliothèques remplacées"), tr("Une par ligne : d3d9=n,b")),
            Setting.Toggle(
                "direct_debug",
                tr("Direct Debug détaillé"),
                tr("Enregistre les messages détaillés de Windows et des pilotes. Ralentit le jeu."),
            ),
        ),
    ),
)

/** Values as text for [Setting.Variables]. */
fun variablesToText(value: JsonElement?): String =
    (value as? JsonObject)?.entries?.joinToString("\n") { (name, text) -> "$name=${text.jsonPrimitive.content}" }.orEmpty()

/** Lines without a name are ignored. */
fun textToVariables(text: String): JsonObject = JsonObject(
    text.lines().mapNotNull { line ->
        val (name, value) = line.split('=', limit = 2).takeIf { it.size == 2 } ?: return@mapNotNull null
        name.trim().takeIf(String::isNotEmpty)?.let { it to JsonPrimitive(value.trim()) }
    }.toMap(),
)

/** Values proposed by Direct Debug are texts. */
fun valueOf(text: String): JsonPrimitive =
    text.toBooleanStrictOrNull()?.let(::JsonPrimitive) ?: text.toLongOrNull()?.let(::JsonPrimitive) ?: JsonPrimitive(text)

fun JsonObject.text(key: String): String? = (this[key] as? JsonPrimitive)?.contentOrNull
