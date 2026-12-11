package app.tavren.tracklet.network

import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.Changes
import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.DeletionAnswer
import app.tavren.tracklet.model.DeletionRefusal
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Fate
import app.tavren.tracklet.model.Goes
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.LinkPreview
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.LiveEvent
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.model.NewAttachment
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.Ordering
import app.tavren.tracklet.model.PreviewKind
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Progress
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Reminder
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.model.paragraphs
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandleScope
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

class TrackletApiTest {
    private val requests = mutableListOf<HttpRequestData>()

    private fun api(answer: suspend MockRequestHandleScope.(HttpRequestData) -> HttpResponseData): TrackletApi {
        val engine = MockEngine { request ->
            requests += request
            answer(request)
        }
        return KtorTrackletApi(AppInfo("1.4.0", "Pixel"), engine, system = "android").apply {
            connect("http://server.test/")
        }
    }

    private fun MockRequestHandleScope.json(
        body: String,
        status: HttpStatusCode = HttpStatusCode.OK,
        cookie: String? = null
    ) = respond(
        body,
        status,
        if (cookie == null) {
            headersOf(HttpHeaders.ContentType, "application/json")
        } else {
            headersOf(
                HttpHeaders.ContentType to listOf("application/json"),
                HttpHeaders.SetCookie to listOf(cookie)
            )
        }
    )

    private val session =
        """{"account":{"id":"a","name":"Ada","email":"ada@demo.test"},
            "workspaces":[{"id":"w","name":"Demo","slug":"demo"}]}"""

    @Test
    fun slackIsReadWithPushAndSentBackAsItWas() = runTest {
        val api = api {
            json(
                """{"kinds":3,"chat":[{"provider":"slack","available":true,"linked":true,
                    "account":"Ada","kinds":9223372036854775807},
                    {"provider":"teams","available":true,"linked":false,"kinds":0}]}"""
            )
        }
        val prefs = api.pushPrefs("w")
        val slack = checkNotNull(prefs.slack)
        assertEquals(true, slack.linked && slack.on)
        api.setPushPrefs("w", prefs.copy(slack = slack.switched()))
        val sent = (requests.last().body as io.ktor.http.content.TextContent).text
        assertEquals("""{"kinds":3,"chat":[{"provider":"slack","kinds":0}]}""", sent)
        // A server before Slack says nothing of it, and nothing is sent of it.
        val old = api { json("""{"kinds":3}""") }
        val none = old.pushPrefs("w")
        assertNull(none.slack)
        old.setPushPrefs("w", none)
        assertEquals("""{"kinds":3}""", (requests.last().body as io.ktor.http.content.TextContent).text)
    }

    @Test
    fun theSessionCookieAndTheAppHeaderAreSentAfterSigningIn() = runTest {
        val api = api { request ->
            if (request.url.encodedPath.endsWith("verify")) {
                json(session, cookie = "tl_session=sess_1; Path=/api/web; HttpOnly")
            } else {
                json("""{"items":[],"groups":[],"total":0}""")
            }
        }

        assertEquals("Demo", api.verifyCode("ada@demo.test", "123456").workspaces.single().name)
        api.issues("w", IssueQuery(assignee = "a"), cursor = null)

        assertEquals(listOf("1", "1"), requests.map { it.headers["x-tracklet-web"] })
        assertNull(requests.first().headers[HttpHeaders.Cookie])
        assertEquals("tl_session=sess_1", requests.last().headers[HttpHeaders.Cookie]?.substringBefore(';'))
        assertEquals("http://server.test/api/web/workspaces/w/issues?assignee=a", requests.last().url.toString())
    }

