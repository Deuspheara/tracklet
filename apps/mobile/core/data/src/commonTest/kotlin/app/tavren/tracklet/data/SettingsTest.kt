package app.tavren.tracklet.data

import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.ThemeChoice
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class SettingsTest {
    @Test
    fun theKindsMailedAreTheServersBits() {
        val usual = MailPrefs()

        assertEquals(
            listOf(NoticeKind.Assigned, NoticeKind.Mentioned, NoticeKind.Reminder),
            NoticeKind.entries.filter(usual::mails)
        )
        assertEquals(true, usual.toggled(NoticeKind.Comment).mails(NoticeKind.Comment))
        assertEquals(usual, usual.toggled(NoticeKind.Comment).toggled(NoticeKind.Comment))
    }

    @Test
    fun aChoiceMadeOfflineShowsAtOnceAndIsSentLater() = runTest {
        val app = App(this)
        app.signIn()
        val settings = DefaultSettingsRepository(app.api, app.places, app.fetches, app.outbox, app.watched)
        settings.refreshMail()
        app.api.failure = Failure.Unreachable
        app.outbox.start()

        val chosen = MailPrefs(enabled = true, kinds = 1)
        settings.setMail(chosen)
        runCurrent()
        assertEquals(chosen, settings.mail.first())

        app.api.asked.clear()
        app.api.failure = null
        app.outbox.retry()
        advanceTimeBy(60_000)
        runCurrent()

        assertEquals(listOf("set-mail true 1"), app.api.asked)
        assertEquals(chosen, settings.mail.first())
        assertEquals(0, app.outbox.waiting.first())
    }

    @Test
    fun theLookChosenIsKeptOnThePhone() {
        val vault = FakeVault()
        assertEquals(ThemeChoice.System, Appearance(vault).theme.value)

        Appearance(vault).choose(ThemeChoice.Dark)

        assertEquals(ThemeChoice.Dark, Appearance(vault).theme.value)
    }
}
