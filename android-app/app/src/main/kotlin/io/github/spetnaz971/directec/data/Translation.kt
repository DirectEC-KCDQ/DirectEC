// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.TranslationTuning
import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

const val PRESET = "translation_preset"
const val CUSTOM = "custom"
private const val BASE = "translation_base"
private const val VARIABLES = "translation_env"

val translationPresets get() = listOf(
    "extreme" to tr("Extrême"), "performance" to tr("Performance"), "stable" to tr("Stable"), "compatible" to tr("Compatible"),
)

class TranslationOption(
    val variable: String,
    val label: String,
    val help: String,
    val default: String,
    val values: List<Pair<String, String>> = emptyList(),
    val range: IntRange? = null,
    val isForbiddenWithAntiCheat: Boolean = false,
) {
    val officialName: String = variable.substringAfter('_')
    val isSwitch: Boolean get() = values.isEmpty() && range == null
}

class TranslationSection(val title: String, val options: List<TranslationOption>)

enum class Translator(val title: String, val prefix: String) {
    Fex("FEX", "FEX_"),
    Box64("Box64", "BOX64_"),
    ;

    val sections: List<TranslationSection> get() = if (this == Fex) fexSections() else box64Sections()

    fun sectionsFor(game: Game): List<TranslationSection> = if (!game.hasAntiCheat) sections else sections.map { section ->
        TranslationSection(section.title, section.options.filterNot { it.isForbiddenWithAntiCheat })
    }

    val options: List<TranslationOption> get() = sections.flatMap { it.options }
}

private const val MAX_BLOCK = 0x10000

private fun fexSections() = listOf(
    TranslationSection(
        tr("Mémoire"),
        listOf(
            TranslationOption("FEX_TSOENABLED", tr("Ordre de la mémoire x86"), tr("Protège les jeux à plusieurs threads. Désactivé : plus rapide, mais instable."), "1"),
            TranslationOption("FEX_VECTORTSOENABLED", tr("Ordre des calculs vectoriels"), tr("Plus sûr, plus lent."), "0"),
            TranslationOption("FEX_MEMCPYSETTSOENABLED", tr("Ordre des copies de mémoire"), tr("Plus sûr, plus lent."), "0"),
            TranslationOption("FEX_HALFBARRIERTSOENABLED", tr("Demi-barrières"), tr("Accélère les accès non alignés."), "1"),
            TranslationOption("FEX_STRICTINPROCESSSPLITLOCKS", tr("Verrous stricts"), tr("Pour un jeu qui se bloque sans raison. Plus lent."), "0"),
            TranslationOption("FEX_VOLATILEMETADATA", tr("Indications du jeu"), tr("Allège l'ordre de la mémoire quand le jeu le permet."), "1"),
        ),
    ),
    TranslationSection(
        tr("Blocs de code"),
        listOf(
            TranslationOption("FEX_MULTIBLOCK", tr("Blocs multiples"), tr("Code plus rapide. Désactivé : moins de saccades au premier passage."), "1"),
            TranslationOption(
                "FEX_MAXINST", tr("Taille des blocs"), tr("Instructions par bloc, 5000 d'habitude."), "5000",
                range = 1..MAX_BLOCK,
            ),
            TranslationOption(
                "FEX_SMCCHECKS", tr("Code modifié en cours de jeu"), tr("« Complète » aide les jeux protégés, mais ralentit beaucoup."), "mtrack",
                listOf("none" to tr("Aucune surveillance (none)"), "mtrack" to tr("Par page (mtrack)"), "full" to tr("Complète (full)")),
            ),
            TranslationOption("FEX_MONOHACKS", tr("Adaptation à Unity"), tr("Pour les jeux Mono. Nécessite les blocs multiples, d'au moins 500 instructions."), "1"),
        ),
    ),
    TranslationSection(
        tr("Cache de code"),
        listOf(
            TranslationOption("FEX_DISKCACHE", tr("Cache de code"), tr("Garde le code déjà traduit d'une partie à l'autre."), "0"),
            TranslationOption(
                "FEX_DISKCACHEMAXFILESIZE", tr("Taille maximale"), tr("Espace réservé à ce cache."), "1073741824",
                listOf("536870912" to tr("512 Mo"), "1073741824" to tr("1 Go"), "2147483648" to tr("2 Go"), "4294967296" to tr("4 Go")),
            ),
            TranslationOption(
                "FEX_ENABLECODECACHINGWIP", tr("Cache préparé (expérimental)"),
                tr("Traduit le code entre deux parties pour réduire les saccades. Remplace le cache de code. Nécessite le FEX de DirectEC le plus récent."), "0",
            ),
            TranslationOption("FEX_DISKCACHEVALIDATION", tr("Vérifier le cache"), tr("Contrôle chaque bloc relu. Lent, pour un diagnostic."), "0"),
        ),
    ),
    TranslationSection(
        tr("Processeur"),
        listOf(
            TranslationOption("FEX_X87REDUCEDPRECISION", tr("Calculs x87 rapides"), tr("Accélère les anciens jeux. Peut causer des défauts d'image."), "0"),
            TranslationOption(
                "FEX_HOSTFEATURES", tr("Instructions vectorielles"), tr("À réduire si un jeu se ferme au démarrage."), "off",
                listOf("off" to tr("Automatique"), "disableavx" to tr("Sans AVX"), "disablesve" to tr("Sans SVE"), "disableavx,disablesve" to tr("Sans AVX ni SVE")),
            ),
            TranslationOption("FEX_HIDEHYBRID", tr("Cœurs identiques"), tr("Présente tous les cœurs comme égaux. Évite des erreurs avec certains jeux."), "1"),
            TranslationOption(
                "FEX_HIDEHYPERVISORBIT", tr("Masquer la machine virtuelle"), tr("Pour un programme qui refuse de démarrer dans ces conditions."), "0",
                isForbiddenWithAntiCheat = true,
            ),
            TranslationOption("FEX_SMALLTSCSCALE", tr("Horloge ajustée"), tr("Annonce une fréquence proche de celle d'un PC."), "1"),
        ),
    ),
    TranslationSection(
        tr("Avancé"),
        listOf(
            TranslationOption("FEX_DYNAMICL1CACHE", tr("Table interne variable"), tr("Économise la mémoire. À désactiver en cas de saccades."), "1"),
            TranslationOption("FEX_DISABLEL2CACHE", tr("Sans seconde table"), tr("Économise la mémoire. À désactiver en cas de saccades."), "1"),
        ),
    ),
)