    @Test
    fun aTokenOfItsOwnIsAskedForAndSentAsOne() = runTest {
        val api = api { request ->
            if (request.url.encodedPath.endsWith("verify")) {
                json(session.dropLast(1) + ""","token":"app_secret"}""")
            } else {
                json(session)
            }
        }

        api.verifyCode("ada@demo.test", "123456")
        api.session()

        assertEquals(
            """{"email":"ada@demo.test","code":"123456","device":"Pixel"}""",
            requests.first().body.toByteArray().decodeToString()
        )
        assertEquals("app_secret", api.sessionSecret)
        assertEquals("Bearer app_secret", requests.last().headers[HttpHeaders.Authorization])
        assertNull(requests.last().headers[HttpHeaders.Cookie])
        assertEquals(listOf("android/1.4.0", "android/1.4.0"), requests.map { it.headers["x-tracklet-client"] })
    }

    @Test
    fun aServerThatWantsANewerAppIsHeardUntilItAnswersAgain() = runTest {
        var old = true
        val api = api {
            if (old) json("""{"error":"update required"}""", HttpStatusCode.UpgradeRequired) else json(session)
        }

        val failed = assertFailsWith<TrackletException> { api.session() }
        assertEquals(Failure.Outdated, failed.failure)
        assertTrue(api.updateRequired.value)

        old = false
        api.session()
        assertFalse(api.updateRequired.value)
    }

    @Test
    fun devicesAreListedAndSignedOut() = runTest {
        val api = api { request ->
            if (request.method == HttpMethod.Delete) {
                json("""{"done":true}""")
            } else {
                json("""[{"id":"d","name":"Pixel","created_at":5,"used_at":null,"current":true}]""")
            }
        }

        assertEquals(listOf(Device("d", "Pixel", 5, null, current = true)), api.devices())
        api.signOutDevice("d")

        assertEquals("http://server.test/api/web/devices/d", requests.last().url.toString())
    }

    private val preview =
        """{"email":"ada@demo.test","deleted_name":"Deleted user","workspace_deletion_supported":false,
            "goes":{"sessions":2,"devices":1,"api_keys":0,"connected_apps":0},
            "workspaces":[
              {"id":"w1","slug":"demo","name":"Demo","outcome":"leave","other_members":3,"personal_rows":4},
              {"id":"w2","slug":"team","name":"Team","outcome":"handover_needed","other_members":1,"personal_rows":0},
              {"id":"w3","slug":"solo","name":"Solo","outcome":"deleted_with_you",
               "other_members":0,"personal_rows":2}]}"""

    @Test
    fun whatDeletingWouldDoIsRead() = runTest {
        val api = api { json(preview) }

        val read = api.accountDeletion()

        assertEquals("http://server.test/api/web/account/deletion", requests.last().url.toString())
        assertEquals(listOf(Fate.Leave, Fate.HandoverNeeded, Fate.DeletedWithYou), read.workspaces.map { it.fate })
        assertEquals(Goes(sessions = 2, devices = 1, apiKeys = 0, connectedApps = 0), read.goes)
        assertEquals(listOf("w2"), read.handovers.map { it.id })
        assertTrue(read.loneUnsupported)
        assertEquals("Deleted user", read.deletedName)
    }

    @Test
    fun theCodeIsAskedForAndTheDeletionSendsItWithTheLoneWorkspaces() = runTest {
        val api = api { request ->
            if (request.url.encodedPath.endsWith("deletion")) {
                json("""{"done":true}""", cookie = "tl_session=; Path=/api/web; Max-Age=0")
            } else {
                json("""{"done":true}""")
            }
        }
        api.resume("app_secret")

        api.requestDeletionCode()
        assertEquals(HttpMethod.Post, requests.last().method)
        assertEquals("http://server.test/api/web/account/deletion/code", requests.last().url.toString())

        assertEquals(DeletionAnswer.Deleted, api.deleteAccount(" 123456 ", listOf("w3")))
        assertEquals(
            """{"code":"123456","delete_workspaces":["w3"]}""",
            requests.last().body.toByteArray().decodeToString()
        )
        assertEquals("Bearer app_secret", requests.last().headers[HttpHeaders.Authorization])
        // Every session of the account is over: this one is not sent again.
        assertNull(api.sessionSecret)
    }

