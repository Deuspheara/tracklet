/**
 * What the platforms' parts of push say to the shared code and hear from it: iOS from Swift, the
 * Android app from its activity and messaging service.
 */
package app.tavren.tracklet.shared

import app.tavren.tracklet.data.PushDevice
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.model.PushPermission
import app.tavren.tracklet.model.PushPlatform
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import org.koin.mp.KoinPlatformTools

private fun koin() = KoinPlatformTools.defaultContext().get()

private fun device(): PushDevice = koin().get()

/** This build can take pushes. `sandbox` for an iOS development build. */
fun pushSupported(platform: PushPlatform, sandbox: Boolean) = device().supports(platform, sandbox)

fun pushPermission(permission: PushPermission) = device().permission(permission)

fun pushToken(token: String) = device().token(token)

/** Each time the person is to be asked for permission. */
fun pushAsks(): Flow<Unit> = device().asks

/** Calls `leave` each time nobody is signed in any more: what was notified is theirs. */
fun onSignedOut(leave: () -> Unit) {
    val session: SessionRepository = koin().get()
    MainScope().launch {
        session.state.map { it == SessionState.SignedOut }.distinctUntilChanged().collect { out ->
            if (out) leave()
        }
    }
}
