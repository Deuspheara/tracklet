package app.tavren.tracklet.android

import android.content.Context
import android.os.Build
import android.util.Log
import androidx.credentials.ClearCredentialStateRequest
import androidx.credentials.CreateRestoreCredentialRequest
import androidx.credentials.CreateRestoreCredentialResponse
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetRestoreCredentialOption
import androidx.credentials.RestoreCredential
import androidx.credentials.exceptions.ClearCredentialException
import androidx.credentials.exceptions.CreateCredentialException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.exceptions.GetCredentialProviderConfigurationException
import androidx.credentials.exceptions.NoCredentialException
import androidx.credentials.exceptions.restorecredential.E2eeUnavailableException
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.RestoreKeys
import app.tavren.tracklet.model.TrackletException

private const val TAG = "RestoreKeys"

/** Restore Credentials, which Android has from 9, kept and carried by Google Play services. */
class CredentialRestoreKeys(private val context: Context, defaultServer: String) : RestoreKeys {
    // Only the usual server: a new phone does not know the address of any other.
    override val server = defaultServer.takeIf { Build.VERSION.SDK_INT >= Build.VERSION_CODES.P }

    private val manager by lazy { CredentialManager.create(context) }

    override suspend fun create(options: String): String? {
        if (server == null) return null
        return try {
            val answer = try {
                manager.createCredential(context, CreateRestoreCredentialRequest(options))
            } catch (_: E2eeUnavailableException) {
                // No encrypted cloud backup here: the key still goes over a cable or Wi-Fi.
                manager.createCredential(context, CreateRestoreCredentialRequest(options, false))
            }
            (answer as? CreateRestoreCredentialResponse)?.responseJson
        } catch (failed: CreateCredentialException) {
            Log.w(TAG, "no restore key: ${failed.type}")
            null
        }
    }

    override suspend fun answer(options: String): String? = try {
        val request = GetCredentialRequest(listOf(GetRestoreCredentialOption(options)))
        (manager.getCredential(context, request).credential as? RestoreCredential)?.authenticationResponseJson
    } catch (_: NoCredentialException) {
        null
    } catch (_: GetCredentialProviderConfigurationException) {
        null
    } catch (failed: GetCredentialException) {
        Log.w(TAG, "restore key not read: ${failed.type}")
        throw TrackletException(Failure.Unreachable)
    }

    override suspend fun clear() {
        if (server == null) return
        try {
            val restoreOnly = ClearCredentialStateRequest.TYPE_CLEAR_RESTORE_CREDENTIAL
            manager.clearCredentialState(ClearCredentialStateRequest(restoreOnly))
        } catch (failed: ClearCredentialException) {
            Log.w(TAG, "restore key not cleared: ${failed.type}")
        }
    }
}