    @Test
    fun aRefusedDeletionSaysWhyAndHowThingsStandNow() = runTest {
        val api = api {
            json(
                """{"error":"make another member owner of these workspaces first",
                    "reason":"handover_needed","preview":$preview}""",
                HttpStatusCode.Conflict
            )
        }
        api.resume("app_secret")

        val answer = assertIs<DeletionAnswer.Refused>(api.deleteAccount("123456", emptyList()))

        assertEquals(DeletionRefusal.HandoverNeeded, answer.reason)
        assertEquals(3, answer.preview.workspaces.size)
        assertEquals("app_secret", api.sessionSecret)
    }

    @Test
    fun aWrongCodeIsTheServersWordsAndDeletesNothing() = runTest {
        val api = api { json("""{"error":"that code is wrong or has expired"}""", HttpStatusCode.BadRequest) }
        api.resume("app_secret")

        val failed = assertFailsWith<TrackletException> { api.deleteAccount("000000", emptyList()) }

        assertEquals(Failure.Refused("that code is wrong or has expired"), failed.failure)
        assertEquals("app_secret", api.sessionSecret)
    }

    @Test
    fun aDeletionThatFailedOnTheServerIsTheServersWords() = runTest {
        val said = "a workspace could not be deleted completely, and your account was kept. " +
            "Your code is used up: send a new code and try again, which finishes it"
        val api = api { json("""{"error":"$said"}""", HttpStatusCode.InternalServerError) }
        api.resume("app_secret")

        val failed = assertFailsWith<TrackletException> { api.deleteAccount("123456", listOf("w3")) }

        assertEquals(Failure.Refused(said), failed.failure)
        assertEquals("app_secret", api.sessionSecret)
    }

    @Test
    fun aDeletionThatFailedOnTheServerWithoutWordsIsUnexpected() = runTest {
        val api = api { json("""{"error":"internal error"}""", HttpStatusCode.InternalServerError) }
        api.resume("app_secret")

        val failed = assertFailsWith<TrackletException> { api.deleteAccount("123456", emptyList()) }

        assertEquals(Failure.Unexpected, failed.failure)
    }

    @Test
    fun aReadIsAskedAgainWhileTheServerIsBrieflyAway() = runTest {
        val api = api {
            if (requests.size < 3) json("{}", HttpStatusCode.ServiceUnavailable) else json(session)
        }

        api.session()

        assertEquals(3, requests.size)
    }

    @Test
    fun aWriteIsSentOnceAndSoIsAReadTheServerRefuses() = runTest {
        val away = api { json("{}", HttpStatusCode.ServiceUnavailable) }
        assertFailsWith<TrackletException> { away.editIssue("w", "i", IssueEdit.Title("t"), key = "k") }
        assertEquals(1, requests.size)

        val refusing = api { json("""{"error":"no"}""", HttpStatusCode.Forbidden) }
        assertFailsWith<TrackletException> { refusing.session() }
        assertEquals(2, requests.size)
    }

    @Test
    fun theStreamIsReadFromThePointAskedFor() = runTest {
        val api = api {
            respond(
                ": keep-alive\n\n" +
                    "id: 8\nevent: change\ndata: {\"models\":[\"issue\"],\"cursor\":8," +
                    "\"removed\":{\"issue\":[\"gone\"]},\"issues\":[\"gone\"],\"resync\":false}\n\n" +
                    "event: presence\ndata: {\"user_id\":\"u\"}\n\n" +
                    "id: 8\nevent: ready\ndata: {\"cursor\":8,\"resumed\":true}\n\n" +
                    "id: 9\nevent: resync\ndata: {}\n\n",
                headers = headersOf(HttpHeaders.ContentType, "text/event-stream")
            )
        }

        val events = api.events("w", after = 5).toList()

        assertEquals(
            listOf(
                LiveEvent.Changed(Changes(8, setOf("issue"), mapOf("issue" to listOf("gone")), listOf("gone"))),
                LiveEvent.Ready(8, resumed = true),
                LiveEvent.Resync(9)
            ),
            events
        )
        assertEquals("5", requests.single().headers["Last-Event-ID"])
    }

