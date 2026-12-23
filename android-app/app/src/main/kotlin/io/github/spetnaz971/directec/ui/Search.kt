// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.comparable

/** Lists shorter than this are seen at a glance. */
const val LONG_LIST = 9

/** Whether each word of [search] is in one of these [texts], whatever the case and the accents. */
fun isFound(search: String, vararg texts: String?): Boolean {
    val words = search.split(' ').map(::comparable).filter { it.isNotEmpty() }
    val known = texts.filterNotNull().map(::comparable)
    return words.all { word -> known.any { word in it } }
}

@Composable
fun SearchField(search: String, onChange: (String) -> Unit) {
    val focus = LocalFocusManager.current
    OutlinedTextField(
        search,
        onChange,
        Modifier.fillMaxWidth(),
        placeholder = { Text(tr("Rechercher")) },
        leadingIcon = { Icon(painterResource(R.drawable.ic_search), null, Modifier.size(22.dp)) },
        trailingIcon = {
            if (search.isNotEmpty()) {
                IconButton({ onChange("") }) {
                    Icon(painterResource(R.drawable.ic_clear), tr("Effacer la recherche"), Modifier.size(22.dp))
                }
            }
        },
        singleLine = true,
        shape = MaterialTheme.shapes.medium,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        // The list was already filtered: this hides the keyboard.
        keyboardActions = KeyboardActions { focus.clearFocus() },
    )
}

@Composable
fun NothingFound(search: String) = Help(tr("Aucun résultat pour « {0} ».", search.trim()))
