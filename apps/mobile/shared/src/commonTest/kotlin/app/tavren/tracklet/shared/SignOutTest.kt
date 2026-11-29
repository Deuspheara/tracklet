package app.tavren.tracklet.shared

import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.data.Shares
import app.tavren.tracklet.model.Account
import app.tavren.tracklet.model.SharedContent
import app.tavren.tracklet.model.WorkspaceRef
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class SignOutTest {
    private val ada = SessionState.SignedIn(Account("me", "Ada", "ada@demo.test"), WorkspaceRef("w", "Demo", "demo"))

    @Test
    fun whatWasSharedIsForgottenWithTheOneWhoLeaves() = runTest {
        val states = MutableStateFlow<SessionState>(SessionState.SignedOut)
        val shares = Shares()
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { forgetAtSignOut(states, shares) }

        // Shared with an app nobody is signed in to: it waits for them.
        shares.receive(SharedContent(text = "before"))
        states.value = ada
        assertEquals(1, shares.waiting.value.size)

        states.value = SessionState.SignedOut

        assertEquals(emptyList(), shares.waiting.value)
    }
}
