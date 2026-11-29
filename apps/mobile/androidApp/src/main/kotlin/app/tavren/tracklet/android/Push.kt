/**
 * Android's part of push: Firebase, set up from the build's settings, the permission, the token and
 * the channel notifications arrive in. A build without the settings takes no push.
 */
package app.tavren.tracklet.android

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Settings
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import app.tavren.tracklet.model.PushPermission
import app.tavren.tracklet.model.PushPlatform
import app.tavren.tracklet.shared.onSignedOut
import app.tavren.tracklet.shared.pushPermission
import app.tavren.tracklet.shared.pushSupported
import app.tavren.tracklet.shared.pushToken
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.messaging.FirebaseMessaging

/** The channel named in the manifest for what Firebase shows by itself. */
private const val CHANNEL = "inbox"
private const val ASKED = "push.asked"

object Push {
    val built: Boolean get() = BuildConfig.FIREBASE_APP_ID.isNotEmpty()

    fun start(context: Context) {
        val notifications = NotificationManagerCompat.from(context)
        // What was notified belongs to the person who leaves.
        onSignedOut { notifications.cancelAll() }
        if (!built) return
        val options = FirebaseOptions.Builder()
            .setApplicationId(BuildConfig.FIREBASE_APP_ID)
            .setApiKey(BuildConfig.FIREBASE_API_KEY)
            .setProjectId(BuildConfig.FIREBASE_PROJECT_ID)
            .setGcmSenderId(BuildConfig.FIREBASE_SENDER_ID)
            .build()
        FirebaseApp.initializeApp(context, options)
        val channel = NotificationChannel(CHANNEL, "Inbox", NotificationManager.IMPORTANCE_DEFAULT)
        context.getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        pushSupported(PushPlatform.Android, sandbox = false)
    }

    /** Say how things stand, which may have changed in the phone's settings. */
    fun look(activity: MainActivity) {
        if (!built) return
        val permission = when {
            NotificationManagerCompat.from(activity).areNotificationsEnabled() -> PushPermission.Granted
            asked(activity) -> PushPermission.Denied
            else -> PushPermission.Unasked
        }
        pushPermission(permission)
        // The token is asked of Google only once the person wants to be notified.
        if (permission == PushPermission.Granted) {
            FirebaseMessaging.getInstance().token.addOnSuccessListener { pushToken(it) }
        }
    }

    /** Ask through the system's prompt, or open its settings where the prompt no longer shows. */
    fun ask(activity: MainActivity, prompt: () -> Unit) {
        val promptable = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(activity, Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED &&
            (
                !asked(activity) || ActivityCompat.shouldShowRequestPermissionRationale(
                    activity,
                    Manifest.permission.POST_NOTIFICATIONS
                )
                )
        preferences(activity).edit { putBoolean(ASKED, true) }
        if (promptable) {
            prompt()
        } else {
            activity.startActivity(
                Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName)
            )
        }
    }

    private fun asked(context: Context) = preferences(context).getBoolean(ASKED, false)

    private fun preferences(context: Context) = context.getSharedPreferences("push", Context.MODE_PRIVATE)
}
