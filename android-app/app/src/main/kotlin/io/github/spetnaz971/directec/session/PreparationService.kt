// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.ServiceCompat
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.NativeCore
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.tr
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

private const val EVERY_MS = 1_000L

@Serializable
data class Preparation(@SerialName("is_code") val isCode: Boolean, val done: Int, val total: Int)

class PreparationService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val name = intent?.getStringExtra(EXTRA_NAME)
        val request = intent?.getStringExtra(EXTRA_REQUEST)
        val phone = intent?.getStringExtra(EXTRA_PHONE)
        if (name == null || request == null || phone == null) {
            stop()
            return START_NOT_STICKY
        }
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0
        ServiceCompat.startForeground(this, NOTIFICATION, notificationOf(this, name, null), type)
        thread(name = "preparation") {
            NativeCore.stopPreparing()
            NativeCore.prepareGame(request, phone)
            stopSelf(startId)
        }
        scope.launch {
            val manager = getSystemService(NotificationManager::class.java)
            val power = getSystemService(PowerManager::class.java)
            while (true) {
                delay(EVERY_MS)
                if (power.currentThermalStatus >= PowerManager.THERMAL_STATUS_SEVERE) stop()
                val progress = json.decodeFromString<Preparation>(NativeCore.preparation())
                manager.notify(NOTIFICATION, notificationOf(this@PreparationService, name, progress))
            }
        }
        return START_NOT_STICKY
    }

    private fun stop() {
        thread(name = "preparation-end") { NativeCore.stopPreparing() }
    }

    override fun onTaskRemoved(rootIntent: Intent?) = stop()

    override fun onDestroy() = scope.cancel()

    companion object {
        private const val CHANNEL = "preparation"
        private const val NOTIFICATION = 3
        private const val EXTRA_NAME = "name"
        private const val EXTRA_REQUEST = "request"
        private const val EXTRA_PHONE = "phone"

        fun start(context: Context, launch: SessionLaunch, phone: Phone) {
            if (context.getSystemService(PowerManager::class.java).isPowerSaveMode) return
            val intent = Intent(context, PreparationService::class.java)
                .putExtra(EXTRA_NAME, launch.name)
                .putExtra(EXTRA_REQUEST, json.encodeToString(launch.request.copy(epic = null)))
                .putExtra(EXTRA_PHONE, json.encodeToString(phone))
            context.startForegroundService(intent)
        }

        internal fun notificationOf(context: Context, name: String, progress: Preparation?): Notification {
            context.getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(CHANNEL, tr("Préparation des jeux"), NotificationManager.IMPORTANCE_LOW),
            )
            val stop = PendingIntent.getService(
                context, 2, Intent(context, PreparationService::class.java),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            val text = tr("Le code et les shaders seront prêts pour la prochaine partie.")
            val total = progress?.total ?: 0
            return Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(tr("{0} se prépare", name))
                .setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text))
                .setProgress(total, progress?.done ?: 0, total == 0)
                .setOnlyAlertOnce(true)
                .setOngoing(true)
                .addAction(Notification.Action.Builder(null, tr("Arrêter"), stop).build())
                .build()
        }
    }
}
