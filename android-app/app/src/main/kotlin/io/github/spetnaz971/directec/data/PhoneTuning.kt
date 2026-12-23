// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings

internal val gameSpaces = listOf(
    "cn.nubia.gamelauncher",
    "com.samsung.android.game.gamehome",
    "com.samsung.android.game.gametools",
    "com.oplus.games",
    "com.coloros.gamespace",
    "com.oneplus.gamespace",
    "com.miui.securitycenter",
    "com.vivo.gamecube",
    "com.mediatek.duraspeed",
)

class GameSpace(val name: String, val intent: Intent)

fun gameSpaceOf(context: Context): GameSpace? = with(context.packageManager) {
    gameSpaces.firstNotNullOfOrNull { name ->
        val intent = getLaunchIntentForPackage(name) ?: return@firstNotNullOfOrNull null
        val label = resolveActivity(intent, 0)?.activityInfo?.applicationInfo?.loadLabel(this)
        GameSpace(label?.toString() ?: name, intent)
    }
}

fun savesBattery(context: Context): Boolean =
    !context.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(context.packageName)

@SuppressLint("BatteryLife")
fun batteryExclusion(context: Context): Intent =
    if (savesBattery(context)) Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.fromParts("package", context.packageName, null))
    else Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