private fun box64Sections() = listOf(
    TranslationSection(
        tr("Mémoire"),
        listOf(
            TranslationOption(
                "BOX64_DYNAREC_STRONGMEM", tr("Ordre de la mémoire x86"), tr("Un niveau élevé est plus sûr et plus lent."), "0",
                listOf("0" to tr("Désactivé"), "1" to tr("Écritures"), "2" to tr("Avec vecteurs"), "3" to tr("Renforcé"), "4" to tr("Complet")),
            ),
            TranslationOption(
                "BOX64_DYNAREC_WEAKBARRIER", tr("Barrières allégées"), tr("Réduit le coût de l'ordre de la mémoire."), "1",
                listOf("0" to tr("Non"), "1" to tr("Oui"), "2" to tr("Maximum")),
            ),
            TranslationOption("BOX64_DYNAREC_ALIGNED_ATOMICS", tr("Accès alignés seulement"), tr("Plus rapide. Un accès non aligné ferme le jeu."), "0"),
        ),
    ),
    TranslationSection(
        tr("Blocs de code"),
        listOf(
            TranslationOption("BOX64_DYNAREC", tr("Recompilation dynamique"), tr("Désactivée, le jeu devient très lent. Pour un diagnostic."), "1"),
            TranslationOption(
                "BOX64_DYNAREC_BIGBLOCK", tr("Taille des blocs"), tr("Des blocs plus grands sont plus rapides. « Petits » convient mieux à Unity."), "2",
                listOf("0" to tr("Petits"), "1" to tr("Grands"), "2" to tr("Très grands"), "3" to tr("Maximale")),
            ),
            TranslationOption(
                "BOX64_DYNAREC_FORWARD", tr("Portée des sauts"), tr("Distance suivie pour prolonger un bloc, en octets."), "128",
                listOf("0", "128", "256", "512", "1024").map { it to it },
            ),
            TranslationOption(
                "BOX64_DYNAREC_CALLRET", tr("Appels et retours directs"), tr("Accélère les appels de fonctions."), "0",
                listOf("0" to tr("Désactivé"), "1" to tr("Activé"), "2" to tr("Code modifié compris")),
            ),
            TranslationOption("BOX64_DYNAREC_WAIT", tr("Attendre la traduction"), tr("Désactivé : le jeu continue au ralenti pendant ce temps."), "1"),
        ),
    ),
    TranslationSection(
        tr("Calcul"),
        listOf(
            TranslationOption(
                "BOX64_DYNAREC_X87DOUBLE", tr("Précision x87"), tr("Une précision élevée corrige certains anciens jeux."), "0",
                listOf("0" to tr("Rapide"), "1" to tr("Double"), "2" to tr("Selon le jeu")),
            ),
            TranslationOption("BOX64_DYNAREC_FASTNAN", tr("Valeurs NaN rapides"), tr("Désactivé : résultat identique à celui d'un PC."), "1"),
            TranslationOption(
                "BOX64_DYNAREC_FASTROUND", tr("Arrondis"), tr("Exact : résultat identique à celui d'un PC."), "1",
                listOf("0" to tr("Exact"), "1" to tr("Rapide"), "2" to tr("Intermédiaire")),
            ),
            TranslationOption(
                "BOX64_DYNAREC_SAFEFLAGS", tr("Indicateurs du processeur"), tr("Complet : pour un jeu protégé ou qui se ferme."), "1",
                listOf("0" to tr("Minimum"), "1" to tr("Normal"), "2" to tr("Complet")),
            ),
            TranslationOption("BOX64_DYNAREC_DIV0", tr("Divisions par zéro"), tr("Signale l'erreur au jeu, comme sur un PC."), "0"),
        ),
    ),
    TranslationSection(
        tr("Processeur"),
        listOf(
            TranslationOption(
                "BOX64_AVX", tr("Instructions AVX"), tr("À réduire si un jeu se ferme au démarrage."), "2",
                listOf("0" to tr("Aucune"), "1" to "AVX", "2" to "AVX2"),
            ),
            TranslationOption(
                "BOX64_CPUTYPE", tr("Marque annoncée"), tr("Certains jeux choisissent leur code selon la marque."), "0",
                listOf("0" to "Intel", "1" to "AMD"),
            ),
            TranslationOption(
                "BOX64_MAXCPU", tr("Cœurs visibles"), tr("À limiter pour un ancien jeu qui n'en gère pas autant."), "0",
                listOf("0" to tr("Tous"), "1" to "1", "2" to "2", "4" to "4", "6" to "6"),
            ),
        ),
    ),
    TranslationSection(
        tr("Avancé"),
        listOf(
            TranslationOption(
                "BOX64_DYNAREC_PAUSE", tr("Instruction PAUSE"), tr("Peut alléger les attentes entre threads."), "0",
                listOf("0" to tr("Ignorée"), "1" to "YIELD", "2" to "WFI", "3" to "WFE"),
            ),
            TranslationOption("BOX64_DYNAREC_NATIVEFLAGS", tr("Indicateurs natifs"), tr("Utilise ceux du processeur du téléphone. Plus rapide."), "1"),
        ),
    ),
)

