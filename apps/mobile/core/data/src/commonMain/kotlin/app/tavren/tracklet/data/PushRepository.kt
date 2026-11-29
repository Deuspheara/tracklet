package app.tavren.tracklet.data

import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.PushPermission
import app.tavren.tracklet.model.PushPlatform
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** Push notifications: asking for them, registering the phone, and choosing which. */
interface PushRepository {
    val status: Flow<PushStatus>

    /** Whether to offer them unprompted: they can be had and nobody has said no thanks. */
    val offered: Flow<Boolean>

    /** Begin keeping the server told of this phone, for the life of the app. */
    fun start()

    /** Ask the person, through the system. */
    fun ask()

    /** Stop offering them unprompted; the settings still do. */
    fun decline()

    suspend fun prefs(): PushPrefs

    suspend fun setPrefs(prefs: PushPrefs)
}

private const val DECLINED = "push-declined"
private const val FIRST_WAIT = 5_000L
private const val LONGEST_WAIT = 5 * 60_000L

class DefaultPushRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val session: SessionRepository,
    private val fetches: Fetches,
    private val device: PushDevice,
    private val vault: Vault,
    private val scope: CoroutineScope
) : PushRepository {
    /** What the server of the person signed in can push to; empty until it has said. */
    private val reachable = MutableStateFlow(emptyList<PushPlatform>())
    private val declined = MutableStateFlow(vault.read(DECLINED) != null)
    private var started = false

    override val status: Flow<PushStatus> = combine(device.here, reachable) { phone, platforms ->
        when {
            phone.platform == null || phone.platform !in platforms -> PushStatus.Unavailable
            phone.permission == PushPermission.Granted -> PushStatus.On
            phone.permission == PushPermission.Denied -> PushStatus.Denied
            else -> PushStatus.Unasked
        }
    }.distinctUntilChanged()

    override val offered: Flow<Boolean> =
        combine(status, declined) { status, no -> status == PushStatus.Unasked && !no }.distinctUntilChanged()

    override fun start() {
        if (started) return
        started = true
        scope.launch {
            // One account's session, however its workspace changes.
            val account = session.state.map { (it as? SessionState.SignedIn)?.account?.id }.distinctUntilChanged()
            combine(account, device.here) { who, phone -> who to phone }
                .distinctUntilChanged()
                .collectLatest { (who, phone) ->
                    if (who == null) {
                        // Signing out ended the registration with its session.
                        reachable.value = emptyList()
                    } else if (phone.platform != null) {
                        tell(phone)
                    }
                }
        }
    }

    /** Learn what the server can do and register, until both are done. */
    private suspend fun tell(phone: PhonePush) {
        var wait = FIRST_WAIT
        while (true) {
            try {
                reachable.value = api.pushPlatforms()
                register(phone)
                return
            } catch (failed: TrackletException) {
                // An older server has no push at all: nothing to ask again about.
                if (failed.failure == Failure.NotFound) return
                delay(wait)
                wait = (wait * 2).coerceAtMost(LONGEST_WAIT)
            }
        }
    }

    /** Tell the server of this phone, where it can reach it and the person allows it. */
    private suspend fun register(phone: PhonePush) {
        val platform = phone.platform ?: return
        val token = phone.token ?: return
        if (platform in reachable.value && phone.permission == PushPermission.Granted) {
            api.registerPush(platform, token, phone.sandbox)
        }
    }

    override fun ask() = device.ask()

    override fun decline() {
        vault.write(DECLINED, "yes")
        declined.value = true
    }

    override suspend fun prefs(): PushPrefs {
        val place = places.require()
        return fetches.owned { api.pushPrefs(place.workspace) }
    }

    override suspend fun setPrefs(prefs: PushPrefs) {
        val place = places.require()
        fetches.owned { api.setPushPrefs(place.workspace, prefs) }
    }
}
