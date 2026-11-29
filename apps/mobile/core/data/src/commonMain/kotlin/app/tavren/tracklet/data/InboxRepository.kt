package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.InboxView
import app.tavren.tracklet.model.Notice
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.map
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/** The person's notifications. What is done to them waits for the server when it is away. */
interface InboxRepository {
    val inbox: Flow<Inbox?>

    /** How the person chose to see them. */
    val view: Flow<InboxView>

    suspend fun choose(view: InboxView)

    suspend fun refresh(force: Boolean = false)

    suspend fun setRead(noticeId: String, read: Boolean)

    suspend fun archive(noticeId: String)

    /** Undo `archive`. */
    suspend fun restore(notice: Notice)

    /** Hide until `until`, in milliseconds; null brings it back. */
    suspend fun snooze(noticeId: String, until: Long?)

    /** Read what had arrived by `through`, the newest notification the person has seen. */
    suspend fun readAll(through: Long)
}

private const val VIEW = "inbox-view"

class DefaultInboxRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val outbox: Outbox
) : InboxRepository {
    override val inbox: Flow<Inbox?> = places.watch<Inbox?>(null) { place ->
        combine(place.store.inbox(), place.store.pending()) { kept, pending ->
            overlaid(kept, pending, fetches.time())
        }
    }

    override val view: Flow<InboxView> = places.watch(InboxView()) { place ->
        place.store.preference(VIEW).map { kept -> kept?.let(::readView) ?: InboxView() }
    }

    override suspend fun choose(view: InboxView) =
        places.require().store.savePreference(VIEW, Json.encodeToString(InboxView.serializer(), view))

    /** A choice another version wrote in another shape reads as none made. */
    private fun readView(kept: String): InboxView? = try {
        Json.decodeFromString(InboxView.serializer(), kept)
    } catch (_: SerializationException) {
        null
    }

    override suspend fun refresh(force: Boolean) = fetches.refresh(Kept.INBOX, Fresh.INBOX, force) { place ->
        place.store.saveInbox(api.inbox(place.workspace), fetches.time())
    }

    override suspend fun setRead(noticeId: String, read: Boolean) = outbox.add(Change.ReadNotice(noticeId, read))

    override suspend fun archive(noticeId: String) = outbox.add(Change.ArchiveNotice(noticeId))

    override suspend fun restore(notice: Notice) = outbox.add(Change.RestoreNotice(notice))

    override suspend fun snooze(noticeId: String, until: Long?) = outbox.add(Change.SnoozeNotice(noticeId, until))

    override suspend fun readAll(through: Long) = outbox.add(Change.ReadNotices(through))
}
