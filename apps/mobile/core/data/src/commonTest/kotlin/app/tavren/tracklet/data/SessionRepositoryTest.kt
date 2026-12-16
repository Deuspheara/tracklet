package app.tavren.tracklet.data

import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.RestoreKeys
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.WorkspaceRef
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

class SessionRepositoryTest {
    private val vault = FakeVault()
    private val stores = FakeStores()
    private var now = 1_000L

    private fun repository(api: FakeApi) = DefaultSessionRepository(api, vault, Places(stores)) { now }

    @Test
    fun aKeyFromAnotherPhoneSignsInAndLoggingOutStaysLoggedOut() = runTest {
        val keys = object : RestoreKeys {
            var key: String? = "old"
            override val server = "https://server.test"
            override suspend fun create(options: String) = "new".also { key = it }
            override suspend fun answer(options: String) = key
            override suspend fun clear() {
                key = null
            }
        }
        val first = DefaultSessionRepository(FakeApi(), vault, Places(stores), keys, backgroundScope) { now }
        first.restore()
        runCurrent()
        assertIs<SessionState.SignedIn>(first.state.value)
        assertEquals("new", keys.key)

        first.signOut()

        assertEquals(null, keys.key)
        val next = DefaultSessionRepository(FakeApi(), vault, Places(stores), keys, backgroundScope) { now }
        assertEquals(SessionState.SignedOut, next.state.value)
    }

    @Test
    fun aSessionSurvivesTheProcess() = runTest {
        repository(FakeApi()).verifyCode("https://server.test", "ada@demo.test", "123456")

        val api = FakeApi()
        val next = repository(api)
        assertEquals(SessionState.Restoring, next.state.value)
        next.restore()

        assertIs<SessionState.SignedIn>(next.state.value)
        assertEquals("https://server.test", api.server)
        assertEquals("sess_1", api.sessionSecret)
    }

    @Test
    fun aSessionTheServerForgotIsForgottenHereToo() = runTest {
        repository(FakeApi()).verifyCode("https://server.test", "ada@demo.test", "123456")

        val next = repository(FakeApi().apply { failure = Failure.SignedOut })
        next.restore()

        assertEquals(SessionState.SignedOut, next.state.value)
        assertEquals(listOf("tracklet-me-w"), stores.deleted)
        assertEquals(SessionState.SignedOut, repository(FakeApi()).state.value)
    }

    @Test
    fun withoutANetworkWhatIsKeptOpens() = runTest {
        repository(FakeApi()).verifyCode("https://server.test", "ada@demo.test", "123456")

        val next = repository(FakeApi().apply { failure = Failure.Unreachable })
        next.restore()

        assertIs<SessionState.SignedIn>(next.state.value)
        assertEquals(emptyList(), stores.deleted)
    }

    @Test
    fun withNothingKeptAndNoNetworkTheSessionWaitsAndIsTriedAgain() = runTest {
        repository(FakeApi()).verifyCode("https://server.test", "ada@demo.test", "123456")
        stores.kept.clear()

        val api = FakeApi().apply { failure = Failure.Unreachable }
        val next = repository(api)
        next.restore()
        assertEquals(SessionState.Stalled(Failure.Unreachable), next.state.value)

        api.failure = null
        next.restore()
        assertIs<SessionState.SignedIn>(next.state.value)
    }

    @Test
    fun aSignInWhoseWorkspaceFailsToLoadIsNotLost() = runTest {
        val api = FakeApi().apply { directoryFailure = Failure.Unreachable }
        val repository = repository(api)

        repository.verifyCode("https://server.test", "ada@demo.test", "123456")
        assertEquals(SessionState.Stalled(Failure.Unreachable), repository.state.value)

        api.directoryFailure = null
        repository.restore()
        assertIs<SessionState.SignedIn>(repository.state.value)
    }

    @Test
    fun signingOutForgetsTheSession() = runTest {
        val api = FakeApi()
        val repository = repository(api)
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")

        repository.signOut()
        assertNull(api.sessionSecret)
        assertEquals(listOf("tracklet-me-w"), stores.deleted)

        assertEquals(SessionState.SignedOut, repository(FakeApi()).state.value)
    }