    @Test
    fun anOlderServersStreamSaysOnlyWhatKindsChanged() = runTest {
        val api = api {
            respond("event: ready\ndata: {}\n\nevent: change\ndata: {\"models\":[\"comment\"]}\n\n")
        }

        assertEquals(
            listOf(LiveEvent.Ready(null, resumed = false), LiveEvent.Changed(Changes(null, setOf("comment")))),
            api.events("w", after = null).toList()
        )
        assertNull(requests.single().headers["Last-Event-ID"])
    }

    @Test
    fun aStreamRefusedFails() = runTest {
        val api = api { json("""{"error":"invalid or missing token"}""", HttpStatusCode.Unauthorized) }

        val failed = assertFailsWith<TrackletException> { api.events("w", after = null).toList() }

        assertEquals(Failure.SignedOut, failed.failure)
    }

    @Test
    fun anotherServerNeverReceivesTheSessionOfTheOneBefore() = runTest {
        val api = api { json(session, cookie = "tl_session=sess_1; Path=/api/web") }
        api.verifyCode("ada@demo.test", "123456")

        api.connect("http://other.test")
        api.signInOptionsOrNull()

        assertNull(requests.last().headers[HttpHeaders.Cookie])
    }

    private suspend fun TrackletApi.signInOptionsOrNull() = runCatching { signInOptions() }.getOrNull()

    @Test
    fun anUnknownFieldAndAnUnknownNumberAreAccepted() = runTest {
        val api = api {
            json(
                """{"items":[{"id":"i","identifier":"ENG-1","title":"One","team_id":"t","state_id":"s",
                    "priority":9,"added_later":true}],"groups":[],"total":1,"next_cursor":"c"}"""
            )
        }

        val page = api.issues("w", IssueQuery(assignee = "a"), cursor = "b")

        assertEquals(Priority.None, page.issues.single().priority)
        assertEquals("c", page.nextCursor)
    }

    @Test
    fun eachListOfMyIssuesAsksTheServerItsOwnQuestion() = runTest {
        val api = api { json("""{"items":[],"groups":[],"total":0}""") }

        MyIssuesFilter.entries.forEach { api.issues("w", IssueQuery.mine(it, "a"), cursor = null) }
        api.issues("w", IssueQuery(text = "two words", team = "t"), cursor = "next")

        assertEquals(
            listOf("assignee=a", "creator=a", "subscribed=true", "team=t&q=two+words&cursor=next"),
            requests.map { it.url.encodedQuery }
        )
    }

    @Test
    fun aListIsAskedForAsItIsLaidOutAndNarrowed() = runTest {
        val api = api { json("""{"items":[],"groups":[],"total":0}""") }
        val view = ListView(Grouping.Priority, Ordering.Updated, Completed.Week, subIssues = false)
        val filter = IssueFilter(
            setOf(StateKind.Started, StateKind.Todo),
            setOf(Priority.Urgent),
            setOf("l"),
            assigneeIds = setOf(IssueFilter.UNASSIGNED, "a")
        )

        api.issues("w", IssueQuery(assignee = "a", view = view, filter = filter), cursor = null)

        val asked = requests.single().url.parameters
        assertEquals(
            """{"grouping":"Priority","ordering":"Updated","completed":"Week","show_sub_issues":false}""",
            asked["display"]
        )
        assertEquals(
            """{"clauses":[{"f":"status","o":"is","v":[1,2]},{"f":"priority","o":"is","v":[1]},""" +
                """{"f":"label","o":"is","v":["l"]},{"f":"assignee","o":"is","v":["a","none"]}]}""",
            asked["filter"]
        )
    }

