// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.content.Context
import android.content.Intent
import androidx.activity.result.contract.ActivityResultContract
import io.github.spetnaz971.directec.core.Exit
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.SessionRequest
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.data.Options
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject

@Serializable
data class SessionLaunch(
    val gameId: String,
    val name: String,
    val request: SessionRequest,
    val options: Options,
)

@Serializable
data class SessionOutcome(
    val gameId: String,
    val seconds: Long,
    val failure: Failure? = null,
    val findings: List<Finding> = emptyList(),
    val exit: Exit? = null,
    val frameLimit: Int? = null,
    val images: JsonObject = JsonObject(emptyMap()),
) {
    val hasRun: Boolean get() = failure == null && exit?.isCrash != true && findings.none { it.severity == "fatal" }
}

class PlayGame : ActivityResultContract<SessionLaunch, SessionOutcome?>() {
    override fun createIntent(context: Context, input: SessionLaunch): Intent =
        Intent(context, SessionActivity::class.java).putExtra(EXTRA, json.encodeToString(input))

    override fun parseResult(resultCode: Int, intent: Intent?): SessionOutcome? =
        intent?.getStringExtra(EXTRA)?.let { json.decodeFromString(it) }

    companion object {
        private const val EXTRA = "session"

        fun read(intent: Intent): SessionLaunch? = intent.getStringExtra(EXTRA)?.let { json.decodeFromString(it) }

        fun write(outcome: SessionOutcome): Intent = Intent().putExtra(EXTRA, json.encodeToString(outcome))
    }
}
