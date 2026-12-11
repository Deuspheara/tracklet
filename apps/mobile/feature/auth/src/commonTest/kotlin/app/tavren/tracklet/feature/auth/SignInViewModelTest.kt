package app.tavren.tracklet.feature.auth

import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.PendingSignIn
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

private const val SERVER = "https://tracklet.example"

@OptIn(ExperimentalCoroutinesApi::class)
class SignInViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val session = FakeSession()
    private val links = LinkInbox()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.() -> Unit) = runTest(dispatcher) { body() }

    private fun model() = SignInViewModel(session, links).apply { start(SERVER) }

    private fun SignInViewModel.askForACode() {
        on(SignInEvent.Continue)
        on(SignInEvent.EmailChanged("ada@demo.test"))
        on(SignInEvent.Continue)
    }

    @Test
    fun aDeletedAccountIsSaidOnceOnTheWelcome() = test {
        session.parting = "Your account was deleted."

        assertEquals("Your account was deleted.", model().state.value.notice)
        assertNull(model().state.value.notice)
    }

    @Test
    fun theSixthDigitSignsIn() = test {
        val model = model()
        model.askForACode()

        model.on(SignInEvent.CodeChanged("12345"))
        assertEquals(emptyList(), session.codes)
        model.on(SignInEvent.CodeChanged("123456"))

        assertEquals(listOf("123456"), session.codes)
    }

    @Test
    fun aRefusedCodeIsClearedForTheNextOne() = test {
        session.refusal = Failure.Refused("invalid or expired code")
        val model = model()
        model.askForACode()

        model.on(SignInEvent.CodeChanged("000000"))

        assertEquals("", model.state.value.code)
        assertEquals(session.refusal, model.state.value.failure)
    }

    @Test
    fun anotherCodeMayBeAskedForAfterAWhile() = test {
        val model = model()
        model.askForACode()

        model.on(SignInEvent.Resend)
        assertEquals(1, session.mails)
        advanceTimeBy(31_000)
        runCurrent()
        model.on(SignInEvent.Resend)

        assertEquals(2, session.mails)
    }

    @Test
    fun aCodeStillWaitedForReopensOnItsStep() = test {
        session.waiting = PendingSignIn(SERVER, "ada@demo.test", 0)

        val state = model().state.value

        assertEquals(SignInStep.Code, state.step)
        assertEquals("ada@demo.test", state.email)
    }

    @Test
    fun theLinkAskedForHereFillsTheCodeAndSignsIn() = test {
        val model = model()
        model.askForACode()

        links.open("$SERVER/auth/app#ml_a&code=654321")

        assertEquals("654321", model.state.value.code)
        assertEquals(listOf("ml_a"), session.followed)
        assertNull(model.state.value.confirm)
        assertNull(links.link.value)
    }

    @Test
    fun aLinkThatStartsTheAppIsAnsweredToo() = test {
        session.waiting = PendingSignIn(SERVER, "ada@demo.test", 0)
        links.open("tracklet://auth/ml_a?code=654321")

        model()

        assertEquals(listOf("ml_a"), session.followed)
    }

    @Test
    fun aLinkNobodyAskedForIsConfirmedFirst() = test {
        session.owner = "mallory@demo.test"
        val model = model()
        model.askForACode()

        links.open("tracklet://auth/ml_theirs")

        assertEquals(emptyList(), session.followed)
        assertEquals("mallory@demo.test", model.state.value.confirm?.email)

        model.on(SignInEvent.ConfirmLink)
        assertEquals(listOf("ml_theirs"), session.followed)
    }

    @Test
    fun theServerIsAskedHowItSignsPeopleInOnlyOnce() = test {
        val model = model()
        model.on(SignInEvent.Continue)
        listOf("a", "ad", "ada@", "ada@demo.test").forEach { model.on(SignInEvent.EmailChanged(it)) }
        model.on(SignInEvent.Continue)

        assertEquals(1, session.optionRequests)
    }

    @Test
    fun aLinkNeverChangesTheServer() = test {
        val model = model()

        links.open("https://elsewhere.example/auth/app#ml_a&code=654321")

        assertEquals(emptyList(), session.asked)
        assertEquals(SERVER, model.state.value.server)
        assertEquals(Failure.Refused(SharedWords.failureOtherServer), model.state.value.failure)
    }
}

private class FakeSession : SessionRepository {
    var waiting: PendingSignIn? = null
    var owner = "ada@demo.test"
    var refusal: Failure? = null
    var mails = 0
    var optionRequests = 0
    val codes = mutableListOf<String>()
    val asked = mutableListOf<String>()
    val followed = mutableListOf<String>()
    override val state = MutableStateFlow<SessionState>(SessionState.SignedOut)

    override fun pending() = waiting
    override suspend fun options(server: String): SignInOptions {
        optionRequests += 1
        return SignInOptions(devSignIn = false, digitCodes = true)
    }

    override suspend fun requestCode(server: String, email: String) {
        mails += 1
        waiting = PendingSignIn(server, email, 0)
    }

    override suspend fun verifyCode(server: String, email: String, code: String) {
        refusal?.let { throw TrackletException(it) }
        codes += code
    }

    override suspend fun linkOwner(server: String, token: String): String {
        asked += token
        return owner
    }

    override suspend fun followLink(server: String, token: String) {
        followed += token
    }

    override fun forgetPending() {
        waiting = null
    }

    override val updateRequired = MutableStateFlow(false)
    override val server = ""

    override suspend fun check() = error("not used")
    override suspend fun switchTo(workspace: String) = error("not used")
    override suspend fun restore() = error("not used")
    override suspend fun devSignIn(server: String, email: String) = error("not used")
    override suspend fun signOut() = error("not used")
    override suspend fun forgetDeleted() = error("not used")
    var parting: String? = null
    override fun farewell(): String? = parting.also { parting = null }
    override suspend fun expired() = error("not used")
}