class CustomTranslation(settings: JsonObject, private val presets: Map<String, TranslationTuning> = emptyMap()) {
    val base: String = settings.text(BASE)?.takeIf { it != CUSTOM } ?: "stable"
    val variables: Map<String, String> = (settings[VARIABLES] as? JsonObject).orEmpty()
        .mapValues { (_, value) -> (value as? JsonPrimitive)?.contentOrNull.orEmpty() }

    private fun usual(option: TranslationOption): String {
        val tuning = presets[base] ?: return option.default
        return tuning.fex[option.variable] ?: tuning.box64[option.variable] ?: option.default
    }

    fun value(option: TranslationOption): String = variables[option.variable] ?: usual(option)

    fun isChanged(option: TranslationOption): Boolean = option.variable in variables

    fun changesIn(section: TranslationSection): Int = section.options.count(::isChanged)

    fun changesOf(translator: Translator): Int = variables.keys.count { it.startsWith(translator.prefix) }

    fun others(translator: Translator): Map<String, String> {
        val known = translator.options.map { it.variable }.toSet()
        return variables.filterKeys { it.startsWith(translator.prefix) && it !in known }
    }

    fun with(option: TranslationOption, value: String?): Map<String, JsonElement?> =
        store(if (value == null || value == usual(option)) variables - option.variable else variables + (option.variable to value))

    fun withOthers(translator: Translator, others: JsonObject): Map<String, JsonElement?> {
        val written = others.mapValues { (_, value) -> (value as JsonPrimitive).content }.filterKeys { it.startsWith(translator.prefix) }
        return store(variables - this.others(translator).keys + written)
    }

    fun without(translator: Translator): Map<String, JsonElement?> = store(variables.filterKeys { !it.startsWith(translator.prefix) })

    private fun store(variables: Map<String, String>): Map<String, JsonElement?> =
        mapOf(VARIABLES to variables.takeIf { it.isNotEmpty() }?.let { JsonObject(it.mapValues { (_, value) -> JsonPrimitive(value) }) })

    companion object {
        val KEYS = listOf(BASE, VARIABLES)

        fun startingFrom(preset: String): Map<String, JsonElement?> = mapOf(BASE to JsonPrimitive(preset))
    }
}

fun presetChange(settings: JsonObject, chosen: String): Map<String, JsonElement?> {
    val current = settings.text(PRESET)
    val start = if (chosen == CUSTOM && current != null && current != CUSTOM) CustomTranslation.startingFrom(current) else emptyMap()
    return start + (PRESET to JsonPrimitive(chosen))
}

fun translatorOf(game: Game, settings: JsonObject, installed: Set<String>): Translator {
    val (setting, kind) = if (game.is32Bit) "translator32" to "wowbox64" else "translator64" to "box64ec"
    val wantsBox64 = settings.text(setting) == "box64" || "fex" !in installed
    return if (wantsBox64 && kind in installed) Translator.Box64 else Translator.Fex
}
