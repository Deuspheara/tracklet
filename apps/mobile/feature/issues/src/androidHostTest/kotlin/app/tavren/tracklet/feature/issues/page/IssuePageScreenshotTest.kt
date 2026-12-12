package app.tavren.tracklet.feature.issues.page

import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalPropertiesRail
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.names
import app.tavren.tracklet.model.Attachment
import app.tavren.tracklet.model.CodeLink
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.Cycle
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.DescriptionVersion
import app.tavren.tracklet.model.DescriptionVersionDetail
import app.tavren.tracklet.model.DiffChange
import app.tavren.tracklet.model.DiffHunk
import app.tavren.tracklet.model.DiffLine
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueBranch
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueLink
import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Progress
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.Reaction
import app.tavren.tracklet.model.Relation
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Reminder
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.model.paragraphs
import app.tavren.tracklet.presentation.WallClock
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import kotlinx.datetime.TimeZone
import org.robolectric.RuntimeEnvironment

internal object NoActions : PageActions {
    override fun writeReport(reason: ReportReason?, note: String) = Unit
    override fun sendReport() = Unit
    override fun block() = Unit
    override fun askReport(commentId: String?, authorId: String) = Unit
    override fun askBlock(userId: String) = Unit
    override fun refresh() = Unit
    override fun open(overlay: Overlay) = Unit
    override fun close() = Unit
    override fun edit(edit: IssueEdit) = Unit
    override fun editTitle(title: String) = Unit
    override fun saveTitle() = Unit
    override fun writeComment(words: String) = Unit
    override fun reply(to: Comment?) = Unit
    override fun rewriteComment(comment: Comment?) = Unit
    override fun mention(person: Person) = Unit
    override fun deleteComment(commentId: String) = Unit
    override fun send() = Unit
    override fun react(commentId: String?, emoji: String) = Unit
    override fun addSubIssue() = Unit
    override fun relate(other: Issue) = Unit
    override fun unrelate(relationId: String) = Unit
    override fun remind(at: Long, said: String) = Unit
    override fun forgetReminder() = Unit
    override fun duplicate() = Unit
    override fun archive() = Unit
    override fun delete() = Unit
    override fun restore() = Unit
    override fun openFile(attachmentId: String) = Unit
    override fun attach(filename: String, bytes: ByteArray) = Unit
    override fun announce(words: String) = Unit
    override fun toggleSubscription() = Unit
    override fun toggleFavorite() = Unit
    override fun webAddress(): String? = null
    override fun branchName(): String? = null
}

class IssuePageScreenshotTest : ScreenshotSuite() {
    /** Noon on 2026-06-15, in UTC, so that every run draws the same times. */
    private val noon = 1_781_524_800_000
    private val still = WallClock({ noon }, { TimeZone.UTC })

    private val directory = names.copy(
        people = listOf(Person("me", "Ada Moreau", "#5f64d5", isAgent = false)),
        projects = listOf(Project("p", "Project Atlas", "#4cb782"))
    )

    // Times long past, so that "ago" does not change between two runs of one day.
    private val issue = Issue(
        "1",
        "ENG-198",
        "Investigate empty states",
        "team",
        "doing",
        Priority.Urgent,
        assigneeId = "me",
        creatorId = "me",
        projectId = "p",
        milestoneId = "m",
        createdAt = 1_781_265_600_000,
        subIssues = Progress(0, 1)
    )

    private val page = IssueDetail(
        issue = issue,
        description = Description(paragraphs("What a screen says when there is nothing to show.")),
        parent = IssueLink("0", "ENG-100", "Polish the phone apps", "todo"),
        children = listOf(issue.copy(id = "2", identifier = "ENG-199", title = "The inbox", stateId = "todo")),
        relations = listOf(Relation("r", RelationKind.Blocks, IssueLink("3", "ENG-210", "Ship the beta", "todo"))),
        reactions = listOf(Reaction("👍", 2, mine = true)),
        attachments = listOf(Attachment("a", "mock.png", "image/png", 48_000, 0)),
        codeLinks = listOf(CodeLink("c", "Empty states", "feature/empty", "https://github.com/x/y/pull/1"))
    )

    private val shown = IssuePageState(
        page = page,
        directory = directory,
        looked = Looked(milestones = listOf(Milestone("m", "p", "Beta"))),
        loading = false
    )

    private fun capture(name: String, state: IssuePageState, dark: Boolean = false, height: Int = 852) =
        screenshot("issue-$name", height) {
            TrackletTheme(dark = dark) {
                CompositionLocalProvider(LocalWallClock provides still) {
                    IssuePageContent(state, IssuePageRoutes({}, {}, {}), NoActions)
                }
            }
        }

    @Test
    fun whole() = capture("page", shown, height = 1200)