    @Test
    fun theActionsAreWrittenAsTheWebAppWritesThem() = runTest {
        val api = api { json("""{"ids":["r"],"versions":[]}""") }

        api.setArchived("w", "i", archived = true, key = "k1")
        api.setMilestone("w", "i", milestoneId = null, key = "k2")
        api.setReminder("w", "u", "i", at = 5, key = "k3")
        api.setSubscription("w", "u", "i", subscribed = false, at = 6, key = "k4")

        assertEquals(
            listOf(
                """{"writes":[{"action":"archive","model":"issue","id":"i"}]}""",
                """{"writes":[{"action":"put","model":"issue_milestone",""" +
                    """"fields":{"issue_id":"i","milestone_id":null}}]}""",
                """{"writes":[{"action":"put","model":"reminder",""" +
                    """"fields":{"user_id":"u","issue_id":"i","queue_id":"w","due_at":5}}]}""",
                """{"writes":[{"action":"put","model":"issue_subscription",""" +
                    """"fields":{"user_id":"u","issue_id":"i","subscribed":false,"updated_at":6}}]}"""
            ),
            requests.map { it.body.toByteArray().decodeToString() }
        )
        assertEquals(listOf("k1", "k2", "k3", "k4"), requests.map { it.headers["Idempotency-Key"] })
    }

    @Test
    fun aViewIsKeptWithItsFilterAndLayoutAndChangedWithoutThem() = runTest {
        val api = api { json("""{"ids":["r"],"versions":[]}""") }
        val filter = IssueFilter(setOf(StateKind.Done), setOf(Priority.Urgent))

        api.saveView("w", "u", ViewDraft(null, "Urgent", "t", true, filter to ListView(Grouping.Priority)), "k1")
        api.saveView("w", "u", ViewDraft("v", "Renamed", null, false), "k2")
        api.deleteView("w", "v", "k3")

        val sent = requests.map { Json.parseToJsonElement(it.body.toByteArray().decodeToString()).jsonObject }
        val kept = sent[0].getValue("writes").jsonArray.single().jsonObject
        assertEquals("insert", kept.getValue("action").jsonPrimitive.content)
        val fields = kept.getValue("fields").jsonObject
        assertEquals(
            listOf("Urgent", "u", "t", "true"),
            listOf("name", "owner_id", "team_id", "shared").map { fields.getValue(it).jsonPrimitive.content }
        )
        // The filter is stored as text: the clauses, and the layout in `display`.
        val stored = Json.parseToJsonElement(fields.getValue("filter").jsonPrimitive.content).jsonObject
        assertEquals(
            """[{"f":"status","o":"is","v":[3]},{"f":"priority","o":"is","v":[1]}]""",
            stored.getValue("clauses").toString()
        )
        assertEquals(
            """{"grouping":"Priority","ordering":"Priority","completed":"All","show_sub_issues":true}""",
            stored.getValue("display").toString()
        )
        // A change leaves the filter as it is.
        assertEquals(
            """{"writes":[{"action":"update","model":"view","id":"v",""" +
                """"fields":{"name":"Renamed","team_id":null,"shared":false}}]}""",
            sent[1].toString()
        )
        assertEquals("""{"writes":[{"action":"delete","model":"view","id":"v"}]}""", sent[2].toString())
        assertEquals(listOf("k1", "k2", "k3"), requests.map { it.headers["Idempotency-Key"] })
    }

    @Test
    fun rowsAreReadForWhatTheySay() = runTest {
        val api = api { request ->
            if (request.url.encodedPath.endsWith("milestone")) {
                json(
                    """{"rows":[{"id":"b","project_id":"p","name":"Beta","sort_key":"b"},""" +
                        """{"id":"a","project_id":"p","name":"Alpha","sort_key":"a"},{"name":"no id"}]}"""
                )
            } else {
                json("""{"rows":[{"id":"r","due_at":9}]}""")
            }
        }

        assertEquals(listOf("Alpha", "Beta"), api.milestones("w", "p").map { it.name })
        assertEquals(Reminder("r", 9), api.reminder("w", "i"))
    }

