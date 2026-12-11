/** What the SwiftUI app asks the shared code for. */
package app.tavren.tracklet.shared

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.Appearance
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.InboxRepository
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.Media
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.Shares
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.feature.auth.EntryViewModel
import app.tavren.tracklet.feature.auth.SignInViewModel
import app.tavren.tracklet.feature.browse.BrowseSection
import app.tavren.tracklet.feature.browse.BrowseViewModel
import app.tavren.tracklet.feature.compose.NewIssueViewModel
import app.tavren.tracklet.feature.inbox.InboxViewModel
import app.tavren.tracklet.feature.issues.archive.ArchiveViewModel
import app.tavren.tracklet.feature.issues.cycles.CycleCourseViewModel
import app.tavren.tracklet.feature.issues.cycles.CyclesViewModel
import app.tavren.tracklet.feature.issues.describe.DescriptionViewModel
import app.tavren.tracklet.feature.issues.list.InsightsViewModel
import app.tavren.tracklet.feature.issues.list.IssueListViewModel
import app.tavren.tracklet.feature.issues.list.ListSubject
import app.tavren.tracklet.feature.issues.page.IssuePageViewModel
import app.tavren.tracklet.feature.issues.page.describe
import app.tavren.tracklet.feature.issues.project.ProjectViewModel
import app.tavren.tracklet.feature.issues.triage.TriageViewModel
import app.tavren.tracklet.feature.search.SearchViewModel
import app.tavren.tracklet.feature.settings.SettingsViewModel
import app.tavren.tracklet.model.Activity
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.CrashReportsBuild
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.PropertyOption
import app.tavren.tracklet.presentation.ago
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.formatMoment
import app.tavren.tracklet.presentation.now
import app.tavren.tracklet.presentation.propertyOptions
import app.tavren.tracklet.presentation.reminderChoices
import app.tavren.tracklet.presentation.snoozeChoices
import app.tavren.tracklet.presentation.today
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.usePinned
import org.koin.core.parameter.parametersOf
import org.koin.mp.KoinPlatform
import platform.Foundation.NSBundle
import platform.Foundation.NSData
import platform.Foundation.dataWithBytes
import platform.posix.memcpy

/**
 * Swift cannot pass Kotlin default arguments. `device` is what the phone calls itself. Where crash
 * reports go is in Info.plist, put there by the release workflow's build (iosApp/project.yml).
 */
fun startTrackletOnIos(vault: Vault, device: String) {
    fun info(key: String) = NSBundle.mainBundle.objectForInfoDictionaryKey(key) as? String
    val reports = CrashReportsBuild.of(
        info("TrackletSentryDsn"),
        info("TrackletSentryRelease"),
        info("TrackletSentryEnvironment")
    )
    startTracklet(vault, AppInfo(info("CFBundleShortVersionString").orEmpty(), device, reports))
}

/** The parts of the app that outlive any screen. Ask only after the app was started. */
object Services {
    val session: SessionRepository get() = KoinPlatform.getKoin().get()
    val inbox: InboxRepository get() = KoinPlatform.getKoin().get()
    val browse: BrowseRepository get() = KoinPlatform.getKoin().get()
    val directory: DirectoryRepository get() = KoinPlatform.getKoin().get()
    val appearance: Appearance get() = KoinPlatform.getKoin().get()
    val links: LinkInbox get() = KoinPlatform.getKoin().get()
    val shares: Shares get() = KoinPlatform.getKoin().get()
    val sync: Sync get() = KoinPlatform.getKoin().get()
    val announcements: Announcements get() = KoinPlatform.getKoin().get()
    val media: Media get() = KoinPlatform.getKoin().get()
}

/**
 * The view models of one screen, which live as long as it does: [close] ends them, and what they
 * were doing. Each is made once and given again when asked again.
 */
class ScreenModels : ViewModelStoreOwner {
    override val viewModelStore = ViewModelStore()

    fun entry(): EntryViewModel = held("entry") { KoinPlatform.getKoin().get() }

    fun signIn(): SignInViewModel = held("sign-in") { KoinPlatform.getKoin().get() }

    fun myIssues(): IssueListViewModel = issueList("mine", ListSubject.Mine)

    fun teamIssues(id: String): IssueListViewModel = issueList("team.$id", ListSubject.Team(id))

