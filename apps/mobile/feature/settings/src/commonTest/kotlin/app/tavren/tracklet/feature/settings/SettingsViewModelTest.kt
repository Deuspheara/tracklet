package app.tavren.tracklet.feature.settings

import app.tavren.tracklet.data.Appearance
import app.tavren.tracklet.data.CrashSwitch
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.ModerationRepository
import app.tavren.tracklet.data.PendingSignIn
import app.tavren.tracklet.data.PushRepository
import app.tavren.tracklet.data.Refusal
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.data.SettingsRepository
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.model.Account
import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.CrashReportsBuild
import app.tavren.tracklet.model.DeletionAnswer
import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.model.DeletionRefusal
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Fate
import app.tavren.tracklet.model.Goes
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.ThemeChoice
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.model.WorkspaceFate
import app.tavren.tracklet.model.WorkspaceRef
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

internal val here = WorkspaceRef("w", "Demo", "demo")
internal val phone = Device("1", "Ada's phone", createdAt = 0, usedAt = 0, current = true)
internal val laptop = Device("2", "", createdAt = 0, usedAt = 0, current = false)

private class FakeSession : SessionRepository {
    override val state = MutableStateFlow<SessionState>(
        SessionState.SignedIn(Account("me", "Ada", "ada@demo.test"), here)
    )
    override val updateRequired = MutableStateFlow(false)
    override val server = "https://server.test"
    var signedOut = false
    var forgotten = false

    override suspend fun signOut() {
        signedOut = true
    }

    override suspend fun forgetDeleted() {
        forgotten = true
    }

    override fun farewell(): String? = null

    override fun pending(): PendingSignIn? = null
    override suspend fun restore() = error("not used")
    override suspend fun check() = error("not used")
    override suspend fun switchTo(workspace: String) = error("not used")
    override suspend fun options(server: String): SignInOptions = error("not used")
    override suspend fun requestCode(server: String, email: String) = error("not used")
    override suspend fun verifyCode(server: String, email: String, code: String) = error("not used")
    override suspend fun linkOwner(server: String, token: String): String = error("not used")
    override suspend fun followLink(server: String, token: String) = error("not used")
    override suspend fun devSignIn(server: String, email: String) = error("not used")
    override fun forgetPending() = error("not used")
    override suspend fun expired() = error("not used")
}

private class FakeSettings : SettingsRepository {
    override val mail = MutableStateFlow<MailPrefs?>(MailPrefs())
    var signedIn = listOf(phone, laptop)
    var failure: Failure? = null
    val ended = mutableListOf<String>()

    override suspend fun refreshMail(force: Boolean) = Unit

    override suspend fun setMail(prefs: MailPrefs) {
        mail.value = prefs
    }

    override suspend fun devices(): List<Device> {
        failure?.let { throw TrackletException(it) }
        return signedIn
    }

    override suspend fun signOutDevice(id: String) {
        failure?.let { throw TrackletException(it) }
        ended += id
    }

    var preview = deletable()
    var codes = 0
    var deleted: Pair<String, List<String>>? = null
    var answer: DeletionAnswer = DeletionAnswer.Deleted

    /** Failures of the next deletions only, one each. */
    val deletionFailures = ArrayDeque<Failure>()

    var plan: AccountPlan? = null

    override suspend fun accountPlan(): AccountPlan? = plan

    override suspend fun deletionPreview(): DeletionPreview {
        failure?.let { throw TrackletException(it) }
        return preview
    }

    override suspend fun requestDeletionCode() {
        failure?.let { throw TrackletException(it) }
        codes++
    }

    override suspend fun deleteAccount(code: String, workspaces: List<String>): DeletionAnswer {
        failure?.let { throw TrackletException(it) }
        deletionFailures.removeFirstOrNull()?.let { throw TrackletException(it) }
        deleted = code to workspaces
        return answer
    }
}

private fun fate(id: String, fate: Fate, others: Long = 2) = WorkspaceFate(id, "Space $id", id, fate, others, 3)

