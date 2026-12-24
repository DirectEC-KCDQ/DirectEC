// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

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
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.ui.readableShare
import io.github.spetnaz971.directec.ui.readableSize
import io.github.spetnaz971.directec.ui.shareOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val CHANNEL = "downloads"
private const val NOTIFICATION = 2
private const val EVERY_MS = 1_000L
private const val LONGEST_WAKE_MS = 12L * 3_600_000

class DownloadService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var awake: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val downloads = Stores.of(this).downloads
        if (intent?.action == ACTION_PAUSE) {
            downloads.list.value.filter { it.state !is DownloadState.Failed }.forEach { downloads.pause(it.order.key) }
        }
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, tr("Téléchargements"), NotificationManager.IMPORTANCE_LOW),
        )
        show(downloads.list.value)
        if (awake == null) follow(downloads)
        return START_NOT_STICKY
    }

    private fun show(list: List<Download>) {
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0
        ServiceCompat.startForeground(this, NOTIFICATION, notification(list), type)
    }

    private fun follow(downloads: Downloads) {
        awake = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "DirectEC:downloads")
            .apply { acquire(LONGEST_WAKE_MS) }
        scope.launch {
            downloads.list.collect { list ->
                if (list.none { it.state.isPending }) {
                    stopSelf()
                } else {
                    show(list)
                    delay(EVERY_MS)
                }
            }
        }
    }

    override fun onDestroy() {
        awake?.takeIf { it.isHeld }?.release()
        scope.cancel()
    }

    private fun notification(list: List<Download>): Notification {
        val current = list.find { it.state.isActive } ?: list.find { it.state.isPending }
        val state = current?.state
        val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val open = packageManager.getLaunchIntentForPackage(packageName)?.let { PendingIntent.getActivity(this, 0, it, flags) }
        val pause = PendingIntent.getService(this, 1, Intent(this, DownloadService::class.java).setAction(ACTION_PAUSE), flags)
        val builder = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(current?.order?.name ?: getString(R.string.app_name))
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .addAction(Notification.Action.Builder(null, tr("Pause"), pause).build())
        if (current != null && state is DownloadState.Running) {
            val (received, toReceive, written, toWrite) = current.advance
            val shares = listOfNotNull(
                tr("Téléchargé {0}", readableShare(received, toReceive)).takeIf { !state.isChecking },
                tr("Installé {0}", readableShare(written, toWrite)).takeIf { toWrite > 0 && !state.isChecking },
                tr("Vérifié {0}", readableShare(written, toWrite)).takeIf { state.isChecking },
                tr("{0}/s", readableSize(state.speed)).takeIf { state.speed > 0 },
            )
            builder.setContentText(shares.joinToString("  ·  "))
            val share = if (state.isChecking) shareOf(written, toWrite) else shareOf(received, toReceive)
            builder.setProgress(1000, (share * 1000).toInt(), false)
        } else {
            builder.setProgress(0, 0, true)
        }
        return builder.build()
    }

    companion object {
        private const val ACTION_PAUSE = "pause"

        fun start(context: Context) {
            try {
                context.startForegroundService(Intent(context, DownloadService::class.java))
            } catch (_: IllegalStateException) {
            }
        }
    }
}
