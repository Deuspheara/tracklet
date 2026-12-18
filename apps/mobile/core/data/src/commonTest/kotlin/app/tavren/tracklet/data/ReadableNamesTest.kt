package app.tavren.tracklet.data

import app.tavren.tracklet.model.Activity
import app.tavren.tracklet.model.AgentApproval
import app.tavren.tracklet.model.AgentBlock
import app.tavren.tracklet.model.AgentIssue
import app.tavren.tracklet.model.AgentResult
import app.tavren.tracklet.model.AgentTurn
import app.tavren.tracklet.model.DescriptionVersion
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightBar
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.InsightSegment
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.ReadableNames
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class ReadableNamesTest {
    private val readable = ReadableNames { "Utilisateur supprimé" }

    @Test
    fun anErasedPersonIsNamedInTheAppsLanguageWhereverTheyAreRead() = runTest {
        val app = App(this)
        app.signIn()
        val people = listOf(Person("gone", "Deleted user", "#888888", false), Person("ada", "Ada", "#888888", false))
        app.store.saveDirectory(names.copy(people = people), app.now)
        val page = IssueDetail(
            issue("1"),
            activity = listOf(Activity("a", "gone", "Deleted user", 0, "assignee_id", "Ada", "Deleted user")),
            descriptionVersions = listOf(DescriptionVersion("v", 1, "gone", "Deleted user", 0, 0, 1, 0))
        )
        app.store.saveDetail(page, app.now)

        val directory = DefaultDirectoryRepository(app.api, app.places, app.fetches, readable).directory
        val issues = DefaultIssueRepository(app.api, app.places, app.fetches, app.outbox, app.watched, readable)

        assertEquals(
            listOf("Utilisateur supprimé", "Ada"),
            directory.filterNotNull().first().people.map { it.name }
        )
        val read = issues.detail("1").filterNotNull().first()
        val change = read.activity.single()
        assertEquals("Utilisateur supprimé", change.actorName)
        assertEquals("Ada" to "Utilisateur supprimé", change.from to change.to)
        assertEquals("Utilisateur supprimé", read.descriptionVersions.single().authorName)
    }

    @Test
    fun theNamesTheServerSendsBesideTheDirectoryAreSaidAlike() = runTest {
        val app = App(this)
        app.signIn()
        val gone = "Deleted user"
        app.api.headings = listOf(IssueGroup(gone, emptyList(), 1, "gone"))
        app.api.bars = listOf(InsightBar("gone", gone, 1.0, 1, emptyList()))
        app.api.segments = listOf(InsightSegment("gone", gone))
        val card = AgentBlock.Tool(
            "list",
            "done",
            "",
            null,
            approval = AgentApproval("a", "external", "", "write", false, "gone", gone, 0, false),
            result = AgentResult.Issues(listOf(AgentIssue("ENG-1", "One", null, gone, null)), 1)
        )
        val names = AgentBlock.Tool("members", "done", "", null, result = AgentResult.Names(listOf(gone, "Ada")))
        app.api.turns = listOf(AgentTurn("t", "", "done", null, null, 0, listOf(card, names), emptyList()))
        val said = "Utilisateur supprimé"
        val byPerson = IssueQuery(view = ListView(grouping = Grouping.Assignee))

        val issues = DefaultIssueRepository(app.api, app.places, app.fetches, app.outbox, app.watched, readable)
        issues.refresh(byPerson)
        assertEquals(said, issues.list(byPerson).first { it.groups.isNotEmpty() }.groups.single().name)

        val figures = DefaultInsightsRepository(app.api, app.places, app.fetches, readable)
            .insights(byPerson, InsightMeasure.Count, Grouping.Assignee, Grouping.Assignee)
        assertEquals(said, figures.bars.single().name)
        assertEquals(said, figures.segments.single().name)

        val blocks = DefaultAgentRepository(app.api, app.places, app.fetches, readable).chat("c").turns.single().blocks
        val first = blocks.first() as AgentBlock.Tool
        assertEquals(said, first.approval?.requestedName)
        assertEquals(said, (first.result as AgentResult.Issues).issues.single().assignee)
        assertEquals(listOf(said, "Ada"), ((blocks.last() as AgentBlock.Tool).result as AgentResult.Names).names)
    }
}