    fun viewIssues(id: String): IssueListViewModel = issueList("view.$id", ListSubject.View(id))

    fun projectIssues(id: String): IssueListViewModel = issueList("project-issues.$id", ListSubject.Project(id))

    fun cycleIssues(id: String): IssueListViewModel = issueList("cycle-issues.$id", ListSubject.Cycle(id))

    fun cycles(): CyclesViewModel = held("cycles") { KoinPlatform.getKoin().get() }

    fun cycleCourse(): CycleCourseViewModel = held("cycle-course") { KoinPlatform.getKoin().get() }

    fun insights(): InsightsViewModel = held("insights") { KoinPlatform.getKoin().get() }

    fun project(id: String): ProjectViewModel = held("project.$id") { KoinPlatform.getKoin().get { parametersOf(id) } }

    fun issuePage(name: String): IssuePageViewModel =
        held("issue.$name") { KoinPlatform.getKoin().get { parametersOf(name) } }

    fun description(name: String): DescriptionViewModel =
        held("description.$name") { KoinPlatform.getKoin().get { parametersOf(name) } }

    fun inbox(): InboxViewModel = held("inbox") { KoinPlatform.getKoin().get() }

    fun search(): SearchViewModel = held("search") { KoinPlatform.getKoin().get() }

    fun browse(section: BrowseSection): BrowseViewModel =
        held("browse.${section.name}") { KoinPlatform.getKoin().get { parametersOf(section) } }

    fun triage(): TriageViewModel = held("triage") { KoinPlatform.getKoin().get() }

    fun archive(): ArchiveViewModel = held("archive") { KoinPlatform.getKoin().get() }

    fun composer(): NewIssueViewModel = held("new-issue") { KoinPlatform.getKoin().get() }

    fun settings(): SettingsViewModel = held("settings") { KoinPlatform.getKoin().get() }

    fun close() = viewModelStore.clear()

    private fun issueList(key: String, subject: ListSubject): IssueListViewModel =
        held(key) { KoinPlatform.getKoin().get { parametersOf(subject) } }

    private inline fun <reified T : ViewModel> held(key: String, crossinline make: () -> T): T =
        ViewModelProvider.create(this, viewModelFactory { initializer { make() } })[key, T::class]
}

/** A moment or a day people often mean, with what to call it. */
data class TimeChoice(val name: String, val at: Long)

/** Times as the apps write them, now and where the phone is. */
object Times {
    fun today(): Long = today(now())

    fun ago(at: Long): String = ago(at, now())

    fun day(day: Long): String = formatDay(day)

    fun moment(at: Long): String = formatMoment(at)

    fun reminders(): List<TimeChoice> = reminderChoices().map { TimeChoice(it.first, it.second) }

    fun snoozes(): List<TimeChoice> = snoozeChoices().map { TimeChoice(it.first, it.second) }

    /** What a recorded change did, to be read after the name of who did it. */
    fun described(change: Activity): String = describe(change)
}

/** The choices of `property`, narrowed by `words`, as of today. */
fun optionsOf(
    property: IssueProperty,
    issue: Issue,
    directory: Directory,
    words: String,
    milestones: List<Milestone>
): List<PropertyOption> = propertyOptions(property, issue, directory, words, milestones)

/** Something to say that offers nothing to do about it. */
fun plainAnnouncement(words: String) = Announcement(words)

/** What a file holds, as the shared code takes it. */
@OptIn(ExperimentalForeignApi::class)
fun bytesOf(data: NSData): ByteArray {
    val length = data.length.toInt()
    if (length == 0) return ByteArray(0)
    return ByteArray(length).also { into ->
        into.usePinned { memcpy(it.addressOf(0), data.bytes, data.length) }
    }
}

/** Bytes the shared code had, as Foundation's data: a thumbnail for `UIImage`. */
@OptIn(ExperimentalForeignApi::class)
fun dataOf(bytes: ByteArray): NSData {
    if (bytes.isEmpty()) return NSData()
    return bytes.usePinned { NSData.dataWithBytes(it.addressOf(0), bytes.size.toULong()) }
}

/** What the figures of a cycle are asked of. */
fun issuesOf(cycleId: String) = IssueQuery(cycle = cycleId)
