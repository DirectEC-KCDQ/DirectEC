// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val STORE = "AndroidKeyStore"
private const val ALIAS = "stores"
private const val CIPHER = "AES/GCM/NoPadding"
private const val MARK_BYTES = 12
private const val SEAL_BITS = 128

class Vault(private val folder: File, private val key: () -> SecretKey = ::phoneKey) {
    suspend fun write(name: String, secret: String) = withContext(Dispatchers.IO) {
        val cipher = Cipher.getInstance(CIPHER)
        try {
            cipher.init(Cipher.ENCRYPT_MODE, key())
            cipher.updateAAD(name.encodeToByteArray())
            val sealed = cipher.iv + cipher.doFinal(secret.encodeToByteArray())
            folder.mkdirs()
            val part = File(folder, "$name.part")
            part.writeBytes(sealed)
            if (!part.renameTo(File(folder, name))) throw IOException("cannot write the secret")
        } catch (error: GeneralSecurityException) {
            throw IOException("cannot encrypt the secret", error)
        }
    }

    suspend fun read(name: String): String? = withContext(Dispatchers.IO) {
        val file = File(folder, name)
        if (!file.exists()) return@withContext null
        try {
            val sealed = file.readBytes()
            if (sealed.size <= MARK_BYTES) return@withContext null
            val cipher = Cipher.getInstance(CIPHER)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(SEAL_BITS, sealed, 0, MARK_BYTES))
            cipher.updateAAD(name.encodeToByteArray())
            cipher.doFinal(sealed, MARK_BYTES, sealed.size - MARK_BYTES).decodeToString()
        } catch (_: GeneralSecurityException) {
            null
        } catch (_: IOException) {
            null
        }
    }

    suspend fun erase(name: String) = withContext(Dispatchers.IO) {
        File(folder, name).delete()
        Unit
    }
}

private fun phoneKey(): SecretKey {
    val store = KeyStore.getInstance(STORE).apply { load(null) }
    (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
    val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
    val description = KeyGenParameterSpec.Builder(ALIAS, purposes)
        .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
        .setKeySize(256)
        .build()
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE).apply { init(description) }.generateKey()
}
