package dev.lowderplay.lowfi

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

internal object Credentials {
    private const val ALIAS = "dev.lowderplay.lowfi.login"
    private const val STORE = "AndroidKeyStore"
    private const val IV_BYTES = 12

    private fun getKey(): SecretKey {
        val store = KeyStore.getInstance(STORE).apply { load(null) }
        val existing = store.getKey(ALIAS, null) as? SecretKey
        if (existing != null) return existing
        val params = KeyGenParameterSpec.Builder(
            ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        ).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE).run {
            init(params)
            generateKey()
        }
    }

    @Synchronized
    fun access(context: Context, account: String, password: String?): String? {
        require(account.isNotBlank())
        val prefs = context.getSharedPreferences("login", Context.MODE_PRIVATE)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        when (password) {
            null -> {
                val encoded = prefs.getString(account, null) ?: return null
                val data = Base64.decode(encoded, Base64.NO_WRAP)
                cipher.init(Cipher.DECRYPT_MODE, getKey(), GCMParameterSpec(128, data, 0, IV_BYTES))
                cipher.updateAAD(account.toByteArray())
                return String(cipher.doFinal(data, IV_BYTES, data.size - IV_BYTES), Charsets.UTF_8)
            }
            "" -> check(prefs.edit().remove(account).commit())
            else -> {
                cipher.init(Cipher.ENCRYPT_MODE, getKey())
                cipher.updateAAD(account.toByteArray())
                check(cipher.iv.size == IV_BYTES)
                val data = cipher.iv + cipher.doFinal(password.toByteArray())
                check(prefs.edit().putString(account, Base64.encodeToString(data, Base64.NO_WRAP)).commit())
            }
        }
        return null
    }
}
