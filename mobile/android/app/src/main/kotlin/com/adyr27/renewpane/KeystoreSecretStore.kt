package com.adyr27.renewpane

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Hardware-backed AndroidKeyStore AES-256-GCM secret storage.
 * Stores allowlisted secrets in a tiny encrypted JSON blob (iv[12] || ciphertext+tag)
 * at filesDir/rp_secrets.bin. Zero plaintext secrets in SQLite or SharedPreferences.
 */
object KeystoreSecretStore {
    private const val KEY_ALIAS = "com.adyr27.renewpane.secrets_v2"
    private const val ANDROID_KEYSTORE = "AndroidKeyStore"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val IV_LENGTH = 12
    private const val TAG_LENGTH_BITS = 128
    private const val FILE_NAME = "rp_secrets.bin"

    private val ALLOWED_KEYS = setOf(
        "e2e_recovery_mnemonic",
        "webdav_password",
        "vault_saf_uri",
    )

    private fun isAllowed(key: String): Boolean = ALLOWED_KEYS.contains(key)

    private fun getOrCreateKey(): SecretKey {
        val ks = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
        val existing = ks.getKey(KEY_ALIAS, null)
        if (existing is SecretKey) return existing

        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()

        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        gen.init(spec)
        return gen.generateKey()
    }

    private fun secretFile(context: Context): File = File(context.filesDir, FILE_NAME)

    @Synchronized
    private fun loadMap(context: Context): JSONObject {
        val file = secretFile(context)
        if (!file.exists()) return JSONObject()
        return try {
            val raw = file.readBytes()
            if (raw.size <= IV_LENGTH + 16) return JSONObject()
            val iv = raw.copyOfRange(0, IV_LENGTH)
            val ct = raw.copyOfRange(IV_LENGTH, raw.size)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(TAG_LENGTH_BITS, iv))
            val plaintext = cipher.doFinal(ct)
            JSONObject(String(plaintext, Charsets.UTF_8))
        } catch (_: Exception) {
            JSONObject()
        }
    }

    @Synchronized
    private fun saveMap(context: Context, map: JSONObject): Boolean {
        return try {
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
            val iv = cipher.iv
            val ct = cipher.doFinal(map.toString().toByteArray(Charsets.UTF_8))
            val out = ByteArray(iv.size + ct.size)
            System.arraycopy(iv, 0, out, 0, iv.size)
            System.arraycopy(ct, 0, out, iv.size, ct.size)
            val tmp = File(context.filesDir, "$FILE_NAME.tmp")
            tmp.writeBytes(out)
            val target = secretFile(context)
            if (!tmp.renameTo(target)) {
                target.writeBytes(out)
                tmp.delete()
            }
            true
        } catch (_: Exception) {
            false
        }
    }

    fun store(context: Context, key: String, value: String): Boolean {
        if (!isAllowed(key)) return false
        val map = loadMap(context)
        map.put(key, value)
        return saveMap(context, map)
    }

    fun read(context: Context, key: String): String? {
        if (!isAllowed(key)) return null
        val map = loadMap(context)
        return if (map.has(key) && !map.isNull(key)) map.getString(key) else null
    }

    fun delete(context: Context, key: String): Boolean {
        if (!isAllowed(key)) return false
        val map = loadMap(context)
        if (!map.has(key)) return true
        map.remove(key)
        return saveMap(context, map)
    }
}
