package app.tavren.tracklet.feature.settings

import app.tavren.tracklet.data.Appearance
import app.tavren.tracklet.data.PendingSignIn
import app.tavren.tracklet.data.PushRepository
import app.tavren.tracklet.data.Refusal
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.data.SettingsRepository
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.model.Account
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.ThemeChoice
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.model.WorkspaceRef
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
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

    override suspend fun signOut() {
        signedOut = true
    }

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
    override fun expired() = error("not used")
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

    private fun TestScope.watching(): SettingsViewModel {
        val model = SettingsViewModel(session, settings, appearance, push, sync, AppInfo("1.2.0", "Ada's phone"))
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { model.state.collect {} }
        return model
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
