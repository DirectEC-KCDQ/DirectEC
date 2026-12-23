// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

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
    listOf(JsonPrimitive(width), JsonPrimitive(height)) to if (width == 0) "Écran" else "$width × $height"

val powerModes = listOf("battery" to "Batterie", "balanced" to "Équilibré", "performance" to "Performances")

/** What each mode really does. */
val powerEffects = mapOf(
    "battery" to "Écran plus lent, et le jeu évite les cœurs les plus gourmands du processeur.",
    "balanced" to "Android répartit le travail.",
    "performance" to "Le jeu passe avant les autres applications.",
)

val frameRateCaps = listOf(0 to "Sans limite", 30 to "30", 40 to "40", 60 to "60", 90 to "90", 120 to "120", 144 to "144")

/** The menu "Moteur PC" of a game: its shaders, its components, then everything else. */
val engineSettings = listOf(
    SettingGroup(
        "Shaders",
        listOf(
            Setting.Toggle(
                "shader_delivery",
                "Direct Shader Delivery",
                "Retient les shaders du jeu et les prépare avant de jouer. Supprime la plupart des saccades.",
            ),
        ),
    ),
    SettingGroup(
        "Composants",
        listOf(
            Setting.Component("gpu_driver", "gpu-driver", "Pilote graphique", "Le pilote du téléphone, ou un pilote Turnip."),
            Setting.Component("wine", "wine", "Windows", "Version de Proton."),
            Setting.Component("dxvk", "dxvk", "DXVK", "Direct3D 8 à 11."),
            Setting.Component("vkd3d", "vkd3d", "VKD3D-Proton", "Direct3D 12."),
            Setting.Component("d7vk", "d7vk", "D7VK", "Direct3D 1 à 7."),
            Setting.Component("fex", "fex", "FEX", "Traduction du processeur."),
            Setting.Component("wowbox64", "wowbox64", "WowBox64", "Traduction 32 bits."),
            Setting.Component("box64ec", "box64ec", "Box64EC", "Traduction 64 bits."),
        ),
    ),
    SettingGroup(
        "Image",
        listOf(
            Setting.Choice(
                listOf("width", "height"),
                "Résolution vue par le jeu",
                "« Écran » donne l'image la plus nette. Une valeur plus basse soulage le GPU.",
                listOf(resolution(0, 0), resolution(1280, 720), resolution(1600, 900), resolution(1920, 1080), resolution(2560, 1440)),
            ),
            choice(
                "render_scale",
                "Échelle de rendu",
                "Part de la résolution calculée par le jeu. L'écran agrandit l'image sans coût.",
                50 to "50 %", 67 to "67 %", 75 to "75 %", 85 to "85 %", 100 to "100 %",
            ),
            choice(
                "upscaler",
                "Agrandissement de l'image",
                "« Net » redessine les contours quand le jeu calcule moins de pixels que l'écran, pour un coût très faible. « Simple » laisse l'écran étirer l'image.",
                "off" to "Simple", "spatial" to "Net",
            ),
            choice(
                "sharpness",
                "Netteté",
                "Avec l'agrandissement « Net ». Trop haut, l'image devient dure et le grain ressort.",
                0 to "Aucune", 30 to "Légère", 60 to "Forte", 100 to "Maximale",
            ),
            choice(
                "vram_limit_mb",
                "Mémoire vidéo annoncée",
                "Certains jeux refusent de démarrer sous un seuil, d'autres remplissent tout ce qu'ils voient.",
                0 to "Automatique", 2048 to "2 Go", 4096 to "4 Go", 8192 to "8 Go", 12288 to "12 Go",
            ),
            choice(
                "ubwc",
                "Compression UBWC (Adreno)",
                "Économise la mémoire et la batterie. À désactiver si l'image est corrompue.",
                "auto" to "Automatique", "off" to "Désactivée",
            ),
            choice(
                "frame_gen",
                "Opti'FrameGen",
                "Dessine des images entre celles du jeu : les mouvements sont plus fluides, avec un léger retard des commandes. Idéal quand le jeu tourne déjà à 40 images par seconde ou plus. La limite d'images par seconde compte aussi ces images.",
                "off" to "Désactivé", "x2" to "× 2", "x3" to "× 3", "x4" to "× 4",
            ),
            Setting.Toggle(
                "gpu_turbo",
                "GPU Turbo (Adreno)",
                "Demande au pilote de Qualcomm de garder le GPU à sa vitesse maximale. Le téléphone chauffe plus et la batterie fond : à réserver aux jeux qui ralentissent. Sans effet avec un pilote Turnip.",
            ),
            Setting.Toggle(
                "async_cache",
                "Compilation asynchrone",
                "Réduit les saccades avec DXVK GPLAsync ; des objets peuvent apparaître un instant en retard.",
            ),
            Setting.Toggle(
                "use_wined3d",
                "Direct3D de Wine (OpenGL)",
                "À essayer si un vieux jeu reste noir avec DXVK.",
            ),
        ),
    ),
    SettingGroup(
        "Traduction du processeur",
        listOf(
            choice(
                "translation_preset",
                "Préréglage",
                "Extrême est le plus rapide mais peut planter ; Compatible est le plus fidèle.",
                "extreme" to "Extrême", "performance" to "Performance", "stable" to "Stable",
                "compatible" to "Compatible", "custom" to "Personnalisé",
            ),
            choice(
                "translator32",
                "Moteur 32 bits",
                "Traduit les jeux 32 bits (x86).",
                "auto" to "Automatique", "fex" to "FEX", "box64" to "WowBox64",
            ),
            choice(
                "translator64",
                "Moteur 64 bits",
                "Traduit les jeux 64 bits (x86-64).",
                "auto" to "Automatique", "fex" to "FEX", "box64" to "Box64EC",
            ),
            choice(
                "force_ssbs",
                "Force SSBS",
                "Laisse le processeur anticiper ses lectures. Plus rapide si le processeur le permet.",
                "auto" to "Automatique", "on" to "Activé", "off" to "Désactivé",
            ),
            Setting.Variables(
                "translation_env",
                "Variables du moteur",
                "Options de FEX ou de Box64, utilisées par le préréglage Personnalisé.",
            ),
        ),
    ),
    SettingGroup(
        "Son",
        listOf(
            choice(
                "audio",
                "Sortie audio",
                "Le pont AAudio a la plus faible latence. DirectAudio est le pilote fourni avec Proton.",
                "auto" to "Automatique", "alsa-bridge" to "AAudio", "direct-audio" to "DirectAudio", "disabled" to "Aucune",
            ),
            choice(
                "audio_buffer_ms",
                "Tampon audio",
                "À augmenter si le son craque.",
                0 to "Automatique", 10 to "10 ms", 20 to "20 ms", 40 to "40 ms", 80 to "80 ms",
            ),
        ),
    ),
    SettingGroup(
        "Lancement",
        listOf(
            choice(
                "language",
                "Langue de Windows",
                "Beaucoup de jeux la choisissent au premier lancement. Le japonais aide aussi les vieux jeux du Japon.",
                "" to "Celle du téléphone", "fr-FR" to "Français", "en-US" to "Anglais", "de-DE" to "Allemand",
                "es-ES" to "Espagnol", "it-IT" to "Italien", "pt-BR" to "Portugais", "ja-JP" to "Japonais",
                "ko-KR" to "Coréen", "zh-CN" to "Chinois", "ru-RU" to "Russe",
            ),
            Setting.Text("arguments", "Arguments du jeu", "Par exemple : -windowed -nointro"),
            Setting.Variables("env", "Variables d'environnement", "Une par ligne : NOM=valeur"),
            Setting.Variables("dll_overrides", "Bibliothèques remplacées", "Une par ligne : d3d9=n,b"),
            Setting.Toggle(
                "direct_debug",
                "Direct Debug détaillé",
                "Enregistre tout ce que disent Windows et les pilotes. Ralentit le jeu.",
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