internal fun deletable(vararg spaces: WorkspaceFate, supported: Boolean = true) = DeletionPreview(
    email = "ada@demo.test",
    workspaces = listOf(fate("w", Fate.Leave)) + spaces,
    goes = Goes(sessions = 2, devices = 1, apiKeys = 0, connectedApps = 0),
    deletedName = "Deleted user",
    workspaceDeletionSupported = supported
)

private class FakePeople : DirectoryRepository {
    val me = Person("me", "Ada", "#3c7fdd", isAgent = false)
    override val directory = MutableStateFlow<Directory?>(Directory("w", "Demo", "me", emptyList(), listOf(me)))
    var looks = mutableListOf<AvatarLook?>()
    var colors = mutableListOf<String>()

    override suspend fun refresh(force: Boolean) = Unit

    override suspend fun setAvatar(look: AvatarLook?) {
        looks += look
    }

    override suspend fun setColor(color: String) {
        colors += color
    }
}

private class FakeModeration : ModerationRepository {
    val blocked = mutableListOf(BlockedPerson("u1", "Grace"), BlockedPerson("u2", "Linus"))

    override suspend fun report(issueId: String, commentId: String?, reason: ReportReason, note: String) = Unit

    override suspend fun blocked() = blocked.toList()

    override suspend fun setBlocked(userId: String, blocked: Boolean) {
        if (!blocked) this.blocked.removeAll { it.id == userId }
    }
}

private class FakePush : PushRepository {
    override val status = MutableStateFlow(PushStatus.On)
    override val offered = MutableStateFlow(false)
    var kept = PushPrefs()
    var failure: Failure? = null
    var asked = false

    override fun start() = Unit
    override fun ask() {
        asked = true
    }

    override fun decline() = Unit
    override suspend fun prefs(): PushPrefs = kept