    @Test
    fun anAttachedFilesAddressIsReadAndNotFollowed() = runTest {
        val api = api {
            respond(
                "",
                HttpStatusCode.TemporaryRedirect,
                headersOf(HttpHeaders.Location, "http://files.test/signed")
            )
        }

        assertEquals("http://files.test/signed", api.attachmentLink("w", "a"))
        assertEquals(1, requests.size)
    }

    @Test
    fun aLinkIsAskedAboutAsAnEncodedParameter() = runTest {
        val api = api {
            json(
                """{"preview":{"id":"p1","provider":"figma","provider_name":"Figma","kind":"design",""" +
                    """"title":"Board","author":"","has_thumbnail":true}}"""
            )
        }

        val preview = api.linkPreview("w", "https://www.figma.com/file/a?node=1&x=2")

        assertEquals(LinkPreview("p1", "figma", "Figma", PreviewKind.Design, "Board", null, true), preview)
        val asked = requests.single().url
        assertEquals("/api/web/workspaces/w/link-preview", asked.encodedPath)
        assertEquals("https://www.figma.com/file/a?node=1&x=2", asked.parameters["url"])
    }

    @Test
    fun aLinkWithoutAPreviewOrOfAnUnknownKindHasNone() = runTest {
        val api = api { request ->
            if (request.url.parameters["url"] == "a") {
                json("""{"preview":null}""")
            } else {
                json("""{"preview":{"id":"p","provider":"x","provider_name":"X","kind":"sound"}}""")
            }
        }

        assertNull(api.linkPreview("w", "a"))
        assertNull(api.linkPreview("w", "b"))
    }

    @Test
    fun aThumbnailComesAsItsBytes() = runTest {
        val api = api { respond(byteArrayOf(1, 2, 3), HttpStatusCode.OK) }

        assertTrue(byteArrayOf(1, 2, 3).contentEquals(api.linkPreviewThumbnail("w", "p1")))
        assertEquals("/api/web/workspaces/w/link-previews/p1/thumbnail", requests.single().url.encodedPath)
    }

    @Test
    fun aTextFromTheWebAppGoesBackAsItCame() = runTest {
        val lines = """[{"kind":"heading2","spans":[{"text":"Why"}]},""" +
            """{"kind":"bullet","spans":[{"text":"all ","bold":true,"italic":true,"code":true,"strike":true},""" +
            """{"text":"of it","link":"attachment:a#50"},{"text":"@Ada","mention":"u:a"}],"indent":2},""" +
            """{"kind":"divider"},{"kind":"paragraph"}]"""
        val api = api { request ->
            if (request.method == HttpMethod.Put) {
                json("""{"lines":$lines,"version":"v2"}""")
            } else {
                json(
                    """{"issue":{"id":"i","identifier":"ENG-1","title":"One","team_id":"t","state_id":"s",""" +
                        """"priority":0},"description":{"version":"v1","lines":$lines},"comments":[]}"""
                )
            }
        }

        val read = api.issue("w", "i").description
        val saved = api.saveDescription("w", "i", read.lines, read.version, key = "k")

        // A span's empty list and a line's zero indent are left out, as the server leaves them out.
        assertEquals(
            """{"lines":$lines,"base_version":"v1"}""",
            requests.last().body.toByteArray().decodeToString()
        )
        assertEquals(read.lines, saved.lines)
    }

