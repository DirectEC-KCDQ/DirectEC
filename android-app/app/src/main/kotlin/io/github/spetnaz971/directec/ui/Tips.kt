// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.roundToIntRect
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.core.tr

/** Two short lessons, told as the player comes across what they are about. */
enum class Lesson(private val french: String) {
    Launch("Lancer un jeu"),
    Discover("Découvrir DirectEC"),
    ;

    val title: String get() = tr(french)
}

/** Shown once, in this order when several are on the same screen. */
enum class Tip(val lesson: Lesson, private val french: String) {
    Navigate(
        Lesson.Discover,
        "Tout est là : tes jeux, Steam, les composants, Direct'Doctor et les réglages. À la manette, la croix déplace le cadre orange, A valide et B revient.",
    ),
    AddGame(Lesson.Launch, "Commence ici pour ajouter un jeu Windows, celui de ton choix, avec son fichier .exe."),
    Browse(
        Lesson.Launch,
        "Choisis le dossier entier du jeu, pas seulement le .exe : DirectEC trouve le programme et lit ses données.",
    ),
    Play(
        Lesson.Launch,
        "Un bouton suffit. La première fois, Windows se prépare pendant quelques instants. En jeu, la barre latérale s'ouvre avec le geste Retour, ou Select et Start ensemble.",
    ),
    Cover(Lesson.Discover, "La pochette est trouvée toute seule. Touche-la pour mettre la tienne."),
    Power(
        Lesson.Discover,
        "Batterie, Équilibré ou Performances, et une limite d'images par seconde : le reste est déjà réglé pour ton téléphone et ce jeu.",
    ),
    Components(
        Lesson.Discover,
        "Pilotes, traducteurs et DirectX : plusieurs versions peuvent cohabiter. Importe les tiennes en .zip, .wcp, .tar.zst ou .so.",
    ),
    Doctor(
        Lesson.Discover,
        "Un jeu plante ? Direct'Doctor cherche la cause et la corrige, sans Internet. Garde une copie de tes sauvegardes avant de le laisser toucher aux fichiers d'un jeu.",
    ),
    ;

    val text: String get() = tr(french)
}

/** Where the tips point at, on the screen shown now. */
class TipAnchors {
    val places = mutableStateMapOf<Tip, IntRect>()
}

val LocalTipAnchors = compositionLocalOf { TipAnchors() }

/** Gives [tip] something to point at. */
@Composable
fun Modifier.tip(tip: Tip): Modifier {
    val anchors = LocalTipAnchors.current
    DisposableEffect(tip) { onDispose { anchors.places.remove(tip) } }
    return onGloballyPositioned {
        val place = it.boundsInWindow().roundToIntRect()
        // Scrolled away: its turn will come.
        if (place.isEmpty) anchors.places.remove(tip) else anchors.places[tip] = place
    }
}

/** The next tip among those that have something to point at. */
fun nextTip(present: Set<Tip>, seen: Set<String>): Tip? = Tip.entries.find { it in present && it.name !in seen }

/** Shows one tip at a time over the screen. */
@Composable
fun TipHost(model: AppModel, anchors: TipAnchors) {
    val seen by model.preferences.seenTips.collectAsStateWithLifecycle()
    val tip = nextTip(anchors.places.keys, seen) ?: return
    val place = anchors.places[tip] ?: return
    val gap = with(LocalDensity.current) { 10.dp.roundToPx() }
    val hide = { names: Collection<String> -> model.preferences.changeSeenTips(seen + names) }
    Popup(
        remember(place, gap) { Beside(place, gap) },
        onDismissRequest = { hide(listOf(tip.name)) },
        properties = PopupProperties(focusable = true, dismissOnClickOutside = false),
    ) {
        Bubble(tip, { hide(listOf(tip.name)) }, { hide(Tip.entries.map { it.name }) })
    }
}

@Composable
private fun Bubble(tip: Tip, onRead: () -> Unit, onSkip: () -> Unit) {
    val first = remember { FocusRequester() }
    LaunchedEffect(tip) { first.requestFocus() }
    val steps = Tip.entries.filter { it.lesson == tip.lesson }
    val colors = MaterialTheme.colorScheme
    Surface(
        Modifier.widthIn(max = 360.dp),
        MaterialTheme.shapes.large,
        colors.surfaceContainerHigh,
        border = BorderStroke(2.dp, colors.primary),
        shadowElevation = 12.dp,
    ) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(10.dp)) {
            Text(
                "${tip.lesson.title}  ${steps.indexOf(tip) + 1}/${steps.size}",
                style = MaterialTheme.typography.labelLarge,
                color = colors.primary,
            )
            Text(tip.text, style = MaterialTheme.typography.bodyMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                ActionButton(tr("Compris"), onRead, Modifier.focusRequester(first), isMain = true)
                ActionButton(tr("Tout passer"), onSkip)
            }
        }
    }
}

/** Under what it explains, else above, else next to it; always whole. */
class Beside(private val place: IntRect, private val gap: Int) : PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: IntRect,
        windowSize: IntSize,
        layoutDirection: LayoutDirection,
        popupContentSize: IntSize,
    ): IntOffset {
        val (width, height) = popupContentSize
        val right = (windowSize.width - width - gap).coerceAtLeast(gap)
        val bottom = (windowSize.height - height - gap).coerceAtLeast(gap)
        val x = (place.center.x - width / 2).coerceIn(gap, right)
        val y = (place.center.y - height / 2).coerceIn(gap, bottom)
        return when {
            place.bottom + gap <= bottom -> IntOffset(x, place.bottom + gap)
            place.top - gap - height >= gap -> IntOffset(x, place.top - gap - height)
            place.right + gap <= right -> IntOffset(place.right + gap, y)
            place.left - gap - width >= gap -> IntOffset(place.left - gap - width, y)
            else -> IntOffset(right, bottom)
        }
    }
}
