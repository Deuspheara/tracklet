package app.tavren.tracklet.data

import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.PushPermission
import app.tavren.tracklet.model.PushPlatform
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class PushTest {
    private val device = PushDevice()

    private fun TestScope.push(app: App): PushRepository = DefaultPushRepository(
        app.api,
        app.places,
        app.session,
        app.fetches,
        device,
        app.vault,
        backgroundScope
    ).also { it.start() }

    @Test
    fun aPhoneIsRegisteredOnceItsPersonAllowsIt() = runTest {
        val app = App(this)
        val push = push(app)
        device.supports(PushPlatform.Android, sandbox = false)
        app.signIn()
        runCurrent()
        assertEquals(PushStatus.Unasked, push.status.first())
        assertEquals(true, push.offered.first())

        app.api.asked.clear()
        device.token("t1")
        runCurrent()
        // Not before permission.
        assertEquals(listOf("push"), app.api.asked)

        device.permission(PushPermission.Granted)
        runCurrent()
        assertEquals("register t1 false", app.api.asked.last())
        assertEquals(PushStatus.On, push.status.first())

        // A new token replaces the old one.
        device.token("t2")
        runCurrent()
        assertEquals("register t2 false", app.api.asked.last())
    }

    @Test
    fun aServerWithoutPushMakesNothingOfIt() = runTest {
        val app = App(this)
        app.api.platforms = emptyList()
        val push = push(app)
        device.supports(PushPlatform.Android, sandbox = false)
        device.token("t1")
        device.permission(PushPermission.Granted)
        app.signIn()
        runCurrent()

        assertEquals(PushStatus.Unavailable, push.status.first())
        assertEquals(false, app.api.asked.any { it.startsWith("register") })
    }

    @Test
    fun anOlderServerIsNotAskedAgainAndAgain() = runTest {
        val app = App(this)
        app.signIn()
        app.api.failure = Failure.NotFound
        app.api.asked.clear()
        push(app)
        device.supports(PushPlatform.Android, sandbox = false)
        runCurrent()
        advanceTimeBy(3_600_000)
        runCurrent()

        assertEquals(listOf("push"), app.api.asked)
    }

    @Test
    fun registeringIsTriedAgainWhenTheServerIsAway() = runTest {
        val app = App(this)
        app.signIn()
        app.api.failure = Failure.Unreachable
        push(app)
        device.supports(PushPlatform.Android, sandbox = false)
        device.token("t1")
        device.permission(PushPermission.Granted)
        runCurrent()

        app.api.failure = null
        advanceTimeBy(60_000)
        runCurrent()

        assertEquals("register t1 false", app.api.asked.last())
    }

    @Test
    fun saidNoThanksItIsNotOfferedAgain() = runTest {
        val app = App(this)
        val push = push(app)
        device.supports(PushPlatform.Android, sandbox = false)
        app.signIn()
        runCurrent()

        push.decline()

        assertEquals(false, push.offered.first())
        assertEquals(false, push(app).offered.first())
    }

    @Test
    fun theKindsPushedAreTheServersBits() {
        val all = PushPrefs()

        assertEquals(true, NoticeKind.entries.filter { it != NoticeKind.Other }.all(all::pushes))
        assertEquals(false, all.toggled(NoticeKind.Comment).pushes(NoticeKind.Comment))
        assertEquals(all, all.toggled(NoticeKind.Comment).toggled(NoticeKind.Comment))
    }
}
