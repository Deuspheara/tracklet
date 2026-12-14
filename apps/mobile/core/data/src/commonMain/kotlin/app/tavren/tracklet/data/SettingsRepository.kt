package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.DeletionAnswer
import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.onCompletion
import kotlinx.coroutines.flow.onStart
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/** What the server keeps of a person's choices, and where they are signed in. */
interface SettingsRepository {
    /** How notifications are mailed, with what waits to be sent; null until received. */
    val mail: Flow<MailPrefs?>

    suspend fun refreshMail(force: Boolean = false)

    suspend fun setMail(prefs: MailPrefs)

    /** Asked of the server each time: an old list would be no use. */
    suspend fun devices(): List<Device>

    suspend fun signOutDevice(id: String)

    /** Asked of the server each time: credits are spent elsewhere too. */
    suspend fun accountPlan(): AccountPlan?

    /** What deleting the account would do; asked of the server each time. */
    suspend fun deletionPreview(): DeletionPreview

    suspend fun requestDeletionCode()

    /** Deletes the account. On [DeletionAnswer.Deleted] the session is over, here too. */
    suspend fun deleteAccount(code: String, workspaces: List<String>): DeletionAnswer
}

class DefaultSettingsRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val outbox: Outbox,
    private val watched: Watched
) : SettingsRepository {
    override val mail: Flow<MailPrefs?> = places.watch<MailPrefs?>(null) { place ->
        combine(place.store.answer(Kept.MAIL_PREFS), place.store.pending()) { kept, pending ->
            overlaid(kept?.let(::read), pending)
        }
    }.onStart { watched.addAnswer(Kept.MAIL_PREFS) { refreshMail() } }
        .onCompletion { watched.removeAnswer(Kept.MAIL_PREFS) }

    override suspend fun refreshMail(force: Boolean) = fetches.refresh(Kept.MAIL_PREFS, Fresh.BROWSE, force) { place ->
        val prefs = api.mailPrefs(place.workspace, place.account)
        place.store.saveAnswer(Kept.MAIL_PREFS, Json.encodeToString(MailPrefs.serializer(), prefs), fetches.time())
    }

    override suspend fun setMail(prefs: MailPrefs) = outbox.add(Change.SetMailPrefs(prefs))

    override suspend fun devices(): List<Device> = fetches.owned { api.devices() }

    override suspend fun signOutDevice(id: String) = fetches.owned { api.signOutDevice(id) }

    override suspend fun accountPlan(): AccountPlan? = fetches.owned { api.accountPlan() }

    override suspend fun deletionPreview(): DeletionPreview = fetches.owned { api.accountDeletion() }

    override suspend fun requestDeletionCode() = fetches.owned { api.requestDeletionCode() }

    override suspend fun deleteAccount(code: String, workspaces: List<String>): DeletionAnswer =
        fetches.owned { api.deleteAccount(code, workspaces) }

    private fun read(kept: String): MailPrefs? = try {
        Json.decodeFromString(MailPrefs.serializer(), kept)
    } catch (_: SerializationException) {
        null
    }
}

/** The last choice waiting to be sent stands for what the server has. */
internal fun overlaid(kept: MailPrefs?, pending: List<PendingChange>): MailPrefs? =
    pending.map { it.change }.filterIsInstance<Change.SetMailPrefs>().lastOrNull()?.prefs ?: kept
