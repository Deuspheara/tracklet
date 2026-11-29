package app.tavren.tracklet.data

import app.tavren.tracklet.model.PushPermission
import app.tavren.tracklet.model.PushPlatform
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** What the phone says of itself and push. */
data class PhonePush(
    /** Null where the app cannot take pushes: a build without the keys for it. */
    val platform: PushPlatform? = null,
    val sandbox: Boolean = false,
    val permission: PushPermission = PushPermission.Unasked,
    /** What the system's push service calls this installed app. */
    val token: String? = null
)

/**
 * Where the platform's part (Swift, or the Android app) and the shared code meet for push: the
 * platform reports what the system tells it, and is asked to ask the person.
 */
class PushDevice {
    private val state = MutableStateFlow(PhonePush())
    val here = state.asStateFlow()

    private val wanted = MutableSharedFlow<Unit>(extraBufferCapacity = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    /** Each time the person is to be asked for permission. */
    val asks = wanted.asSharedFlow()

    fun supports(platform: PushPlatform, sandbox: Boolean) =
        state.update { it.copy(platform = platform, sandbox = sandbox) }

    fun permission(permission: PushPermission) = state.update { it.copy(permission = permission) }

    fun token(token: String) = state.update { it.copy(token = token) }

    fun ask() {
        wanted.tryEmit(Unit)
    }
}
