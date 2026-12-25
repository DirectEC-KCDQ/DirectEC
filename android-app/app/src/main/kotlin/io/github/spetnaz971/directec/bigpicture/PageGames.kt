// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.bigpicture

import io.github.spetnaz971.directec.core.GameStep
import io.github.spetnaz971.directec.core.PageGame
import io.github.spetnaz971.directec.core.PhoneNews
import io.github.spetnaz971.directec.core.SteamEntry
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.data.Download
import io.github.spetnaz971.directec.data.DownloadState
import io.github.spetnaz971.directec.data.steamKey

private fun Download.step(id: Int): GameStep {
    val state = when (val state = state) {
        DownloadState.Waiting, DownloadState.Offline, DownloadState.Preparing -> "waiting"
        is DownloadState.Running -> if (state.isChecking) "checking" else "downloading"
        DownloadState.Paused, is DownloadState.Failed -> "paused"
    }
    val share = if (advance.toWrite > 0) advance.written * 100 / advance.toWrite else 0
    return GameStep(id, state, share.toInt().coerceIn(0, 100))
}

fun pageGames(owned: List<SteamGame>, installed: List<SteamEntry>, downloads: List<Download>, running: Int?): List<PageGame> {
    val coming = downloads.associateBy { it.order.key }
    val present = installed.filter { it.app.isInstalled }.map { it.app.id }.toSet()
    val stepOf = { id: Int ->
        coming[steamKey(id)]?.step(id)
            ?: GameStep(id, if (id == running) "running" else if (id in present) "ready" else "absent")
    }
    val own = owned.map { game ->
        val step = stepOf(game.id)
        PageGame(
            game.id, game.name, game.isShared, game.bought, game.cover, game.banner, game.bytes, game.look, step.state, step.progress,
        )
    }
    val known = owned.map { it.id }.toSet()
    val others = installed.map { it.app }.filter { it.id in present && it.id !in known }.map { app ->
        PageGame(app.id, app.name, bytes = app.bytes, state = stepOf(app.id).state)
    }
    return own + others
}

fun newsOf(before: List<PageGame>?, now: List<PageGame>, speed: Long, speedBefore: Long): PhoneNews? {
    val still = { games: List<PageGame> -> games.map { it.copy(state = "", progress = 0) } }
    if (before == null || still(before) != still(now)) return PhoneNews(games = now, speed = speed)
    val steps = now.filterIndexed { at, game -> game != before[at] }.map { GameStep(it.id, it.state, it.progress) }
    if (steps.isNotEmpty()) return PhoneNews(steps = steps, speed = speed)
    val moving = now.find { it.state == "downloading" }?.takeIf { speed != speedBefore } ?: return null
    return PhoneNews(steps = listOf(GameStep(moving.id, moving.state, moving.progress)), speed = speed)
}
