// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import kotlinx.coroutines.launch

const val DISCORD = "https://discord.gg/XXbu2WUKPa"
private const val SERVER = "KCDQ - Android Community"
private const val DISCORD_LOGO_SHAPE = 219f / 32f

@Composable
fun Brand(name: String, onTwice: () -> Unit) {
    val twice by rememberUpdatedState(onTwice)
    val label = tr("Ouvrir Discord")
    val told = Modifier.semantics(mergeDescendants = true) {
        onClick(label) {
            twice()
            true
        }
    }
    BrandFace(name, Modifier.tip(Tip.Discord).pointerInput(Unit) { detectTapGestures(onDoubleTap = { twice() }) }.then(told))
}

@Composable
private fun BrandFace(name: String, modifier: Modifier, ring: Modifier = Modifier) =
    Row(modifier, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Image(painterResource(R.drawable.logo_symbol), null, ring.height(40.dp))
        Text(
            name, style = MaterialTheme.typography.headlineMedium, maxLines = 1,
            overflow = TextOverflow.Ellipsis, autoSize = TextAutoSize.StepBased(16.sp, 25.sp, 1.sp),
        )
    }

@Composable
fun DiscordHost(model: AppModel, anchors: TipAnchors) {
    val sounds = LocalSounds.current
    val brand = anchors.places[Tip.Discord]
    val appeared = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        model.preferences.changeSeenTips(model.preferences.seenTips.value + Tip.Discord.name)
        appeared.animateTo(1f, tween(APPEAR_MS))
    }
    val shade = if (LocalLight.current.isDay) 0.28f else 0.55f
    Box(Modifier.fillMaxSize().drawBehind { drawRect(Color.Black, alpha = shade * appeared.value) }) {
        if (brand != null) Answer(brand)
    }
    val gap = with(LocalDensity.current) { 12.dp.roundToPx() }
    Popup(remember(brand, gap) { Under(brand, gap) }, model::closeDiscord, PopupProperties(focusable = true)) {
        Heard(sounds) {
            val coming = Modifier.graphicsLayer {
                alpha = appeared.value
                translationY = (appeared.value - 1) * 10.dp.toPx()
                scaleX = 0.97f + 0.03f * appeared.value
                scaleY = scaleX
                transformOrigin = TransformOrigin(0.1f, 0f)
            }
            DiscordCard(model::closeDiscord, coming.listened(sounds))
        }
    }
}

@Composable
private fun Answer(place: IntRect) {
    val pressed = remember { Animatable(1f) }
    val ring = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        launch { ring.animateTo(1f, tween(RING_MS)) }
        pressed.animateTo(1f, keyframes {
            durationMillis = PRESS_MS
            0.93f at PRESS_MS * 28 / 100
            1.05f at PRESS_MS * 62 / 100
        })
    }
    val color = MaterialTheme.colorScheme.primary
    val circle = Modifier.drawBehind {
        val radius = 24.dp.toPx() * (0.6f + 0.9f * ring.value)
        if (ring.value < 1f) drawCircle(color, radius, alpha = 0.9f * (1 - ring.value), style = Stroke(2.dp.toPx()))
    }
    val size = with(LocalDensity.current) { DpSize(place.width.toDp(), place.height.toDp()) }
    val face = Modifier.offset { place.topLeft }.size(size).graphicsLayer {
        scaleX = pressed.value
        scaleY = pressed.value
    }
    BrandFace(BRAND, face.clearAndSetSemantics {}, circle)
}

@Composable
private fun DiscordCard(onClose: () -> Unit, modifier: Modifier) {
    val context = LocalContext.current
    val colors = MaterialTheme.colorScheme
    val isDay = LocalLight.current.isDay
    val first = remember { FocusRequester() }
    var isMissing by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { first.requestFocus() }
    Surface(
        modifier.widthIn(CARD_WIDTH, 320.dp).semantics { paneTitle = "Discord" },
        RoundedCornerShape(17.dp),
        if (isDay) colors.surfaceContainer else colors.surfaceContainerHigh,
        colors.onSurface,
        shadowElevation = 12.dp,
    ) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 14.dp)) {
            Image(
                painterResource(if (isDay) R.drawable.discord_logo_black else R.drawable.discord_logo_white), "Discord",
                Modifier.padding(bottom = 9.dp).size(18.dp * DISCORD_LOGO_SHAPE, 18.dp),
            )
            Text(SERVER, style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold))
            Text(
                if (isMissing) tr("Aucune application ne peut ouvrir ce lien.") else tr("Entraide, nouveautés et idées."),
                Modifier.padding(bottom = 9.dp), if (isMissing) colors.error else colors.onSurfaceVariant,
                style = MaterialTheme.typography.bodySmall,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Choice(tr("Rejoindre"), colors.primary, colors.onPrimary, Modifier.focusRequester(first)) {
                    if (context.show(DISCORD)) onClose() else isMissing = true
                }
                Choice(tr("Fermer"), if (isDay) colors.surfaceContainerHigh else colors.surfaceContainerHighest, colors.onSurface, onClick = onClose)
            }
        }
    }
}

@Composable
private fun Choice(text: String, color: Color, ink: Color, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val frame = modifier.focusFrame(source, CircleShape).height(36.dp)
    Surface(onClick, frame, shape = CircleShape, color = color, contentColor = ink, interactionSource = source) {
        Box(Modifier.padding(horizontal = 18.dp), Alignment.Center) {
            Text(text, maxLines = 1, style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold))
        }
    }
}

class Under(private val place: IntRect?, private val gap: Int) : PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: IntRect,
        windowSize: IntSize,
        layoutDirection: LayoutDirection,
        popupContentSize: IntSize,
    ): IntOffset {
        val room = IntOffset(windowSize.width - popupContentSize.width, windowSize.height - popupContentSize.height)
        if (place == null) return IntOffset(room.x / 2, room.y / 2)
        return IntOffset(place.left.coerceIn(0, maxOf(room.x, 0)), (place.bottom + gap).coerceIn(0, maxOf(room.y, 0)))
    }
}

const val BRAND = "DirectEC"
private val CARD_WIDTH = 244.dp
private const val APPEAR_MS = 240
private const val PRESS_MS = 380
private const val RING_MS = 600
