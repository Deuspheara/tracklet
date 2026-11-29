package app.tavren.tracklet.feature.inbox

import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.InboxRepository
import app.tavren.tracklet.data.PushRepository
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.InboxView
import app.tavren.tracklet.model.IssueLink
import app.tavren.tracklet.model.Notice
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.model.TrackletException
import kotlinx.coroutines.flow.MutableStateFlow

internal val grace = Person("g", "Grace Hopper", "#c97c3d", isAgent = false)

internal val names = Directory("w", "Demo", "me", emptyList(), listOf(grace))

internal fun notice(
    id: String,
    kind: NoticeKind = NoticeKind.Comment,
    at: Long = 0,
    read: Boolean = false,
    snoozedUntil: Long? = null,
    title: String = "Issue $id"
) = Notice(id, kind, title, "g", at, read, IssueLink("i$id", "ENG-$id", title, "todo"), snoozedUntil = snoozedUntil)

internal class FakeDirectory : DirectoryRepository {
    override val directory = MutableStateFlow<Directory?>(names)

    override suspend fun refresh(force: Boolean) = Unit
}

/** The inbox as it is put in; what is asked of it is recorded. */
internal class FakeInbox : InboxRepository {
    override val inbox = MutableStateFlow<Inbox?>(null)
    override val view = MutableStateFlow(InboxView())
    val asked = mutableListOf<String>()
    var failure: Failure? = null

    override suspend fun choose(view: InboxView) {
        this.view.value = view
    }

    override suspend fun refresh(force: Boolean) {
        asked += "refresh $force"
        failure?.let { throw TrackletException(it) }
    }

    override suspend fun setRead(noticeId: String, read: Boolean) {
        asked += "read $noticeId $read"
    }

    override suspend fun archive(noticeId: String) {
        asked += "archive $noticeId"
    }

    override suspend fun restore(notice: Notice) {
        asked += "restore ${notice.id}"
    }

    override suspend fun snooze(noticeId: String, until: Long?) {
        asked += "snooze $noticeId $until"
    }

    override suspend fun readAll(through: Long) {
        asked += "read-all $through"
    }
}

internal class FakePush : PushRepository {
    override val status = MutableStateFlow(PushStatus.Unasked)
    override val offered = MutableStateFlow(false)
    val asked = mutableListOf<String>()

    override fun start() = Unit

    override fun ask() {
        asked += "ask"
    }

    override fun decline() {
        offered.value = false
    }

    override suspend fun prefs(): PushPrefs = error("not used")
    override suspend fun setPrefs(prefs: PushPrefs) = error("not used")
}
