// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings

/**
 * Applications in which makers let the player choose how fast games run. DirectEC is seen as
 * the game it is: nothing else than the player adding it there gives it their fast modes. Each
 * one is also in the manifest, or Android would hide it.
 */
internal val gameSpaces = listOf(
    // RedMagic and nubia.
    "cn.nubia.gamelauncher",
    // Samsung.
    "com.samsung.android.game.gamehome",
    "com.samsung.android.game.gametools",
    // OPPO, Realme and OnePlus.
    "com.oplus.games",
    "com.coloros.gamespace",
    "com.oneplus.gamespace",
    // Xiaomi: Game Turbo is a page of it.
    "com.miui.securitycenter",
    "com.vivo.gamecube",
    // MediaTek.
    "com.mediatek.duraspeed",
)

/** The one of this phone. */
class GameSpace(val name: String, val intent: Intent)

fun gameSpaceOf(context: Context): GameSpace? = with(context.packageManager) {
    gameSpaces.firstNotNullOfOrNull { name ->
        val intent = getLaunchIntentForPackage(name) ?: return@firstNotNullOfOrNull null
        val label = resolveActivity(intent, 0)?.activityInfo?.applicationInfo?.loadLabel(this)
        GameSpace(label?.toString() ?: name, intent)
    }
}

/** Whether Android may slow DirectEC down to save the battery. */
fun savesBattery(context: Context): Boolean =
    !context.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(context.packageName)

/** Asks the player to exclude DirectEC, or shows the list where it already is. */
// Games run for hours, often while another application is shown.
@SuppressLint("BatteryLife")
fun batteryExclusion(context: Context): Intent =
    if (savesBattery(context)) Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.fromParts("package", context.packageName, null))
    else Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
