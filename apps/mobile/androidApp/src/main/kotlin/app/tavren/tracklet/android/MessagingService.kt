package app.tavren.tracklet.android

import app.tavren.tracklet.shared.pushToken
import com.google.firebase.messaging.FirebaseMessagingService

/**
 * Firebase shows a notification by itself while the app is away. In front, the app follows the
 * server's changes and shows them in its screens: nothing more is shown here.
 */
class MessagingService : FirebaseMessagingService() {
    override fun onNewToken(token: String) = pushToken(token)
}