    @Test
    fun aTextChangedMeanwhileComesBackWithHowItReadsNow() = runTest {
        val api = api {
            json(
                """{"error":"changed","current":{"version":"v9","lines":[{"kind":"paragraph",""" +
                    """"spans":[{"text":"theirs"}]}]}}""",
                HttpStatusCode.Conflict
            )
        }

        val failed = assertFailsWith<TrackletException> {
            api.saveDescription("w", "i", paragraphs("mine"), "v1", key = "k")
        }

        val current = assertIs<Failure.Conflict>(failed.failure).current
        assertEquals("v9" to "theirs", current.version to current.lines.single().text)
    }

    @Test
    fun aFileGoesToItsSignedAddressWithoutTheSessionAndIsThenRecorded() = runTest {
        val api = api { request ->
            when {
                request.url.encodedPath.endsWith("verify") -> json(session.dropLast(1) + ""","token":"app_t"}""")

                request.url.encodedPath.endsWith("presign") ->
                    json("""{"url":"http://files.test/put?sig=1","s3_key":"k/1"}""")

                else -> json("""{"ids":["a"],"versions":[]}""")
            }
        }
        api.verifyCode("ada@demo.test", "123456")
        requests.clear()

        api.attach("w", NewAttachment("a", "i", "shot.png", "image/png", 3), byteArrayOf(1, 2, 3), key = "k")

        val (ask, put, record) = requests
        assertEquals(
            """{"workspace":"w","issue_id":"i","filename":"shot.png","size":3,"content_type":"image/png"}""",
            ask.body.toByteArray().decodeToString()
        )
        assertEquals("http://files.test/put?sig=1", put.url.toString())
        assertNull(put.headers[HttpHeaders.Authorization])
        assertEquals(3, put.body.toByteArray().size)
        assertEquals(
            """{"writes":[{"action":"insert","model":"attachment","id":"a","fields":{"issue_id":"i",""" +
                """"filename":"shot.png","size":3,"content_type":"image/png","s3_key":"k/1"}}]}""",
            record.body.toByteArray().decodeToString()
        )
    }

    @Test
    fun aKeptSessionIsResumedAndSigningOutEmptiesIt() = runTest {
        val api = api { request ->
            if (request.url.encodedPath.endsWith("sign-out")) {
                json("""{"done":true}""", cookie = "tl_session=; Path=/api/web; Max-Age=0")
            } else {
                json(session)
            }
        }

        api.resume("sess_kept")
        api.session()
        assertEquals("tl_session=sess_kept", requests.last().headers[HttpHeaders.Cookie])
        assertEquals("sess_kept", api.sessionSecret)

        api.signOut()
        assertNull(api.sessionSecret)
    }

    @Test
    fun theMailIsAskedForThePhoneThatAsks() = runTest {
        val api = api { json("""{"done":true}""") }

        api.requestCode("ada@demo.test")

        assertEquals(
            """{"email":"ada@demo.test","app":"android"}""",
            requests.single().body.toByteArray().decodeToString()
        )
    }

    @Test
    fun anOlderServerIsKnownByWhatItDoesNotSay() = runTest {
        val api = api { json("""{"dev_sign_in":false}""") }

        assertEquals(SignInOptions(devSignIn = false, digitCodes = false), api.signInOptions())
    }

    @Test
    fun aLinkedIssueIsReadByItsIdentifier() = runTest {
        val api = api {
            json(
                """{"issue":{"id":"i","identifier":"ENG-1","title":"One","team_id":"t","state_id":"s",
                    "priority":0},"comments":[]}"""
            )
        }

        assertEquals("One", api.issue("w", "ENG-1").issue.title)
        assertEquals("http://server.test/api/web/workspaces/w/issues/ENG-1", requests.single().url.toString())
    }

