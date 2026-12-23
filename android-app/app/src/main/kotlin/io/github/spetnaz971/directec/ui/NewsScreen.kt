// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.BuildConfig
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Article
import io.github.spetnaz971.directec.data.InstallState
import io.github.spetnaz971.directec.data.NewsProblem
import io.github.spetnaz971.directec.data.NewsState
import io.github.spetnaz971.directec.data.isNewer
import io.github.spetnaz971.directec.data.plainText

@Composable
fun NewsScreen(model: AppModel) {
    val state by model.news.state.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { model.refreshNews(isAsked = false) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item {
            ScreenTitle(tr("Actualités"), onBack = null) {
                ActionButton(
                    if (state.isLoading) tr("Recherche…") else tr("Actualiser"), { model.refreshNews(isAsked = true) },
                    isEnabled = !state.isLoading,
                )
            }
            Help(explain(state))
        }
        if (state.articles.isEmpty() && !state.isLoading) {
            item {
                Panel(Modifier.fillMaxWidth(), tr("Rien pour le moment")) {
                    Text(tr("Les nouveautés et les mises à jour de DirectEC apparaîtront ici."))
                }
            }
        }
        items(state.articles, key = Article::id) { ArticlePanel(model, it) }
    }
}

/** How recent the page is, and why it is not more. */
private fun explain(state: NewsState): String {
    val date = state.checkedAt?.let { tr("Vérifié le {0}.", readableDate(it)) }
    val problem = when (state.problem) {
        NewsProblem.Offline -> tr("Hors ligne : voici les dernières actualités connues.")
        NewsProblem.TooManyRequests -> tr("Trop de vérifications en une heure. Réessaie un peu plus tard.")
        NewsProblem.Unavailable -> tr("Les actualités ne sont pas disponibles pour le moment.")
        null -> null
    }
    return listOfNotNull(problem, date).joinToString(" ").ifEmpty { tr("Publiées par DirectEC sur GitHub, sans compte.") }
}

@Composable
private fun ArticlePanel(model: AppModel, article: Article) {
    val links = LocalUriHandler.current
    val states by model.setup.states.collectAsStateWithLifecycle()
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val page = article.page?.takeIf { it.startsWith("https://") }
    val words = article.words(Texts.language.code)
    Panel(Modifier.fillMaxWidth(), words.title) {
        Help(readableDate(article.date))
        plainText(words.text).takeIf(String::isNotEmpty)?.let { Text(it) }
        if (page != null && article.version?.let { isNewer(it, BuildConfig.VERSION_NAME) } == true) {
            Text(tr("Nouvelle version de DirectEC"), style = MaterialTheme.typography.titleMedium)
            ActionButton(tr("Ouvrir la page de téléchargement"), { links.openUri(page) }, isMain = true)
        }
        for (entry in article.files.map { it.component }) {
            val state = states[entry.id]
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Text(tr(entry.name), Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                Help(readableSize(entry.bytes))
                if (installed?.any { it.sha256 == entry.sha256 } == true) {
                    Badge(tr("Installé"))
                } else if (!state.isBusy) {
                    ActionButton(tr("Installer"), { model.install(listOf(entry)) })
                }
            }
            state?.let { InstallProgress(entry.name, it) }
            if (state is InstallState.Failed) ActionButton(tr("Fermer"), { model.setup.dismiss(entry.id) })
        }
    }
}
