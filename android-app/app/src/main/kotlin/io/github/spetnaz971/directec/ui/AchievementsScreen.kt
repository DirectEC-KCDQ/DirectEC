// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Achievement
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import java.time.Instant
import java.time.ZoneId

private const val LATEST = 3

private enum class Shown(private val french: String, val holds: (Achievement) -> Boolean) {
    All("Tous", { true }),
    Unlocked("Obtenus", { it.isUnlocked }),
    Locked("À obtenir", { !it.isUnlocked }),
    ;

    val label: String get() = tr(french)
}

private fun dayOf(seconds: Long) = readableDate(Instant.ofEpochSecond(seconds).atZone(ZoneId.systemDefault()).toLocalDate().toString())

/** Null while they are being read. */
@Composable
private fun achievementsOf(model: AppModel, game: Game): List<Achievement>? {
    val achievements by produceState<List<Achievement>?>(null, game.steamApp, game.playedSeconds, Texts.language) {
        value = try {
            model.achievements(game)
        } catch (_: CoreException) {
            emptyList()
        }
    }
    return achievements
}

@Composable
private fun Obtained(achievements: List<Achievement>) {
    val unlocked = achievements.count { it.isUnlocked }
    Text(tr("{0} sur {1}", unlocked, achievements.size), style = MaterialTheme.typography.titleMedium)
    LinearProgressIndicator({ unlocked.toFloat() / achievements.size }, Modifier.fillMaxWidth())
}

/** On the page of a game of Steam. */
@Composable
fun AchievementsPanel(model: AppModel, game: Game) {
    val achievements = achievementsOf(model, game) ?: return
    Panel(Modifier.fillMaxWidth(), tr("Succès Steam")) {
        if (achievements.isEmpty()) {
            Help(tr("Steam les enregistre quand le jeu démarre. Certains jeux n'en ont pas."))
            return@Panel
        }
        Obtained(achievements)
        for (one in achievements.filter { it.isUnlocked }.take(LATEST)) AchievementRow(one)
        ActionButton(tr("Voir tous les succès"), { model.open(Screen.Achievements(game.id)) }, icon = R.drawable.ic_trophy)
    }
}

@Composable
fun AchievementsScreen(model: AppModel, id: String) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    val achievements = achievementsOf(model, game)
    var shown by remember { mutableStateOf(Shown.All) }
    var search by rememberSaveable { mutableStateOf("") }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item { ScreenTitle(tr("Succès Steam"), model::back) }
        if (achievements.isNullOrEmpty()) return@LazyColumn
        item {
            Panel(Modifier.fillMaxWidth(), game.name) {
                Obtained(achievements)
                Choice(Shown.entries.map { it to it.label }, shown, { shown = it })
            }
        }
        if (achievements.size >= LONG_LIST) item(key = "search") { SearchField(search) { search = it } }
        val found = achievements.filter(shown.holds).filter { it.answers(search) }
        if (found.isEmpty() && search.isNotBlank()) item(key = "nothing") { NothingFound(search) }
        items(found, key = { it.id }) { Panel(Modifier.fillMaxWidth()) { AchievementRow(it) } }
    }
}

private val Achievement.isSecret get() = isHidden && !isUnlocked

private fun Achievement.answers(search: String) =
    if (isSecret) isFound(search, tr("Succès caché")) else isFound(search, name, description)

/** A secret one says nothing before it is obtained. */
@Composable
private fun AchievementRow(achievement: Achievement) {
    val isSecret = achievement.isSecret
    val colors = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        Icon(
            painterResource(R.drawable.ic_trophy),
            if (achievement.isUnlocked) tr("Obtenu") else tr("À obtenir"),
            Modifier.size(28.dp),
            tint = if (achievement.isUnlocked) colors.primary else colors.outline,
        )
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(if (isSecret) tr("Succès caché") else achievement.name, style = MaterialTheme.typography.titleMedium)
            val about = if (isSecret) tr("Continue à jouer pour le découvrir.") else achievement.description
            if (about.isNotBlank()) Text(about, style = MaterialTheme.typography.bodyMedium)
            if (achievement.unlockedAt > 0) Help(dayOf(achievement.unlockedAt))
        }
    }
}
