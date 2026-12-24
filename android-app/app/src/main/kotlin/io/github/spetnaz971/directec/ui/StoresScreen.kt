// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.session.SessionLaunch

private enum class Store(val label: String) {
    Steam("Steam"),
    Epic("Epic Games"),
}

@Composable
fun StoresScreen(model: AppModel, start: (SessionLaunch) -> Unit) {
    var store by rememberSaveable { mutableStateOf(Store.Steam) }
    val header: LazyListScope.() -> Unit = {
        item { ScreenTitle(tr("Boutiques"), onBack = null) }
        item { Choice(Store.entries.map { it to it.label }, store, { store = it }) }
    }
    when (store) {
        Store.Steam -> SteamList(model, start, header)
        Store.Epic -> EpicList(model, start, header)
    }
}
