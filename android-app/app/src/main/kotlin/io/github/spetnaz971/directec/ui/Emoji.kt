// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.animation.ValueAnimator
import android.graphics.drawable.AnimatedImageDrawable
import android.widget.ImageView
import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.spetnaz971.directec.R

/** Animated emojis, made by `tools/brand/emojis.py`. */
enum class Emoji(
    @param:DrawableRes val picture: Int,
    /** Sharp up to there. */
    val size: Dp,
    /** Those that stay on the screen come to rest; the others last as long as what they tell. */
    val repeats: Int,
) {
    Loading(R.drawable.emoji_loading, 42.dp, AnimatedImageDrawable.REPEAT_INFINITE),
    Launch(R.drawable.emoji_launch, 70.dp, AnimatedImageDrawable.REPEAT_INFINITE),
    Shaders(R.drawable.emoji_shaders, 88.dp, AnimatedImageDrawable.REPEAT_INFINITE),
    Setup(R.drawable.emoji_setup, 56.dp, AnimatedImageDrawable.REPEAT_INFINITE),
    Hot(R.drawable.emoji_hot, 36.dp, AnimatedImageDrawable.REPEAT_INFINITE),
    Blocked(R.drawable.emoji_blocked, 36.dp, 3),
    Settings(R.drawable.emoji_settings, 36.dp, 0),
    New(R.drawable.emoji_new, 36.dp, 2),
}

/** Only an ornament: the text beside it says the same to those who do not see it. */
@Composable
fun EmojiView(emoji: Emoji, modifier: Modifier = Modifier, size: Dp = emoji.size) = key(emoji) {
    AndroidView(
        factory = { context ->
            ImageView(context).apply {
                setImageResource(emoji.picture)
                val animation = drawable as? AnimatedImageDrawable
                animation?.repeatCount = emoji.repeats
                // The player may have removed the animations of the phone.
                if (ValueAnimator.areAnimatorsEnabled()) animation?.start()
            }
        },
        modifier = modifier.size(size).clearAndSetSemantics {},
        onRelease = { (it.drawable as? AnimatedImageDrawable)?.stop() },
    )
}
