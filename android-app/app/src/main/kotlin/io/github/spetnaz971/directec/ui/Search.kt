// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.comparable

const val LONG_LIST = 9

fun isFound(search: String, vararg texts: String?): Boolean {
    val words = search.split(' ').map(::comparable).filter { it.isNotEmpty() }
    val known = texts.filterNotNull().map(::comparable)
    return words.all { word -> known.any { word in it } }
}

@Composable
fun SearchField(search: TextFieldState) {
    val focus = LocalFocusManager.current
    val scheme = MaterialTheme.colorScheme
    val source = remember { MutableInteractionSource() }
    val clear = remember { MutableInteractionSource() }
    var isAsked by remember { mutableStateOf(false) }
    TextField(
        search,
        Modifier.fillMaxWidth().kept(source).crossed { isAsked = it }.fieldFrame(source, CircleShape),
        interactionSource = source,
        placeholder = { Text(tr("Rechercher")) },
        leadingIcon = { Icon(painterResource(R.drawable.ic_search), null, Modifier.padding(start = 6.dp).size(20.dp)) },
        trailingIcon = {
            if (search.text.isNotEmpty()) {
                IconButton({ search.clearText() }, Modifier.focusFrame(clear, CircleShape, growth = 1f), interactionSource = clear) {
                    Icon(painterResource(R.drawable.ic_clear), tr("Effacer la recherche"), Modifier.size(22.dp))
                }
            }
        },
        lineLimits = TextFieldLineLimits.SingleLine,
        shape = CircleShape,
        colors = TextFieldDefaults.colors(
            focusedContainerColor = scheme.surfaceContainerHigh,
            unfocusedContainerColor = scheme.surfaceContainer,
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
            focusedLeadingIconColor = scheme.primary,
        ),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search, showKeyboardOnFocus = isAsked || isTouched()),
        onKeyboardAction = { focus.clearFocus() },
    )
}

@Composable
fun NothingFound(search: String) = Help(tr("Aucun résultat pour « {0} ».", search.trim()))