    @Test
    fun french() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("page-fr", shown, height = 1200)
    }

    @Test
    fun wholeDark() = capture("page-dark", shown, dark = true, height = 1200)

    // In the detail pane of a window as wide as a desktop's: the properties in a rail beside.
    @Test
    fun withPropertiesRail() = screenshot("issue-page-rail", height = 900, width = 1000) {
        TrackletTheme(dark = false) {
            CompositionLocalProvider(LocalWallClock provides still, LocalPropertiesRail provides true) {
                IssuePageContent(shown, IssuePageRoutes({}, {}, {}), NoActions)
            }
        }
    }

    /** TRK-264: a laptop's page, with its breadcrumb, reading column and properties. */
    @Test
    fun laptop() = screenshot("issue-page-desktop-dark", height = 900, width = 1366) {
        TrackletTheme(dark = true) {
            CompositionLocalProvider(
                LocalWallClock provides still,
                LocalPropertiesRail provides true,
                LocalLook provides Look.Desktop
            ) {
                val commented = page.copy(
                    comments = listOf(
                        Comment("c1", "me", noon - 7_200_000, paragraphs("The carrier now gives a range of dates."))
                    )
                )
                val labelled = commented.issue.copy(labelIds = listOf("l"), cycleId = "c", dueOn = 20_800)
                IssuePageContent(
                    shown.copy(
                        page = commented.copy(issue = labelled),
                        directory = directory.copy(
                            labels = listOf(Label("l", "Design", "#d946ef")),
                            cycles = listOf(Cycle("c", "team", 14, "", 20_700, 20_900))
                        )
                    ),
                    IssuePageRoutes({}, {}, {}),
                    NoActions
                )
            }
        }
    }

    /** Two agents on one issue: one with a pull request open, one not pushed yet. */
    @Test
    fun branches() = capture(
        "branches",
        shown.copy(
            page = page.copy(
                children = emptyList(),
                relations = emptyList(),
                branches = listOf(
                    IssueBranch(
                        "b1",
                        "trk-208-mobile",
                        "x/y",
                        "pr_open",
                        "PR open",
                        "me",
                        0,
                        "https://github.com/x/y/pull/2"
                    ),
                    IssueBranch("b2", "trk-208-web", "x/y", "uncommitted", "Uncommitted", "me", 0)
                )
            )
        ),
        height = 1200
    )

    private val rewrite = DescriptionVersion(
        "v2",
        2,
        "me",
        "Ada Moreau",
        1_781_300_000_000,
        1_781_300_600_000,
        added = 4,
        removed = 1
    )

    /** An edit of the description in the activity, which opens what it changed. */
    @Test
    fun editedDescription() = capture(
        "edited-description",
        shown.copy(
            page = page.copy(children = emptyList(), relations = emptyList(), descriptionVersions = listOf(rewrite))
        ),
        height = 1200
    )

    @Test
    fun descriptionVersion() = capture(
        "description-version",
        shown.copy(
            doing = Doing(overlay = Overlay.Version("v2")),
            looked = Looked(
                version = VersionLook(
                    "v2",
                    DescriptionVersionDetail(
                        rewrite,
                        "",
                        listOf(
                            DiffHunk(
                                1,
                                3,
                                1,
                                6,
                                listOf(
                                    DiffLine(DiffChange.Kept, "What a screen says when there is nothing to show."),
                                    DiffLine(DiffChange.Removed, "Use the same words everywhere."),
                                    DiffLine(DiffChange.Added, "## Done when"),
                                    DiffLine(DiffChange.Added, "- the inbox, lists and search say why they are empty;"),
                                    DiffLine(DiffChange.Added, "- each offers the one action that fills them."),
                                    DiffLine(DiffChange.Added, ""),
                                    DiffLine(DiffChange.Kept, "See the design notes.")
                                )
                            )
                        )
                    )
                )
            )
        )
    )

    @Test
    fun loading() = capture("loading", IssuePageState())

    @Test
    fun unavailable() = capture("unavailable", IssuePageState(loading = false, failure = Failure.Unreachable))

    @Test
    fun deleted() = capture("deleted", shown.copy(page = page.copy(deleted = true)))

    @Test
    fun subIssue() = capture(
        "new-sub-issue",
        shown.copy(doing = Doing(overlay = Overlay.SubIssue("The search screen")))
    )

    @Test
    fun relationKinds() = capture("relation-kinds", shown.copy(doing = Doing(overlay = Overlay.RelationKinds)))

    @Test
    fun relationSearch() = capture(
        "relation-search",
        shown.copy(
            doing = Doing(overlay = Overlay.Related(RelationKind.BlockedBy, "beta")),
            looked = Looked(candidates = listOf(issue.copy(id = "9", identifier = "ENG-300", title = "Beta notes")))
        )
    )

    @Test
    fun reminder() = capture(
        "remind",
        shown.copy(
            doing = Doing(overlay = Overlay.Remind),
            looked = Looked(reminder = Reminder("r", 1_781_611_200_000))
        )
    )

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("issue-page-large", 1600) {
        LargeText {
            TrackletTheme(dark = false) {
                CompositionLocalProvider(LocalWallClock provides still) {
                    IssuePageContent(shown, IssuePageRoutes({}, {}, {}), NoActions)
                }
            }
        }
    }
}
