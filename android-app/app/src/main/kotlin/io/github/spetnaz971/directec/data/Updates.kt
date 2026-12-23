// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.content.pm.Signature
import androidx.core.content.ContextCompat
import androidx.core.content.IntentCompat
import io.github.spetnaz971.directec.BuildConfig
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

private const val ANSWER = "${BuildConfig.APPLICATION_ID}.UPDATE_ANSWER"

/** Why an update was refused. */
enum class UpdateProblem { Unreachable, Incomplete, NotOurs, Refused }

sealed interface UpdateState {
    data object Unknown : UpdateState

    data object Searching : UpdateState

    data object Current : UpdateState

    data class Available(val update: Update) : UpdateState

    data class Downloading(val bytes: Long, val total: Long) : UpdateState

    /** Android asks the player. */
    data object Installing : UpdateState

    data class Failed(val problem: UpdateProblem) : UpdateState
}

/** Hexadecimal, as GitHub writes it. */
fun sha256Of(file: File): String {
    val digest = MessageDigest.getInstance("SHA-256")
    file.inputStream().use { input ->
        val buffer = ByteArray(1 shl 16)
        while (true) {
            val count = input.read(buffer)
            if (count < 0) break
            digest.update(buffer, 0, count)
        }
    }
    return digest.digest().joinToString("") { "%02x".format(it) }
}

private fun signersOf(info: PackageInfo?): Set<Signature> = info?.signingInfo?.apkContentsSigners.orEmpty().toSet()

/** Whether [apk] is DirectEC, made by the same hands. */
private fun isOurs(context: Context, apk: File): Boolean {
    val packages = context.packageManager
    val flags = PackageManager.GET_SIGNING_CERTIFICATES
    val offered = packages.getPackageArchiveInfo(apk.path, flags)
    val own = signersOf(packages.getPackageInfo(context.packageName, flags))
    return offered?.packageName == context.packageName && own.isNotEmpty() && signersOf(offered) == own
}

/** Replaces DirectEC by its last version, once the player and Android agree. */
class Updates(
    private val context: Context,
    private val news: News,
    private val version: String = BuildConfig.VERSION_NAME,
    private val isOurs: (File) -> Boolean = { isOurs(context, it) },
    private val install: suspend (File) -> Boolean = { installPackage(context, it) },
) {
    private val mutableState = MutableStateFlow<UpdateState>(UpdateState.Unknown)
    val state: StateFlow<UpdateState> = mutableState.asStateFlow()

    suspend fun search() {
        mutableState.value = UpdateState.Searching
        news.refresh(isAsked = true)
        val update = news.update
        mutableState.value = when {
            update != null && isNewer(update.version, version) -> UpdateState.Available(update)
            news.state.value.problem != null -> UpdateState.Failed(UpdateProblem.Unreachable)
            else -> UpdateState.Current
        }
    }

    /** Returns whether the file was received and accepted. */
    suspend fun fetch(update: Update): Boolean {
        val file = File(context.cacheDir, "update/${update.sha256}.apk")
        val problem = try {
            mutableState.value = UpdateState.Downloading(0, update.bytes)
            download(update.url, file) { mutableState.value = UpdateState.Downloading(it, update.bytes) }
            withContext(Dispatchers.IO) {
                when {
                    sha256Of(file) != update.sha256 -> UpdateProblem.Incomplete
                    !isOurs(file) -> UpdateProblem.NotOurs
                    else -> null
                }
            }
        } catch (_: IOException) {
            UpdateProblem.Unreachable
        }
        if (problem != null) {
            file.delete()
            mutableState.value = UpdateState.Failed(problem)
            return false
        }
        mutableState.value = UpdateState.Installing
        return true
    }

    /** DirectEC is closed by Android when it succeeds. */
    suspend fun install(update: Update) {
        val file = File(context.cacheDir, "update/${update.sha256}.apk")
        val isInstalled = try {
            install(file)
        } catch (_: IOException) {
            false
        }
        mutableState.value = if (isInstalled) UpdateState.Current else UpdateState.Failed(UpdateProblem.Refused)
    }
}

private suspend fun installPackage(context: Context, apk: File): Boolean {
    val installer = context.packageManager.packageInstaller
    val id = withContext(Dispatchers.IO) {
        val parameters = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        parameters.setAppPackageName(context.packageName)
        installer.createSession(parameters).also { id ->
            installer.openSession(id).use { session ->
                session.openWrite("base.apk", 0, apk.length()).use { output ->
                    apk.inputStream().use { it.copyTo(output) }
                    session.fsync(output)
                }
            }
        }
    }
    return suspendCancellableCoroutine { result ->
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(receiving: Context, answer: Intent) {
                val status = answer.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
                if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    val question = IntentCompat.getParcelableExtra(answer, Intent.EXTRA_INTENT, Intent::class.java)
                    question?.let { context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                } else {
                    context.unregisterReceiver(this)
                    if (result.isActive) result.resumeWith(Result.success(status == PackageInstaller.STATUS_SUCCESS))
                }
            }
        }
        ContextCompat.registerReceiver(context, receiver, IntentFilter(ANSWER), ContextCompat.RECEIVER_NOT_EXPORTED)
        // Android writes its answer in it, which it can only do if it may be changed.
        val answer = PendingIntent.getBroadcast(
            context, id, Intent(ANSWER).setPackage(context.packageName),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE,
        )
        installer.openSession(id).use { it.commit(answer.intentSender) }
    }
}