    @Test
    fun aDeletedAccountIsForgottenWithoutAskingTheServerAndSaidOnce() = runTest {
        val api = FakeApi().apply { workspaces = two }
        val repository = repository(api)
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")
        repository.switchTo("x")

        repository.forgetDeleted()

        assertFalse("sign out" in api.asked)
        assertEquals(SessionState.SignedOut, repository.state.value)
        assertEquals(listOf("tracklet-me-w", "tracklet-me-x"), stores.deleted)
        assertEquals(SessionState.SignedOut, repository(FakeApi()).state.value)
        assertEquals(ACCOUNT_DELETED, repository.farewell())
        assertNull(repository.farewell())
    }

    @Test
    fun aSessionRefusedByTheServerErasesEveryWorkspace() = runTest {
        val repository = repository(FakeApi().apply { workspaces = two })
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")
        repository.switchTo("x")

        repository.expired()
        // Several requests may be refused at once.
        repository.expired()

        assertEquals(listOf("tracklet-me-w", "tracklet-me-x"), stores.deleted)
        assertNull(repository.farewell())
        assertEquals(SessionState.SignedOut, repository(FakeApi()).state.value)
    }

    private val two = listOf(WorkspaceRef("w", "Demo", "demo"), WorkspaceRef("x", "Other", "other"))

    private fun SessionRepository.here() = assertIs<SessionState.SignedIn>(state.value).workspace.id

    @Test
    fun anotherWorkspaceOpensAndIsTheOneReopened() = runTest {
        val repository = repository(FakeApi().apply { workspaces = two })
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")

        repository.switchTo("x")
        assertEquals("x", repository.here())

        val next = repository(FakeApi().apply { failure = Failure.Unreachable })
        next.restore()
        assertEquals("x", next.here())
    }

    @Test
    fun aWorkspaceNeverOpenedStaysOutOfReachWithoutANetwork() = runTest {
        val api = FakeApi().apply { workspaces = two }
        val repository = repository(api)
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")
        api.failure = Failure.Unreachable

        assertFailsWith<TrackletException> { repository.switchTo("x") }

        assertEquals("w", repository.here())
    }

    @Test
    fun aWorkspaceOnceOpenedOpensWithoutANetwork() = runTest {
        val api = FakeApi().apply { workspaces = two }
        val repository = repository(api)
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")
        repository.switchTo("x")
        api.failure = Failure.Unreachable

        repository.switchTo("w")

        assertEquals("w", repository.here())
    }

    @Test
    fun aWorkspaceOneWasRemovedFromIsLeftAndForgotten() = runTest {
        val api = FakeApi().apply { workspaces = two }
        val repository = repository(api)
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")

        api.workspaces = two.drop(1)
        repository.check()

        assertEquals("x", repository.here())
        assertEquals(listOf("tracklet-me-w"), stores.deleted)
    }

    @Test
    fun aWorkspaceJoinedMeanwhileIsOffered() = runTest {
        val api = FakeApi()
        val repository = repository(api)
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")

        api.workspaces = two
        repository.check()

        assertEquals(two, assertIs<SessionState.SignedIn>(repository.state.value).workspaces)
    }

    @Test
    fun aSessionRevokedWhileTheAppIsOpenEndsAtTheNextRequest() = runTest {
        val api = FakeApi()
        val places = Places(stores)
        val repository = DefaultSessionRepository(api, vault, places) { now }
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")
        val fetches = Fetches(places, repository, backgroundScope, Signals()) { now }
        val directory = DefaultDirectoryRepository(api, places, fetches)

        api.failure = Failure.SignedOut
        assertFailsWith<TrackletException> { directory.refresh(force = true) }

        assertEquals(SessionState.SignedOut, repository.state.value)
        assertNull(api.sessionSecret)
        assertEquals(listOf("tracklet-me-w"), stores.deleted)
    }

    @Test
    fun signingOutRemovesEveryWorkspace() = runTest {
        val repository = repository(FakeApi().apply { workspaces = two })
        repository.verifyCode("https://server.test", "ada@demo.test", "123456")
        repository.switchTo("x")

        repository.signOut()

        assertEquals(listOf("tracklet-me-w", "tracklet-me-x"), stores.deleted)
    }

    @Test
    fun aCodeIsWaitedForAsLongAsItWorks() = runTest {
        repository(FakeApi()).requestCode(" https://server.test", "ada@demo.test ")

        now += 14 * 60
        assertEquals("ada@demo.test", repository(FakeApi()).pending()?.email)
        now += 2 * 60
        assertNull(repository(FakeApi()).pending())
    }

    @Test
    fun aValueThatCannotBeReadSignsNobodyIn() {
        vault.write("session", "{not what this version wrote")

        assertEquals(SessionState.SignedOut, repository(FakeApi()).state.value)
    }
}