    @Test
    fun aChangeSendsItsKeyAndOnlyWhatChanges() = runTest {
        val api = api {
            json(
                """{"id":"i","identifier":"ENG-1","title":"One","team_id":"t","state_id":"s","priority":1,
                    "label_ids":["l"],"due_on":20790,"sub_issues":{"done":1,"total":2}}"""
            )
        }

        val changed = api.editIssue("w", "i", IssueEdit.Assignee(null), key = "key-1")
        api.editIssue("w", "i", IssueEdit.Labels(listOf("a", "b")), key = "key-2")

        assertEquals(listOf("key-1", "key-2"), requests.map { it.headers["Idempotency-Key"] })
        // A null must be written: leaving the field out would change nothing.
        assertEquals(
            listOf("""{"assignee_id":null}""", """{"label_ids":["a","b"]}"""),
            requests.map { it.body.toByteArray().decodeToString() }
        )
        assertEquals(Priority.Urgent, changed.priority)
        assertEquals(Progress(1, 2), changed.subIssues)
    }

    @Test
    fun aPageReadsItsTextItsRelationsAndItsComments() = runTest {
        val api = api {
            json(
                """{"issue":{"id":"i","identifier":"ENG-1","title":"One","team_id":"t","state_id":"s","priority":0},
                    "description":{"version":"v","lines":[{"kind":"heading1","spans":[{"text":"Why","bold":true}]},
                    {"kind":"a_newer_kind","spans":[]}]},
                    "relations":[{"id":"r","kind":"blocked_by","issue":{"id":"j","identifier":"ENG-2",
                    "title":"Two","state_id":"s"}},{"id":"q","kind":"a_newer_kind","issue":{"id":"j",
                    "identifier":"ENG-2","title":"Two","state_id":"s"}}],
                    "comments":[{"id":"c","author_id":"a","created_at":5,"lines":[],"reactions":
                    [{"emoji":"👍","count":2,"mine":true}]}]}"""
            )
        }

        val page = api.issue("w", "i")

        assertEquals(listOf(LineKind.Heading1, LineKind.Paragraph), page.description.lines.map { it.kind })
        assertEquals(listOf(RelationKind.BlockedBy), page.relations.map { it.kind })
        assertEquals(2, page.comments.single().reactions.single().count)
    }

    @Test
    fun whatIsNotThereIsToldApart() = runTest {
        val api = api { json("""{"error":"issue not found"}""", HttpStatusCode.NotFound) }

        assertEquals(Failure.NotFound, assertFailsWith<TrackletException> { api.issue("w", "i") }.failure)
    }

    @Test
    fun aRefusalKeepsTheServersWords() = runTest {
        val api = api { json("""{"error":"that code has expired"}""", HttpStatusCode.BadRequest) }

        val failed = assertFailsWith<TrackletException> { api.verifyCode("ada@demo.test", "000000") }

        assertEquals(Failure.Refused("that code has expired"), failed.failure)
    }

    @Test
    fun anExpiredSessionAndAnUnreachableServerAreToldApart() = runTest {
        val expired = api { json("""{"error":"invalid or missing token"}""", HttpStatusCode.Unauthorized) }
        assertEquals(Failure.SignedOut, assertFailsWith<TrackletException> { expired.directory("w") }.failure)

        val unreachable = api { throw IllegalStateException("connection refused") }
        assertEquals(
            Failure.Unreachable,
            assertFailsWith<TrackletException> { unreachable.directory("w") }.failure
        )
    }

    @Test
    fun aDescriptionIsSentAsOneParagraphPerLine() = runTest {
        val api = api {
            json(
                """{"id":"i","identifier":"ENG-1","title":"One","team_id":"t","state_id":"s","priority":0}"""
            )
        }

        api.createIssue("w", NewIssue("t", "One", "first\n\nthird", id = "i"), key = "k")

        assertEquals(
            """{"id":"i","team_id":"t","title":"One","description":[""" +
                """{"kind":"paragraph","spans":[{"text":"first"}]},""" +
                """{"kind":"paragraph"},""" +
                """{"kind":"paragraph","spans":[{"text":"third"}]}]}""",
            requests.single().body.toByteArray().decodeToString()
        )
    }
}
