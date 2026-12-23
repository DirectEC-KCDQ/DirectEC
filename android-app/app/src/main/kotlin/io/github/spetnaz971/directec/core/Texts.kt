// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import android.content.res.AssetManager
import android.os.LocaleList
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale

enum class Language(val code: String, private val name_: String) {
    System("", "Système"),
    French("fr", "Français"),
    Spanish("es", "Español"),
    Portuguese("pt", "Português"),
    Russian("ru", "Русский"),
    ;

    val label: String get() = if (this == System) tr(name_) else name_

    fun resolved(phone: List<Locale>): Language = when (this) {
        System -> phone.firstNotNullOfOrNull { locale -> entries.find { it.code == locale.language } } ?: French
        else -> this
    }
}

fun phoneLocales(): List<Locale> = LocaleList.getDefault().let { all -> List(all.size(), all::get) }

object Texts {
    private class Spoken(val language: Language, val locale: Locale, val table: Map<String, String>)

    private var spoken by mutableStateOf(Spoken(Language.French, Locale.FRENCH, emptyMap()))

    val language: Language get() = spoken.language

    val locale: Locale get() = spoken.locale

    fun speak(assets: AssetManager, language: Language, phone: List<Locale>) {
        val chosen = language.resolved(phone)
        if (chosen == spoken.language) return
        spoken = when (chosen) {
            Language.French, Language.System -> Spoken(Language.French, Locale.FRENCH, emptyMap())
            else -> Spoken(chosen, Locale.forLanguageTag(chosen.code), table(assets, chosen))
        }
    }

    fun table(assets: AssetManager, language: Language): Map<String, String> =
        assets.open("lang/${language.code}.json").bufferedReader().use { json.decodeFromString(it.readText()) }

    internal fun of(french: String): String = spoken.table[french] ?: french
}

private val places = Regex("\\{(\\d)\\}")

private fun String.filled(values: Array<out Any?>): String =
    if (values.isEmpty()) this else replace(places) { place -> values[place.groupValues[1].toInt()].toString() }

fun tr(french: String, vararg values: Any?): String = Texts.of(french).filled(values)

fun tr(count: Int, french: String): String {
    val forms = Texts.of(french).split('|')
    val form = when (Texts.language) {
        Language.Russian -> when {
            count % 10 == 1 && count % 100 != 11 -> 0
            count % 10 in 2..4 && count % 100 !in 12..14 -> 1
            else -> 2
        }
        Language.Spanish -> if (count == 1) 0 else 1
        else -> if (count <= 1) 0 else 1
    }
    return forms[minOf(form, forms.lastIndex)].filled(arrayOf(String.format(Texts.locale, "%,d", count)))
}

fun trCore(french: String): String {
    val whole = Texts.of(french)
    val (head, name) = french.split(" : ", limit = 2).takeIf { it.size == 2 && whole == french } ?: return whole
    return tr("$head : {0}", name).takeIf { Texts.of("$head : {0}") != "$head : {0}" } ?: french
}