    override suspend fun setPrefs(prefs: PushPrefs) {
        failure?.let { throw TrackletException(it) }
        kept = prefs
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class SettingsViewModelTest {
    private val session = FakeSession()
    private val settings = FakeSettings()
    private val appearance = Appearance(
        object : Vault {
            override fun read(name: String): String? = null
            override fun write(name: String, value: String?) = Unit
        }
    )
    private val push = FakePush()
    private val people = FakePeople()
    private val moderation = FakeModeration()
    private val sync = object : Sync {
        override val waiting = MutableStateFlow(2)
        override val refusals = MutableSharedFlow<Refusal>()
        override fun start() = Unit
        override fun retry() = Unit
    }

    @BeforeTest
    fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

    @AfterTest
    fun tearDown() = Dispatchers.resetMain()

    private val kept = mutableMapOf<String, String>()
    private val vault = object : Vault {
        override fun read(name: String): String? = kept[name]
        override fun write(name: String, value: String?) {
            if (value == null) kept.remove(name) else kept[name] = value
        }
    }
    private val official =
        AppInfo("1.2.0", "Ada's phone", CrashReportsBuild("https://k@o1.ingest.de.sentry.io/2", "r", "beta"))

    @Test
    fun the_person_is_the_one_the_workspace_draws() = runTest {
        val model = watching()
        assertEquals("Ada", model.state.value.me?.name)
    }

    @Test
    fun someone_blocked_is_listed_and_leaves_the_list_once_unblocked() = runTest {
        val model = watching()
        model.go(SettingsPage.Blocked)
        assertEquals(listOf("Grace", "Linus"), model.state.value.blocked?.map { it.name })
        model.unblock(BlockedPerson("u1", "Grace"))
        assertEquals(listOf("Linus"), model.state.value.blocked?.map { it.name })
        assertEquals(listOf("u2"), moderation.blocked.map { it.id })
    }

    @Test
    fun an_avatar_is_chosen_and_given_back() = runTest {
        val model = watching()
        model.avatar(AvatarLook("ghost", "wow"))
        model.avatar(null)
        model.avatar(AvatarLook("cat", "wink"), "#dd3c8c")
        assertEquals(listOf(AvatarLook("ghost", "wow"), null), people.looks)
        assertEquals(listOf("#dd3c8c"), people.colors)
    }

    private fun TestScope.watching(app: AppInfo = AppInfo("1.2.0", "Ada's phone")): SettingsViewModel {
        val model =
            SettingsViewModel(
                session, settings, appearance, push, sync, app,
                CrashSwitch(
                    vault,
                    app
                ),
                people, moderation
            )
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { model.state.collect {} }
        return model
    }

    @Test
    fun crashReportsAreOfferedOnlyByABuildThatSendsThemAndOnUntilTurnedOff() = runTest {
        assertEquals(null, watching().state.value.crashReports)

        val model = watching(official)
        assertEquals(true, model.state.value.crashReports)

        model.crashReports(false)
        assertEquals(false, model.state.value.crashReports)
        assertEquals(false, watching(official).state.value.crashReports, "kept on the phone")
    }

    @Test
    fun itSaysWhoIsSignedInAndWhatWouldBeLost() = runTest {
        val model = watching()

        val state = model.state.value
        assertEquals("ada@demo.test", state.signed.email)
        assertEquals("https://server.test/app/demo", state.signed.webAddress)
        assertEquals(2, state.waiting)
        assertEquals(null, state.devices)
    }

    @Test
    fun theLookIsChosenFromItsCard() = runTest {
        val model = watching()
        model.pick(SettingsPicker.Display)

        model.display(ThemeChoice.Dark)

        assertEquals(ThemeChoice.Dark, model.state.value.theme)
        assertEquals(null, model.state.value.picker)
    }

    @Test
    fun devicesAreAskedForOnTheirPageAndOneCanBeSignedOut() = runTest {
        val model = watching()

        model.go(SettingsPage.Devices)
        assertEquals(listOf(phone, laptop), model.state.value.devices)

        model.signOutDevice(laptop)

        assertEquals(listOf("2"), settings.ended)
        assertEquals(listOf(phone), model.state.value.devices)
    }

    @Test
    fun aDeviceThatCouldNotBeSignedOutStays() = runTest {
        val model = watching()
        model.go(SettingsPage.Devices)
        settings.failure = Failure.Unreachable

        model.signOutDevice(laptop)

        assertEquals(listOf(phone, laptop), model.state.value.devices)
        assertEquals(Failure.Unreachable, model.state.value.failure)
    }

    @Test
    fun aMemberSeesWhatGoesAndDeletesWithTheMailedCode() = runTest {
        val model = watching()

        model.go(SettingsPage.DeleteAccount)
        val asked = model.state.value.deletion
        assertEquals("Deleted user", asked.preview?.deletedName)
        assertTrue(asked.canSendCode)
        assertTrue("1 phone registered for notifications" in DeletionWords.goes(checkNotNull(asked.preview)))

        model.sendDeletionCode()
        assertEquals(1, settings.codes)
        model.deletionCode("12 34-5x6789")
        assertEquals("123456", model.state.value.deletion.code)

        model.deleteAccount()

        assertEquals("123456" to emptyList(), settings.deleted)
        assertTrue(session.forgotten)
    }

    @Test
    fun anOnlyOwnerIsSentToHandOverAndNoCodeIsMailed() = runTest {
        settings.preview = deletable(fate("t", Fate.HandoverNeeded, others = 1))
        val model = watching()

        model.go(SettingsPage.DeleteAccount)
        model.sendDeletionCode()

        val deletion = model.state.value.deletion
        assertTrue(deletion.blocked)
        assertEquals(0, settings.codes)
        val team = deletion.preview!!.handovers.single()
        assertEquals(
            "https://server.test/app/t/settings/members",
            DeletionWords.membersAddress(model.state.value.signed.server, team)
        )
        assertEquals(
            "You are the only owner of Space t, which has 1 other member. Make one of them owner, then come back here.",
            DeletionWords.handover(team)
        )
    }

    @Test
    fun aLoneWorkspaceTheServerCannotDeleteYetKeepsTheAccount() = runTest {
        settings.preview = deletable(fate("s", Fate.DeletedWithYou, others = 0), supported = false)
        val model = watching()

        model.go(SettingsPage.DeleteAccount)
        model.tick("s")
        model.sendDeletionCode()

        assertTrue(model.state.value.deletion.blocked)
        assertTrue(model.state.value.deletion.preview!!.loneUnsupported)
        assertEquals(0, settings.codes)
    }

    @Test
    fun aLoneWorkspaceGoesOnlyOnceTicked() = runTest {
        settings.preview = deletable(fate("s", Fate.DeletedWithYou, others = 0))
        val model = watching()
        model.go(SettingsPage.DeleteAccount)

        model.sendDeletionCode()
        assertEquals(0, settings.codes)

        model.tick("s")
        model.sendDeletionCode()
        model.deletionCode("654321")
        model.deleteAccount()

        assertEquals("654321" to listOf("s"), settings.deleted)
    }

    @Test
    fun aDeletionThatFailedOnTheServerSaysSoAndANewCodeFinishesIt() = runTest {
        val said = "a workspace could not be deleted completely, and your account was kept. " +
            "Your code is used up: send a new code and try again, which finishes it"
        settings.preview = deletable(fate("s", Fate.DeletedWithYou, others = 0))
        settings.deletionFailures += Failure.Refused(said)
        val model = watching()
        model.go(SettingsPage.DeleteAccount)
        model.tick("s")
        model.sendDeletionCode()
        model.deletionCode("111111")

        model.deleteAccount()

        val failed = model.state.value
        assertEquals(Failure.Refused(said), failed.failure)
        assertTrue(failed.deletion.codeSent)
        assertFalse(session.forgotten)

        model.sendDeletionCode()
        assertEquals(2, settings.codes)
        assertNull(model.state.value.failure)
        model.deletionCode("222222")
        model.deleteAccount()

        assertEquals("222222" to listOf("s"), settings.deleted)
        assertTrue(session.forgotten)
    }

    @Test
    fun aRefusalShowsWhatHoldsNowAndKeepsTheCode() = runTest {
        val model = watching()
        model.go(SettingsPage.DeleteAccount)
        model.sendDeletionCode()
        model.deletionCode("123456")
        val now = deletable(fate("s", Fate.DeletedWithYou, others = 0))
        settings.answer = DeletionAnswer.Refused(DeletionRefusal.PreviewChanged, now)

        model.deleteAccount()

        val deletion = model.state.value.deletion
        assertEquals(DeletionRefusal.PreviewChanged, deletion.refusal)
        assertEquals(now, deletion.preview)
        assertEquals("123456", deletion.code)
        assertFalse(deletion.canDelete)
        assertFalse(deletion.busy)
        assertFalse(session.forgotten)
    }

    @Test
    fun aWrongCodeIsSaidAndNothingIsForgotten() = runTest {
        val model = watching()
        model.go(SettingsPage.DeleteAccount)
        model.sendDeletionCode()
        model.deletionCode("000000")
        settings.failure = Failure.Refused("that code is wrong or has expired")

        model.deleteAccount()

        assertEquals(Failure.Refused("that code is wrong or has expired"), model.state.value.failure)
        assertFalse(model.state.value.deletion.busy)
        assertFalse(session.forgotten)
    }

    @Test
    fun whatIsPushedIsChosenAndPutBackWhenTheServerWillNot() = runTest {
        val model = watching()
        model.go(SettingsPage.Notifications)
        assertEquals(PushPrefs(), model.state.value.pushed)

        val fewer = PushPrefs().toggled(NoticeKind.Comment)
        model.pushed(fewer)
        assertEquals(fewer, push.kept)

        push.failure = Failure.Unreachable
        model.pushed(PushPrefs())

        assertEquals(fewer, model.state.value.pushed)
        assertEquals(Failure.Unreachable, model.state.value.failure)
    }
}
